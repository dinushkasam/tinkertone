//! The effects' settings a lane can move while the song plays (v0.5 design §4): a
//! track's and the master's EQ bands and compressor, a track's rotary speed, and a
//! return's reverb decay, damping and width or delay feedback and high cut. The reverb's
//! size and pre-delay and the delay's time move delay lines, so no lane moves them.
//!
//! Settings felt on a log scale (frequencies, the peak's Q, the compressor's ratio,
//! attack and release, the reverb's decay) are held on their lines as log₂ of their
//! value, so a straight line between two points is a straight line on their knob, an
//! octave a beat sweeping as evenly at the top as at the bottom.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::Line;
use crate::effects::{EqParams, ReverbParams};
use crate::mix::{
    ATTACK_MS_RANGE, CompressorSettings, DECAY_S_RANGE, EQ_GAIN_DB_RANGE, FEEDBACK_RANGE,
    FREQ_HZ_RANGE, LOW_CUT_HZ_RANGE, MAKEUP_DB_RANGE, PEAK_Q_RANGE, RATIO_RANGE, RELEASE_MS_RANGE,
    THRESHOLD_DB_RANGE,
};

/// An effect setting a lane can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffectParam {
    LowCutHz,
    LowShelfHz,
    LowShelfDb,
    PeakHz,
    PeakDb,
    PeakQ,
    HighShelfHz,
    HighShelfDb,
    ThresholdDb,
    Ratio,
    AttackMs,
    ReleaseMs,
    MakeupDb,
    /// The rotary speaker's speed: 0 slow, 1 fast, and between them in between.
    RotarySpeed,
    DecayS,
    Damping,
    Width,
    Feedback,
    HighCutHz,
}

/// What a value's line holds: the value itself, or log₂ of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineScale {
    Linear,
    Log,
}

impl EffectParam {
    pub const COUNT: usize = 19;

    pub const ALL: [EffectParam; EffectParam::COUNT] = [
        EffectParam::LowCutHz,
        EffectParam::LowShelfHz,
        EffectParam::LowShelfDb,
        EffectParam::PeakHz,
        EffectParam::PeakDb,
        EffectParam::PeakQ,
        EffectParam::HighShelfHz,
        EffectParam::HighShelfDb,
        EffectParam::ThresholdDb,
        EffectParam::Ratio,
        EffectParam::AttackMs,
        EffectParam::ReleaseMs,
        EffectParam::MakeupDb,
        EffectParam::RotarySpeed,
        EffectParam::DecayS,
        EffectParam::Damping,
        EffectParam::Width,
        EffectParam::Feedback,
        EffectParam::HighCutHz,
    ];

    /// The EQ's, in its bands' order.
    pub const EQ: [EffectParam; 8] = [
        EffectParam::LowCutHz,
        EffectParam::LowShelfHz,
        EffectParam::LowShelfDb,
        EffectParam::PeakHz,
        EffectParam::PeakDb,
        EffectParam::PeakQ,
        EffectParam::HighShelfHz,
        EffectParam::HighShelfDb,
    ];

    /// The compressor's. Its knee stays put: it shapes the curve rather than moving it.
    pub const COMPRESSOR: [EffectParam; 5] = [
        EffectParam::ThresholdDb,
        EffectParam::Ratio,
        EffectParam::AttackMs,
        EffectParam::ReleaseMs,
        EffectParam::MakeupDb,
    ];

    /// A track's: its EQ, compressor and rotary speaker, the first of [`EffectParam::ALL`].
    pub const TRACK: usize = 14;
    /// The master's: its EQ and compressor, the first of [`EffectParam::ALL`].
    pub const MASTER: usize = 13;

    pub const REVERB: [EffectParam; 3] = [
        EffectParam::DecayS,
        EffectParam::Damping,
        EffectParam::Width,
    ];
    pub const DELAY: [EffectParam; 2] = [EffectParam::Feedback, EffectParam::HighCutHz];

