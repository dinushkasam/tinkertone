//! Tones (v0.5 design §3, T24.7): the hundreds of modes a cymbal rings with, each a plain
//! sine at its own ratio to the note's frequency, starting at its own gain and dying away
//! at its own speed. They are grouped by frequency, and each group follows a level of its
//! own over the note, as a cymbal's high modes swell while its low ones fade. Partials
//! ([`crate::partials`]) shape each sine on its own and cost more each, so a sound has at
//! most 64 of them; tones are cheap enough for [`MAX_TONES`].
//!
//! A voice plays its tones from a bank of oscillators that the engine keeps for every
//! voice to borrow ([`ToneBanks`]), so voices that play none carry none.

use std::f64::consts::{PI, TAU};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::curve::Domain;
use crate::effects::DENORMAL_FLOOR;
use crate::engine::BLOCK_LEN;
use crate::envelope::{BakedEnvelope, Envelope, EnvelopeClock};

/// Most tones a sound can have.
pub const MAX_TONES: usize = 1024;
/// Most groups they can be in: a third of an octave each from 20 Hz to 20 kHz takes 30.
pub const MAX_TONE_GROUPS: usize = 32;
/// Banks of tone oscillators an engine keeps: as many zones with tones as can sound at
/// once. A cymbal that chokes itself sounds one zone a hit, two while the last fades or
/// across a velocity crossfade.
pub const TONE_BANKS: usize = 32;
/// A tone that has fallen this far below the sound's loudest tone's start (90 dB) is
/// silent and stops, as a partial is skipped there.
const SILENT_DB: f32 = 90.0;
/// A group's level never plays below this (−80 dB), so its swell from silence can be a
/// steady rise in dB across each block.
const LEAST_LEVEL: f32 = 1e-4;
/// A tone fading out over a block, past half the sample rate, shrinks this much a sample:
/// 60 dB over [`BLOCK_LEN`] samples.
const FADE_STEP: f32 = 0.805_842_2;
/// Oscillators run in groups of this many, which the compiler turns into vector
/// instructions.
const LANES: usize = 8;
/// Each group starts at a lane group of its own, so a bank holds the tones and up to
/// `LANES - 1` empty places after each group.
const BANK_LANES: usize = (MAX_TONES + MAX_TONE_GROUPS * (LANES - 1)).div_ceil(LANES);

type Bank = [[f32; LANES]; BANK_LANES];

/// One tone: a sine at `ratio` times the note's frequency (the root key's, in a
/// fixed-pitch zone), starting at `gain` and falling exponentially, 60 dB every `decay`
/// seconds.
///
/// Invariants, checked by [`Tones::new`]: the ratio a number above 0, the gain in 0..=1,
/// the decay a number of seconds above 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tone {
    pub ratio: f32,
    pub gain: f32,
    pub decay: f32,
}

/// Tones that follow one level over the note, which scales their gains.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToneGroup {
    /// Time → the group's level.
    pub level: Envelope,
    pub tones: Vec<Tone>,
}

/// A sound's tones: 1 to [`MAX_TONE_GROUPS`] groups, each of at least one tone, and 1 to
/// [`MAX_TONES`] tones in all.
///
/// Invariants: those, each tone's own ([`Tone`]) and each group's level in
/// [`Domain::LEVEL`], checked by [`Tones::new`] and kept because the groups are private.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawTones")]
pub struct Tones {
    groups: Vec<ToneGroup>,
}

#[derive(Deserialize)]
struct RawTones {
    groups: Vec<ToneGroup>,
}

impl TryFrom<RawTones> for Tones {
    type Error = ToneError;

    fn try_from(raw: RawTones) -> Result<Self, ToneError> {
        Tones::new(raw.groups)
    }
}

/// Why groups of tones are not valid [`Tones`]: groups by their place, tones by theirs
/// counting through every group.
#[derive(Clone, Debug, PartialEq)]
pub enum ToneError {
    Count(usize),
    Groups(usize),
    EmptyGroup(usize),
    Level(usize),
    Ratio(usize),
    Gain(usize),
    Decay(usize),
}

impl fmt::Display for ToneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(n) => write!(f, "a sound needs 1 to {MAX_TONES} tones, not {n}"),
            Self::Groups(n) => {
                write!(f, "tones need 1 to {MAX_TONE_GROUPS} groups, not {n}")
            }
            Self::EmptyGroup(g) => write!(f, "tone group {} has no tones", g + 1),
            Self::Level(g) => write!(f, "tone group {}'s level leaves its domain", g + 1),
            Self::Ratio(i) => write!(f, "tone {}'s ratio must be a number above 0", i + 1),
            Self::Gain(i) => write!(f, "tone {}'s gain must be between 0 and 1", i + 1),
            Self::Decay(i) => write!(
                f,
                "tone {}'s decay must be a number of seconds above 0, and not so short \
                 that it can't be played",
                i + 1
            ),
        }
    }
}

impl std::error::Error for ToneError {}

impl Tones {
    /// `groups` of tones, checking the invariants listed on [`Tones`].
    pub fn new(groups: Vec<ToneGroup>) -> Result<Self, ToneError> {
        if !(1..=MAX_TONE_GROUPS).contains(&groups.len()) {
            return Err(ToneError::Groups(groups.len()));
        }
        let count = groups.iter().map(|g| g.tones.len()).sum::<usize>();
        if !(1..=MAX_TONES).contains(&count) {
            return Err(ToneError::Count(count));
        }
        let mut i = 0;
        for (g, group) in groups.iter().enumerate() {
            if group.tones.is_empty() {
                return Err(ToneError::EmptyGroup(g));
            }
            if !Domain::LEVEL.contains(group.level.curve()) {
                return Err(ToneError::Level(g));
            }
            for tone in &group.tones {
                if !(tone.ratio.is_finite() && tone.ratio > 0.0) {
                    return Err(ToneError::Ratio(i));
                }
                if !(0.0..=1.0).contains(&tone.gain) {
                    return Err(ToneError::Gain(i));
                }
                // A decay so short that its rate (ln 1000 / decay) overflows would play
                // as NaN.
                let rate = 1000.0_f32.ln() / tone.decay;
                if !(tone.decay.is_finite() && tone.decay > 0.0 && rate.is_finite()) {
                    return Err(ToneError::Decay(i));
                }
                i += 1;
            }
        }
        Ok(Self { groups })
    }

    pub fn groups(&self) -> &[ToneGroup] {
        &self.groups
    }

    /// How many tones there are in all.
    pub fn count(&self) -> usize {
        self.groups.iter().map(|g| g.tones.len()).sum()
    }
}

/// Tones baked for the audio thread.
#[derive(Debug)]
pub struct BakedTones {
    groups: Box<[BakedGroup]>,
}

#[derive(Debug)]
struct BakedGroup {
    level: BakedEnvelope,
    /// Where its tones start in a bank: at a lane group of their own.
    start: usize,
    /// Its tones, the longest-lived first, so those still sounding are always the first.
    tones: Box<[BakedTone]>,
}

