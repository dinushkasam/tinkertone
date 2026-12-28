//! The mix's effects in the project (MVP design §3.1, §4.3): each track's EQ, compressor
//! and sends, the reverb and delay returns and up to two more (v0.5 design §3), and the
//! master's EQ, compressor and limiter.
//! Their ranges, checked when a file opens, and the coefficients the engine gets. A
//! track's rotary speaker (v0.5 design §3) has only switches, so nothing to check.
//!
//! Every effect starts off: the rotary speaker off, a flat EQ, the compressor off, the sends off, and a limiter
//! that leaves everything below −1 dBFS alone. Files leave out settings still at those
//! defaults, so a song without effects saves as it did before them.

use std::f32::consts::FRAC_PI_4;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::effects::{
    CompressorCoefficients, CompressorParams, DelayCoefficients, DelayParams, DelayTime, EqParams,
    LimiterParams, MAX_DELAY_SECONDS, MAX_PRE_DELAY_MS, ReverbCoefficients, ReverbParams,
};
use crate::engine::{RETURNS, ReturnEffect, ReturnParams};

/// The low cut's frequency range, in Hz.
pub const LOW_CUT_HZ_RANGE: RangeInclusive<f32> = 20.0..=2_000.0;
/// The shelves' and the peak's frequency range, and the delay's high cut's, in Hz.
pub const FREQ_HZ_RANGE: RangeInclusive<f32> = 20.0..=20_000.0;
/// The shelves' and the peak's gain range, in dB.
pub const EQ_GAIN_DB_RANGE: RangeInclusive<f32> = -24.0..=24.0;
/// The peak's Q range.
pub const PEAK_Q_RANGE: RangeInclusive<f32> = 0.1..=18.0;
/// The compressor's threshold range, in dBFS.
pub const THRESHOLD_DB_RANGE: RangeInclusive<f32> = -60.0..=0.0;
/// The compressor's ratio range.
pub const RATIO_RANGE: RangeInclusive<f32> = 1.0..=20.0;
/// The compressor's knee range, in dB.
pub const KNEE_DB_RANGE: RangeInclusive<f32> = 0.0..=24.0;
/// The compressor's attack range, in ms.
pub const ATTACK_MS_RANGE: RangeInclusive<f32> = 0.1..=200.0;
/// The compressor's release range, in ms.
pub const RELEASE_MS_RANGE: RangeInclusive<f32> = 5.0..=2_000.0;
/// The compressor's make-up gain range, in dB.
pub const MAKEUP_DB_RANGE: RangeInclusive<f32> = 0.0..=24.0;
/// The reverb's decay time range, in seconds.
pub const DECAY_S_RANGE: RangeInclusive<f32> = 0.1..=10.0;
/// The reverb's pre-delay range, in ms.
pub const PRE_DELAY_MS_RANGE: RangeInclusive<f32> = 0.0..=MAX_PRE_DELAY_MS;
/// The delay's time range in ms.
pub const DELAY_MS_RANGE: RangeInclusive<f32> = 1.0..=MAX_DELAY_SECONDS * 1_000.0;
/// The delay's time range as a note value, in whole notes: a 64th note to a whole note.
/// A note value longer than [`MAX_DELAY_SECONDS`] at the song's tempo plays at that.
pub const DELAY_NOTE_RANGE: RangeInclusive<f32> = 0.015_625..=1.0;
/// The delay's feedback range.
pub const FEEDBACK_RANGE: RangeInclusive<f32> = 0.0..=0.95;
/// The sends' range, in dB. At the bottom of it a send is off.
pub const SEND_DB_RANGE: RangeInclusive<f32> = -60.0..=12.0;
/// A send that is off: the bottom of [`SEND_DB_RANGE`].
pub const SEND_OFF_DB: f32 = -60.0;
/// The returns' level range, in dB.
pub const RETURN_DB_RANGE: RangeInclusive<f32> = -60.0..=12.0;
/// The limiter's ceiling range, in dBFS.
pub const CEILING_DB_RANGE: RangeInclusive<f32> = -12.0..=0.0;
/// The range of the reverb's size, damping and width.
const UNIT_RANGE: RangeInclusive<f32> = 0.0..=1.0;

