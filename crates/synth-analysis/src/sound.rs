//! Fitting a measured note into a zone's sound (MVP design §5.2, step 6):
//! - spectral keyframes sharing one set of phases, and the morph through them;
//! - partials for stretched and inharmonic overtones (ratio, level, attack, decay);
//! - noise bands and their level;
//! - the amp, pitch and noise envelopes, thinned as the engine draws them;
//! - how the note holds: a sustain loop over whole vibrato cycles that fades once the key
//!   is let go, a ring that letting go of the key damps, or a one-shot.

use std::f64::consts::TAU;

use serde::Deserialize;
use synth_core::bake::{Baker, DISPLAY_HARMONICS, level_in, top_harmonic_in};
use synth_core::engine::key_freq;
use synth_core::envelope::{Envelope, MAX_ENVELOPE_SECONDS, Sustain};
use synth_core::instrument::{
    CUTOFF_RANGE, FilterMode, MAX_KEYFRAMES, MAX_NOISE_BANDS, MAX_NOISE_GAIN, NoiseBand,
    NoiseFilter, NoiseLayer, Q_RANGE, Sound,
};
use synth_core::partials::{Beat, MAX_PARTIALS, Partial, Partials};
use synth_core::tones::{Tone, ToneGroup, Tones};
use synth_core::wave::{Harmonics, MAX_HARMONICS, Wave};

use crate::analysis::{MEASURE_SECONDS, MODE_WINDOW, Note, RANGE_DB, Tracking, median};
use crate::envelopes::{envelope, thin, thin_level};
use crate::fit::{
    LEVEL_FLOOR, LEVEL_TOLERANCE_DB, PITCH_TOLERANCE, blend, dot, morph_error, pick_keyframes_with,
    pitch_track, refine_keyframes, step_db,
};
use crate::measure::{db_power, mean, noise_bands_compared, pitch_summary};
use crate::noise::{fit_bands_within, from_hz, noise_from_hz, octave_bands, under_overtones};
use crate::pitch;
use crate::spectrum::{blackman_harris, overtone_freq};
use crate::tones::FittedTones;

/// The steady part of a note lies within this many dB of its peak (levels smoothed over
/// [`LEVEL_SMOOTH`] frames).
pub const STEADY_DB: f32 = 6.0;
/// Frames the level is smoothed over to find the steady part.
const LEVEL_SMOOTH: usize = 5;
/// A steady part falling faster than this decays (dB per second): the note rings.
const DECAY_DB_PER_S: f32 = 3.0;
/// After its steady part, a note that takes longer than [`RING_FALL_SECONDS`] to fall
/// this much further (dB) rings on by itself; a player stopping a note is quicker.
const RING_FALL_DB: f32 = 20.0;
const RING_FALL_SECONDS: f32 = 0.7;
/// A steady part shorter than this (seconds) is too short to loop: the note rings.
const MIN_LOOP_SECONDS: f32 = 0.1;
/// A loop spans as many whole vibrato cycles as fit in this long (seconds) and in the
/// steady part, at least one.
const MAX_LOOP_SECONDS: f32 = 1.2;
/// Without vibrato, a loop spans this long (seconds), or the steady part if shorter.
const PLAIN_LOOP_SECONDS: f32 = 0.5;
/// A loop's envelopes crossfade over one vibrato cycle ([`PLAIN_FADE_SECONDS`] without
/// vibrato), and over at most this share of the loop (see [`Loop::fade_frames`]), so a
/// loop takes at most 1 / (1 + this) of the steady part. A longer fade blends two
/// stretches of a real, irregular vibrato that are out of step, and flattens it.
const LOOP_FADE: f32 = 0.5;
const PLAIN_FADE_SECONDS: f32 = 0.1;
/// A loop's ends are chosen to join up; these weigh the differences at the join: pitch
/// in cents, its slope in cents per frame, level in dB and the spectrum's largest step
/// in dB ([`step_db`]). Each counts one unit of cost at its weight.
const JOIN_CENTS: f32 = 1.0;
const JOIN_SLOPE_CENTS: f32 = 1.0;
const JOIN_DB: f32 = 0.5;
const JOIN_STEP_DB: f32 = 3.0;
/// The loop may end before the steady part does, which delays the release after a key
/// is let go by as much: each this many seconds count one unit of cost too.
const JOIN_EARLY_SECONDS: f32 = 0.1;
/// The pitch's slope is brought to the loop start's over at most this many frames before
/// the wrap, as the join measure's turn spans (two frames either side).
const JOIN_TURN_FRAMES: usize = 4;
/// Overtones further than this from their harmonic places (cents) make a note
/// stretched: its strongest overtones become partials.
pub const PARTIAL_CENTS: f32 = 5.0;
/// A stretched note's overtone the measure counts for less than this, seconds, is no
/// partial: a few frames' blips in the noise fit a rise of tens of dB a second (the
/// Iowa guitar's pp Bb2, its 21st overtone 3 frames at the end, +50 dB/s), which the
/// partials' shared level takes from every other partial.
pub const PARTIAL_SECONDS: f32 = 0.2;
/// A partial that does not fall relative to the note decays this slowly, seconds to
/// −60 dB.
const LONGEST_DECAY: f32 = 60.0;
/// A partial whose level relative to the note rises by this much (dB) to its peak gets
/// an attack; one that starts at its peak gets none.
const ATTACK_RISE_DB: f32 = 3.0;
/// The noise level's loudest, which the bands' gains carry, is taken where the amp is
/// within 20 dB of its peak. Where the amp is quieter, as when a flute's breath sounds
/// before its tone, the noise over the amp is far higher than the engine can play (the
/// noise is scaled by the amp, the level stops at 1 and the gains at [`MAX_NOISE_GAIN`]),
/// and normalising to it would leave the held note's noise far too quiet.
const NOISE_AMP_FLOOR: f32 = 0.1;
/// The noise bands are fitted with gains low enough (at most [`MAX_NOISE_GAIN`]) for the
/// noise level, at most 1, to reach one of these shares of the frames of the note's
/// sustain, the loudest few stopping short: whichever plays the sustain's noise closest
/// by octave. A steady noise fits best reaching nearly every frame; a bow's scratch at
/// the attack, carrying most of a short note's noise, may need all of them, the bands
/// fitted wider to allow it.
const NOISE_REACHES: [f32; 5] = [0.5, 0.75, 0.9, 0.97, 1.0];
/// A ringing note's amp falls to silence this long after its recording ends, where it
/// holds until the key is let go, seconds.
const RING_END: f32 = 0.01;
/// A looping note, let go, falls from its level at the loop's end steadily in dB, this
/// many dB over the release, drawn in [`RELEASE_STEPS`] straight segments, the last one
/// to silence.
const RELEASE_FADE_DB: f32 = 60.0;
const RELEASE_STEPS: usize = 6;

/// How a fitted note holds while its key is down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hold {
    /// Chosen from the recording: a steady note loops, one dying away by itself rings,
    /// and an unpitched one plays once.
    #[default]
    Auto,
    /// A sustain loop over the steady part, fading over the release after note-off.
    Loop,
    /// The recorded decay while the key is down; letting go fades it over the release.
    Ring,
    /// The whole recording, whatever the key does.
    Once,
}

/// What a fit may use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Most keyframes, 1 to [`MAX_KEYFRAMES`].
    pub keyframes: usize,
    /// Most partials for a stretched or inharmonic note, 0 to [`MAX_PARTIALS`]; 0 puts
    /// every overtone in the keyframes.
    pub partials: usize,
    /// Whether every note counts as stretched, so gets partials however little it
    /// measures stretched ([`crate::manifest::Manifest::stretched`]).
    pub stretched: bool,
    /// Noise bands, 0 to [`MAX_NOISE_BANDS`]; 0 leaves the noise out.
    pub noise_bands: usize,
    pub hold: Hold,
    /// How long a ringing or looping note takes to fade once its key is let go, seconds.
    pub release: f32,
    /// Whether to shift the pitch envelope so the median pitch over the note's sustain
    /// sits on its key.
    pub tune: bool,
    /// For an unpitched note: fit the noise to what the recording has in its noise bands
    /// beyond what the partials put there ([`partials_in_noise`]), rather than to all of
    /// it.
    pub noise_past_partials: bool,
    /// For an unpitched note: give each noise band its own level over the note, so the
    /// noise's colour follows the recording's as it decays ([`unpitched_noise`]).
    pub noise_band_levels: bool,
    /// For a note with partials and keyframes, what its amp carries.
    pub carrier: Carrier,
    /// Whether the keyframes are baked with fine tables ([`Sound::fine_tables`]).
    pub fine_tables: bool,
    /// Whether the amp scales the noise; otherwise the noise's level is fitted on its own
    /// ([`fit_noise`]). A pitched note only: an unpitched one's amp is flat.
    pub noise_follows_amp: bool,
    /// Whether a partial may beat ([`Beat`]): where a second sine of its own, with its own
    /// level, decay, offset and phase, comes closer to its overtone than its decays alone
    /// ([`fit_beat`]).
    pub beats: bool,
}

/// What the amp of a note with partials and keyframes carries. The engine plays the
/// keyframes at the amp times `tone_gain`, and the partials at the amp times their level,
/// each within 1, so the carrier sets both how closely the keyframes follow their level
/// and how loud the zone can play at amp 1 (MVP design §5.3, Levels); unless the
/// keyframes have a level of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Carrier {
    /// The keyframes' level (since T7.5), `tone_gain` being their share of the partials'
    /// shared level at this fraction of the counted frames: at 0 the least, so they play
    /// their level exactly; higher shares play the frames under it too loud and gain level
    /// headroom.
    Keyframes(f32),
    /// The partials' shared level (as before T7.5), the keyframes playing at their median
    /// share of it.
    Partials,
    /// Whichever is louder, frame by frame, the keyframes and the partials each at their
    /// own level under it ([`Sound::tone_level`]): both follow their level exactly, and the
    /// zone gives up no headroom.
    Own,
}

/// A sustain loop, as frames of the note and seconds into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub start_frame: usize,
    pub end_frame: usize,
    pub start: f32,
    pub end: f32,
    /// The vibrato cycles it spans, if the note has vibrato.
    pub cycles: Option<f32>,
    /// Frames over which the envelopes are ramped, at the loop's end, to their values at
    /// its start: at most [`LOOP_FADE`] of the loop, within the steady part.
    pub fade_frames: usize,
    /// How far the pitch at the loop's start lies from its end's, cents: the step the
    /// join's ramp bends the loop's last fade frames by.
    pub step_cents: f32,
}

impl Loop {
    /// Its length, seconds.
    pub fn len(&self) -> f32 {
        self.end - self.start
    }
}

/// A note fitted into a sound, and what it took.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub sound: Sound,
    /// How it holds: never [`Hold::Auto`].
    pub hold: Hold,
    /// When the recording's player let go, seconds: the loop's end. `None` when the
    /// recording plays out with the key down.
    pub held: Option<f32>,
    pub looped: Option<Loop>,
    /// The keyframes' times, seconds.
    pub keyframes: Vec<f32>,
    /// The overtones (0 the fundamental; a drum's modes) that became partials.
    pub partials: Vec<usize>,
    pub noise_bands: usize,
    /// Points in the amp, pitch, morph and noise level envelopes.
    pub envelope_points: [usize; 4],
    /// How far the pitch envelope was shifted to tune the note to its key, cents: 0
    /// unless tuned.
    pub tuned_cents: f32,
    /// The overtone error of the keyframes alone ([`crate::fit::morph_error`]): what
    /// they reach with every frame's level exact, dB. 0 without keyframes.
    pub keyframe_error_db: f32,
    /// The overtone error of the partials' attacks and decays alone, with their shared
    /// level exact, over the frames each is counted in, dB. 0 without partials.
    pub partial_error_db: f32,
}

/// Fits `note`, measured at `key` (its zone's root), into a sound.
pub fn fit_sound(note: &Note, key: u8, settings: &Settings) -> Result<Fitted, String> {
    fit_sound_with(note, key, settings, None)
}

