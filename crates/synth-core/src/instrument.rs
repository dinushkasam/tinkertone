//! Instruments (MVP design §3.2): zones over the keys and velocities, each holding a sound
//! of wave keyframes plus envelopes over time (design §2, §4), and their baked form for
//! the audio thread.

use std::fmt;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::bake::{BakedWave, Baker, WaveCache, level_in, levels};
use crate::curve::{Curve, Domain, Interp, Point};
use crate::engine::key_freq;
use crate::envelope::{BakedEnvelope, Envelope, Sustain};
use crate::lfo::{Lfo, MAX_LFOS};
use crate::partials::{BakedPartials, Partials};
use crate::tones::{BakedTones, Tones};
use crate::wave::Wave;

/// Most wave keyframes a sound can blend between.
pub const MAX_KEYFRAMES: usize = 16;
/// The most a sound's boost lifts it above its amp (+12 dB).
pub const MAX_BOOST: f32 = 4.0;
/// Most zones an instrument can have: 256 since T19.6, so a model's zone on every key fits
/// (the violin's 144); 128 before, and 0.3 refuses an instrument with more.
pub const MAX_ZONES: usize = 256;
// Each key's zones are listed as bytes (`BakedInstrument::keys`).
const _: () = assert!(MAX_ZONES <= 256);
/// The root key of a zone made from a lone sound: middle C.
pub const DEFAULT_ROOT: u8 = 60;
/// An instrument's output gain unless set otherwise (−6 dB).
pub const DEFAULT_GAIN: f32 = 0.5;
/// The fastest sample rate baked tables serve without re-baking (MVP design §4.2).
pub const DEFAULT_MAX_RATE: f32 = 96_000.0;
/// Noise filter cutoff range, Hz.
pub const CUTOFF_RANGE: std::ops::RangeInclusive<f32> = 20.0..=20_000.0;
/// Noise filter resonance range.
pub const Q_RANGE: std::ops::RangeInclusive<f32> = 0.1..=20.0;
/// Most noise bands a noise layer can have.
pub const MAX_NOISE_BANDS: usize = 8;
/// Highest noise band gain, +24 dB: a narrow band louder than the tone needs more than 1.
pub const MAX_NOISE_GAIN: f32 = 16.0;
/// Velocity curve range: the exponent from velocity to level (1 is linear; at 0 every
/// note plays at full level, as an organ's do).
pub const VELOCITY_CURVE_RANGE: std::ops::RangeInclusive<f32> = 0.0..=4.0;
/// Most copies of the keyframe oscillator a voice can play in unison.
pub const MAX_UNISON: u8 = 3;
/// Range of the unison detune, in cents.
pub const DETUNE_CENTS_RANGE: std::ops::RangeInclusive<f32> = 0.0..=100.0;
/// The largest level shift of per-hit variation at variation 1, in dB either way.
pub const VARIATION_DB: f32 = 2.0;
/// The largest pitch shift of per-hit variation at variation 1, in cents either way.
pub const VARIATION_CENTS: f32 = 10.0;
/// The largest tone filter cutoff shift of per-hit variation at variation 1, in octaves
/// either way.
pub const VARIATION_OCTAVES: f32 = 0.5;
/// Range of the legato glide, in seconds.
pub const GLIDE_RANGE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// The legato glide a new instrument has, in seconds.
pub const DEFAULT_GLIDE: f32 = 0.05;
/// Range of the voice's attack at full velocity, in seconds.
pub const ATTACK_RANGE: std::ops::RangeInclusive<f32> = 0.0..=0.5;
/// Range of the tone filter's velocity shift and envelope depth, in octaves.
pub const FILTER_OCTAVES_RANGE: std::ops::RangeInclusive<f32> = -8.0..=8.0;
/// The tone filter's Q at resonance 0: the Butterworth Q, with no peak.
pub const MIN_TONE_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The tone filter's Q at resonance 1.
pub const MAX_TONE_Q: f32 = 10.0;

/// A sound: wave keyframes blended by `morph`, shaped by `amp` and `pitch`, plus optional
/// partials and an optional filtered-noise layer. It is what a POC instrument was, less its
/// name and gain, and what each zone of an instrument plays.
///
/// Invariants: 1 to [`MAX_KEYFRAMES`] waves, each curve in [`Domain::WAVE`]; envelopes in
/// their domains; the tone gain in 0..=1 and the boost in 1..=[`MAX_BOOST`]; the
/// partials' own (see [`Partials`]); the noise filter's cutoff and Q in [`CUTOFF_RANGE`]
/// and [`Q_RANGE`]. Deserialising and
/// [`Sound::check`] verify all of them, but the types enforce only the waves' and the
/// partials', which are private. The other fields are public: code that assigns them must
/// keep them (the editor's widgets do). Edits to curves and envelopes must use the curve
/// edit operations, which keep domains.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawSound")]
pub struct Sound {
    waves: Vec<Wave>,
    /// Time → position across the keyframes (0 = first, 1 = last).
    pub morph: Envelope,
    pub amp: Envelope,
    /// Time → semitones.
    pub pitch: Envelope,
    /// Level of the wave layer (0 for noise-only sounds).
    pub tone_gain: f32,
    /// Time → the keyframes' own level, under the amp, so they can rise and fall apart
    /// from the partials. Files without it don't mention it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone_level: Option<Envelope>,
    /// Added to the wave layer. Files without partials don't mention them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partials: Option<Partials>,
    /// Added to the wave layer, as the partials are: a cymbal's many modes (T24.7). Files
    /// without tones don't mention them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tones: Option<Tones>,
    pub noise: Option<NoiseLayer>,
    /// The whole sound's gain above its amp: 1, or more where the amp at 1 plays too
    /// quietly. Files leave it out at 1.
    #[serde(skip_serializing_if = "is_unity")]
    pub boost: f32,
    /// Whether the keyframes are baked with a table per harmonic count below 32
    /// ([`crate::bake::FINE_LEVELS`]) rather than per octave, so high notes play every
    /// harmonic that fits. Files leave it out when off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fine_tables: bool,
}

fn unity() -> f32 {
    1.0
}

fn is_unity(boost: &f32) -> bool {
    *boost == 1.0
}

/// Noise mixed with the wave layer: up to [`MAX_NOISE_BANDS`] bands, each filtering a
/// noise source of its own, so their powers add.
///
/// Invariants: 1 to [`MAX_NOISE_BANDS`] bands, each gain in 0..=[`MAX_NOISE_GAIN`], each filter's cutoff
/// and Q in [`CUTOFF_RANGE`] and [`Q_RANGE`], and each band's own level envelope, if it
/// has one, in [`Domain::LEVEL`]. A layer saved before bands, `{level, filter}`, opens as
/// one band at gain 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawNoiseLayer")]
pub struct NoiseLayer {
    /// Time → noise level.
    pub level: Envelope,
    bands: Vec<NoiseBand>,
    /// Whether the amp scales the noise, as it always did; off, the noise plays at its own
    /// level. Files leave it out when on.
    #[serde(skip_serializing_if = "is_on")]
    pub follows_amp: bool,
}

/// Noise saved before it could play at its own level follows the amp.
fn switched_on() -> bool {
    true
}

fn is_on(on: &bool) -> bool {
    *on
}

/// One noise band: its filter, its gain, and optionally its own level over the note,
/// which scales its gain, so the noise's colour can change as the note goes on (a hit
/// darkening as it decays). Files leave the level out when the band has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseBand {
    pub filter: NoiseFilter,
    pub gain: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Envelope>,
}

impl NoiseBand {
    /// A band through `filter` at `gain`, at that gain all through the note.
    pub fn new(filter: NoiseFilter, gain: f32) -> NoiseBand {
        NoiseBand {
            filter,
            gain,
            level: None,
        }
    }
}

#[derive(Deserialize)]
struct RawNoiseLayer {
    level: Envelope,
    #[serde(default)]
    bands: Option<Vec<NoiseBand>>,
    /// The one filter of a layer saved before bands.
    #[serde(default)]
    filter: Option<NoiseFilter>,
    #[serde(default = "switched_on")]
    follows_amp: bool,
}

impl TryFrom<RawNoiseLayer> for NoiseLayer {
    type Error = String;

    fn try_from(raw: RawNoiseLayer) -> Result<Self, String> {
        let bands = match (raw.bands, raw.filter) {
            (Some(bands), None) => bands,
            (None, Some(filter)) => vec![NoiseBand::new(filter, 1.0)],
            _ => return Err("a noise layer needs either bands or one filter".into()),
        };
        let mut layer = NoiseLayer::new(raw.level, bands).map_err(|e| e.to_string())?;
        layer.follows_amp = raw.follows_amp;
        Ok(layer)
    }
}

impl NoiseLayer {
    /// A layer of `bands`, if they keep the invariants listed on [`NoiseLayer`].
    pub fn new(level: Envelope, bands: Vec<NoiseBand>) -> Result<NoiseLayer, InstrumentError> {
        let layer = NoiseLayer {
            level,
            bands,
            follows_amp: true,
        };
        layer.check_bands()?;
        Ok(layer)
    }

    /// A layer of one band through `filter` at gain 1, as the POC's noise was.
    pub fn single(level: Envelope, filter: NoiseFilter) -> NoiseLayer {
        NoiseLayer {
            level,
            bands: vec![NoiseBand::new(filter, 1.0)],
            follows_amp: true,
        }
    }

    pub fn bands(&self) -> &[NoiseBand] {
        &self.bands
    }

    /// The bands, for editing; their gains and filters must stay in range.
    pub fn bands_mut(&mut self) -> &mut [NoiseBand] {
        &mut self.bands
    }