#[derive(Clone, Copy, Debug)]
struct BakedTone {
    ratio: f32,
    gain: f32,
    /// Fall in nepers a second: ln 1000 / decay.
    rate: f32,
    /// Its phase at note-on, radians: a fixed scramble by its place, so the tones don't
    /// all start as sines from 0 together, which would sum to a click.
    phase: f32,
    /// The zone's seconds from note-on until it falls [`SILENT_DB`] below the loudest
    /// tone's start, or to [`DENORMAL_FLOOR`], whichever is sooner.
    life: f32,
}

impl BakedTones {
    pub fn bake(tones: &Tones) -> Self {
        let ln_1000 = 1000.0_f32.ln();
        let loudest = (tones.groups.iter())
            .flat_map(|g| &g.tones)
            .map(|t| t.gain)
            .fold(0.0_f32, f32::max);
        let mut start = 0;
        let mut place = 0_u32;
        let groups = (tones.groups.iter())
            .map(|group| {
                let mut baked: Vec<BakedTone> = (group.tones.iter())
                    .map(|t| {
                        place += 1;
                        // Silent 90 dB under the loudest tone's start, or where it falls
                        // to the floor (as a partial does), so a tone never turns the
                        // CPU's slow subnormal numbers, however quiet the sound.
                        let below_db = 20.0 * (loudest / t.gain).log10();
                        let over_floor_db = 20.0 * (t.gain / DENORMAL_FLOOR).log10();
                        let life_db = (SILENT_DB - below_db).min(over_floor_db);
                        BakedTone {
                            ratio: t.ratio,
                            gain: t.gain,
                            rate: ln_1000 / t.decay,
                            phase: scrambled(place),
                            life: life_db / 60.0 * t.decay,
                        }
                    })
                    .filter(|t| t.life > 0.0)
                    .collect();
                baked.sort_by(|a, b| b.life.total_cmp(&a.life));
                let group = BakedGroup {
                    level: BakedEnvelope::bake(&group.level),
                    start,
                    tones: baked.into_boxed_slice(),
                };
                start += group.tones.len().div_ceil(LANES) * LANES;
                group
            })
            .collect();
        Self { groups }
    }
}

/// A phase in 0..2π for the tone at `place`, spread evenly by the golden ratio.
fn scrambled(place: u32) -> f32 {
    const GOLDEN: f64 = 0.618_033_988_749_895;
    (TAU * (f64::from(place) * GOLDEN).fract()) as f32
}

/// Who a bank plays for: a voice, by its note's number, and the zone it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub(crate) note: u64,
    pub(crate) zone: usize,
}

/// One zone's tones in a voice, as recursive oscillators: each tone is a complex phasor
/// turned and shrunk by a fixed step every sample (four multiplies and two adds), its
/// sine the phasor's imaginary part. The step carries the tone's decay, and in each block
/// its group's level moving from the block's start to its end, so nothing else is worked
/// out per sample.
#[derive(Clone, Debug)]
pub(crate) struct ToneBank {
    re: Bank,
    im: Bank,
    /// Each tone's step, without its group's level, in two parts multiplied together each
    /// block: its turn per sample, and its fall per sample. The turn is worked out again
    /// only when the note's frequency moves, the fall only when the zone's pace does
    /// (its seconds per second, above 1 while an onset plays quicker), so a steady note
    /// costs nothing more, and a moving pitch only a `sin_cos` a tone.
    cos: Bank,
    sin: Bank,
    fall: Bank,
    freq: f64,
    pace: f64,
    /// The tones the pitch has just taken to half the sample rate or above, by the
    /// samples each has left to fade: each plays [`BLOCK_LEN`] samples more at its last
    /// turn below it, fading 60 dB, as a partial fades out over a block, and is then
    /// silent for good. The samples are counted across renders, as the engine cuts its
    /// blocks short at note-ons, automation points and buffer ends.
    fading: [[u8; LANES]; BANK_LANES],
    any_fading: bool,
    /// Each group's tones still sounding, the first ones in it.
    sounding: [usize; MAX_TONE_GROUPS],
    clocks: [EnvelopeClock; MAX_TONE_GROUPS],
    /// Each group's level at the end of the last block.
    levels: [f32; MAX_TONE_GROUPS],
    /// The zone's seconds since note-on.
    elapsed: f32,
    released: bool,
    owner: Owner,
    /// The engine block it last played in.
    played: u64,
    /// The baked tones it was started for, by their address, and where each of their
    /// groups starts in it: a live edit to the instrument hands its voices new tones,
    /// which may lay out otherwise, and the bank starts afresh for them
    /// ([`ToneBank::matches`]).
    source: usize,
    groups: usize,
    starts: [usize; MAX_TONE_GROUPS],
    /// The samples left of its fade out, as an edit replaces its tones, and of its fade
    /// in, as it starts afresh for the new ones: each [`BLOCK_LEN`] long along a straight
    /// line, counted across renders, as the engine cuts its blocks short.
    fading_out: u8,
    fading_in: u8,
    /// The zone's seconds at note-off, once its key has been let go: an edit's new tones
    /// release there, not where the edit comes.
    released_at: Option<f32>,
}

impl ToneBank {
    const IDLE: ToneBank = ToneBank {
        re: [[0.0; LANES]; BANK_LANES],
        im: [[0.0; LANES]; BANK_LANES],
        cos: [[0.0; LANES]; BANK_LANES],
        sin: [[0.0; LANES]; BANK_LANES],
        fall: [[0.0; LANES]; BANK_LANES],
        freq: 0.0,
        pace: 0.0,
        fading: [[0; LANES]; BANK_LANES],
        any_fading: false,
        sounding: [0; MAX_TONE_GROUPS],
        clocks: [EnvelopeClock::START; MAX_TONE_GROUPS],
        levels: [0.0; MAX_TONE_GROUPS],
        elapsed: 0.0,
        released: false,
        owner: Owner {
            note: 0,
            zone: usize::MAX,
        },
        played: 0,
        source: 0,
        groups: 0,
        starts: [0; MAX_TONE_GROUPS],
        fading_out: 0,
        fading_in: 0,
        released_at: None,
    };

    /// Starts `tones` for a note at `freq` Hz, `from` seconds in (a legato note's zone
    /// fading in where a held note settles): each tone at its gain and phase, fallen as far
    /// as it has by then, and each group's clock there. A tone at or above half the sample
    /// rate would alias, so it is silent.
    fn start(&mut self, tones: &BakedTones, (freq, pace, from): (f64, f64, f32), sr: f32) {
        self.start_released(tones, (freq, pace, from), None, sr);
    }