/// [`fit_sound`], an unpitched note playing `tones` ([`crate::tones::fit`]) in place of
/// partials, if it has them.
pub fn fit_sound_with(
    note: &Note,
    key: u8,
    settings: &Settings,
    tones: Option<&FittedTones>,
) -> Result<Fitted, String> {
    let fr = note.frame_rate();
    let time = |j: usize| j as f32 / fr;
    // Envelopes end within the engine's longest, leaving room for a ring's release.
    let longest = MAX_ENVELOPE_SECONDS - settings.release.max(0.0) - 2.0 * RING_END;
    let n = note.levels_db.len().min((longest * fr) as usize);
    if n < 2 {
        return Err("the note is too short to fit".to_owned());
    }
    let floor = note.floor_db();
    let frames: Vec<usize> = (0..n)
        .filter(|&j| note.levels_db[j] >= floor && note.voiced(j))
        .collect();
    if frames.is_empty() {
        return Err("the note has no pitched frames to fit".to_owned());
    }
    let unpitched = matches!(note.tracking, Tracking::Modes(_));
    if unpitched {
        return fit_unpitched(note, key, (n, &frames), settings, tones);
    }
    let pitch: Vec<f32> = pitch_track(note, key)[..n].to_vec();

    let mut hold = resolve(note, n, settings.hold);
    let looped = if hold == Hold::Loop {
        find_loop(note, n, &pitch)
    } else {
        None
    };
    if hold == Hold::Loop && looped.is_none() {
        hold = Hold::Ring;
    }
    let anchors: Vec<usize> = looped
        .map(|l| vec![l.start_frame, l.end_frame])
        .unwrap_or_default();

    // Overall level of the overtones, frame by frame.
    let total: Vec<f32> = (0..n)
        .map(|j| dot(&note.overtones.amps[j], &note.overtones.amps[j]).sqrt())
        .collect();
    let partial_overtones = partial_overtones(note, &frames, settings.partials, settings.stretched);
    let mut residual = note.clone();
    for frame in &mut residual.overtones.amps {
        for &k in &partial_overtones {
            frame[k] = 0.0;
        }
    }

    // Keyframes, sharing sine phases, their spectra refined to follow the frames they are
    // morphed into; a loop's ends share one spectrum, so the morph joins up when the loop
    // wraps from one to the other.
    let tonal = partial_overtones.len() < note.overtones.count();
    let keys = if tonal {
        let count = settings
            .keyframes
            .clamp(anchors.len().max(1), MAX_KEYFRAMES);
        pick_keyframes_with(&residual, &frames, count, &anchors)
    } else {
        vec![frames[0]]
    };
    let harmonics = note.overtones.count().clamp(1, MAX_HARMONICS);
    let (spectra, keyframe_error_db) = if tonal {
        let index = |frame: usize| keys.iter().position(|&k| k == frame);
        let tied = looped.and_then(|l| Some((index(l.start_frame)?, index(l.end_frame)?)));
        let spectra = refine_keyframes(&residual, &frames, &keys, tied);
        let error = morph_error(&residual, &frames, &keys, &spectra);
        (spectra, error)
    } else {
        (vec![vec![0.0; harmonics]], 0.0)
    };
    let mut waves = Vec::with_capacity(keys.len());
    for spectrum in &spectra {
        let amps = spectrum[..harmonics].to_vec();
        let wave = Harmonics::new(amps, vec![0.0; harmonics]).map_err(|e| e.to_string())?;
        waves.push(wave);
    }
    let mut morph_points = vec![(0.0, 0.0)];
    if keys.len() > 1 {
        let last = (keys.len() - 1) as f32;
        morph_points.extend(
            keys.iter()
                .enumerate()
                .map(|(i, &k)| (time(k), i as f32 / last)),
        );
    } else {
        morph_points.push((time(n - 1), 0.0));
    }
    morph_points.dedup_by(|b, a| a.0 == b.0);

    // The baked keyframes' low harmonics, which the amp is fitted through.
    let mut baker = Baker::new();
    let tables: Vec<[f32; DISPLAY_HARMONICS]> = waves
        .iter()
        .map(|w| {
            *baker
                .bake_wave_from(&Wave::Harmonics(w.clone()), 0, false)
                .harmonics()
        })
        .collect();
    let fine = settings.fine_tables;
    let top = level_in(note.nominal_f0.max(1.0), note.sample_rate, fine)
        .map_or(0, |level| top_harmonic_in(level, fine))
        .min(DISPLAY_HARMONICS)
        .min(note.overtones.count());
    let tone_level = |j: usize| {
        let blended = blend(&tables, &morph_points, time(j), tables.len());
        let actual = &residual.overtones.amps[j][..top];
        let norm = dot(&blended[..top], &blended[..top]);
        if norm > 0.0 {
            (dot(actual, &blended[..top]) / norm).max(0.0)
        } else {
            0.0
        }
    };

    let (partials, partial_error_db) =
        match fit_partials(note, &frames, &total, &partial_overtones, n, settings.beats) {
            Some((partials, level, error)) => (Some((partials, level)), error),
            None => (None, 0.0),
        };

    // Amp: through the keyframes for a harmonic note. With partials, the keyframes play
    // at `tone_gain` of the amp and the partials at their level of it (at most 1). With
    // `tone_gain` the least share of the partials' shared level the keyframes' overtones
    // take, the amp carries the keyframes' level exactly, or the partials' where that is
    // higher, and the partials' level what they need of it. (Until T7.5 the amp carried
    // the partials and the keyframes played at their median share: the piano's and
    // guitar's keyframe overtones, dying away faster than the partials, came out 10–30 dB
    // off on average.) The least is taken over the frames where an overtone the keyframes
    // play is within the measure's range of the strongest, as the measure counts it: where
    // they are only noise, their share would scale the amp to the noise; where they never
    // are, they don't play. Without keyframes, the amp carries the overtones' total, or
    // the partials' level where that is higher. The settings' carrier may take a higher
    // share instead, carry the partials as before T7.5, or give the keyframes a level of
    // their own ([`Carrier`]).
    let (amp, scale, tone_gain, partials, own) = if partial_overtones.is_empty() {
        let raw: Vec<f32> = (0..n).map(tone_level).collect();
        let peak = raw.iter().copied().fold(0.0_f32, f32::max);
        let amp: Vec<f32> = raw.iter().map(|a| a / peak.max(1e-30)).collect();
        (amp, peak, 1.0, partials, None)
    } else {
        let shared: Vec<f32> = (0..n)
            .map(|j| total[j] * partials.as_ref().map_or(1.0, |(_, level)| level[j]))
            .collect();
        let tone: Vec<f32> = (0..n).map(tone_level).collect();
        // The frames where an overtone the keyframes play, among those the tables hold
        // (which `tone_level` reads), is within the measure's range of the strongest.
        let strongest = |amps: &[f32]| amps.iter().copied().fold(0.0_f32, f32::max);
        let mut counted = vec![false; n];
        for &j in &frames {
            counted[j] = strongest(&residual.overtones.amps[j][..top])
                >= strongest(&note.overtones.amps[j]) * 10.0_f32.powf(-RANGE_DB / 20.0);
        }
        let carried_by = |tone_gain: f32| -> Vec<f32> {
            (0..n)
                .map(|j| {
                    if tone_gain > 0.0 {
                        (tone[j] / tone_gain).max(shared[j])
                    } else {
                        total[j].max(shared[j])
                    }
                })
                .collect()
        };
        let (tone_gain, carried) = match settings.carrier {
            Carrier::Keyframes(share) => {
                let mut shares: Vec<f32> = frames
                    .iter()
                    .filter(|&&j| counted[j] && tone[j] > 0.0 && shared[j] > 0.0)
                    .map(|&j| tone[j] / shared[j])
                    .collect();
                shares.sort_by(f32::total_cmp);
                let at = (shares.len().saturating_sub(1) as f32 * share) as usize;
                let tone_gain = match shares.get(at) {
                    Some(&s) if tonal => s.min(1.0),
                    _ => 0.0,
                };
                (tone_gain, carried_by(tone_gain))
            }
            Carrier::Partials => {
                let carried = carried_by(0.0);
                let shares: Vec<f32> = (frames.iter())
                    .filter(|&&j| carried[j] > 0.0)
                    .map(|&j| tone[j] / carried[j])
                    .collect();
                let tone_gain = if tonal {
                    median(shares).unwrap_or(0.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (tone_gain, carried)
            }
            Carrier::Own if tonal => (1.0, (0..n).map(|j| tone[j].max(shared[j])).collect()),
            Carrier::Own => (0.0, carried_by(0.0)),
        };
        let under = |part: &[f32]| -> Vec<f32> {
            (0..n)
                .map(|j| {
                    if carried[j] > 0.0 {
                        (part[j] / carried[j]).min(1.0)
                    } else {
                        0.0
                    }
                })
                .collect()
        };
        let peak = carried.iter().copied().fold(0.0_f32, f32::max);
        let partials = partials.map(|(partials, _)| (partials, under(&shared)));
        let own = (settings.carrier == Carrier::Own && tone_gain > 0.0).then(|| under(&tone));
        let amp: Vec<f32> = carried.iter().map(|a| a / peak.max(1e-30)).collect();
        (amp, peak, tone_gain, partials, own)
    };
    if scale <= 0.0 {
        return Err("the note has no overtones to fit levels to".to_owned());
    }

    let mut amp = amp;
    let noise = if settings.noise_bands > 0 {
        let count = settings.noise_bands;
        fit_noise(note, n, &amp, scale, count, settings.noise_follows_amp)
    } else {
        None
    };
    // Noise at its own level louder than its ceiling allows: the tone comes down instead.
    if let Some(fitted) = noise.as_ref().filter(|f| f.excess > 1.0) {
        amp.iter_mut().for_each(|a| *a /= fitted.excess);
    }
    if let (Some(fitted), true) = (&noise, partial_overtones.is_empty()) {
        let tone_power = |j: usize| {
            let blended = blend(&tables, &morph_points, time(j), tables.len());
            0.5 * scale * scale * dot(&blended[..top], &blended[..top])
        };
        raise_unpitched(note, &frames, &mut amp, tone_power, scale, fitted);
    }
    // The noise level: the noise wanted, over the amp if it follows it, within the
    // level's ceiling.
    let noise = noise.map(|fitted| {
        let level: Vec<f32> = (0..n)
            .map(|j| {
                let amp = if fitted.follows_amp {
                    amp[j].max(LEVEL_FLOOR)
                } else {
                    1.0
                };
                (fitted.wanted[j] / amp / fitted.norm).min(1.0)
            })
            .collect();
        (level, fitted.bands, fitted.follows_amp)
    });

    let join = |values: &mut [f32], scaled: bool| {
        if let Some(l) = &looped {
            join_ends(values, l, scaled);
        }
    };
    let mut amp_values: Vec<f32> = amp.iter().map(|a| a.clamp(0.0, 1.0)).collect();
    join(&mut amp_values, true);
    if hold != Hold::Ring {
        amp_values[n - 1] = 0.0;
    }
    let amp_env = level_envelope(&amp_values, time, &anchors, hold, looped, settings.release)?;
    // Tuned, the pitch envelope is shifted by the median pitch's distance from the key
    // over the note's sustain (as the pitch measure takes it), keeping its vibrato and
    // drift around the key.
    let tuned_cents = match (settings.tune && !unpitched, pitch_summary(note)) {
        (true, Some(summary)) => pitch::cents(key_freq(key) as f32, summary.f0),
        _ => 0.0,
    };
    let mut pitch_values: Vec<f32> = pitch.iter().map(|p| p + tuned_cents / 100.0).collect();
    join(&mut pitch_values, false);
    let pitch_points: Vec<(f32, f32)> = (0..n).map(|j| (time(j), pitch_values[j])).collect();
    let kept = thin(&pitch_points, PITCH_TOLERANCE, &anchors);
    let pitch_env = looped_envelope(&pitch_points, &kept, looped, None)?;
    let morph_env = {
        let all: Vec<usize> = (0..morph_points.len()).collect();
        looped_envelope(&morph_points, &all, looped, None)?
    };

    let mut sound = Sound::init();
    let mut keyframes = waves.into_iter();
    *sound.wave_mut(0).expect("Init has one wave") =
        keyframes.next().expect("one keyframe at least").into();
    for wave in keyframes {
        sound
            .push_wave(wave)
            .ok_or("more keyframes than a sound holds")?;
    }
    let noise_env = match noise {
        Some((mut level, bands, follows_amp)) => {
            join(&mut level, true);
            let env = level_envelope(&level, time, &anchors, hold, looped, settings.release)?;
            let points = env.curve().points().len();
            let mut layer = NoiseLayer::new(env, bands).map_err(|e| e.to_string())?;
            layer.follows_amp = follows_amp;
            sound.noise = Some(layer);
            points
        }
        None => 0,
    };
    let envelope_points = [
        amp_env.curve().points().len(),
        pitch_env.curve().points().len(),
        morph_env.curve().points().len(),
        noise_env,
    ];
    sound.amp = amp_env;
    sound.pitch = pitch_env;
    sound.morph = morph_env;
    sound.tone_gain = tone_gain;
    sound.fine_tables = settings.fine_tables;
    // The partials' level, and the keyframes' own, under the amp.
    let under_amp = |mut level: Vec<f32>| {
        join(&mut level, true);
        let points: Vec<(f32, f32)> = (0..n).map(|j| (time(j), level[j])).collect();
        let kept = thin_level(&points, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &anchors);
        looped_envelope(&points, &kept, looped, None)
    };
    if let Some((partials, level)) = partials {
        let level = under_amp(level)?;
        sound.partials = Some(Partials::new(level, partials).map_err(|e| e.to_string())?);
    }
    sound.tone_level = own.map(under_amp).transpose()?;
    sound.check().map_err(|e| e.to_string())?;
    Ok(Fitted {
        noise_bands: sound.noise.as_ref().map_or(0, |n| n.bands().len()),
        sound,
        hold,
        held: looped.map(|l| l.end),
        looped,
        keyframes: keys.iter().map(|&k| time(k)).collect(),
        partials: partial_overtones,
        envelope_points,
        tuned_cents,
        keyframe_error_db,
        partial_error_db,
    })
}

/// Fits an unpitched note, such as a drum's, measured at `key` (its zone's root) into a
/// sound: each of its modes becomes a partial with its own gain, attack and decay
/// ([`fit_mode`]); the partials' level envelope carries what their sum misses of the
/// modes' measured total; and the noise has its own level envelope, so the amp only
/// opens the note and closes it at the recording's end. It plays once, or rings if the
/// settings say it holds (it has no steady part to loop).
fn fit_unpitched(
    note: &Note,
    key: u8,
    (n, frames): (usize, &[usize]),
    settings: &Settings,
    tones: Option<&FittedTones>,
) -> Result<Fitted, String> {
    let fr = note.frame_rate();
    let time = |j: usize| j as f32 / fr;
    let hold = match resolve(note, n, settings.hold) {
        Hold::Loop => Hold::Ring,
        hold => hold,
    };
    let kernel = smear_kernel();
    // Tones play the modes in place of partials.
    let partials = if tones.is_some() {
        0
    } else {
        settings.partials
    };
    let fitted: Vec<(usize, (Partial, Vec<f32>))> =
        partial_overtones(note, frames, partials, settings.stretched)
            .into_iter()
            .filter_map(|k| {
                fit_mode(note, k, key, n, frames, &kernel, settings.beats).map(|m| (k, m))
            })
            .collect();
    let ks: Vec<usize> = fitted.iter().map(|(k, _)| *k).collect();
    let modes: Vec<(Partial, Vec<f32>)> = fitted.into_iter().map(|(_, m)| m).collect();

    // What the partials' sum misses of the modes' measured total, frame by frame. A mode
    // sunk in the noise reads 0, so where the partials would sound it above the rest,
    // their level comes down.
    let measured: Vec<f32> = (0..n)
        .map(|j| {
            ks.iter()
                .map(|&k| note.overtones.amps[j][k].powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .collect();
    let modelled: Vec<f32> = (0..n)
        .map(|j| modes.iter().map(|(_, m)| m[j] * m[j]).sum::<f32>().sqrt())
        .collect();
    let floor = measured.iter().copied().fold(0.0_f32, f32::max) * 10.0_f32.powf(-RANGE_DB / 20.0);
    let end = frames[frames.len() - 1];
    let counted =
        |j: usize| j <= end && measured[j] >= floor && measured[j] > 0.0 && modelled[j] > 0.0;
    let mut last = (0..n)
        .find(|&j| counted(j))
        .map_or(1.0, |j| measured[j] / modelled[j]);
    let correction: Vec<f32> = (0..n)
        .map(|j| {
            if counted(j) {
                last = measured[j] / modelled[j];
            }
            last
        })
        .collect();

    // With `noise_past_partials`, the noise is what the recording has in its noise bands
    // beyond what the partials put there.
    let noise = if settings.noise_bands == 0 {
        None
    } else if let Some(tones) = tones {
        // What the tones leave, read up to 16 kHz, its colour over the note its own.
        let rest = Note {
            noise: tones.noise.clone(),
            noise_freqs: tones.noise_freqs.clone(),
            ..note.clone()
        };
        unpitched_noise(&rest, n, end, settings.noise_bands, true)
    } else if settings.noise_past_partials {
        let partials: Vec<Partial> = modes.iter().map(|(p, _)| *p).collect();
        let leaked = partials_in_noise(note, key, &partials, &correction);
        let rest = Note {
            noise: (note.noise.iter().enumerate())
                .map(|(j, frame)| match leaked.get(j) {
                    Some(leak) => (frame.iter().zip(leak))
                        .map(|(d, l)| (d - l).max(0.0))
                        .collect(),
                    None => frame.clone(),
                })
                .collect(),
            ..note.clone()
        };
        unpitched_noise(
            &rest,
            n,
            end,
            settings.noise_bands,
            settings.noise_band_levels,
        )
    } else {
        unpitched_noise(
            note,
            n,
            end,
            settings.noise_bands,
            settings.noise_band_levels,
        )
    };

    // One scale for the partials and the noise, so neither needs a gain or level above 1.
    let most = |values: &[f32]| values.iter().copied().fold(0.0_f32, f32::max);
    let correction_peak = most(&correction);
    let partials_peak = modes.iter().map(|(p, _)| p.gain).fold(0.0_f32, f32::max) * correction_peak;
    let noise_peak = noise.as_ref().map_or(0.0, |noise| {
        most(&noise.level) * noise.bands.iter().map(|b| b.gain).fold(0.0_f32, f32::max)
    });
    let tones_peak = tones.map_or(0.0, |t| t.tones.iter().map(|t| t.gain).fold(0.0, f32::max));
    let scale = partials_peak.max(noise_peak).max(tones_peak);
    if scale <= 0.0 {
        return Err("the note has no modes or noise to fit".to_owned());
    }

    let mut amp = vec![1.0; n];
    if hold != Hold::Ring {
        amp[n - 1] = 0.0;
    }
    let amp_env = level_envelope(&amp, time, &[], hold, None, settings.release)?;
    let flat = envelope(&[(0.0, 0.0), (time(n - 1), 0.0)], None)?;
    let mut sound = Sound::init();
    *sound.wave_mut(0).expect("Init has one wave") = Harmonics::new(vec![0.0], vec![0.0])
        .map_err(|e| e.to_string())?
        .into();
    sound.tone_gain = 0.0;
    sound.pitch = flat.clone();
    sound.morph = flat;
    if !modes.is_empty() {
        let points: Vec<(f32, f32)> = (0..n)
            .map(|j| (time(j), correction[j] / correction_peak))
            .collect();
        let kept = thin_level(&points, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &[]);
        let level = looped_envelope(&points, &kept, None, None)?;
        let partials = modes
            .into_iter()
            .map(|(p, _)| Partial {
                gain: (p.gain * correction_peak / scale).min(1.0),
                ..p
            })
            .collect();
        sound.partials = Some(Partials::new(level, partials).map_err(|e| e.to_string())?);
    }
    if let Some(tones) = tones {
        sound.tones = Some(tones_of(tones, key, n, scale, time)?);
    }
    let mut noise_points = 0;
    if let Some(noise) = noise {
        let loudest = most(&noise.level);
        let level: Vec<f32> = noise.level.iter().map(|l| l / loudest).collect();
        let env = level_envelope(&level, time, &[], hold, None, settings.release)?;
        noise_points = env.curve().points().len();
        let mut bands = Vec::with_capacity(noise.bands.len());
        for (b, own) in noise.bands.into_iter().zip(noise.band_levels) {
            let level = match own {
                Some(own) => {
                    let points: Vec<(f32, f32)> = (0..n).map(|j| (time(j), own[j])).collect();
                    let kept = thin_level(&points, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &[]);
                    Some(looped_envelope(&points, &kept, None, None)?)
                }
                None => None,
            };
            bands.push(NoiseBand {
                gain: (b.gain * loudest / scale).min(1.0),
                level,
                ..b
            });
        }
        sound.noise = Some(NoiseLayer::new(env, bands).map_err(|e| e.to_string())?);
    }
    let envelope_points = [
        amp_env.curve().points().len(),
        sound.pitch.curve().points().len(),
        sound.morph.curve().points().len(),
        noise_points,
    ];
    sound.amp = amp_env;
    sound.check().map_err(|e| e.to_string())?;
    Ok(Fitted {
        noise_bands: sound.noise.as_ref().map_or(0, |n| n.bands().len()),
        sound,
        hold,
        held: None,
        looped: None,
        keyframes: vec![0.0],
        partials: ks,
        envelope_points,
        tuned_cents: 0.0,
        keyframe_error_db: 0.0,
        partial_error_db: 0.0,
    })
}

/// How closely a group of tones' level is drawn, dB: it reads the beating of a few
/// hundred tones from frame to frame, which no one hears as the group's level, and drawn
/// to [`LEVEL_TOLERANCE_DB`] a cymbal's 20 groups would take thousands of points.
const TONE_LEVEL_TOLERANCE_DB: f32 = 1.0;

/// `fitted`'s tones as a sound's, measured at `key`, over the note's first `n` frames
/// (frame `j` at `time(j)`), their gains over `scale`: each group's level thinned as the
/// partials' is. Each value is kept to as many digits as a listener could tell apart, as
/// a cymbal's hundreds of tones would otherwise fill the file with digits no one hears.
fn tones_of(
    fitted: &FittedTones,
    key: u8,
    n: usize,
    scale: f32,
    time: impl Fn(usize) -> f32,
) -> Result<Tones, String> {
    let root = key_freq(key) as f32;
    let mut groups = Vec::new();
    for g in fitted.groups() {
        let points: Vec<(f32, f32)> = (0..n)
            .map(|j| (time(j), fitted.levels[g][j.min(fitted.levels[g].len() - 1)]))
            .collect();
        let kept = thin_level(&points, TONE_LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &[]);
        let level = looped_envelope(&points, &kept, None, None)?;
        let tones = (fitted.tones.iter().filter(|t| t.group == g))
            .map(|t| Tone {
                ratio: digits(t.hz / root, 6),
                gain: digits((t.gain / scale).min(1.0), 3),
                decay: digits(t.decay, 3),
            })
            .collect();
        groups.push(ToneGroup { level, tones });
    }
    Tones::new(groups).map_err(|e| e.to_string())
}

/// `value` to `count` significant digits.
fn digits(value: f32, count: i32) -> f32 {
    if value == 0.0 {
        return 0.0;
    }
    let scale = 10.0_f64.powi(count - 1 - f64::from(value.abs()).log10().floor() as i32);
    ((f64::from(value) * scale).round() / scale) as f32
}

/// A partial's two sines `t` seconds after its note starts, as the engine plays them,
/// against its gain: its own level, rising over its attack, then falling 60 dB in its
/// decay, and past its knee, 60 dB in its second decay; and its beat, rising with it and
/// then falling 60 dB in the beat's decay, as a phasor at the beat's angle ahead of it
/// (0 without a beat).
fn partial_parts(p: &Partial) -> impl Fn(f32) -> (f32, f32, f32) + Copy {
    let ln_1000 = 1000.0_f32.ln();
    let (attack, rate) = (p.attack, ln_1000 / p.decay);
    let knee = p
        .knee
        .map_or(f32::INFINITY, |k| k * std::f32::consts::LN_10 / 20.0);
    let t_knee = attack + knee / rate;
    let rate2 = p.decay2.map_or(0.0, |d| ln_1000 / d);
    let beat = p
        .beat
        .map(|b| (b.depth, ln_1000 / b.decay, b.hz, b.phase / 360.0));
    move |t: f32| {
        let own = if t < attack {
            t / attack
        } else if t > t_knee {
            (-(knee + rate2 * (t - t_knee))).exp()
        } else {
            (-rate * (t - attack)).exp()
        };
        let Some((depth, rate_b, hz, phase)) = beat else {
            return (own, 0.0, 0.0);
        };
        let rise = if t < attack { t / attack } else { 1.0 };
        let level = depth * rise * (-(rate_b * (t - attack).max(0.0))).exp();
        let angle = std::f32::consts::TAU * (phase + hz * t).fract();
        (own, level * angle.cos(), level * angle.sin())
    }
}

/// A partial's level from 0 to 1 at `t` seconds after its note starts, as the engine
/// plays it ([`partial_parts`]): its own sine and its beat's together.
fn partial_shape(p: &Partial) -> impl Fn(f32) -> f32 + Copy {
    let parts = partial_parts(p);
    move |t: f32| {
        let (own, re, im) = parts(t);
        (own + re).hypot(im)
    }
}

/// What `partials` (in the recording's units, scaled by `correction` per frame) put
/// into `note`'s noise bands, per frame: a sine that starts and decays is no single
/// line, so some of it falls between the modes, where the noise is measured.
fn partials_in_noise(
    note: &Note,
    key: u8,
    partials: &[Partial],
    correction: &[f32],
) -> Vec<Vec<f32>> {
    let sr = f64::from(note.sample_rate);
    let mut signal = vec![0.0_f32; correction.len() * note.hop];
    for p in partials {
        let parts = partial_parts(p);
        let step = TAU * f64::from(p.ratio) * key_freq(key) / sr;
        for (i, s) in signal.iter_mut().enumerate() {
            let (own, re, im) = parts((i as f64 / sr) as f32);
            let (sin, cos) = (step * i as f64).sin_cos();
            let sines = (own + re) * sin as f32 + im * cos as f32;
            *s += p.gain * correction[i / note.hop] * sines;
        }
    }
    note.measure_render(&signal).noise
}

/// A model's envelope is compared with a mode's measured level through the window the
/// analysis measures modes through ([`MODE_WINDOW`]), sampled this often, seconds.
const SMEAR_STEP: f32 = 0.001;
/// Attacks tried for a mode, seconds.
const MODE_ATTACKS: [f32; 10] = [0.0, 0.005, 0.01, 0.02, 0.03, 0.05, 0.075, 0.1, 0.15, 0.2];
/// A mode heard (clear of the noise) in fewer frames than this is too brief to fit.
const MIN_MODE_FRAMES: usize = 3;

/// The analysis window's weights every [`SMEAR_STEP`], summing to 1: a mode's measured
/// amplitude at a frame is its envelope's mean under the window centred there.
fn smear_kernel() -> Vec<f32> {
    let window = blackman_harris((MODE_WINDOW / SMEAR_STEP).round() as usize + 1);
    let sum: f32 = window.iter().sum();
    window.iter().map(|w| w / sum).collect()
}

/// `envelope` (of seconds from the strike, silent before it) as measured through
/// `kernel` centred at `t`.
fn smeared(kernel: &[f32], t: f32, envelope: impl Fn(f32) -> f32) -> f32 {
    let half = (kernel.len() / 2) as f32;
    kernel
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let s = t + (i as f32 - half) * SMEAR_STEP;
            if s < 0.0 { 0.0 } else { w * envelope(s) }
        })
        .sum()
}

/// Mode `k` of an unpitched note as a partial of the note's first `n` frames: its ratio
/// to `key`'s frequency, and the gain (in the recording's units, so possibly above 1),
/// attack and decay whose envelope, measured as the analysis measures (through
/// [`smear_kernel`]), comes closest in dB to the mode's measured level over `frames`
/// within [`RANGE_DB`] of its peak. The decay is the slope after the attack and half a
/// window, where the window no longer reaches the attack, or the two slopes either side
/// of a knee ([`fall_fit`]) where a second stage comes closer by [`KNEE_BETTER_DB`]; the
/// attack is the one of [`MODE_ATTACKS`] that fits best. A mode that sinks into the noise
/// while the note sounds decays at least as fast as from its peak to where it was last
/// heard. With `beats`, the best of those may also beat ([`fit_beat`]), where that comes
/// closer by [`KNEE_BETTER_DB`] too. Also the partial's level as measured, per frame.
/// `None` for a mode heard in fewer than [`MIN_MODE_FRAMES`].
fn fit_mode(
    note: &Note,
    k: usize,
    key: u8,
    n: usize,
    frames: &[usize],
    kernel: &[f32],
    beats: bool,
) -> Option<(Partial, Vec<f32>)> {
    let fr = note.frame_rate();
    let time = |j: usize| j as f32 / fr;
    let amps: Vec<f32> = (0..n).map(|j| note.overtones.amps[j][k]).collect();
    let (mut sum, mut weight) = (0.0_f64, 0.0_f64);
    for &j in frames {
        let w = f64::from(amps[j]).powi(2);
        sum += w * f64::from(note.overtones.freqs[j][k]);
        weight += w;
    }
    let ratio = if weight > 0.0 {
        (sum / weight / key_freq(key)) as f32
    } else {
        (k + 1) as f32
    };
    let peak = frames.iter().map(|&j| amps[j]).fold(0.0_f32, f32::max);
    let floor = peak * 10.0_f32.powf(-RANGE_DB / 20.0);
    let valid: Vec<usize> = frames
        .iter()
        .copied()
        .filter(|&j| amps[j] >= floor && amps[j] > 0.0)
        .collect();
    if valid.len() < MIN_MODE_FRAMES {
        return None;
    }
    let peak_frame = valid
        .iter()
        .copied()
        .max_by(|&a, &b| amps[a].total_cmp(&amps[b]))
        .unwrap_or(0);
    let last = valid[valid.len() - 1];
    let sinks = frames.iter().any(|&j| j > last && amps[j] == 0.0);
    let fastest = if sinks && last > peak_frame {
        let fall = 20.0 * (amps[peak_frame] / amps[last]).log10();
        (time(last) - time(peak_frame)) * 60.0 / fall.max(1e-3)
    } else {
        LONGEST_DECAY
    };
    let db = |a: f32| 20.0 * a.max(1e-30).log10();
    // A decay from a slope in dB a second.
    let decay_of = |slope: f32| {
        if slope < 0.0 {
            (60.0 / -slope).min(LONGEST_DECAY).min(fastest)
        } else {
            LONGEST_DECAY.min(fastest)
        }
    };
    let mut best = (
        f32::INFINITY,
        partial_with(ratio, 0.0, LONGEST_DECAY, None),
        peak,
    );
    // Each candidate's mean error in dB as measured, and its gain.
    let error_of = |candidate: &Partial| -> Option<(f32, f32)> {
        let shape = partial_shape(candidate);
        let pairs: Vec<(f32, f32)> = valid
            .iter()
            .map(|&j| (db(amps[j]), db(smeared(kernel, time(j), shape))))
            .collect();
        let offset = median(pairs.iter().map(|(a, s)| a - s).collect())?;
        let error = pairs
            .iter()
            .map(|(a, s)| (a - s - offset).abs())
            .sum::<f32>()
            / pairs.len() as f32;
        Some((error, 10.0_f32.powf(offset / 20.0)))
    };
    let mut best_tail = Vec::new();
    // The chosen fit's own error, without the penalty two stages pay to be kept.
    let mut best_error = f32::INFINITY;
    for attack in MODE_ATTACKS {
        let settled = attack + 0.5 * MODE_WINDOW;
        let after = |from: &dyn Fn(usize) -> bool| -> Vec<(f32, f32)> {
            valid
                .iter()
                .copied()
                .filter(|&j| from(j))
                .map(|j| (time(j), db(amps[j])))
                .collect()
        };
        let mut tail = after(&|j| time(j) >= settled);
        if tail.len() < 3 {
            tail = after(&|j| j >= peak_frame);
        }
        let one = partial_with(
            ratio,
            attack,
            decay_of(line(&tail).map_or(0.0, |l| l.1)),
            None,
        );
        // Two stages must come closer by KNEE_BETTER_DB to be kept.
        let two = fall_fit(&tail, attack).and_then(|f| {
            let (t_knee, slope2) = f.second.filter(|s| s.0 > attack)?;
            let decay = decay_of(f.slope);
            let second = (60.0 / decay * (t_knee - attack), decay_of(slope2));
            Some(partial_with(ratio, attack, decay, Some(second)))
        });
        for (candidate, penalty) in [(Some(one), 0.0), (two, KNEE_BETTER_DB)] {
            let Some((error, gain)) = candidate.as_ref().and_then(error_of) else {
                continue;
            };
            if error + penalty < best.0 {
                best = (error + penalty, candidate.expect("fitted"), gain);
                best_error = error;
                best_tail.clone_from(&tail);
            }
        }
    }
    let attack = best.1.attack;
    if beats
        && let Some((intercept, slope)) = line(&best_tail)
        && let Some((_, first, beat, _)) = fit_beat(
            &best_tail,
            attack,
            intercept + slope * attack,
            slope,
            f32::INFINITY,
        )
    {
        let beating = Partial {
            beat: Some(beat_of(&beat, decay_of(beat.slope))),
            ..partial_with(ratio, attack, decay_of(first), None)
        };
        if let Some((error, gain)) = error_of(&beating)
            && error + KNEE_BETTER_DB < best_error
        {
            best = (error, beating, gain);
        }
    }
    let (_, partial, gain) = best;
    let shape = partial_shape(&partial);
    let model = (0..n)
        .map(|j| gain * smeared(kernel, time(j), shape))
        .collect();
    Some((Partial { gain, ..partial }, model))
}

/// A partial at `ratio` of gain 1 with `attack` and `decay`, and a second stage's knee
/// and decay if `second` gives them.
fn partial_with(ratio: f32, attack: f32, decay: f32, second: Option<(f32, f32)>) -> Partial {
    Partial {
        ratio,
        gain: 1.0,
        attack,
        decay,
        knee: second.map(|s| s.0),
        decay2: second.map(|s| s.1),
        beat: None,
    }
}

/// Past the recording's background, an unpitched note's noise falls on at its slope over
/// this long before, seconds.
const DECAY_ON: f32 = 0.2;

/// The noise of an unpitched note's first `n` frames: `count` bands fitted to its
/// spectrum over the sustain, their gains in the recording's units, and its level per
/// frame against that spectrum. The level follows the noise's power, each band's
/// density weighted by its width, as the note's level does. The noise is measured
/// through the analysis window ([`MODE_WINDOW`]), which spreads a strike's noise over
/// half a window either side; the level is the one that, measured so, gives the
/// measured noise ([`unsmear_power`]). After frame `end`, the last over the recording's
/// background ([`Note::floor_db`]), the level falls on as it fell over the
/// [`DECAY_ON`] before, rather than playing the room.
fn unpitched_noise(
    note: &Note,
    n: usize,
    end: usize,
    count: usize,
    band_levels: bool,
) -> Option<UnpitchedNoise> {
    let profile = note.noise_profile(0.0);
    if !profile.mean.iter().any(|&d| d > 0.0) {
        return None;
    }
    let sr = note.sample_rate;
    let recorded = octave_bands(&profile.mean, &note.noise_freqs).map(|d| d.map(db_power));
    let (_, fit) = fewest_bands(count, |count| {
        [false, true]
            .map(|by_octave| {
                let (freqs, densities) = (&note.noise_freqs, &profile.mean);
                let fit = fit_bands_within(
                    freqs,
                    densities,
                    sr,
                    count,
                    &FILTER_MODES,
                    f32::INFINITY,
                    by_octave,
                );
                let model: Vec<f32> = (freqs.iter())
                    .map(|&f| fit.bands.iter().map(|b| b.density(f, sr)).sum::<f32>())
                    .collect();
                let played = octave_bands(&model, freqs).map(|d| d.map(db_power));
                let compared = noise_bands_compared(&recorded, &played, 0.0, 0.0);
                (mean(compared.iter().map(|&(_, a, b)| (b - a).abs())), fit)
            })
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("two fits")
    });
    // Third-octave bands: each as wide as a fixed share of its centre.
    let power_of = |densities: &[f32]| -> f32 {
        densities
            .iter()
            .zip(&note.noise_freqs)
            .map(|(d, f)| d * f)
            .sum()
    };
    let mean = power_of(&profile.mean);
    let measured: Vec<f32> = note.noise[..n].iter().map(|d| power_of(d) / mean).collect();
    let power = unsmear_power(&measured, note.frame_rate());
    let mut level: Vec<f32> = power.iter().map(|p| p.sqrt()).collect();
    let fr = note.frame_rate();
    let before: Vec<(f32, f32)> = (end.saturating_sub((DECAY_ON * fr) as usize)..=end)
        .filter(|&j| level[j] > 0.0)
        .map(|j| (j as f32 / fr, 20.0 * level[j].log10()))
        .collect();
    // dB per second; a level that doesn't fall over them stops.
    let slope = line(&before)
        .filter(|&(_, s)| s < 0.0)
        .map_or(f32::NEG_INFINITY, |(_, s)| s);
    for j in end + 1..n {
        level[j] = level[end] * 10.0_f32.powf(slope * (j - end) as f32 / fr / 20.0);
    }
    if !level.iter().any(|&l| l > 0.0) {
        return None;
    }
    // Each band's own level: how its share of the noise changes from frame to frame
    // against the whole's, its loudest at 1, held from the recording's end on.
    let levels = (fit.bands.iter())
        .map(|b| {
            if !band_levels {
                return None;
            }
            let weighed = |d: &[f32]| -> f32 {
                (d.iter().zip(&note.noise_freqs))
                    .map(|(d, &f)| d * b.density(f, sr))
                    .sum()
            };
            let whole = weighed(&profile.mean);
            let mut last = 1.0;
            let mut own: Vec<f32> = (0..n)
                .map(|j| {
                    if j <= end && measured[j] > 0.0 && whole > 0.0 {
                        last = (weighed(&note.noise[j]) / whole / measured[j]).sqrt();
                    }
                    last
                })
                .collect();
            // Its loudest where the noise is heard, within 40 dB of its peak.
            let peak = level.iter().copied().fold(0.0_f32, f32::max);
            let loudest = (0..n)
                .filter(|&j| level[j] >= 0.01 * peak)
                .map(|j| own[j])
                .fold(0.0_f32, f32::max);
            if loudest <= 0.0 {
                return None;
            }
            own.iter_mut().for_each(|l| *l = (*l / loudest).min(1.0));
            Some((loudest, own))
        })
        .collect::<Vec<_>>();
    let bands = (fit.bands.iter().zip(&levels))
        .map(|(b, l)| band(b.filter, b.gain * l.as_ref().map_or(1.0, |l| l.0)))
        .collect();
    Some(UnpitchedNoise {
        level,
        bands,
        band_levels: levels.into_iter().map(|l| l.map(|l| l.1)).collect(),
    })
}

/// An unpitched note's noise ([`unpitched_noise`]): its level per frame, its bands with
/// their gains in the recording's units, and each band's own level per frame, if it has
/// one.
struct UnpitchedNoise {
    level: Vec<f32>,
    bands: Vec<NoiseBand>,
    band_levels: Vec<Option<Vec<f32>>>,
}

/// Rounds of [`unsmear_power`].
const UNSMEAR_ROUNDS: usize = 30;

/// The power per frame (at `frame_rate`, from the strike, silent before it) that,
/// measured through the analysis window ([`MODE_WINDOW`], weighting power by its
/// square), gives `measured`: Richardson–Lucy deconvolution, which keeps it positive.
fn unsmear_power(measured: &[f32], frame_rate: f32) -> Vec<f32> {
    let taps = (MODE_WINDOW * frame_rate).round() as usize | 1;
    let window: Vec<f32> = blackman_harris(taps).iter().map(|w| w * w).collect();
    let half = taps / 2;
    let n = measured.len();
    // The window centred on frame j, over the frames from the strike on.
    let smear = |values: &[f32], j: usize| -> f32 {
        let (mut sum, mut weight) = (0.0, 0.0);
        for (i, &w) in window.iter().enumerate() {
            weight += w;
            if let Some(at) = (j + i).checked_sub(half).filter(|&at| at < n) {
                sum += w * values[at];
            }
        }
        sum / weight
    };
    let mut estimate = measured.to_vec();
    for _ in 0..UNSMEAR_ROUNDS {
        let ratio: Vec<f32> = (0..n)
            .map(|j| {
                let blurred = smear(&estimate, j);
                if blurred > 0.0 {
                    measured[j] / blurred
                } else {
                    0.0
                }
            })
            .collect();
        estimate = (0..n).map(|j| estimate[j] * smear(&ratio, j)).collect();
    }
    estimate
}

/// The note's level per frame in dB, smoothed over [`LEVEL_SMOOTH`] frames, for its
/// first `n` frames.
fn smoothed_levels(note: &Note, n: usize) -> Vec<f32> {
    let half = LEVEL_SMOOTH / 2;
    (0..n)
        .map(|j| {
            let span = &note.levels_db[j.saturating_sub(half)..(j + half + 1).min(n)];
            span.iter().sum::<f32>() / span.len() as f32
        })
        .collect()
}

/// The steady part of the note's first `n` frames: from the first to the last frame
/// within [`STEADY_DB`] of its peak, smoothed.
fn steady(levels: &[f32]) -> (usize, usize) {
    let peak = levels.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let within = |j: &usize| levels[*j] >= peak - STEADY_DB;
    let first = (0..levels.len()).find(within).unwrap_or(0);
    let last = (0..levels.len()).rev().find(within).unwrap_or(first);
    (first, last)
}

/// How the note holds, when `hold` leaves it to the recording ([`Hold::Auto`]).
fn resolve(note: &Note, n: usize, hold: Hold) -> Hold {
    if hold != Hold::Auto {
        return hold;
    }
    if matches!(note.tracking, Tracking::Modes(_)) {
        return Hold::Once;
    }
    let fr = note.frame_rate();
    let levels = smoothed_levels(note, n);
    let (first, last) = steady(&levels);
    if ((last - first) as f32) < MIN_LOOP_SECONDS * fr {
        return Hold::Ring;
    }
    let slope = slope_per_frame(&levels[first..=last]) * fr;
    let fall = (last..n).find(|&j| levels[j] < levels[last] - RING_FALL_DB);
    let slow_fall = fall.is_some_and(|j| (j - last) as f32 > RING_FALL_SECONDS * fr);
    if slope < -DECAY_DB_PER_S || slow_fall {
        Hold::Ring
    } else {
        Hold::Loop
    }
}

/// The least-squares slope of `values` against their index.
fn slope_per_frame(values: &[f32]) -> f32 {
    let n = values.len() as f32;
    if n < 2.0 {
        return 0.0;
    }
    let mean_x = 0.5 * (n - 1.0);
    let mean_y = values.iter().sum::<f32>() / n;
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for (i, &y) in values.iter().enumerate() {
        let dx = i as f32 - mean_x;
        sxx += dx * dx;
        sxy += dx * (y - mean_y);
    }
    sxy / sxx
}

/// A sustain loop over the steady part of the note's first `n` frames, ending where the
/// steady part does (the player let go there): over as many whole vibrato cycles as fit
/// ([`MAX_LOOP_SECONDS`]), or [`PLAIN_LOOP_SECONDS`] without vibrato, leaving room
/// before it in the steady part for its crossfade ([`LOOP_FADE`]). Its ends are moved by
/// up to a cycle (or 10 frames) and a frame either way to where the pitch, its slope,
/// the level and the spectrum join up best. `pitch` is the pitch envelope's value per
/// frame, semitones. `None` if the steady part is too short.
pub fn find_loop(note: &Note, n: usize, pitch: &[f32]) -> Option<Loop> {
    let fr = note.frame_rate();
    let levels = smoothed_levels(note, n);
    let (first, last) = steady(&levels);
    let last = last.min(n.saturating_sub(2));
    let first = first.max(1);
    if last <= first {
        return None;
    }
    let span = (last - first) as f32;
    let room = span / (1.0 + LOOP_FADE);
    let cents: Vec<f32> = pitch[first..=last].iter().map(|p| 100.0 * p).collect();
    let period = pitch::vibrato(&cents, fr).map(|v| fr / v.rate_hz);
    let length = match period {
        Some(p) if span >= p => ((MAX_LOOP_SECONDS * fr).min(room) / p).floor().max(1.0) * p,
        _ => (PLAIN_LOOP_SECONDS * fr).min(room),
    };
    if length < MIN_LOOP_SECONDS * fr {
        return None;
    }
    let reach = period.map_or(10, |p| p.round() as usize).max(1);
    let slope = |j: usize| 100.0 * (pitch[j + 1] - pitch[j - 1]);
    let mut best: Option<(f32, usize, usize)> = None;
    for b in last.saturating_sub(reach).max(first + 1)..=last {
        let target = b as f32 - length;
        for a in [
            target.floor() - 1.0,
            target.floor(),
            target.ceil(),
            target.ceil() + 1.0,
        ] {
            if a < first as f32 || a >= b as f32 {
                continue;
            }
            let a = a as usize;
            if !note.voiced(a) || !note.voiced(b) {
                continue;
            }
            let cost = (100.0 * (pitch[a] - pitch[b])).abs() / JOIN_CENTS
                + (slope(a) - slope(b)).abs() / JOIN_SLOPE_CENTS
                + (levels[a] - levels[b]).abs() / JOIN_DB
                + step_db(note, a, b) / JOIN_STEP_DB
                + (last - b) as f32 / fr / JOIN_EARLY_SECONDS;
            if best.is_none_or(|(c, _, _)| cost < c) {
                best = Some((cost, a, b));
            }
        }
    }
    let (_, a, b) = best?;
    Some(Loop {
        start_frame: a,
        end_frame: b,
        start: a as f32 / fr,
        end: b as f32 / fr,
        cycles: period.map(|p| (b - a) as f32 / p),
        fade_frames: (period.unwrap_or(PLAIN_FADE_SECONDS * fr) as usize)
            .min(((b - a) as f32 * LOOP_FADE) as usize)
            .min(a - first),
        step_cents: 100.0 * (pitch[a] - pitch[b]),
    })
}

/// Joins up an envelope's values at the loop's ends: over the loop's last fade frames,
/// they are ramped to the value they have at the loop's start, where they continue,
/// keeping their own rise and fall. A level (`scaled`) is scaled by a ramp in dB; the
/// pitch (in semitones) is shifted by a smooth step, and its slope brought to the
/// start's over the last few frames, so a vibrato's cycle runs on across the wrap. A fade
/// into the values one loop earlier replaced the recording's last vibrato cycle with an
/// average of two, which flattened an irregular vibrato and put the level out of step
/// with the recording by several dB.
fn join_ends(values: &mut [f32], l: &Loop, scaled: bool) {
    let (a, b) = (l.start_frame, l.end_frame);
    let width = l.fade_frames.max(1);
    let scaled = scaled && values[a] > 0.0 && values[b] > 0.0;
    let (ratio, offset) = (values[a] / values[b], values[a] - values[b]);
    // Each end's slope over a frame either side, as `find_loop` matched them: a single
    // frame's step is as much tracking jitter as slope.
    let slope = 0.5 * ((values[a + 1] - values[a - 1]) - (values[b + 1] - values[b - 1]));
    // The slope is turned over the last few frames only: over the whole fade, the turn
    // bends the last cycle by up to 0.15 of the slopes' difference per frame of fade
    // (the violin's ff Bb5, over 32 frames, by 9 cents).
    let turn = width.min(JOIN_TURN_FRAMES);
    for k in 1..=width {
        let (j, t) = (b - width + k, k as f32 / width as f32);
        if scaled {
            values[j] *= ratio.powf(t);
        } else {
            let s = (k + turn).saturating_sub(width) as f32 / turn as f32;
            values[j] += offset * t * t * (3.0 - 2.0 * t) + slope * turn as f32 * s * s * (s - 1.0);
        }
    }
}

/// The overtones (as indices, 0 the fundamental) that become partials: for a stretched
/// or inharmonic note ([`PARTIAL_CENTS`], or any pitched note if `stretched`), its `most`
/// strongest over `frames`, each
/// counted where the overtone measure counts it, within [`RANGE_DB`] of the frame's
/// strongest, if it is counted for [`PARTIAL_SECONDS`]; every mode of an unpitched note,
/// up to `most`, strongest first over `frames` within [`RANGE_DB`] of the strongest. The
/// keyframes play every overtone at its harmonic place, so a stretched string's they play
/// are out of tune. Until T7.5 an overtone more than 40 dB under the strongest on average
/// was left to them: the Steinway's pp C6 left them its 10 weak overtones, within the
/// range as the note dies away, five of which played 25–30 dB quiet, and missed its
/// overtones by 9.4 dB (3.1 dB with them as partials).
fn partial_overtones(note: &Note, frames: &[usize], most: usize, stretched: bool) -> Vec<usize> {
    let most = most.min(MAX_PARTIALS);
    if most == 0 || !(stretched || note.inharmonic(PARTIAL_CENTS)) {
        return Vec::new();
    }
    let pitched = matches!(note.tracking, Tracking::Harmonic { .. });
    let mut energy = vec![0.0_f32; note.overtones.count()];
    let mut heard = vec![0_usize; note.overtones.count()];
    for &j in frames {
        let amps = &note.overtones.amps[j];
        let strongest = amps.iter().copied().fold(0.0_f32, f32::max);
        let keep = if pitched {
            strongest * 10.0_f32.powf(-RANGE_DB / 20.0)
        } else {
            0.0
        };
        for ((e, h), &a) in energy.iter_mut().zip(&mut heard).zip(amps) {
            if a >= keep && a > 0.0 {
                *e += a * a;
                *h += 1;
            }
        }
    }
    let strongest = energy.iter().copied().fold(0.0_f32, f32::max);
    let long_enough = (PARTIAL_SECONDS * note.frame_rate()).ceil() as usize;
    let mut order: Vec<usize> = (0..energy.len())
        .filter(|&k| {
            energy[k] > 0.0
                && if pitched {
                    heard[k] >= long_enough
                } else {
                    energy[k] >= strongest * 10.0_f32.powf(-RANGE_DB / 10.0)
                }
        })
        .collect();
    order.sort_by(|&a, &b| energy[b].total_cmp(&energy[a]));
    order.truncate(most);
    order.sort_unstable();
    order
}

/// The partials of the overtones `ks`, the partials' level per frame for the first `n`
/// frames, against the overtones' overall level `total`, and the mean difference between
/// each partial's shape and its overtone over the frames counted, dB, with the shared
/// level exact: what the partials' attacks and decays reach. `None` if there are none.
///
/// Each overtone is modelled, in dB, as a level all the partials share plus its own
/// gain, an attack and a straight decay, or two straight decays meeting at a knee where
/// those come closer ([`fall_fit`]): the level plays the shared level, and each partial
/// its gain, attack and decays. The shared level and the partials are fitted in turn,
/// each by least squares in dB over the frames where the overtone measure counts that
/// overtone (MVP design §5.3), starting from the overall level. A partial can only
/// decay, so the steepest rise among them goes into the shared level. The partials'
/// gains are then scaled so the loudest is 1; the level may then come out above 1,
/// where the loudest has died away against the slowest, for the amp to carry. Each
/// partial plays at its place in the note's fitted stretch, k·√(1 + B·k²) times the
/// pitch envelope: an overtone's own measured frequency, averaged over the note, put a
/// string's pitch up to 9 cents off.
fn fit_partials(
    note: &Note,
    frames: &[usize],
    total: &[f32],
    ks: &[usize],
    n: usize,
    beats: bool,
) -> Option<(Vec<Partial>, Vec<f32>, f32)> {
    let Tracking::Harmonic { stretch } = note.tracking else {
        return None;
    };
    if ks.is_empty() {
        return None;
    }
    let fr = note.frame_rate();
    let db = |a: f32| 20.0 * a.max(1e-12).log10();
    let counted: Vec<Vec<usize>> = ks
        .iter()
        .map(|&k| {
            frames
                .iter()
                .copied()
                .filter(|&j| {
                    let amps = &note.overtones.amps[j];
                    let strongest = amps.iter().copied().fold(0.0_f32, f32::max);
                    amps[k] > 0.0 && amps[k] >= strongest * 10.0_f32.powf(-RANGE_DB / 20.0)
                })
                .collect()
        })
        .collect();
    // Where the note is first heard at all, over the floor the level measure counts from,
    // and where its pitch is first read: a low string's hammer sounds for up to 0.9 s
    // before its pitch is (the Steinway's ff B♭0).
    let pitched = frames[0];
    let floor = note.floor_db();
    let heard = (0..pitched)
        .find(|&j| note.levels_db[j] >= floor)
        .unwrap_or(pitched);
    let mut shared: Vec<f32> = total[..n].iter().map(|&t| db(t)).collect();
    let mut fits = Vec::new();
    for round in 0..PARTIAL_ROUNDS {
        fits = ks
            .iter()
            .zip(&counted)
            .map(|(&k, counted)| fit_decay(note, k, counted, &shared, (pitched, heard)))
            .collect::<Vec<Decay>>();
        // The steepest rise against the shared level moves into it for the whole note
        // (below), so no stage may rise faster than any partial's one straight line: a
        // short first stage rising 8 dB/s gave the guitar's ff E2 79 dB of level range,
        // 28 dB short of its level at amp 1. A partial whose first stage would keeps one
        // decay; a second stage, an aftersound dying away slower than the rest, rises no
        // faster than that line.
        let rise = fits.iter().map(|f| f.one.1).fold(0.0_f32, f32::max);
        for fit in &mut fits {
            if fit.second.is_some() && fit.slope > rise {
                *fit = Decay {
                    gain_db: fit.one.0,
                    slope: fit.one.1,
                    second: None,
                    ..*fit
                };
            }
            if let Some((_, slope2)) = &mut fit.second {
                *slope2 = slope2.min(rise);
            }
        }
        // In the last rounds, with beats, a partial beats with a second sine where that
        // comes closer over the frames the measures judge, neither sine rising faster than
        // the steepest line; the shared level then follows the beats too.
        if beats && round + BEAT_ROUNDS >= PARTIAL_ROUNDS {
            for ((&k, counted), fit) in ks.iter().zip(&counted).zip(&mut fits) {
                let points: Vec<(f32, f32)> = counted
                    .iter()
                    .map(|&j| (j as f32 / fr, db(note.overtones.amps[j][k]) - shared[j]))
                    .filter(|&(t, _)| t >= fit.attack && t < MEASURE_SECONDS)
                    .collect();
                let Some((intercept, slope)) = line(&points) else {
                    continue;
                };
                let level = intercept + slope * fit.attack;
                let Some((gain_db, first, beat, error)) =
                    fit_beat(&points, fit.attack, level, slope, rise)
                else {
                    continue;
                };
                let without = mean(points.iter().map(|&(t, v)| (v - fit.at(t)).abs()));
                if error + KNEE_BETTER_DB < without {
                    *fit = Decay {
                        gain_db,
                        slope: first,
                        second: None,
                        beat: Some(beat),
                        ..*fit
                    };
                }
            }
        }
        let (mut sum, mut count) = (vec![0.0_f32; n], vec![0_u32; n]);
        for ((&k, counted), fit) in ks.iter().zip(&counted).zip(&fits) {
            for &j in counted.iter().filter(|&&j| j as f32 / fr >= fit.attack) {
                sum[j] += db(note.overtones.amps[j][k]) - fit.at(j as f32 / fr);
                count[j] += 1;
            }
        }
        for j in 0..n {
            if count[j] > 0 {
                shared[j] = sum[j] / count[j] as f32;
            }
        }
    }
    // Their mean in dB follows each overtone; their power, which the level measure hears,
    // follows the loudest. Each frame's shared level is moved so the partials' power is
    // the overtones' they play.
    for j in (0..n).filter(|&j| count_any(&counted, j)) {
        let t = j as f32 / fr;
        let (mut played, mut recorded) = (0.0_f32, 0.0_f32);
        for (&k, fit) in ks.iter().zip(&fits) {
            played += 10.0_f32.powf((shared[j] + fit.at(t)) / 10.0);
            recorded += note.overtones.amps[j][k].powi(2);
        }
        if played > 0.0 && recorded > 0.0 {
            shared[j] += 10.0 * (recorded / played).log10();
        }
    }
    let shape_error_db = crate::measure::mean(ks.iter().zip(&counted).zip(&fits).flat_map(
        |((&k, counted), fit)| {
            let shared = &shared;
            counted.iter().map(move |&j| {
                (db(note.overtones.amps[j][k]) - shared[j] - fit.at(j as f32 / fr)).abs()
            })
        },
    ));
    // Rising against the shared level would need a partial to grow: the steepest rise
    // moves into the shared level instead. No second stage or beat rises faster (above).
    let steepest = |f: &Decay| f.beat.map_or(f.slope, |b| f.slope.max(b.slope));
    let rise = fits.iter().map(steepest).fold(0.0_f32, f32::max);
    for fit in &mut fits {
        fit.gain_db -= rise * fit.attack;
        fit.slope -= rise;
        if let Some((_, slope2)) = &mut fit.second {
            *slope2 -= rise;
        }
        if let Some(beat) = &mut fit.beat {
            beat.slope -= rise;
        }
    }
    let mut last = None;
    let first = (0..n).find(|&j| count_any(&counted, j)).unwrap_or(0);
    let mut level: Vec<f32> = (0..n)
        .map(|j| {
            if count_any(&counted, j) && total[j] > 0.0 {
                last = Some(10.0_f32.powf((shared[j] + rise * j as f32 / fr) / 20.0) / total[j]);
            }
            last.unwrap_or_else(|| {
                10.0_f32.powf((shared[first] + rise * first as f32 / fr) / 20.0)
                    / total[first].max(1e-12)
            })
        })
        .collect();
    let decay_of = |slope: f32| {
        if slope < 0.0 {
            (60.0 / -slope).min(LONGEST_DECAY)
        } else {
            LONGEST_DECAY
        }
    };
    let mut partials: Vec<Partial> = ks
        .iter()
        .zip(&fits)
        .map(|(&k, fit)| {
            let decay = decay_of(fit.slope);
            // The knee in dB as the engine falls to it: at the first decay, by the knee's time.
            let second = (fit.second.filter(|s| s.0 > fit.attack))
                .map(|(t_knee, slope2)| (60.0 / decay * (t_knee - fit.attack), decay_of(slope2)));
            Partial {
                gain: 10.0_f32.powf(fit.gain_db / 20.0),
                beat: fit.beat.map(|b| beat_of(&b, decay_of(b.slope))),
                ..partial_with(
                    overtone_freq(k + 1, 1.0, stretch),
                    fit.attack,
                    decay,
                    second,
                )
            }
        })
        .collect();
    let loudest = partials.iter().map(|p| p.gain).fold(0.0_f32, f32::max);
    if loudest > 0.0 {
        partials.iter_mut().for_each(|p| p.gain /= loudest);
        level.iter_mut().for_each(|l| *l *= loudest);
    }
    Some((partials, level, shape_error_db))
}

/// Whether any partial is counted at frame `j`.
fn count_any(counted: &[Vec<usize>], j: usize) -> bool {
    counted.iter().any(|c| c.binary_search(&j).is_ok())
}

/// Rounds of fitting the partials' shared level and each partial against it.
const PARTIAL_ROUNDS: usize = 8;
/// The last of those rounds in which, with beats, a partial may beat ([`fit_beat`]).
const BEAT_ROUNDS: usize = 3;
/// A partial's attack is looked for in this long after the note's start, seconds.
const ATTACK_WINDOW: f32 = 0.2;

/// A partial's level against the partials' shared level, in dB: from silence up to
/// `gain_db` over `attack` seconds, then a straight line falling `slope` dB a second (or
/// rising, before [`fit_partials`] moves the rise into the shared level), and with a
/// second stage, from the knee's time on, `slope2` dB a second. With a beat, its second
/// sine adds to its first.
#[derive(Clone, Copy, Debug)]
struct Decay {
    attack: f32,
    gain_db: f32,
    slope: f32,
    /// The knee's time, seconds, and the second slope.
    second: Option<(f32, f32)>,
    /// The gain and slope of one straight line from the attack on, which a partial with
    /// a second stage may fall back on.
    one: (f32, f32),
    beat: Option<BeatFit>,
}

/// A partial's beat as fitted: its second sine's level against the first's at the
/// attack (0 to 1), its slope after the attack (dB a second, as the first's), how many
/// times a second it turns against the first and where it starts, in turns, at the
/// note's start.
#[derive(Clone, Copy, Debug)]
struct BeatFit {
    depth: f32,
    slope: f32,
    hz: f32,
    phase: f32,
}

impl Decay {
    /// Its level at `t` seconds: rising in a straight line in amplitude, as the engine
    /// plays an attack, then falling in a straight line in dB, or two; with a beat, the
    /// two sines' sum.
    fn at(&self, t: f32) -> f32 {
        let own = if t < self.attack {
            self.gain_db + 20.0 * (t / self.attack).max(1e-6).log10()
        } else {
            match self.second {
                Some((t_knee, slope2)) if t > t_knee => {
                    self.gain_db + self.slope * (t_knee - self.attack) + slope2 * (t - t_knee)
                }
                _ => self.gain_db + self.slope * (t - self.attack),
            }
        };
        match self.beat {
            None => own,
            Some(b) => {
                let after = (t - self.attack).max(0.0);
                // The beat against the partial in dB: one dying away slower outgrows it,
                // past f32 over a long note (the Steinway's ff B♭0), so the louder of the two
                // is taken out of the sum.
                let ratio_db = 20.0 * b.depth.log10() + (b.slope - self.slope) * after;
                let cos = (std::f32::consts::TAU * (b.phase + b.hz * t).fract()).cos();
                let (louder, q) = if ratio_db > 0.0 {
                    (ratio_db, 10.0_f32.powf(-ratio_db / 20.0))
                } else {
                    (0.0, 10.0_f32.powf(ratio_db / 20.0))
                };
                own + louder + 10.0 * (1.0 + q * q + 2.0 * q * cos).max(1e-12).log10()
            }
        }
    }
}

/// Overtone `k` against the partials' `shared` level (dB per frame), over its `counted`
/// frames: an attack to its peak if its own level rises by [`ATTACK_RISE_DB`] within
/// [`ATTACK_WINDOW`] of its first (else to its first, or, first counted at the note's
/// first pitched frame, to where the note is first heard: `(pitched, heard)`), and the
/// least-squares fall in dB from there on ([`fall_fit`]).
fn fit_decay(
    note: &Note,
    k: usize,
    counted: &[usize],
    shared: &[f32],
    (pitched, heard): (usize, usize),
) -> Decay {
    let fr = note.frame_rate();
    let own = |j: usize| 20.0 * note.overtones.amps[j][k].max(1e-12).log10();
    let db = |j: usize| own(j) - shared[j];
    let Some(&first) = counted.first() else {
        return Decay {
            attack: 0.0,
            gain_db: -120.0,
            slope: 0.0,
            second: None,
            one: (-120.0, 0.0),
            beat: None,
        };
    };
    let window = first + (ATTACK_WINDOW * fr) as usize;
    let peak = counted
        .iter()
        .copied()
        .take_while(|&j| j <= window)
        .max_by(|&a, &b| own(a).total_cmp(&own(b)))
        .unwrap_or(first);
    // Without a rise, its decay still starts where it is first heard: from the note's
    // start, a fast decay would have died away by a recording's lead-in, its gain
    // extrapolated back tens of dB over the other partials'. Heard from the note's first
    // pitched frame, it starts where the note is first heard at all: rising from silence
    // until its pitch is read, the Steinway's low notes played their first 0.2 s up to
    // 15 dB quiet (#162).
    let attack = if own(peak) - own(first) >= ATTACK_RISE_DB {
        peak as f32 / fr
    } else if first == pitched {
        heard as f32 / fr
    } else {
        first as f32 / fr
    };
    let after: Vec<(f32, f32)> = counted
        .iter()
        .copied()
        .filter(|&j| j as f32 / fr >= attack)
        .map(|j| (j as f32 / fr, db(j)))
        .collect();
    let one = line(&after).map_or((db(peak), 0.0), |(intercept, slope)| {
        (intercept + slope * attack, slope)
    });
    let fall = fall_fit(&after, attack);
    Decay {
        attack,
        gain_db: fall.map_or(one.0, |f| f.level),
        slope: fall.map_or(one.1, |f| f.slope),
        second: fall.and_then(|f| f.second),
        one,
        beat: None,
    }
}

/// Each sine's slope is tried this far from the one straight line's, dB a second
/// ([`fit_beat`]).
const BEAT_SLOPES: [f32; 13] = [
    -40.0, -20.0, -10.0, -5.0, -2.5, -1.0, 0.0, 1.0, 2.5, 5.0, 10.0, 20.0, 40.0,
];
/// Beats are looked for from half a turn over the points' span up to a quarter of their
/// frame rate, this many turns over the span apart.
const BEAT_STEP_TURNS: f32 = 0.5;
/// Rounds of the pattern search that refines the closest beat on the grid.
const BEAT_REFINE_ROUNDS: usize = 30;

/// A partial's two sines fitted to `points` (seconds from the note's start, in time
/// order, and dB) from `attack` on, against one straight line through them (its level
/// at the attack and slope, dB): the first and its beat each falling in a straight line
/// in dB, at most `ceiling` dB a second up, the beat turning against the first. Their
/// power is a₁²e₁² + a₂²e₂² + 2a₁a₂e₁e₂·cos(2πft + φ), each e falling at its slope from 1
/// at the attack: for set slopes and f, linear in a₁², a₂² and the cosine's and sine's
/// weights. Each pair of slopes about the line's ([`BEAT_SLOPES`]) and each f on a grid
/// ([`BEAT_STEP_TURNS`]) is solved by least squares, each point weighted by its own
/// power so that it counts by its error in dB; from the closest,
/// the two levels, slopes, f and φ are refined together on the mean error in dB itself
/// ([`BEAT_REFINE_ROUNDS`]), and the louder sine at the attack is the first. Its level at
/// the attack (dB) and slope, the beat, and the mean error over the points, dB. `None`
/// for fewer than 8 points or a span under 0.2 s.
fn fit_beat(
    points: &[(f32, f32)],
    attack: f32,
    level: f32,
    slope: f32,
    ceiling: f32,
) -> Option<(f32, f32, BeatFit, f32)> {
    let (first, last) = (points.first()?.0, points.last()?.0);
    let span = last - first;
    if points.len() < 8 || span < 0.2 {
        return None;
    }
    let spacing = span / (points.len() - 1) as f32;
    let after: Vec<f32> = points.iter().map(|&(t, _)| (t - attack).max(0.0)).collect();
    // Power against the line's level at the attack, and each point's weight: its error
    // against its own power, as an error in dB is.
    let power: Vec<f64> = (points.iter())
        .map(|&(_, v)| 10.0_f64.powf(f64::from(v - level) / 10.0))
        .collect();
    let weight: Vec<f64> = power.iter().map(|p| p.powi(-2)).collect();
    let fall = |s: f32| -> Vec<f64> {
        (after.iter())
            .map(|&a| 10.0_f64.powf(f64::from(s * a) / 20.0))
            .collect()
    };
    let slopes: Vec<f32> = (BEAT_SLOPES.iter())
        .map(|o| slope + o)
        .filter(|&s| s <= ceiling)
        .collect();
    // Each point's cosine and sine at beat `f`.
    let turn = |f: f32| -> Vec<(f64, f64)> {
        (points.iter())
            .map(|&(t, _)| {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(f) * f64::from(t)).sin_cos();
                (cos, sin)
            })
            .collect()
    };
    // The least-squares weights of the four terms for the sines' falls `e1` and `e2` and
    // the beat's turns, and their weighted squared error.
    let solve = |e1: &[f64], e2: &[f64], turns: &[(f64, f64)]| -> Option<([f64; 4], f64)> {
        let mut m = [[0.0_f64; 4]; 4];
        let mut v = [0.0_f64; 4];
        let mut yy = 0.0;
        for (j, &(cos, sin)) in turns.iter().enumerate() {
            let cross = e1[j] * e2[j];
            let x = [e1[j] * e1[j], e2[j] * e2[j], cross * cos, cross * sin];
            let w = weight[j];
            for a in 0..4 {
                v[a] += w * x[a] * power[j];
                for b in a..4 {
                    m[a][b] += w * x[a] * x[b];
                }
            }
            yy += w * power[j] * power[j];
        }
        for a in 0..4 {
            for b in 0..a {
                m[a][b] = m[b][a];
            }
        }
        let x = solve4(m, v)?;
        let fitted: f64 = (0..4).map(|a| x[a] * v[a]).sum();
        Some((x, yy - fitted))
    };
    let step = BEAT_STEP_TURNS / span;
    let grid: Vec<(f32, Vec<(f64, f64)>)> = (1..)
        .map(|i| i as f32 * step)
        .take_while(|&f| f <= 0.25 / spacing)
        .map(|f| (f, turn(f)))
        .collect();
    // Either sine may be the faster, so each pair of slopes is tried once.
    let mut best: Option<(f64, f32, f32, f32)> = None;
    for (i, &s1) in slopes.iter().enumerate() {
        let e1 = fall(s1);
        for &s2 in &slopes[..=i] {
            let e2 = fall(s2);
            for (f, turns) in &grid {
                if let Some((_, sse)) = solve(&e1, &e2, turns)
                    && best.is_none_or(|b| sse < b.0)
                {
                    best = Some((sse, s1, s2, *f));
                }
            }
        }
    }
    let (_, s1, s2, f) = best?;
    let (a1, a2, c, s) = {
        let (x, _) = solve(&fall(s1), &fall(s2), &turn(f))?;
        (x[0], x[1], x[2], x[3])
    };
    // The mean error in dB of the sines at levels `l1`, `l2` (against `level`, in dB),
    // slopes `s1`, `s2`, the beat at `f` from `phase` turns.
    let error = |[l1, l2, s1, s2, f, phase]: [f32; 6]| -> f32 {
        // Within the grid's range: slower is a trend over the span, faster aliases at the
        // frame rate.
        if s1 > ceiling || s2 > ceiling || !(step..=0.25 / spacing).contains(&f) {
            return f32::INFINITY;
        }
        mean(points.iter().zip(&after).map(|(&(t, v), &a)| {
            let (d1, d2) = (l1 + s1 * a, l2 + s2 * a);
            let r = 10.0_f32.powf((d2 - d1) / 20.0);
            let cos = (std::f32::consts::TAU * (phase + f * t).fract()).cos();
            let sum = d1 + 10.0 * (1.0 + r * r + 2.0 * r * cos).max(1e-12).log10();
            (v - level - sum).abs()
        }))
    };
    // 2·a₁a₂ is the beat term's size; the sines' levels from a₁² and from a₂² each give
    // one start, of which the closer is refined.
    let cross = 0.5 * c.hypot(s);
    let phase = ((-s).atan2(c) / std::f64::consts::TAU) as f32;
    let db = |l: f64| 20.0 * l.max(1e-12).log10() as f32;
    let mut starts = Vec::new();
    if a1 > 0.0 {
        starts.push([db(a1.sqrt()), db(cross / a1.sqrt()), s1, s2, f, phase]);
    }
    if a2 > 0.0 {
        starts.push([db(cross / a2.sqrt()), db(a2.sqrt()), s1, s2, f, phase]);
    }
    let mut point = starts
        .into_iter()
        .min_by(|a, b| error(*a).total_cmp(&error(*b)))?;
    // Refined by a pattern search on the error itself, each step halved once no move
    // along it comes closer.
    let mut closest = error(point);
    let mut steps = [1.0, 1.0, 1.0, 1.0, 0.25 * step, 0.05];
    for _ in 0..BEAT_REFINE_ROUNDS {
        for axis in 0..6 {
            let mut closer = false;
            for sign in [-1.0, 1.0] {
                let mut moved = point;
                moved[axis] += sign * steps[axis];
                let e = error(moved);
                if e < closest {
                    (point, closest, closer) = (moved, e, true);
                }
            }
            if !closer {
                steps[axis] *= 0.5;
            }
        }
    }
    // A NaN slips through the error's floor on the beat term, so every value is checked.
    if !closest.is_finite() || !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    let [l1, l2, s1, s2, hz, phase] = point;
    let (loud, quiet, first_slope, beat_slope) = if l1 >= l2 {
        (l1, l2, s1, s2)
    } else {
        (l2, l1, s2, s1)
    };
    let beat = BeatFit {
        depth: 10.0_f32.powf((quiet - loud) / 20.0),
        slope: beat_slope,
        hz,
        phase,
    };
    Some((level + loud, first_slope, beat, closest))
}

/// The solution of `m`·x = `v` by Gaussian elimination with partial pivoting, if `m` is
/// not singular.
fn solve4(mut m: [[f64; 4]; 4], mut v: [f64; 4]) -> Option<[f64; 4]> {
    for col in 0..4 {
        let pivot = (col..4).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() < 1e-12 * m[0][0].abs().max(1e-300) {
            return None;
        }
        m.swap(col, pivot);
        v.swap(col, pivot);
        for row in col + 1..4 {
            let k = m[row][col] / m[col][col];
            for c in col..4 {
                m[row][c] -= k * m[col][c];
            }
            v[row] -= k * v[col];
        }
    }
    let mut x = [0.0; 4];
    for row in (0..4).rev() {
        let rest: f64 = (row + 1..4).map(|c| m[row][c] * x[c]).sum();
        x[row] = (v[row] - rest) / m[row][row];
    }
    Some(x)
}

/// The engine's beat for a fitted one, its second sine falling 60 dB in `decay` seconds.
fn beat_of(beat: &BeatFit, decay: f32) -> Beat {
    let degrees = beat.phase.rem_euclid(1.0) * 360.0;
    Beat {
        hz: beat.hz,
        depth: beat.depth.clamp(0.0, 1.0),
        decay,
        phase: if degrees < 360.0 { degrees } else { 0.0 },
    }
}

/// Each stage of a two-stage fall lasts at least this long, seconds.
const KNEE_MIN_STAGE: f32 = 0.1;
/// A second stage is kept only where it comes closer than one decay by this much, dB:
/// in RMS for a fall's straight lines ([`fall_fit`]), in mean error for a drum's modes.
const KNEE_BETTER_DB: f32 = 0.2;

/// A fall in dB from `from` seconds: its level there and its slope (dB a second), and a
/// second stage's knee (seconds) and slope, if it has one.
#[derive(Clone, Copy, Debug)]
struct Fall {
    level: f32,
    slope: f32,
    second: Option<(f32, f32)>,
}

/// The least-squares fall through `points` (in time order, from `from` seconds on): one
/// straight line, or two meeting at a knee where those come closer by
/// [`KNEE_BETTER_DB`] RMS. The knee is searched over the points' times, each stage at
/// least [`KNEE_MIN_STAGE`] long. `None` for fewer than 3 points.
fn fall_fit(points: &[(f32, f32)], from: f32) -> Option<Fall> {
    let (intercept, slope) = line(points)?;
    let one = Fall {
        level: intercept + slope * from,
        slope,
        second: None,
    };
    let n = points.len() as f64;
    let x = |i: usize| f64::from(points[i].0 - from);
    let y = |i: usize| f64::from(points[i].1);
    let one_sse: f64 = (0..points.len())
        .map(|i| (y(i) - f64::from(one.level) - f64::from(slope) * x(i)).powi(2))
        .sum();
    // Sums over every point, then over those from the knee on: count, x, x², x·y, y.
    let (mut sx, mut sxx, mut sxy, mut sy, mut syy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..points.len() {
        sx += x(i);
        sxx += x(i) * x(i);
        sxy += x(i) * y(i);
        sy += y(i);
        syy += y(i) * y(i);
    }
    let (first, last) = (points[0].0, points[points.len() - 1].0);
    let mut tail = [0.0_f64; 5];
    let mut best: Option<(f64, Fall)> = None;
    for i in (1..points.len()).rev() {
        for (sum, v) in tail
            .iter_mut()
            .zip([1.0, x(i), x(i) * x(i), x(i) * y(i), y(i)])
        {
            *sum += v;
        }
        if points[i].0 - first < KNEE_MIN_STAGE || last - points[i].0 < KNEE_MIN_STAGE {
            continue;
        }
        // The second basis: past the knee k, x − k; before it, 0.
        let [m, tx, txx, txy, ty] = tail;
        let k = x(i);
        let s2 = tx - m * k;
        let s22 = txx - 2.0 * k * tx + m * k * k;
        let s12 = txx - k * tx;
        let s2y = txy - k * ty;
        // Centred normal equations for the two slopes.
        let c11 = sxx - sx * sx / n;
        let c12 = s12 - sx * s2 / n;
        let c22 = s22 - s2 * s2 / n;
        let c1y = sxy - sx * sy / n;
        let c2y = s2y - s2 * sy / n;
        let det = c11 * c22 - c12 * c12;
        if det <= 1e-9 * c11 * c22 {
            continue;
        }
        let b1 = (c22 * c1y - c12 * c2y) / det;
        let b2 = (c11 * c2y - c12 * c1y) / det;
        let sse = syy - sy * sy / n - b1 * c1y - b2 * c2y;
        if best.as_ref().is_none_or(|b| sse < b.0) {
            let fall = Fall {
                level: ((sy - b1 * sx - b2 * s2) / n) as f32,
                slope: b1 as f32,
                second: Some((points[i].0, (b1 + b2) as f32)),
            };
            best = Some((sse, fall));
        }
    }
    let rms = |sse: f64| (sse.max(0.0) / n).sqrt() as f32;
    Some(match best {
        Some((sse, two)) if rms(one_sse) - rms(sse) >= KNEE_BETTER_DB => two,
        _ => one,
    })
}

/// The least-squares line through `points`: its value at 0 and its slope.
fn line(points: &[(f32, f32)]) -> Option<(f32, f32)> {
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f32;
    let mx = points.iter().map(|p| p.0).sum::<f32>() / n;
    let my = points.iter().map(|p| p.1).sum::<f32>() / n;
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for &(x, y) in points {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
    }
    (sxx > 0.0).then(|| {
        let slope = sxy / sxx;
        (my - slope * mx, slope)
    })
}

/// Noise bands fitted to a note's noise, and how loud it is frame by frame.
struct NoiseFit {
    bands: Vec<NoiseBand>,
    /// The measured noise per frame in the instrument's units: the noise level a frame
    /// wants is this over `norm`, and over its amp if the noise follows it.
    wanted: Vec<f32>,
    norm: f32,
    follows_amp: bool,
    /// How far the amp comes down so that noise at its own level plays within its
    /// ceiling: 1 if it needn't, or the noise follows the amp. `wanted` and `norm` are
    /// in the units it leaves.
    excess: f32,
    /// The noise's power over the note's sustain from where it counts
    /// ([`noise_from_hz`]), in the recording's units.
    power: f32,
}

/// Noise bands fitted to the note's noise over its steady part, and the noise level per
/// frame for its first `n` frames. Where the engine scales the noise by the amp envelope
/// (`follows_amp`), the level is the measured noise over `amp`, in the instrument's units
/// (`scale` of the recording's per unit), and its loudest, where the amp is within 20 dB
/// of its peak, is 1 where the bands' gains allow it, the bands' gains carrying the rest.
/// Otherwise the noise plays at its own level, the measured noise itself, its loudest
/// over the whole note at 1.
///
/// The level goes no higher than 1 and a gain no higher than [`MAX_NOISE_GAIN`].
/// Following the amp, the bands are fitted with gains low enough for the level to reach
/// the noise of a share of the frames of the note's sustain ([`NOISE_REACHES`]): where a
/// narrow band would need more, a wider one carries it. The share kept is the one whose
/// bands, at the level the engine can play frame by frame, come closest to the
/// sustain's noise by octave, as the noise measure compares them. At its own level the
/// noise needn't stop short: where a gain would pass its ceiling, the noise and the amp
/// both come down by as much ([`NoiseFit::excess`]), so the tone plays under its noise
/// as recorded.
fn fit_noise(
    note: &Note,
    n: usize,
    amp: &[f32],
    scale: f32,
    count: usize,
    follows_amp: bool,
) -> Option<NoiseFit> {
    // Pitched notes only: unpitched ones are fitted by `fit_unpitched`. The noise under
    // the note's pitch is left out (#60, #78). It is left out of the noise's level and
    // power, or a breath there would swell what's played above. And it is a ceiling to
    // the bands, cut after the points under the overtones, so the one under the
    // fundamental keeps its gaps' mean. None is left in the octaves the candidates are
    // compared over, so one playing noise there plays what the recording is taken not to
    // have.
    let from = noise_from_hz(note);
    let profile = note.noise_profile(from);
    if !profile.mean.iter().any(|&d| d > 0.0) {
        return None;
    }
    let noise: Vec<f32> = (0..n).map(|j| profile.envelope[j].sqrt() / scale).collect();
    let wanted: Vec<f32> = if follows_amp {
        (0..n).map(|j| noise[j] / amp[j].max(LEVEL_FLOOR)).collect()
    } else {
        noise.clone()
    };
    let heard = |j: &usize| *j < n && (!follows_amp || amp[*j] >= NOISE_AMP_FLOOR);
    let loudest = (0..n)
        .filter(heard)
        .map(|j| wanted[j])
        .fold(0.0_f32, f32::max);
    if loudest <= 0.0 {
        return None;
    }
    let mut held: Vec<f32> = note.sustain().filter(heard).map(|j| wanted[j]).collect();
    held.sort_by(f32::total_cmp);
    let sustain: Vec<usize> = note.sustain().filter(|&j| j < n).collect();
    let sr = note.sample_rate;
    let recorded = octave_bands(&profile.mean, &note.noise_freqs).map(|d| d.map(db_power));
    let (freqs, densities) = under_overtones(&note.noise_freqs, &note.noise_mean(note.sustain()));
    let densities = from_hz(&freqs, &densities, from);
    // At its own level the bands' gains are free, and the amp comes down instead where
    // they pass their ceiling (below): one share, every frame reached. Following the amp,
    // the gains are held within MAX_NOISE_GAIN, and with the fewest bands within 1 too, as
    // they were before gains could pass it: the bands are fitted point by point, and a
    // lower ceiling, keeping a band wide, can come closer by octave.
    let shares: &[f32] = if follows_amp { &NOISE_REACHES } else { &[1.0] };
    let fit_with = |count: usize| {
        let ceilings: &[f32] = match (follows_amp, count <= FEWEST_NOISE_BANDS) {
            (true, true) => &[1.0, MAX_NOISE_GAIN],
            (true, false) => &[MAX_NOISE_GAIN],
            (false, _) => &[f32::INFINITY],
        };
        (shares.iter())
            .flat_map(|&share| ceilings.iter().map(move |&ceiling| (share, ceiling)))
            .flat_map(|(share, ceiling)| [false, true].map(|by| (share, ceiling, by)))
            .map(|(share, ceiling, by_octave)| {
                let at = ((held.len() as f32 * share) as usize).min(held.len().saturating_sub(1));
                let reach = held.get(at).copied().unwrap_or(loudest).max(1e-30);
                let fit = fit_bands_within(
                    &freqs,
                    &densities,
                    sr,
                    count,
                    &FILTER_MODES,
                    ceiling / reach,
                    by_octave,
                );
                // The level is the wanted noise over `norm`, and the gains the bands'
                // times `norm`: its loudest at 1 where the bands' gains allow it, but no
                // higher than keeps every gain within its ceiling, so where the noise is
                // louder than the engine plays, only its loudest frames stop short.
                let strongest = fit.bands.iter().map(|b| b.gain).fold(0.0_f32, f32::max);
                let norm = loudest.min(ceiling / strongest.max(1e-30));
                // What the level, held within 1, keeps of the sustain's noise power.
                let kept = mean(
                    sustain
                        .iter()
                        .map(|&j| profile.envelope[j] * (norm / wanted[j]).min(1.0).powi(2)),
                );
                let model: Vec<f32> = note
                    .noise_freqs
                    .iter()
                    .map(|&f| kept * fit.bands.iter().map(|b| b.density(f, sr)).sum::<f32>())
                    .collect();
                let played = octave_bands(&model, &note.noise_freqs).map(|d| d.map(db_power));
                let error = mean(
                    noise_bands_compared(&recorded, &played, 0.0, 0.0)
                        .iter()
                        .map(|&(_, a, b)| (b - a).abs()),
                );
                (error, fit, norm)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("shares to try")
    };
    let (_, (fit, norm)) = fewest_bands(count, |c| {
        let (error, fit, norm) = fit_with(c);
        (error, (fit, norm))
    });
    // At its own level, how far the strongest gain passes its ceiling: the noise and the
    // amp come down by as much, keeping the noise against the tone as recorded.
    let excess = if follows_amp {
        1.0
    } else {
        (fit.bands.iter().map(|b| b.gain).fold(0.0_f32, f32::max) * norm / MAX_NOISE_GAIN).max(1.0)
    };
    let bands = fit
        .bands
        .iter()
        .map(|b| band(b.filter, (b.gain * norm / excess).min(MAX_NOISE_GAIN)))
        .collect();
    // Each gap between overtones is a harmonic spacing wide.
    let power = profile.mean.iter().sum::<f32>() * note.nominal_f0;
    Some(NoiseFit {
        bands,
        wanted: noise.iter().map(|w| w / excess).collect(),
        norm: norm / excess,
        follows_amp,
        excess,
        power,
    })
}

/// Raises `amp` in the frames not in `frames` (those without a pitch) where the
/// recording is louder than the tone and noise played there: the breath before a note's
/// tone, louder than its overtones, which the noise, held within its ceiling (and scaled
/// by the amp if it follows it), can't reach by itself. The level measure counts those
/// frames; the overtone measure doesn't (MVP design §5.3). `tone_power(j)` is the tone's
/// power at frame `j` per unit amp, in the recording's units.
fn raise_unpitched(
    note: &Note,
    frames: &[usize],
    amp: &mut [f32],
    tone_power: impl Fn(usize) -> f32,
    scale: f32,
    noise: &NoiseFit,
) {
    let played = |j: usize, a: f32| {
        let most = if noise.follows_amp { a } else { 1.0 } * noise.norm;
        a * a * tone_power(j) + noise.power * (scale * noise.wanted[j].min(most)).powi(2)
    };
    let recorded = |j: usize| 10.0_f32.powf(0.1 * note.levels_db[j]);
    // What the pitched frames play against what was recorded there, which the raised
    // frames match.
    let Some(calibration) = median(
        frames
            .iter()
            .filter(|&&j| j < amp.len() && played(j, amp[j]) > 0.0)
            .map(|&j| recorded(j) / played(j, amp[j]))
            .collect(),
    ) else {
        return;
    };
    for j in (0..amp.len()).filter(|j| frames.binary_search(j).is_err()) {
        let target = recorded(j) / calibration;
        if played(j, amp[j]) >= target {
            continue;
        }
        let (mut lo, mut hi) = (amp[j], 1.0_f32);
        if played(j, hi) <= target {
            amp[j] = hi;
            continue;
        }
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if played(j, mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        amp[j] = hi;
    }
}

/// The filters noise bands are fitted with.
pub(crate) const FILTER_MODES: [FilterMode; 3] = [
    FilterMode::LowPass,
    FilterMode::BandPass,
    FilterMode::HighPass,
];

/// Noise is fitted with at least this many bands (or the most allowed, if fewer)...
pub(crate) const FEWEST_NOISE_BANDS: usize = 3;
/// ...and with more only where they come this much closer to the noise, dB (by the fit's
/// own estimate of the noise measure), so a file keeps few bands where they do as well.
const MORE_BANDS_DB: f32 = 0.1;

/// The fit, of those `fit` makes with [`FEWEST_NOISE_BANDS`] to `most` bands, with the
/// fewest bands whose error (the first of what `fit` returns) is within [`MORE_BANDS_DB`]
/// of the least.
pub(crate) fn fewest_bands<T>(most: usize, fit: impl Fn(usize) -> (f32, T)) -> (f32, T) {
    let most = most.min(MAX_NOISE_BANDS);
    let fits: Vec<(f32, T)> = (FEWEST_NOISE_BANDS.min(most)..=most).map(fit).collect();
    let least = fits.iter().map(|f| f.0).fold(f32::INFINITY, f32::min);
    fits.into_iter()
        .find(|f| f.0 <= least + MORE_BANDS_DB || f.0.is_nan())
        .expect("a count to try")
}

/// A noise band through `filter`, kept within the engine's cutoffs and resonances.
pub(crate) fn band(filter: NoiseFilter, gain: f32) -> NoiseBand {
    NoiseBand::new(
        NoiseFilter {
            mode: filter.mode,
            cutoff_hz: filter
                .cutoff_hz
                .clamp(*CUTOFF_RANGE.start(), *CUTOFF_RANGE.end()),
            q: filter.q.clamp(*Q_RANGE.start(), *Q_RANGE.end()),
        },
        gain,
    )
}

/// A level envelope through `values` (one per frame), thinned as the engine draws it,
/// keeping `anchors`, and held as `hold` says: looping over `looped` and fading over
/// `release` once the key is let go; for a ring, falling to silence [`RING_END`] after the
/// recording, held there, and fading over `release` once the key is let go.
fn level_envelope(
    values: &[f32],
    time: impl Fn(usize) -> f32,
    anchors: &[usize],
    hold: Hold,
    looped: Option<Loop>,
    release: f32,
) -> Result<Envelope, String> {
    let points: Vec<(f32, f32)> = values
        .iter()
        .enumerate()
        .map(|(j, &v)| (time(j), v.clamp(0.0, 1.0)))
        .collect();
    let kept = thin_level(&points, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, anchors);
    if hold != Hold::Ring {
        return looped_envelope(&points, &kept, looped, Some(release));
    }
    let mut drawn: Vec<(f32, f32)> = kept.iter().map(|&j| points[j]).collect();
    let end = drawn[drawn.len() - 1].0;
    drawn.push((end + RING_END, 0.0));
    let held = drawn.len() - 1;
    drawn.push((end + RING_END + release.max(RING_END), 0.0));
    envelope(&drawn, Some(Sustain::Point(held)))
}

/// An envelope through the points of `points` at `kept`, looping over `looped` (whose
/// ends must be among them) if there is a loop. A looped envelope ends at the loop's end:
/// letting go holds its value there, or with `fade` (a level's), falls from it to silence
/// over `fade` seconds, steadily in dB ([`RELEASE_FADE_DB`]). The recording's remainder
/// after the loop is continued playing or breath, then the next note's start or the room,
/// which played as a plateau and a cut.
fn looped_envelope(
    points: &[(f32, f32)],
    kept: &[usize],
    looped: Option<Loop>,
    fade: Option<f32>,
) -> Result<Envelope, String> {
    let mut drawn: Vec<(f32, f32)> = kept.iter().map(|&j| points[j]).collect();
    let sustain = match looped {
        Some(l) => {
            let at = |t: f32| drawn.iter().position(|p| (p.0 - t).abs() < 1e-6);
            match (at(l.start), at(l.end)) {
                (Some(a), Some(b)) => {
                    drawn.truncate(b + 1);
                    if let Some(fade) = fade {
                        let (end, level) = drawn[b];
                        let step = fade.max(RING_END) / RELEASE_STEPS as f32;
                        drawn.extend((1..RELEASE_STEPS).map(|k| {
                            let db = -RELEASE_FADE_DB * k as f32 / RELEASE_STEPS as f32;
                            (end + k as f32 * step, level * 10.0_f32.powf(db / 20.0))
                        }));
                        drawn.push((end + RELEASE_STEPS as f32 * step, 0.0));
                    }
                    Some(Sustain::Loop(a, b))
                }
                _ => return Err("a loop's ends are missing from an envelope".to_owned()),
            }
        }
        None => None,
    };
    envelope(&drawn, sustain)
}

#[cfg(test)]
mod tests {
    use synth_core::instrument::Zone;

    use super::*;
    use crate::analysis::{analyse, analyse_unpitched, levels_db};
    use crate::check::{self, Check, measure_join};
    use crate::measure::compare;
    use crate::noise::Band;
    use crate::spectrum::overtone_freq;
    use crate::synthetic::{SR, Sustained, drum, plucked, struck};

    const A4: u8 = 69;

    fn settings() -> Settings {
        Settings {
            keyframes: 4,
            partials: 16,
            stretched: false,
            noise_bands: 3,
            noise_past_partials: false,
            noise_band_levels: false,
            carrier: Carrier::Keyframes(0.0),
            fine_tables: false,
            noise_follows_amp: true,
            hold: Hold::Auto,
            release: 0.15,
            tune: false,
            beats: false,
        }
    }

    fn zone(fitted: &Fitted, root: u8) -> Zone {
        let mut zone = Zone::everywhere(fitted.sound.clone());
        zone.root = root;
        zone
    }

    /// The RMS level of `signal` between `from` and `to` seconds, dB.
    fn level_db(signal: &[f32], from: f32, to: f32) -> f32 {
        let span = &signal[(from * SR) as usize..(to * SR) as usize];
        let power = span.iter().map(|v| v * v).sum::<f32>() / span.len() as f32;
        10.0 * power.max(1e-20).log10()
    }

    #[test]
    fn a_steady_note_loops_over_whole_vibrato_cycles_and_meets_its_targets() {
        let flute = Sustained::flute();
        let signal = flute.signal();
        let note = analyse(&signal, SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        assert_eq!(fitted.hold, Hold::Loop);
        let looped = fitted.looped.unwrap();
        let cycles = looped.cycles.unwrap();
        // Measured: 4.05 cycles, from 0.69 s to 1.50 s.
        assert!(
            (cycles - cycles.round()).abs() < 0.1 && cycles >= 1.0,
            "{looped:?}"
        );
        // The loop ends where the player let go, within a vibrato cycle.
        assert!(
            looped.end <= flute.release && looped.end > flute.release - 0.25,
            "{looped:?}"
        );
        // Compared up to the loop's end, where it is let go, as the check does.
        let rendered =
            check::render(&zone(&fitted, A4), A4, 0.8, SR, fitted.held, signal.len()).unwrap();
        let mut render = note.measure_render(&rendered);
        render.truncate((looped.end * note.frame_rate()).round() as usize + 1);
        let check = Check {
            measures: compare(&note, &render),
            decaying: false,
            unpitched: false,
            balance_db: f32::NAN,
        };
        // Measured: overtones 0.2 dB, level 0.1 dB, pitch +0.3 cents, vibrato rate 0.2 %
        // and depth 8 % off, noise 0.5 dB.
        assert_eq!(check.misses(), [], "{:?}", check.measures);
    }

    #[test]
    fn a_looping_note_let_go_fades_steadily_to_silence_over_its_release() {
        // The recording, let go at the loop's end, falls 60 dB in 0.25 s; the release asked
        // for is 0.6 s.
        let flute = Sustained::flute();
        let note = analyse(&flute.signal(), SR, 440.0);
        let settings = Settings {
            release: 0.6,
            ..settings()
        };
        let fitted = fit_sound(&note, A4, &settings).unwrap();
        let off = fitted.held.unwrap();
        let len = ((off + 1.0) * SR) as usize;
        let rendered = check::render(&zone(&fitted, A4), A4, 0.8, SR, Some(off), len).unwrap();
        let held = level_db(&rendered, off - 0.04, off - 0.02);
        let after = |t: f32| level_db(&rendered, off + t, off + t + 0.02) - held;
        // Every 50 ms 4–6 dB quieter than the last, with no plateau and no cliff: halfway
        // through the release 29 dB down, and silent once it is over (−183 dB).
        for k in 1..11 {
            let (before, now) = (after(0.05 * (k - 1) as f32), after(0.05 * k as f32));
            assert!(
                now < before - 1.0 && now > before - 12.0,
                "{k}: {before} {now}"
            );
        }
        assert!((after(0.29) + 30.0).abs() < 5.0, "{}", after(0.29));
        assert!(after(0.61) < -80.0, "{}", after(0.61));
    }

    #[test]
    fn a_short_press_goes_straight_to_the_release_and_a_long_one_sustains() {
        let flute = Sustained::flute();
        let note = analyse(&flute.signal(), SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        let zone = zone(&fitted, A4);
        let len = (5.0 * SR) as usize;
        // Let go 50 ms in, during the attack.
        let short = check::render(&zone, A4, 0.8, SR, Some(0.05), len).unwrap();
        // Held for 4 s, more than twice the recording's 1.5 s.
        let long = check::render(&zone, A4, 0.8, SR, Some(4.0), len).unwrap();
        let held = level_db(&long, 1.0, 1.2);
        let attack = level_db(&short, 0.02, 0.05);
        let after_short = level_db(&short, 0.45, 0.55);
        let late = level_db(&long, 3.7, 3.9);
        let after_long = level_db(&long, 4.45, 4.55);
        // Measured, against the held level: the attack 8 dB under it, the short press
        // 95 dB under it 0.4 s later, the long press 0.04 dB under it at 3.8 s and 100 dB
        // under it after its release.
        // The short press sounds its attack, then has died away 0.4 s later, while the
        // recording would still be sounding at full level.
        assert!(attack > held - 20.0, "{attack} against {held} dB");
        assert!(after_short < held - 60.0, "{after_short} against {held} dB");
        // The long press holds its level to the end and dies away after it.
        assert!((late - held).abs() < 1.0, "{late} against {held} dB");
        assert!(after_long < held - 60.0, "{after_long} against {held} dB");
        // With its vibrato still going.
        let measured = note.measure_render(&long[(2.0 * SR) as usize..(3.9 * SR) as usize]);
        let cents: Vec<f32> = measured
            .f0
            .iter()
            .flatten()
            .map(|&f| pitch::cents(f, 440.0))
            .collect();
        let vibrato = pitch::vibrato(&cents, measured.frame_rate()).unwrap();
        // Measured: 4.94 Hz, ±9.2 cents.
        assert!((vibrato.rate_hz - 5.0).abs() < 0.5, "{vibrato:?}");
        assert!((vibrato.depth_cents - 10.0).abs() < 2.0, "{vibrato:?}");
    }

    #[test]
    fn a_tuned_note_plays_on_its_key_with_its_vibrato() {
        // A4 played 30 cents sharp; its drift puts its median over the sustain 4 cents
        // higher still.
        let sharp = Sustained {
            f0: 440.0 * 2.0_f32.powf(30.0 / 1200.0),
            ..Sustained::flute()
        };
        let note = analyse(&sharp.signal(), SR, sharp.f0);
        let played = |tune: bool| {
            let fitted = fit_sound(&note, A4, &Settings { tune, ..settings() }).unwrap();
            let len = (2.0 * SR) as usize;
            let rendered =
                check::render(&zone(&fitted, A4), A4, 0.8, SR, fitted.held, len).unwrap();
            let summary = crate::measure::pitch_summary(&note.measure_render(&rendered)).unwrap();
            (
                fitted.tuned_cents,
                pitch::cents(summary.f0, 440.0),
                summary.vibrato(),
            )
        };
        // Measured: shifted by −34.3 cents, playing 0.2 cents flat of A4, at 4.98 Hz ±9.2
        // cents; untuned, 34.1 cents sharp.
        let (shift, cents, vibrato) = played(true);
        assert!((shift + 34.0).abs() < 1.5, "{shift}");
        assert!(cents.abs() < 2.0, "{cents}");
        let vibrato = vibrato.unwrap();
        assert!((vibrato.rate_hz - 5.0).abs() < 0.5, "{vibrato:?}");
        assert!((vibrato.depth_cents - 10.0).abs() < 2.0, "{vibrato:?}");
        // Untuned, it keeps the player's intonation.
        let (shift, cents, _) = played(false);
        assert_eq!(shift, 0.0);
        assert!((cents - 34.0).abs() < 2.0, "{cents}");
    }

    #[test]
    fn the_loop_joins_up_seamlessly() {
        let note = analyse(&Sustained::flute().signal(), SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        let join = measure_join(
            &note,
            &zone(&fitted, A4),
            A4,
            0.8,
            &fitted.looped.unwrap(),
            3,
        )
        .unwrap();
        // Measured across a wrap, against inside the loop: 0.09 dB against 0.21 dB in
        // level, 4.9 against 6.0 cents in pitch, 1.0 against 4.3 cents of turn, and
        // 0.15 against 0.19 dB in the overtones.
        assert!(join.seamless(), "{join:?}");
    }

    #[test]
    fn the_loop_join_keeps_its_last_vibrato_cycle_as_recorded() {
        // A vibrato deepening from ±10 to ±30 cents while held: the cycle a loop earlier is
        // shallower than the loop's last.
        let flute = Sustained {
            deepen_cents: 20.0,
            ..Sustained::flute()
        };
        let note = analyse(&flute.signal(), SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        let looped = fitted.looped.unwrap();
        let track = pitch_track(&note, A4);
        let envelope = synth_core::envelope::BakedEnvelope::bake(&fitted.sound.pitch);
        let cycle = looped.end_frame - looped.fade_frames..=looped.end_frame;
        let swing = |values: Vec<f32>| {
            let (lo, hi) = values
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &v| {
                    (lo.min(v), hi.max(v))
                });
            100.0 * (hi - lo)
        };
        let recorded = swing(cycle.clone().map(|j| track[j]).collect());
        let played = swing(
            cycle
                .map(|j| envelope.value_at(j as f32 / note.frame_rate()))
                .collect(),
        );
        // Measured: 54.7 cents peak to peak, played 51.5; fading into the cycle a loop
        // earlier played 42.2.
        assert!(
            (played - recorded).abs() < 5.0,
            "{played} against {recorded} cents"
        );
        // And the loop still joins up.
        let join = measure_join(&note, &zone(&fitted, A4), A4, 0.8, &looped, 3).unwrap();
        assert!(join.seamless(), "{join:?}");
    }

    /// A loop from frame 20 to 80 with a 32-frame fade, as ff Bb5's.
    fn long_fade() -> Loop {
        Loop {
            start_frame: 20,
            end_frame: 80,
            start: 0.2,
            end: 0.8,
            cycles: None,
            fade_frames: 32,
            step_cents: 0.0,
        }
    }

    /// How far joining up the pitch `values` (semitones) moves any of them, cents.
    fn bend(values: &[f32]) -> f32 {
        let mut joined = values.to_vec();
        join_ends(&mut joined, &long_fade(), false);
        joined
            .iter()
            .zip(values)
            .map(|(a, b)| 100.0 * (a - b).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_loop_join_bends_a_jittery_pitch_no_more_than_its_jitter() {
        // A steady pitch whose reading at the loop's start jitters 2 cents flat, as a
        // bowed note's do: a single frame's step is no slope to carry over the wrap.
        let mut values = vec![0.0; 100];
        values[20] = -0.02;
        let bend = bend(&values);
        // Measured: the 2-cent step itself; carrying the start's one-frame step as its
        // slope, 3.1 cents, and as the join did over the whole fade, 11.0.
        assert!(bend <= 2.01, "{bend} cents");
    }

    #[test]
    fn a_loop_join_turns_the_pitch_in_its_last_frames_not_its_last_cycle() {
        // A 2.5 Hz vibrato ±10 cents whose loop ends meet at the same pitch, the start
        // falling where the end rises, 3 cents a frame apart.
        let values: Vec<f32> = (0..100)
            .map(|j| 0.1 * (2.0 * std::f32::consts::PI * j as f32 / 40.0).sin())
            .collect();
        let bend = bend(&values);
        // Measured: 1.8 cents; turning the slope over the whole fade, 14.8.
        assert!(bend < 2.5, "{bend} cents");
    }

    #[test]
    fn the_breath_before_the_tone_plays_at_its_level() {
        // 0.12 s of breath noise, 20 dB under the tone, before the note.
        let breath_len = (0.12 * SR) as usize;
        let breath_band = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2000.0,
                q: 1.0,
            },
            gain: 0.05,
        };
        let levels = vec![1.0; breath_len / 441 + 2];
        let mut signal = crate::resynth::noise(&[breath_band], &levels, 441, SR, breath_len, 7);
        signal.extend(Sustained::flute().signal());
        let note = analyse(&signal, SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        let rendered =
            check::render(&zone(&fitted, A4), A4, 0.8, SR, fitted.held, signal.len()).unwrap();
        let render = note.measure_render(&rendered);
        let gain = compare(&note, &render).gain_db;
        let breath: Vec<usize> = (1..breath_len / note.hop - 1)
            .filter(|&j| !note.voiced(j))
            .collect();
        assert!(breath.len() > 5, "{breath:?}");
        let off = breath
            .iter()
            .map(|&j| (render.levels_db[j] + gain - note.levels_db[j]).abs())
            .sum::<f32>()
            / breath.len() as f32;
        // Measured: 0.2 dB off; without raising the amp there, 10.9 dB.
        assert!(off < 3.0, "{off} dB");
    }

    #[test]
    fn a_bows_scratch_at_the_attack_plays_at_its_level() {
        // A bowed note: the flute's, its noise 20 dB louder, with a scratch over its first
        // 0.15 s 20 dB louder still, carrying most of the noise over the sustain.
        let mut flute = Sustained::flute();
        flute.bands[0].gain *= 10.0;
        let scratch = Band {
            gain: 10.0 * flute.bands[0].gain,
            ..flute.bands[0]
        };
        let mut signal = flute.signal();
        let levels: Vec<f32> = (0..signal.len() / 441 + 2)
            .map(|j| if j < 15 { 1.0 } else { 0.0 })
            .collect();
        let burst = crate::resynth::noise(&[scratch], &levels, 441, SR, signal.len(), 9);
        for (s, b) in signal.iter_mut().zip(&burst) {
            *s += b;
        }
        let note = analyse(&signal, SR, 440.0);
        let fitted = fit_sound(&note, A4, &settings()).unwrap();
        let rendered =
            check::render(&zone(&fitted, A4), A4, 0.8, SR, fitted.held, signal.len()).unwrap();
        let noise_db = compare(&note, &note.measure_render(&rendered)).noise_db;
        // Measured: 2.0 dB, the bands' gains at 1 widening them so their skirts lift the
        // octave under the fundamental 6 dB; 3.7 dB with the bands' gains always held for
        // the level to reach 90 % of the sustain's frames, which left the scratch short.
        assert!(noise_db < 2.5, "{noise_db} dB");
    }

    #[test]
    fn a_picks_noise_louder_than_its_tone_plays_at_its_own_level() {
        // A3 plucked, overtone k at 0.2 / k dying away in 3 s, its pick's noise over the
        // first 40 ms louder than the tone, then a faint hiss on to the end.
        let mut signal = plucked(220.0, 0.0, 12, |_| 3.0, 2.0);
        let pick = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 3000.0,
                q: 1.0,
            },
            gain: 3.0,
        };
        let hiss = Band {
            gain: 0.003,
            ..pick
        };
        let frames = signal.len() / 441 + 2;
        let burst: Vec<f32> = (0..frames).map(|j| if j < 4 { 1.0 } else { 0.0 }).collect();
        let len = signal.len();
        let picked = crate::resynth::noise(&[pick], &burst, 441, SR, len, 9);
        let hissed = crate::resynth::noise(&[hiss], &vec![1.0; frames], 441, SR, len, 11);
        let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        let attack = (0.005 * SR) as usize..(0.03 * SR) as usize;
        assert!(rms(&picked[attack.clone()]) > 2.0 * rms(&signal[attack]));
        for ((s, p), h) in signal.iter_mut().zip(&picked).zip(&hissed) {
            *s += p + h;
        }
        let note = analyse(&signal, SR, 220.0);
        let noise_db = |noise_follows_amp| {
            let settings = Settings {
                noise_follows_amp,
                ..settings()
            };
            let fitted = fit_sound(&note, 57, &settings).unwrap();
            let follows = fitted.sound.noise.as_ref().unwrap().follows_amp;
            assert_eq!(follows, noise_follows_amp);
            let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, len).unwrap();
            compare(&note, &note.measure_render(&rendered)).noise_db
        };
        let (own, followed) = (noise_db(false), noise_db(true));
        // Measured: 2.0 dB; 1.9 dB following the amp, band gains up to 16 letting the
        // pick's noise reach its level over the amp (9.8 dB when they stopped at 1). The
        // recording peaks at 2.3, and rendered into the engine's limiter both read 5.0 dB.
        assert!(
            own < check::DECAYING_NOISE_DB,
            "{own} dB, {followed} dB following the amp"
        );
    }

    #[test]
    fn a_bowed_notes_noise_under_its_fundamental_plays_at_its_level() {
        // G4 with bow noise in three humps up high, and louder under its fundamental, the
        // one gap in its octave: three bands can't follow all four.
        let noise = |mode, cutoff_hz, q, gain| Band {
            filter: NoiseFilter { mode, cutoff_hz, q },
            gain,
        };
        let g4 = Sustained {
            f0: 392.0,
            bands: vec![
                noise(FilterMode::BandPass, 2500.0, 2.0, 0.04),
                noise(FilterMode::BandPass, 7000.0, 2.0, 0.03),
                noise(FilterMode::HighPass, 12000.0, 1.0, 0.02),
                noise(FilterMode::LowPass, 200.0, 2.0, 0.1),
            ],
            ..Sustained::flute()
        };
        let signal = g4.signal();
        let note = analyse(&signal, SR, 392.0);
        let fitted = fit_sound(&note, 67, &settings()).unwrap();
        let rendered =
            check::render(&zone(&fitted, 67), 67, 0.8, SR, fitted.held, signal.len()).unwrap();
        let noise_db = compare(&note, &note.measure_render(&rendered)).noise_db;
        // Measured: 1.0 dB; 2.1 dB with the bands fitted point by point alone, which spends
        // them on the many gaps up high and leaves the octave under the fundamental 7 dB
        // short, and as much with gains held within 16 alone, not 1 too.
        assert!(noise_db < 1.5, "{noise_db} dB");
    }

    /// The flute's note with a breath under its pitch, low-passed at 100 Hz, `gain` loud,
    /// rising `swell_db` from start to release; and the noise fitted to it at its own
    /// level over every frame.
    fn breath_under_the_pitch(gain: f32, swell_db: f32) -> (Note, NoiseFit) {
        let flute = Sustained::flute();
        let mut signal = flute.signal();
        let breath = Band {
            filter: NoiseFilter {
                mode: FilterMode::LowPass,
                cutoff_hz: 100.0,
                q: 0.71,
            },
            gain,
        };
        let levels: Vec<f32> = (0..signal.len() / 441 + 2)
            .map(|j| {
                let t = j as f32 * 441.0 / SR;
                10.0_f32.powf(swell_db * ((t / flute.release).min(1.0) - 1.0) / 20.0)
            })
            .collect();
        let breathed = crate::resynth::noise(&[breath], &levels, 441, SR, signal.len(), 13);
        signal.iter_mut().zip(breathed).for_each(|(s, b)| *s += b);
        let note = analyse(&signal, SR, 440.0);
        let n = note.noise.len();
        let fit = fit_noise(&note, n, &vec![1.0; n], 1.0, 3, false).unwrap();
        (note, fit)
    }

    #[test]
    fn a_breath_swelling_under_the_pitch_leaves_the_noise_level_steady() {
        // The noise level's rise over the sustain, from its first 0.1 s to the last before
        // the note is let go at 1.5 s, dB.
        let swell = |gain: f32| {
            let (note, fit) = breath_under_the_pitch(gain, 20.0);
            let start = note.sustain().start;
            let db =
                |frames: std::ops::Range<usize>| mean(frames.map(|j| 20.0 * fit.wanted[j].log10()));
            db(140..150) - db(start..start + 10)
        };
        // A breath swelling 20 dB, against next to none: the noise from the pitch up
        // swells as the flute's does either way.
        let (breathed, plain) = (swell(0.1), swell(1e-5));
        // Measured: 4.9 dB against 4.8; with the breath counted in the level, 11.7.
        assert!(
            (breathed - plain).abs() < 1.0,
            "{breathed} dB against {plain} dB"
        );
    }

    #[test]
    fn the_noise_power_counts_from_the_pitch_up() {
        // A breath under the pitch louder than the noise above it, and next to none.
        let (_, loud) = breath_under_the_pitch(0.1, 0.0);
        let (_, faint) = breath_under_the_pitch(1e-5, 0.0);
        let more = 10.0 * (loud.power / faint.power).log10();
        // Measured: 0.3 dB, what the breath's skirt puts above the pitch; with the breath
        // counted, 9.2.
        assert!(more.abs() < 0.5, "{more} dB");
    }

    #[test]
    fn more_noise_bands_are_kept_only_where_they_come_closer() {
        // The noise measure as estimated with 3 to 8 bands, dB.
        let errors = [2.0, 1.2, 0.95, 0.97, 0.92, 0.9];
        let fit = |count: usize| (errors[count - 3], count);
        // 5 bands come within 0.1 dB of 8's; 4 don't.
        assert_eq!(fewest_bands(8, fit).1, 5);
        assert_eq!(fewest_bands(4, fit).1, 4);
        // Fewer than 3 where the manifest allows no more.
        assert_eq!(fewest_bands(2, |count| (0.0, count)).1, 2);
    }

    #[test]
    fn a_hits_noise_darkening_as_it_rings_plays_darkening_with_bands_at_their_own_levels() {
        // Two modes, and noise under 1 kHz falling 60 dB in 4 s and over 5 kHz in 1 s.
        let mut signal = drum(&[(300.0, 1.5), (520.0, 1.0)], 2.0);
        let len = signal.len();
        let falling = |seconds: f32| -> Vec<f32> {
            (0..len / 441 + 2)
                .map(|j| {
                    let t = j as f32 * 441.0 / SR - 0.02;
                    if t < 0.0 {
                        0.0
                    } else {
                        10.0_f32.powf(-3.0 * t / seconds)
                    }
                })
                .collect()
        };
        let band = |mode, cutoff_hz| Band {
            filter: NoiseFilter {
                mode,
                cutoff_hz,
                q: 0.71,
            },
            gain: 0.05,
        };
        let low = band(FilterMode::LowPass, 1_000.0);
        let high = band(FilterMode::HighPass, 5_000.0);
        let low = crate::resynth::noise(&[low], &falling(4.0), 441, SR, len, 3);
        let high = crate::resynth::noise(&[high], &falling(1.0), 441, SR, len, 5);
        for ((s, l), h) in signal.iter_mut().zip(&low).zip(&high) {
            *s += l + h;
        }
        let note = analyse_unpitched(&signal, SR, 2);
        // The noise's power over 4 kHz against under 1 kHz in frame `j`, dB.
        let tilt = |n: &Note, j: usize| {
            let power = |lo: f32, hi: f32| -> f32 {
                (n.noise_freqs.iter().zip(&n.noise[j]))
                    .filter(|&(&f, _)| (lo..hi).contains(&f))
                    .map(|(_, &d)| d)
                    .sum()
            };
            db_power(power(4_000.0, 16_000.0) / power(100.0, 1_000.0))
        };
        let off = |band_levels| {
            let settings = Settings {
                noise_band_levels: band_levels,
                ..settings()
            };
            let fitted = fit_sound(&note, 49, &settings).unwrap();
            let rendered = check::render(&zone(&fitted, 49), 49, 0.8, SR, None, len).unwrap();
            let render = note.measure_render(&rendered);
            mean(
                note.sustain()
                    .map(|j| (tilt(&render, j) - tilt(&note, j)).abs()),
            )
        };
        let (own, one) = (off(true), off(false));
        // Measured: 2.2 dB off over the sustain; under one level, 6.6 dB.
        assert!(own < 3.0 && one > 5.0, "{own} dB, {one} dB under one level");
    }

    #[test]
    fn a_string_measured_harmonic_becomes_partials_only_if_its_strings_are_stretched() {
        // A3 measured harmonic, as some quiet piano and guitar notes are, overtone k dying
        // away in 4 / √k seconds: keyframes alone, unless the manifest says its strings
        // are stretched.
        let decay = |k: usize| 4.0 / (k as f32).sqrt();
        let signal = plucked(220.0, 0.0, 12, decay, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let plain = fit_sound(&note, 57, &settings()).unwrap();
        assert!(plain.sound.partials.is_none());
        let stretched = Settings {
            stretched: true,
            ..settings()
        };
        let fitted = fit_sound(&note, 57, &stretched).unwrap();
        assert_eq!(fitted.sound.partials.as_ref().unwrap().partials().len(), 12);
        // Rendered, each overtone dies away at its own speed.
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
        let measured = note.measure_render(&rendered);
        let fr = measured.frame_rate();
        for k in [1, 4, 8] {
            let db = |j: usize| 20.0 * measured.overtones.amps[j][k - 1].log10();
            let (from, to) = ((0.3 * fr) as usize, (1.3 * fr) as usize);
            let fall = db(from) - db(to);
            let truth = 60.0 / decay(k);
            assert!(
                (fall / truth - 1.0).abs() < 0.1,
                "overtone {k}: {fall} dB/s against {truth}"
            );
        }
    }

    #[test]
    fn a_stretched_string_becomes_partials_decaying_at_their_own_speeds() {
        // A3 stretched as a piano string, overtone k dying away in 4 / √k seconds.
        let stretch = 4e-4;
        let decay = |k: usize| 4.0 / (k as f32).sqrt();
        let signal = plucked(220.0, stretch, 12, decay, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        assert_eq!(fitted.hold, Hold::Ring);
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        assert_eq!(partials.len(), 12);
        for (k, p) in (1..).zip(partials) {
            let ratio = overtone_freq(k, 1.0, stretch);
            let cents = pitch::cents(p.ratio, ratio);
            assert!(cents.abs() < 1.0, "partial {k}: {p:?}, {cents} cents");
        }
        // Rendered, each overtone dies away at its own speed.
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
        let measured = note.measure_render(&rendered);
        let fr = measured.frame_rate();
        for k in [1, 4, 8] {
            let db = |j: usize| 20.0 * measured.overtones.amps[j][k - 1].log10();
            let (from, to) = ((0.3 * fr) as usize, (1.3 * fr) as usize);
            let fall = (db(from) - db(to)) / 1.0;
            let truth = 60.0 / decay(k);
            // Measured: 6.6 %, 0.0 % and 0.0 % off.
            assert!(
                (fall / truth - 1.0).abs() < 0.1,
                "overtone {k}: {fall} dB/s against {truth}"
            );
        }
        let check = Check {
            measures: compare(&note, &measured),
            decaying: true,
            unpitched: false,
            balance_db: f32::NAN,
        };
        // Measured: 0.9 dB.
        assert!(check.overtones_met(), "{:?}", check.measures);
        // One attack and one decay each follow these overtones exactly (measured 0.001 dB).
        assert!(fitted.partial_error_db < 0.1, "{}", fitted.partial_error_db);
    }

    #[test]
    fn a_fall_in_two_stages_is_fitted_with_its_knee_and_a_straight_one_without() {
        // 40 dB/s to the knee at 0.5 s, then 10 dB/s; a 0.5 dB ripple over both.
        let ripple = |i: usize| 0.5 * (i as f32 * 2.3).sin();
        let times = (10..400).map(|i| (i, i as f32 / 200.0));
        let bent: Vec<(f32, f32)> = times
            .clone()
            .map(|(i, t)| {
                (
                    t,
                    -40.0 * t.min(0.5) - 10.0 * (t - 0.5).max(0.0) + ripple(i),
                )
            })
            .collect();
        let fall = fall_fit(&bent, 0.05).unwrap();
        let (t_knee, slope2) = fall.second.unwrap();
        assert!((t_knee - 0.5).abs() <= 0.02, "{fall:?}");
        assert!((fall.slope / -40.0 - 1.0).abs() < 0.02, "{fall:?}");
        assert!((slope2 / -10.0 - 1.0).abs() < 0.02, "{fall:?}");
        assert!((fall.level + 2.0).abs() < 0.2, "{fall:?}");

        let straight: Vec<(f32, f32)> = times.map(|(i, t)| (t, -25.0 * t + ripple(i))).collect();
        let fall = fall_fit(&straight, 0.05).unwrap();
        assert!(fall.second.is_none(), "{fall:?}");
        assert!((fall.slope / -25.0 - 1.0).abs() < 0.01, "{fall:?}");
    }

    #[test]
    fn a_string_dying_away_in_two_stages_becomes_partials_with_knees() {
        // A3 as a piano string: each odd overtone k falls 60 dB in 2 / √k s to its knee
        // 20 dB down, then 60 dB in 10 / √k s, its aftersound; each even one 60 dB in
        // 8 / √k s throughout, so the partials' shared level can't carry the knees.
        let db_to_np = std::f64::consts::LN_10 / 20.0;
        let stages = |k: usize| {
            let root = (k as f64).sqrt();
            if k.is_multiple_of(2) {
                let rate = 1000.0_f64.ln() / (8.0 / root);
                return (rate, f64::INFINITY, rate);
            }
            let rate = 1000.0_f64.ln() / (2.0 / root);
            (
                rate,
                20.0 * db_to_np / rate,
                1000.0_f64.ln() / (10.0 / root),
            )
        };
        let fall = |k: usize, t: f64| {
            let (rate, t_knee, rate2) = stages(k);
            rate * t.min(t_knee) + rate2 * (t - t_knee).max(0.0)
        };
        let signal = struck(220.0, 4e-4, 12, fall, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        assert_eq!(partials.len(), 12);
        // Measured: all 6 odd overtones get a knee, no even one.
        let knees = |odd: usize| {
            (1..)
                .zip(partials)
                .filter(|(k, p)| k % 2 == odd && p.knee.is_some())
                .count()
        };
        assert!(knees(1) >= 4 && knees(0) == 0, "{partials:?}");

        // Rendered, the 3rd and 5th overtones fall at their first rate before their knee
        // and at their second after it. (Measured: 2.8 % and 3.7 % slow before, 6.1 % fast
        // and 2.7 % slow after; with one decay each, 40 % and 52 % slow before, 2.8 and
        // 2.2 times too fast after.)
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
        let measured = note.measure_render(&rendered);
        let fr = f64::from(measured.frame_rate());
        for k in [3, 5] {
            let db = |t: f64| {
                f64::from(20.0 * measured.overtones.amps[(t * fr) as usize][k - 1].log10())
            };
            let (rate, t_knee, rate2) = stages(k);
            let slope = |a: f64, b: f64| (db(a) - db(b)) / (b - a) * db_to_np;
            let first = slope(0.05, t_knee - 0.05) / rate;
            let second = slope(t_knee + 0.1, 1.8) / rate2;
            assert!(
                (first - 1.0).abs() < 0.06,
                "overtone {k}: {first} of its first rate"
            );
            assert!(
                (second - 1.0).abs() < 0.1,
                "overtone {k}: {second} of its second rate"
            );
        }
        let check = Check {
            measures: compare(&note, &measured),
            decaying: true,
            unpitched: false,
            balance_db: f32::NAN,
        };
        // Measured: 0.22 dB, and the partials' shape alone 0.03 dB (1.10 and 1.02 dB with
        // one decay each).
        assert!(check.measures.overtones_db < 0.4, "{:?}", check.measures);
        assert!(fitted.partial_error_db < 0.1, "{}", fitted.partial_error_db);
    }

    /// The overtones of [`beating_string`] that beat: each overtone, how far above it its
    /// second sine is (Hz), that sine's level against the first's, the seconds it takes
    /// to fall 60 dB, and how far ahead of the first it starts (turns).
    const BEATS: [(usize, f32, f32, f32, f32); 2] =
        [(3, 1.5, 0.6, 6.0, 0.25), (5, 2.5, 0.5, 3.0, 0.0)];

    /// A3 stretched as a piano string, overtone k dying away 60 dB in 4 / √k s, some
    /// beating ([`BEATS`]), 2 s long.
    fn beating_string() -> Vec<f32> {
        let mut signal = plucked(220.0, 4e-4, 12, |k| 4.0 / (k as f32).sqrt(), 2.0);
        for (k, hz, depth, decay, phase) in BEATS {
            let freq = f64::from(overtone_freq(k, 220.0, 4e-4) + hz);
            let rate = 1000.0_f64.ln() / f64::from(decay);
            for (i, s) in signal.iter_mut().enumerate() {
                let t = i as f64 / f64::from(SR);
                let level =
                    0.2 / k as f64 * f64::from(depth) * (t / 0.005).min(1.0) * (-rate * t).exp();
                *s += (level * (TAU * (freq * t + f64::from(phase))).sin()) as f32;
            }
        }
        signal
    }

    #[test]
    fn overtones_that_beat_become_partials_with_their_beats() {
        let signal = beating_string();
        let note = analyse(&signal, SR, 220.0);
        let beating = Settings {
            beats: true,
            ..settings()
        };
        let fitted = fit_sound(&note, 57, &beating).unwrap();
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        assert_eq!(partials.len(), 12);
        for (k, hz, depth, decay, phase) in BEATS {
            let p = partials[k - 1];
            let beat = p.beat.unwrap_or_else(|| panic!("overtone {k}: {p:?}"));
            assert!((beat.hz - hz).abs() < 0.05, "overtone {k}: {p:?}");
            assert!((beat.depth - depth).abs() < 0.05, "overtone {k}: {p:?}");
            // The partials' decays are against their shared level, as are the beats': the
            // beat falls as much slower than its partial, dB a second, as in the signal.
            let slower = 60.0 / p.decay - 60.0 / beat.decay;
            let want = 60.0 / (4.0 / (k as f32).sqrt()) - 60.0 / decay;
            assert!(
                (slower - want).abs() < 1.0,
                "overtone {k}: {beat:?}, {slower} dB/s"
            );
            let off = (beat.phase / 360.0 - phase + 0.5).rem_euclid(1.0) - 0.5;
            assert!(off.abs() < 0.05, "overtone {k}: {beat:?}");
        }
        // An overtone without a beat gets none.
        let others = (1..).zip(partials).filter(|(k, _)| ![3, 5].contains(k));
        assert!(
            others.clone().all(|(_, p)| p.beat.is_none()),
            "{partials:?}"
        );

        // Rendered, the overtones that beat come far closer than without beats.
        let error = |fitted: &Fitted| {
            let rendered =
                check::render(&zone(fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
            compare(&note, &note.measure_render(&rendered)).overtone_errors
        };
        let plain = fit_sound(&note, 57, &settings()).unwrap();
        let (with, without) = (error(&fitted), error(&plain));
        for (k, ..) in BEATS {
            let mean = |e: &[(f32, usize)]| e[k - 1].0 / e[k - 1].1 as f32;
            assert!(
                mean(&with) < 1.0 && mean(&without) > 2.0,
                "overtone {k}: {} dB with beats, {} without",
                mean(&with),
                mean(&without)
            );
        }
    }

    #[test]
    fn a_weak_overtone_counted_as_the_note_dies_away_becomes_a_partial() {
        // A3 stretched as a piano string, its 4 overtones dying away 60 dB in 0.5 s, and
        // its 8th, 22 cents sharp, held 55 dB under the fundamental's peak: far under the
        // strongest on average, but within the measure's range once the rest have fallen.
        // Its 9th sounds as loud for 30 ms only, a blip with no decay to fit.
        let mut signal = plucked(220.0, 4e-4, 4, |_| 0.5, 1.0);
        let (eighth, ninth) = (
            crate::spectrum::overtone_freq(8, 220.0, 4e-4),
            crate::spectrum::overtone_freq(9, 220.0, 4e-4),
        );
        let sine = |f: f32, i: usize| (std::f32::consts::TAU * (f * i as f32 / SR).fract()).sin();
        let blip = (0.25 * SR) as usize..(0.28 * SR) as usize;
        for (i, s) in signal.iter_mut().enumerate() {
            *s += 3.6e-4 * sine(eighth, i);
            if blip.contains(&i) {
                *s += 3.6e-4 * sine(ninth, i);
            }
        }
        let note = analyse(&signal, SR, 220.0);
        let frames: Vec<usize> = (0..note.levels_db.len())
            .filter(|&j| note.levels_db[j] >= note.floor_db() && note.voiced(j))
            .collect();
        assert_eq!(
            partial_overtones(&note, &frames, 32, false),
            [0, 1, 2, 3, 7]
        );
    }

    #[test]
    fn an_overtone_swelling_again_leaves_the_note_as_loud() {
        // A3, overtone k dying away 60 dB in 4 / √k s, except the 6th: 30 dB in its first
        // 0.5 s, then swelling 10 dB a second, as a string's two planes of vibration trade.
        let np = 10.0_f64.ln() / 20.0;
        let fall = |k: usize, t: f64| {
            if k == 6 {
                60.0 * np * t.min(0.5) - 10.0 * np * (t - 0.5).max(0.0)
            } else {
                1000.0_f64.ln() / (4.0 / (k as f64).sqrt()) * t
            }
        };
        let signal = struck(220.0, 4e-4, 12, fall, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
        let peak = |s: &[f32]| 20.0 * s.iter().fold(0.0_f32, |m, x| m.max(x.abs())).log10();
        // At amp 1 it peaks as loud as the recording: measured −7.0 against −7.2 dBFS. With
        // the swell's rise moved into the shared level for the whole note, −14.6.
        let (rendered, recorded) = (peak(&rendered), peak(&signal));
        assert!(
            (rendered - recorded).abs() < 2.0,
            "{rendered} against {recorded} dBFS"
        );
    }

    #[test]
    fn overtones_left_to_the_keyframes_die_away_at_their_own_level() {
        // A3 stretched as a piano string, overtone k dying away in 4 / √k seconds, with
        // only 4 partials: overtones 5–12, which the keyframes play, die away faster than
        // the partials, so no one share of the partials' level follows them.
        let decay = |k: usize| 4.0 / (k as f32).sqrt();
        let signal = plucked(220.0, 4e-4, 12, decay, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let fitted = fit_sound(
            &note,
            57,
            &Settings {
                partials: 4,
                ..settings()
            },
        )
        .unwrap();
        assert_eq!(fitted.partials, [0, 1, 2, 3]);
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
        let measures = compare(&note, &note.measure_render(&rendered));
        let (sum, count) = measures.overtone_errors[4..]
            .iter()
            .fold((0.0, 0), |(s, c), &(e, n)| (s + e, c + n));
        // At the keyframes' median share of an amp carrying the partials (until T7.5),
        // 6.5 dB.
        let keyframes_db = sum / count as f32;
        assert!(keyframes_db < 2.0, "{keyframes_db} dB, {measures:?}");
    }

    #[test]
    fn a_higher_share_or_the_partials_carried_plays_louder_at_full_amp() {
        // The same string: carried at the keyframes' least share, its loudest point plays
        // far under full scale; a higher share, or the partials carried, plays louder,
        // the partials at the cost of the keyframes' own decay.
        let decay = |k: usize| 4.0 / (k as f32).sqrt();
        let signal = plucked(220.0, 4e-4, 12, decay, 2.0);
        let note = analyse(&signal, SR, 220.0);
        let played = |carrier| {
            let settings = Settings {
                partials: 4,
                carrier,
                ..settings()
            };
            let fitted = fit_sound(&note, 57, &settings).unwrap();
            let rendered =
                check::render(&zone(&fitted, 57), 57, 1.0, SR, None, signal.len()).unwrap();
            let peak = rendered.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            let measures = compare(&note, &note.measure_render(&rendered));
            let (sum, count) = measures.overtone_errors[4..]
                .iter()
                .fold((0.0, 0), |(s, c), &(e, n)| (s + e, c + n));
            (
                fitted.sound.tone_gain,
                20.0 * peak.log10(),
                sum / count as f32,
            )
        };
        let least = played(Carrier::Keyframes(0.0));
        let tenth = played(Carrier::Keyframes(0.1));
        let partials = played(Carrier::Partials);
        assert!(tenth.0 > least.0, "{least:?} {tenth:?}");
        assert!(tenth.1 > least.1 + 1.0, "{least:?} {tenth:?}");
        assert!(partials.1 > least.1 + 1.0, "{least:?} {partials:?}");
        assert!(partials.2 > least.2 + 2.0, "{least:?} {partials:?}");
        // A level of their own (#162): the keyframes follow their decay as closely as at
        // their least share, and the note plays as loud as with the partials carried.
        let own = played(Carrier::Own);
        assert!(own.1 > partials.1 - 1.0, "{partials:?} {own:?}");
        assert!(own.2 < least.2 + 0.5, "{least:?} {own:?}");
    }

    #[test]
    fn a_string_with_one_beating_overtone_keeps_the_others_on_their_own_decays() {
        // A3 stretched as a guitar string, overtone k at 0.2 / k dying away in 4 / √k
        // seconds, except the third: it dies away slowest (20 s) and beats at 1.5 Hz, as
        // a string's two planes of vibration do, dipping 14 dB each beat.
        let (stretch, f0) = (1e-4, 220.0);
        let len = (2.0 * SR) as usize;
        let signal: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                (1..=12)
                    .map(|k| {
                        let (decay, beat) = if k == 3 {
                            (20.0, 0.6 + 0.4 * (std::f32::consts::TAU * 1.5 * t).cos())
                        } else {
                            (4.0 / (k as f32).sqrt(), 1.0)
                        };
                        let level = 0.2 / k as f32 * 10.0_f32.powf(-3.0 * t / decay) * beat;
                        let freq = overtone_freq(k, f0, stretch);
                        (t / 0.005).min(1.0) * level * (std::f32::consts::TAU * freq * t).sin()
                    })
                    .sum()
            })
            .collect();
        let note = analyse(&signal, SR, f0);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        assert_eq!(fitted.partials.len(), 12);
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, len).unwrap();
        let measures = compare(&note, &note.measure_render(&rendered));
        // Measured: overtones 1.0 dB, level 1.0 dB (the beat itself plays steady); fitted
        // against the beating overtone alone, as T7.1 did, 5.5 dB and 2.8 dB.
        assert!(measures.overtones_db < 2.0, "{measures:?}");
        assert!(measures.level_db < 1.5, "{measures:?}");
        // The beating overtone carries the most error (measured 4.0 dB, the rest under
        // 0.4), and the partials' shape alone, their shared level exact, misses by more
        // than a plain decay's (0.21 dB, a knee taking up part of a beat; 0.64 with one
        // decay each, before M8).
        let mean = |(sum, count): (f32, usize)| sum / count.max(1) as f32;
        let worst = (0..measures.overtone_errors.len())
            .max_by(|&a, &b| {
                mean(measures.overtone_errors[a]).total_cmp(&mean(measures.overtone_errors[b]))
            })
            .unwrap();
        assert_eq!(worst, 2, "{:?}", measures.overtone_errors);
        assert!(
            fitted.partial_error_db > 0.15,
            "{}",
            fitted.partial_error_db
        );
    }

    #[test]
    fn a_string_off_the_stretch_law_keeps_its_pitch() {
        // A3, overtone k at 0.2 / k dying away in 4 / √k seconds, stretched as k·(1 +
        // 0.002·k) rather than as k·√(1 + B·k²): its upper overtones lie a few cents off
        // the stretch the analysis fits, as a real string's can.
        let (f0, len) = (220.0, (2.0 * SR) as usize);
        let signal: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                (1..=12)
                    .map(|k| {
                        let k = k as f32;
                        let freq = k * f0 * (1.0 + 0.002 * k);
                        let level = 0.2 / k * 10.0_f32.powf(-3.0 * t * k.sqrt() / 4.0);
                        (t / 0.005).min(1.0) * level * (std::f32::consts::TAU * freq * t).sin()
                    })
                    .sum()
            })
            .collect();
        let note = analyse(&signal, SR, f0);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        // Each partial sits on the stretch fitted, which the pitch is measured through;
        // at their own measured places, overtones 3–10 were 2–7 cents off it.
        let Tracking::Harmonic { stretch } = note.tracking else {
            panic!("{:?}", note.tracking);
        };
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        assert_eq!(partials.len(), 12);
        for (k, p) in (1..).zip(partials) {
            let cents = pitch::cents(p.ratio, overtone_freq(k, 1.0, stretch));
            assert!(cents.abs() < 0.01, "partial {k}: {cents} cents");
        }
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, len).unwrap();
        let measures = compare(&note, &note.measure_render(&rendered));
        // Measured: 0.7 cents.
        assert!(measures.pitch_cents.abs() < 1.0, "{measures:?}");
    }

    #[test]
    fn a_string_after_a_lead_in_plays_as_loud_as_without_it() {
        // A3 stretched as a guitar string, overtone k at 0.2 / k dying away in 4 / √k
        // seconds but the tenth, in 0.1 s; once as recorded, once after 0.1 s of silence.
        let decay = |k: usize| {
            if k == 10 {
                0.1
            } else {
                4.0 / (k as f32).sqrt()
            }
        };
        let pluck = plucked(220.0, 1e-4, 12, decay, 2.0);
        let gain_db = |lead: f32| {
            let mut signal = vec![0.0; (lead * SR) as usize];
            signal.extend(&pluck);
            let note = analyse(&signal, SR, 220.0);
            let fitted = fit_sound(&note, 57, &settings()).unwrap();
            let rendered =
                check::render(&zone(&fitted, 57), 57, 0.8, SR, None, signal.len()).unwrap();
            compare(&note, &note.measure_render(&rendered)).gain_db
        };
        let (plain, late) = (gain_db(0.0), gain_db(0.1));
        // Measured: −1.0 dB and −1.1 dB; with its decay from the note's start, the tenth
        // overtone's gain came out 33 dB over the others, and the note 33 dB quieter.
        assert!((late - plain).abs() < 3.0, "{plain} dB, {late} dB");
    }

    #[test]
    fn a_string_whose_pitch_is_read_late_plays_its_partials_from_where_it_is_first_heard() {
        // A3 stretched as a guitar string, overtone k dying away in 4 / √k s, its pitch read
        // only from 0.3 s on, as a low piano string's is under its hammer (#162).
        let pluck = plucked(220.0, 1e-4, 12, |k| 4.0 / (k as f32).sqrt(), 2.0);
        let mut note = analyse(&pluck, SR, 220.0);
        let late = (0.3 * note.frame_rate()) as usize;
        note.f0[..late].fill(None);
        let fitted = fit_sound(&note, 57, &settings()).unwrap();
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        assert!(partials.iter().all(|p| p.attack < 0.05), "{partials:?}");
        let rendered = check::render(&zone(&fitted, 57), 57, 0.8, SR, None, pluck.len()).unwrap();
        let m = compare(&note, &note.measure_render(&rendered));
        let head = crate::measure::mean(
            (m.level_errors.iter())
                .filter(|(t, _)| *t < 0.3)
                .map(|(_, e)| *e),
        );
        // Measured: +0.9 dB; rising from silence until 0.3 s, they played those frames
        // 7.0 dB quiet.
        assert!(head.abs() < 2.0, "{head} dB");
    }

    #[test]
    fn a_drums_modes_become_partials_and_it_plays_once() {
        let modes = [(150.0, 0.4), (240.0, 0.25), (330.0, 0.2), (450.0, 0.15)];
        let signal = drum(&modes, 0.6);
        let note = analyse_unpitched(&signal, SR, 8);
        let crate::analysis::Tracking::Modes(found) = &note.tracking else {
            panic!("{:?}", note.tracking);
        };
        let mut found = found.clone();
        found.sort_by(f32::total_cmp);
        assert_eq!(found.len(), 4, "{found:?}");
        for (f, (m, _)) in found.iter().zip(modes) {
            assert!((f / m - 1.0).abs() < 0.01, "{found:?}");
        }
        let fitted = fit_sound(&note, 45, &settings()).unwrap();
        assert_eq!(fitted.hold, Hold::Once);
        assert_eq!(fitted.sound.tone_gain, 0.0);
        let mut zone = zone(&fitted, 45);
        zone.fixed_pitch = true;
        // Any key plays the drum at its own pitch.
        let rendered = check::render(&zone, 50, 0.8, SR, Some(0.05), signal.len()).unwrap();
        let measured = note.measure_render(&rendered);
        let fr = measured.frame_rate();
        let levels = levels_db(&rendered, measured.hop);
        assert!(levels.iter().copied().fold(f32::MIN, f32::max) > -40.0);
        for (i, &(_, decay)) in modes.iter().enumerate() {
            let k = note_mode(&note, modes[i].0);
            let db = |j: usize| 20.0 * measured.overtones.amps[j][k].log10();
            let (from, to) = ((0.08 * fr) as usize, (0.18 * fr) as usize);
            let fall = (db(from) - db(to)) / 0.1;
            let truth = 60.0 / decay;
            // Measured: 0.0 %, 3.5 %, 5.4 % and 9.5 % slower than the truth.
            assert!(
                (fall / truth - 1.0).abs() < 0.15,
                "mode {i}: {fall} against {truth}"
            );
        }
    }

    #[test]
    fn a_beat_outlasting_its_partial_keeps_their_sum_finite_over_a_long_note() {
        // The beat at half the partial's level, falling 100 dB a second slower: 20 s on it
        // is 1994 dB over it, past f32, and their sum is the beat's level alone.
        let decay = Decay {
            attack: 0.0,
            gain_db: 0.0,
            slope: -100.0,
            second: None,
            one: (0.0, -100.0),
            beat: Some(BeatFit {
                depth: 0.5,
                slope: 0.0,
                hz: 1.0,
                phase: 0.25,
            }),
        };
        let at = decay.at(20.0);
        assert!((at - 20.0 * 0.5_f32.log10()).abs() < 0.01, "{at} dB");
    }

    #[test]
    fn a_drum_mode_beating_with_a_close_one_becomes_a_partial_with_a_beat() {
        // Struck after 20 ms: 150 Hz and 330 Hz, each falling 60 dB in 1 s, and a sine 4 Hz
        // above 330 Hz at 0.6 of its level, falling with it: too close to be told apart, so
        // measured as one mode that beats 4 times a second.
        let mut signal = drum(&[(150.0, 1.0), (330.0, 1.0)], 1.2);
        let rate = 1000.0_f64.ln();
        let start = (0.02 * SR) as usize;
        for (i, s) in signal.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f64 / f64::from(SR);
            let level = 0.15 * 0.6 * (t / 0.002).min(1.0) * (-rate * t).exp();
            *s += (level * (TAU * 334.0 * t).sin()) as f32;
        }
        let note = analyse_unpitched(&signal, SR, 8);
        let k = note_mode(&note, 330.0);
        let beating = Settings {
            beats: true,
            ..settings()
        };
        let fitted = fit_sound(&note, 45, &beating).unwrap();
        let place = fitted.partials.iter().position(|&m| m == k).unwrap();
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        let beat = partials[place]
            .beat
            .unwrap_or_else(|| panic!("{partials:?}"));
        assert!((beat.hz - 4.0).abs() < 0.2, "{beat:?}");
        assert!((beat.depth - 0.6).abs() < 0.15, "{beat:?}");
        let other = fitted.partials.iter().position(|&m| m != k).unwrap();
        assert_eq!(partials[other].beat, None, "{partials:?}");

        // Rendered, the mode comes closer than without its beat.
        let error = |fitted: &Fitted| {
            let mut zone = zone(fitted, 45);
            zone.fixed_pitch = true;
            let rendered = check::render(&zone, 45, 0.8, SR, None, signal.len()).unwrap();
            let e = compare(&note, &note.measure_render(&rendered)).overtone_errors[k];
            e.0 / e.1 as f32
        };
        let plain = fit_sound(&note, 45, &settings()).unwrap();
        let (with, without) = (error(&fitted), error(&plain));
        assert!(
            with < 0.5 * without,
            "{with} dB with its beat, {without} without"
        );
    }

    #[test]
    fn a_drum_mode_dying_away_in_two_stages_becomes_a_partial_with_a_knee() {
        // Struck after 20 ms: 150 Hz falls 60 dB in 0.4 s to its knee 24 dB down (at
        // 0.16 s), then 60 dB in 1.2 s; 330 Hz falls 60 dB in 0.5 s throughout.
        let (rate, knee, rate2) = (
            1000.0_f64.ln() / 0.4,
            24.0 / 20.0 * 10.0_f64.ln(),
            1000.0_f64.ln() / 1.2,
        );
        let start = (0.02 * SR) as usize;
        let signal: Vec<f32> = (0..(0.8 * SR) as usize)
            .map(|i| {
                let t = i.saturating_sub(start) as f64 / f64::from(SR);
                let attack = if i < start { 0.0 } else { (t / 0.002).min(1.0) };
                let fall = (rate * t).min(knee + rate2 * (t - knee / rate).max(0.0));
                let low = 0.3 * (-fall).exp() * (TAU * 150.0 * t).sin();
                let high = 0.15 * (-1000.0_f64.ln() / 0.5 * t).exp() * (TAU * 330.0 * t).sin();
                (attack * (low + high)) as f32
            })
            .collect();
        let note = analyse_unpitched(&signal, SR, 2);
        let fitted = fit_sound(&note, 45, &settings()).unwrap();
        let partials = fitted.sound.partials.as_ref().unwrap().partials();
        let at = |freq: f64| {
            partials
                .iter()
                .find(|p| (f64::from(p.ratio) * key_freq(45) / freq - 1.0).abs() < 0.02)
                .unwrap()
        };
        // Measured: decay 0.419 s, knee 23.6 dB, decay 2 1.21 s; the other, one decay.
        let two = at(150.0);
        let (knee, decay2) = (two.knee.unwrap(), two.decay2.unwrap());
        assert!((two.decay / 0.4 - 1.0).abs() < 0.08, "{two:?}");
        assert!((knee - 24.0).abs() < 2.0, "{two:?}");
        assert!((decay2 / 1.2 - 1.0).abs() < 0.05, "{two:?}");
        let one = at(330.0);
        assert!(
            one.knee.is_none() && (one.decay / 0.5 - 1.0).abs() < 0.05,
            "{one:?}"
        );
    }

    #[test]
    fn what_a_drums_partials_put_in_its_noise_bands_is_measured_and_can_be_left_out() {
        // One decaying mode, a quick one, whose spread fills the bands around it.
        let (freq, decay) = (300.0, 0.08);
        let signal = drum(&[(freq, decay)], 0.5);
        let note = analyse_unpitched(&signal, SR, 1);
        let partial = Partial {
            ratio: freq / key_freq(45) as f32,
            gain: 0.3,
            attack: 0.002,
            decay,
            knee: None,
            decay2: None,
            beat: None,
        };
        let frames = note.levels_db.len();
        let leaked = partials_in_noise(&note, 45, &[partial], &vec![1.0; frames]);
        let sum = |noise: &[Vec<f32>]| -> f32 { noise[..frames].iter().flatten().sum() };
        let left: Vec<Vec<f32>> = (note.noise.iter().zip(&leaked))
            .map(|(n, l)| n.iter().zip(l).map(|(n, l)| (n - l).max(0.0)).collect())
            .collect();
        // Measured: −26 dB.
        let rest_db = 10.0 * (sum(&left) / sum(&note.noise)).log10();
        assert!(rest_db < -15.0, "{rest_db} dB");

        // A fit may take its noise from what is left.
        let noise = |noise_past_partials| {
            let settings = Settings {
                noise_past_partials,
                ..settings()
            };
            fit_sound(&note, 45, &settings).unwrap().sound.noise
        };
        assert_ne!(noise(false), noise(true));
    }

    #[test]
    fn a_drum_is_measured_and_fitted_down_to_its_recordings_background_not_through_it() {
        // A drum, and the room's hiss 30 dB under its loudest, on into the next second.
        let modes = [(150.0, 0.4), (240.0, 0.25), (330.0, 0.2)];
        let hit = drum(&modes, 1.5);
        let hop = crate::analysis::hop(SR);
        let hiss = crate::noise::Band {
            filter: synth_core::instrument::NoiseFilter {
                mode: FilterMode::HighPass,
                cutoff_hz: 200.0,
                q: 0.71,
            },
            gain: 1.0,
        };
        let hiss = crate::resynth::noise(&[hiss], &[1.0, 1.0], hit.len(), SR, hit.len(), 7);
        let loudest = levels_db(&hit, hop).into_iter().fold(f32::MIN, f32::max);
        let gain = 10.0_f32.powf((loudest - 30.0 - level_db(&hiss, 0.0, 1.5)) / 20.0);
        let signal: Vec<f32> = hit.iter().zip(&hiss).map(|(h, n)| h + gain * n).collect();

        // The measures stop 10 dB over the hiss; a pitched note's go 40 dB down.
        let note = analyse_unpitched(&signal, SR, 8);
        let over = note.floor_db() - note.peak_db();
        assert!((over + 20.0).abs() < 2.0, "{over} dB");
        let flute = analyse(&Sustained::flute().signal(), SR, 440.0);
        assert_eq!(flute.floor_db(), flute.peak_db() - RANGE_DB);

        // The drum fades on under the hiss rather than playing it.
        let fitted = fit_sound(&note, 45, &settings()).unwrap();
        let rendered = check::render(&zone(&fitted, 45), 45, 0.8, SR, None, signal.len()).unwrap();
        let fall = level_db(&rendered, 1.3, 1.45)
            - levels_db(&rendered, hop)
                .into_iter()
                .fold(f32::MIN, f32::max);
        // Measured: −60 dB.
        assert!(fall < -45.0, "{fall} dB");
    }

    /// The place among the note's modes of the one nearest `freq`.
    fn note_mode(note: &Note, freq: f32) -> usize {
        let crate::analysis::Tracking::Modes(modes) = &note.tracking else {
            unreachable!()
        };
        (0..modes.len())
            .min_by(|&a, &b| (modes[a] - freq).abs().total_cmp(&(modes[b] - freq).abs()))
            .unwrap()
    }
}