    /// Adds `band` after the others and returns its place, if there is room for it and it
    /// is in range; otherwise changes nothing and says why.
    pub fn push_band(&mut self, band: NoiseBand) -> Result<usize, InstrumentError> {
        self.bands.push(band);
        match self.check_bands() {
            Ok(()) => Ok(self.bands.len() - 1),
            Err(e) => {
                self.bands.pop();
                Err(e)
            }
        }
    }

    /// Takes band `i` out, unless it is the only one.
    pub fn remove_band(&mut self, i: usize) -> bool {
        if self.bands.len() <= 1 || i >= self.bands.len() {
            return false;
        }
        self.bands.remove(i);
        true
    }

    fn check_bands(&self) -> Result<(), InstrumentError> {
        if !(1..=MAX_NOISE_BANDS).contains(&self.bands.len()) {
            return Err(InstrumentError::NoiseBandCount(self.bands.len()));
        }
        for (i, band) in self.bands.iter().enumerate() {
            let filter = band.filter;
            let in_range = CUTOFF_RANGE.contains(&filter.cutoff_hz)
                && Q_RANGE.contains(&filter.q)
                && (0.0..=MAX_NOISE_GAIN).contains(&band.gain);
            if !in_range {
                return Err(InstrumentError::NoiseBandOutOfRange(i));
            }
            if (band.level.as_ref()).is_some_and(|l| !Domain::LEVEL.contains(l.curve())) {
                return Err(InstrumentError::EnvelopeOutsideDomain("noise band level"));
            }
        }
        Ok(())
    }
}

/// The instrument's filter on each voice's tone, its keyframes and partials (MVP design
/// §3.2). Its cutoff is `cutoff_hz × (f / f_root)^key_track × 2^(velocity_octaves ×
/// velocity) × 2^(depth × envelope)`, where `f` is the frequency a zone plays and `f_root`
/// its root key's, kept within [`CUTOFF_RANGE`] and below half the sample rate.
///
/// Invariants: the cutoff in [`CUTOFF_RANGE`]; resonance and key tracking in 0..=1; the
/// velocity shift and envelope depth in [`FILTER_OCTAVES_RANGE`]; the envelope in
/// [`Domain::LEVEL`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToneFilter {
    pub mode: FilterMode,
    pub cutoff_hz: f32,
    /// 0 has no peak (Q [`MIN_TONE_Q`]) and 1 the sharpest (Q [`MAX_TONE_Q`]); Q rises
    /// exponentially between them.
    pub resonance: f32,
    /// 0 keeps the cutoff fixed, 1 moves it with the note.
    pub key_track: f32,
    /// The cutoff's shift at full velocity, in octaves.
    pub velocity_octaves: f32,
    /// Time → cutoff shift, and its depth in octaves at envelope level 1.
    pub envelope: Option<(Envelope, f32)>,
}

impl ToneFilter {
    /// The filter's Q for its resonance.
    pub fn q(&self) -> f32 {
        MIN_TONE_Q * (MAX_TONE_Q / MIN_TONE_Q).powf(self.resonance)
    }

    fn check(&self) -> Result<(), InstrumentError> {
        let octaves = |o: f32| FILTER_OCTAVES_RANGE.contains(&o);
        let in_range = CUTOFF_RANGE.contains(&self.cutoff_hz)
            && (0.0..=1.0).contains(&self.resonance)
            && (0.0..=1.0).contains(&self.key_track)
            && octaves(self.velocity_octaves)
            && self
                .envelope
                .as_ref()
                .is_none_or(|(_, depth)| octaves(*depth));
        if !in_range {
            return Err(InstrumentError::ToneFilterOutOfRange);
        }
        if let Some((envelope, _)) = &self.envelope
            && !Domain::LEVEL.contains(envelope.curve())
        {
            return Err(InstrumentError::EnvelopeOutsideDomain("tone filter"));
        }
        Ok(())
    }
}

/// How an instrument's voices play its notes (MVP design §3.2, §4.1).
///
/// Invariants: unison 1 to [`MAX_UNISON`], the detune in [`DETUNE_CENTS_RANGE`], the
/// spread and variation in 0..=1, key-to-pan in -1..=1, the velocity curve in
/// [`VELOCITY_CURVE_RANGE`], the glide in [`GLIDE_RANGE`], the attack in [`ATTACK_RANGE`]
/// and each LFO in its ranges.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    /// Copies of the keyframe oscillator each note plays; partials and noise play once.
    /// Without detune a note plays one copy, as copies tuned alike would only add level.
    pub unison: u8,
    /// How far apart the unison copies are tuned, in cents: two copies sit at half of it
    /// either side of the note, three at the note and the whole of it either side. At 0,
    /// unison and spread do nothing.
    pub detune_cents: f32,
    /// How far the outer unison copies sit either side of the voice's place: at 1, a
    /// centred voice's copies are hard left and hard right.
    pub spread: f32,
    /// Places each voice by its key: at 1 the lowest key is left and the highest right, at
    /// -1 the other way round, at 0 every voice is in the centre.
    pub key_pan: f32,
    /// A note's level is its velocity to this power: 1 is linear, above 1 softer notes
    /// are quieter, at 0 every note plays at full level (a velocity of 0 plays nothing).
    pub velocity_curve: f32,
    /// How far each note's level, pitch and brightness move at random: 1 shifts them by
    /// up to [`VARIATION_DB`], [`VARIATION_CENTS`] and [`VARIATION_OCTAVES`].
    pub variation: f32,
    /// One note at a time (design §4): a note that starts where the last one ends or
    /// while it sounds carries the voice on, with no new attack, gliding to its pitch.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub legato: bool,
    /// How long a legato note takes to glide to its pitch, in seconds; 0 is instant.
    #[serde(skip_serializing_if = "is_default_glide")]
    pub glide: f32,
    /// How long a note's onset takes at full velocity, in seconds, five times as long at
    /// the softest; 0 plays it as recorded, and it never plays slower than recorded.
    #[serde(skip_serializing_if = "is_zero")]
    pub attack: f32,
    /// Up to two LFOs, each `None` while off. Saved only when one is on, as 0.4 has none.
    #[serde(skip_serializing_if = "no_lfos")]
    pub lfos: [Option<Lfo>; MAX_LFOS],
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            unison: 1,
            detune_cents: 0.0,
            spread: 0.0,
            key_pan: 0.0,
            velocity_curve: 1.0,
            variation: 0.0,
            legato: false,
            glide: DEFAULT_GLIDE,
            attack: 0.0,
            lfos: [None; MAX_LFOS],
        }
    }
}

impl VoiceSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn check(&self) -> Result<(), InstrumentError> {
        let in_range = (1..=MAX_UNISON).contains(&self.unison)
            && DETUNE_CENTS_RANGE.contains(&self.detune_cents)
            && (0.0..=1.0).contains(&self.spread)
            && (-1.0..=1.0).contains(&self.key_pan)
            && VELOCITY_CURVE_RANGE.contains(&self.velocity_curve)
            && (0.0..=1.0).contains(&self.variation)
            && GLIDE_RANGE.contains(&self.glide)
            && ATTACK_RANGE.contains(&self.attack);
        if !in_range {
            return Err(InstrumentError::VoiceOutOfRange);
        }
        match self
            .lfos
            .iter()
            .position(|l| l.is_some_and(|l| !l.in_range()))
        {
            Some(i) => Err(InstrumentError::LfoOutOfRange(i)),
            None => Ok(()),
        }
    }
}

fn no_lfos(lfos: &[Option<Lfo>; MAX_LFOS]) -> bool {
    lfos.iter().all(Option::is_none)
}

fn is_default_glide(glide: &f32) -> bool {
    *glide == DEFAULT_GLIDE
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseFilter {
    pub mode: FilterMode,
    pub cutoff_hz: f32,
    pub q: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterMode {
    LowPass,
    BandPass,
    HighPass,
}

#[derive(Deserialize)]
struct RawSound {
    waves: Vec<Wave>,
    morph: Envelope,
    amp: Envelope,
    pitch: Envelope,
    tone_gain: f32,
    #[serde(default)]
    tone_level: Option<Envelope>,
    #[serde(default)]
    partials: Option<Partials>,
    #[serde(default)]
    tones: Option<Tones>,
    noise: Option<NoiseLayer>,
    #[serde(default = "unity")]
    boost: f32,
    #[serde(default)]
    fine_tables: bool,
}

impl TryFrom<RawSound> for Sound {
    type Error = InstrumentError;

    fn try_from(raw: RawSound) -> Result<Self, InstrumentError> {
        let sound = Sound {
            waves: raw.waves,
            morph: raw.morph,
            amp: raw.amp,
            pitch: raw.pitch,
            tone_gain: raw.tone_gain,
            tone_level: raw.tone_level,
            partials: raw.partials,
            tones: raw.tones,
            noise: raw.noise,
            boost: raw.boost,
            fine_tables: raw.fine_tables,
        };
        sound.check()?;
        Ok(sound)
    }
}

/// Where a sound plays (MVP design §3.2): a range of keys and of velocities.
///
/// Invariants, checked with the instrument: keys and the root are MIDI keys (0..=127),
/// velocities are in 0..=1, and each range is in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// The lowest and highest key, inclusive.
    pub keys: (u8, u8),
    /// The lowest and highest velocity, inclusive.
    pub velocities: (f32, f32),
    /// The key the sound was measured at.
    pub root: u8,
    /// Every key in the range plays at the root, as drums do.
    pub fixed_pitch: bool,
    /// A new note in this group fades the track's other voices in it.
    pub choke: Option<u8>,
    pub sound: Sound,
}

impl Zone {
    /// `sound` over every key and velocity, measured at [`DEFAULT_ROOT`].
    pub fn everywhere(sound: Sound) -> Zone {
        Zone {
            keys: (0, 127),
            velocities: (0.0, 1.0),
            root: DEFAULT_ROOT,
            fixed_pitch: false,
            choke: None,
            sound,
        }
    }

    /// Where the zone plays.
    pub fn place(&self) -> Place {
        (self.keys, self.velocities)
    }

    /// Checks the zone's invariants and its sound's; `i` is its place, for the error.
    fn check(&self, i: usize) -> Result<(), InstrumentError> {
        check_place(self.place(), i)?;
        if self.root > 127 {
            return Err(InstrumentError::ZoneOutOfRange(i));
        }
        self.sound.check()
    }
}

/// Where a zone plays: its lowest and highest key, and its lowest and highest velocity,
/// each inclusive.
pub type Place = ((u8, u8), (f32, f32));

/// Checks that `place` has its keys and velocities in range and in order; `i` is its
/// zone's place, for the error.
fn check_place(
    ((low_key, high_key), (soft, loud)): Place,
    i: usize,
) -> Result<(), InstrumentError> {
    let in_range =
        low_key <= high_key && high_key <= 127 && 0.0 <= soft && soft <= loud && loud <= 1.0;
    if !in_range {
        return Err(InstrumentError::ZoneOutOfRange(i));
    }
    Ok(())
}

/// The kind of instrument, by which the Library groups instruments (MVP design §2.11)
/// and the Sound view names it; ordered as the Library lists them.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Category {
    Keys,
    Strings,
    Woodwinds,
    Brass,
    Guitars,
    Bass,
    Drums,
    /// The POC's presets: Classic synth.
    Synth,
    /// Made by hand: the category of Init, and of files that name none.
    #[default]
    Mine,
}