/// A track's sends when it has none: both off.
pub const NO_SENDS: [f32; 2] = [SEND_OFF_DB; 2];
/// How many returns a song can have after the reverb and the delay.
pub const EXTRA_RETURNS: usize = RETURNS - 2;

/// A compressor in the project: its settings, and whether it is on. Settings are kept
/// while it is off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CompressorSettings {
    pub on: bool,
    pub params: CompressorParams,
}

impl CompressorSettings {
    /// The engine's coefficients. Off, the compressor neither compresses nor adds gain,
    /// and any gain reduction it had releases at its release time.
    pub fn coefficients(&self, sample_rate: f32) -> CompressorCoefficients {
        let params = if self.on {
            self.params
        } else {
            CompressorParams {
                ratio: 1.0,
                makeup_db: 0.0,
                ..self.params
            }
        };
        CompressorCoefficients::new(params, sample_rate)
    }

    fn check(&self, place: &'static str) -> Result<(), MixError> {
        let p = &self.params;
        within(
            place,
            "compressor threshold",
            p.threshold_db,
            THRESHOLD_DB_RANGE,
            " dB",
        )?;
        within(place, "compressor ratio", p.ratio, RATIO_RANGE, "")?;
        within(place, "compressor knee", p.knee_db, KNEE_DB_RANGE, " dB")?;
        within(
            place,
            "compressor attack",
            p.attack_ms,
            ATTACK_MS_RANGE,
            " ms",
        )?;
        within(
            place,
            "compressor release",
            p.release_ms,
            RELEASE_MS_RANGE,
            " ms",
        )?;
        within(
            place,
            "compressor make-up gain",
            p.makeup_db,
            MAKEUP_DB_RANGE,
            " dB",
        )
    }
}

/// A return in the project: its effect's settings, and the level it comes back at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReturnBus<P> {
    pub params: P,
    /// In [`RETURN_DB_RANGE`].
    pub level_db: f32,
}

/// A return after the reverb and the delay: a reverb or a delay of its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExtraReturn {
    Reverb(ReturnBus<ReverbParams>),
    Delay(ReturnBus<DelayParams>),
}

impl Default for ExtraReturn {
    fn default() -> Self {
        Self::Reverb(ReturnBus::default())
    }
}

/// The song's returns (MVP design §4.3): the reverb, fed by each track's send A, the
/// delay, fed by send B, then up to [`EXTRA_RETURNS`] more, each fed by a send of its
/// own (v0.5 design §3). They come back at 0 dB until changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Returns {
    pub reverb: ReturnBus<ReverbParams>,
    pub delay: ReturnBus<DelayParams>,
    /// Left out of the file while there are none, so such a song saves as 0.4 did.
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    extra: Extras,
}

/// The returns after the first two: the first `len` of `buses`, the rest at their
/// default, so equal returns compare equal; and each one's identity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(into = "Vec<ExtraReturn>", try_from = "Vec<ExtraReturn>")]
struct Extras {
    len: usize,
    buses: [ExtraReturn; EXTRA_RETURNS],
    ids: [ReturnId; EXTRA_RETURNS],
}

/// Which return a slot holds, so the engine can tell one return replaced by another, of
/// the same effect or not, from the same return changed: each return added (or opened)
/// gets one never given before, and a slot without a return has [`ReturnId::NONE`]. It
/// isn't part of the song: it isn't saved, and returns differing only in it are equal,
/// so a song with a return removed and added again is the song it was.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReturnId(u64);

impl ReturnId {
    /// The reverb's and the delay's, which are never replaced, and an empty slot's.
    pub const NONE: Self = Self(0);

    fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Whether `self` and `other` are the same return, which `==` doesn't tell.
    pub fn is(self, other: Self) -> bool {
        self.0 == other.0
    }
}

