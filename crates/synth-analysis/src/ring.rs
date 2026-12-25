//! The ringing instruments' spike (T19.7, #59): how uneven the guitar's and piano's notes
//! are from key to key, in each dynamic. Their notes ring, so they are mostly attack and
//! decay: each note is measured at its level, how bright it starts, how fast each overtone
//! falls, and the noise of its attack.
//!
//! Its zones made from the curves alone (T19.10, [`laid`] with `made`) are the build's for
//! a made manifest (T19.11, [`crate::manifest::Manifest::made`]); `synth-analyze ring`
//! compares them with today's and writes the blind kits.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::analysis::{Note, Tracking, analyse, key_name, levels_db, median};
use crate::audio;
use crate::build::{Planned, Recorded, gather, measure_note, parallel, plan, scale_sound};
use crate::check;
use crate::envelopes;
use crate::manifest::Manifest;
use crate::measure::{mean, spectrum_difference_db};
use crate::model::{Groups, Measured, Model, delta, retimbre};
use crate::noise::fit_bands;
use crate::sound::{Carrier, FILTER_MODES, Hold, Settings, band, fewest_bands, fit_sound};
use crate::spectrum::overtone_freq;
use realfft::RealFftPlanner;
use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::Envelope;
use synth_core::instrument::{
    Instrument, InstrumentBaker, MAX_NOISE_GAIN, MAX_ZONES, NoiseLayer, VoiceSettings, Zone,
};
use synth_core::loudness;
use synth_core::offline::Offline;
use synth_core::partials::{MAX_PARTIALS, Partial, Partials};

pub mod held;

/// Frames from the peak the start is read over: 30 ms at the analysis's 10 ms.
const START_FRAMES: usize = 3;
/// Overtones whose fall is compared and moved (T19.7); every overtone's is measured, for
/// the made notes.
const DECAY_OVERTONES: usize = 8;
/// The fall is read over this long from the peak, s.
const DECAY_SECONDS: f32 = 1.0;
/// An overtone's frames more than this far under its own loudest are left out of its fall.
const DECAY_RANGE_DB: f32 = 40.0;
/// ...and those where it stands less than this far over what the noise beside it reads as
/// alone, dB, as a drum's mode counts over its band's noise: a low note's weak high
/// overtones sink into the recording's noise within the first second, and read from there
/// they held at 0 dB/s, which rang through the made notes like a reverb.
const FALL_CLEAR_DB: f32 = 10.0;

/// One recorded note, measured.
#[derive(Debug)]
pub struct Rung {
    pub name: String,
    pub key: u8,
    pub layer: usize,
    /// Its source: a string, for the guitar.
    pub group: usize,
    /// Its loudest frame, dBFS.
    pub level_db: f32,
    /// Its loudness over its first [`LOUDNESS_SECONDS`] ([`first_loudness`]), dB; NaN where
    /// only its analysis was measured.
    pub loudness_db: f32,
    /// Its overtones over its first 30 ms from its loudest frame, dB against their total.
    pub start: Vec<f32>,
    /// How fast each of its overtones falls over its first second, dB/s; NaN where too few
    /// frames are left to tell.
    pub decay: Vec<f32>,
    /// How fast each falls from then to the note's end, dB/s; NaN likewise.
    pub late: Vec<f32>,
    /// Its noise against its tone over the same 30 ms, dB.
    pub noise_db: f32,
    /// That noise in each of [`NOISE_OCTAVES`] against the same tone, dB; NaN in an octave
    /// with no gap between overtones in it.
    pub noise_octaves: Vec<f32>,
    /// Its noise against its tone with the two rendered apart ([`noise_over_tone_db`]), as
    /// [`as_played`] plays a zone, dB; NaN where its zone has no noise or only its
    /// recording was measured.
    pub noise_apart_db: f32,
    /// Its string's stretch, B, as the analysis fits it.
    pub stretch: f32,
    /// Its length as cut, s.
    pub seconds: f32,
    /// Its held part and its attack, for a sustained note (T20.5).
    pub held: held::Held,
}

/// `note`, from `recorded`, measured.
pub fn measure(recorded: &Recorded, note: &Note) -> Rung {
    let (name, key, layer, group) = (
        &recorded.name,
        recorded.key,
        recorded.layer,
        recorded.source,
    );
    Rung {
        loudness_db: first_loudness(&recorded.signal, recorded.sample_rate),
        ..measure_as(name, key, layer, group, note)
    }
}

/// `note` measured, under the name, key, layer and group given.
fn measure_as(name: &str, key: u8, layer: usize, group: usize, note: &Note) -> Rung {
    let levels = &note.levels_db;
    let peak = (0..levels.len())
        .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
        .unwrap_or(0);
    let amps = &note.overtones.amps;
    let frames = peak..(peak + START_FRAMES).min(amps.len());
    let count = note.overtones.count();
    let power: Vec<f32> = (0..count)
        .map(|k| mean(frames.clone().map(|j| amps[j][k] * amps[j][k])))
        .collect();
    let total: f32 = power.iter().sum::<f32>().max(1e-30);
    let start = power
        .iter()
        .map(|p| 10.0 * (p / total).max(1e-12).log10())
        .collect();
    let rate = note.frame_rate();
    let turn = (peak + (DECAY_SECONDS * rate) as usize).min(amps.len());
    let f0 = note.nominal_f0;
    // The power noise alone reads as at overtone `k` in frame `j`: the density in the gaps
    // either side of it over a quarter of the pitch, the noise bandwidth of the analysis's
    // window (Blackman–Harris over 8 periods).
    let clear = 10.0_f32.powf(FALL_CLEAR_DB / 10.0);
    let noise_at = |j: usize, k: usize| {
        mean(
            [k, k + 1]
                .iter()
                .filter_map(|&g| note.noise[j].get(g).copied()),
        ) * f0
            / 4.0
    };
    // Each overtone's fall over `frames`, from the frames within its range of its loudest
    // over `from` and clear of the noise: the late fall's from the peak on, as from its own
    // frames an overtone sunk into the noise would read the noise's, flat or rising.
    let fall = |k: usize, frames: std::ops::Range<usize>, from: std::ops::Range<usize>| {
        let loudest = from.map(|j| amps[j][k]).fold(0.0_f32, f32::max);
        let keep = loudest * 10.0_f32.powf(-DECAY_RANGE_DB / 20.0);
        let points: Vec<(f32, f32)> = frames
            .filter(|&j| {
                amps[j][k] > keep
                    && amps[j][k] > 0.0
                    && 0.5 * amps[j][k] * amps[j][k] > clear * noise_at(j, k)
            })
            .map(|j| ((j - peak) as f32 / rate, 20.0 * amps[j][k].log10()))
            .collect();
        slope(&points)
    };
    let decay = (0..count)
        .map(|k| fall(k, peak..turn, peak..turn))
        .collect();
    let late = (0..count)
        .map(|k| fall(k, turn..amps.len(), peak..amps.len()))
        .collect();
    let noise = mean(
        frames
            .clone()
            .map(|j| note.noise[j].iter().sum::<f32>() * f0),
    );
    let tone = mean((frames.clone()).map(|j| amps[j].iter().map(|a| a * a / 2.0).sum::<f32>()));
    let noise_octaves = (NOISE_OCTAVES.iter())
        .map(|&lo| {
            let within: Vec<usize> = (note.noise_freqs.iter().enumerate())
                .filter(|&(_, f)| (lo..2.0 * lo).contains(f))
                .map(|(i, _)| i)
                .collect();
            let density =
                mean((frames.clone()).flat_map(|j| within.iter().map(move |&i| note.noise[j][i])));
            match density.is_nan() {
                true => f32::NAN,
                false => 10.0 * (density * lo / tone.max(1e-30)).max(1e-12).log10(),
            }
        })
        .collect();
    Rung {
        name: name.to_owned(),
        key,
        layer,
        group,
        level_db: levels[peak],
        loudness_db: f32::NAN,
        start,
        decay,
        late,
        noise_db: 10.0 * (noise / tone.max(1e-30)).max(1e-12).log10(),
        noise_octaves,
        noise_apart_db: f32::NAN,
        stretch: match note.tracking {
            Tracking::Harmonic { stretch } => stretch,
            Tracking::Modes(_) => 0.0,
        },
        seconds: levels.len() as f32 / rate,
        held: held::measure(note),
    }
}

/// How long from a note's start its noise is read against its tone with the two apart, s:
/// the 30 ms [`START_FRAMES`] reads.
const APART_SECONDS: f32 = 0.03;

/// A note's noise against its tone, each rendered or drawn alone from the note's start:
/// the noise's power over the tone's over the first [`APART_SECONDS`], dB.
pub fn noise_over_tone_db(noise: &[f32], tone: &[f32]) -> f32 {
    let power = |s: &[f32]| {
        mean(
            s.iter()
                .take((APART_SECONDS * RATE) as usize)
                .map(|x| x * x),
        )
        .max(1e-30)
    };
    10.0 * (power(noise) / power(tone)).log10()
}

/// What a made note's attack noise is set to against its tone, apart, at `key` in `layer`
/// and `group`, dB: today's instrument's (`played`) smoothed over the keys, or -40 where
/// that can't be read.
fn made_noise_db(played: &[&Rung], layer: usize, group: usize, key: u8) -> f32 {
    let want = curve_of(played, layer, group, key, |r| r.noise_apart_db);
    if want.is_finite() { want } else { -40.0 }
}

/// `zone`'s noise against its tone played apart through `voice` at `key` and `velocity`
/// ([`noise_over_tone_db`]), dB: the noise without the keyframes and the partials, the tone
/// without the noise, as `check::noise_against_tone` splits a zone. NaN with no noise.
fn noise_apart_db(zone: &Zone, voice: VoiceSettings, played: (u8, f32)) -> Result<f32, String> {
    if zone.sound.noise.is_none() {
        return Ok(f32::NAN);
    }
    let mut noise = zone.clone();
    noise.sound.tone_gain = 0.0;
    noise.sound.partials = None;
    let mut tone = zone.clone();
    tone.sound.noise = None;
    let len = (APART_SECONDS * RATE) as usize;
    let [noise, tone] =
        [noise, tone].map(|z| check::render_through(&z, voice, played, RATE, Some(1.5), len));
    Ok(noise_over_tone_db(&noise?, &tone?))
}