impl Category {
    /// Every category, in the Library's order.
    pub const ALL: [Category; 9] = [
        Category::Keys,
        Category::Strings,
        Category::Woodwinds,
        Category::Brass,
        Category::Guitars,
        Category::Bass,
        Category::Drums,
        Category::Synth,
        Category::Mine,
    ];

    /// Its name, as the Library and the Sound view show it.
    pub fn name(self) -> &'static str {
        match self {
            Category::Keys => "Keys",
            Category::Strings => "Strings",
            Category::Woodwinds => "Woodwinds",
            Category::Brass => "Brass",
            Category::Guitars => "Guitars",
            Category::Bass => "Bass",
            Category::Drums => "Drums",
            Category::Synth => "Classic synth",
            Category::Mine => "My instruments",
        }
    }

    fn is_mine(&self) -> bool {
        *self == Category::Mine
    }
}

/// An instrument: its name and category, its zones, its tone filter, how its voices play
/// and its gain (MVP design §3.2).
///
/// Invariants: 1 to [`MAX_ZONES`] valid zones, the tone filter's (see [`ToneFilter`]), the
/// voice settings' (see [`VoiceSettings`]) and the gain in 0..=1. Zones never overlap,
/// except that velocity layers over the same keys may overlap in velocity to crossfade:
/// two zones whose keys meet have the same keys, no velocity is in more than two of them,
/// and no layer starts softer and ends louder than another, which would make the
/// crossfade jump back to the outer layer above the inner one. Keys and velocities no
/// zone covers are gaps, where notes don't sound.
/// Deserialising and [`Instrument::check`] verify the invariants; the zones are private,
/// and the other fields and the zones' are kept by the code that assigns them. Files
/// without a category, a tone filter or voice settings don't mention them; one without a
/// category is [`Category::Mine`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawInstrument")]
pub struct Instrument {
    pub name: String,
    #[serde(skip_serializing_if = "Category::is_mine")]
    pub category: Category,
    zones: Vec<Zone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<ToneFilter>,
    #[serde(skip_serializing_if = "VoiceSettings::is_default")]
    pub voice: VoiceSettings,
    pub gain: f32,
}

#[derive(Deserialize)]
struct RawInstrument {
    name: String,
    #[serde(default)]
    category: Category,
    zones: Vec<Zone>,
    #[serde(default)]
    filter: Option<ToneFilter>,
    #[serde(default)]
    voice: VoiceSettings,
    gain: f32,
}

impl TryFrom<RawInstrument> for Instrument {
    type Error = InstrumentError;

    fn try_from(raw: RawInstrument) -> Result<Self, InstrumentError> {
        let instrument = Instrument {
            name: raw.name,
            category: raw.category,
            zones: raw.zones,
            filter: raw.filter,
            voice: raw.voice,
            gain: raw.gain,
        };
        instrument.check()?;
        Ok(instrument)
    }
}

/// A POC instrument, as version 1 files hold it: a name, a sound's fields and a gain, side
/// by side.
#[derive(Deserialize)]
pub(crate) struct InstrumentV1 {
    name: String,
    #[serde(flatten)]
    sound: Sound,
    gain: f32,
}

impl TryFrom<InstrumentV1> for Instrument {
    type Error = InstrumentError;

    /// One zone over every key and velocity, holding the POC sound unchanged (MVP design
    /// §3.4).
    fn try_from(v1: InstrumentV1) -> Result<Self, InstrumentError> {
        let instrument = Instrument {
            name: v1.name,
            category: Category::Mine,
            zones: vec![Zone::everywhere(v1.sound)],
            filter: None,
            voice: VoiceSettings::default(),
            gain: v1.gain,
        };
        instrument.check()?;
        Ok(instrument)
    }
}

/// What makes an instrument invalid.
#[derive(Clone, Debug, PartialEq)]
pub enum InstrumentError {
    ZoneCount(usize),
    ZoneOutOfRange(usize),
    /// Two zones overlap where they may not: their keys meet but differ, they share a
    /// velocity with a third zone over the same keys, or one starts softer and ends louder
    /// than the other.
    ZonesOverlap(usize, usize),
    KeyframeCount(usize),
    WaveOutsideDomain(usize),
    EnvelopeOutsideDomain(&'static str),
    GainOutOfRange(&'static str),
    BoostOutOfRange,
    NoiseBandCount(usize),
    /// A noise band's cutoff, Q or gain is out of range.
    NoiseBandOutOfRange(usize),
    ToneFilterOutOfRange,
    VoiceOutOfRange,
    LfoOutOfRange(usize),
}

impl fmt::Display for InstrumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneCount(n) => {
                write!(f, "an instrument needs 1 to {MAX_ZONES} zones, not {n}")
            }
            Self::ZoneOutOfRange(i) => write!(
                f,
                "zone {} has keys, velocities or a root key out of range",
                i + 1
            ),
            Self::ZonesOverlap(a, b) => write!(
                f,
                "zones {} and {} overlap: zones that share keys must have the same keys, \
                 no velocity may be in more than two of them, and none may start softer \
                 and end louder than another",
                a + 1,
                b + 1
            ),
            Self::KeyframeCount(n) => write!(
                f,
                "a sound needs 1 to {MAX_KEYFRAMES} wave keyframes, not {n}"
            ),
            Self::WaveOutsideDomain(i) => {
                write!(f, "wave keyframe {} leaves the wave domain", i + 1)
            }
            Self::EnvelopeOutsideDomain(which) => {
                write!(f, "the {which} envelope leaves its domain")
            }
            Self::GainOutOfRange(which) => write!(f, "{which} must be between 0 and 1"),
            Self::BoostOutOfRange => {
                write!(f, "a sound's boost must be between 1 and {MAX_BOOST}")
            }
            Self::NoiseBandCount(n) => write!(
                f,
                "a noise layer needs 1 to {MAX_NOISE_BANDS} bands, not {n}"
            ),
            Self::NoiseBandOutOfRange(i) => write!(
                f,
                "noise band {} has its cutoff, Q or gain out of range",
                i + 1
            ),
            Self::ToneFilterOutOfRange => write!(
                f,
                "the tone filter's cutoff, resonance, key tracking, velocity or envelope depth \
                 is out of range"
            ),
            Self::VoiceOutOfRange => write!(
                f,
                "the voice settings are out of range: unison takes 1 to {MAX_UNISON} copies, \
                 detune {} to {} cents, spread 0 to 1, key-to-pan -1 to 1, velocity curve {} \
                 to {} and variation 0 to 1",
                DETUNE_CENTS_RANGE.start(),
                DETUNE_CENTS_RANGE.end(),
                VELOCITY_CURVE_RANGE.start(),
                VELOCITY_CURVE_RANGE.end()
            ),
            Self::LfoOutOfRange(i) => write!(
                f,
                "LFO {} is out of range: its rate takes {} to {} Hz or a 64th to a whole \
                 note, its fade-in 0 to {} s, and its depth 0 to 1200 cents, 24 dB, 4 octaves \
                 or 1 for the pan",
                i + 1,
                crate::lfo::LFO_HZ_RANGE.start(),
                crate::lfo::LFO_HZ_RANGE.end(),
                crate::lfo::LFO_FADE_RANGE.end(),
            ),
        }
    }
}

impl std::error::Error for InstrumentError {}

/// A curve through `points`, every segment linear.
fn linear(points: &[(f32, f32)]) -> Curve {
    Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .expect("a valid curve")
}

/// Whether `wave` keeps to [`Domain::WAVE`]: harmonics always do.
fn in_domain(wave: &Wave) -> bool {
    match wave {
        Wave::Curve(curve) => Domain::WAVE.contains(curve),
        Wave::Harmonics(_) => true,
    }
}

