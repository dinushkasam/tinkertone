//! The rotary speaker (v0.5 design §3, D40), first in a track's strip. Its input, summed
//! to mono as a real cabinet's is, splits at a crossover between a horn, for the highs,
//! and a drum, for the lows. Each turns at its own rate, slow or fast, and speeds up or
//! slows down between the two at its own pace, the drum the other way round and slower to
//! change, as a real one does. Two microphones hear each rotor: louder as it faces one,
//! and nearer, so its sound comes sooner, which moves the pitch as it turns (Doppler).
//! The microphones' angle apart makes the stereo.

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use super::eq::{Running, State, butterworth};
use super::{Fade, lerp, line_capacity};

/// The deepest Doppler a voicing may ask for, in ms: it sizes the delay lines.
const MAX_DOPPLER_MS: f32 = 1.0;
/// Which way each rotor turns: the horn one way, the drum the other.
const TURN: [f32; 2] = [1.0, -1.0];

/// The rotary speaker's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RotaryParams {
    pub on: bool,
    /// Turning fast (tremolo) rather than slow (chorale).
    pub fast: bool,
}

/// How a rotor turns and sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotor {
    /// Turns a second, slow and fast.
    pub slow_hz: f32,
    pub fast_hz: f32,
    /// Seconds to go from slow to fast, and from fast to slow, the rate changing evenly.
    pub up_s: f32,
    pub down_s: f32,
    /// How far its level falls facing away from a microphone, as a share of facing it,
    /// below 1.
    pub level_depth: f32,
    /// How much sooner its sound arrives facing a microphone than side on, and later
    /// facing away, in ms; at most 1.
    pub doppler_ms: f32,
}

/// A rotary speaker's sound: its horn and drum, where they split, and how far apart the
/// microphones are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voicing {
    pub horn: Rotor,
    pub drum: Rotor,
    pub crossover_hz: f32,
    /// The angle between the microphones, in degrees: 180 on opposite sides.
    pub mic_spread_deg: f32,
}

impl Default for Voicing {
    /// The voicing chosen by ear (T24.3): a horn at 0.83 and 6.7 turns a second and a
    /// drum at 0.7 and 5.8, as Leslie's 122 is usually given, split at 800 Hz and heard
    /// from either side.
    ///
    /// Frozen once released: songs save only `on` and `fast`, so a change here would
    /// change every song that uses the rotary. Another voicing needs a saved setting of
    /// its own and a new file version.
    fn default() -> Self {
        Self {
            horn: Rotor {
                slow_hz: 0.83,
                fast_hz: 6.7,
                up_s: 0.9,
                down_s: 1.2,
                level_depth: 0.55,
                doppler_ms: 0.35,
            },
            drum: Rotor {
                slow_hz: 0.7,
                fast_hz: 5.8,
                up_s: 4.0,
                down_s: 5.0,
                level_depth: 0.35,
                doppler_ms: 0.15,
            },
            crossover_hz: 800.0,
            mic_spread_deg: 180.0,
        }
    }
}

/// A rotor's coefficients at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RotorCoefficients {
    /// Turns a sample, slow and fast.
    slow: f64,
    fast: f64,
    /// How much the rate changes a sample, speeding up and slowing down.
    up: f64,
    down: f64,
    /// Its gain at a microphone is `swing × facing` above 1, where `facing` is the cosine
    /// of the angle between them, so it averages 1 over a turn.
    swing: f32,
    /// Its sound reaches a microphone `middle − doppler × facing` samples late.
    middle: f32,
    doppler: f32,
}

impl RotorCoefficients {
    fn new(rotor: &Rotor, sample_rate: f32) -> Self {
        let per_sample = |hz: f32| f64::from(hz) / f64::from(sample_rate);
        let change = (rotor.fast_hz - rotor.slow_hz).abs();
        let step =
            |s: f32| per_sample(change) / (f64::from(s.max(0.0)) * f64::from(sample_rate)).max(1.0);
        let depth = rotor.level_depth.clamp(0.0, 0.99);
        let doppler = rotor.doppler_ms.clamp(0.0, MAX_DOPPLER_MS) * 1e-3 * sample_rate;
        Self {
            slow: per_sample(rotor.slow_hz),
            fast: per_sample(rotor.fast_hz),
            up: step(rotor.up_s),
            down: step(rotor.down_s),
            swing: 0.5 * depth / (1.0 - 0.5 * depth),
            // Two samples' margin keeps the interpolation's newest sample written.
            middle: doppler + 2.0,
            doppler,
        }
    }
}