/// `zone`'s noise bands scaled so its noise against its tone, played apart
/// ([`noise_apart_db`]), reads `want` dB. Past [`MAX_NOISE_GAIN`] the rest comes off its
/// tone instead; its loudness is set after.
fn set_noise_apart(
    zone: &mut Zone,
    voice: VoiceSettings,
    played: (u8, f32),
    want: f32,
) -> Result<(), String> {
    let read = noise_apart_db(zone, voice, played)?;
    let Some(noise) = zone.sound.noise.as_mut().filter(|_| read.is_finite()) else {
        return Ok(());
    };
    let scale = 10.0_f32.powf((want - read) / 20.0);
    let loudest = (noise.bands().iter()).fold(0.0_f32, |m, b| m.max(b.gain));
    let bands = scale.min(MAX_NOISE_GAIN / loudest);
    for band in noise.bands_mut() {
        band.gain = (band.gain * bands).min(MAX_NOISE_GAIN);
    }
    let rest = scale / bands;
    if rest > 1.0 {
        zone.sound.tone_gain /= rest;
        if let Some(partials) = zone.sound.partials.as_mut() {
            for i in 0..partials.partials().len() {
                let mut p = partials.partials()[i];
                p.gain /= rest;
                partials.set(i, p).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// The least-squares slope of `points`, NaN under 5 of them.
fn slope(points: &[(f32, f32)]) -> f32 {
    if points.len() < 5 {
        return f32::NAN;
    }
    let n = points.len() as f32;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f32>() / n,
        points.iter().map(|p| p.1).sum::<f32>() / n,
    );
    let sxy: f32 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f32 = points.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
    sxy / sxx.max(1e-12)
}

/// The mean difference between two notes' falls, dB/s, over the first
/// [`DECAY_OVERTONES`] both have.
fn decay_difference(a: &[f32], b: &[f32]) -> f32 {
    mean(
        (a.iter().zip(b))
            .take(DECAY_OVERTONES)
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (x - y).abs()),
    )
}

/// Every note in `recorded` measured, each under its string ([`strings`]).
pub fn measure_recorded(manifest: &Manifest, recorded: &[Recorded]) -> Vec<Rung> {
    let mut rungs = parallel(recorded.len(), |i| {
        let note = measure_note(manifest, &recorded[i]);
        measure(&recorded[i], &note)
    });
    let strings = strings(manifest);
    rungs.iter_mut().for_each(|r| r.group = strings[r.group]);
    rungs
}

/// Each source's string, by the `sul…` its files' names give: the guitar's two sources for
/// its B string, one of single notes and one of runs, share one. A source naming none is
/// a string of its own.
fn strings(manifest: &Manifest) -> Vec<usize> {
    let names: Vec<String> = (manifest.sources.iter().enumerate())
        .map(|(i, s)| {
            (s.files.split(['.', '/']))
                .find(|t| t.starts_with("sul"))
                .map_or_else(|| format!("source {i}"), str::to_owned)
        })
        .collect();
    (names.iter())
        .map(|n| names.iter().position(|m| m == n).expect("its own"))
        .collect()
}

/// Half the span of keys a curve weighs at the least, semitones.
const CURVE_KEYS: f32 = 6.0;
/// The fewest notes a curve weighs, where they lie further than [`CURVE_KEYS`]: a string
/// recorded sparsely would otherwise have its line pass close to two neighbours far apart
/// in level (the guitar's pp A♭5 and A5, 20 dB).
const CURVE_NOTES: usize = 6;

/// A smooth curve through `points` (key, value) read at `key`: a straight line fitted to
/// those within [`CURVE_KEYS`], or the [`CURVE_NOTES`] nearest where those reach further,
/// each weighed by its nearness (tricube), or their mean under three; fitted again with
/// each weighed down by how far it lies off the first line, and read no further out than
/// their values. NaN with none.
fn curve(points: &[(f32, f32)], key: f32) -> f32 {
    let mut gaps: Vec<f32> = (points.iter())
        .filter(|p| p.1.is_finite())
        .map(|p| (p.0 - key).abs())
        .collect();
    gaps.sort_by(f32::total_cmp);
    let reach = (gaps.get(CURVE_NOTES - 1)).map_or(CURVE_KEYS, |&g| (g + 1.0).max(CURVE_KEYS));
    let near: Vec<(f32, f32, f32)> = (points.iter())
        .filter(|p| p.1.is_finite() && (p.0 - key).abs() < reach)
        .map(|&(k, v)| (k, v, (1.0 - ((k - key).abs() / reach).powi(3)).powi(3)))
        .collect();
    // The line through `near` by weights `ws`: its mean key, mean value and slope (flat
    // under three notes).
    let line = |ws: &[f32]| -> Option<(f32, f32, f32)> {
        let w: f32 = ws.iter().sum();
        if w <= 0.0 {
            return None;
        }
        let weighed = || near.iter().zip(ws);
        let mk = weighed().map(|(p, w)| w * p.0).sum::<f32>() / w;
        let mv = weighed().map(|(p, w)| w * p.1).sum::<f32>() / w;
        let skk: f32 = weighed().map(|(p, w)| w * (p.0 - mk).powi(2)).sum();
        let skv: f32 = weighed().map(|(p, w)| w * (p.0 - mk) * (p.1 - mv)).sum();
        Some((
            mk,
            mv,
            if near.len() < 3 {
                0.0
            } else {
                skv / skk.max(1e-6)
            },
        ))
    };
    let at = |(mk, mv, slope): (f32, f32, f32), x: f32| mv + slope * (x - mk);
    let Some(first) = line(&near.iter().map(|p| p.2).collect::<Vec<_>>()) else {
        return f32::NAN;
    };
    // Once more, each note weighed down by how far it lies off the first line (bisquare,
    // to six times their median distance), as LOWESS does: one stray note pulled the line
    // through it (the guitar's mf A♭2, its second overtone's late fall at −34 dB/s against
    // its neighbours' −4 to −10).
    let off: Vec<f32> = near.iter().map(|p| (p.1 - at(first, p.0)).abs()).collect();
    let spread = 6.0 * median(off.clone()).unwrap_or(0.0);
    let robust: Vec<f32> = (near.iter().zip(&off))
        .map(|(p, &o)| match spread > 0.0 {
            true => p.2 * (1.0 - (o / spread).min(1.0).powi(2)).powi(2),
            false => p.2,
        })
        .collect();
    let value = line(&robust).map_or(at(first, key), |l| at(l, key));
    // No further out than the notes it weighs: past them, at a range's end, the line
    // overshot (the guitar's mf E2, that late fall read at −1.3 dB/s, slower than any of
    // them).
    let (lo, hi) = (near.iter()).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p.1), hi.max(p.1))
    });
    value.clamp(lo, hi)
}

/// What a scalar measure's curve, fitted to `others` of the same layer and string, reads
/// at `n`'s key.
fn curve_at(others: &[&Rung], n: &Rung, value: impl Fn(&Rung) -> f32) -> f32 {
    curve_of(others, n.layer, n.group, n.key, value)
}

/// What a scalar measure's curve, fitted to `rungs` of `layer` and `group`, reads at `key`.
fn curve_of(
    rungs: &[&Rung],
    layer: usize,
    group: usize,
    key: u8,
    value: impl Fn(&Rung) -> f32,
) -> f32 {
    let points: Vec<(f32, f32)> = (rungs.iter())
        .filter(|o| o.layer == layer && o.group == group)
        .map(|o| (f32::from(o.key), value(o)))
        .collect();
    curve(&points, f32::from(key))
}

/// Which measures the zones are moved on.
#[derive(Clone, Copy, Debug)]
pub struct Moves {
    pub level: bool,
    pub start: bool,
    pub fall: bool,
    pub noise: bool,
    /// Every zone made from the curves alone ([`make_zone`], T19.10), rather than moved.
    pub made: bool,
}

impl Moves {
    /// From a comma list of `level`, `start`, `fall`, `noise` and `made`.
    pub fn parse(list: &str) -> Result<Moves, String> {
        let names: Vec<&str> = list.split(',').map(str::trim).collect();
        if let Some(bad) = names
            .iter()
            .find(|n| !["level", "start", "fall", "noise", "made"].contains(n))
        {
            return Err(format!(
                "{bad} is not a measure: level, start, fall, noise or made"
            ));
        }
        Ok(Moves {
            made: names.contains(&"made"),
            level: names.contains(&"level"),
            start: names.contains(&"start"),
            fall: names.contains(&"fall"),
            noise: names.contains(&"noise"),
        })
    }
}

/// The most a zone's level moves, dB: one laid for a layer not recorded at its key moves
/// as far as the layers lie apart there (the guitar's mf B♭5, played at pp on A5–B5 today,
/// about 20 dB over its pp neighbours).
const MOST_LEVEL_DB: f32 = 24.0;
/// The most its noise moves, dB.
const MOST_NOISE_DB: f32 = 20.0;
/// The most a partial's fall is sped up or slowed down, times.
const MOST_FALL: f32 = 2.0;
/// The rate the instrument plays and is measured at, Hz (the recordings' 44.1 kHz).
const RATE: f32 = 44_100.0;

/// `zone` played at `key` and `velocity`: its loudest frame's level, as the analysis reads a
/// note's (and the curves are of), dBFS.
fn peak_db(zone: &Zone, key: u8, velocity: f32) -> Result<f32, String> {
    let played = check::render(zone, key, velocity, RATE, Some(1.5), (2.0 * RATE) as usize)?;
    let hop = (RATE / 100.0) as usize;
    Ok(levels_db(&played, hop)
        .into_iter()
        .fold(f32::NEG_INFINITY, f32::max))
}

/// How long from its start a note's loudness is heard over, s: about as long as a note of
/// a quick scale.
const LOUDNESS_SECONDS: f32 = 0.4;

/// `signal`'s loudness over its first [`LOUDNESS_SECONDS`] at `rate`, silent past its end:
/// its energy A-weighted, dB. Not K-weighted, as BS.1770 is: that counts a low note's
/// fundamental as the ear hears 1 kHz, and matched by it, the made guitar's mf scale still
/// climbed 2.6 dB an octave A-weighted, against today's 1.6, and you heard it climb.
fn first_loudness(signal: &[f32], rate: f32) -> f32 {
    let len = (LOUDNESS_SECONDS * rate) as usize;
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(len);
    let mut input = fft.make_input_vec();
    (input.iter_mut().zip(signal)).for_each(|(x, &s)| *x = f64::from(s));
    let mut output = fft.make_output_vec();
    if fft.process(&mut input, &mut output).is_err() {
        return f32::NAN;
    }
    // The mean square, as Parseval gives it from the bins: each but the first and (for
    // an even length) the last stands for two, and the sum over all N comes N² high.
    let energy: f64 = (output.iter().enumerate())
        .map(|(i, c)| {
            let both = if i == 0 || 2 * i == len { 1.0 } else { 2.0 };
            both * c.norm_sqr() * a_weighting(i as f64 * f64::from(rate) / len as f64)
        })
        .sum();
    (10.0 * (energy / (len as f64).powi(2)).max(1e-30).log10()) as f32
}

/// The A-weighting's gain in power at `hz` (IEC 61672), 1 at 1 kHz.
fn a_weighting(hz: f64) -> f64 {
    let f2 = hz * hz;
    let r = 12_194.0_f64.powi(2) * f2 * f2
        / ((f2 + 20.6_f64.powi(2))
            * ((f2 + 107.7_f64.powi(2)) * (f2 + 737.9_f64.powi(2))).sqrt()
            * (f2 + 12_194.0_f64.powi(2)));
    (r / 0.794_33).powi(2)
}

/// `zone` played at `key` and `velocity` through `voice`: its loudness
/// ([`first_loudness`]), dB.
fn loudness_db(zone: &Zone, voice: VoiceSettings, key: u8, velocity: f32) -> Result<f32, String> {
    let len = (LOUDNESS_SECONDS * RATE) as usize;
    let played = check::render_through(zone, voice, (key, velocity), RATE, Some(1.5), len)?;
    Ok(first_loudness(&played, RATE))
}