impl Sound {
    /// Init's sound: a triangle wave, 5 ms attack, full sustain, 100 ms release (design
    /// §10).
    pub fn init() -> Sound {
        Sound {
            waves: vec![Curve::triangle().into()],
            morph: Envelope::new(linear(&[(0.0, 0.0), (1.0, 0.0)]), None).expect("valid"),
            amp: Envelope::new(
                linear(&[(0.0, 0.0), (0.005, 1.0), (0.105, 0.0)]),
                Some(Sustain::Point(1)),
            )
            .expect("valid"),
            pitch: Envelope::new(linear(&[(0.0, 0.0), (1.0, 0.0)]), None).expect("valid"),
            tone_gain: 1.0,
            tone_level: None,
            partials: None,
            tones: None,
            noise: None,
            boost: 1.0,
            fine_tables: false,
        }
    }

    pub fn waves(&self) -> &[Wave] {
        &self.waves
    }

    /// Wave keyframe `i`, for editing: a curve with the curve edit operations, or a
    /// replacement for it. A curve put in its place must be in [`Domain::WAVE`].
    pub fn wave_mut(&mut self, i: usize) -> Option<&mut Wave> {
        self.waves.get_mut(i)
    }

    /// Inserts a copy of keyframe `i` after it; returns the copy's index, or `None` when
    /// the sound already has [`MAX_KEYFRAMES`] keyframes or `i` does not exist.
    pub fn duplicate_wave(&mut self, i: usize) -> Option<usize> {
        if self.waves.len() >= MAX_KEYFRAMES {
            return None;
        }
        let copy = self.waves.get(i)?.clone();
        self.waves.insert(i + 1, copy);
        Some(i + 1)
    }

    /// Adds `wave` as the last keyframe; returns its index, or `None` when the sound is
    /// full or `wave` is a curve outside [`Domain::WAVE`].
    pub fn push_wave(&mut self, wave: impl Into<Wave>) -> Option<usize> {
        let wave = wave.into();
        if self.waves.len() >= MAX_KEYFRAMES || !in_domain(&wave) {
            return None;
        }
        self.waves.push(wave);
        Some(self.waves.len() - 1)
    }

    /// Removes keyframe `i`, unless it is the only one.
    pub fn remove_wave(&mut self, i: usize) -> bool {
        if self.waves.len() <= 1 || i >= self.waves.len() {
            return false;
        }
        self.waves.remove(i);
        true
    }

    /// Checks the invariants listed on [`Sound`].
    pub fn check(&self) -> Result<(), InstrumentError> {
        if !(1..=MAX_KEYFRAMES).contains(&self.waves.len()) {
            return Err(InstrumentError::KeyframeCount(self.waves.len()));
        }
        if let Some(i) = self.waves.iter().position(|w| !in_domain(w)) {
            return Err(InstrumentError::WaveOutsideDomain(i));
        }
        let mut envelopes = vec![
            ("morph", &self.morph, Domain::MORPH),
            ("amp", &self.amp, Domain::LEVEL),
            ("pitch", &self.pitch, Domain::PITCH),
        ];
        if let Some(partials) = &self.partials {
            envelopes.push(("partials level", &partials.level, Domain::LEVEL));
        }
        if let Some(noise) = &self.noise {
            envelopes.push(("noise level", &noise.level, Domain::LEVEL));
        }
        if let Some(tone_level) = &self.tone_level {
            envelopes.push(("keyframes level", tone_level, Domain::LEVEL));
        }
        if let Some((which, ..)) = envelopes
            .iter()
            .find(|(_, env, domain)| !domain.contains(env.curve()))
        {
            return Err(InstrumentError::EnvelopeOutsideDomain(which));
        }
        if !(0.0..=1.0).contains(&self.tone_gain) {
            return Err(InstrumentError::GainOutOfRange("tone gain"));
        }
        if !(1.0..=MAX_BOOST).contains(&self.boost) {
            return Err(InstrumentError::BoostOutOfRange);
        }
        if let Some(noise) = &self.noise {
            noise.check_bands()?;
        }
        Ok(())
    }
}

impl Instrument {
    /// Whether the instrument uses one of 0.5's features, which 0.4 would open and lose,
    /// so it must be saved as version 3 (v0.5 design §6): an LFO (T24.2), or tones
    /// (T24.7).
    pub fn needs_version_3(&self) -> bool {
        !no_lfos(&self.voice.lfos) || self.zones.iter().any(|z| z.sound.tones.is_some())
    }

    /// "Init": Init's sound everywhere, at the default gain (design §10).
    pub fn init() -> Instrument {
        Instrument::new("Init", Sound::init())
    }

    /// An instrument of my own named `name` that plays `sound` on every key and velocity,
    /// at the default gain.
    pub fn new(name: impl Into<String>, sound: Sound) -> Instrument {
        Instrument {
            name: name.into(),
            category: Category::Mine,
            zones: vec![Zone::everywhere(sound)],
            filter: None,
            voice: VoiceSettings::default(),
            gain: DEFAULT_GAIN,
        }
    }

    /// An instrument of my own named `name` with `zones`, at the default gain, if they keep
    /// the invariants listed on [`Instrument`].
    pub fn from_zones(
        name: impl Into<String>,
        zones: Vec<Zone>,
    ) -> Result<Instrument, InstrumentError> {
        let instrument = Instrument {
            name: name.into(),
            category: Category::Mine,
            zones,
            filter: None,
            voice: VoiceSettings::default(),
            gain: DEFAULT_GAIN,
        };
        instrument.check()?;
        Ok(instrument)
    }

    pub fn zones(&self) -> &[Zone] {
        &self.zones
    }

    /// Zone `i`, for editing; its fields must stay in range, and its keys and velocities
    /// must keep the zone map's rules: [`Instrument::set_places`] moves zones safely.
    pub fn zone_mut(&mut self, i: usize) -> Option<&mut Zone> {
        self.zones.get_mut(i)
    }

    /// Moves the zones to `places`, one for each zone in order, if the places are in range
    /// and keep the zone map's rules; otherwise changes nothing and says why.
    pub fn set_places(&mut self, places: &[Place]) -> Result<(), InstrumentError> {
        if places.len() != self.zones.len() {
            return Err(InstrumentError::ZoneCount(places.len()));
        }
        for (i, &place) in places.iter().enumerate() {
            check_place(place, i)?;
        }
        check_zone_map(places)?;
        for (zone, &(keys, velocities)) in self.zones.iter_mut().zip(places) {
            zone.keys = keys;
            zone.velocities = velocities;
        }
        Ok(())
    }

    /// Puts `zone` in at place `i` (at most the number of zones), if the instrument then
    /// keeps its invariants; otherwise changes nothing and says why.
    pub fn insert_zone(&mut self, i: usize, zone: Zone) -> Result<(), InstrumentError> {
        let count = self.zones.len() + 1;
        if count > MAX_ZONES {
            return Err(InstrumentError::ZoneCount(count));
        }
        zone.check(i)?;
        let mut places: Vec<Place> = self.zones.iter().map(Zone::place).collect();
        places.insert(i, zone.place());
        check_zone_map(&places)?;
        self.zones.insert(i, zone);
        Ok(())
    }

    /// Takes zone `i` out and returns it, unless it is the only one.
    pub fn remove_zone(&mut self, i: usize) -> Option<Zone> {
        (self.zones.len() > 1 && i < self.zones.len()).then(|| self.zones.remove(i))
    }

    /// Checks the invariants listed on [`Instrument`].
    pub fn check(&self) -> Result<(), InstrumentError> {
        if !(1..=MAX_ZONES).contains(&self.zones.len()) {
            return Err(InstrumentError::ZoneCount(self.zones.len()));
        }
        for (i, zone) in self.zones.iter().enumerate() {
            zone.check(i)?;
        }
        let places: Vec<Place> = self.zones.iter().map(Zone::place).collect();
        check_zone_map(&places)?;
        if let Some(filter) = &self.filter {
            filter.check()?;
        }
        self.voice.check()?;
        if !(0.0..=1.0).contains(&self.gain) {
            return Err(InstrumentError::GainOutOfRange("gain"));
        }
        Ok(())
    }
}

/// Checks that zones at `places` overlap only as velocity layers over the same keys, at
/// most two at any velocity, and none starting softer and ending louder than another:
/// the zone map's rules, for an edit to try before it is made.
pub fn check_zone_map(places: &[Place]) -> Result<(), InstrumentError> {
    for (i, &(keys, (soft, loud))) in places.iter().enumerate() {
        for (j, &(other, (other_soft, other_loud))) in places.iter().enumerate().skip(i + 1) {
            let meet = keys.0 <= other.1 && other.0 <= keys.1;
            if meet && keys != other {
                return Err(InstrumentError::ZonesOverlap(i, j));
            }
            // A layer around another would crossfade into it and jump straight back out.
            let nested = (soft < other_soft && other_loud < loud)
                || (other_soft < soft && loud < other_loud);
            if keys == other && nested {
                return Err(InstrumentError::ZonesOverlap(i, j));
            }
        }
        // Wherever three layers overlap, one of them starts there: checking each zone's
        // softest velocity finds every such place.
        let mut layers = places
            .iter()
            .enumerate()
            .filter(|&(j, &(other, velocities))| {
                j != i && other == keys && velocities.0 <= soft && soft <= velocities.1
            });
        if let (Some((j, _)), Some((k, _))) = (layers.next(), layers.next()) {
            return Err(InstrumentError::ZonesOverlap(j, k));
        }
    }
    Ok(())
}