    /// [`ToneBank::start`], its key let go at the zone's `released_at` seconds, if it has
    /// been: each group's clock held to there, released, and run on to `from`.
    fn start_released(
        &mut self,
        tones: &BakedTones,
        (freq, pace, from): (f64, f64, f32),
        released_at: Option<f32>,
        sr: f32,
    ) {
        self.re = [[0.0; LANES]; BANK_LANES];
        self.im = [[0.0; LANES]; BANK_LANES];
        self.sounding = [0; MAX_TONE_GROUPS];
        (self.fading_out, self.fading_in) = (0, 0);
        for (g, group) in tones.groups.iter().enumerate() {
            let mut clock = EnvelopeClock::START;
            match released_at {
                Some(at) if at <= from => {
                    clock.advance(&group.level, at);
                    clock.release(&group.level, true);
                    clock.advance(&group.level, from - at);
                }
                _ => clock.advance(&group.level, from),
            }
            let level = clock.value(&group.level).max(LEAST_LEVEL);
            self.clocks[g] = clock;
            self.levels[g] = level;
            self.sounding[g] = group.tones.iter().filter(|t| t.life > from).count();
            for (i, tone) in group.tones.iter().enumerate() {
                let (lane, l) = ((group.start + i) / LANES, (group.start + i) % LANES);
                if tone.life > from {
                    let at = level * tone.gain * (-tone.rate * from).exp();
                    let (sin, cos) = tone.phase.sin_cos();
                    self.re[lane][l] = at * cos;
                    self.im[lane][l] = at * sin;
                }
            }
        }
        self.fading = [[0; LANES]; BANK_LANES];
        self.any_fading = false;
        self.falls(tones, pace, sr);
        self.turns(tones, freq, sr, true);
        self.elapsed = from;
        self.released = released_at.is_some();
        self.released_at = released_at;
        self.source = std::ptr::from_ref(tones) as usize;
        self.groups = tones.groups.len();
        for (start, group) in self.starts.iter_mut().zip(&tones.groups) {
            *start = group.start;
        }
    }

    /// Whether it plays `tones`, those it was started for: the same, at the same address,
    /// laid out alike. Freed and baked again, other tones could take the address, so the
    /// layout is checked too, as rendering one group's count of tones from another's would
    /// read past its end.
    fn matches(&self, tones: &BakedTones) -> bool {
        self.source == std::ptr::from_ref(tones) as usize
            && self.groups == tones.groups.len()
            && (tones.groups.iter().zip(&self.starts).zip(&self.sounding)).all(
                |((group, &start), &sounding)| {
                    group.start == start && sounding <= group.tones.len()
                },
            )
    }

    /// Adds its tones' next samples to `out`, falling along a straight line through the
    /// rest of its fade out ([`ToneBank::fading_out`]), as they were started, without the
    /// tones they were started for: an edit has replaced those. Once the fade is over it is
    /// silent, and the rest of `out` is left as it is.
    fn fade_out(&mut self, out: &mut [f32]) {
        let n = out.len().min(usize::from(self.fading_out));
        let done = BLOCK_LEN - usize::from(self.fading_out);
        let mut sums = [[0.0_f32; LANES]; BLOCK_LEN];
        let sums = &mut sums[..n];
        for g in 0..self.groups {
            let lanes = self.starts[g] / LANES..(self.starts[g] + self.sounding[g]).div_ceil(LANES);
            for lane in lanes {
                let (mut re, mut im) = (self.re[lane], self.im[lane]);
                let cos: [f32; LANES] =
                    std::array::from_fn(|l| self.cos[lane][l] * self.fall[lane][l]);
                let sin: [f32; LANES] =
                    std::array::from_fn(|l| self.sin[lane][l] * self.fall[lane][l]);
                for sum in sums.iter_mut() {
                    for l in 0..LANES {
                        sum[l] += im[l];
                        let turned = re[l] * cos[l] - im[l] * sin[l];
                        im[l] = re[l] * sin[l] + im[l] * cos[l];
                        re[l] = turned;
                    }
                }
                (self.re[lane], self.im[lane]) = (re, im);
            }
        }
        for (i, (o, sum)) in out.iter_mut().zip(sums.iter()).enumerate() {
            let left = 1.0 - (done + i + 1) as f32 / BLOCK_LEN as f32;
            *o += left * sum.iter().sum::<f32>();
        }
        self.fading_out -= n as u8;
        if self.fading_out == 0 {
            self.re = [[0.0; LANES]; BANK_LANES];
            self.im = [[0.0; LANES]; BANK_LANES];
            self.sounding = [0; MAX_TONE_GROUPS];
        }
    }

    /// Works each sounding tone's fall per sample out for its zone's clocks moving `pace`
    /// seconds a second, at `sample_rate`.
    fn falls(&mut self, tones: &BakedTones, pace: f64, sample_rate: f32) {
        let per_sample = pace / f64::from(sample_rate);
        for (g, group) in tones.groups.iter().enumerate() {
            for (i, tone) in group.tones[..self.sounding[g]].iter().enumerate() {
                let at = group.start + i;
                if self.fading[at / LANES][at % LANES] == 0 {
                    self.fall[at / LANES][at % LANES] =
                        (-f64::from(tone.rate) * per_sample).exp() as f32;
                }
            }
        }
        self.pace = pace;
    }

    /// Works each sounding tone's turn per sample out for the note at `freq` Hz, at
    /// `sample_rate`. A tone at or above half the sample rate would alias: as a note
    /// starts it is silent straight away; taken there while it sounds, it fades out over
    /// the next block at its last turn ([`ToneBank::fading`]).
    fn turns(&mut self, tones: &BakedTones, freq: f64, sample_rate: f32, starting: bool) {
        let sr = f64::from(sample_rate);
        for (g, group) in tones.groups.iter().enumerate() {
            for (i, tone) in group.tones[..self.sounding[g]].iter().enumerate() {
                let (lane, l) = ((group.start + i) / LANES, (group.start + i) % LANES);
                let silent = self.re[lane][l] == 0.0 && self.im[lane][l] == 0.0;
                if silent || self.fading[lane][l] > 0 {
                    continue;
                }
                let turn = TAU * freq * f64::from(tone.ratio) / sr;
                if turn < PI {
                    let (sin, cos) = turn.sin_cos();
                    (self.cos[lane][l], self.sin[lane][l]) = (cos as f32, sin as f32);
                } else if starting {
                    (self.re[lane][l], self.im[lane][l]) = (0.0, 0.0);
                } else {
                    self.fading[lane][l] = BLOCK_LEN as u8;
                    self.fall[lane][l] = FADE_STEP;
                    self.any_fading = true;
                }
            }
        }
        self.freq = freq;
    }