impl PartialEq for ReturnId {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Extras {
    fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl From<Extras> for Vec<ExtraReturn> {
    fn from(extras: Extras) -> Self {
        extras.buses[..extras.len].to_vec()
    }
}

impl TryFrom<Vec<ExtraReturn>> for Extras {
    type Error = String;

    fn try_from(buses: Vec<ExtraReturn>) -> Result<Self, String> {
        let mut returns = Returns::default();
        if buses.into_iter().all(|bus| returns.add(bus)) {
            Ok(returns.extra)
        } else {
            Err(format!("a song has at most {RETURNS} returns"))
        }
    }
}

impl Returns {
    /// The returns after the reverb and the delay: returns 3 and 4, as far as there are.
    pub fn extra(&self) -> &[ExtraReturn] {
        &self.extra.buses[..self.extra.len]
    }

    pub fn extra_mut(&mut self) -> &mut [ExtraReturn] {
        &mut self.extra.buses[..self.extra.len]
    }

    /// How many returns there are: the reverb, the delay and those after them.
    pub fn count(&self) -> usize {
        2 + self.extra.len
    }

    /// Adds `bus` after the others; `false` (and no change) if there are [`RETURNS`].
    pub fn add(&mut self, bus: ExtraReturn) -> bool {
        let extra = &mut self.extra;
        let Some(slot) = extra.buses.get_mut(extra.len) else {
            return false;
        };
        *slot = bus;
        extra.ids[extra.len] = ReturnId::next();
        extra.len += 1;
        true
    }

    /// Removes extra return `i` (return `i + 3`), those after it moving up; `false` if
    /// there is none. Tracks' sends to it go with it ([`crate::song::Project::remove_return`]).
    pub(crate) fn remove(&mut self, i: usize) -> bool {
        let extra = &mut self.extra;
        if i >= extra.len {
            return false;
        }
        extra.buses[i..extra.len].rotate_left(1);
        extra.ids[i..extra.len].rotate_left(1);
        extra.len -= 1;
        extra.buses[extra.len] = ExtraReturn::default();
        extra.ids[extra.len] = ReturnId::NONE;
        true
    }

    /// The engine's settings for every return in its order, with its identity, at
    /// `sample_rate`; a delay's time follows `bpm` when it is a note value. A return the
    /// song doesn't have is a reverb at no level: one the engine had there fades out.
    pub fn params(&self, bpm: f64, sample_rate: f32) -> [ReturnParams; RETURNS] {
        let reverb = |bus: &ReturnBus<ReverbParams>, id| ReturnParams {
            gain: db_to_gain(bus.level_db),
            effect: ReturnEffect::Reverb(ReverbCoefficients::new(bus.params, sample_rate)),
            id,
        };
        let delay = |bus: &ReturnBus<DelayParams>, id| ReturnParams {
            gain: db_to_gain(bus.level_db),
            effect: ReturnEffect::Delay(DelayCoefficients::new(bus.params, bpm, sample_rate)),
            id,
        };
        std::array::from_fn(|i| match i {
            0 => reverb(&self.reverb, ReturnId::NONE),
            1 => delay(&self.delay, ReturnId::NONE),
            _ => {
                let id = self.extra.ids[i - 2];
                match self.extra().get(i - 2) {
                    Some(ExtraReturn::Reverb(bus)) => reverb(bus, id),
                    Some(ExtraReturn::Delay(bus)) => delay(bus, id),
                    None => ReturnParams {
                        gain: 0.0,
                        ..reverb(&ReturnBus::default(), ReturnId::NONE)
                    },
                }
            }
        })
    }