/// `zone`, its recording measured as `from`, moved to `layer`'s curves (fitted to
/// `rungs`, the start's to `start`) at `key` and `group`, to be played at `velocity` (its
/// recording's layer's being `own`): its keyframes' and partials' overtones to the start's
/// model there (by at most 20 dB), each partial's fall to the curve's for its overtone,
/// its noise by the attack noise's curve, and its level as played at `key` by the level's
/// curve. Returns how far its level moved, dB.
fn move_zone(
    zone: &mut Zone,
    from: &Rung,
    rungs: &[&Rung],
    start: &Model,
    (key, layer, group): (u8, usize, usize),
    (own, velocity): (f32, f32),
    moves: Moves,
) -> Result<f32, String> {
    let peak_at = peak_db;
    // The level to move from: the zone at its root and its own layer's velocity, where it
    // plays as its recording does; at `key`, transposed, it may play louder or quieter, a
    // zone's own, which would step at each zone's edge. Not moving the level keeps it as
    // played at `key`.
    let before = if moves.level {
        let mut at_root = zone.clone();
        at_root.keys = (zone.root, zone.root);
        peak_at(&at_root, zone.root, own)?
    } else {
        peak_at(zone, key, velocity)?
    };
    // The start: every keyframe, and each partial by its overtone.
    let d = if moves.start {
        delta(
            &from.start,
            &start.predict(layer, group, key_freq(key) as f32),
        )
    } else {
        Vec::new()
    };
    retimbre(&mut zone.sound, &d)?;
    if let Some(partials) = zone.sound.partials.as_mut() {
        let mut moved = partials.partials().to_vec();
        for p in &mut moved {
            let k = (p.ratio.round() as usize).saturating_sub(1);
            p.gain *= 10.0_f32.powf(d.get(k).copied().unwrap_or(0.0) / 20.0);
            // Its fall: both stages and its beat by the same factor, its shape kept.
            let (was, now) = (
                from.decay.get(k).copied().unwrap_or(f32::NAN),
                curve_of(rungs, layer, group, key, |r| {
                    r.decay.get(k).copied().unwrap_or(f32::NAN)
                }),
            );
            if moves.fall && k < DECAY_OVERTONES && was < 0.0 && now < 0.0 {
                let factor = (was / now).clamp(1.0 / MOST_FALL, MOST_FALL);
                p.decay *= factor;
                p.decay2 = p.decay2.map(|d| d * factor);
                if let Some(beat) = p.beat.as_mut() {
                    beat.decay *= factor;
                }
            }
        }
        // A gain past 1 brings the whole sound down by as much; the level is put back below.
        let over = moved.iter().map(|p| p.gain).fold(1.0_f32, f32::max);
        for (i, mut p) in moved.into_iter().enumerate() {
            p.gain /= over;
            partials.set(i, p).map_err(|e| e.to_string())?;
        }
        zone.sound.tone_gain /= over;
        if let Some(noise) = zone.sound.noise.as_mut() {
            noise.bands_mut().iter_mut().for_each(|b| b.gain /= over);
        }
    }
    let noise_db = curve_of(rungs, layer, group, key, |r| r.noise_db) - from.noise_db;
    if let (Some(noise), true) = (
        zone.sound.noise.as_mut(),
        moves.noise && noise_db.is_finite(),
    ) {
        let scale = 10.0_f32.powf(noise_db.clamp(-MOST_NOISE_DB, MOST_NOISE_DB) / 20.0);
        for band in noise.bands_mut() {
            band.gain = (band.gain * scale).min(MAX_NOISE_GAIN);
        }
    }
    let level_db = curve_of(rungs, layer, group, key, |r| r.level_db) - from.level_db;
    let level_db = if moves.level && level_db.is_finite() {
        level_db.clamp(-MOST_LEVEL_DB, MOST_LEVEL_DB)
    } else {
        0.0
    };
    let after = peak_at(zone, key, velocity)?;
    scale_sound(
        &mut zone.sound,
        10.0_f32.powf((before + level_db - after) / 20.0),
    )?;
    Ok(level_db)
}

/// The form every made zone shares (T19.10): one keyframe, its overtones partials up to
/// [`MAX_PARTIALS`] however little they're stretched, ringing, and no beats. Its amp carries
/// whichever of its partials and keyframe is louder, each at its own level under it
/// ([`Carrier::Own`]): carrying the keyframe's, mostly the attack noise in a made note, it
/// left the partials' shared level some 25 dB down, past what a boost makes up. Its noise
/// has a level of its own, as today's zones' does, so it dies with the attack: following
/// the amp, it rang through the note, 30 dB over today's guitar's by 0.6 s.
fn made_settings(manifest: &Manifest) -> Settings {
    Settings {
        keyframes: 1,
        partials: MAX_PARTIALS,
        stretched: true,
        noise_bands: if manifest.made_noise {
            manifest.noise_bands
        } else {
            0
        },
        hold: Hold::Ring,
        release: manifest.release,
        tune: false,
        noise_past_partials: false,
        noise_band_levels: false,
        carrier: Carrier::Own,
        fine_tables: false,
        noise_follows_amp: false,
        beats: false,
    }
}