    /// Adds the tones' next `out.len()` samples to `out`, at most [`BLOCK_LEN`], the note
    /// at `freq` Hz and the zone's clocks moving `pace` seconds a second.
    fn render(&mut self, tones: &BakedTones, (freq, pace): (f64, f64), sr: f32, out: &mut [f32]) {
        if pace != self.pace {
            self.falls(tones, pace, sr);
        }
        if freq != self.freq {
            self.turns(tones, freq, sr, false);
        }
        let n = out.len();
        let dt = (n as f64 * pace) as f32 / sr;
        let mut sums = [[0.0_f32; LANES]; BLOCK_LEN];
        let sums = &mut sums[..n];
        for (g, group) in tones.groups.iter().enumerate() {
            let sounding = self.sounding[g];
            if sounding == 0 {
                continue;
            }
            self.clocks[g].advance(&group.level, dt);
            let level = self.clocks[g].value(&group.level).max(LEAST_LEVEL);
            // The level's move across the block as a steady rise or fall per sample.
            let shrink = (level / self.levels[g]).powf(1.0 / n as f32);
            self.levels[g] = level;
            let lanes = group.start / LANES..(group.start + sounding).div_ceil(LANES);
            for lane in lanes {
                let (mut re, mut im) = (self.re[lane], self.im[lane]);
                let fall = self.fall[lane].map(|f| f * shrink);
                let cos: [f32; LANES] = std::array::from_fn(|l| self.cos[lane][l] * fall[l]);
                let sin: [f32; LANES] = std::array::from_fn(|l| self.sin[lane][l] * fall[l]);
                for sum in sums.iter_mut() {
                    for l in 0..LANES {
                        sum[l] += im[l];
                        let turned = re[l] * cos[l] - im[l] * sin[l];
                        im[l] = re[l] * sin[l] + im[l] * cos[l];
                        re[l] = turned;
                    }
                }
                self.re[lane] = re;
                self.im[lane] = im;
            }
        }
        // Started afresh for edited tones, it rises along a straight line over its first
        // [`BLOCK_LEN`] samples, as the old ones fell, however the renders cut them.
        let done = BLOCK_LEN - usize::from(self.fading_in);
        for (i, (o, sum)) in out.iter_mut().zip(sums.iter()).enumerate() {
            let rise = ((done + i + 1) as f32 / BLOCK_LEN as f32).min(1.0);
            *o += rise * sum.iter().sum::<f32>();
        }
        self.fading_in = self.fading_in.saturating_sub(n as u8);
        self.elapsed += dt;
        // Tones that have faded out past half the sample rate are silent for good.
        if std::mem::take(&mut self.any_fading) {
            for (lane, fading) in self.fading.iter_mut().enumerate() {
                for (l, left) in fading.iter_mut().enumerate().filter(|(_, left)| **left > 0) {
                    *left = left.saturating_sub(n as u8);
                    if *left == 0 {
                        (self.re[lane][l], self.im[lane][l]) = (0.0, 0.0);
                    } else {
                        self.any_fading = true;
                    }
                }
            }
        }
        // Tones that have died away stop, set to exactly 0, so the rest of their lane
        // group turns no subnormal numbers.
        for (g, group) in tones.groups.iter().enumerate() {
            while let Some(last) = self.sounding[g].checked_sub(1)
                && group.tones[last].life <= self.elapsed
            {
                let at = group.start + last;
                self.re[at / LANES][at % LANES] = 0.0;
                self.im[at / LANES][at % LANES] = 0.0;
                self.sounding[g] = last;
            }
        }
    }

    /// Note-off: each group's level releases from where it is, as the partials' level
    /// does. The tones themselves go on decaying.
    fn release(&mut self, tones: &BakedTones) {
        for (clock, group) in self.clocks.iter_mut().zip(&tones.groups) {
            clock.release(&group.level, true);
        }
        self.released = true;
        self.released_at = Some(self.elapsed);
    }
}

/// A part's tones: not started yet, playing from a bank, or gone, their bank taken by a
/// newer note when every bank was in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToneState {
    Waiting,
    Bank(usize),
    Gone,
}

/// The engine's banks of tone oscillators ([`TONE_BANKS`]), which voices borrow. A bank
/// is free once no voice has played it for a whole block, so a voice gives its bank back
/// by stopping, wherever it stops. When every bank is in use, the oldest note's is taken
/// and its tones stop.
#[derive(Debug)]
pub(crate) struct ToneBanks {
    banks: Box<[ToneBank]>,
    sample_rate: f32,
    /// The engine blocks so far, from 2, so a bank never played (in block 0) is free.
    block: u64,
}

impl ToneBanks {
    pub(crate) fn new(sample_rate: f32) -> Self {
        Self {
            banks: vec![ToneBank::IDLE; TONE_BANKS].into_boxed_slice(),
            sample_rate,
            block: 2,
        }
    }

    /// The engine starts a block.
    pub(crate) fn next_block(&mut self) {
        self.block += 1;
    }

    /// Adds `owner`'s tones' next `out.len()` samples to `out`: starting them in a bank
    /// of their own if they are `state`'s first block, `from` seconds in, the note at
    /// `freq` Hz and the zone's clocks moving `pace` seconds a second (above 1 while an
    /// onset plays quicker), and releasing them once `released`. Their state moves on as they start, and to
    /// [`ToneState::Gone`] if their bank has been taken.
    pub(crate) fn play(
        &mut self,
        state: &mut ToneState,
        owner: Owner,
        tones: &BakedTones,
        (freq, pace, from): (f64, f64, f32),
        released: bool,
        out: &mut [f32],
    ) {
        let sample_rate = self.sample_rate;
        let i = match *state {
            ToneState::Gone => return,
            ToneState::Waiting => {
                let i = self.claim(owner);
                self.banks[i].start(tones, (freq, pace, from), sample_rate);
                *state = ToneState::Bank(i);
                i
            }
            ToneState::Bank(i) if self.banks[i].owner == owner => {
                // A live edit has replaced the tones: the old ones fade out over
                // [`BLOCK_LEN`] samples, and the new ones start afresh where the note has got
                // to, released where it was, fading in over as many.
                let bank = &mut self.banks[i];
                if !bank.matches(tones) {
                    bank.played = self.block;
                    if bank.sounding.iter().any(|&s| s > 0) {
                        // One gain carries the whole change: an edit while the tones before
                        // it still rise falls from where they have risen to.
                        if bank.fading_out == 0 {
                            bank.fading_out = BLOCK_LEN as u8 - bank.fading_in;
                            bank.fading_in = 0;
                        }
                        if bank.fading_out > 0 {
                            bank.fade_out(out);
                            bank.elapsed += (out.len() as f64 * pace) as f32 / sample_rate;
                            return;
                        }
                        // Not risen at all yet: nothing to fall from.
                        bank.re = [[0.0; LANES]; BANK_LANES];
                        bank.im = [[0.0; LANES]; BANK_LANES];
                        bank.sounding = [0; MAX_TONE_GROUPS];
                    }
                    let (elapsed, released_at) = (bank.elapsed, bank.released_at);
                    bank.start_released(tones, (freq, pace, elapsed), released_at, sample_rate);
                    bank.fading_in = BLOCK_LEN as u8;
                }
                i
            }
            ToneState::Bank(_) => {
                *state = ToneState::Gone;
                return;
            }
        };
        let bank = &mut self.banks[i];
        bank.played = self.block;
        if released && !bank.released {
            bank.release(tones);
        }
        bank.render(tones, (freq, pace), sample_rate, out);
    }

