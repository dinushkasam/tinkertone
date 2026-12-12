//! Partials (MVP design §3.2, §4.1): sines at any ratio to the note's frequency, each
//! rising over its own attack and then dying away at its own speed, as the overtones of
//! struck strings and drums do. Their model, their baked form, and the oscillators a voice
//! plays them with.

use std::f64::consts::{PI, TAU};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::effects::DENORMAL_FLOOR;
use crate::envelope::{BakedEnvelope, Envelope, EnvelopeClock};

/// Most partials a sound can have.
pub const MAX_PARTIALS: usize = 64;
/// The fastest a partial may beat, Hz. The beat's level is worked out once a block
/// ([`crate::engine::BLOCK_LEN`] frames) and ramped between: at 50 Hz it turns 12° a
/// block at 48 kHz, which a straight ramp follows to within 1 %. The analysis fits beats
/// of at most a quarter of its frame rate, 25 Hz.
pub const MAX_BEAT_HZ: f32 = 50.0;
/// A partial whose level is less than this fraction of the voice's loudest partial's
/// (more than 90 dB below it) is skipped.
const SKIP_BELOW: f32 = 3.162_277_7e-5;
/// Oscillators run in groups of this many, which the compiler turns into vector
/// instructions.
const LANES: usize = 8;
const GROUPS: usize = MAX_PARTIALS / LANES;

/// A value for each partial: partial `k` at `[k / LANES][k % LANES]`.
type Bank = [[f32; LANES]; GROUPS];
const ZEROS: Bank = [[0.0; LANES]; GROUPS];
const ONES: Bank = [[1.0; LANES]; GROUPS];

/// One partial: a sine at `ratio` times the note's frequency (the root key's, in a
/// fixed-pitch zone). Its level rises from silence to `gain` in a straight line over
/// `attack` seconds, then falls exponentially, 60 dB every `decay` seconds. With a second
/// stage, once it has fallen `knee` dB from its peak it falls 60 dB every `decay2`
/// seconds instead, as a piano string's prompt sound gives way to its aftersound. With a
/// beat, a second sine `beat.hz` above it sounds with it ([`Beat`]), so the two beat.
///
/// Invariants, checked by [`Partials::new`]: the ratio a number above 0, the gain in
/// 0..=1, the attack a number of seconds, 0 or more, the decay a number of seconds
/// above 0, `knee` and `decay2` both set or both not, each a number above 0, and the
/// beat's own ([`Beat`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partial {
    pub ratio: f32,
    pub gain: f32,
    /// Seconds from silence to `gain`.
    pub attack: f32,
    /// Seconds to fall 60 dB, after the attack.
    pub decay: f32,
    /// dB below its peak where the second stage starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knee: Option<f32>,
    /// Seconds to fall 60 dB in the second stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decay2: Option<f32>,
    /// A second sine just above it, which it beats with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<Beat>,
}

/// A partial's second sine, `hz` above it: rising with it over its attack to `depth`
/// times its gain, starting `phase` degrees ahead of it, then falling 60 dB every `decay`
/// seconds on its own. The two beat `hz` times a second, as a piano's unison strings and
/// the two ways a guitar string swings do, and where they die away at different speeds,
/// the partial dips and swells again before the slower one carries on.
///
/// Invariants, checked with its partial: `hz` a number above 0, `depth` in 0..=1, `decay`
/// a number of seconds above 0, and `phase` in 0..360.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub hz: f32,
    pub depth: f32,
    pub decay: f32,
    pub phase: f32,
}

/// A sound's partials: 1 to [`MAX_PARTIALS`] of them, summed and scaled by the `level`
/// envelope.
///
/// Invariants: the partials' own, checked by [`Partials::new`] and kept because they are
/// private, and `level` in [`Domain::LEVEL`], which [`Sound::check`] checks.
///
/// [`Domain::LEVEL`]: crate::curve::Domain::LEVEL
/// [`Sound::check`]: crate::instrument::Sound::check
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawPartials")]
pub struct Partials {
    /// Time → level of all the partials together.
    pub level: Envelope,
    partials: Vec<Partial>,
}

#[derive(Deserialize)]
struct RawPartials {
    level: Envelope,
    partials: Vec<Partial>,
}

impl TryFrom<RawPartials> for Partials {
    type Error = PartialsError;

    fn try_from(raw: RawPartials) -> Result<Self, PartialsError> {
        Partials::new(raw.level, raw.partials)
    }
}

