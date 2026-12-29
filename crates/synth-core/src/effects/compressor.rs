//! The compressor: a soft-knee gain curve, and a peak detector smoothing the gain
//! reduction in dB with separate attack and release (Giannoulis, Massberg and Reiss,
//! "Digital dynamic range compressor design", 2012). Both sides share one gain, from the
//! louder of the two, so the stereo image stays put.

use serde::{Deserialize, Serialize};

use super::{Fade, db_to_gain, flush, lerp};

/// The level silence is taken to have, in dB.
const FLOOR_DB: f32 = -200.0;

/// The compressor's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompressorParams {
    /// Where the gain curve bends, in dBFS, in the middle of the knee.
    pub threshold_db: f32,
    /// How many dB above the threshold go in for each one that comes out: at least 1,
    /// and may be infinite.
    pub ratio: f32,
    /// The knee's width in dB, centred on the threshold; 0 for a hard knee.
    pub knee_db: f32,
    /// The time constant in which the gain reduction rises 63 % of the way to a higher
    /// value.
    pub attack_ms: f32,
    /// The time constant in which it falls 63 % of the way to a lower one.
    pub release_ms: f32,
    /// Gain after compression, in dB.
    pub makeup_db: f32,
}

impl Default for CompressorParams {
    /// A moderate setting: 4:1 from −18 dBFS with a 6 dB knee, 10 ms attack, 100 ms
    /// release and no make-up gain.
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            makeup_db: 0.0,
        }
    }
}

/// [`Compressor`] coefficients for one setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompressorCoefficients {
    threshold_db: f32,
    /// `1 − 1 / ratio`: the share of each dB above the threshold taken away.
    slope: f32,
    knee_db: f32,
    makeup_db: f32,
    /// How much of the gain reduction stays each sample while it rises, and while it
    /// falls.
    attack: f32,
    release: f32,
}

impl CompressorCoefficients {
    pub fn new(params: CompressorParams, sample_rate: f32) -> Self {
        let pole = |ms: f32| {
            let samples = ms.max(0.0) * 0.001 * sample_rate;
            if samples > 0.0 {
                (-1.0 / samples).exp()
            } else {
                0.0
            }
        };
        Self {
            threshold_db: params.threshold_db,
            slope: 1.0 - 1.0 / params.ratio.max(1.0),
            knee_db: params.knee_db.max(0.0),
            makeup_db: params.makeup_db,
            attack: pole(params.attack_ms),
            release: pole(params.release_ms),
        }
    }

    fn between(from: &Self, to: &Self, t: f32) -> Self {
        Self {
            threshold_db: lerp(from.threshold_db, to.threshold_db, t),
            slope: lerp(from.slope, to.slope, t),
            knee_db: lerp(from.knee_db, to.knee_db, t),
            makeup_db: lerp(from.makeup_db, to.makeup_db, t),
            attack: lerp(from.attack, to.attack, t),
            release: lerp(from.release, to.release, t),
        }
    }

    /// The gain reduction the curve asks for at `level_db`, in dB: none below the knee,
    /// `slope` of each dB over the threshold above it, and a parabola joining the two
    /// with the same values and slopes.
    fn reduction_db(&self, level_db: f32) -> f32 {
        let over = level_db - self.threshold_db;
        if 2.0 * over <= -self.knee_db {
            0.0
        } else if 2.0 * over >= self.knee_db {
            self.slope * over
        } else {
            let into = over + 0.5 * self.knee_db;
            self.slope * into * into / (2.0 * self.knee_db)
        }
    }

    /// Whether it neither compresses nor adds gain.
    fn is_transparent(&self) -> bool {
        self.slope == 0.0 && self.makeup_db == 0.0
    }
}

/// The compressor (MVP design §4.3). Settled on settings that neither compress nor add
/// gain, with no gain reduction left, it leaves the signal alone without measuring it.
#[derive(Clone, Debug)]
pub struct Compressor {
    fade: Fade<CompressorCoefficients>,
    running: CompressorCoefficients,
    /// The smoothed gain reduction, in dB.
    reduction_db: f32,
}

impl Compressor {
    pub fn new(sample_rate: f32, coefficients: CompressorCoefficients) -> Self {
        Self {
            fade: Fade::new(coefficients, sample_rate),
            running: coefficients,
            reduction_db: 0.0,
        }
    }

    /// Fades to new coefficients over 20 ms.
    pub fn set(&mut self, coefficients: CompressorCoefficients) {
        self.fade.set(coefficients);
    }

    /// Follows automation lanes through the next `samples` samples, to `coefficients`
    /// worked out from them at the block's end, or fades there over 20 ms where a lane
    /// has `jump`ed ([`Fade::follow`]).
    pub fn follow(&mut self, coefficients: CompressorCoefficients, samples: u32, jump: bool) {
        self.fade.follow(samples, jump, |c| *c = coefficients);
        if self.fade.is_idle() {
            self.running = self.fade.to;
        }
    }

    /// Takes `coefficients` from lanes at once, as a first block does.
    pub fn take(&mut self, coefficients: CompressorCoefficients) {
        self.fade.take(|c| *c = coefficients);
        self.running = self.fade.to;
    }

    /// The coefficients it goes to, and whether a setting's fade is under way.
    #[cfg(test)]
    pub(crate) fn target(&self) -> (CompressorCoefficients, bool) {
        self.fade.target()
    }

    /// Forgets the signal, and lands on the latest coefficients at once.
    pub fn reset(&mut self) {
        self.fade.land();
        self.running = self.fade.to;
        self.reduction_db = 0.0;
    }

    /// The gain reduction after the last sample, in dB: 0 or more, make-up gain aside.
    pub fn gain_reduction_db(&self) -> f32 {
        self.reduction_db
    }

    /// Whether silence in would give silence out and leave it as it is: settled, with no
    /// gain reduction left.
    pub fn is_silent(&self) -> bool {
        self.fade.is_settled() && self.reduction_db == 0.0
    }

    /// Compresses a stereo block in place; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.is_silent() && self.fade.to.is_transparent() {
                // Nothing to do: the rest of the block passes as it is.
                return;
            }
            if self.fade.next() {
                self.running =
                    CompressorCoefficients::between(&self.fade.from, &self.fade.to, self.fade.t);
            }
            let c = &self.running;
            let peak = l.abs().max(r.abs());
            let level_db = if peak > 0.0 {
                (20.0 * peak.log10()).max(FLOOR_DB)
            } else {
                FLOOR_DB
            };
            let wanted = c.reduction_db(level_db);
            let keep = if wanted > self.reduction_db {
                c.attack
            } else {
                c.release
            };
            self.reduction_db = flush(wanted + keep * (self.reduction_db - wanted));
            let gain = db_to_gain(c.makeup_db - self.reduction_db);
            *l *= gain;
            *r *= gain;
        }
    }
}