    /// A bank for `owner`: a free one, or else the oldest note's.
    fn claim(&mut self, owner: Owner) -> usize {
        let block = self.block;
        let i = (self.banks.iter())
            .position(|b| b.played + 1 < block)
            .unwrap_or_else(|| {
                (0..self.banks.len())
                    .min_by_key(|&i| self.banks[i].owner.note)
                    .expect("banks")
            });
        self.banks[i].owner = owner;
        self.banks[i].played = block;
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{Curve, Interp, Point};

    fn flat(level: f32) -> Envelope {
        let curve = Curve::new(
            vec![Point::new(0.0, level), Point::new(10.0, level)],
            vec![Interp::Linear],
        )
        .unwrap();
        Envelope::new(curve, None).unwrap()
    }

    fn tones(groups: Vec<(Envelope, Vec<Tone>)>) -> BakedTones {
        let groups = (groups.into_iter())
            .map(|(level, tones)| ToneGroup { level, tones })
            .collect();
        BakedTones::bake(&Tones::new(groups).unwrap())
    }

    fn tone(ratio: f32, gain: f32, decay: f32) -> Tone {
        Tone { ratio, gain, decay }
    }

    /// Plays `tones` at `freq` for `blocks` blocks of [`BLOCK_LEN`] at 48 kHz.
    fn play(tones: &BakedTones, freq: f64, blocks: usize) -> Vec<f32> {
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let owner = Owner { note: 1, zone: 0 };
        let mut out = vec![0.0; blocks * BLOCK_LEN];
        for block in out.chunks_mut(BLOCK_LEN) {
            banks.next_block();
            banks.play(&mut state, owner, tones, (freq, 1.0, 0.0), false, block);
        }
        out
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn a_tone_plays_its_frequency_and_falls_60_db_in_its_decay() {
        let baked = tones(vec![(flat(1.0), vec![tone(2.0, 0.5, 1.0)])]);
        let out = play(&baked, 1000.0, 1500 * 2);
        // 2 kHz: 24 samples a cycle at 48 kHz, so a whole number of cycles in 480.
        let at = |t: f32| {
            let start = (t * 48_000.0) as usize;
            rms(&out[start..start + 480]) * std::f32::consts::SQRT_2
        };
        let start = at(0.0);
        assert!((start - 0.5).abs() < 0.03, "starts at {start}");
        let fallen = 20.0 * (at(1.0) / at(0.0)).log10();
        assert!((fallen + 60.0).abs() < 0.5, "falls {fallen} dB in a second");
        // Its zero crossings rising: one every 24 samples.
        let crossings: Vec<usize> = (1..4_800)
            .filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0)
            .collect();
        let periods = (crossings.len() - 1) as f32;
        let period = (crossings[crossings.len() - 1] - crossings[0]) as f32 / periods;
        assert!((period - 24.0).abs() < 0.01, "a period of {period} samples");
    }

    #[test]
    fn a_group_follows_its_level_and_the_other_does_not() {
        let rising = {
            let curve = Curve::new(
                vec![Point::new(0.0, 0.0), Point::new(0.5, 1.0)],
                vec![Interp::Linear],
            )
            .unwrap();
            Envelope::new(curve, None).unwrap()
        };
        // Each tone never falls (a decay far longer than the test), one in each group.
        let rise = tones(vec![(rising, vec![tone(1.0, 0.5, 1e6)])]);
        let steady = tones(vec![(flat(1.0), vec![tone(1.0, 0.5, 1e6)])]);
        let (rise, steady) = (play(&rise, 1000.0, 1000), play(&steady, 1000.0, 1000));
        let amp = |s: &[f32], t: f32| {
            let start = (t * 48_000.0) as usize;
            rms(&s[start..start + 480]) * std::f32::consts::SQRT_2
        };
        for t in [0.1, 0.25, 0.4] {
            let expected = 0.5 * (t + 0.005) / 0.5;
            let got = amp(&rise, t);
            assert!(
                (20.0 * (got / expected).log10()).abs() < 0.3,
                "{got} at {t} s, not {expected}"
            );
            assert!((amp(&steady, t) - 0.5).abs() < 0.01);
        }
    }

    #[test]
    fn tones_at_or_above_half_the_sample_rate_are_silent() {
        let baked = tones(vec![(flat(1.0), vec![tone(30.0, 1.0, 10.0)])]);
        let out = play(&baked, 1000.0, 100);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_tone_the_pitch_takes_past_half_the_sample_rate_fades_out_over_a_block() {
        let baked = tones(vec![(flat(1.0), vec![tone(1.0, 1.0, 1_000.0)])]);
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let owner = Owner { note: 1, zone: 0 };
        let mut out = vec![0.0; 40 * BLOCK_LEN];
        // 23 kHz for 20 blocks, then 25 kHz, past half of 48 kHz.
        for (b, block) in out.chunks_mut(BLOCK_LEN).enumerate() {
            banks.next_block();
            let freq = if b < 20 { 23_000.0 } else { 25_000.0 };
            banks.play(&mut state, owner, &baked, (freq, 1.0, 0.0), false, block);
        }
        let last = out.iter().rposition(|&s| s != 0.0).unwrap();
        assert_eq!(last / BLOCK_LEN, 20, "it plays one block more");
        // Its last samples fade to nothing rather than stopping at full level.
        let tail = out[last - 7..=last]
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        let before = out[19 * BLOCK_LEN..20 * BLOCK_LEN]
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(tail < 0.02 * before, "{tail} after {before}");
        // At its last turn below half the sample rate, not aliased down: still near
        // 23 kHz, so each sample has the opposite sign to the last.
        let flips = (20 * BLOCK_LEN + 1..20 * BLOCK_LEN + 16)
            .filter(|&i| out[i] * out[i - 1] < 0.0)
            .count();
        assert!(flips >= 13, "{flips} sign changes in 15 samples");
    }

    #[test]
    fn the_fade_past_half_the_sample_rate_runs_its_32_samples_across_short_blocks() {
        let baked = tones(vec![(flat(1.0), vec![tone(1.0, 1.0, 1_000.0)])]);
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let owner = Owner { note: 1, zone: 0 };
        let mut out = vec![0.0; 20 * BLOCK_LEN + 64];
        let (before, after) = out.split_at_mut(20 * BLOCK_LEN);
        for block in before.chunks_mut(BLOCK_LEN) {
            banks.next_block();
            banks.play(
                &mut state,
                owner,
                &baked,
                (23_000.0, 1.0, 0.0),
                false,
                block,
            );
        }
        // Past half the sample rate, in blocks of 1, 5, 26 and then 32 samples.
        let mut at = 0;
        for len in [1, 5, 26, 32] {
            banks.next_block();
            let block = &mut after[at..at + len];
            banks.play(
                &mut state,
                owner,
                &baked,
                (25_000.0, 1.0, 0.0),
                false,
                block,
            );
            at += len;
        }
        let level = before[19 * BLOCK_LEN..]
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        let last = after.iter().rposition(|&s| s != 0.0).unwrap();
        assert_eq!(last, BLOCK_LEN - 1, "32 samples of fade, then silence");
        // Falling all through them, never cut off near full level.
        let peak = |from: usize| {
            after[from..from + 4]
                .iter()
                .fold(0.0_f32, |m, s| m.max(s.abs()))
        };
        assert!(peak(0) > 0.5 * level && peak(28) < 0.02 * level);
        assert!(peak(4) < peak(0) && peak(8) < peak(4) && peak(28) < peak(8));
    }

    #[test]
    fn a_tone_stops_at_exactly_zero_once_90_db_down() {
        // A loud tone that lasts, and a quiet one that dies fast in the same lane group.
        let baked = tones(vec![(
            flat(1.0),
            vec![tone(1.0, 1.0, 100.0), tone(1.5, 0.1, 0.05)],
        )]);
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let owner = Owner { note: 1, zone: 0 };
        let mut out = [0.0; BLOCK_LEN];
        // The quiet one, 20 dB under the other, falls silent 70 dB later: after 58 ms.
        for _ in 0..(0.2 * 48_000.0 / BLOCK_LEN as f32) as usize {
            banks.next_block();
            banks.play(
                &mut state,
                owner,
                &baked,
                (1000.0, 1.0, 0.0),
                false,
                &mut out,
            );
        }
        let ToneState::Bank(i) = state else {
            panic!("playing")
        };
        let bank = &banks.banks[i];
        assert_eq!(bank.sounding[0], 1);
        assert_eq!((bank.re[0][1], bank.im[0][1]), (0.0, 0.0));
        assert!(bank.re[0][0] != 0.0 || bank.im[0][0] != 0.0);
    }

    #[test]
    fn a_bank_is_reused_once_its_voice_stops_and_the_oldest_is_taken_when_none_is_free() {
        let baked = tones(vec![(flat(1.0), vec![tone(1.0, 0.5, 1.0)])]);
        let mut banks = ToneBanks::new(48_000.0);
        let mut out = [0.0; BLOCK_LEN];
        let mut states = [ToneState::Waiting; TONE_BANKS + 1];
        banks.next_block();
        for (note, state) in states.iter_mut().enumerate().take(TONE_BANKS) {
            let owner = Owner {
                note: note as u64 + 1,
                zone: 0,
            };
            banks.play(state, owner, &baked, (100.0, 1.0, 0.0), false, &mut out);
        }
        let taken: Vec<usize> = (states.iter())
            .filter_map(|s| match s {
                ToneState::Bank(i) => Some(*i),
                _ => None,
            })
            .collect();
        let mut sorted = taken.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), TONE_BANKS, "each its own bank");
        // Every bank in use: the newest note takes the oldest's, which then stops.
        let newest = Owner { note: 100, zone: 0 };
        let (first, last) = states.split_at_mut(TONE_BANKS);
        banks.play(
            &mut last[0],
            newest,
            &baked,
            (100.0, 1.0, 0.0),
            false,
            &mut out,
        );
        assert_eq!(last[0], first[0]);
        let oldest = Owner { note: 1, zone: 0 };
        banks.play(
            &mut first[0],
            oldest,
            &baked,
            (100.0, 1.0, 0.0),
            false,
            &mut out,
        );
        assert_eq!(first[0], ToneState::Gone);
        // A bank no voice plays for a whole block is free again: note 2's, as only the
        // newest note plays on.
        for _ in 0..2 {
            banks.next_block();
            banks.play(
                &mut last[0],
                newest,
                &baked,
                (100.0, 1.0, 0.0),
                false,
                &mut out,
            );
        }
        let mut again = ToneState::Waiting;
        let later = Owner { note: 101, zone: 0 };
        banks.play(
            &mut again,
            later,
            &baked,
            (100.0, 1.0, 0.0),
            false,
            &mut out,
        );
        assert_eq!(again, ToneState::Bank(taken[1]));
        // A bank played in the block before is still in use: its voice may play later in
        // this block.
        banks.next_block();
        let mut next = ToneState::Waiting;
        let latest = Owner { note: 102, zone: 0 };
        banks.play(
            &mut next,
            latest,
            &baked,
            (100.0, 1.0, 0.0),
            false,
            &mut out,
        );
        assert_ne!(next, last[0]);
    }