/// Why partials are not valid [`Partials`]; each partial by its place.
#[derive(Clone, Debug, PartialEq)]
pub enum PartialsError {
    Count(usize),
    Ratio(usize),
    Gain(usize),
    Attack(usize),
    Decay(usize),
    /// A knee without a second decay, or the other way round.
    SecondStage(usize),
    Knee(usize),
    Decay2(usize),
    BeatHz(usize),
    BeatDepth(usize),
    BeatDecay(usize),
    BeatPhase(usize),
}

impl fmt::Display for PartialsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(n) => write!(f, "a sound needs 1 to {MAX_PARTIALS} partials, not {n}"),
            Self::Ratio(i) => write!(f, "partial {}'s ratio must be a number above 0", i + 1),
            Self::Gain(i) => write!(f, "partial {}'s gain must be between 0 and 1", i + 1),
            Self::Attack(i) => write!(
                f,
                "partial {}'s attack must be a number of seconds, 0 or more",
                i + 1
            ),
            Self::Decay(i) => write!(
                f,
                "partial {}'s decay must be a number of seconds above 0",
                i + 1
            ),
            Self::SecondStage(i) => write!(
                f,
                "partial {}'s knee and decay2 must be given together, or neither",
                i + 1
            ),
            Self::Knee(i) => write!(f, "partial {}'s knee must be a number of dB above 0", i + 1),
            Self::Decay2(i) => write!(
                f,
                "partial {}'s decay2 must be a number of seconds above 0",
                i + 1
            ),
            Self::BeatHz(i) => write!(
                f,
                "partial {}'s beat must be above 0 and at most {MAX_BEAT_HZ} Hz",
                i + 1
            ),
            Self::BeatDepth(i) => {
                write!(f, "partial {}'s beat depth must be between 0 and 1", i + 1)
            }
            Self::BeatDecay(i) => write!(
                f,
                "partial {}'s beat decay must be a number of seconds above 0",
                i + 1
            ),
            Self::BeatPhase(i) => write!(
                f,
                "partial {}'s beat phase must be a number of degrees, 0 or more and under 360",
                i + 1
            ),
        }
    }
}

impl std::error::Error for PartialsError {}

impl Partial {
    /// Checks the invariants listed on [`Partial`]; `i` is its place, for the error.
    fn check(&self, i: usize) -> Result<(), PartialsError> {
        if !(self.ratio.is_finite() && self.ratio > 0.0) {
            return Err(PartialsError::Ratio(i));
        }
        if !(0.0..=1.0).contains(&self.gain) {
            return Err(PartialsError::Gain(i));
        }
        if !(self.attack.is_finite() && self.attack >= 0.0) {
            return Err(PartialsError::Attack(i));
        }
        if !(self.decay.is_finite() && self.decay > 0.0) {
            return Err(PartialsError::Decay(i));
        }
        match (self.knee, self.decay2) {
            (None, None) => {}
            (Some(knee), Some(decay2)) => {
                if !(knee.is_finite() && knee > 0.0) {
                    return Err(PartialsError::Knee(i));
                }
                if !(decay2.is_finite() && decay2 > 0.0) {
                    return Err(PartialsError::Decay2(i));
                }
            }
            _ => return Err(PartialsError::SecondStage(i)),
        }
        if let Some(beat) = self.beat {
            if !(beat.hz > 0.0 && beat.hz <= MAX_BEAT_HZ) {
                return Err(PartialsError::BeatHz(i));
            }
            if !(0.0..=1.0).contains(&beat.depth) {
                return Err(PartialsError::BeatDepth(i));
            }
            if !(beat.decay.is_finite() && beat.decay > 0.0) {
                return Err(PartialsError::BeatDecay(i));
            }
            if !(0.0..360.0).contains(&beat.phase) {
                return Err(PartialsError::BeatPhase(i));
            }
        }
        Ok(())
    }
}

impl Partials {
    /// `partials` scaled by `level`, checking the invariants listed on [`Partial`] and
    /// their count.
    pub fn new(level: Envelope, partials: Vec<Partial>) -> Result<Self, PartialsError> {
        if !(1..=MAX_PARTIALS).contains(&partials.len()) {
            return Err(PartialsError::Count(partials.len()));
        }
        for (i, partial) in partials.iter().enumerate() {
            partial.check(i)?;
        }
        Ok(Self { level, partials })
    }

    pub fn partials(&self) -> &[Partial] {
        &self.partials
    }

