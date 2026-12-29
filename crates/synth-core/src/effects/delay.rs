//! The delay: a line for each side, each echo fed back through a one-pole TPT low-pass
//! (the high cut). Ping-pong sums the input to mono into the left line and crosses the
//! feedback, so the echoes alternate sides starting on the left.
//!
//! A new delay time crossfades from the old tap to the new one, so it never sweeps the
//! pitch; times are whole samples, so echoes are never smoothed by interpolation. Under a
//! tempo ramp alone, a time set as a note value glides instead: the tap slides between
//! samples, block by block, as a tape delay's would.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use super::{Fade, QUIET_LEVEL, flush, lerp, line_capacity};

/// The longest delay time, in seconds.
pub const MAX_DELAY_SECONDS: f32 = 2.0;
/// The most feedback: each repeat at least this much quieter than the last.
const MAX_FEEDBACK: f32 = 0.95;
/// The lowest high cut, in Hz.
const MIN_HIGH_CUT_HZ: f32 = 20.0;
/// The most a ramp may move the tap in a block, in samples; more is a jump.
const MAX_GLIDE: f64 = 32.0;

/// The delay's time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DelayTime {
    /// Milliseconds.
    Ms(f32),
    /// A note value following the tempo, as a fraction of a whole note: 0.25 is a
    /// quarter note, 0.1875 a dotted eighth and 1/12 an eighth-note triplet.
    Note(f32),
}

/// The delay's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DelayParams {
    /// Up to [`MAX_DELAY_SECONDS`].
    pub time: DelayTime,
    /// Each repeat's gain against the one before, 0–0.95.
    pub feedback: f32,
    /// The high cut's corner, where each pass through it takes 3 dB off.
    pub high_cut_hz: f32,
    pub ping_pong: bool,
}

impl Default for DelayParams {
    /// A dotted eighth note, with feedback 0.35 through a 5 kHz high cut.
    fn default() -> Self {
        Self {
            time: DelayTime::Note(0.1875),
            feedback: 0.35,
            high_cut_hz: 5_000.0,
            ping_pong: false,
        }
    }
}

/// [`Delay`] coefficients for one setting, tempo and sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayCoefficients {
    /// The delay time in samples, at least 1.
    samples: u32,
    /// A time set as a note value: the value, which a new tempo times again.
    note: Option<f32>,
    feedback: f32,
    /// The one-pole low-pass's `g / (1 + g)`, `g` its prewarped cutoff.
    high_cut: f32,
    /// 1 for ping-pong, 0 for two lines of their own.
    ping_pong: f32,
}

impl DelayCoefficients {
    /// `bpm` counts quarter notes a minute. The high cut is kept within 20 Hz and 0.49 ×
    /// the sample rate.
    pub fn new(params: DelayParams, bpm: f64, sample_rate: f32) -> Self {
        let (ms, note) = match params.time {
            DelayTime::Ms(ms) => (ms, None),
            DelayTime::Note(value) => (0.0, Some(value)),
        };
        Self {
            samples: in_samples(f64::from(ms) / 1000.0, sample_rate),
            note,
            feedback: 0.0,
            high_cut: 0.0,
            ping_pong: if params.ping_pong { 1.0 } else { 0.0 },
        }
        .with_feedback(params.feedback, params.high_cut_hz, sample_rate)
        .at_tempo(bpm, sample_rate)
    }

    /// `on`'s time, with its feedback and high cut as `lanes` set them, or as these
    /// coefficients have them where no lane does.
    fn lanes(&self, on: &Self, lanes: [Option<f32>; 2], sample_rate: f32) -> Self {
        let [feedback, high_cut_hz] = lanes;
        let lane = Self::new_cut(feedback.unwrap_or(0.0), high_cut_hz, sample_rate);
        Self {
            feedback: feedback.map_or(self.feedback, |_| lane.feedback),
            high_cut: high_cut_hz.map_or(self.high_cut, |_| lane.high_cut),
            ..*on
        }
    }

