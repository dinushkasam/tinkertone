//! The limiter: a look-ahead peak limiter that never lets a sample past its ceiling.
//!
//! For each sample it works out the gain that would bring the louder side down to the
//! ceiling (at most 1). A release lets that gain recover, never above what the sample
//! needs. The lowest gain over the look-ahead window, averaged over the same window,
//! then ramps down in a straight line before each peak and lands, at the latest, on the
//! peak's own gain as the peak comes out of the delay. The average sums gains in fixed
//! point, rounded down, so rounding can never lift it above the gain a peak needs.

use serde::{Deserialize, Serialize};

use super::{Fade, db_to_gain, lerp};

/// How far the limiter looks ahead, in seconds: its latency.
pub const LOOK_AHEAD_SECONDS: f32 = 0.002;
/// The time constant in which a gain reduction recovers, in seconds.
const RELEASE_SECONDS: f32 = 0.1;
/// Gains are summed as multiples of 2⁻²⁴, exact in an f32 below 1.
const FIXED_ONE: f32 = 16_777_216.0;

/// The limiter's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimiterParams {
    /// The highest sample level that comes out, in dBFS.
    pub ceiling_db: f32,
}

impl Default for LimiterParams {
    /// A ceiling of −1 dBFS.
    fn default() -> Self {
        Self { ceiling_db: -1.0 }
    }
}

/// [`Limiter`] coefficients for one setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterCoefficients {
    ceiling: f32,
    /// How much of the gain reduction stays each sample as it recovers.
    release: f32,
}

impl LimiterCoefficients {
    pub fn new(params: LimiterParams, sample_rate: f32) -> Self {
        Self {
            ceiling: db_to_gain(params.ceiling_db),
            release: (-1.0 / (RELEASE_SECONDS * sample_rate)).exp(),
        }
    }
}

/// The limiter (MVP design §4.3). Its output is its input delayed by
/// [`Limiter::latency`] samples, turned down only where a sample would pass the ceiling
/// as it was when the sample came in.
#[derive(Clone, Debug)]
pub struct Limiter {
    fade: Fade<LimiterCoefficients>,
    running: LimiterCoefficients,
    /// The look-ahead in samples; the window is a sample longer.
    latency: usize,
    /// The input, left and right, delayed by `latency`.
    delay: [Box<[f32]>; 2],
    /// Where the next sample goes in `delay` and `box_gains`.
    pos: usize,
    /// The released gain, at most what the last sample needed.
    released: f32,
    /// The window's lowest released gains: rising gains from the oldest, each with the
    /// sample count it came at.
    minima: Box<[(u64, f32)]>,
    minima_head: usize,
    minima_len: usize,
    /// Samples taken in.
    count: u64,
    /// The window's lowest gains in fixed point, and their sum.
    box_gains: Box<[u32]>,
    box_sum: u64,
    /// The lowest gain a sample came out with in the last block processed.
    lowest: f32,
}

impl Limiter {
    /// A limiter looking [`LOOK_AHEAD_SECONDS`] ahead at `sample_rate`.
    pub fn new(sample_rate: f32, coefficients: LimiterCoefficients) -> Self {
        let latency = (LOOK_AHEAD_SECONDS * sample_rate).round() as usize;
        let window = latency + 1;
        let mut limiter = Self {
            fade: Fade::new(coefficients, sample_rate),
            running: coefficients,
            latency,
            delay: [
                vec![0.0; window].into_boxed_slice(),
                vec![0.0; window].into_boxed_slice(),
            ],
            pos: 0,
            released: 1.0,
            minima: vec![(0, 1.0); window].into_boxed_slice(),
            minima_head: 0,
            minima_len: 0,
            count: 0,
            box_gains: vec![0; window].into_boxed_slice(),
            box_sum: 0,
            lowest: 1.0,
        };
        limiter.reset();
        limiter
    }

    /// Fades to new coefficients over 20 ms.
    pub fn set(&mut self, coefficients: LimiterCoefficients) {
        self.fade.set(coefficients);
    }

    /// Forgets the signal, and lands on the latest coefficients at once.
    pub fn reset(&mut self) {
        self.fade.land();
        self.running = self.fade.to;
        for side in &mut self.delay {
            side.fill(0.0);
        }
        self.pos = 0;
        self.released = 1.0;
        self.minima_head = 0;
        self.minima_len = 0;
        self.count = 0;
        self.box_gains.fill(FIXED_ONE as u32);
        self.box_sum = u64::from(FIXED_ONE as u32) * self.box_gains.len() as u64;
        self.lowest = 1.0;
    }

    /// How many samples late the input comes out.
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// The deepest gain reduction in the last block processed, in dB: 0 or more.
    pub fn gain_reduction_db(&self) -> f32 {
        20.0 * self.lowest.recip().log10()
    }

    /// Limits a stereo block in place; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let window = self.latency + 1;
        self.lowest = 1.0;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.fade.next() {
                let (from, to, t) = (&self.fade.from, &self.fade.to, self.fade.t);
                self.running = LimiterCoefficients {
                    ceiling: lerp(from.ceiling, to.ceiling, t),
                    release: lerp(from.release, to.release, t),
                };
            }
            let ceiling = self.running.ceiling;
            let peak = l.abs().max(r.abs());
            let mut needed = 1.0_f32;
            if peak > ceiling {
                needed = ceiling / peak;
                // Rounding could leave the peak a hair above the ceiling.
                while peak * needed > ceiling {
                    needed = needed.next_down();
                }
            }
            // Gain reduction recovers, but never past what this sample needs.
            self.released = (1.0 - (1.0 - self.released) * self.running.release).min(needed);

            // The window's minimum, from a queue of rising gains: the oldest leaves once
            // it falls out of the window, and each new gain drops those not below it.
            let cap = self.minima.len();
            if self.minima_len > 0 && self.minima[self.minima_head].0 + window as u64 <= self.count
            {
                self.minima_head = (self.minima_head + 1) % cap;
                self.minima_len -= 1;
            }
            while self.minima_len > 0 {
                let back = (self.minima_head + self.minima_len - 1) % cap;
                if self.minima[back].1 < self.released {
                    break;
                }
                self.minima_len -= 1;
            }
            let back = (self.minima_head + self.minima_len) % cap;
            self.minima[back] = (self.count, self.released);
            self.minima_len += 1;
            let lowest = self.minima[self.minima_head].1;
            self.count += 1;

            // Averaged over the window, rounded down.
            let fixed = (lowest * FIXED_ONE) as u32;
            self.box_sum = self.box_sum - u64::from(self.box_gains[self.pos]) + u64::from(fixed);
            self.box_gains[self.pos] = fixed;
            let gain = (self.box_sum as f64 / (f64::from(FIXED_ONE) * window as f64)) as f32;
            self.lowest = self.lowest.min(gain);

            let (xl, xr) = (*l, *r);
            let [delay_l, delay_r] = &mut self.delay;
            delay_l[self.pos] = xl;
            delay_r[self.pos] = xr;
            let out = (self.pos + 1) % window;
            *l = delay_l[out] * gain;
            *r = delay_r[out] * gain;
            self.pos = out;
        }
    }
}
