//! The reverb: an 8-line feedback delay network (Jot and Chaigne, 1991).
//!
//! The input, summed to mono, goes through the pre-delay into every line. Each line's
//! output passes a one-pole low-pass (the damping) and a gain, an 8 × 8 Hadamard matrix
//! mixes them without loss, and the mix goes back into the lines. Each line's gain takes
//! 60 dB off per decay time for its length, so the whole network decays at that rate.
//! Each low-pass passes DC unchanged, so the bass keeps the decay time, and is set so
//! 4 kHz decays faster by the same rate in every line, so the tail darkens evenly. The
//! sides take two orthogonal mixes of the lines, and width blends them towards their
//! middle.
//!
//! A new size crossfades each line from its old tap to its new one; lengths are whole
//! samples, so the loop never smooths the sound by interpolating.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use super::{Fade, QUIET_LEVEL, flush, lerp, line_capacity};

/// The longest pre-delay, in ms.
pub const MAX_PRE_DELAY_MS: f32 = 250.0;
/// The lines' lengths at the largest size, in seconds: spread evenly on a log scale over
/// 30–90 ms, each rounded down to a prime number of samples, so no two share a factor
/// and their echoes rarely coincide.
const LINE_SECONDS: [f32; LINES] = [
    0.0300, 0.0351, 0.0410, 0.0480, 0.0562, 0.0657, 0.0768, 0.0900,
];
const LINES: usize = 8;
/// The frequency damping is set at.
const DAMPING_HZ: f32 = 4_000.0;
/// The shortest decay time, in seconds.
const MIN_DECAY_SECONDS: f32 = 0.05;

/// The reverb's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReverbParams {
    /// 0–1: the lines run from a quarter of their longest lengths (7.5–22.5 ms) at 0 to
    /// all of them (30–90 ms) at 1, evenly on a log scale.
    pub size: f32,
    /// The time the tail takes to fall 60 dB (RT60) at low frequencies, in seconds.
    pub decay_s: f32,
    /// 0–1: the decay time at 4 kHz is the decay time × 10^−damping, so a tenth of it
    /// at 1.
    pub damping: f32,
    /// Up to [`MAX_PRE_DELAY_MS`].
    pub pre_delay_ms: f32,
    /// 0 (mono) to 1 (the sides as the network puts them out).
    pub width: f32,
}

impl Default for ReverbParams {
    /// A medium room: size 0.5, a 1.8 s decay, damping 0.4, a 20 ms pre-delay and full
    /// width.
    fn default() -> Self {
        Self {
            size: 0.5,
            decay_s: 1.8,
            damping: 0.4,
            pre_delay_ms: 20.0,
            width: 1.0,
        }
    }
}

/// [`Reverb`] coefficients for one setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbCoefficients {
    /// Each line's length in samples.
    lengths: [u32; LINES],
    /// Each line's gain per pass.
    gains: [f32; LINES],
    /// Each line's low-pass pole.
    damping: [f32; LINES],
    /// The pre-delay in samples.
    pre_delay: u32,
    width: f32,
    /// The decay time and damping the gains and poles were worked out from, for a lane
    /// moving one of them to keep the other.
    decay_s: f32,
    damping_amount: f32,
}

impl ReverbCoefficients {
    pub fn new(params: ReverbParams, sample_rate: f32) -> Self {
        let scale = (2.0 * params.size.clamp(0.0, 1.0) - 2.0).exp2();
        let lengths =
            LINE_SECONDS.map(|seconds| prime_at_or_below((seconds * scale * sample_rate) as u32));
        let pre_delay =
            (params.pre_delay_ms.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * sample_rate).round() as u32;
        let lines = Self {
            lengths,
            gains: [0.0; LINES],
            damping: [0.0; LINES],
            pre_delay,
            width: 0.0,
            decay_s: 0.0,
            damping_amount: 0.0,
        };
        lines.with_decay(params.decay_s, params.damping, params.width, sample_rate)
    }