    /// A feedback and high cut as coefficients, the high cut's only if given.
    fn new_cut(feedback: f32, high_cut_hz: Option<f32>, sample_rate: f32) -> Self {
        let zero = Self {
            samples: 1,
            note: None,
            feedback: 0.0,
            high_cut: 0.0,
            ping_pong: 0.0,
        };
        match high_cut_hz {
            Some(hz) => zero.with_feedback(feedback, hz, sample_rate),
            None => Self {
                feedback: feedback.clamp(0.0, MAX_FEEDBACK),
                ..zero
            },
        }
    }

    /// The same time with another feedback and high cut, as an automation lane moves them.
    pub fn with_feedback(self, feedback: f32, high_cut_hz: f32, sample_rate: f32) -> Self {
        let cutoff = high_cut_hz.clamp(MIN_HIGH_CUT_HZ, 0.49 * sample_rate);
        let g = (PI * cutoff / sample_rate).tan();
        Self {
            feedback: feedback.clamp(0.0, MAX_FEEDBACK),
            high_cut: g / (1.0 + g),
            ..self
        }
    }

    /// The same, with a time set as a note value timed at `bpm`.
    pub fn at_tempo(self, bpm: f64, sample_rate: f32) -> Self {
        match self.note {
            Some(value) => Self {
                samples: in_samples(f64::from(value) * 4.0 * 60.0 / bpm, sample_rate),
                ..self
            },
            None => self,
        }
    }
}

/// `seconds` in whole samples, within 1 and the longest delay time.
fn in_samples(seconds: f64, sample_rate: f32) -> u32 {
    let samples = (seconds * f64::from(sample_rate)).round();
    samples.clamp(1.0, f64::from(longest(sample_rate))) as u32
}

/// The longest delay time at `sample_rate`, in samples.
fn longest(sample_rate: f32) -> u32 {
    (MAX_DELAY_SECONDS * sample_rate).ceil() as u32
}

/// A one-pole TPT low-pass's state.
#[derive(Clone, Copy, Debug, Default)]
struct OnePole {
    s: f32,
}

impl OnePole {
    fn tick(&mut self, g: f32, x: f32) -> f32 {
        let v = (x - self.s) * g;
        let y = v + self.s;
        self.s = flush(y + v);
        y
    }
}

/// The delay (MVP design §4.3): it puts out only the echoes, as a return does.
#[derive(Clone, Debug)]
pub struct Delay {
    fade: Fade<DelayCoefficients>,
    /// The left line, then the right, each `mask + 1` samples.
    lines: Box<[f32]>,
    mask: usize,
    /// Where the next sample goes in each line.
    write: usize,
    high_cut: [OnePole; 2],
    /// How many samples in a row both lines have been written values below
    /// [`QUIET_LEVEL`].
    quiet: usize,
    /// How many of the latest samples in each line are its history, up to their length;
    /// the taps read older ones as silence. 0 once it is silent: it forgets its lines.
    history: usize,
    /// Under a tempo ramp, the tap's exact place in samples at the next block's start and
    /// end; it stays at the end until a new time is set.
    glide: Option<[f64; 2]>,
    /// While a crossfade takes over from a glide, the exact place of the tap it fades
    /// out, between samples.
    from_tap: Option<f64>,
}

impl Delay {
    /// A delay with lines long enough for [`MAX_DELAY_SECONDS`] at `sample_rate`.
    pub fn new(sample_rate: f32, coefficients: DelayCoefficients) -> Self {
        let capacity = line_capacity(longest(sample_rate) as usize);
        Self {
            fade: Fade::new(coefficients, sample_rate),
            lines: vec![0.0; 2 * capacity].into_boxed_slice(),
            mask: capacity - 1,
            write: 0,
            high_cut: [OnePole::default(); 2],
            quiet: 0,
            history: 0,
            glide: None,
            from_tap: None,
        }
    }