    /// Puts `partial` in place of partial `i`, if it keeps the invariants listed on
    /// [`Partial`]; otherwise changes nothing and says why.
    pub fn set(&mut self, i: usize, partial: Partial) -> Result<(), PartialsError> {
        partial.check(i)?;
        let count = self.partials.len();
        let slot = self
            .partials
            .get_mut(i)
            .ok_or(PartialsError::Count(count))?;
        *slot = partial;
        Ok(())
    }

    /// Adds `partial` after the others and returns its place, if there is room for it and
    /// it keeps the invariants listed on [`Partial`]; otherwise changes nothing and says why.
    pub fn push(&mut self, partial: Partial) -> Result<usize, PartialsError> {
        let i = self.partials.len();
        if i >= MAX_PARTIALS {
            return Err(PartialsError::Count(i + 1));
        }
        partial.check(i)?;
        self.partials.push(partial);
        Ok(i)
    }

    /// Takes partial `i` out, unless it is the only one.
    pub fn remove(&mut self, i: usize) -> bool {
        if self.partials.len() <= 1 || i >= self.partials.len() {
            return false;
        }
        self.partials.remove(i);
        true
    }
}

/// Partials baked for the audio thread.
#[derive(Debug)]
pub struct BakedPartials {
    pub level: BakedEnvelope,
    partials: Box<[BakedPartial]>,
    /// Whether any partial beats: only then do the oscillators play second sines.
    beats: bool,
}

/// A partial as the oscillators use it.
#[derive(Clone, Copy, Debug)]
struct BakedPartial {
    ratio: f32,
    gain: f32,
    attack: f32,
    /// Fall in nepers a second after the attack: ln 1000 / decay.
    rate: f32,
    /// The second stage: the fall in nepers where it starts (infinite without one), the
    /// seconds from note-on when it does, and its fall in nepers a second.
    knee: f32,
    t_knee: f32,
    rate2: f32,
    /// The beat: its level at its peak (0 without one), its fall in nepers a second, how
    /// fast it turns against the partial (Hz) and where it starts, in turns.
    beat_level: f32,
    beat_rate: f32,
    beat_hz: f32,
    beat_phase: f32,
}

impl BakedPartials {
    pub fn bake(partials: &Partials) -> Self {
        let ln_1000 = 1000.0_f32.ln();
        let nepers_per_db = std::f32::consts::LN_10 / 20.0;
        Self {
            level: BakedEnvelope::bake(&partials.level),
            beats: partials.partials.iter().any(|p| p.beat.is_some()),
            partials: partials
                .partials
                .iter()
                .map(|p| {
                    let rate = ln_1000 / p.decay;
                    let knee = p.knee.map_or(f32::INFINITY, |k| k * nepers_per_db);
                    BakedPartial {
                        ratio: p.ratio,
                        gain: p.gain,
                        attack: p.attack,
                        rate,
                        knee,
                        t_knee: p.attack + knee / rate,
                        rate2: p.decay2.map_or(0.0, |d| ln_1000 / d),
                        beat_level: p.beat.map_or(0.0, |b| p.gain * b.depth),
                        beat_rate: p.beat.map_or(0.0, |b| ln_1000 / b.decay),
                        beat_hz: p.beat.map_or(0.0, |b| b.hz),
                        beat_phase: p.beat.map_or(0.0, |b| b.phase / 360.0),
                    }
                })
                .collect(),
        }
    }
}

impl BakedPartial {
    /// The partial's level `t` seconds after note-on: a straight rise from 0 to its gain
    /// over its attack, then a fall of 60 dB every `decay` seconds, and past the knee,
    /// 60 dB every `decay2` seconds.
    fn level(&self, t: f32) -> f32 {
        let rise = if t < self.attack {
            t / self.attack
        } else {
            1.0
        };
        let fall = if t > self.t_knee {
            self.knee + self.rate2 * (t - self.t_knee)
        } else {
            self.rate * (t - self.attack).max(0.0)
        };
        self.gain * rise * (-fall).exp()
    }

    /// The beat's sine `t` seconds after note-on (`t64`, the same in f64, turns it): its
    /// level, rising with the partial over its attack and then falling 60 dB every
    /// `beat.decay` seconds, as a phasor at its angle ahead of the partial.
    fn beat(&self, t: f32, t64: f64) -> (f32, f32) {
        let rise = if t < self.attack {
            t / self.attack
        } else {
            1.0
        };
        let level = self.beat_level * rise * (-(self.beat_rate * (t - self.attack).max(0.0))).exp();
        let turns = (f64::from(self.beat_phase) + f64::from(self.beat_hz) * t64).fract();
        let (sin, cos) = (std::f32::consts::TAU * turns as f32).sin_cos();
        (level * cos, level * sin)
    }
}