    /// Its place in [`EffectParam::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Its name in files.
    pub fn key(self) -> &'static str {
        match self {
            EffectParam::LowCutHz => "low_cut_hz",
            EffectParam::LowShelfHz => "low_shelf_hz",
            EffectParam::LowShelfDb => "low_shelf_db",
            EffectParam::PeakHz => "peak_hz",
            EffectParam::PeakDb => "peak_db",
            EffectParam::PeakQ => "peak_q",
            EffectParam::HighShelfHz => "high_shelf_hz",
            EffectParam::HighShelfDb => "high_shelf_db",
            EffectParam::ThresholdDb => "threshold_db",
            EffectParam::Ratio => "ratio",
            EffectParam::AttackMs => "attack_ms",
            EffectParam::ReleaseMs => "release_ms",
            EffectParam::MakeupDb => "makeup_db",
            EffectParam::RotarySpeed => "rotary_speed",
            EffectParam::DecayS => "decay_s",
            EffectParam::Damping => "damping",
            EffectParam::Width => "width",
            EffectParam::Feedback => "feedback",
            EffectParam::HighCutHz => "high_cut_hz",
        }
    }

    pub fn from_key(key: &str) -> Option<EffectParam> {
        EffectParam::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Whether its line holds log₂ of its value.
    pub fn scale(self) -> LineScale {
        match self {
            EffectParam::LowCutHz
            | EffectParam::LowShelfHz
            | EffectParam::PeakHz
            | EffectParam::PeakQ
            | EffectParam::HighShelfHz
            | EffectParam::Ratio
            | EffectParam::AttackMs
            | EffectParam::ReleaseMs
            | EffectParam::DecayS
            | EffectParam::HighCutHz => LineScale::Log,
            _ => LineScale::Linear,
        }
    }

    /// Its range in its own units, as its knob or slider has it.
    pub fn value_range(self) -> RangeInclusive<f32> {
        match self {
            EffectParam::LowCutHz => LOW_CUT_HZ_RANGE,
            EffectParam::LowShelfHz
            | EffectParam::PeakHz
            | EffectParam::HighShelfHz
            | EffectParam::HighCutHz => FREQ_HZ_RANGE,
            EffectParam::LowShelfDb | EffectParam::PeakDb | EffectParam::HighShelfDb => {
                EQ_GAIN_DB_RANGE
            }
            EffectParam::PeakQ => PEAK_Q_RANGE,
            EffectParam::ThresholdDb => THRESHOLD_DB_RANGE,
            EffectParam::Ratio => RATIO_RANGE,
            EffectParam::AttackMs => ATTACK_MS_RANGE,
            EffectParam::ReleaseMs => RELEASE_MS_RANGE,
            EffectParam::MakeupDb => MAKEUP_DB_RANGE,
            EffectParam::RotarySpeed | EffectParam::Damping | EffectParam::Width => 0.0..=1.0,
            EffectParam::DecayS => DECAY_S_RANGE,
            EffectParam::Feedback => FEEDBACK_RANGE,
        }
    }

    /// Its line's range: [`EffectParam::value_range`], or log₂ of it.
    pub fn range(self) -> RangeInclusive<f32> {
        let range = self.value_range();
        self.to_line(*range.start())..=self.to_line(*range.end())
    }

    /// A value in its own units as its line holds it.
    pub fn to_line(self, value: f32) -> f32 {
        match self.scale() {
            LineScale::Linear => value,
            LineScale::Log => value.log2(),
        }
    }

    /// A value its line holds in its own units.
    pub fn from_line(self, line: f32) -> f32 {
        match self.scale() {
            LineScale::Linear => line,
            LineScale::Log => line.exp2(),
        }
    }

    /// Its value in `eq`, in its own units; `None` if it isn't the EQ's.
    pub fn eq_value(self, eq: &EqParams) -> Option<f32> {
        Some(match self {
            EffectParam::LowCutHz => eq.low_cut.freq_hz,
            EffectParam::LowShelfHz => eq.low_shelf.freq_hz,
            EffectParam::LowShelfDb => eq.low_shelf.gain_db,
            EffectParam::PeakHz => eq.peak.freq_hz,
            EffectParam::PeakDb => eq.peak.gain_db,
            EffectParam::PeakQ => eq.peak.q,
            EffectParam::HighShelfHz => eq.high_shelf.freq_hz,
            EffectParam::HighShelfDb => eq.high_shelf.gain_db,
            _ => return None,
        })
    }

    /// Sets it in `eq` to `value`, in its own units, if it is the EQ's.
    pub fn set_eq(self, eq: &mut EqParams, value: f32) {
        let field = match self {
            EffectParam::LowCutHz => &mut eq.low_cut.freq_hz,
            EffectParam::LowShelfHz => &mut eq.low_shelf.freq_hz,
            EffectParam::LowShelfDb => &mut eq.low_shelf.gain_db,
            EffectParam::PeakHz => &mut eq.peak.freq_hz,
            EffectParam::PeakDb => &mut eq.peak.gain_db,
            EffectParam::PeakQ => &mut eq.peak.q,
            EffectParam::HighShelfHz => &mut eq.high_shelf.freq_hz,
            EffectParam::HighShelfDb => &mut eq.high_shelf.gain_db,
            _ => return,
        };
        *field = value;
    }

    /// Its value in `compressor`, in its own units; `None` if it isn't the compressor's.
    pub fn compressor_value(self, compressor: &CompressorSettings) -> Option<f32> {
        let p = &compressor.params;
        Some(match self {
            EffectParam::ThresholdDb => p.threshold_db,
            EffectParam::Ratio => p.ratio,
            EffectParam::AttackMs => p.attack_ms,
            EffectParam::ReleaseMs => p.release_ms,
            EffectParam::MakeupDb => p.makeup_db,
            _ => return None,
        })
    }

    /// Sets it in `compressor` to `value`, in its own units, if it is the compressor's.
    pub fn set_compressor(self, compressor: &mut CompressorSettings, value: f32) {
        let p = &mut compressor.params;
        let field = match self {
            EffectParam::ThresholdDb => &mut p.threshold_db,
            EffectParam::Ratio => &mut p.ratio,
            EffectParam::AttackMs => &mut p.attack_ms,
            EffectParam::ReleaseMs => &mut p.release_ms,
            EffectParam::MakeupDb => &mut p.makeup_db,
            _ => return,
        };
        *field = value;
    }

    /// Its value in `reverb`, in its own units; `None` if it isn't the reverb's.
    pub fn reverb_value(self, reverb: &ReverbParams) -> Option<f32> {
        Some(match self {
            EffectParam::DecayS => reverb.decay_s,
            EffectParam::Damping => reverb.damping,
            EffectParam::Width => reverb.width,
            _ => return None,
        })
    }
}