    /// Fades to new coefficients over 20 ms: a new time crossfades between the taps.
    pub fn set(&mut self, coefficients: DelayCoefficients) {
        self.fade_to(coefficients);
    }

    /// Times a delay set as a note value at `bpm`, crossfading as [`Delay::set`] does; a
    /// delay holding nothing yet takes the new time at once.
    pub fn set_tempo(&mut self, bpm: f64, sample_rate: f32) {
        let latest = self.fade.pending.unwrap_or(self.fade.to);
        self.fade_to(latest.at_tempo(bpm, sample_rate));
        if self.history == 0 {
            self.fade.land();
            self.from_tap = None;
        }
    }

    /// Fades to `coefficients`; after a glide, at once, from the tap's exact place.
    fn fade_to(&mut self, coefficients: DelayCoefficients) {
        match self.glide.take() {
            Some([_, at]) => {
                self.from_tap = Some(at);
                self.fade.start(coefficients);
            }
            None => self.fade.set(coefficients),
        }
    }

    /// Times a delay set as a note value at `bpm` under a tempo ramp: over the next block
    /// the tap slides to the new time, with no crossfade to hold the next block's. A
    /// delay holding nothing, or a move of more than [`MAX_GLIDE`], takes it as
    /// [`Delay::set_tempo`] does; during a crossfade it waits, and once that lands the
    /// tap glides on from there.
    pub fn glide_tempo(&mut self, bpm: f64, sample_rate: f32) {
        let latest = self.fade.pending.unwrap_or(self.fade.to);
        let Some(value) = latest.note else {
            return;
        };
        if self.history == 0 {
            self.set_tempo(bpm, sample_rate);
            return;
        }
        if !self.fade.is_idle() {
            return;
        }
        let seconds = f64::from(value) * 4.0 * 60.0 / bpm;
        let to = (seconds * f64::from(sample_rate)).clamp(1.0, f64::from(longest(sample_rate)));
        let from = self
            .glide
            .map_or(f64::from(self.fade.to.samples), |[_, to]| to);
        if (to - from).abs() > MAX_GLIDE {
            // A jump, as a seek makes, not a ramp: it crossfades.
            self.set_tempo(bpm, sample_rate);
            return;
        }
        self.glide = Some([from, to]);
        // Settled on the nearest whole sample, for when a crossfade takes over.
        let settled = latest.at_tempo(bpm, sample_rate);
        self.fade.from = settled;
        self.fade.to = settled;
    }

    /// Whether the taps are crossfading.
    #[cfg(test)]
    pub(crate) fn is_crossfading(&self) -> bool {
        !self.fade.is_idle()
    }

    /// The delay time, in samples, the taps are fading to (or sit at once settled).
    #[cfg(test)]
    pub(crate) fn fading_to(&self) -> u32 {
        self.fade.to.samples
    }

    /// Follows automation lanes of its feedback and high cut (`None` for a setting no lane
    /// moves, which keeps `base`'s) through the next `samples` samples, or fades to them
    /// over 20 ms where a lane has `jump`ed ([`Fade::follow`]). Its time stays where it
    /// is, or fading to where it goes. Without lanes, it fades back to `base`'s.
    pub fn follow(
        &mut self,
        base: &DelayCoefficients,
        lanes: [Option<f32>; 2],
        sample_rate: f32,
        samples: u32,
        jump: bool,
    ) {
        let patch = |c: &mut DelayCoefficients| *c = base.lanes(c, lanes, sample_rate);
        self.fade.follow(samples, jump, patch);
    }

    /// Takes lanes' feedback and high cut at once, as a first block does.
    pub fn take(&mut self, base: &DelayCoefficients, lanes: [Option<f32>; 2], sample_rate: f32) {
        self.fade.take(|c| *c = base.lanes(c, lanes, sample_rate));
    }

    /// The coefficients it goes to, and whether a setting's fade is under way.
    #[cfg(test)]
    pub(crate) fn target(&self) -> (DelayCoefficients, bool) {
        self.fade.target()
    }