/// A made note's loudest frame as drawn, dBFS.
const MADE_PEAK_DB: f32 = -3.0;
/// How fast a made note's attack noise dies away: 1/e every this many seconds.
const MADE_NOISE_SECONDS: f32 = 0.03;
/// The octaves a note's attack noise is measured and a made note's shaped in, their
/// lowest edges, Hz: white noise darkened above 2 kHz, 6 dB an octave, carried up to 34 dB
/// more over 4 kHz than the piano's hammers (C3–E4), and you heard it as a tap apart from
/// the note.
pub const NOISE_OCTAVES: [f32; 6] = [250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// The density a made note's attack noise has at a frequency, Hz, dB per Hz, shaped so
/// each of [`NOISE_OCTAVES`] holds the power `octaves` gives it, dB, as
/// [`Rung::noise_octaves`] reads it: per Hz, that over the octave's width, at its middle,
/// straight in dB between the middles over the octaves, held under the lowest and over the
/// highest. An octave not measured takes its nearest measured one's level; with none,
/// every octave holds the same.
fn noise_shape(octaves: &[f32]) -> impl Fn(f32) -> f32 {
    let measured: Vec<usize> = (0..octaves.len())
        .filter(|&o| octaves[o].is_finite())
        .collect();
    let levels: Vec<f32> = (0..octaves.len())
        .map(|o| {
            let level = (measured.iter())
                .min_by_key(|&&m| m.abs_diff(o))
                .map_or(0.0, |&m| octaves[m]);
            level - 10.0 * NOISE_OCTAVES[o].log10()
        })
        .collect();
    let first_middle = NOISE_OCTAVES[0] * std::f32::consts::SQRT_2;
    move |hz| {
        let at = (hz.max(1.0) / first_middle)
            .log2()
            .clamp(0.0, (levels.len() - 1) as f32);
        let (o, frac) = (at.floor() as usize, at.fract());
        levels[o] + frac * (levels[(o + 1).min(levels.len() - 1)] - levels[o])
    }
}

/// `len` samples of white noise (from `seed`), shaped as [`noise_shape`] shapes `octaves`:
/// a made held note's noise is drawn with it ([`held`]).
fn shaped_noise(len: usize, mut seed: u32, octaves: &[f32]) -> Vec<f32> {
    let shape = noise_shape(octaves);
    let mut planner = RealFftPlanner::<f32>::new();
    let (forward, inverse) = (planner.plan_fft_forward(len), planner.plan_fft_inverse(len));
    let mut noise = forward.make_input_vec();
    for s in &mut noise {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *s = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
    }
    let mut spectrum = forward.make_output_vec();
    if forward.process(&mut noise, &mut spectrum).is_err() {
        return vec![0.0; len];
    }
    for (i, c) in spectrum.iter_mut().enumerate() {
        *c *= 10.0_f32.powf(shape(i as f32 * RATE / len as f32) / 20.0) / len as f32;
    }
    if inverse.process(&mut spectrum, &mut noise).is_err() {
        return vec![0.0; len];
    }
    noise
}

/// Points an octave a made note's noise bands are fitted at.
const MADE_NOISE_POINTS: f32 = 6.0;

/// A made note's attack noise: up to `count` bands fitted to the shape `octaves` gives it
/// ([`noise_shape`]) from 100 Hz up to 18 kHz, at its own level, dying away 1/e every
/// [`MADE_NOISE_SECONDS`] and ending at 0.5 s. Its loudest band's gain is 1: its level
/// against the tone is set as the zone plays ([`set_noise_apart`]).
fn made_noise(octaves: &[f32], count: usize) -> Result<NoiseLayer, String> {
    let shape = noise_shape(octaves);
    let points = ((18_000.0_f32 / 100.0).log2() * MADE_NOISE_POINTS) as usize;
    let freqs: Vec<f32> = (0..=points)
        .map(|i| 100.0 * 2.0_f32.powf(i as f32 / MADE_NOISE_POINTS))
        .collect();
    let densities: Vec<f32> = (freqs.iter())
        .map(|&f| 10.0_f32.powf(shape(f) / 10.0))
        .collect();
    let (_, fit) = fewest_bands(count, |c| {
        let fit = fit_bands(&freqs, &densities, RATE, c, &FILTER_MODES);
        (fit.error_db, fit)
    });
    let loudest = (fit.bands.iter()).fold(0.0_f32, |m, b| m.max(b.gain));
    let bands = (fit.bands.iter())
        .map(|b| band(b.filter, b.gain / loudest.max(1e-30)))
        .collect();
    // Thinned as the engine draws it, within 0.5 dB down to 80 dB under its start.
    let mut decay: Vec<(f32, f32)> = (0..500)
        .map(|ms| {
            let t = ms as f32 / 1000.0;
            (t, (-t / MADE_NOISE_SECONDS).exp())
        })
        .collect();
    decay.push((0.5, 0.0));
    let kept = envelopes::thin_level(&decay, 0.5, 1e-4, &[]);
    let level = envelopes::envelope(&kept.iter().map(|&i| decay[i]).collect::<Vec<_>>(), None)?;
    let mut noise = NoiseLayer::new(level, bands).map_err(|e| e.to_string())?;
    noise.follows_amp = false;
    Ok(noise)
}

/// The faintest overtone a made note has, dB under its strongest at the start: the
/// recordings' faintest are mostly their attack's noise, which drawn as overtones rang
/// through a made note as hiss (the guitar's G4, a noise band at 18 kHz).
const MADE_RANGE_DB: f32 = 40.0;
/// The slowest a made overtone falls, dB/s: a curve may still barely fall where its
/// notes' overtones are few and faint, which would leave a made note's tail as loud as its
/// start. None is held from falling faster: a string's high overtones fall hundreds of
/// dB/s (the guitar's mf, over 8 kHz, 250 to 500 at the median), and held to 60 they rang
/// on as a hiss, brightest in the highest notes.
const MADE_SLOWEST_FALL: f32 = -2.0;
/// The steepest a made overtone may swell over its first second, dB/s, drawn at
/// [`MADE_SLOWEST_FALL`] there: the electric piano's low overtones swell up to 5.0 on its
/// curves, while past it is the attack's noise (the guitar's pp D♯2, its 37th overtone
/// 39 dB down at 5.8; its E2's 29th once at 41).
const MADE_STEEPEST_RISE: f32 = 5.5;
/// Over this, Hz, a made overtone falls as the median of its own curve and the two either
/// side of it: there the recordings' overtones fall fastest and are measured on the fewest
/// notes, and one note's stray slow fall (the guitar's mf C5, its 19th overtone at 35 dB/s,
/// its neighbours at 300 to 500) whistled through the made notes around it.
const MADE_STEADY_HZ: f32 = 2000.0;

/// The falls of a note's overtones (`curves`, dB/s, its first overtone's first) at `f0`,
/// stretched by `stretch`, steadied: over [`MADE_STEADY_HZ`], each one known the median of
/// its own and the two either side of it.
fn steady(curves: &[f32], f0: f32, stretch: f32) -> Vec<f32> {
    (0..curves.len())
        .map(
            |k| match overtone_freq(k + 1, f0, stretch) > MADE_STEADY_HZ {
                true if curves[k].is_finite() => median(
                    (curves[k.saturating_sub(2)..(k + 3).min(curves.len())].iter())
                        .copied()
                        .filter(|d| d.is_finite())
                        .collect(),
                )
                .unwrap_or(f32::NAN),
                _ => curves[k],
            },
        )
        .collect()
}

/// `zone` (today's, its recording measured as `from`) made over from the curves alone
/// (fitted to `rungs`, the start's to `start`) at `key`, in `layer` and `group`, to be
/// played at `velocity` (T19.10). A note is drawn from the curves: its first
/// [`MAX_PARTIALS`] overtones between the start's model and their curves, stretched by the
/// stretch's curve, falling at their early and then their late curves, and its attack
/// noise's bands fitted to its octaves' curves ([`made_noise`]); its tone fitted in
/// `settings`, the form every made zone shares; and its noise set against its tone, the two
/// played apart, at today's instrument's `played` ([`made_noise_db`], [`set_noise_apart`]).
/// It plays the loudness's curve at `key`, `anchor` dB over it, its layer's. Returns how
/// far its loudness moved from its recording's, dB.
fn make_zone(
    zone: &mut Zone,
    from: &Rung,
    (rungs, played): (&[&Rung], &[&Rung]),
    start: &Model,
    (key, layer, group): (u8, usize, usize),
    (velocity, anchor, voice): (f32, f32, VoiceSettings),
    settings: &Settings,
) -> Result<f32, String> {
    let at = |value: &dyn Fn(&Rung) -> f32| curve_of(rungs, layer, group, key, value);
    let want = made_noise_db(played, layer, group, key);
    let f0 = key_freq(key) as f32;
    let stretch = at(&|r| r.stretch).max(0.0);
    // At least as long as the early fall: read past the recordings, as at the guitar's pp
    // A5–B5, the curve shortens to 0.13 s, too short to find a pitch in.
    let n = (at(&|r| r.seconds).max(DECAY_SECONDS) * RATE) as usize;
    let mut tone = vec![0.0_f32; n];
    let turn = (DECAY_SECONDS * RATE) as usize;
    // An overtone whose early fall can't be told never stood clear of the noise long enough:
    // it's the noise's, which the attack's burst plays, and is left out; so is one whose
    // early fall rises steeply, past `MADE_STEEPEST_RISE`. One that swells gently, as an
    // electric piano's low overtones do over their first second, is drawn at the slowest
    // fall: left out, its notes from D1 to G3 lost their fundamental at ff.
    // One whose late fall can't be told keeps its early one. Either from the one under it,
    // the slower fall of a lower overtone left the highest ringing on like a reverb, most
    // in the bass.
    // Each overtone's start the mean, in dB, of the model's and its own curve's: the model
    // reads a low note's faint high overtones some 35 dB under its strongest however faint
    // they are (the guitar's mf E2, 17 dB too bright over 1 kHz), and the curves read darker
    // than the recordings. With each note left out, their mean came closest octave by
    // octave: 5.4 dB off, against the model's 6.3 and the curves' 6.0.
    let spectrum: Vec<f32> = (start.predict(layer, group, f0).into_iter().enumerate())
        .map(|(k, m)| {
            let c = at(&|r| r.start.get(k).copied().unwrap_or(f32::NAN));
            if c.is_finite() { (m + c) / 2.0 } else { m }
        })
        .collect();
    let strongest = spectrum.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let count = spectrum.len().min(MAX_PARTIALS);
    let falls = |of: &dyn Fn(&Rung, usize) -> f32| -> Vec<f32> {
        let curves: Vec<f32> = (0..count).map(|k| at(&|r| of(r, k))).collect();
        steady(&curves, f0, stretch)
    };
    let earlies = falls(&|r, k| r.decay.get(k).copied().unwrap_or(f32::NAN));
    let lates = falls(&|r, k| r.late.get(k).copied().unwrap_or(f32::NAN));
    // Each overtone drawn, as a partial: its gain as drawn, and its two falls.
    let mut drawn: Vec<Partial> = Vec::new();
    // Every overtone a partial: past them, the keyframe would hold the rest at one fall.
    for (k, db) in spectrum.into_iter().enumerate().take(count) {
        let early = earlies[k];
        let late = if lates[k].is_finite() {
            lates[k]
        } else {
            early
        };
        let hz = overtone_freq(k + 1, f0, stretch);
        if !db.is_finite()
            || db < strongest - MADE_RANGE_DB
            || early.is_nan()
            || early > MADE_STEEPEST_RISE
            || hz > 0.45 * RATE
        {
            continue;
        }
        let w = std::f64::consts::TAU * f64::from(hz) / f64::from(RATE);
        // The golden angle apart, so the overtones' phases never line up.
        let phase = k as f64 * 2.399_963;
        let [early, late] = [early, late].map(|d| d.min(MADE_SLOWEST_FALL));
        let steps = [early, late].map(|d| 10.0_f32.powf(d / 20.0 / RATE));
        let mut gain = (2.0 * 10.0_f32.powf(db / 10.0)).sqrt();
        drawn.push(Partial {
            ratio: overtone_freq(k + 1, 1.0, stretch),
            gain,
            attack: 0.0,
            decay: -60.0 / early,
            knee: Some(-early * DECAY_SECONDS),
            decay2: Some(-60.0 / late),
            beat: None,
        });
        for (i, s) in tone.iter_mut().enumerate() {
            *s += gain * (w * i as f64 + phase).sin() as f32;
            gain *= steps[usize::from(i >= turn)];
        }
    }
    // A 2 ms attack, so the start doesn't click.
    let ramp = (0.002 * RATE) as usize;
    for (i, s) in tone.iter_mut().take(ramp).enumerate() {
        *s *= i as f32 / ramp as f32;
    }
    // Measured at the stretch it was drawn with: the analysis fits a smaller one (the
    // guitar's mf G4 drawn at 8.1e-5, fitted at 6.5e-5; its E3 at half) and looks for the
    // high overtones short of where they are, reading them as noise that rang through the
    // made notes.
    let measured = |signal: &[f32]| {
        let mut note = analyse(signal, RATE, f0);
        note.tracking = Tracking::Harmonic { stretch };
        note.measure_render(signal)
    };
    let mut signal = tone;
    // The whole drawn at one level: its level as played is set below.
    let loudest = levels_db(&signal, (RATE / 100.0) as usize)
        .into_iter()
        .fold(f32::NEG_INFINITY, f32::max);
    let scale = if loudest.is_finite() {
        10.0_f32.powf((MADE_PEAK_DB - loudest) / 20.0)
    } else {
        1.0
    };
    signal.iter_mut().for_each(|s| *s *= scale);
    // By its loudness, not its loudest 10 ms: the recordings' low notes are louder for
    // their loudest 10 ms than the made ones (the guitar's mf E2, by 5 dB), and matched by
    // those, the made mf and ff scales grew louder as they climbed.
    let level = at(&|r| r.loudness_db);
    // The tone alone: fitted from the drawn note, its noise came out from the note's
    // sustain, after the burst had died, 8 to 22 dB too heavy under 250 Hz and 7 to 12 dB
    // too light over 1 kHz from A3 down (the electric piano's spike, T20.4).
    let tone_only = Settings {
        noise_bands: 0,
        ..*settings
    };
    let fitted = fit_sound(&measured(&signal), key, &tone_only)
        .map_err(|e| format!("{} in layer {layer}: {e}", key_name(key)))?;
    // The fit gives its pitch and where it ends; its partials are set as drawn,
    // under an amp and a shared level holding at 1, its keyframe silent. The fit's own split
    // of a note's fall, between each partial's and their shared level, failed on some drawn
    // notes: on the guitar's F2 pp, its partials falling 23 dB/s and their level rising
    // 80 dB over 4.8 s to make up, so its attack played 80 dB down.
    let mut sound = fitted.sound;
    let points = sound.amp.curve().points();
    let last = (points.iter()).rposition(|p| p.y > 0.0).unwrap_or(0);
    let held: Vec<Point> = (points.iter().enumerate())
        .map(|(i, p)| Point {
            x: p.x,
            y: if i <= last { 1.0 } else { 0.0 },
        })
        .collect();
    let span = points[last].x.max(0.01);
    let err = |e: &dyn std::fmt::Display| format!("{} in layer {layer}: {e}", key_name(key));
    let curve = Curve::new(held, sound.amp.curve().segs().to_vec()).map_err(|e| err(&e))?;
    sound.amp = Envelope::new(curve, sound.amp.sustain()).map_err(|e| err(&e))?;
    let flat = Curve::new(
        vec![Point { x: 0.0, y: 1.0 }, Point { x: span, y: 1.0 }],
        vec![Interp::Linear],
    )
    .map_err(|e| err(&e))?;
    for p in &mut drawn {
        p.gain = (p.gain * scale).min(1.0);
    }
    let shared = Envelope::new(flat, None).map_err(|e| err(&e))?;
    sound.partials = Some(Partials::new(shared, drawn).map_err(|e| err(&e))?);
    sound.tone_gain = 0.0;
    sound.tone_level = None;
    // No attack noise where the manifest leaves it out (`made_noise`, T19.13). Otherwise
    // shaped as the recordings' is, octave by octave, by its curves, and set at today's
    // instrument's noise against its tone, both apart, smoothed over the keys, as the zone
    // plays: at the recordings', 8 dB over it on the guitar's G4, you heard the pluck as
    // too loud; read between the overtones, a made note's own tone reads as noise
    // (T19.13).
    if settings.noise_bands > 0 {
        let octaves: Vec<f32> = (0..NOISE_OCTAVES.len())
            .map(|o| at(&|r| r.noise_octaves.get(o).copied().unwrap_or(f32::NAN)))
            .collect();
        sound.noise = Some(made_noise(&octaves, settings.noise_bands).map_err(|e| err(&e))?);
    }
    zone.sound = sound;
    zone.root = key;
    set_noise_apart(zone, voice, (key, velocity), want)?;
    let level_db = level - from.loudness_db;
    let level_db = if level_db.is_finite() {
        level_db.clamp(-MOST_LEVEL_DB, MOST_LEVEL_DB)
    } else {
        0.0
    };
    let after = loudness_db(zone, voice, key, velocity)?;
    scale_sound(
        &mut zone.sound,
        10.0_f32.powf((anchor + from.loudness_db + level_db - after) / 20.0),
    )?;
    Ok(level_db)
}

/// The planned zone a zone at `key` in `layer` starts from: the layer's own there, or
/// failing one, the zone playing the layer's check `velocity` there. By velocity alone,
/// two layers whose check velocities both lie where their ranges overlap would both start
/// from the softer one.
fn starting_zone(planned: &[Planned], key: u8, layer: usize, velocity: f32) -> Option<usize> {
    let covers = |p: &Planned| (p.keys.0..=p.keys.1).contains(&key);
    (planned.iter().position(|p| p.layer == layer && covers(p))).or_else(|| {
        (planned.iter())
            .position(|p| covers(p) && (p.velocities.0..=p.velocities.1).contains(&velocity))
    })
}

/// `instrument`'s zones (fitted as `manifest` plans them from `recorded`) moved to curves
/// fitted to every note in `rungs`: a zone on every key its zones cover, in each layer,
/// each the zone playing that layer there moved at that key to that layer's curves, over
/// the layer's own velocities, where those fit in [`MAX_ZONES`]; otherwise each zone moved
/// at its root. Where a layer wasn't recorded at a key, the zone playing it there today
/// is another layer's, spread over its velocities. The instrument, how far each zone's
/// level moved (its loudness, for made zones; dB), each zone's layer, and how many zones
/// a zone on every key takes.
pub fn lay(
    manifest: &Manifest,
    recorded: &[Recorded],
    rungs: &[Rung],
    played: &[Rung],
    instrument: &Instrument,
    moves: Moves,
) -> Result<(Instrument, Vec<f32>, Vec<usize>, usize), String> {
    let planned = plan(manifest, recorded, &mut Vec::new());
    let zones = instrument.zones();
    // A looping instrument's made zones are held notes (T20.5), their model of the held
    // spectrum.
    let sustained = moves.made && held::sustained(manifest);
    // A modelled instrument has a zone on every key, not the build's fitted ones. A made
    // held zone's sound is drawn anew, so it may start from the one playing its key there.
    let fitted = zones.len() == planned.len();
    if !fitted && !(sustained && manifest.model.is_some()) {
        return Err(format!(
            "{} zones where the build plans {}: the instrument must be the build's fitted \
             zones, not made or modelled ones",
            zones.len(),
            planned.len()
        ));
    }
    // Today's zone planned as `z`, or for a modelled instrument the one playing `key` at
    // `velocity`.
    let today_at = |z: usize, key: u8, velocity: f32| -> Result<&Zone, String> {
        if fitted {
            return Ok(&zones[z]);
        }
        (zones.iter())
            .find(|zone| {
                (zone.keys.0..=zone.keys.1).contains(&key)
                    && (zone.velocities.0..=zone.velocities.1).contains(&velocity)
            })
            .ok_or_else(|| format!("no zone plays {} at {velocity}", key_name(key)))
    };
    let all: Vec<&Rung> = rungs.iter().collect();
    let start = Model::fit(
        &rungs
            .iter()
            .map(if sustained {
                held::as_held
            } else {
                as_measured
            })
            .collect::<Vec<_>>()
            .iter()
            .collect::<Vec<_>>(),
    );
    // Each zone to lay: the fitted zone it starts from, the key it's moved at, and the
    // layer whose curves it's moved to.
    let mut jobs: Vec<(usize, u8, usize)> = Vec::new();
    let (lo, hi) = (planned.iter()).fold((u8::MAX, 0), |(lo, hi), p| {
        (lo.min(p.keys.0), hi.max(p.keys.1))
    });
    for key in lo..=hi {
        for (layer, l) in manifest.layers.iter().enumerate() {
            if let Some(z) = starting_zone(&planned, key, layer, l.check_velocity()) {
                jobs.push((z, key, layer));
            }
        }
    }
    let on_every_key = jobs.len();
    let every_key = on_every_key <= MAX_ZONES;
    if !every_key && !fitted {
        return Err(format!(
            "a zone on every key takes {on_every_key}, past {MAX_ZONES}: a modelled \
             instrument can't be laid at its roots"
        ));
    }
    if !every_key {
        jobs = (0..zones.len())
            .map(|z| (z, zones[z].root, planned[z].layer))
            .collect();
    }
    let made = moves.made.then(|| match sustained {
        true => held::settings(manifest),
        false => made_settings(manifest),
    });
    let played: Vec<&Rung> = played.iter().collect();
    // Each layer's anchor for its made zones' loudness: how much louder today's zones play
    // at their root than their recordings, the median of the layer's. Today's own zone at
    // a key, as a moved zone's anchor, would keep its quirks: the guitar's mf C3–D3, 18 dB
    // under its neighbours.
    let anchors: Vec<f32> = match made {
        Some(_) => (0..manifest.layers.len())
            .map(|layer| {
                let velocity = manifest.layers[layer].check_velocity();
                let over: Vec<f32> = (planned.iter().enumerate())
                    .filter(|(_, p)| p.layer == layer)
                    .filter_map(|(z, p)| {
                        let key = rungs[p.recorded].key;
                        let mut at_root = today_at(z, key, velocity).ok()?.clone();
                        at_root.keys = (at_root.root, at_root.root);
                        let heard =
                            loudness_db(&at_root, instrument.voice, at_root.root, velocity).ok()?;
                        Some(heard - rungs[p.recorded].loudness_db)
                    })
                    .collect();
                median(over).unwrap_or(0.0)
            })
            .collect(),
        None => Vec::new(),
    };
    let laid = parallel(jobs.len(), |j| {
        let (z, key, layer) = jobs[j];
        let from = &rungs[planned[z].recorded];
        let mut zone = today_at(z, key, manifest.layers[layer].check_velocity())?.clone();
        if every_key {
            zone.keys = (key, key);
            let [soft, loud] = manifest.layers[layer].velocities;
            zone.velocities = (soft, loud);
        }
        let at = (key, layer, from.group);
        let velocities = (
            manifest.layers[from.layer].check_velocity(),
            manifest.layers[layer].check_velocity(),
        );
        let moved = match &made {
            Some(settings) if sustained => {
                let level = (velocities.1, anchors[layer], instrument.voice);
                held::make_zone(&mut zone, from, &all, &start, at, level, settings)?
            }
            Some(settings) => {
                let level = (velocities.1, anchors[layer], instrument.voice);
                make_zone(
                    &mut zone,
                    from,
                    (&all, &played),
                    &start,
                    at,
                    level,
                    settings,
                )?
            }
            None => move_zone(&mut zone, from, &all, &start, at, velocities, moves)?,
        };
        Ok((zone, moved))
    })
    .into_iter()
    .collect::<Result<Vec<(Zone, f32)>, String>>()?;
    let (zones, moves): (Vec<Zone>, Vec<f32>) = laid.into_iter().unzip();
    let layers = jobs.iter().map(|&(_, _, layer)| layer).collect();
    let mut out =
        Instrument::from_zones(instrument.name.clone(), zones).map_err(|e| e.to_string())?;
    out.voice = instrument.voice;
    out.category = instrument.category;
    out.gain = instrument.gain;
    Ok((out, moves, layers, on_every_key))
}

/// `today`'s zones laid on the curves ([`lay`]), with what it took.
#[derive(Debug)]
pub struct Laid {
    /// Every note the recordings give, measured; for made zones, all on one string.
    pub rungs: Vec<Rung>,
    /// The instrument laid.
    pub instrument: Instrument,
    /// How far each zone's level moved, dB: its loudness, for made zones.
    pub moved: Vec<f32>,
    /// Each zone's layer, by its place in the manifest's: velocity ranges overlap where
    /// layers crossfade, so a zone's range doesn't tell it.
    pub layers: Vec<usize>,
    /// How many zones a zone on every key takes.
    pub on_every_key: usize,
    /// Every key as played ([`as_played`]): today's, and the laid instrument's.
    pub played: [Vec<Rung>; 2],
}

/// `today`'s zones, fitted as `manifest` plans them from `recorded`, laid on curves fitted
/// to every note `recorded` holds, as `moves` lists ([`lay`]); then both instruments
/// played key by key.
pub fn laid(
    manifest: &Manifest,
    recorded: &[Recorded],
    today: &Instrument,
    moves: Moves,
) -> Result<Laid, String> {
    let mut rungs = measure_recorded(manifest, recorded);
    // Made zones follow one curve per layer across the strings: by string, their levels
    // climbed along each and fell back where the next took over (the guitar's mf, 16 dB up
    // E♭3–B3, 9 dB down to C4), the strings you heard struck differently. Evenness as
    // played then counts every neighbouring key, today's too.
    if moves.made {
        rungs.iter_mut().for_each(|r| r.group = 0);
    }
    let a = played(manifest, recorded, &rungs, today)?;
    let (instrument, moved, layers, on_every_key) =
        lay(manifest, recorded, &rungs, &a, today, moves)?;
    let b = played(manifest, recorded, &rungs, &instrument)?;
    Ok(Laid {
        rungs,
        instrument,
        moved,
        layers,
        on_every_key,
        played: [a, b],
    })
}

/// Every key `instrument` plays, as [`as_played`], each under the string of the zone the
/// build plans there at the layer's velocity; where a layer wasn't recorded at a key,
/// another layer's zone spreads over its velocities. For a modelled manifest, each key in
/// the group the model builds it in, its made rival's too (T20.5): the flute's registers
/// split at D5 and D6, where its recordings' groups don't.
fn played(
    manifest: &Manifest,
    recorded: &[Recorded],
    rungs: &[Rung],
    instrument: &Instrument,
) -> Result<Vec<Rung>, String> {
    if let Some(settings) = &manifest.model {
        let groups = Groups::new(settings.starts()?);
        return as_played(manifest, instrument, &|_, key| Some(groups.of_key(key)));
    }
    let planned = plan(manifest, recorded, &mut Vec::new());
    let group_of = |layer: usize, key: u8| {
        let velocity = manifest.layers[layer].check_velocity();
        (planned.iter())
            .find(|p| {
                (p.keys.0..=p.keys.1).contains(&key)
                    && (p.velocities.0..=p.velocities.1).contains(&velocity)
            })
            .map(|p| rungs[p.recorded].group)
    };
    as_played(manifest, instrument, &group_of)
}

/// The spike for one manifest: its notes measured, the curves tested on those no zone
/// plays, its zones laid on them, both instruments played key by key and compared, and,
/// given `kit`, a blind listening kit, the recordings' own kit and the model's instrument
/// written there. A modelled or made instrument is only measured as it plays.
pub fn run(
    manifest_path: &Path,
    recordings: &Path,
    kit_dir: Option<&Path>,
    moves: Moves,
) -> Result<String, String> {
    let manifest = Manifest::read(manifest_path)?;
    let stem = manifest_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("instrument");
    let dir = manifest_path.parent().unwrap_or(Path::new(""));
    let text = fs::read_to_string(dir.join(format!("{stem}.instrument.json")))
        .map_err(|e| e.to_string())?;
    let today = synth_core::file::instrument_from_json(&text).map_err(|e| e.to_string())?;
    let recorded = gather(&manifest, recordings, &mut Vec::new())?;
    // Only the build's fitted zones can be laid: a modelled or made instrument is
    // measured as it plays, with nothing laid and no kit; but a modelled looping one may
    // be made, its held zones drawn anew (T20.5).
    let held_made = moves.made && held::sustained(&manifest) && manifest.model.is_some();
    if (manifest.model.is_some() && !held_made) || manifest.made {
        let mut rungs = measure_recorded(&manifest, &recorded);
        // As the build's made path counts it (`laid`): every key on one string.
        if manifest.made {
            rungs.iter_mut().for_each(|r| r.group = 0);
        }
        let a = played(&manifest, &recorded, &rungs, &today)?;
        let mut out = report(&manifest, &rungs);
        out += &unseen(&manifest, &recorded, &rungs);
        out += &format!(
            "{}: {} zones, {}: measured as it plays, nothing laid{}\n",
            manifest.name,
            today.zones().len(),
            if manifest.made { "made" } else { "modelled" },
            if kit_dir.is_some() { ", no kit" } else { "" },
        );
        out += &evenness_table(&manifest, &evenness(&manifest, &a), None);
        return Ok(out);
    }
    let Laid {
        rungs,
        instrument: model,
        moved,
        on_every_key,
        played: [a, b],
        ..
    } = laid(&manifest, &recorded, &today, moves)?;
    let mut out = report(&manifest, &rungs);
    out += &unseen(&manifest, &recorded, &rungs);
    let mut abs: Vec<f32> = moved.iter().map(|m| m.abs()).collect();
    abs.sort_by(f32::total_cmp);
    out += &format!(
        "{}: {} zones laid, {} (a zone on every key takes {on_every_key}); {} moved {:.1} dB at the median, {:.1} at most\n",
        manifest.name,
        model.zones().len(),
        if on_every_key <= MAX_ZONES {
            "one on every key"
        } else {
            "each moved at its root"
        },
        if moves.made { "loudness" } else { "levels" },
        abs.get(abs.len() / 2).copied().unwrap_or(0.0),
        abs.last().copied().unwrap_or(0.0),
    );
    out += &evenness_table(
        &manifest,
        &evenness(&manifest, &a),
        Some(&evenness(&manifest, &b)),
    );
    if moves.made && held::sustained(&manifest) {
        out += &held::steps(&manifest, [&a, &b]);
    }
    // As the report's Made section: nothing where no made zone has noise (the piano's).
    let gaps = match moves.made {
        true => made_noise_gaps(&manifest, &a, &b),
        false => Vec::new(),
    };
    if gaps.iter().any(|g| g.0.is_finite()) {
        out += "Made attack noise apart, once fitted, against what it was set to: median, largest gap\n";
        for (layer, (mid, most)) in manifest.layers.iter().zip(gaps) {
            out += &format!("  {}: {mid:+.1} dB, {most:+.1} dB\n", layer.name);
        }
    }
    if let Some(kit_dir) = kit_dir {
        kit(kit_dir, stem, &manifest, [&today, &model])?;
        recordings_kit(
            &kit_dir.join(stem).join("recordings"),
            &manifest,
            &recorded,
            &today,
        )?;
        let path = kit_dir.join(stem).join(format!("{stem}.instrument.json"));
        fs::write(&path, synth_core::file::instrument_to_json(&model))
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// One layer's [`evenness`]: per measure, the median step, the most, and how many are heard.
type Evenness = [(f32, f32, usize); 5];

/// [`evenness`] per layer, today's, and `model`'s beside it where one was laid.
fn evenness_table(manifest: &Manifest, today: &[Evenness], model: Option<&[Evenness]>) -> String {
    let mut out = format!(
        "As played, key to key within a string or model group: median, most, steps over 3 dB / 6 dB / 10 dB/s / 6 dB / 3 dB ({})\n",
        if model.is_some() {
            "today -> the model"
        } else {
            "today"
        }
    );
    for (l, layer) in manifest.layers.iter().enumerate() {
        let cell = |m: usize| {
            let x = today[l][m];
            let mut c = format!("{:.1}, {:.1}, {}", x.0, x.1, x.2);
            if let Some(y) = model.map(|e| e[l][m]) {
                c += &format!(" -> {:.1}, {:.1}, {}", y.0, y.1, y.2);
            }
            c
        };
        out += &format!(
            "  {}: level {} | start {} | fall {} | noise {} | loudness {}\n",
            layer.name,
            cell(0),
            cell(1),
            cell(2),
            cell(3),
            cell(4),
        );
    }
    out
}

/// Every key `instrument` plays in each of `manifest`'s layers, alone at the layer's
/// velocity through its voice ([`check::render_through`]), held 1.5 s, measured as a
/// recording is, and its noise and tone rendered apart likewise ([`Rung::noise_apart_db`]);
/// each under the string (`group_of`) its key's zone was recorded on.
pub fn as_played(
    manifest: &Manifest,
    instrument: &Instrument,
    group_of: &(dyn Fn(usize, u8) -> Option<usize> + Sync),
) -> Result<Vec<Rung>, String> {
    let mut jobs: Vec<(usize, u8, usize)> = Vec::new();
    for (layer, l) in manifest.layers.iter().enumerate() {
        let velocity = l.check_velocity();
        for key in 0..=127u8 {
            let plays = (instrument.zones().iter()).any(|z| {
                (z.keys.0..=z.keys.1).contains(&key)
                    && (z.velocities.0..=z.velocities.1).contains(&velocity)
            });
            if let (true, Some(group)) = (plays, group_of(layer, key)) {
                jobs.push((layer, key, group));
            }
        }
    }
    parallel(jobs.len(), |j| {
        let (layer, key, group) = jobs[j];
        let velocity = manifest.layers[layer].check_velocity();
        let zone = (instrument.zones().iter())
            .find(|z| {
                (z.keys.0..=z.keys.1).contains(&key)
                    && (z.velocities.0..=z.velocities.1).contains(&velocity)
            })
            .expect("found above");
        let len = (2.0 * RATE) as usize;
        let mut played = check::render_through(
            zone,
            instrument.voice,
            (key, velocity),
            RATE,
            Some(1.5),
            len,
        )?;
        played.iter_mut().for_each(|s| *s *= instrument.gain);
        let note = analyse(&played, RATE, key_freq(key) as f32);
        Ok(Rung {
            loudness_db: first_loudness(&played, RATE),
            noise_apart_db: noise_apart_db(zone, instrument.voice, (key, velocity))?,
            ..measure_as(&key_name(key), key, layer, group, &note)
        })
    })
    .into_iter()
    .collect()
}

/// Per layer, how far the made zones' attack noise against their tone, played apart once
/// fitted (`made`, [`as_played`]), lands from what it was set to by `today`'s
/// ([`made_noise_db`]), dB: the median gap and the largest, signed; NaN where no made zone
/// has noise.
pub fn made_noise_gaps(manifest: &Manifest, today: &[Rung], made: &[Rung]) -> Vec<(f32, f32)> {
    let today: Vec<&Rung> = today.iter().collect();
    (0..manifest.layers.len())
        .map(|layer| {
            let gaps: Vec<f32> = (made.iter())
                .filter(|r| r.layer == layer && r.noise_apart_db.is_finite())
                .map(|r| r.noise_apart_db - made_noise_db(&today, layer, r.group, r.key))
                .collect();
            let largest = (gaps.iter().copied())
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(f32::NAN);
            (median(gaps).unwrap_or(f32::NAN), largest)
        })
        .collect()
}

/// Per layer, each measure's steps from key to key on the same string as played: the
/// median, the most, and how many pass a step one hears (3 dB of level, 6 dB of start,
/// 10 dB/s of fall, 6 dB of noise, 3 dB of loudness).
pub fn evenness(manifest: &Manifest, played: &[Rung]) -> Vec<Evenness> {
    (0..manifest.layers.len())
        .map(|layer| {
            let mut notes: Vec<&Rung> = played.iter().filter(|r| r.layer == layer).collect();
            notes.sort_by_key(|r| (r.group, r.key));
            let steps: Vec<(&Rung, &Rung)> = (notes.windows(2))
                .filter(|w| w[0].group == w[1].group && w[1].key == w[0].key + 1)
                .map(|w| (w[0], w[1]))
                .collect();
            let of = |f: &dyn Fn(&Rung, &Rung) -> f32, over: f32| {
                let mut v: Vec<f32> = steps
                    .iter()
                    .map(|(a, b)| f(a, b))
                    .filter(|x| x.is_finite())
                    .collect();
                v.sort_by(f32::total_cmp);
                let n = v.iter().filter(|&&x| x > over).count();
                (
                    v.get(v.len() / 2).copied().unwrap_or(f32::NAN),
                    v.last().copied().unwrap_or(f32::NAN),
                    n,
                )
            };
            [
                of(&|a, b| (a.level_db - b.level_db).abs(), 3.0),
                of(&|a, b| spectrum_difference_db(&a.start, &b.start), 6.0),
                of(&|a, b| decay_difference(&a.decay, &b.decay), 10.0),
                of(&|a, b| (a.noise_db - b.noise_db).abs(), 6.0),
                of(&|a, b| (a.loudness_db - b.loudness_db).abs(), 3.0),
            ]
        })
        .collect()
}

/// `keys` played on `instrument` at `velocity` one after another, each held `held` and the
/// next `step` after it, through the instrument's voice, rendered 36 dB down and back up
/// clear of the limiter; mono.
fn play(instrument: &Instrument, keys: &[u8], velocity: f32, held: f32, step: f32) -> Vec<f32> {
    const DOWN: f32 = 64.0;
    let mut quiet = instrument.clone();
    quiet.gain /= DOWN;
    let mut offline = Offline::new(RATE);
    let latency = offline.latency();
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&quiet)),
    });
    let mut stereo = offline.render(latency);
    for &key in keys {
        offline.send(Command::NoteOn {
            slot: 0,
            key,
            vel: velocity,
        });
        stereo.extend(offline.render((held * RATE) as usize));
        offline.send(Command::NoteOff { key });
        stereo.extend(offline.render(((step - held) * RATE) as usize));
    }
    stereo.extend(offline.render(RATE as usize));
    stereo[2 * latency..]
        .chunks(2)
        .map(|f| DOWN * f[0])
        .collect()
}