/// [`Rotary`] coefficients for one setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryCoefficients {
    on: bool,
    /// 0 slow, 1 fast.
    speed: f32,
    /// The horn's, then the drum's.
    rotors: [RotorCoefficients; 2],
    /// The left and right microphones' directions, as each angle's cosine and sine.
    mics: [[f32; 2]; 2],
    low: Running,
    high: Running,
}

impl RotaryCoefficients {
    /// The coefficients for `params` in the app's voicing.
    pub fn new(params: RotaryParams, sample_rate: f32) -> Self {
        Self::voiced(params, &Voicing::default(), sample_rate)
    }

    /// The coefficients for `params` in `voicing`.
    pub fn voiced(params: RotaryParams, voicing: &Voicing, sample_rate: f32) -> Self {
        let half = voicing.mic_spread_deg.to_radians() / 2.0;
        let mic = |angle: f32| [angle.cos(), angle.sin()];
        Self {
            on: params.on,
            speed: if params.fast { 1.0 } else { 0.0 },
            rotors: [&voicing.horn, &voicing.drum].map(|r| RotorCoefficients::new(r, sample_rate)),
            mics: [mic(half), mic(-half)],
            low: butterworth(voicing.crossover_hz, sample_rate, false),
            high: butterworth(voicing.crossover_hz, sample_rate, true),
        }
    }

    /// Each rotor's rate at speed `speed` (0 slow, 1 fast), in turns a sample.
    fn rates_at(&self, speed: f32) -> [f64; 2] {
        let speed = f64::from(speed);
        self.rotors.map(|r| r.slow + (r.fast - r.slow) * speed)
    }

    /// Each rotor's rate at its set speed, in turns a sample.
    fn rates(&self) -> [f64; 2] {
        self.rates_at(self.speed)
    }
}

/// The rotary speaker. Settled off, it leaves the signal alone. Switching it on or off
/// fades over 20 ms; switching its speed changes each rotor's rate evenly over that
/// rotor's time, its angle never jumping, so neither clicks.
#[derive(Clone, Debug)]
pub struct Rotary {
    /// How much of its sound replaces its input: 1 on, 0 off.
    wet: Fade<f32>,
    c: RotaryCoefficients,
    /// The speed an automation lane sets in place of the coefficients', if one does.
    lane: Option<f32>,
    /// Each rotor's rate, in turns a sample, and its direction, as its angle's cosine and
    /// sine: turned on a little each sample rather than worked out afresh, as two sines
    /// and cosines a sample would cost more than everything else it does.
    rates: [f64; 2],
    directions: [[f64; 2]; 2],
    /// The crossover, a Linkwitz–Riley pair: two low-passes, then two high-passes.
    split: [State; 4],
    /// The horn's and the drum's sound, newest at `pos`.
    lines: [Box<[f32]>; 2],
    pos: usize,
    /// Samples since anything but silence went into the lines.
    quiet: usize,
}

impl Rotary {
    /// Allocates its lines for the deepest Doppler at `sample_rate`.
    pub fn new(sample_rate: f32, coefficients: RotaryCoefficients) -> Self {
        let longest = (2.0 * MAX_DOPPLER_MS * 1e-3 * sample_rate).ceil() as usize + 4;
        let line = || vec![0.0; line_capacity(longest)].into_boxed_slice();
        Self {
            wet: Fade::new(if coefficients.on { 1.0 } else { 0.0 }, sample_rate),
            c: coefficients,
            lane: None,
            rates: coefficients.rates(),
            directions: [[1.0, 0.0]; 2],
            split: [State::default(); 4],
            lines: [line(), line()],
            pos: 0,
            quiet: usize::MAX,
        }
    }

    /// Switches it on or off over 20 ms, and its speed over each rotor's time. Switched
    /// on, it starts from silence, turning at its speed.
    pub fn set(&mut self, coefficients: RotaryCoefficients) {
        if self.is_off() && coefficients.on {
            self.rates = coefficients.rates_at(self.lane.unwrap_or(coefficients.speed));
            self.clear();
        }
        self.c = coefficients;
        self.wet.set(if coefficients.on { 1.0 } else { 0.0 });
    }