/// A line for each of [`EffectParam::ALL`]. Files hold it as a map from each line's
/// [`EffectParam::key`] to its points, only the lines that have any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectLines(pub(crate) [Line; EffectParam::COUNT]);

impl EffectLines {
    pub fn line(&self, param: EffectParam) -> &Line {
        &self.0[param.index()]
    }

    pub(crate) fn line_mut(&mut self, param: EffectParam) -> &mut Line {
        &mut self.0[param.index()]
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Line::is_empty)
    }

    /// The params whose lines have points.
    pub fn automated(&self) -> impl Iterator<Item = EffectParam> + '_ {
        EffectParam::ALL
            .into_iter()
            .filter(|&p| !self.line(p).is_empty())
    }
}

impl Serialize for EffectLines {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let lines: BTreeMap<&str, &Line> = (self.automated())
            .map(|p| (p.key(), self.line(p)))
            .collect();
        lines.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for EffectLines {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut lines = EffectLines::default();
        for (key, line) in BTreeMap::<String, Line>::deserialize(deserializer)? {
            let param = EffectParam::from_key(&key)
                .ok_or_else(|| D::Error::custom(format!("unknown effect setting {key:?}")))?;
            *lines.line_mut(param) = line;
        }
        Ok(lines)
    }
}