    /// The same lines and pre-delay with another decay time, damping and width, as an
    /// automation lane moves them: no line changes length, so nothing crossfades.
    pub fn with_decay(self, decay_s: f32, damping: f32, width: f32, sample_rate: f32) -> Self {
        let damping_in = damping;
        let decay = decay_s.max(MIN_DECAY_SECONDS);
        let damped_decay = decay * 10.0_f32.powf(-damping.clamp(0.0, 1.0));
        let cos = (2.0 * PI * DAMPING_HZ.min(0.45 * sample_rate) / sample_rate).cos();
        // 60 dB in a decay time is 10^(−3 / decay) per second.
        let gains =
            (self.lengths).map(|len| 10.0_f32.powf(-3.0 * len as f32 / (decay * sample_rate)));
        let damping = self.lengths.map(|len| {
            // The low-pass's gain at 4 kHz that adds the faster decay there.
            let seconds = len as f32 / sample_rate;
            let r = 10.0_f32.powf(-3.0 * seconds * (1.0 / damped_decay - 1.0 / decay));
            if r >= 1.0 {
                0.0
            } else {
                // The pole b of (1 − b) / (1 − b z⁻¹) whose gain at 4 kHz is r.
                let r2 = r * r;
                let b = (1.0 - r2 * cos) / (1.0 - r2);
                1.0 / (b + (b * b - 1.0).sqrt())
            }
        });
        Self {
            gains,
            damping,
            width: width.clamp(0.0, 1.0),
            decay_s,
            damping_amount: damping_in,
            ..self
        }
    }
}

impl ReverbCoefficients {
    /// `on`'s lines and pre-delay, with its decay time, damping and width as `lanes` set
    /// them, or as these coefficients have them where no lane does.
    fn lanes(&self, on: &Self, lanes: [Option<f32>; 3], sample_rate: f32) -> Self {
        let [decay, damping, width] = lanes;
        on.with_decay(
            decay.unwrap_or(self.decay_s),
            damping.unwrap_or(self.damping_amount),
            width.unwrap_or(self.width),
            sample_rate,
        )
    }
}

/// The largest prime at or below `n`, or 2.
fn prime_at_or_below(n: u32) -> u32 {
    let is_prime = |m: u32| {
        m >= 2
            && (2..)
                .take_while(|d| d * d <= m)
                .all(|d| !m.is_multiple_of(d))
    };
    (2..=n).rev().find(|&m| is_prime(m)).unwrap_or(2)
}

/// The longest line at `sample_rate`, in samples.
fn longest_line(sample_rate: f32) -> usize {
    (LINE_SECONDS[LINES - 1] * sample_rate) as usize
}

/// The longest pre-delay at `sample_rate`, in samples.
fn longest_pre_delay(sample_rate: f32) -> usize {
    (MAX_PRE_DELAY_MS * 0.001 * sample_rate).round() as usize
}

/// The 8-point Hadamard transform, in place: three rounds of sums and differences.
fn hadamard(x: &mut [f32; LINES]) {
    let mut half = 1;
    while half < LINES {
        for start in (0..LINES).step_by(2 * half) {
            for i in start..start + half {
                let (a, b) = (x[i], x[i + half]);
                x[i] = a + b;
                x[i + half] = a - b;
            }
        }
        half *= 2;
    }
}

/// The reverb (MVP design §4.3): it puts out only the reverberation, as a return does.
#[derive(Clone, Debug)]
pub struct Reverb {
    fade: Fade<ReverbCoefficients>,
    /// The lines one after another, each `line_mask + 1` samples.
    lines: Box<[f32]>,
    line_mask: usize,
    /// Where the next sample goes in each line.
    line_write: usize,
    pre: Box<[f32]>,
    pre_mask: usize,
    pre_write: usize,
    /// Each line's low-pass state.
    damping: [f32; LINES],
    /// How many samples in a row the pre-delay, and every line, have been written values
    /// below [`QUIET_LEVEL`].
    pre_quiet: usize,
    line_quiet: usize,
}

impl Reverb {
    /// A reverb with lines and pre-delay long enough for the largest settings at
    /// `sample_rate`.
    pub fn new(sample_rate: f32, coefficients: ReverbCoefficients) -> Self {
        let line = line_capacity(longest_line(sample_rate));
        let pre = line_capacity(longest_pre_delay(sample_rate));
        Self {
            fade: Fade::new(coefficients, sample_rate),
            lines: vec![0.0; LINES * line].into_boxed_slice(),
            line_mask: line - 1,
            line_write: 0,
            pre: vec![0.0; pre].into_boxed_slice(),
            pre_mask: pre - 1,
            pre_write: 0,
            damping: [0.0; LINES],
            pre_quiet: pre,
            line_quiet: line,
        }
    }

    /// Fades to new coefficients over 20 ms: new lengths crossfade between the taps.
    pub fn set(&mut self, coefficients: ReverbCoefficients) {
        self.fade.set(coefficients);
    }