    /// Forgets the signal, and lands on the latest coefficients at once, turning at its
    /// speed.
    pub fn reset(&mut self) {
        self.wet.land();
        self.rates = self.c.rates_at(self.speed());
        self.clear();
    }

    /// The speed it turns toward: its lane's, or its setting's.
    fn speed(&self) -> f32 {
        self.lane.unwrap_or(self.c.speed)
    }

    /// Turns toward `speed` (0 slow, 1 fast) from an automation lane, in place of its
    /// setting, or back toward its setting for `None`. The rotors speed up and slow down
    /// to it at their own pace, as they do when it is switched, so a lane can never
    /// make them jump.
    pub fn follow(&mut self, speed: Option<f32>) {
        self.lane = speed.map(|s| s.clamp(0.0, 1.0));
    }

    /// Whether its rotors turn at the speed it turns toward, both there.
    #[cfg(test)]
    pub(crate) fn turns_at_its_speed(&self) -> bool {
        self.rates == self.c.rates_at(self.speed())
    }

    /// The speed its lane sets, if one does.
    #[cfg(test)]
    pub(crate) fn lane(&self) -> Option<f32> {
        self.lane
    }

    /// Takes a lane's speed at once, rotors turning at it, as a first block does.
    pub fn take(&mut self, speed: f32) {
        self.follow(Some(speed));
        self.rates = self.c.rates_at(self.speed());
    }

    fn clear(&mut self) {
        self.split = [State::default(); 4];
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.quiet = usize::MAX;
    }

    /// Whether it is settled off, so it passes its input untouched.
    fn is_off(&self) -> bool {
        self.wet.is_idle() && self.wet.to == 0.0
    }

    /// Whether silence in would give silence out and leave its sound as it is: settled,
    /// and off or with nothing left in its lines. The rotors turn on in [`Rotary::skip`].
    pub fn is_silent(&self) -> bool {
        self.is_off() || (self.wet.is_idle() && self.quiet >= self.lines[0].len())
    }

    /// Turns the rotors on through `samples` samples of silence.
    pub fn skip(&mut self, samples: u32) {
        if self.is_off() {
            return;
        }
        for _ in 0..samples {
            self.turn();
        }
        self.quiet = self.quiet.saturating_add(samples as usize);
    }

    /// Moves each rotor's rate a sample toward its speed, and its direction on by it.
    fn turn(&mut self) {
        let targets = self.c.rates_at(self.speed());
        for (k, r) in self.c.rotors.iter().enumerate() {
            let (rate, target) = (self.rates[k], targets[k]);
            self.rates[k] = if rate < target {
                (rate + r.up).min(target)
            } else {
                (rate - r.down).max(target)
            };
            // Under a thousandth of a turn a sample, where these series are exact to
            // well past f64's precision.
            let step = TAU * self.rates[k];
            let square = step * step;
            let (cos, sin) = (1.0 - 0.5 * square, step * (1.0 - square / 6.0));
            let [x, y] = self.directions[k];
            let (x, y) = (x * cos - y * sin, x * sin + y * cos);
            // One Newton step for 1/|v| keeps it on the unit circle as rounding builds up.
            let norm = 1.5 - 0.5 * (x * x + y * y);
            self.directions[k] = [x * norm, y * norm];
        }
    }

    /// Plays a stereo block through it in place; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.is_off() {
                // Settled off: the rest of the block passes as it is.
                return;
            }
            self.wet.next();
            let wet = lerp(self.wet.from, self.wet.to, self.wet.t);
            let c = &self.c;
            let mono = 0.5 * (*l + *r);
            let [a, b, d, e] = &mut self.split;
            let low = b.tick(&c.low, a.tick(&c.low, mono));
            let high = e.tick(&c.high, d.tick(&c.high, mono));
            let mask = self.lines[0].len() - 1;
            self.pos = (self.pos + 1) & mask;
            self.lines[0][self.pos] = high;
            self.lines[1][self.pos] = low;
            self.quiet = if high == 0.0 && low == 0.0 {
                self.quiet.saturating_add(1)
            } else {
                0
            };
            self.turn();
            let mut out = [0.0_f32; 2];
            for (k, rotor) in self.c.rotors.iter().enumerate() {
                let [cos, sin] = self.directions[k].map(|v| v as f32);
                for (o, [mc, ms]) in out.iter_mut().zip(self.c.mics) {
                    let facing = cos * mc + TURN[k] * sin * ms;
                    let delay = rotor.middle - rotor.doppler * facing;
                    let gain = 1.0 + rotor.swing * facing;
                    *o += gain * read(&self.lines[k], self.pos, delay);
                }
            }
            *l = lerp(*l, out[0], wet);
            *r = lerp(*r, out[1], wet);
        }
        // Its tail has ended: from here the lines take exact zeros.
        if self.split.iter().all(State::is_quiet) {
            self.split = [State::default(); 4];
        }
    }
}