    /// An envelope through `points` in straight lines.
    fn through(points: &[(f32, f32)]) -> Envelope {
        let pts = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        Envelope::new(
            Curve::new(pts, vec![Interp::Linear; points.len() - 1]).unwrap(),
            None,
        )
        .unwrap()
    }

    /// A cymbal of one tone, `ratio` times its root's frequency, falling 60 dB in
    /// `decay` seconds, that plays only its tones, under `amp` and `pitch`, in choke group
    /// 1, with the voice's `attack` and first `lfo`.
    fn cymbal_with(
        ratio: f32,
        decay: f32,
        (amp, pitch): (Envelope, Envelope),
        (attack, lfo): (f32, Option<crate::lfo::Lfo>),
    ) -> std::sync::Arc<crate::instrument::BakedInstrument> {
        use crate::instrument::{Instrument, InstrumentBaker, Sound, Zone};
        let mut sound = Sound::init();
        sound.tone_gain = 0.0;
        sound.amp = amp;
        sound.pitch = pitch;
        let groups = vec![ToneGroup {
            level: flat(1.0),
            tones: vec![tone(ratio, 1.0, decay)],
        }];
        sound.tones = Some(Tones::new(groups).unwrap());
        let zone = Zone {
            fixed_pitch: true,
            choke: Some(1),
            ..Zone::everywhere(sound)
        };
        let mut inst = Instrument::from_zones("Cymbal", vec![zone]).unwrap();
        inst.voice.attack = attack;
        inst.voice.lfos[0] = lfo;
        std::sync::Arc::new(InstrumentBaker::new().bake(&inst))
    }

    /// A cymbal of one steady tone, held flat for 2 s.
    fn cymbal(ratio: f32) -> std::sync::Arc<crate::instrument::BakedInstrument> {
        let amp = through(&[(0.0, 1.0), (2.0, 1.0), (2.01, 0.0)]);
        cymbal_with(ratio, 1_000.0, (amp, flat(0.0)), (0.0, None))
    }