    pub(crate) fn check(&self) -> Result<(), MixError> {
        check_reverb("reverb", &self.reverb)?;
        check_delay("delay", &self.delay)?;
        for (bus, place) in self.extra().iter().zip(["return 3", "return 4"]) {
            match bus {
                ExtraReturn::Reverb(bus) => check_reverb(place, bus)?,
                ExtraReturn::Delay(bus) => check_delay(place, bus)?,
            }
        }
        Ok(())
    }
}

fn check_reverb(place: &'static str, bus: &ReturnBus<ReverbParams>) -> Result<(), MixError> {
    let reverb = &bus.params;
    within(place, "size", reverb.size, UNIT_RANGE, "")?;
    within(place, "decay", reverb.decay_s, DECAY_S_RANGE, " s")?;
    within(place, "damping", reverb.damping, UNIT_RANGE, "")?;
    within(
        place,
        "pre-delay",
        reverb.pre_delay_ms,
        PRE_DELAY_MS_RANGE,
        " ms",
    )?;
    within(place, "width", reverb.width, UNIT_RANGE, "")?;
    within(place, "return level", bus.level_db, RETURN_DB_RANGE, " dB")
}

fn check_delay(place: &'static str, bus: &ReturnBus<DelayParams>) -> Result<(), MixError> {
    let delay = &bus.params;
    match delay.time {
        DelayTime::Ms(ms) => within(place, "time", ms, DELAY_MS_RANGE, " ms")?,
        DelayTime::Note(value) => {
            within(place, "time", value, DELAY_NOTE_RANGE, " of a whole note")?
        }
    }
    within(place, "feedback", delay.feedback, FEEDBACK_RANGE, "")?;
    within(place, "high cut", delay.high_cut_hz, FREQ_HZ_RANGE, " Hz")?;
    within(place, "return level", bus.level_db, RETURN_DB_RANGE, " dB")
}

/// The master's effects (MVP design §4.3), which its gain sits between: the EQ and the
/// compressor before it, the limiter after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasterBus {
    pub eq: EqParams,
    pub compressor: CompressorSettings,
    pub limiter: LimiterParams,
}

impl MasterBus {
    pub(crate) fn check(&self) -> Result<(), MixError> {
        check_eq("master", &self.eq)?;
        self.compressor.check("master")?;
        within(
            "master",
            "limiter ceiling",
            self.limiter.ceiling_db,
            CEILING_DB_RANGE,
            " dB",
        )
    }
}

/// Checks a track's EQ, compressor and sends, one to each return in its order.
pub(crate) fn check_track(
    eq: &EqParams,
    compressor: &CompressorSettings,
    sends_db: [f32; RETURNS],
) -> Result<(), MixError> {
    check_eq("track", eq)?;
    compressor.check("track")?;
    let names = ["reverb send", "delay send", "send 3", "send 4"];
    for (db, name) in sends_db.into_iter().zip(names) {
        within("track", name, db, SEND_DB_RANGE, " dB")?;
    }
    Ok(())
}

fn check_eq(place: &'static str, eq: &EqParams) -> Result<(), MixError> {
    within(
        place,
        "EQ low cut",
        eq.low_cut.freq_hz,
        LOW_CUT_HZ_RANGE,
        " Hz",
    )?;
    let shelf = eq.low_shelf;
    within(
        place,
        "EQ low shelf frequency",
        shelf.freq_hz,
        FREQ_HZ_RANGE,
        " Hz",
    )?;
    within(
        place,
        "EQ low shelf gain",
        shelf.gain_db,
        EQ_GAIN_DB_RANGE,
        " dB",
    )?;
    let peak = eq.peak;
    within(
        place,
        "EQ peak frequency",
        peak.freq_hz,
        FREQ_HZ_RANGE,
        " Hz",
    )?;
    within(place, "EQ peak gain", peak.gain_db, EQ_GAIN_DB_RANGE, " dB")?;
    within(place, "EQ peak Q", peak.q, PEAK_Q_RANGE, "")?;
    let shelf = eq.high_shelf;
    within(
        place,
        "EQ high shelf frequency",
        shelf.freq_hz,
        FREQ_HZ_RANGE,
        " Hz",
    )?;
    within(
        place,
        "EQ high shelf gain",
        shelf.gain_db,
        EQ_GAIN_DB_RANGE,
        " dB",
    )
}

/// `value`, a setting of `place`, unless it is outside `range` (or NaN).
fn within(
    place: &'static str,
    setting: &'static str,
    value: f32,
    range: RangeInclusive<f32>,
    unit: &'static str,
) -> Result<(), MixError> {
    if range.contains(&value) {
        Ok(())
    } else {
        Err(MixError {
            place,
            setting,
            value,
            range,
            unit,
        })
    }
}

/// A send in dB as a factor: 0 when off.
pub fn send_gain(db: f32) -> f32 {
    if db <= SEND_OFF_DB {
        0.0
    } else {
        db_to_gain(db)
    }
}

/// A gain in dB as a factor.
pub(crate) fn db_to_gain(db: f32) -> f32 {
    10_f32.powf(db / 20.0)
}

/// Pan `pan` as left and right gains: a constant-power balance, each side −3 dB at the
/// centre.
pub(crate) fn balance(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// Whether `value` is its type's default, for leaving it out of a file.
pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Whether both sends are off, for leaving them out of a file.
pub(crate) fn sends_off(sends_db: &[f32; 2]) -> bool {
    *sends_db == NO_SENDS
}

/// Sends for a file that has none.
pub(crate) fn no_sends() -> [f32; 2] {
    NO_SENDS
}

/// An effect setting outside its range.
#[derive(Clone, Debug, PartialEq)]
pub struct MixError {
    /// Where the setting is: a track, the master, the reverb, the delay or another return.
    pub place: &'static str,
    pub setting: &'static str,
    pub value: f32,
    pub range: RangeInclusive<f32>,
    pub unit: &'static str,
}

impl fmt::Display for MixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            place,
            setting,
            value,
            unit,
            ..
        } = self;
        write!(
            f,
            "{place} {setting} {value}{unit} is outside {} to {}{unit}",
            self.range.start(),
            self.range.end()
        )
    }
}