    /// Forgets the signal, and lands on the latest coefficients at once.
    pub fn reset(&mut self) {
        self.fade.land();
        self.glide = None;
        self.from_tap = None;
        self.history = 0;
        self.write = 0;
        self.high_cut = [OnePole::default(); 2];
        self.quiet = 0;
    }

    /// Whether its echoes have died away: settled, with nothing louder than
    /// [`QUIET_LEVEL`] in its high cut or in the history its taps reach. It has then
    /// forgotten its lines, so a longer time set while the engine skips it never
    /// replays what they held.
    pub fn is_silent(&self) -> bool {
        self.fade.is_settled() && self.history == 0
    }

    /// Replaces a stereo block with its echoes; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let capacity = self.mask + 1;
        let (line_l, line_r) = self.lines.split_at_mut(capacity);
        let mask = self.mask;
        let count = left.len() as f64;
        for (n, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            self.fade.next();
            if self.fade.t == 0.0 {
                // The fade from a glide's tap has ended, or a pending one starts.
                self.from_tap = None;
            }
            let glide = self
                .glide
                .map(|[a, b]| a + (b - a) * (n + 1) as f64 / count);
            let from_tap = self.from_tap;
            let (from, to, t) = (&self.fade.from, &self.fade.to, self.fade.t);
            let history = self.history;
            let read = |line: &[f32], samples: u32| {
                let samples = samples as usize;
                if samples > history {
                    0.0
                } else {
                    line[self.write.wrapping_sub(samples) & mask]
                }
            };
            // Between two samples, by a straight line.
            let between = |line: &[f32], at: f64| {
                let whole = at.floor();
                let part = (at - whole) as f32;
                let whole = whole as u32;
                lerp(read(line, whole), read(line, whole + 1), part)
            };
            let tap = |line: &[f32]| {
                if let Some(at) = glide {
                    return between(line, at);
                }
                let new = read(line, to.samples);
                match from_tap {
                    Some(at) => lerp(between(line, at), new, t),
                    None if from.samples == to.samples => new,
                    None => lerp(read(line, from.samples), new, t),
                }
            };
            let (yl, yr) = (tap(line_l), tap(line_r));
            let feedback = lerp(from.feedback, to.feedback, t);
            let g = lerp(from.high_cut, to.high_cut, t);
            let cross = lerp(from.ping_pong, to.ping_pong, t);
            let back_l = feedback * self.high_cut[0].tick(g, yl);
            let back_r = feedback * self.high_cut[1].tick(g, yr);
            let (xl, xr) = (*l, *r);
            let straight_l = xl + back_l;
            let straight_r = xr + back_r;
            let crossed_l = 0.5 * (xl + xr) + back_r;
            let crossed_r = back_l;
            // Weighted rather than `lerp`, so each routing is exact on its own.
            let (wl, wr) = (
                flush((1.0 - cross) * straight_l + cross * crossed_l),
                flush((1.0 - cross) * straight_r + cross * crossed_r),
            );
            line_l[self.write] = wl;
            line_r[self.write] = wr;
            if wl.abs() < QUIET_LEVEL && wr.abs() < QUIET_LEVEL {
                self.quiet = self.quiet.saturating_add(1);
            } else {
                self.quiet = 0;
            }
            self.write = (self.write + 1) & mask;
            self.history = (self.history + 1).min(capacity);
            let reach = (self.fade.to.samples as usize).min(self.history);
            if self.fade.is_settled()
                && self.quiet >= reach
                && self.high_cut.iter().all(|pole| pole.s.abs() < QUIET_LEVEL)
            {
                // Nothing it holds can sound again.
                self.history = 0;
                self.high_cut = [OnePole::default(); 2];
            }
            *l = yl;
            *r = yr;
        }
        self.glide = self.glide.map(|[_, to]| [to, to]);
    }
}