    /// `inst` struck at full velocity on middle C, its left channel for `seconds`.
    fn struck(inst: std::sync::Arc<crate::instrument::BakedInstrument>, seconds: f32) -> Vec<f32> {
        use crate::engine::Command;
        use crate::offline::Offline;
        let mut offline = Offline::new(48_000.0);
        offline.leave_out_master();
        offline.send(Command::SetInstrument { slot: 0, inst });
        offline.send(Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 1.0,
        });
        let out = offline.render((seconds * 48_000.0) as usize);
        out.iter().step_by(2).copied().collect()
    }

    /// `s`'s amplitude at `freq` Hz at 48 kHz.
    fn amplitude_at(s: &[f32], freq: f32) -> f32 {
        let (re, im) = (s.iter().enumerate()).fold((0.0, 0.0), |(re, im), (i, &x)| {
            let a = std::f32::consts::TAU * freq * i as f32 / 48_000.0;
            (re + x * a.cos(), im + x * a.sin())
        });
        2.0 * (re * re + im * im).sqrt() / s.len() as f32
    }

    #[test]
    fn tones_follow_the_pitch_envelope() {
        // An octave up from 0.4 s to 0.5 s, held there.
        let pitch = through(&[(0.0, 0.0), (0.4, 0.0), (0.5, 12.0), (3.0, 12.0)]);
        let amp = through(&[(0.0, 1.0), (2.0, 1.0), (2.01, 0.0)]);
        let left = struck(cymbal_with(2.0, 1_000.0, (amp, pitch), (0.0, None)), 1.5);
        let base = 2.0 * crate::engine::key_freq(60) as f32;
        let (before, after) = (&left[0..14_400], &left[48_000..72_000]);
        assert!(amplitude_at(before, base) > 10.0 * amplitude_at(before, 2.0 * base));
        assert!(amplitude_at(after, 2.0 * base) > 10.0 * amplitude_at(after, base));
    }

    /// Plays `tones` on `banks` as note 1's zone 0, at 200 Hz, `len` samples into `out`,
    /// let go if `released`.
    fn play_into(
        banks: &mut ToneBanks,
        state: &mut ToneState,
        tones: &BakedTones,
        released: bool,
        out: &mut [f32],
    ) {
        banks.next_block();
        let owner = Owner { note: 1, zone: 0 };
        banks.play(state, owner, tones, (200.0, 1.0, 0.0), released, out);
    }

    fn most_step(s: &[f32]) -> f32 {
        (1..s.len())
            .map(|i| (s[i] - s[i - 1]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_live_edits_fades_run_their_length_across_short_blocks() {
        let tones = || tones(vec![(flat(1.0), vec![tone(1.0, 0.5, 1_000.0)])]);
        let (old, new) = (tones(), tones());
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let mut out = vec![0.0; 40 * BLOCK_LEN];
        let (before, after) = out.split_at_mut(20 * BLOCK_LEN);
        for block in before.chunks_mut(BLOCK_LEN) {
            play_into(&mut banks, &mut state, &old, false, block);
        }
        // The edit, in blocks of 1, 5 and 26 samples, then whole ones.
        let mut at = 0;
        for len in [1, 5, 26, 1, 5, 26].into_iter().chain([BLOCK_LEN; 8]) {
            play_into(
                &mut banks,
                &mut state,
                &new,
                false,
                &mut after[at..at + len],
            );
            at += len;
        }
        let steady = most_step(&before[10 * BLOCK_LEN..]);
        let around = most_step(&out[19 * BLOCK_LEN..24 * BLOCK_LEN]);
        assert!(around < 2.5 * steady, "{around} against {steady}");
        // The old tone falls over 32 samples, the new one rises over the next 32.
        let after = &out[20 * BLOCK_LEN..];
        let peak = |from: usize| {
            after[from..from + 4]
                .iter()
                .fold(0.0_f32, |m, s| m.max(s.abs()))
        };
        assert!(peak(28) < 0.2 * peak(0) && peak(60) > 0.8 * peak(0));
    }

    #[test]
    fn an_edit_during_a_fade_in_fades_out_from_where_it_was() {
        let tones = || tones(vec![(flat(1.0), vec![tone(1.0, 0.5, 1_000.0)])]);
        let (first, second, third) = (tones(), tones(), tones());
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let mut out = vec![0.0; 40 * BLOCK_LEN];
        let (before, after) = out.split_at_mut(20 * BLOCK_LEN);
        for block in before.chunks_mut(BLOCK_LEN) {
            play_into(&mut banks, &mut state, &first, false, block);
        }
        // The first edit fades the old tone out over a block, and the second tone rises for
        // one sample before the second edit.
        let mut at = 0;
        let edits = [(&second, BLOCK_LEN), (&second, 1)].into_iter();
        let then = [5, 26]
            .into_iter()
            .chain([BLOCK_LEN; 8])
            .map(|len| (&third, len));
        for (tones, len) in edits.chain(then) {
            play_into(
                &mut banks,
                &mut state,
                tones,
                false,
                &mut after[at..at + len],
            );
            at += len;
        }
        let steady = most_step(&before[10 * BLOCK_LEN..]);
        let around = most_step(&out[19 * BLOCK_LEN..26 * BLOCK_LEN]);
        assert!(around < 2.5 * steady, "{around} against {steady}");
    }

    #[test]
    fn a_live_edit_late_in_a_release_carries_the_release_on() {
        // Held at 1, then falling to silence over a second once let go.
        let level = || {
            let curve = Curve::new(
                vec![
                    Point::new(0.0, 1.0),
                    Point::new(0.1, 1.0),
                    Point::new(1.1, 0.0),
                ],
                vec![Interp::Linear; 2],
            )
            .unwrap();
            Envelope::new(curve, Some(crate::envelope::Sustain::Point(1))).unwrap()
        };
        let tones = || tones(vec![(level(), vec![tone(1.0, 0.5, 1_000.0)])]);
        let (old, new) = (tones(), tones());
        let mut banks = ToneBanks::new(48_000.0);
        let mut state = ToneState::Waiting;
        let blocks = |seconds: f32| (seconds * 48_000.0) as usize / BLOCK_LEN;
        let mut out = vec![0.0; blocks(1.2) * BLOCK_LEN];
        for (b, block) in out.chunks_mut(BLOCK_LEN).enumerate() {
            // Let go at 0.2 s; edited at 0.8 s, 0.6 s into the release.
            let tones = if b < blocks(0.8) { &old } else { &new };
            play_into(&mut banks, &mut state, tones, b >= blocks(0.2), block);
        }
        let level_at = |t: f32| {
            let from = (t * 48_000.0) as usize;
            out[from..from + 960]
                .iter()
                .fold(0.0_f32, |m, s| m.max(s.abs()))
        };
        let (before, after) = (level_at(0.75), level_at(0.85));
        assert!(after < before, "{after} after the edit, {before} before it");
    }

    #[test]
    fn a_live_edit_to_fewer_or_more_tones_plays_on_without_a_jump() {
        use crate::engine::Command;
        use crate::instrument::{Instrument, InstrumentBaker, Sound, Zone};
        use crate::offline::Offline;
        // A cymbal of `count` low tones in one group, ringing on.
        let cymbal = |count: usize| {
            let mut sound = Sound::init();
            sound.tone_gain = 0.0;
            sound.amp = through(&[(0.0, 1.0), (5.0, 1.0), (5.01, 0.0)]);
            let tones = (0..count)
                .map(|i| tone(0.5 + 0.25 * i as f32, 0.2, 1_000.0))
                .collect();
            sound.tones = Some(
                Tones::new(vec![ToneGroup {
                    level: flat(1.0),
                    tones,
                }])
                .unwrap(),
            );
            let zone = Zone {
                fixed_pitch: true,
                ..Zone::everywhere(sound)
            };
            let inst = Instrument::from_zones("Cymbal", vec![zone]).unwrap();
            std::sync::Arc::new(InstrumentBaker::new().bake(&inst))
        };
        let mut offline = Offline::new(48_000.0);
        offline.leave_out_master();
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: cymbal(5),
        });
        offline.send(Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 1.0,
        });
        let mut left: Vec<f32> = Vec::new();
        let mut render = |offline: &mut Offline, frames: usize| {
            let out = offline.render(frames);
            left.extend(out.iter().step_by(2));
        };
        render(&mut offline, 4_800);
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: cymbal(2),
        });
        render(&mut offline, 4_800);
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: cymbal(7),
        });
        render(&mut offline, 4_800);
        let most_step = |s: &[f32]| {
            (1..s.len())
                .map(|i| (s[i] - s[i - 1]).abs())
                .fold(0.0, f32::max)
        };
        // Steadily ringing, no sample moves further than the tones' own swings allow; across
        // each edit, no further than half as much again.
        let steady = most_step(&left[2_400..4_800]);
        assert!(
            most_step(&left[4_700..5_200]) < 1.5 * steady,
            "into two tones"
        );
        let seven = most_step(&left[12_000..14_400]);
        assert!(
            most_step(&left[9_500..10_000]) < 1.5 * seven.max(steady),
            "into seven"
        );
        // The new tones sound once each edit has settled.
        let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        assert!(rms(&left[7_000..9_000]) > 0.1 * rms(&left[2_400..4_800]));
        assert!(rms(&left[12_000..14_400]) > rms(&left[7_000..9_000]));
    }

    #[test]
    fn a_pitch_lfo_moves_the_tones() {
        use crate::lfo::{Lfo, LfoRate, LfoShape, LfoTarget};
        // A square wave an octave either way, once a second: the tone, at twice middle C,
        // spends half of each second an octave up and half an octave down, never at its
        // own pitch.
        let lfo = Lfo {
            shape: LfoShape::Square,
            rate: LfoRate::Hz(1.0),
            depth: 1200.0,
            target: LfoTarget::Pitch,
            ..Lfo::default()
        };
        let amp = through(&[(0.0, 1.0), (2.0, 1.0), (2.01, 0.0)]);
        let left = struck(
            cymbal_with(2.0, 1_000.0, (amp, flat(0.0)), (0.0, Some(lfo))),
            1.0,
        );
        let own = 2.0 * crate::engine::key_freq(60) as f32;
        let (first, second) = (&left[4_800..19_200], &left[28_800..43_200]);
        for half in [first, second] {
            let moved = amplitude_at(half, 2.0 * own).max(amplitude_at(half, 0.5 * own));
            assert!(moved > 10.0 * amplitude_at(half, own), "{moved}");
        }
        let up = |half: &[f32]| amplitude_at(half, 2.0 * own) > amplitude_at(half, 0.5 * own);
        assert_ne!(
            up(first),
            up(second),
            "an octave up in one half, down in the other"
        );
    }

    #[test]
    fn tones_fall_on_the_zones_time_while_a_quicker_attack_hurries_its_onset() {
        // The amp rises over 0.5 s: with an attack of 10 ms the onset plays that much
        // quicker, and the tone has fallen as far as the zone has gone by then.
        let amp = || through(&[(0.0, 0.0), (0.5, 1.0), (3.0, 1.0), (3.01, 0.0)]);
        let decay = 2.0;
        let freq = 2.0 * crate::engine::key_freq(60) as f32;
        let level = |attack: f32| {
            let left = struck(
                cymbal_with(2.0, decay, (amp(), flat(0.0)), (attack, None)),
                1.1,
            );
            amplitude_at(&left[48_000..52_800], freq)
        };
        let (quick, as_recorded) = (level(0.01), level(0.0));
        // Its onset, 0.35 s of the zone's (where the amp is 3 dB under its top), played in
        // 10 ms: the zone is 0.34 s further on at 1 s.
        let onset = BakedEnvelope::bake(&amp()).onset();
        let ahead_db = -60.0 * (onset - 0.01) / decay;
        let got = 20.0 * (quick / as_recorded).log10();
        assert!((got - ahead_db).abs() < 1.0, "{got} dB, not {ahead_db}");
    }

    #[test]
    fn a_tone_too_quiet_for_the_floor_is_left_out_and_a_quiet_one_stops_at_it() {
        // Alone, so 90 dB under the loudest is no limit sooner than the floor: 1e-17
        // falls to 1e-20 (60 dB) in one decay.
        let baked = tones(vec![(flat(1.0), vec![tone(1.0, 1e-17, 1.0)])]);
        let life = baked.groups[0].tones[0].life;
        assert!((life - 1.0).abs() < 1e-3, "{life}");
        // Alone too, so loudest: under the floor from the start.
        let under = tones(vec![(flat(1.0), vec![tone(1.0, 1e-25, 1.0)])]);
        assert!(under.groups[0].tones.is_empty());
    }

    #[test]
    fn a_zone_plays_its_tones_through_the_engine_and_a_new_hit_takes_over_its_voice() {
        use crate::engine::{Command, key_freq};
        use crate::offline::Offline;
        let mut offline = Offline::new(48_000.0);
        offline.leave_out_master();
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: cymbal(4.0),
        });
        offline.send(Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 1.0,
        });
        let first = offline.render(48_000);
        let left: Vec<f32> = first.iter().step_by(2).copied().collect();
        // Four times middle C, at a steady level.
        let freq = 4.0 * key_freq(60) as f32;
        let at = |s: &[f32]| {
            let (re, im) = (s.iter().enumerate()).fold((0.0, 0.0), |(re, im), (i, &x)| {
                let a = std::f32::consts::TAU * freq * i as f32 / 48_000.0;
                (re + x * a.cos(), im + x * a.sin())
            });
            2.0 * (re * re + im * im).sqrt() / s.len() as f32
        };
        let level = at(&left[24_000..48_000]);
        let whole = rms(&left[24_000..48_000]) * std::f32::consts::SQRT_2;
        assert!(level > 0.01, "the tone sounds at {level}");
        assert!((level / whole - 1.0).abs() < 0.02, "nothing but the tone");
        // A second hit chokes the first, which fades, leaving one voice ringing.
        offline.send(Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 1.0,
        });
        offline.render(48);
        assert_eq!(offline.active_voices(), 2);
        offline.render(4_800);
        assert_eq!(offline.active_voices(), 1);
        let second = offline.render(24_000);
        let left: Vec<f32> = second.iter().step_by(2).copied().collect();
        let again = at(&left);
        assert!((again / level - 1.0).abs() < 0.02, "{again} after {level}");
    }

    #[test]
    fn invalid_tones_are_refused() {
        let group = |tones: Vec<Tone>| ToneGroup {
            level: flat(1.0),
            tones,
        };
        assert_eq!(Tones::new(vec![]), Err(ToneError::Groups(0)));
        assert_eq!(
            Tones::new(vec![group(vec![tone(1.0, 1.0, 1.0)]), group(vec![])]),
            Err(ToneError::EmptyGroup(1))
        );
        assert_eq!(
            Tones::new(vec![group(vec![tone(1.0, 1.0, 1.0); MAX_TONES + 1])]),
            Err(ToneError::Count(MAX_TONES + 1))
        );
        assert_eq!(
            Tones::new(vec![
                group(vec![tone(1.0, 1.0, 1.0)]),
                group(vec![tone(1.0, 1.5, 1.0)])
            ]),
            Err(ToneError::Gain(1))
        );
        assert_eq!(
            Tones::new(vec![group(vec![tone(0.0, 1.0, 1.0)])]),
            Err(ToneError::Ratio(0))
        );
        assert_eq!(
            Tones::new(vec![group(vec![tone(1.0, 1.0, 0.0)])]),
            Err(ToneError::Decay(0))
        );
        // Above 0, but so short that its rate overflows to infinity.
        assert_eq!(
            Tones::new(vec![group(vec![tone(1.0, 1.0, 1e-38)])]),
            Err(ToneError::Decay(0))
        );
        let loud = ToneGroup {
            level: flat(1.5),
            tones: vec![tone(1.0, 1.0, 1.0)],
        };
        assert_eq!(Tones::new(vec![loud]), Err(ToneError::Level(0)));
    }
}