impl std::error::Error for MixError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::Compressor;

    #[test]
    fn a_compressor_switched_off_leaves_the_signal_alone_once_it_has_released() {
        let rate = 48_000.0;
        let settings = CompressorSettings {
            on: true,
            params: CompressorParams {
                makeup_db: 6.0,
                ..CompressorParams::default()
            },
        };
        let mut compressor = Compressor::new(rate, settings.coefficients(rate));
        let loud = || (vec![0.9_f32; 4_800], vec![-0.9_f32; 4_800]);
        let (mut l, mut r) = loud();
        compressor.process(&mut l, &mut r);
        assert!(compressor.gain_reduction_db() > 6.0);
        compressor.set(
            CompressorSettings {
                on: false,
                ..settings
            }
            .coefficients(rate),
        );
        // The reduction releases with a 100 ms time constant; 10 s is far past it.
        for _ in 0..100 {
            let (mut l, mut r) = loud();
            compressor.process(&mut l, &mut r);
        }
        let (mut l, mut r) = loud();
        compressor.process(&mut l, &mut r);
        assert_eq!((l, r), loud());
        assert_eq!(compressor.gain_reduction_db(), 0.0);
    }

    #[test]
    fn a_send_at_the_bottom_of_its_range_is_off() {
        assert_eq!(send_gain(SEND_OFF_DB), 0.0);
        assert!((send_gain(-6.0) - 0.501_187).abs() < 1e-6);
        assert_eq!(send_gain(0.0), 1.0);
    }

    #[test]
    fn settings_out_of_range_say_which_and_where() {
        let mut eq = EqParams::default();
        eq.peak.gain_db = 30.0;
        assert_eq!(
            check_track(&eq, &CompressorSettings::default(), [SEND_OFF_DB; RETURNS])
                .unwrap_err()
                .to_string(),
            "track EQ peak gain 30 dB is outside -24 to 24 dB"
        );
        let mut returns = Returns::default();
        returns.delay.params.time = DelayTime::Ms(f32::NAN);
        assert_eq!(
            returns.check().unwrap_err().to_string(),
            "delay time NaN ms is outside 1 to 2000 ms"
        );
        let mut master = MasterBus::default();
        master.compressor.params.ratio = 50.0;
        assert_eq!(
            master.check().unwrap_err().to_string(),
            "master compressor ratio 50 is outside 1 to 20"
        );
        assert_eq!(MasterBus::default().check(), Ok(()));
        assert_eq!(Returns::default().check(), Ok(()));
    }
}
