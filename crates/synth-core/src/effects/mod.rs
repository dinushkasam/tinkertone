//! The mixer's effects (MVP design §4.3): rotary speaker, EQ, compressor, reverb, delay and
//! limiter, each a stereo processor that works in place.
//!
//! Each effect has three parts:
//!
//! - small `Copy` parameters, as the UI shows them;
//! - `Copy` coefficients worked out from them on the UI thread, so the audio thread does
//!   no trigonometry;
//! - the processor, which allocates all its memory when it is built and never in
//!   `process`.
//!
//! A processor built with coefficients uses them at once. Coefficients given later with
//! `set` fade in over [`GLIDE_SECONDS`], so changing a setting never clicks; any that
//! arrive during a fade wait for it to end, and the latest of them fades in next.
//! Feedback paths flush values below [`DENORMAL_FLOOR`] to zero, so tails end in silence
//! rather than in the CPU's slow subnormal numbers.
//!
//! Each processor also says when it can be left out. A rotary speaker settled off, a
//! settled flat EQ, and a compressor with nothing to do, pass their input untouched. `is_silent` says when a processor's
//! tail has ended, so the engine can stop running it until it is fed again; an EQ,
//! reverb or delay counts as silent once nothing it holds is louder than [`QUIET_LEVEL`]
//! (the EQ and the delay then forget what they hold; the delay counts only what its
//! taps reach).

mod compressor;
mod delay;
mod eq;
mod limiter;
mod reverb;
mod rotary;

pub use compressor::{Compressor, CompressorCoefficients, CompressorParams};
pub use delay::{Delay, DelayCoefficients, DelayParams, DelayTime, MAX_DELAY_SECONDS};
pub use eq::{Eq, EqCoefficients, EqParams, LowCut, Peak, Shelf};
pub use limiter::{LOOK_AHEAD_SECONDS, Limiter, LimiterCoefficients, LimiterParams};
pub use reverb::{MAX_PRE_DELAY_MS, Reverb, ReverbCoefficients, ReverbParams};
pub use rotary::{Rotary, RotaryCoefficients, RotaryParams, Rotor, Voicing};

use crate::engine::GLIDE_SECONDS;

/// Feedback paths, and the voices' filters and partials, set values smaller than this to
/// zero (MVP design §4.3).
pub const DENORMAL_FLOOR: f32 = 1e-20;

/// −140 dBFS: an EQ, reverb or delay holding nothing louder counts as silent, so its tail
/// ends long before its feedback would reach [`DENORMAL_FLOOR`].
pub const QUIET_LEVEL: f32 = 1e-7;

/// `x`, or zero if it is smaller than [`DENORMAL_FLOOR`].
pub(crate) fn flush(x: f32) -> f32 {
    if x.abs() < DENORMAL_FLOOR { 0.0 } else { x }
}

/// The value a fraction `t` of the way from `a` to `b`: exactly `a` when they are equal.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Decibels as a gain.
fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// A capacity for a delay line holding up to `samples` samples of history: a power of
/// two, so positions wrap with a mask.
fn line_capacity(samples: usize) -> usize {
    (samples + 1).next_power_of_two()
}

/// A processor's coefficients fading from one set to the next, a sample at a time.
#[derive(Clone, Copy, Debug)]
struct Fade<C> {
    /// The set fading out; the same as `to` once the fade ends.
    from: C,
    /// The set fading in.
    to: C,
    /// How far the fade has gone, from 0 (all `from`) towards 1.
    t: f32,
    /// The latest set given during the fade, which fades in next.
    pending: Option<C>,
    /// Samples until the fade ends.
    remaining: u32,
    /// Samples in a fade.
    len: u32,
}

impl<C: Copy + PartialEq> Fade<C> {
    fn new(value: C, sample_rate: f32) -> Self {
        Self {
            from: value,
            to: value,
            t: 0.0,
            pending: None,
            remaining: 0,
            len: ((GLIDE_SECONDS * sample_rate).round() as u32).max(1),
        }
    }

    /// Whether no fade is under way.
    fn is_idle(&self) -> bool {
        self.remaining == 0
    }

    /// Fades to `value`, at once, or once the fade under way ends.
    fn set(&mut self, value: C) {
        if self.remaining > 0 {
            self.pending = (value != self.to).then_some(value);
        } else if value != self.to {
            self.to = value;
            self.remaining = self.len;
        }
    }

    /// Fades from the set in place to `value`, even an equal one, at once: any fade under
    /// way ends where it is.
    fn start(&mut self, value: C) {
        *self = Self {
            from: self.to,
            to: value,
            t: 0.0,
            pending: None,
            remaining: self.len,
            len: self.len,
        };
    }

    /// Ends any fade on the latest set given.
    fn land(&mut self) {
        let latest = self.pending.take().unwrap_or(self.to);
        *self = Self {
            from: latest,
            to: latest,
            t: 0.0,
            pending: None,
            remaining: 0,
            len: self.len,
        };
    }

    /// Moves the fade on a sample. Returns whether the mix of `from` and `to` changed.
    fn next(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            self.from = self.to;
            self.t = 0.0;
            if let Some(next) = self.pending.take() {
                self.to = next;
                self.remaining = self.len;
            }
        } else {
            self.t = (self.len - self.remaining) as f32 / self.len as f32;
        }
        true
    }
}