/// An instrument baked for the audio thread. Immutable once built.
#[derive(Debug)]
pub struct BakedInstrument {
    zones: Vec<BakedZone>,
    /// Each key's zones, as places in `zones`, softest velocities first.
    keys: Box<[Box<[u8]>]>,
    pub filter: Option<BakedToneFilter>,
    /// How its voices play its notes.
    pub voice: VoiceSettings,
    pub gain: f32,
}

/// A tone filter baked for the audio thread: its envelope sampled, its resonance as Q.
#[derive(Debug)]
pub struct BakedToneFilter {
    pub mode: FilterMode,
    pub cutoff_hz: f32,
    pub q: f32,
    pub key_track: f32,
    pub velocity_octaves: f32,
    /// The envelope and its depth in octaves.
    pub envelope: Option<(BakedEnvelope, f32)>,
}

impl BakedToneFilter {
    fn bake(filter: &ToneFilter) -> Self {
        Self {
            mode: filter.mode,
            cutoff_hz: filter.cutoff_hz,
            q: filter.q(),
            key_track: filter.key_track,
            velocity_octaves: filter.velocity_octaves,
            envelope: filter
                .envelope
                .as_ref()
                .map(|(envelope, depth)| (BakedEnvelope::bake(envelope), *depth)),
        }
    }
}

/// A zone baked for the audio thread.
#[derive(Debug)]
pub struct BakedZone {
    /// The lowest and highest key, inclusive.
    pub keys: (u8, u8),
    /// The lowest and highest velocity, inclusive.
    pub velocities: (f32, f32),
    pub root: u8,
    pub fixed_pitch: bool,
    /// A new note in this group fades the track's other voices in it.
    pub choke: Option<u8>,
    /// Keyframes with the levels the zone's notes can reach. Shared through the cache, so
    /// the same keyframe at the same levels is stored once, and an edit to one keyframe
    /// re-bakes only that one.
    pub waves: Vec<Arc<BakedWave>>,
    pub morph: BakedEnvelope,
    pub amp: BakedEnvelope,
    pub pitch: BakedEnvelope,
    pub tone_gain: f32,
    /// The keyframes' own level, if the sound has one.
    pub tone_level: Option<BakedEnvelope>,
    /// The whole sound's gain above its amp.
    pub boost: f32,
    pub partials: Option<BakedPartials>,
    pub tones: Option<BakedTones>,
    pub noise: Option<BakedNoise>,
}

#[derive(Debug)]
pub struct BakedNoise {
    pub level: BakedEnvelope,
    /// 1 to [`MAX_NOISE_BANDS`].
    pub bands: Vec<NoiseBand>,
    /// Each band's own level, baked: as many as `bands`.
    pub band_levels: Vec<Option<BakedEnvelope>>,
    pub follows_amp: bool,
}

/// The zones a note plays, each with its weight; the weights sum to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneChoice {
    zones: [(usize, f32); 2],
    count: usize,
}

impl ZoneChoice {
    fn one(zone: usize) -> Self {
        Self {
            zones: [(zone, 1.0), (zone, 0.0)],
            count: 1,
        }
    }

    /// The zones as (place among the instrument's zones, weight): one at weight 1, or two
    /// crossfading, the softer layer first.
    pub fn zones(&self) -> &[(usize, f32)] {
        &self.zones[..self.count]
    }
}

impl BakedZone {
    /// The frequency a note on `key` plays at before its pitch envelope: the key's own, or
    /// the root's for a fixed-pitch zone.
    pub fn freq(&self, key: u8) -> f64 {
        key_freq(if self.fixed_pitch { self.root } else { key })
    }
}

impl BakedInstrument {
    /// `zones` and the table of each key's zones, softest velocities first, with no tone
    /// filter and the default voice settings.
    fn new(zones: Vec<BakedZone>, gain: f32) -> Self {
        let keys = (0..=127_u8)
            .map(|key| {
                let mut here: Vec<u8> = (0..zones.len())
                    .filter(|&z| (zones[z].keys.0..=zones[z].keys.1).contains(&key))
                    .map(|z| u8::try_from(z).expect("at most MAX_ZONES, 256"))
                    .collect();
                here.sort_by(|&a, &b| {
                    let (a, b) = (
                        zones[usize::from(a)].velocities,
                        zones[usize::from(b)].velocities,
                    );
                    a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
                });
                here.into_boxed_slice()
            })
            .collect();
        Self {
            zones,
            keys,
            filter: None,
            voice: VoiceSettings::default(),
            gain,
        }
    }

    /// `wave` over every key and velocity with Init's envelopes and gains: a lone cycle to
    /// audition.
    pub fn from_wave(wave: BakedWave) -> Self {
        let init = Sound::init();
        let zone = BakedZone {
            keys: (0, 127),
            velocities: (0.0, 1.0),
            root: DEFAULT_ROOT,
            fixed_pitch: false,
            choke: None,
            waves: vec![Arc::new(wave)],
            morph: BakedEnvelope::bake(&init.morph),
            amp: BakedEnvelope::bake(&init.amp),
            pitch: BakedEnvelope::bake(&init.pitch),
            tone_gain: init.tone_gain,
            tone_level: None,
            partials: None,
            tones: None,
            noise: None,
            boost: init.boost,
        };
        Self::new(vec![zone], DEFAULT_GAIN)
    }

    pub fn zones(&self) -> &[BakedZone] {
        &self.zones
    }

    /// Zone `i`, for tests that swap in tables of their own.
    #[cfg(test)]
    pub(crate) fn zone_mut(&mut self, i: usize) -> &mut BakedZone {
        &mut self.zones[i]
    }

    /// The zones a note on `key` at velocity `vel` plays (MVP design §4.1): the zone whose
    /// velocities hold `vel`, or the two whose velocities overlap there. A note in an
    /// overlap blends the two by its place in it: at the overlap's soft edge all the softer
    /// zone, at its loud edge all the louder one. Where two layers only touch, the louder
    /// one plays. `None` in a gap, where the note doesn't sound.
    pub fn choose(&self, key: u8, vel: f32) -> Option<ZoneChoice> {
        let mut holding = self
            .keys
            .get(usize::from(key))?
            .iter()
            .map(|&z| usize::from(z))
            .filter(|&z| {
                let (soft, loud) = self.zones[z].velocities;
                soft <= vel && vel <= loud
            });
        let softer = holding.next()?;
        let Some(louder) = holding.next() else {
            return Some(ZoneChoice::one(softer));
        };
        let start = self.zones[louder].velocities.0;
        let end = self.zones[softer]
            .velocities
            .1
            .min(self.zones[louder].velocities.1);
        let weight = if end > start {
            (vel - start) / (end - start)
        } else {
            1.0
        };
        Some(if weight >= 1.0 {
            ZoneChoice::one(louder)
        } else if weight <= 0.0 {
            ZoneChoice::one(softer)
        } else {
            ZoneChoice {
                zones: [(softer, 1.0 - weight), (louder, weight)],
                count: 2,
            }
        })
    }
}

/// Bakes instruments. Keyframes come from a cache shared with the bakers made by
/// [`InstrumentBaker::sharing_cache`], so a keyframe is baked again only when no bake of
/// it at the same levels is still in use.
pub struct InstrumentBaker {
    baker: Baker,
    /// Locked only to look up and to store bakes, never while baking.
    cache: Arc<Mutex<WaveCache>>,
    max_rate: f32,
}

impl Default for InstrumentBaker {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentBaker {
    /// A baker with a cache of its own, for sample rates up to [`DEFAULT_MAX_RATE`].
    pub fn new() -> Self {
        Self {
            baker: Baker::new(),
            cache: Arc::default(),
            max_rate: DEFAULT_MAX_RATE,
        }
    }

    /// Another baker, with FFT plans of its own (so it can bake on another thread), that
    /// shares this one's cache and maximum rate.
    pub fn sharing_cache(&self) -> Self {
        Self {
            baker: Baker::new(),
            cache: Arc::clone(&self.cache),
            max_rate: self.max_rate,
        }
    }

    /// The fastest sample rate its bakes serve: each zone keeps the levels its notes can
    /// reach at rates up to this.
    pub fn max_rate(&self) -> f32 {
        self.max_rate
    }

    /// Sets the fastest sample rate later bakes serve, for a device faster than
    /// [`DEFAULT_MAX_RATE`]. Slower devices need no change.
    pub fn set_max_rate(&mut self, rate: f32) {
        self.max_rate = rate;
    }

    /// Bakes every zone of `instrument` and the table that picks them by key.
    pub fn bake(&mut self, instrument: &Instrument) -> BakedInstrument {
        let zones = instrument
            .zones
            .iter()
            .map(|zone| self.bake_zone(zone))
            .collect();
        BakedInstrument {
            filter: instrument.filter.as_ref().map(BakedToneFilter::bake),
            voice: instrument.voice,
            ..BakedInstrument::new(zones, instrument.gain)
        }
    }

    fn bake_zone(&mut self, zone: &Zone) -> BakedZone {
        let sound = &zone.sound;
        let pitch = BakedEnvelope::bake(&sound.pitch);
        let first = first_level(zone, &pitch, self.max_rate);
        BakedZone {
            keys: zone.keys,
            velocities: zone.velocities,
            root: zone.root,
            fixed_pitch: zone.fixed_pitch,
            choke: zone.choke,
            waves: sound
                .waves
                .iter()
                .map(|wave| self.bake_wave(wave, first, sound.fine_tables))
                .collect(),
            morph: BakedEnvelope::bake(&sound.morph),
            amp: BakedEnvelope::bake(&sound.amp),
            pitch,
            tone_gain: sound.tone_gain,
            tone_level: sound.tone_level.as_ref().map(BakedEnvelope::bake),
            boost: sound.boost,
            partials: sound.partials.as_ref().map(BakedPartials::bake),
            tones: sound.tones.as_ref().map(BakedTones::bake),
            noise: sound.noise.as_ref().map(|n| BakedNoise {
                level: BakedEnvelope::bake(&n.level),
                bands: n.bands.clone(),
                band_levels: (n.bands.iter())
                    .map(|b| b.level.as_ref().map(BakedEnvelope::bake))
                    .collect(),
                follows_amp: n.follows_amp,
            }),
        }
    }