/// A blind listening kit in `dir`: per set, today's and the model's `instruments` as X
/// and Y, in an order of the set's own, matched to −23 LUFS; `answers.md` gives it.
pub fn kit(
    dir: &Path,
    name: &str,
    manifest: &Manifest,
    instruments: [&Instrument; 2],
) -> Result<(), String> {
    let (lo, hi) = (instruments[0].zones().iter()).fold((u8::MAX, 0), |(lo, hi), z| {
        (lo.min(z.keys.0), hi.max(z.keys.1))
    });
    let mid = lo + (hi - lo) / 2;
    let octave: Vec<u8> = (mid.saturating_sub(6)..=(mid + 6).min(hi)).collect();
    let melody: Vec<u8> = [0, 4, 7, 12, 11, 9, 7, 5, 4, 2, 0]
        .iter()
        .map(|i| mid.saturating_sub(6) + i)
        .collect();
    let mut sets: Vec<(String, Vec<u8>, f32, f32, f32)> = (manifest.layers.iter())
        .map(|l| {
            (
                format!("scale-{}", l.name),
                (lo..=hi).collect(),
                l.check_velocity(),
                0.3,
                0.4,
            )
        })
        .collect();
    let mf = (manifest.layers.iter().find(|l| l.name == "mf"))
        .or(manifest.layers.get(1))
        .unwrap_or(&manifest.layers[0])
        .check_velocity();
    sets.push(("held-mf".to_owned(), octave, mf, 1.2, 1.6));
    sets.push(("melody-mf".to_owned(), melody, mf, 0.4, 0.5));
    let dir = dir.join(name);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut answers = format!("# {name}: the answers\n\n| Set | X | Y |\n|---|---|---|\n");
    // Each set's order drawn afresh from the clock, so nothing in the code tells it.
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
        | 1;
    for (set, keys, velocity, held, step) in &sets {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let model_first = (seed >> 32) & 1 == 1;
        let order = if model_first { [1, 0] } else { [0, 1] };
        let played: Vec<Vec<f32>> = order
            .iter()
            .map(|&o| play(instruments[o], keys, *velocity, *held, *step))
            .collect();
        for (label, signal) in ["X", "Y"].iter().zip(&played) {
            write_matched(&dir.join(format!("{set}-{label}.wav")), signal)?;
        }
        let names = order.map(|o| if o == 0 { "today" } else { "the model" });
        answers += &format!("| {set} | {} | {} |\n", names[0], names[1]);
    }
    fs::write(dir.join("answers.md"), answers).map_err(|e| e.to_string())
}