/// A zone's partials in a voice, as recursive oscillators: each partial is a complex
/// phasor turned by a fixed step every sample (four multiplies and two adds), its sine the
/// phasor's imaginary part. The state is laid out a field per value, in groups of
/// [`LANES`], so the compiler vectorises the turns. A partial that beats has a complex
/// level, its own plus its beat's phasor, so its sine and the beat's come from the one
/// phasor: the level's real part times the phasor's sine, plus its imaginary part times
/// the phasor's cosine (two multiplies more).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PartialOscillators {
    re: Bank,
    im: Bank,
    /// Each partial's step: the turn per sample as a unit phasor, and as an angle in
    /// radians, so it is only worked out again when it changes.
    cos: Bank,
    sin: Bank,
    angle: Bank,
    /// Each partial's level at the end of the last block, where the next block's ramp
    /// starts.
    level: Bank,
    /// The imaginary part of each partial's level, which only beats give, at the end of
    /// the last block.
    level_im: Bank,
    /// The level envelope's clock.
    clock: EnvelopeClock,
    /// The zone's samples since note-on: whole numbers, unless an onset played quicker.
    elapsed: f64,
}

/// One block of a zone's partials: planned for every zone of the voice first, so each
/// can skip the partials far below the voice's loudest, then settled into ramps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PartialsBlock {
    /// Each partial's level at the block's end, before skipping, and its imaginary part.
    target: Bank,
    target_im: Bank,
    /// What the zone's partials are scaled by in the voice: its weight and amp level.
    scale: f32,
    /// The loudest partial's level in the voice: its target times `scale`.
    loudest: f32,
    /// Each partial's level ramp across the block: where it starts and how far it moves.
    start: Bank,
    delta: Bank,
    start_im: Bank,
    delta_im: Bank,
    /// The groups with a partial that sounds in this block; the others are not run.
    active: [bool; GROUPS],
    /// The groups up to the last active one: the oscillators run no further.
    groups: usize,
    /// Whether any partial beats, so the levels' imaginary parts play.
    beats: bool,
}

impl PartialsBlock {
    pub(crate) fn loudest(&self) -> f32 {
        self.loudest
    }
}

impl PartialOscillators {
    /// Every phasor at phase 0, so each partial starts as a sine from 0.
    pub(crate) const START: PartialOscillators = PartialOscillators {
        re: ONES,
        im: ZEROS,
        cos: ONES,
        sin: ZEROS,
        angle: ZEROS,
        level: ZEROS,
        level_im: ZEROS,
        clock: EnvelopeClock::START,
        elapsed: 0.0,
    };

    /// Note-off: the level envelope releases from the level it reached, as the noise's
    /// does. The partials themselves go on decaying.
    pub(crate) fn release(&mut self, partials: &BakedPartials) {
        self.clock.release(&partials.level, true);
    }

    /// Moves the clocks `seconds` on without playing, for a legato note's zone that fades
    /// in where a held note settles.
    pub(crate) fn skip(&mut self, partials: &BakedPartials, seconds: f32, sample_rate: f32) {
        self.clock.advance(&partials.level, seconds);
        self.elapsed += f64::from(seconds * sample_rate);
    }