    /// `wave` baked from `first_level`, `fine` or by octaves: from the cache, or baked and
    /// stored there.
    fn bake_wave(&mut self, wave: &Wave, first_level: usize, fine: bool) -> Arc<BakedWave> {
        let cached = self.cache.lock().get(wave, first_level, fine);
        if let Some(baked) = cached {
            return baked;
        }
        let baked = Arc::new(self.baker.bake_wave_from(wave, first_level, fine));
        self.cache.lock().insert(wave, first_level, baked)
    }
}

/// The lowest table level `zone` plays at sample rates up to `max_rate` (MVP design §4.2):
/// the level of its lowest frequency, which is its lowest key's (or its root's, at fixed
/// pitch) lowered by the lowest value of its pitch envelope, `pitch`. A zone too high to
/// sound at all keeps just the top level. Its levels are fine if its sound's tables are.
fn first_level(zone: &Zone, pitch: &BakedEnvelope, max_rate: f32) -> usize {
    let key = if zone.fixed_pitch {
        zone.root
    } else {
        zone.keys.0
    };
    let lowest = key_freq(key) * f64::from(pitch.lowest() / 12.0).exp2();
    let fine = zone.sound.fine_tables;
    level_in(lowest as f32, max_rate, fine).unwrap_or(levels(fine) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::partials::{Beat, Partial, PartialsError};
    use crate::wave::Harmonics;

    fn kick_like() -> Instrument {
        let mut sound = Sound::init();
        sound.push_wave(Curve::saw()).unwrap();
        let bars = Harmonics::new(vec![1.0, 0.0, 0.3], vec![0.0, 0.0, 1.0]).unwrap();
        sound.push_wave(bars).unwrap();
        sound.amp = Envelope::new(linear(&[(0.0, 1.0), (0.4, 0.0)]), None).unwrap();
        sound.pitch = Envelope::new(linear(&[(0.0, 24.0), (0.05, 0.0)]), None).unwrap();
        sound.noise = Some(NoiseLayer::single(
            Envelope::new(linear(&[(0.0, 0.5), (0.005, 0.0)]), None).unwrap(),
            NoiseFilter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3000.0,
                q: 0.7,
            },
        ));
        Instrument::new("Test", sound)
    }

    /// Init's sound over `keys` and `velocities`, rooted at the lowest key.
    fn zone(keys: (u8, u8), velocities: (f32, f32)) -> Zone {
        Zone {
            keys,
            velocities,
            root: keys.0,
            ..Zone::everywhere(Sound::init())
        }
    }

    /// The zones' places and weights, the weights rounded to 1/1000.
    fn chosen(inst: &BakedInstrument, key: u8, vel: f32) -> Option<Vec<(usize, f32)>> {
        let choice = inst.choose(key, vel)?;
        let round = |w: f32| (w * 1000.0).round() / 1000.0;
        Some(choice.zones().iter().map(|&(z, w)| (z, round(w))).collect())
    }

    #[test]
    fn init_is_valid_and_survives_a_json_round_trip() {
        for inst in [Instrument::init(), kick_like()] {
            inst.check().unwrap();
            let json = serde_json::to_string(&inst).unwrap();
            assert_eq!(serde_json::from_str::<Instrument>(&json).unwrap(), inst);
        }
    }

    #[test]
    fn deserialising_rejects_invalid_instruments() {
        let reject = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut json = serde_json::to_value(kick_like()).unwrap();
            edit(&mut json);
            serde_json::from_value::<Instrument>(json)
                .unwrap_err()
                .to_string()
        };
        let sound = |j: &mut serde_json::Value| j["zones"][0]["sound"].take();
        let put = |j: &mut serde_json::Value, s| j["zones"][0]["sound"] = s;
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["waves"] = serde_json::json!([]);
                put(j, s);
            })
            .contains("1 to 16")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["waves"][0]["points"][1]["y"] = 1.5.into();
                put(j, s);
            })
            .contains("wave keyframe 1")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["waves"][2]["amps"][1] = (-0.5).into();
                put(j, s);
            })
            .contains("harmonic 2's amplitude must be a number, 0 or more")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["waves"][2]["phases"] = serde_json::json!([0.0]);
                put(j, s);
            })
            .contains("3 harmonic amplitudes need as many phases, not 1")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["pitch"]["curve"]["points"][0]["y"] = 60.into();
                put(j, s);
            })
            .contains("pitch")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["noise"]["bands"][0]["filter"]["q"] = 0.into();
                put(j, s);
            })
            .contains("noise band 1 has its cutoff, Q or gain out of range")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["boost"] = 5.into();
                put(j, s);
            })
            .contains("boost must be between 1 and 4")
        );
        assert!(
            reject(&|j| {
                let mut s = sound(j);
                s["tone_level"] = s["amp"].clone();
                s["tone_level"]["curve"]["points"][0]["y"] = 2.into();
                put(j, s);
            })
            .contains("keyframes level")
        );
        assert!(reject(&|j| j["gain"] = 2.into()).contains("gain"));
        assert!(reject(&|j| j["zones"] = serde_json::json!([])).contains("1 to 256 zones"));
        for bad in [
            ("keys", serde_json::json!([64, 63])),
            ("keys", serde_json::json!([0, 128])),
            ("velocities", serde_json::json!([0.5, 0.25])),
            ("velocities", serde_json::json!([0.0, 1.5])),
            ("root", serde_json::json!(200)),
        ] {
            let message = reject(&|j| j["zones"][0][bad.0] = bad.1.clone());
            assert!(message.contains("zone 1"), "{bad:?}: {message}");
        }
    }

    #[test]
    fn partials_are_saved_only_when_a_sound_has_them_and_checked_on_load() {
        let json = serde_json::to_value(Sound::init()).unwrap();
        assert!(json.get("partials").is_none(), "{json}");
        let partial = Partial {
            ratio: 2.76,
            gain: 0.5,
            attack: 0.0,
            decay: 1.2,
            knee: None,
            decay2: None,
            beat: None,
        };
        let level = || Envelope::new(linear(&[(0.0, 1.0), (1.0, 0.5)]), None).unwrap();
        let mut sound = Sound::init();
        sound.partials = Some(Partials::new(level(), vec![partial]).unwrap());
        let json = serde_json::to_value(&sound).unwrap();
        assert_eq!(
            serde_json::from_value::<Sound>(json.clone()).unwrap(),
            sound
        );
        // Without a second stage or a beat a partial saves no knee, decay2 or beat; with
        // them, they load back.
        let saved = &json["partials"]["partials"][0];
        assert!(
            saved.get("knee").is_none() && saved.get("decay2").is_none(),
            "{saved}"
        );
        assert!(saved.get("beat").is_none(), "{saved}");
        let beating = Partial {
            beat: Some(Beat {
                hz: 1.5,
                depth: 0.25,
                decay: 4.0,
                phase: 90.0,
            }),
            ..partial
        };
        let mut with_beat = sound.clone();
        with_beat.partials = Some(Partials::new(level(), vec![beating]).unwrap());
        let text = serde_json::to_string(&with_beat).unwrap();
        assert!(
            text.contains("\"beat\":{\"hz\":1.5,\"depth\":0.25,\"decay\":4.0,\"phase\":90.0}"),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<Sound>(&text).unwrap(), with_beat);
        let two_stage = Partial {
            knee: Some(24.0),
            decay2: Some(6.5),
            ..partial
        };
        let mut with_knee = sound.clone();
        with_knee.partials = Some(Partials::new(level(), vec![two_stage]).unwrap());
        let text = serde_json::to_string(&with_knee).unwrap();
        assert!(text.contains("\"knee\":24.0,\"decay2\":6.5"), "{text}");
        assert_eq!(serde_json::from_str::<Sound>(&text).unwrap(), with_knee);

        let reject = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut json = json.clone();
            edit(&mut json["partials"]);
            serde_json::from_value::<Sound>(json)
                .unwrap_err()
                .to_string()
        };
        for (field, value, message) in [
            ("ratio", 0.0, "partial 1's ratio must be a number above 0"),
            ("gain", 1.5, "partial 1's gain must be between 0 and 1"),
            (
                "attack",
                -0.1,
                "partial 1's attack must be a number of seconds, 0 or more",
            ),
            (
                "decay",
                0.0,
                "partial 1's decay must be a number of seconds above 0",
            ),
        ] {
            let error = reject(&|p| p["partials"][0][field] = value.into());
            assert!(error.contains(message), "{error}");
        }
        let second = |knee: serde_json::Value, decay2: serde_json::Value| {
            reject(&|p| {
                p["partials"][0]["knee"] = knee.clone();
                p["partials"][0]["decay2"] = decay2.clone();
            })
        };
        for (knee, decay2, message) in [
            (
                0.0.into(),
                2.0.into(),
                "partial 1's knee must be a number of dB above 0",
            ),
            (
                20.0.into(),
                (-1.0).into(),
                "partial 1's decay2 must be a number of seconds above 0",
            ),
            (
                20.0.into(),
                serde_json::Value::Null,
                "partial 1's knee and decay2 must be given together, or neither",
            ),
        ] {
            let error = second(knee, decay2);
            assert!(error.contains(message), "{error}");
        }
        let beat = |field: &str, value: serde_json::Value| {
            let mut json = serde_json::to_value(&with_beat).unwrap();
            json["partials"]["partials"][0]["beat"][field] = value;
            serde_json::from_value::<Sound>(json)
                .unwrap_err()
                .to_string()
        };
        for (field, value, message) in [
            (
                "hz",
                0.0,
                "partial 1's beat must be above 0 and at most 50 Hz",
            ),
            (
                "hz",
                51.0,
                "partial 1's beat must be above 0 and at most 50 Hz",
            ),
            (
                "depth",
                1.5,
                "partial 1's beat depth must be between 0 and 1",
            ),
            (
                "decay",
                -2.0,
                "partial 1's beat decay must be a number of seconds above 0",
            ),
            (
                "phase",
                360.0,
                "partial 1's beat phase must be a number of degrees, 0 or more and under 360",
            ),
        ] {
            let error = beat(field, value.into());
            assert!(error.contains(message), "{error}");
        }
        let error = reject(&|p| p["partials"] = serde_json::json!([]));
        assert!(
            error.contains("a sound needs 1 to 64 partials, not 0"),
            "{error}"
        );
        let error = reject(&|p| p["partials"] = serde_json::to_value(vec![partial; 65]).unwrap());
        assert!(error.contains("not 65"), "{error}");
        let error = reject(&|p| p["level"]["curve"]["points"][0]["y"] = 2.into());
        assert!(error.contains("partials level"), "{error}");
        assert_eq!(
            Partials::new(
                level(),
                vec![Partial {
                    ratio: f32::NAN,
                    ..partial
                }]
            ),
            Err(PartialsError::Ratio(0))
        );
    }

    #[test]
    fn keyframes_stay_between_1_and_8() {
        let mut sound = Sound::init();
        assert!(!sound.remove_wave(0));
        for _ in 1..MAX_KEYFRAMES {
            assert!(sound.duplicate_wave(0).is_some());
        }
        assert_eq!(sound.duplicate_wave(0), None);
        assert_eq!(sound.push_wave(Curve::saw()), None);
        assert!(sound.remove_wave(7));
        let outside = Curve::new(
            vec![Point::new(0.0, 0.0), Point::new(0.5, 0.0)],
            vec![Interp::Linear],
        )
        .unwrap();
        assert_eq!(sound.push_wave(outside), None);
        sound.check().unwrap();
    }

    #[test]
    fn rebaking_reuses_unchanged_keyframes() {
        let mut inst = kick_like();
        let mut baker = InstrumentBaker::new();
        let first = baker.bake(&inst);
        let sound = &mut inst.zone_mut(0).unwrap().sound;
        let Some(Wave::Curve(wave)) = sound.wave_mut(1) else {
            panic!("the saw is a curve")
        };
        wave.move_point(&Domain::WAVE, 1, 1.0, 0.5);
        let second = baker.bake(&inst);
        let (first, second) = (&first.zones()[0], &second.zones()[0]);
        assert!(Arc::ptr_eq(&first.waves[0], &second.waves[0]));
        assert!(Arc::ptr_eq(&first.waves[2], &second.waves[2]));
        assert!(!Arc::ptr_eq(&first.waves[1], &second.waves[1]));
        assert_eq!(second.pitch.value_at(0.0), 24.0);
        assert_eq!(
            second.noise.as_ref().unwrap().bands[0].filter.cutoff_hz,
            3000.0
        );
    }

    #[test]
    fn zones_move_join_and_leave_only_as_the_zone_map_allows() {
        let mut inst = Instrument::from_zones(
            "Test",
            vec![zone((40, 50), (0.0, 0.5)), zone((40, 50), (0.5, 1.0))],
        )
        .unwrap();
        // Both layers move to new keys together; one alone would overlap the other.
        inst.set_places(&[((40, 45), (0.0, 0.6)), ((40, 45), (0.4, 1.0))])
            .unwrap();
        assert_eq!(inst.zones()[1].place(), ((40, 45), (0.4, 1.0)));
        let before = inst.clone();
        let refused = inst.set_places(&[((40, 46), (0.0, 0.6)), ((40, 45), (0.4, 1.0))]);
        assert_eq!(refused, Err(InstrumentError::ZonesOverlap(0, 1)));
        let backwards = inst.set_places(&[((46, 40), (0.0, 0.6)), ((40, 45), (0.4, 1.0))]);
        assert_eq!(backwards, Err(InstrumentError::ZoneOutOfRange(0)));
        assert_eq!(inst, before, "a refused move changes nothing");

        // A third layer may not overlap where two already do.
        let third = inst.insert_zone(2, zone((40, 45), (0.5, 1.0)));
        assert_eq!(third, Err(InstrumentError::ZonesOverlap(0, 1)));
        inst.insert_zone(0, zone((60, 70), (0.0, 1.0))).unwrap();
        assert_eq!(inst.zones()[0].keys, (60, 70));
        assert_eq!(inst.remove_zone(0).map(|z| z.keys), Some((60, 70)));
        assert_eq!(inst, before);
        assert!(inst.remove_zone(1).is_some());
        assert!(inst.remove_zone(0).is_none(), "an instrument keeps a zone");
    }

    #[test]
    fn noise_bands_and_partials_are_added_and_removed_within_their_limits() {
        let mut noise = kick_like().zones()[0].sound.noise.clone().unwrap();
        let band = noise.bands()[0].clone();
        for i in 1..MAX_NOISE_BANDS {
            assert_eq!(noise.push_band(band.clone()), Ok(i));
        }
        assert_eq!(
            noise.push_band(band.clone()),
            Err(InstrumentError::NoiseBandCount(MAX_NOISE_BANDS + 1))
        );
        assert!(noise.remove_band(2));
        // A gain up to MAX_NOISE_GAIN is in range, past it not; a band's own level
        // outside 0..=1 is refused too.
        let loudest = NoiseBand {
            gain: MAX_NOISE_GAIN,
            ..band.clone()
        };
        assert_eq!(noise.push_band(loudest), Ok(MAX_NOISE_BANDS - 1));
        assert!(noise.remove_band(MAX_NOISE_BANDS - 1));
        let loud = NoiseBand {
            gain: 1.01 * MAX_NOISE_GAIN,
            ..band.clone()
        };
        let at = MAX_NOISE_BANDS - 1;
        assert_eq!(
            noise.push_band(loud),
            Err(InstrumentError::NoiseBandOutOfRange(at))
        );
        let mut over_one = Envelope::new(linear(&[(0.0, 1.0), (0.1, 1.0)]), None).unwrap();
        over_one.move_point(&Domain::PITCH, 1, 0.1, 2.0);
        let level = Some(over_one);
        assert_eq!(
            noise.push_band(NoiseBand { level, ..band }),
            Err(InstrumentError::EnvelopeOutsideDomain("noise band level"))
        );
        assert_eq!(noise.bands().len(), MAX_NOISE_BANDS - 1);
        while noise.remove_band(0) {}
        assert_eq!(noise.bands().len(), 1);

        let partial = Partial {
            ratio: 2.0,
            gain: 0.5,
            attack: 0.0,
            decay: 1.0,
            knee: None,
            decay2: None,
            beat: None,
        };
        let mut partials = Partials::new(Sound::init().amp, vec![partial]).unwrap();
        let bad = Partial {
            ratio: 0.0,
            ..partial
        };
        assert_eq!(partials.push(bad), Err(PartialsError::Ratio(1)));
        assert_eq!(partials.set(0, bad), Err(PartialsError::Ratio(0)));
        let higher = Partial {
            ratio: 3.0,
            ..partial
        };
        assert_eq!(partials.push(higher), Ok(1));
        partials.set(0, higher).unwrap();
        assert_eq!(partials.partials(), [higher, higher]);
        assert!(partials.remove(1) && !partials.remove(0));
        for _ in 1..crate::partials::MAX_PARTIALS {
            partials.push(partial).unwrap();
        }
        assert_eq!(
            partials.push(partial),
            Err(PartialsError::Count(crate::partials::MAX_PARTIALS + 1))
        );
    }

    #[test]
    fn zones_overlap_only_as_velocity_layers_over_the_same_keys() {
        let map = |zones: Vec<Zone>| Instrument::from_zones("Test", zones).map(|_| ());
        // Gaps, and layers that overlap two at a time, are fine.
        map(vec![zone((0, 10), (0.0, 1.0)), zone((20, 30), (0.2, 0.8))]).unwrap();
        map(vec![
            zone((40, 50), (0.0, 0.5)),
            zone((40, 50), (0.4, 0.8)),
            zone((40, 50), (0.7, 1.0)),
        ])
        .unwrap();
        // Keys that meet must be the same keys.
        let err = map(vec![zone((0, 10), (0.0, 1.0)), zone((10, 20), (0.0, 1.0))]).unwrap_err();
        assert_eq!(err, InstrumentError::ZonesOverlap(0, 1));
        assert!(
            err.to_string().starts_with("zones 1 and 2 overlap"),
            "{err}"
        );
        let nested = map(vec![zone((0, 30), (0.0, 0.5)), zone((10, 20), (0.6, 1.0))]);
        assert_eq!(nested, Err(InstrumentError::ZonesOverlap(0, 1)));
        // No velocity in three layers.
        let three = map(vec![
            zone((40, 50), (0.0, 0.6)),
            zone((40, 50), (0.4, 1.0)),
            zone((40, 50), (0.5, 1.0)),
        ]);
        assert_eq!(three, Err(InstrumentError::ZonesOverlap(0, 1)));
        // No layer inside another, starting softer and ending louder: the crossfade would
        // reach the inner layer and jump straight back to the outer one above it.
        for nested in [
            vec![zone((40, 50), (0.0, 1.0)), zone((40, 50), (0.4, 0.6))],
            vec![zone((40, 50), (0.4, 0.6)), zone((40, 50), (0.0, 1.0))],
        ] {
            let err = map(nested).unwrap_err();
            assert_eq!(err, InstrumentError::ZonesOverlap(0, 1));
            assert!(err.to_string().contains("end louder"), "{err}");
        }
        // Layers sharing their soft or loud edge crossfade without a jump.
        map(vec![zone((40, 50), (0.0, 1.0)), zone((40, 50), (0.0, 0.6))]).unwrap();
        map(vec![zone((40, 50), (0.0, 1.0)), zone((40, 50), (0.5, 1.0))]).unwrap();
        // Files are checked too.
        let mut json = serde_json::to_value(Instrument::init()).unwrap();
        let zones = [zone((0, 64), (0.0, 1.0)), zone((60, 127), (0.0, 1.0))];
        json["zones"] = serde_json::to_value(zones).unwrap();
        let message = serde_json::from_value::<Instrument>(json)
            .unwrap_err()
            .to_string();
        assert!(message.contains("zones 1 and 2 overlap"), "{message}");
    }

    #[test]
    fn a_velocity_picks_its_zone_and_a_gap_plays_nothing() {
        let inst = Instrument::from_zones(
            "Layers",
            vec![
                zone((0, 59), (0.0, 1.0)),
                // Listed loud layer first: the key table orders them by velocity.
                zone((60, 71), (0.4, 1.0)),
                zone((60, 71), (0.0, 0.6)),
                zone((72, 72), (0.5, 1.0)),
                // Two layers that only touch.
                zone((80, 90), (0.0, 0.5)),
                zone((80, 90), (0.5, 1.0)),
            ],
        )
        .unwrap();
        let baked = InstrumentBaker::new().bake(&inst);
        assert_eq!(chosen(&baked, 30, 0.1), Some(vec![(0, 1.0)]));
        assert_eq!(chosen(&baked, 65, 0.2), Some(vec![(2, 1.0)]));
        assert_eq!(chosen(&baked, 65, 0.9), Some(vec![(1, 1.0)]));
        assert_eq!(chosen(&baked, 72, 0.7), Some(vec![(3, 1.0)]));
        assert_eq!(chosen(&baked, 85, 0.5), Some(vec![(5, 1.0)]));
        // Gaps: below a zone's velocities, and keys no zone covers.
        assert_eq!(chosen(&baked, 72, 0.3), None);
        assert_eq!(chosen(&baked, 75, 1.0), None);
        assert_eq!(chosen(&baked, 127, 0.5), None);
    }

    #[test]
    fn a_note_in_an_overlap_blends_its_two_zones_by_its_place_in_it() {
        let inst = Instrument::from_zones(
            "Crossfade",
            vec![zone((60, 71), (0.0, 0.6)), zone((60, 71), (0.4, 1.0))],
        )
        .unwrap();
        let baked = InstrumentBaker::new().bake(&inst);
        // The overlap's soft edge is all the soft layer, its loud edge all the loud one.
        assert_eq!(chosen(&baked, 64, 0.4), Some(vec![(0, 1.0)]));
        assert_eq!(chosen(&baked, 64, 0.6), Some(vec![(1, 1.0)]));
        assert_eq!(chosen(&baked, 64, 0.5), Some(vec![(0, 0.5), (1, 0.5)]));
        assert_eq!(chosen(&baked, 64, 0.45), Some(vec![(0, 0.75), (1, 0.25)]));
        assert_eq!(chosen(&baked, 64, 0.58), Some(vec![(0, 0.1), (1, 0.9)]));
        for vel in [0.41, 0.47, 0.53, 0.59] {
            let choice = baked.choose(64, vel).unwrap();
            let total: f32 = choice.zones().iter().map(|&(_, w)| w).sum();
            assert!((total - 1.0).abs() < 1e-6, "{vel}: {total}");
        }
    }

    #[test]
    fn a_fixed_pitch_zone_plays_its_root_on_every_key() {
        let drum = Zone {
            root: 36,
            fixed_pitch: true,
            ..zone((30, 127), (0.0, 1.0))
        };
        let inst = Instrument::from_zones("Drum", vec![drum, zone((0, 29), (0.0, 1.0))]).unwrap();
        let baked = InstrumentBaker::new().bake(&inst);
        let [drum, tuned] = baked.zones() else {
            panic!("two zones")
        };
        for key in [30, 36, 64, 100, 127] {
            assert_eq!(drum.freq(key), key_freq(36), "key {key}");
        }
        for key in [0, 12, 29] {
            assert_eq!(tuned.freq(key), key_freq(key), "key {key}");
        }
    }

    #[test]
    fn a_zone_keeps_the_levels_its_lowest_note_can_reach() {
        let first = |zone: Zone, max_rate: f32| {
            let mut baker = InstrumentBaker::new();
            baker.set_max_rate(max_rate);
            let inst = Instrument::from_zones("Test", vec![zone]).unwrap();
            baker.bake(&inst).zones()[0].waves[0].first_level()
        };
        // B3 (247 Hz) at 96 kHz: 127 harmonics stay below 48 kHz, 255 don't.
        assert_eq!(first(zone((59, 61), (0.0, 1.0)), DEFAULT_MAX_RATE), 3);
        assert_eq!(first(zone((59, 61), (0.0, 1.0)), 192_000.0), 2);
        // A pitch envelope dipping an octave reaches B2.
        let mut dipping = zone((59, 61), (0.0, 1.0));
        dipping.sound.pitch = Envelope::new(linear(&[(0.0, 0.0), (0.1, -12.0)]), None).unwrap();
        assert_eq!(first(dipping, DEFAULT_MAX_RATE), 2);
        // A fixed-pitch zone plays its root, C2, however high its keys.
        let high = zone((100, 127), (0.0, 1.0));
        let drum = Zone {
            root: 36,
            fixed_pitch: true,
            ..high.clone()
        };
        assert_eq!(first(high, DEFAULT_MAX_RATE), 6);
        assert_eq!(first(drum, DEFAULT_MAX_RATE), 1);
    }

    #[test]
    fn a_middle_zone_keeps_under_40_percent_of_a_poc_keyframe_and_a_treble_zone_a_tenth() {
        // A POC keyframe: every level at 2048 samples plus a guard, in f32s (81 960 bytes).
        let poc = (crate::bake::LEVELS * (crate::bake::TABLE_LEN + 1) * size_of::<f32>()) as f32;
        let share = |keys: (u8, u8)| {
            let zone = Zone {
                root: keys.0 + 1,
                ..zone(keys, (0.0, 1.0))
            };
            let inst = Instrument::from_zones("Test", vec![zone]).unwrap();
            let baked = InstrumentBaker::new().bake(&inst);
            baked.zones()[0].waves[0].table_bytes() as f32 / poc
        };
        // Around C4, levels 3 to 9: 32 028 bytes, 39 %.
        let middle = share((59, 61));
        assert!(middle < 0.4, "{middle}");
        // Around C7, levels 6 to 9: 7 440 bytes, 9 %.
        let treble = share((95, 97));
        assert!(treble <= 0.1, "{treble}");
    }

    #[test]
    fn the_same_wave_at_the_same_levels_is_baked_once_for_every_zone_and_baker() {
        // Neighbouring zones of one range keep the same levels.
        let inst = Instrument::from_zones(
            "Test",
            vec![zone((60, 62), (0.0, 1.0)), zone((63, 65), (0.0, 1.0))],
        )
        .unwrap();
        let mut baker = InstrumentBaker::new();
        let first = baker.bake(&inst);
        let [a, b] = first.zones() else {
            panic!("two zones")
        };
        assert!(Arc::ptr_eq(&a.waves[0], &b.waves[0]));
        // Another instrument, baked by a second baker sharing the cache.
        let mut other = baker.sharing_cache();
        let second =
            other.bake(&Instrument::from_zones("Other", vec![zone((61, 64), (0.0, 1.0))]).unwrap());
        assert!(Arc::ptr_eq(&a.waves[0], &second.zones()[0].waves[0]));
        // A zone that keeps other levels gets a bake of its own.
        let treble = other
            .bake(&Instrument::from_zones("Treble", vec![zone((96, 98), (0.0, 1.0))]).unwrap());
        assert!(!Arc::ptr_eq(&a.waves[0], &treble.zones()[0].waves[0]));
        // A baker with a cache of its own bakes again.
        let apart = InstrumentBaker::new().bake(&inst);
        assert!(!Arc::ptr_eq(&a.waves[0], &apart.zones()[0].waves[0]));
    }

    #[test]
    fn a_bake_nothing_uses_is_freed() {
        let mut baker = InstrumentBaker::new();
        let inst = Instrument::init();
        let baked = baker.bake(&inst);
        let wave = Arc::downgrade(&baked.zones()[0].waves[0]);
        drop(baked);
        assert!(wave.upgrade().is_none());
        // Baking again makes a new one, which the cache shares while it lives.
        let again = baker.bake(&inst);
        let twice = baker.bake(&inst);
        assert!(Arc::ptr_eq(
            &again.zones()[0].waves[0],
            &twice.zones()[0].waves[0]
        ));
    }
}