/// `signal` written to `path`, matched to −23 LUFS as a whole.
fn write_matched(path: &Path, signal: &[f32]) -> Result<(), String> {
    let frames: Vec<[f32; 2]> = signal.iter().map(|&s| [s, s]).collect();
    let lufs = loudness::of(&frames, RATE);
    let gain = 10f64.powf((-23.0 - lufs) / 20.0) as f32;
    let out: Vec<f32> = signal.iter().map(|s| (s * gain).clamp(-1.0, 1.0)).collect();
    audio::write_wav(path, RATE as u32, &out).map_err(|e| format!("{}: {e}", path.display()))
}

/// The recordings themselves in `dir`, as the build cuts them: per layer, its notes played
/// as a scale, each from its onset held 0.3 s and faded over the manifest's release, and
/// `today` playing the same keys; each file matched to −23 LUFS as a whole, so its notes
/// keep their levels against each other.
fn recordings_kit(
    dir: &Path,
    manifest: &Manifest,
    recorded: &[Recorded],
    today: &Instrument,
) -> Result<(), String> {
    const HELD: f32 = 0.3;
    const STEP: f32 = 0.4;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (held, step) = ((HELD * RATE) as usize, (STEP * RATE) as usize);
    let fade = ((manifest.release * RATE) as usize).max(1);
    for (layer, l) in manifest.layers.iter().enumerate() {
        let mut notes: Vec<&Recorded> = recorded.iter().filter(|r| r.layer == layer).collect();
        notes.sort_by_key(|r| r.key);
        let mut mixed = vec![0.0_f32; step * notes.len() + held + fade];
        for (i, r) in notes.iter().enumerate() {
            for (j, s) in at_rate(r, held + fade).iter().enumerate() {
                let fading = j.saturating_sub(held) as f32 / fade as f32;
                mixed[i * step + j] += s * (1.0 - fading);
            }
        }
        let keys: Vec<u8> = notes.iter().map(|r| r.key).collect();
        write_matched(&dir.join(format!("recordings-{}.wav", l.name)), &mixed)?;
        write_matched(
            &dir.join(format!("today-{}.wav", l.name)),
            &play(today, &keys, l.check_velocity(), HELD, STEP),
        )?;
    }
    Ok(())
}