    /// Follows automation lanes of its decay time, damping and width (`None` for a
    /// setting no lane moves, which keeps `base`'s) through the next `samples` samples, or
    /// fades to them over 20 ms where a lane has `jump`ed ([`Fade::follow`]). Without
    /// lanes, it fades back to `base`'s.
    pub fn follow(
        &mut self,
        base: &ReverbCoefficients,
        lanes: [Option<f32>; 3],
        sample_rate: f32,
        samples: u32,
        jump: bool,
    ) {
        let patch = |c: &mut ReverbCoefficients| *c = base.lanes(c, lanes, sample_rate);
        self.fade.follow(samples, jump, patch);
    }

    /// Takes lanes' decay time, damping and width at once, as a first block does.
    pub fn take(&mut self, base: &ReverbCoefficients, lanes: [Option<f32>; 3], sample_rate: f32) {
        self.fade.take(|c| *c = base.lanes(c, lanes, sample_rate));
    }

    /// The coefficients it goes to, and whether a setting's fade is under way.
    #[cfg(test)]
    pub(crate) fn target(&self) -> (ReverbCoefficients, bool) {
        self.fade.target()
    }

    /// Forgets the signal, and lands on the latest coefficients at once.
    pub fn reset(&mut self) {
        self.fade.land();
        self.lines.fill(0.0);
        self.line_write = 0;
        self.pre.fill(0.0);
        self.pre_write = 0;
        self.damping = [0.0; LINES];
        self.pre_quiet = self.pre_mask + 1;
        self.line_quiet = self.line_mask + 1;
    }

    /// Whether its tail has died away: settled, with nothing louder than
    /// [`QUIET_LEVEL`] left anywhere in its pre-delay and lines.
    pub fn is_silent(&self) -> bool {
        self.fade.is_settled()
            && self.pre_quiet > self.pre_mask
            && self.line_quiet > self.line_mask
            && self.damping.iter().all(|s| s.abs() < QUIET_LEVEL)
    }

    /// Replaces a stereo block with its reverberation; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let norm = 1.0 / (LINES as f32).sqrt();
        let line_len = self.line_mask + 1;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.fade.next();
            let (from, to, t) = (&self.fade.from, &self.fade.to, self.fade.t);
            // Reads `delay` samples back from `write`, crossfading from the old tap.
            let tap = |line: &[f32], mask: usize, write: usize, old: u32, new: u32| {
                let now = line[write.wrapping_sub(new as usize) & mask];
                if old == new {
                    now
                } else {
                    lerp(line[write.wrapping_sub(old as usize) & mask], now, t)
                }
            };

            let fed = 0.5 * (*l + *r);
            self.pre[self.pre_write] = fed;
            if fed.abs() < QUIET_LEVEL {
                self.pre_quiet = self.pre_quiet.saturating_add(1);
            } else {
                self.pre_quiet = 0;
            }
            let input = tap(
                &self.pre,
                self.pre_mask,
                self.pre_write,
                from.pre_delay,
                to.pre_delay,
            );
            self.pre_write = (self.pre_write + 1) & self.pre_mask;

            let mut outs = [0.0; LINES];
            let mut back = [0.0; LINES];
            for (i, line) in self.lines.chunks_exact(line_len).enumerate() {
                let y = tap(
                    line,
                    self.line_mask,
                    self.line_write,
                    from.lengths[i],
                    to.lengths[i],
                );
                let pole = lerp(from.damping[i], to.damping[i], t);
                let state = &mut self.damping[i];
                *state = flush(y + pole * (*state - y));
                outs[i] = y;
                back[i] = lerp(from.gains[i], to.gains[i], t) * *state;
            }
            hadamard(&mut back);
            let mut quiet = true;
            for (line, back) in self.lines.chunks_exact_mut(line_len).zip(back) {
                let written = flush(norm * back + input);
                line[self.line_write] = written;
                quiet &= written.abs() < QUIET_LEVEL;
            }
            if quiet {
                self.line_quiet = self.line_quiet.saturating_add(1);
            } else {
                self.line_quiet = 0;
            }
            self.line_write = (self.line_write + 1) & self.line_mask;

            // Two rows of the Hadamard matrix: + − + − … and + + − − …
            let (mut side_l, mut side_r) = (0.0, 0.0);
            for (i, y) in outs.into_iter().enumerate() {
                side_l += if i.is_multiple_of(2) { y } else { -y };
                side_r += if i % 4 < 2 { y } else { -y };
            }
            let (side_l, side_r) = (norm * side_l, norm * side_r);
            let mid = 0.5 * (side_l + side_r);
            let spread = 0.5 * (side_l - side_r) * lerp(from.width, to.width, t);
            *l = mid + spread;
            *r = mid - spread;
        }
    }
}