    /// Plans the next block of `partials`, `step` of the zone's samples, with the note at
    /// `freq` Hz, the zone scaled by `scale` in the voice: each partial's level at the
    /// block's end, which is its own level, plus its beat's phasor if it beats, times the
    /// level envelope's. A partial at or above half the sample rate would alias: it keeps
    /// its last step and gets no level, so it fades out over the block, as a skipped one
    /// does.
    pub(crate) fn plan(
        &mut self,
        partials: &BakedPartials,
        freq: f64,
        scale: f32,
        sample_rate: f32,
        step: f64,
    ) -> PartialsBlock {
        self.clock
            .advance(&partials.level, step as f32 / sample_rate);
        let level = self.clock.value(&partials.level);
        self.elapsed += step;
        let t64 = self.elapsed / f64::from(sample_rate);
        let t = t64 as f32;
        let mut target = ZEROS;
        let mut target_im = ZEROS;
        let steps = self
            .angle
            .as_flattened_mut()
            .iter_mut()
            .zip(self.cos.as_flattened_mut())
            .zip(self.sin.as_flattened_mut());
        for ((partial, (target, target_im)), ((angle, cos), sin)) in partials
            .partials
            .iter()
            .zip(
                target
                    .as_flattened_mut()
                    .iter_mut()
                    .zip(target_im.as_flattened_mut()),
            )
            .zip(steps)
        {
            let step = TAU * freq * f64::from(partial.ratio) / f64::from(sample_rate);
            if step >= PI {
                continue;
            }
            if step as f32 != *angle {
                *angle = step as f32;
                *cos = step.cos() as f32;
                *sin = step.sin() as f32;
            }
            *target = level * partial.level(t);
            if partials.beats {
                let (re, im) = partial.beat(t, t64);
                *target += level * re;
                *target_im = level * im;
            }
        }
        // Rounding changes each phasor's length a little every sample; setting it back to
        // 1 once a block keeps the levels exact.
        for (re, im) in self
            .re
            .as_flattened_mut()
            .iter_mut()
            .zip(self.im.as_flattened_mut())
        {
            let norm = (*re * *re + *im * *im).sqrt().recip();
            *re *= norm;
            *im *= norm;
        }
        let loudest = if partials.beats {
            let magnitudes = target.as_flattened().iter().zip(target_im.as_flattened());
            magnitudes.map(|(re, im)| re.hypot(*im)).fold(0.0, f32::max)
        } else {
            target.as_flattened().iter().copied().fold(0.0, f32::max)
        };
        PartialsBlock {
            target,
            target_im,
            scale,
            loudest: scale * loudest,
            start: ZEROS,
            delta: ZEROS,
            start_im: ZEROS,
            delta_im: ZEROS,
            active: [false; GROUPS],
            groups: 0,
            beats: partials.beats,
        }
    }

    /// Settles `block`'s ramps: each partial from where the last block left it to its
    /// level at this block's end, or to silence when it is skipped: more than 90 dB below
    /// `loudest`, the voice's loudest partial in this block, or below [`DENORMAL_FLOOR`] in
    /// the voice, so a partial that has died away ends in silence rather than in the
    /// CPU's slow subnormal numbers.
    pub(crate) fn settle(&mut self, block: &mut PartialsBlock, loudest: f32) {
        let floor = (loudest * SKIP_BELOW).max(DENORMAL_FLOOR);
        for (g, active) in block.active.iter_mut().enumerate() {
            for l in 0..LANES {
                let target = block.target[g][l];
                if block.beats {
                    let target_im = block.target_im[g][l];
                    let heard = target.hypot(target_im) * block.scale;
                    let (end, end_im) = if heard >= floor {
                        (target, target_im)
                    } else {
                        (0.0, 0.0)
                    };
                    let (start, start_im) = (self.level[g][l], self.level_im[g][l]);
                    block.start[g][l] = start;
                    block.delta[g][l] = end - start;
                    block.start_im[g][l] = start_im;
                    block.delta_im[g][l] = end_im - start_im;
                    self.level[g][l] = end;
                    self.level_im[g][l] = end_im;
                    *active |= start != 0.0 || end != 0.0 || start_im != 0.0 || end_im != 0.0;
                    continue;
                }
                let heard = target * block.scale;
                let end = if heard >= floor { target } else { 0.0 };
                let start = self.level[g][l];
                block.start[g][l] = start;
                block.delta[g][l] = end - start;
                self.level[g][l] = end;
                *active |= start != 0.0 || end != 0.0;
            }
        }
        block.groups = block.active.iter().rposition(|&a| a).map_or(0, |g| g + 1);
    }

    /// The partials' next sample, their levels `w` of the way along `block`'s ramps.
    pub(crate) fn next(&mut self, block: &PartialsBlock, w: f32) -> f32 {
        let mut sum = [0.0_f32; LANES];
        for g in 0..block.groups {
            if !block.active[g] {
                continue;
            }
            let (re, im) = (&mut self.re[g], &mut self.im[g]);
            let (cos, sin) = (&self.cos[g], &self.sin[g]);
            let (start, delta) = (&block.start[g], &block.delta[g]);
            if block.beats {
                let (start_im, delta_im) = (&block.start_im[g], &block.delta_im[g]);
                for l in 0..LANES {
                    sum[l] +=
                        (start[l] + w * delta[l]) * im[l] + (start_im[l] + w * delta_im[l]) * re[l];
                    let turned = re[l] * cos[l] - im[l] * sin[l];
                    im[l] = re[l] * sin[l] + im[l] * cos[l];
                    re[l] = turned;
                }
                continue;
            }
            for l in 0..LANES {
                sum[l] += (start[l] + w * delta[l]) * im[l];
                let turned = re[l] * cos[l] - im[l] * sin[l];
                im[l] = re[l] * sin[l] + im[l] * cos[l];
                re[l] = turned;
            }
        }
        sum.iter().sum()
    }
}