/// `r`'s first `len` samples at [`RATE`]: where it was recorded at another rate (some of
/// the Iowa guitar's, at 96 kHz), low-passed under [`RATE`]'s highest and read between its
/// own samples.
fn at_rate(r: &Recorded, len: usize) -> Vec<f32> {
    if r.sample_rate == RATE {
        return r.signal.iter().take(len).copied().collect();
    }
    let ratio = f64::from(r.sample_rate / RATE);
    let need = ((len as f64 * ratio) as usize + 2).min(r.signal.len());
    let src = if r.sample_rate > RATE {
        audio::low_pass(&r.signal[..need], r.sample_rate, 0.4 * RATE)
    } else {
        r.signal[..need].to_vec()
    };
    (0..len)
        .map_while(|n| {
            let t = n as f64 * ratio;
            let i = t as usize;
            let next = *src.get(i + 1)?;
            Some(src[i] + (next - src[i]) * (t - i as f64) as f32)
        })
        .collect()
}

fn as_measured(r: &Rung) -> Measured {
    Measured {
        name: r.name.clone(),
        key: r.key,
        layer: r.layer,
        group: r.group,
        f0: key_freq(r.key) as f32,
        spectrum: r.start.clone(),
        top_hz: 20_000.0,
    }
}

/// Each note no zone plays (every note, for an instrument whose zones play all its
/// notes, each then against the nearest other zone of its layer, as if it were missing),
/// against the zone at its key and the curves fitted without it: the medians of the
/// differences, and how many notes the curves come as close to or closer.
pub fn unseen(manifest: &Manifest, recorded: &[Recorded], rungs: &[Rung]) -> String {
    let planned = plan(manifest, recorded, &mut Vec::new());
    let used: Vec<bool> = (0..rungs.len())
        .map(|i| planned.iter().any(|p| p.recorded == i))
        .collect();
    let all_used = used.iter().all(|&u| u);
    // The zone at a note's key, or for a note every zone plays, the nearest other zone.
    let zone_of = |i: usize| -> Option<usize> {
        let n = &rungs[i];
        let of_layer = (planned.iter()).filter(|p| p.layer == n.layer && p.recorded != i);
        if all_used {
            of_layer
                .min_by_key(|p| (i32::from(rungs[p.recorded].key) - i32::from(n.key)).abs())
                .map(|p| p.recorded)
        } else {
            (!used[i]).then_some(())?;
            of_layer
                .clone()
                .find(|p| (p.keys.0..=p.keys.1).contains(&n.key))
                .map(|p| p.recorded)
        }
    };
    let rows: Vec<[(f32, f32); 4]> = parallel(rungs.len(), |i| {
        let z = zone_of(i)?;
        let n = &rungs[i];
        let others: Vec<&Rung> = (rungs.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .map(|(_, r)| r)
            .collect();
        let near = &rungs[z];
        let model = Model::fit(
            &others
                .iter()
                .map(|r| as_measured(r))
                .collect::<Vec<_>>()
                .iter()
                .collect::<Vec<_>>(),
        );
        let start = model.predict(n.layer, n.group, key_freq(n.key) as f32);
        let fall: Vec<f32> = (0..n.decay.len().min(DECAY_OVERTONES))
            .map(|k| curve_at(&others, n, |r| r.decay.get(k).copied().unwrap_or(f32::NAN)))
            .collect();
        Some([
            (
                (near.level_db - n.level_db).abs(),
                (curve_at(&others, n, |r| r.level_db) - n.level_db).abs(),
            ),
            (
                spectrum_difference_db(&near.start, &n.start),
                spectrum_difference_db(&start, &n.start),
            ),
            (
                decay_difference(&near.decay, &n.decay),
                decay_difference(&fall, &n.decay),
            ),
            (
                (near.noise_db - n.noise_db).abs(),
                (curve_at(&others, n, |r| r.noise_db) - n.noise_db).abs(),
            ),
        ])
    })
    .into_iter()
    .flatten()
    .collect();
    let median = |mut v: Vec<f32>| {
        v.retain(|x| x.is_finite());
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(f32::NAN)
    };
    let names = ["level, dB", "start, dB", "fall, dB/s", "attack noise, dB"];
    let mut out = format!(
        "{}: {} notes {}, against {}\n",
        manifest.name,
        rows.len(),
        if all_used {
            "(every note a zone's)"
        } else {
            "no zone plays"
        },
        if all_used {
            "the nearest other zone"
        } else {
            "the zone at their key"
        },
    );
    for (m, name) in names.iter().enumerate() {
        let zone = median(rows.iter().map(|r| r[m].0).collect());
        let fitted = median(rows.iter().map(|r| r[m].1).collect());
        let wins = rows.iter().filter(|r| r[m].1 <= r[m].0).count();
        out += &format!(
            "  {name}: zone {zone:.1}, curves {fitted:.1}; curves as close or closer for {wins} of {}\n",
            rows.len()
        );
    }
    out
}

/// Per layer, how far each measure moves from one recorded key to the next on the same
/// string: the median and the most, and the notes furthest from both neighbours.
pub fn report(manifest: &Manifest, rungs: &[Rung]) -> String {
    let mut out = String::new();
    for (l, layer) in manifest.layers.iter().enumerate() {
        let mut notes: Vec<&Rung> = rungs.iter().filter(|r| r.layer == l).collect();
        notes.sort_by_key(|r| (r.group, r.key));
        let steps: Vec<(&Rung, &Rung)> = (notes.windows(2))
            .filter(|w| w[0].group == w[1].group)
            .map(|w| (w[0], w[1]))
            .collect();
        let summary = |f: &dyn Fn(&Rung, &Rung) -> f32| -> String {
            let mut v: Vec<f32> = steps
                .iter()
                .map(|(a, b)| f(a, b))
                .filter(|x| x.is_finite())
                .collect();
            v.sort_by(f32::total_cmp);
            let median = v.get(v.len() / 2).copied().unwrap_or(f32::NAN);
            let most = v.last().copied().unwrap_or(f32::NAN);
            format!("{median:.1}, {most:.1}")
        };
        out += &format!(
            "{} {}: {} notes, {} steps. Median and most step: level {} dB; start {} dB; fall {} dB/s; attack noise {} dB\n",
            manifest.name,
            layer.name,
            notes.len(),
            steps.len(),
            summary(&|a, b| (a.level_db - b.level_db).abs()),
            summary(&|a, b| spectrum_difference_db(&a.start, &b.start)),
            summary(&|a, b| decay_difference(&a.decay, &b.decay)),
            summary(&|a, b| (a.noise_db - b.noise_db).abs()),
        );
        // Each note against the mean of its two neighbours on its string: the outliers.
        let mut odd: Vec<(f32, String)> = Vec::new();
        for w in notes.windows(3).filter(|w| w[0].group == w[2].group) {
            let (a, n, b) = (w[0], w[1], w[2]);
            let level = n.level_db - (a.level_db + b.level_db) / 2.0;
            let start = spectrum_difference_db(&n.start, &a.start)
                .min(spectrum_difference_db(&n.start, &b.start));
            let fall =
                decay_difference(&n.decay, &a.decay).min(decay_difference(&n.decay, &b.decay));
            let noise = n.noise_db - (a.noise_db + b.noise_db) / 2.0;
            odd.push((
                level.abs() / 3.0 + start / 3.0 + fall / 10.0 + noise.abs() / 6.0,
                format!(
                    "  {} {} ({}): level {level:+.1} dB, start {start:.1} dB, fall {fall:.1} dB/s, noise {noise:+.1} dB",
                    layer.name,
                    key_name(n.key),
                    n.name,
                ),
            ));
        }
        odd.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, line) in odd.iter().take(5) {
            out += line;
            out += "\n";
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_starts_from_its_own_zone_where_layers_overlap() {
        // Two layers over C4, their ranges overlapping at 0.4–0.6, both checked in there.
        let zone = |layer, velocities| Planned {
            keys: (59, 61),
            velocities,
            layer,
            recorded: layer,
        };
        let planned = [zone(0, (0.0, 0.6)), zone(1, (0.4, 1.0))];
        assert_eq!(starting_zone(&planned, 60, 0, 0.5), Some(0));
        assert_eq!(starting_zone(&planned, 60, 1, 0.55), Some(1));
        // A layer not recorded at a key starts from the zone playing its velocity there.
        assert_eq!(starting_zone(&planned[..1], 60, 1, 0.55), Some(0));
        assert_eq!(starting_zone(&planned, 62, 0, 0.5), None);
    }

    #[test]
    fn a_tone_reads_its_mean_square_at_1_khz_whatever_its_rate() {
        // The guitar's recordings are at 96 kHz, its zones play at 44.1.
        let at = [44_100.0, 48_000.0, 96_000.0_f32].map(|rate| {
            let tone: Vec<f32> = (0..rate as usize)
                .map(|i| 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / rate).sin())
                .collect();
            first_loudness(&tone, rate)
        });
        // A sine of 0.5 has a mean square of 0.125; A-weighting passes 1 kHz as it is.
        for db in at {
            assert!((db - 10.0 * 0.125_f32.log10()).abs() < 0.05, "{at:?}");
        }
    }

    #[test]
    fn a_stray_note_neither_tilts_a_curve_nor_pulls_it_past_its_notes() {
        // Notes a key apart, falling a little more each key, and one stray among them, as
        // the guitar's mf A♭2's second overtone at −34 dB/s against its neighbours' −4 to −10.
        let points: Vec<(f32, f32)> = (40..=52_u8)
            .map(|k| {
                let trend = -4.0 - 0.5 * f32::from(k - 40);
                (f32::from(k), if k == 44 { -34.0 } else { trend })
            })
            .collect();
        let (at_end, at_stray) = (curve(&points, 40.0), curve(&points, 44.0));
        assert!((at_end + 4.0).abs() < 0.5, "{at_end}");
        assert!((at_stray + 6.0).abs() < 0.5, "{at_stray}");
        // Read past its notes, a line through them goes no further out than they do.
        let past = curve(&[(40.0, -4.0), (41.0, -5.0), (42.0, -6.0)], 38.0);
        assert_eq!(past, -4.0);
    }

    #[test]
    fn a_high_overtones_stray_fall_takes_its_neighbours_and_a_low_one_keeps_its_own() {
        // A note at 500 Hz: its overtones from the 5th lie over 2 kHz.
        let curves = [
            -10.0,
            -20.0,
            -30.0,
            -50.0,
            -80.0,
            -120.0,
            -35.0,
            -200.0,
            -260.0,
            f32::NAN,
            -380.0,
        ];
        let steadied = steady(&curves, 500.0, 0.0);
        // Up to 2 kHz each keeps its own, as the guitar's E2's second overtone, its ring.
        assert_eq!(steadied[..4], curves[..4]);
        // The stray 7th falls as those around it; the 10th, never measured, stays out.
        assert_eq!(steadied[6], -120.0);
        assert!(steadied[9].is_nan());
    }

    #[test]
    fn noise_apart_reads_its_power_over_the_tones_at_the_start() {
        let n = RATE as usize;
        let tone: Vec<f32> = (0..n)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / RATE).sin())
            .collect();
        // White noise 20 dB under the sine's 0.5, then far louder past the start.
        let mut seed = 7_u32;
        let noise: Vec<f32> = (0..n)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
                let gain = if i < (APART_SECONDS * RATE) as usize {
                    0.015_f32.sqrt()
                } else {
                    10.0
                };
                gain * white
            })
            .collect();
        let read = noise_over_tone_db(&noise, &tone);
        assert!((read + 20.0).abs() < 0.5, "{read} dB");
    }

    #[test]
    fn a_made_notes_noise_bands_follow_its_octaves() {
        use synth_core::instrument::MAX_NOISE_BANDS;
        // Each octave's power as the bands play it, by its density at its middle, as
        // `noise_shape` sets it.
        let played = |noise: &NoiseLayer, lo: f32| {
            let density: f32 = (noise.bands().iter())
                .map(|b| {
                    let band = crate::noise::Band {
                        filter: b.filter,
                        gain: b.gain,
                    };
                    band.density(lo * std::f32::consts::SQRT_2, RATE)
                })
                .sum();
            10.0 * (density * lo).log10()
        };
        // Flat per Hz, then darkening 6 dB an octave over 2 kHz, as the recordings' attack
        // noise is; and darkening from the start, 40 dB over the six octaves.
        for octaves in [
            [-30.0, -27.0, -24.0, -21.0, -24.0, -27.0],
            [-10.0, -15.0, -22.0, -30.0, -40.0, -50.0],
        ] {
            let noise = made_noise(&octaves, MAX_NOISE_BANDS).unwrap();
            let off: Vec<f32> = (NOISE_OCTAVES.iter().zip(octaves))
                .map(|(&lo, want)| played(&noise, lo) - want)
                .collect();
            // Its level is set as it plays: only the shape counts.
            let level = median(off.clone()).unwrap();
            assert!(
                off.iter().all(|o| (o - level).abs() < 3.0),
                "{octaves:?}: {off:?}"
            );
        }
    }

    #[test]
    fn a_made_zones_noise_off_its_want_is_set_to_it_as_it_plays() {
        use synth_core::instrument::{FilterMode, NoiseBand, NoiseFilter, Sound};
        // G3 as a made zone is: one partial under a flat amp, its noise at its own level
        // through one band at `gain`.
        let zone = |gain: f32| {
            let mut sound = Sound::init();
            sound.tone_gain = 0.0;
            let flat = || envelopes::envelope(&[(0.0, 1.0), (2.0, 1.0)], None).unwrap();
            let partial = Partial {
                ratio: 1.0,
                gain: 0.5,
                attack: 0.0,
                decay: 3.0,
                knee: None,
                decay2: None,
                beat: None,
            };
            sound.partials = Some(Partials::new(flat(), vec![partial]).unwrap());
            let filter = NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2000.0,
                q: 0.707,
            };
            let mut noise = NoiseLayer::new(flat(), vec![NoiseBand::new(filter, gain)]).unwrap();
            noise.follows_amp = false;
            sound.noise = Some(noise);
            let mut zone = Zone::everywhere(sound);
            zone.root = 55;
            zone
        };
        let (voice, played) = (VoiceSettings::default(), (55, 0.8));
        // 9 dB up within the bands' reach, 9 dB down, and 18 dB up past it, which the
        // tone gives up instead.
        for (gain, by) in [(1.0, 9.0), (1.0, -9.0), (8.0, 18.0)] {
            let mut zone = zone(gain);
            let want = noise_apart_db(&zone, voice, played).unwrap() + by;
            set_noise_apart(&mut zone, voice, played, want).unwrap();
            let read = noise_apart_db(&zone, voice, played).unwrap();
            assert!((read - want).abs() < 0.5, "{read} dB for {want}");
        }
    }

    #[test]
    fn noise_is_shaped_octave_by_octave_and_an_unmeasured_octave_takes_its_neighbours() {
        // Its power in each bin, a bin a Hz.
        let spectrum = |octaves: &[f32]| {
            let mut noise = shaped_noise(44_100, 1, octaves);
            let fft = RealFftPlanner::<f32>::new().plan_fft_forward(noise.len());
            let mut spectrum = fft.make_output_vec();
            fft.process(&mut noise, &mut spectrum).unwrap();
            spectrum.iter().map(|c| c.norm_sqr()).collect::<Vec<f32>>()
        };
        let sum = |p: &[f32], from: usize, to: usize| p[from..to].iter().sum::<f32>();
        // Every octave measured holds the same, and the two not measured take their
        // neighbour's: from 500 Hz to 8 kHz, clear of the ends, every octave holds the same.
        let even = spectrum(&[-20.0, -20.0, -20.0, -20.0, f32::NAN, f32::NAN]);
        for lo in [1000, 2000, 4000] {
            let at = 10.0 * (sum(&even, lo, 2 * lo) / sum(&even, 500, 1000)).log10();
            assert!(at.abs() < 0.6, "{lo} Hz: {at}");
        }
        // 2–4 kHz and up 20 dB down. Per Hz, 2 kHz lies halfway over the octaves from the
        // middle of 1–2 kHz to that of 2–4 kHz, which lies 20 dB and its octave's 3 dB
        // under the first: so 2 kHz lies 11.5 dB under it.
        let step = spectrum(&[0.0, 0.0, 0.0, -20.0, -20.0, -20.0]);
        let at = 10.0 * (sum(&step, 1950, 2050) / 100.0 / (sum(&step, 1380, 1450) / 70.0)).log10();
        assert!((at + 11.5).abs() < 1.0, "{at}");
    }

    #[test]
    fn an_attacks_noise_is_read_octave_by_octave() {
        // A3 in noise shaped to hold 2 dB less each octave up: read back, each octave
        // holds 2 dB less. (The lowest and highest octaves are left out: the noise's power
        // per Hz holds under the first's middle and over the last's.)
        let (rate, f0) = (44_100.0_f32, 220.0_f32);
        let noise = shaped_noise(rate as usize, 7, &[0.0, -2.0, -4.0, -6.0, -8.0, -10.0]);
        let scale = 0.006 / mean(noise.iter().map(|x| x * x)).sqrt();
        let signal: Vec<f32> = (noise.iter().enumerate())
            .map(|(i, n)| 0.5 * (std::f32::consts::TAU * f0 * i as f32 / rate).sin() + scale * n)
            .collect();
        let rung = measure_as("A3", 57, 0, 0, &analyse(&signal, rate, f0));
        let octaves = &rung.noise_octaves[1..5];
        for w in octaves.windows(2) {
            assert!((w[1] - w[0] + 2.0).abs() < 1.5, "{:?}", rung.noise_octaves);
        }
    }

    #[test]
    fn an_overtone_sunk_into_the_noise_reads_its_own_fall() {
        // A3, its 10th overtone falling 100 dB/s from 25 dB under the fundamental into
        // noise beside it some 35 dB under that: within the 40 dB its fall is read over,
        // from 0.35 s on it reads the noise, which holds.
        let (rate, f0) = (44_100.0_f32, 220.0_f32);
        let mut seed = 1_u32;
        let signal: Vec<f32> = (0..(2.0 * rate) as usize)
            .map(|i| {
                let t = i as f32 / rate;
                let tone = |k: f32, db: f32, fall: f32| {
                    10.0_f32.powf((db + fall * t) / 20.0)
                        * (std::f32::consts::TAU * k * f0 * t).sin()
                };
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
                0.5 * (tone(1.0, 0.0, -5.0)
                    + tone(2.0, -6.0, -8.0)
                    + tone(3.0, -10.0, -10.0)
                    + tone(10.0, -25.0, -100.0))
                    + 0.006 * white
            })
            .collect();
        let rung = measure_as("A3", 57, 0, 0, &analyse(&signal, rate, f0));
        assert!((rung.decay[9] + 100.0).abs() < 15.0, "{:?}", rung.decay);
    }

    #[test]
    fn a_swelling_fundamental_is_drawn_and_a_steep_rise_left_out() {
        // Notes two keys apart around E3 whose fundamental swells 3 dB/s over its first
        // second, as an electric piano's ff B1 does, whose 3rd swells 5.4, just under the
        // steepest drawn, and whose 5th rises 40 dB/s, as the attack's noise reads.
        let rung = |key: u8| Rung {
            name: key_name(key),
            key,
            layer: 0,
            group: 0,
            level_db: -10.0,
            loudness_db: -20.0,
            start: (0..8).map(|k| -3.0 - 3.0 * k as f32).collect(),
            decay: (0..8)
                .map(|k| match k {
                    0 => 3.0,
                    2 => 5.4,
                    4 => 40.0,
                    _ => -8.0 - 2.0 * k as f32,
                })
                .collect(),
            late: (0..8).map(|k| -4.0 - 2.0 * k as f32).collect(),
            noise_db: -40.0,
            noise_octaves: vec![f32::NAN; NOISE_OCTAVES.len()],
            held: held::Held::none(),
            noise_apart_db: f32::NAN,
            stretch: 0.0,
            seconds: 2.0,
        };
        let rungs: Vec<Rung> = (48..=56).step_by(2).map(rung).collect();
        let all: Vec<&Rung> = rungs.iter().collect();
        let measured: Vec<Measured> = rungs.iter().map(as_measured).collect();
        let start = Model::fit(&measured.iter().collect::<Vec<_>>());
        // `made_settings`' form, with no attack noise.
        let settings = Settings {
            keyframes: 1,
            partials: MAX_PARTIALS,
            stretched: true,
            noise_bands: 0,
            hold: Hold::Ring,
            release: 0.3,
            tune: false,
            noise_past_partials: false,
            noise_band_levels: false,
            carrier: Carrier::Own,
            fine_tables: false,
            noise_follows_amp: false,
            beats: false,
        };
        let mut zone = Zone::everywhere(synth_core::instrument::Sound::init());
        let voice = VoiceSettings::default();
        make_zone(
            &mut zone,
            &rungs[2],
            (&all, &all),
            &start,
            (52, 0, 0),
            (0.55, 0.0, voice),
            &settings,
        )
        .unwrap();
        let partials = zone.sound.partials.expect("made zones draw partials");
        let of = |n: f32| (partials.partials().iter()).find(|p| (p.ratio - n).abs() < 0.01);
        let fundamental = of(1.0).expect("the swelling fundamental drawn");
        // At the slowest fall over its first second, then its late one.
        let (decay, decay2) = (fundamental.decay, fundamental.decay2.unwrap());
        assert!(
            (decay - 60.0 / -MADE_SLOWEST_FALL).abs() < 0.01,
            "{fundamental:?}"
        );
        assert!((decay2 - 15.0).abs() < 0.01, "{fundamental:?}");
        assert!(of(3.0).is_some(), "the swell just under the steepest drawn");
        assert!(of(5.0).is_none(), "the steep rise left out");
        assert!(of(2.0).is_some());
    }
}