/// `line`'s sound `delay` samples (at least 1) before its newest, at `pos`: a cubic
/// Hermite curve through the four samples around it, smooth enough for the highs to
/// bend in pitch without roughness.
fn read(line: &[f32], pos: usize, delay: f32) -> f32 {
    let mask = line.len() - 1;
    let whole = delay as usize;
    let t = delay - whole as f32;
    let at = |back: usize| line[pos.wrapping_sub(back) & mask];
    let (y0, y1, y2, y3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + y1
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const RATE: f32 = 48_000.0;

    fn coefficients(on: bool, fast: bool) -> RotaryCoefficients {
        RotaryCoefficients::new(RotaryParams { on, fast }, RATE)
    }

    /// The left side of `samples` samples of `signal` (by sample) played through
    /// `rotary` in 32-sample blocks, `before` called with each block's first sample.
    fn play(
        rotary: &mut Rotary,
        signal: impl Fn(usize) -> f32,
        samples: usize,
        mut before: impl FnMut(&mut Rotary, usize),
    ) -> Vec<f32> {
        let mut out = Vec::with_capacity(samples);
        for start in (0..samples).step_by(32) {
            before(rotary, start);
            let mut l: Vec<f32> = (start..start + 32).map(&signal).collect();
            let mut r = l.clone();
            rotary.process(&mut l, &mut r);
            out.extend(l);
        }
        out
    }

    fn sine(hz: f32) -> impl Fn(usize) -> f32 {
        move |n| 0.5 * (TAU * hz * n as f32 / RATE).sin()
    }

    /// The samples at which the level of `out`, a sine at `hz` whose period is a whole
    /// number of samples, rises through the middle of its range: once a turn.
    fn turns(out: &[f32], hz: f32) -> Vec<f64> {
        let window = (2.0 * RATE / hz).round() as usize;
        let power: Vec<f32> = out
            .windows(window)
            .map(|w| w.iter().map(|x| x * x).sum::<f32>())
            .collect();
        let settled = &power[window..];
        let (lo, hi) = settled
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        let (middle, margin) = (0.5 * (lo + hi), 0.1 * (hi - lo));
        let mut armed = false;
        let mut times = Vec::new();
        for (n, pair) in settled.windows(2).enumerate() {
            if pair[1] < middle - margin {
                armed = true;
            } else if armed && pair[0] < middle && pair[1] >= middle {
                let t = (middle - pair[0]) / (pair[1] - pair[0]);
                times.push((n + window) as f64 + f64::from(t));
                armed = false;
            }
        }
        times
    }

    /// A sine in the horn's band, and one in the drum's, each a whole number of samples
    /// long.
    const HORN_HZ: f32 = 3_000.0;
    const DRUM_HZ: f32 = 150.0;

    #[test]
    fn both_speeds_turn_at_their_rates() {
        let voicing = Voicing::default();
        for fast in [false, true] {
            for (rotor, hz) in [(voicing.horn, HORN_HZ), (voicing.drum, DRUM_HZ)] {
                let mut rotary = Rotary::new(RATE, coefficients(true, fast));
                let out = play(&mut rotary, sine(hz), 8 * RATE as usize, |_, _| {});
                let t = turns(&out, hz);
                let measured = (t.len() - 1) as f64 / (t[t.len() - 1] - t[0]) * f64::from(RATE);
                let wanted = f64::from(if fast { rotor.fast_hz } else { rotor.slow_hz });
                assert!(
                    (measured / wanted - 1.0).abs() < 0.01,
                    "{hz} Hz, fast {fast}: {measured} turns a second, not {wanted}"
                );
            }
        }
    }

    #[test]
    fn switching_speed_changes_each_rotor_evenly_over_its_set_time() {
        let voicing = Voicing::default();
        for (rotor, hz) in [(voicing.horn, HORN_HZ), (voicing.drum, DRUM_HZ)] {
            let rate = RATE as usize;
            // Slow for 4 s, fast from then until 3 s after it gets there, then slow
            // again until 6 s after that.
            let to_fast = 4 * rate;
            let to_slow = to_fast + ((rotor.up_s + 3.0) * RATE) as usize / 32 * 32;
            let end = to_slow + ((rotor.down_s + 6.0) * RATE) as usize;
            let mut rotary = Rotary::new(RATE, coefficients(true, false));
            let out = play(&mut rotary, sine(hz), end, |rotary, start| {
                if start == to_fast || start == to_slow {
                    rotary.set(coefficients(true, start == to_fast));
                }
            });
            let measured = turns(&out, hz);

            // Where the rotor should be: its rate in turns a second moving in a straight
            // line between its speeds over the set times.
            let (slow, fast) = (f64::from(rotor.slow_hz), f64::from(rotor.fast_hz));
            let mut hz_now = slow;
            let mut turned = vec![0.0_f64; end];
            for n in 1..end {
                let dt = 1.0 / f64::from(RATE);
                hz_now = if n >= to_slow {
                    (hz_now - (fast - slow) / f64::from(rotor.down_s) * dt).max(slow)
                } else if n >= to_fast {
                    (hz_now + (fast - slow) / f64::from(rotor.up_s) * dt).min(fast)
                } else {
                    slow
                };
                turned[n] = turned[n - 1] + hz_now * dt;
            }
            // From the last turn before the switch, each later one should come a whole
            // turn on, when the rotor has turned that far.
            let first = measured.iter().rposition(|&t| t < to_fast as f64).unwrap();
            let start = turned[measured[first] as usize];
            for (k, &t) in measured[first..].iter().enumerate() {
                let due = turned.partition_point(|&x| x < start + k as f64);
                let late = (t - due as f64) / f64::from(RATE);
                assert!(
                    late.abs() < 0.01,
                    "{hz} Hz: turn {k} came {late} s from where the set times put it"
                );
            }
            assert!(measured.len() - first > 20, "{hz} Hz: too few turns");
        }
    }

    #[test]
    fn switching_it_on_off_or_its_speed_never_clicks() {
        // A low note for the drum and a quieter high one for the horn.
        let signal = |n: usize| sine(100.0)(n) * 0.8 + sine(1_200.0)(n) * 0.2;
        let second = (RATE as usize) / 32 * 32;
        let switches = [
            (1, true, false),
            (3, true, true),
            (4, true, false),
            (7, false, false),
        ];
        let mut rotary = Rotary::new(RATE, coefficients(false, false));
        let out = play(&mut rotary, signal, 8 * second, |rotary, start| {
            for (s, on, fast) in switches {
                if start == s * second {
                    rotary.set(coefficients(on, fast));
                }
            }
        });
        // The largest second difference: a click is a sudden step or kink.
        let kink = |range: std::ops::Range<usize>| {
            out[range]
                .windows(3)
                .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
                .fold(0.0_f32, f32::max)
        };
        // Steady and on, turning slow through a whole turn of both rotors.
        let steady = kink(second + second / 10..3 * second);
        for (s, ..) in switches {
            let around = kink(s * second - 32..s * second + second / 10);
            assert!(
                around < 1.5 * steady,
                "a click at {s} s: {around} against {steady}"
            );
        }
    }

    #[test]
    fn off_it_leaves_the_sound_untouched() {
        let input: Vec<f32> = (0..4_800)
            .map(|i| ((i * 37) % 101) as f32 / 50.0 - 1.0)
            .collect();
        let untouched = |rotary: &mut Rotary| {
            let mut l = input.clone();
            let mut r: Vec<f32> = input.iter().rev().copied().collect();
            let right = r.clone();
            rotary.process(&mut l, &mut r);
            l == input && r == right
        };
        let mut rotary = Rotary::new(RATE, coefficients(false, true));
        assert!(untouched(&mut rotary), "off from the start");
        rotary.set(coefficients(true, true));
        assert!(!untouched(&mut rotary), "on");
        rotary.set(coefficients(false, true));
        assert!(!untouched(&mut rotary), "fading out");
        assert!(untouched(&mut rotary), "off once faded out");
    }
}
