//! Fitting a measured note into the POC's instrument model (MVP design §5.6): wave
//! keyframes drawn as curves from the measured overtones, the measured amp and pitch
//! envelopes, a morph through the keyframes and one noise band. Also the spectral
//! keyframes a note needs, and where they go.

use std::f64::consts::TAU;
use std::sync::Arc;

use synth_core::bake::{Baker, DISPLAY_HARMONICS, TABLE_LEN, level_for, top_harmonic};
use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::Envelope;
use synth_core::instrument::{Instrument, InstrumentBaker, NoiseLayer, Sound};
use synth_core::offline::Offline;
use synth_core::rdp;
use synth_core::wave::{Harmonics, MAX_HARMONICS, Wave};

use crate::analysis::{NoiseProfile, Note, RANGE_DB, median};
use crate::envelopes::{self, thin_level};
use crate::measure::pitch_summary;
use crate::noise::Band;
use crate::pitch;

/// Drawn waves stay within this of the sampled cycle (peak 1).
const WAVE_TOLERANCE: f32 = 0.002;
/// Amp and noise envelopes stay within this many dB of the measured levels...
pub(crate) const LEVEL_TOLERANCE_DB: f32 = 0.5;
/// ...down to this level, below which they count as silent.
pub(crate) const LEVEL_FLOOR: f32 = 1e-4;
/// The pitch envelope stays within this of the measured pitch, semitones.
pub(crate) const PITCH_TOLERANCE: f32 = 0.01;
/// The pitch envelope follows the measured pitch down to this far under the note's
/// peak, dB. In quieter frames the pitch readings scatter by tens of cents from frame
/// to frame, so those frames hold the last trusted pitch.
const PITCH_RANGE_DB: f32 = 30.0;
/// The measured pitch is median-filtered over this many frames (30 ms), which drops
/// single-frame misreadings and keeps a vibrato cycle (100–300 ms) intact; over 50 ms it
/// took a fifth off a 10 Hz wobble's depth.
const PITCH_MEDIAN: usize = 3;
/// A note whose first pitch reading is more than this far off its own pitch (nearer a
/// neighbouring note than its own), cents, starts on a slide from the previous note of
/// the run it was cut from...
const SLIDE_CENTS: f32 = 50.0;
/// ...and its pitch envelope starts where its pitch first comes within this of its own.
const SLIDE_END_CENTS: f32 = 30.0;
/// Neighbouring keyframes differ by at most this much in any overtone within [`RANGE_DB`]
/// of either one's strongest, dB, as far as the keyframe budget allows. The engine morphs
/// amplitudes linearly, so an overtone that falls evenly in dB between two keyframes this
/// far apart is off by up to 20·log10((1 + r) / (2·√r)) dB halfway, r = 10^(−D / 20):
/// 1.9 dB at 12 dB, 2.9 dB at 15 (analysis spike, finding 8).
pub const MAX_STEP_DB: f32 = 12.0;

/// Shape-only overtone error of following a note with spectral keyframes at frames
/// `keys` (sorted), morphed linearly in time and with each frame's level fitted
/// exactly: the mean difference in dB over `frames`, as in the overtone measure.
pub fn keyframe_error(note: &Note, frames: &[usize], keys: &[usize]) -> f32 {
    let spectra: Vec<Vec<f32>> = keys
        .iter()
        .map(|&k| note.overtones.amps[k].clone())
        .collect();
    morph_error(note, frames, keys, &spectra)
}

/// [`keyframe_error`], with the keyframes at `keys` playing `spectra` (overtone
/// amplitudes, scaled as the engine scales them) rather than the note's own frames there.
pub fn morph_error(note: &Note, frames: &[usize], keys: &[usize], spectra: &[Vec<f32>]) -> f32 {
    let mut baker = Baker::new();
    let shapes: Vec<Vec<f32>> = spectra
        .iter()
        .map(|s| keyframe_shape(&mut baker, s))
        .collect();
    let mut sum = 0.0;
    let mut count = 0;
    for &j in frames {
        let shape = morph_shape(keys, &shapes, j);
        let actual = &note.overtones.amps[j];
        let level = dot(actual, &shape) / dot(&shape, &shape).max(1e-30);
        let strongest = actual.iter().copied().fold(0.0_f32, f32::max);
        let keep = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
        for (&a, &s) in actual.iter().zip(&shape) {
            if a >= keep {
                sum += (20.0 * ((level * s).max(1e-12) / a).log10()).abs();
                count += 1;
            }
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

/// The largest change in level between frames `a` and `b`, in dB, over the overtones
/// within [`RANGE_DB`] of either frame's strongest; each frame is scaled to unit power
/// first, so only the spectrum's shape counts.
pub fn step_db(note: &Note, a: usize, b: usize) -> f32 {
    let (a, b) = (unit(&note.overtones.amps[a]), unit(&note.overtones.amps[b]));
    let floor =
        |v: &[f32]| v.iter().copied().fold(0.0_f32, f32::max) * 10.0_f32.powf(-RANGE_DB / 20.0);
    let (floor_a, floor_b) = (floor(&a), floor(&b));
    a.iter()
        .zip(&b)
        .filter(|&(&x, &y)| x >= floor_a || y >= floor_b)
        .map(|(&x, &y)| (20.0 * (x.max(1e-12) / y.max(1e-12)).log10()).abs())
        .fold(0.0, f32::max)
}

/// Picks up to `count` keyframes among `frames` (in time order), returned in time order:
/// the ones whose morph follows the note best, with the lowest [`keyframe_error`] any
/// `count` of them reach.
///
/// The error of each frame depends only on the keyframes either side of it, so the best
/// set is found exactly, by dynamic programming over where each keyframe goes. A
/// spectrum that changes fast, such as a release that darkens quickly, so gets keyframes
/// as densely as its error needs, also after a long, steady stretch (analysis spike,
/// finding 8), while a vibrato's shimmer, which no keyframes follow, draws none.
pub fn pick_keyframes(note: &Note, frames: &[usize], count: usize) -> Vec<usize> {
    pick_keyframes_with(note, frames, count, &[])
}

/// Frames [`pick_keyframes`] and [`refine_keyframes`] work on, at most: picking takes
/// time cubic in them.
const PICK_FRAMES: usize = 300;

/// `frames`, every so many kept to leave at most [`PICK_FRAMES`]. shortcut: a long note
/// (a ringing string's 5–12 s) is followed at a coarser step; upgrade if its fast changes
/// get lost.
fn thinned(frames: &[usize]) -> Vec<usize> {
    let stride = frames.len().div_ceil(PICK_FRAMES).max(1);
    frames.iter().step_by(stride).copied().collect()
}

/// [`pick_keyframes`], with the keyframes `forced` (such as a sustain loop's ends) among
/// them, counting towards `count`.
pub fn pick_keyframes_with(
    note: &Note,
    frames: &[usize],
    count: usize,
    forced: &[usize],
) -> Vec<usize> {
    let frames = &thinned(frames);
    let mut candidates: Vec<usize> = frames.iter().chain(forced).copied().collect();
    candidates.sort_unstable();
    candidates.dedup();
    let forced: Vec<bool> = candidates.iter().map(|c| forced.contains(c)).collect();
    let required = forced.iter().filter(|&&f| f).count();
    let count = count.max(required).min(candidates.len());
    if count == 0 {
        return Vec::new();
    }
    let n = candidates.len();
    let mut baker = Baker::new();
    let shapes: Vec<Vec<f32>> = candidates
        .iter()
        .map(|&c| keyframe_shape(&mut baker, &note.overtones.amps[c]))
        .collect();
    let norms: Vec<f32> = shapes.iter().map(|s| dot(s, s)).collect();
    // Each counted frame: its overtones within RANGE_DB of its strongest, as (index,
    // level in dB), and its dot product with every candidate's shape.
    type Counted = (Vec<(usize, f32)>, Vec<f32>);
    let counted: Vec<Counted> = frames
        .iter()
        .map(|&j| {
            let actual = &note.overtones.amps[j];
            let strongest = actual.iter().copied().fold(0.0_f32, f32::max);
            let keep = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
            let kept = (0..actual.len())
                .filter(|&k| actual[k] >= keep)
                .map(|k| (k, 20.0 * actual[k].max(1e-30).log10()))
                .collect();
            (kept, shapes.iter().map(|s| dot(actual, s)).collect())
        })
        .collect();
    // The summed error of counted frame `f` played as `1 − w` of candidate `a` and `w` of
    // candidate `b`, its level fitted.
    let error = |f: usize, a: usize, b: usize, w: f32| -> f32 {
        let (kept, dots) = &counted[f];
        let cross = if w > 0.0 {
            dot(&shapes[a], &shapes[b])
        } else {
            0.0
        };
        let power =
            (1.0 - w) * (1.0 - w) * norms[a] + 2.0 * w * (1.0 - w) * cross + w * w * norms[b];
        let level = (dots[a] + w * (dots[b] - dots[a])) / power.max(1e-30);
        let level_db = 20.0 * level.max(1e-30).log10();
        kept.iter()
            .map(|&(k, actual_db)| {
                let s = shapes[a][k] + w * (shapes[b][k] - shapes[a][k]);
                (level_db + 20.0 * s.max(1e-12 / level.max(1e-30)).log10() - actual_db).abs()
            })
            .sum()
    };
    // The counted frames from candidate `a` up to (not including) candidate `b`.
    let between = |a: usize, b: usize| {
        frames.partition_point(|&j| j < candidates[a])..frames.partition_point(|&j| j < b)
    };
    // head[b]: the frames before candidate b, played as b; tail[a]: from candidate a on,
    // played as a.
    let head: Vec<f32> = (0..n)
        .map(|b| {
            (0..frames.partition_point(|&j| j < candidates[b]))
                .map(|f| error(f, b, b, 0.0))
                .sum()
        })
        .collect();
    let tail: Vec<f32> = (0..n)
        .map(|a| {
            (frames.partition_point(|&j| j < candidates[a])..frames.len())
                .map(|f| error(f, a, a, 0.0))
                .sum()
        })
        .collect();
    // A keyframe may follow another only if no forced one lies between them.
    let next_forced: Vec<usize> = (0..n)
        .map(|a| (a + 1..n).find(|&c| forced[c]).unwrap_or(n))
        .collect();
    let first_forced = forced.iter().position(|&f| f).unwrap_or(n);
    let last_forced = forced.iter().rposition(|&f| f).unwrap_or(0);
    // best[m][b]: the least error of the frames before candidate b, with m + 1 keyframes,
    // the last at b; from[m][b]: the keyframe before it.
    let mut best = vec![vec![f32::INFINITY; n]; count];
    let mut from = vec![vec![usize::MAX; n]; count];
    // segment[a][b - a - 1]: the frames from candidate a up to candidate b, morphed from
    // a to b.
    let segment: Vec<Vec<f32>> = (0..n)
        .map(|a| {
            (a + 1..=next_forced[a].min(n - 1))
                .map(|b| {
                    let span = (candidates[b] - candidates[a]) as f32;
                    between(a, candidates[b])
                        .map(|f| error(f, a, b, (frames[f] - candidates[a]) as f32 / span))
                        .sum()
                })
                .collect()
        })
        .collect();
    // The first keyframe lies at or before the first forced one.
    let firsts = first_forced.min(n - 1) + 1;
    best[0][..firsts].copy_from_slice(&head[..firsts]);
    for m in 1..count {
        for a in 0..n {
            if !best[m - 1][a].is_finite() {
                continue;
            }
            for (b, cost) in (a + 1..).zip(&segment[a]) {
                let total = best[m - 1][a] + cost;
                if total < best[m][b] {
                    best[m][b] = total;
                    from[m][b] = a;
                }
            }
        }
    }
    let Some((mut m, mut b, _)) = (required.max(1) - 1..count)
        .flat_map(|m| (last_forced..n).map(move |b| (m, b)))
        .map(|(m, b)| (m, b, best[m][b] + tail[b]))
        .filter(|x| x.2.is_finite())
        .min_by(|x, y| x.2.total_cmp(&y.2))
    else {
        return Vec::new();
    };
    let mut keys = vec![candidates[b]];
    while m > 0 {
        b = from[m][b];
        m -= 1;
        keys.push(candidates[b]);
    }
    keys.reverse();
    keys
}

/// Rounds of [`refine_keyframes`].
const REFINE_ROUNDS: usize = 4;
/// Under the measure's range, how much a dB off a frame's measured level weighs against
/// a dB over the range's floor or off a counted frame: enough only to break ties.
const TIE: f32 = 1e-3;

/// Spectra for keyframes at frames `keys` (sorted) that follow `frames` of the note
/// closer than the note's own spectra at `keys` do, as the overtone measure counts it
/// (MVP design §5.3), scaled as the engine plays them. A frame's spectrum holds the one
/// moment it was measured, which a vibrato's shimmer sways around, and the engine's
/// linear blend between two keyframes lifts their weaker overtones; so each overtone of
/// each keyframe in turn is set where the frames it is morphed into, their levels
/// fitted, come closest in dB. The keyframes at the indices in `tied` (a sustain loop's
/// ends) share one spectrum.
pub fn refine_keyframes(
    note: &Note,
    frames: &[usize],
    keys: &[usize],
    tied: Option<(usize, usize)>,
) -> Vec<Vec<f32>> {
    let frames = &thinned(frames);
    let mut baker = Baker::new();
    let mut shapes: Vec<Vec<f32>> = keys
        .iter()
        .map(|&k| keyframe_shape(&mut baker, &note.overtones.amps[k]))
        .collect();
    let groups: Vec<Vec<usize>> = match tied {
        Some((a, b)) if a != b => {
            let shared: Vec<f32> = shapes[a]
                .iter()
                .zip(&shapes[b])
                .map(|(x, y)| 0.5 * (x + y))
                .collect();
            shapes[a] = keyframe_shape(&mut baker, &shared);
            shapes[b] = shapes[a].clone();
            (0..keys.len())
                .filter(|&i| i != b)
                .map(|i| if i == a { vec![a, b] } else { vec![i] })
                .collect()
        }
        _ => (0..keys.len()).map(|i| vec![i]).collect(),
    };
    // Each frame: the keyframes it is morphed between and the share of the second.
    let between: Vec<(usize, usize, f32)> =
        frames.iter().map(|&j| morph_weights(keys, j)).collect();
    let db = |x: f32| 20.0 * x.max(1e-12).log10();
    for _ in 0..REFINE_ROUNDS {
        let levels: Vec<f32> = frames
            .iter()
            .zip(&between)
            .map(|(&j, &(a, b, w))| {
                let shape: Vec<f32> = shapes[a]
                    .iter()
                    .zip(&shapes[b])
                    .map(|(x, y)| x + w * (y - x))
                    .collect();
                dot(&note.overtones.amps[j], &shape) / dot(&shape, &shape).max(1e-30)
            })
            .collect();
        let keeps: Vec<f32> = frames
            .iter()
            .map(|&j| {
                let strongest = note.overtones.amps[j]
                    .iter()
                    .copied()
                    .fold(0.0_f32, f32::max);
                strongest * 10.0_f32.powf(-RANGE_DB / 20.0)
            })
            .collect();
        for group in &groups {
            for k in 0..shapes[group[0]].len() {
                // Each frame the group plays in: its share of the group, the other
                // keyframe's part, the level wanted of the blend in dB, and for a frame
                // whose overtone is under the measure's range, the range's floor there.
                // Such a frame isn't counted, but the blend mustn't rise over the floor
                // there either: a keyframe pulled up to meet the one counted frame it
                // barely plays in plays an overtone the note doesn't have everywhere else.
                // Under the floor, its measured level only breaks ties.
                let terms: Vec<(f32, f32, f32, Option<f32>)> = frames
                    .iter()
                    .zip(&between)
                    .zip(levels.iter().zip(&keeps))
                    .filter_map(|((&j, &(a, b, w)), (&level, &keep))| {
                        let share = |i: usize| {
                            if a == b {
                                f32::from(u8::from(i == a))
                            } else if i == a {
                                1.0 - w
                            } else if i == b {
                                w
                            } else {
                                0.0
                            }
                        };
                        let c: f32 = group.iter().map(|&i| share(i)).sum();
                        let rest =
                            (1.0 - w) * shapes[a][k] + w * shapes[b][k] - c * shapes[group[0]][k];
                        let amp = note.overtones.amps[j][k];
                        let floor = (amp < keep).then(|| db(keep / level));
                        (c > 0.0 && level > 0.0).then(|| (c, rest.max(0.0), db(amp / level), floor))
                    })
                    .collect();
                let cost = |x: f32| -> f32 {
                    terms
                        .iter()
                        .map(|&(c, rest, want, floor)| {
                            let played = db(c * x + rest);
                            match floor {
                                None => (played - want).abs(),
                                Some(floor) => {
                                    (played - floor).max(0.0) + TIE * (played - want).abs()
                                }
                            }
                        })
                        .sum()
                };
                // The cost is least where some frame is met exactly (its level or its
                // floor), or where it is now.
                let current = shapes[group[0]][k];
                let meets = |c: f32, rest: f32, want: f32| (10.0_f32.powf(want / 20.0) - rest) / c;
                let best = std::iter::once(Some(current))
                    .chain(terms.iter().flat_map(|&(c, rest, want, floor)| {
                        [Some(meets(c, rest, want)), floor.map(|f| meets(c, rest, f))]
                    }))
                    .flatten()
                    .filter(|&x| x > 0.0)
                    .map(|x| (x, cost(x)))
                    .min_by(|p, q| p.1.total_cmp(&q.1))
                    .map_or(current, |p| p.0);
                for &i in group {
                    shapes[i][k] = best;
                }
            }
        }
        for shape in &mut shapes {
            *shape = keyframe_shape(&mut baker, shape);
        }
    }
    shapes
}

/// The keyframes frame `j` is morphed between, as indices into `keys` (sorted), and the
/// share of the second: by time between the keyframes either side of it; before the
/// first and after the last, that keyframe alone.
fn morph_weights(keys: &[usize], j: usize) -> (usize, usize, f32) {
    let after = keys.partition_point(|&k| k <= j);
    if after == 0 {
        return (0, 0, 0.0);
    }
    if after == keys.len() {
        return (after - 1, after - 1, 0.0);
    }
    let (k0, k1) = (keys[after - 1], keys[after]);
    (after - 1, after, (j - k0) as f32 / (k1 - k0) as f32)
}

/// The keyframe shapes blended for frame `j` ([`morph_weights`]).
fn morph_shape(keys: &[usize], shapes: &[Vec<f32>], j: usize) -> Vec<f32> {
    let (a, b, w) = morph_weights(keys, j);
    shapes[a]
        .iter()
        .zip(&shapes[b])
        .map(|(x, y)| x + w * (y - x))
        .collect()
}

/// Mean difference in dB between two spectra, each scaled to unit power first, over
/// the overtones of `intended` within [`RANGE_DB`] of its strongest.
fn shape_difference_db(intended: &[f32], actual: &[f32]) -> f32 {
    let (a, b) = (unit(intended), unit(actual));
    let strongest = a.iter().copied().fold(0.0_f32, f32::max);
    let keep = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
    let diffs: Vec<f32> = a
        .iter()
        .zip(&b)
        .filter(|&(&x, _)| x >= keep)
        .map(|(&x, &y)| (20.0 * (y.max(1e-12) / x).log10()).abs())
        .collect();
    diffs.iter().sum::<f32>() / diffs.len().max(1) as f32
}

/// `amps` scaled as the engine plays them as a keyframe with sine phases: the baker
/// scales each keyframe's wave to peak at 1, so the morph blends keyframes in that
/// scale, not at equal power.
fn keyframe_shape(baker: &mut Baker, amps: &[f32]) -> Vec<f32> {
    let n = amps.len().min(MAX_HARMONICS);
    let largest = (0..n.min(DISPLAY_HARMONICS)).max_by(|&a, &b| amps[a].total_cmp(&amps[b]));
    let Some(i) = largest.filter(|&i| amps[i] > 0.0) else {
        return unit(amps);
    };
    let wave = Harmonics::new(amps[..n].to_vec(), vec![0.0; n]).expect("finite overtones");
    let scale = baker
        .bake_wave_from(&Wave::Harmonics(wave), 0, false)
        .harmonics()[i]
        / amps[i];
    amps.iter().map(|a| a * scale).collect()
}

pub(crate) fn unit(v: &[f32]) -> Vec<f32> {
    let norm = dot(v, v).sqrt().max(1e-30);
    v.iter().map(|x| x / norm).collect()
}

pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// A POC instrument fitted to a note, and what it took.
#[derive(Clone, Debug, PartialEq)]
pub struct PocFit {
    pub instrument: Instrument,
    /// The frames the keyframes come from.
    pub keyframes: Vec<usize>,
    /// Points in each drawn keyframe.
    pub wave_points: Vec<usize>,
    /// Points in the amp, pitch, morph and noise level envelopes.
    pub envelope_points: [usize; 4],
    /// How far the drawn keyframes' overtones are from the measured spectra they were
    /// drawn from: the largest, over keyframes, of the mean difference in dB over the
    /// overtones the engine plays at this pitch within [`RANGE_DB`] of the strongest.
    pub wave_error_db: f32,
}

/// Fits a POC instrument to a note recorded at `key`: `keyframes` waves picked by
/// [`pick_keyframes`] and drawn as curves, an amp envelope fitted to the overtones the
/// engine keeps at this pitch, the measured pitch as the pitch envelope, and `band` as
/// the noise filter with a level envelope following the measured noise.
///
/// The instrument holds the note for the whole recording: its envelopes have no
/// sustain, and the amp envelope ends where the recording does.
pub fn fit_poc(
    note: &Note,
    key: u8,
    keyframes: usize,
    band: Band,
    noise: &NoiseProfile,
) -> Result<PocFit, String> {
    let frames = note.levels_db.len();
    let time = |j: usize| j as f32 / note.frame_rate();
    let keys = pick_keyframes(note, &note.active(), keyframes);
    if keys.is_empty() {
        return Err("the note has no pitched frames to take keyframes from".to_owned());
    }

    // The overtones the engine plays at this pitch.
    let top = level_for(note.nominal_f0, note.sample_rate)
        .map_or(0, top_harmonic)
        .min(DISPLAY_HARMONICS)
        .min(note.overtones.count());
    let mut baker = Baker::new();
    let mut waves = Vec::new();
    let mut tables = Vec::new();
    let mut wave_error_db = 0.0_f32;
    for &k in &keys {
        let shape = unit(&note.overtones.amps[k]);
        let wave = wave_curve(&shape)?;
        let baked = *baker.bake_curve(&wave).harmonics();
        wave_error_db = wave_error_db.max(shape_difference_db(&shape[..top], &baked[..top]));
        tables.push(baked);
        waves.push(wave);
    }

    // The morph runs through the keyframes at their times.
    let n = keys.len();
    let mut morph_points = vec![(0.0, 0.0)];
    if n > 1 {
        for (i, &k) in keys.iter().enumerate() {
            morph_points.push((time(k), i as f32 / (n - 1) as f32));
        }
    } else {
        morph_points.push((time(frames - 1), 0.0));
    }
    morph_points.dedup_by(|b, a| a.0 == b.0);

    // Fit the amp envelope to those overtones.
    let raw: Vec<f32> = (0..frames)
        .map(|j| {
            let blended = blend(&tables, &morph_points, time(j), n);
            let actual = &note.overtones.amps[j][..top];
            dot(actual, &blended[..top]) / dot(&blended[..top], &blended[..top]).max(1e-30)
        })
        .map(|a| a.max(0.0))
        .collect();
    let peak = raw.iter().copied().fold(0.0_f32, f32::max);
    if peak <= 0.0 {
        return Err("the note has no overtones to fit levels to".to_owned());
    }
    let amp: Vec<f32> = raw.iter().map(|a| a / peak).collect();

    let pitch = pitch_track(note, key);

    // Noise: the engine scales it by amp too, so divide that back out. `1 / peak`
    // converts the recording's units into the instrument's.
    let noise_level: Vec<f32> = (0..frames)
        .map(|j| {
            let wanted = band.gain * noise.envelope[j].sqrt() / peak;
            (wanted / amp[j].max(LEVEL_FLOOR)).min(1.0)
        })
        .collect();

    let amp_env = level_envelope(&amp, time)?;
    let noise_env = level_envelope(&noise_level, time)?;
    let pitch_points: Vec<(f32, f32)> = pitch
        .iter()
        .enumerate()
        .map(|(j, &p)| (time(j), p))
        .collect();
    let pitch_env = envelope(&thin(&pitch_points, PITCH_TOLERANCE))?;
    let morph_env = envelope(&morph_points)?;

    let wave_points = waves.iter().map(|w| w.points().len()).collect();
    let mut sound = Sound::init();
    let mut drawn = waves.into_iter();
    *sound.wave_mut(0).expect("Init has one wave") = drawn.next().expect("one keyframe").into();
    for wave in drawn {
        sound
            .push_wave(wave)
            .ok_or("a keyframe left the wave domain")?;
    }
    let envelope_points =
        [&amp_env, &pitch_env, &morph_env, &noise_env].map(|e| e.curve().points().len());
    sound.amp = amp_env;
    sound.pitch = pitch_env;
    sound.morph = morph_env;
    sound.tone_gain = 1.0;
    sound.noise = Some(NoiseLayer::single(noise_env, band.filter));
    sound.check().map_err(|e| e.to_string())?;
    let instrument = Instrument::new("Analysed", sound);
    Ok(PocFit {
        instrument,
        keyframes: keys,
        wave_points,
        envelope_points,
        wave_error_db,
    })
}

/// The pitch envelope's values, one per frame: semitones from `key`, following the
/// measured pitch where the note is within [`PITCH_RANGE_DB`] of its peak (median
/// filtered over [`PITCH_MEDIAN`] frames), and holding the nearest trusted pitch in
/// the frames before and after. A slide in from the previous note ([`SLIDE_CENTS`]) is
/// dropped: the frames before the pitch first comes within [`SLIDE_END_CENTS`] of the
/// note's own (its median over the sustain) hold that pitch.
pub(crate) fn pitch_track(note: &Note, key: u8) -> Vec<f32> {
    let floor = note.peak_db() - PITCH_RANGE_DB;
    let trusted: Vec<Option<f32>> = note
        .f0
        .iter()
        .zip(&note.levels_db)
        .map(|(f, &level)| f.filter(|_| level >= floor))
        .collect();
    let half = PITCH_MEDIAN / 2;
    let mut filtered: Vec<Option<f32>> = (0..trusted.len())
        .map(|j| {
            trusted[j]?;
            let window = &trusted[j.saturating_sub(half)..(j + half + 1).min(trusted.len())];
            median(window.iter().flatten().copied().collect())
        })
        .collect();
    if let Some(own) = pitch_summary(note).map(|p| p.f0) {
        let off = |f: f32| pitch::cents(f, own).abs();
        let first = filtered.iter().flatten().next().copied();
        let settled = filtered
            .iter()
            .position(|f| f.is_some_and(|f| off(f) <= SLIDE_END_CENTS));
        if let (Some(first), Some(settled)) = (first, settled)
            && off(first) > SLIDE_CENTS
        {
            filtered[..settled].fill(None);
        }
    }
    let base = key_freq(key) as f32;
    let mut last = filtered.iter().flatten().next().copied().unwrap_or(base);
    filtered
        .iter()
        .map(|f| {
            last = f.unwrap_or(last);
            (12.0 * (last / base).log2()).clamp(-48.0, 48.0)
        })
        .collect()
}

/// The baked keyframes' harmonics blended as the engine does at `t`: the morph
/// envelope's value across the keyframes, linearly between the two either side.
pub(crate) fn blend(
    tables: &[[f32; DISPLAY_HARMONICS]],
    morph: &[(f32, f32)],
    t: f32,
    n: usize,
) -> [f32; DISPLAY_HARMONICS] {
    if n < 2 {
        return tables[0];
    }
    let after = morph.partition_point(|p| p.0 <= t);
    let value = if after == 0 {
        morph[0].1
    } else if after == morph.len() {
        morph[morph.len() - 1].1
    } else {
        let (a, b) = (morph[after - 1], morph[after]);
        a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
    };
    let position = value.clamp(0.0, 1.0) * (n - 1) as f32;
    let k0 = (position as usize).min(n - 2);
    let w = position - k0 as f32;
    std::array::from_fn(|h| tables[k0][h] + w * (tables[k0 + 1][h] - tables[k0][h]))
}

/// One cycle with the given harmonic amplitudes (sine phases), sampled at the bake's
/// resolution and drawn as straight segments through the points it needs.
fn wave_curve(harmonics: &[f32]) -> Result<Curve, String> {
    let samples: Vec<f32> = (0..=TABLE_LEN)
        .map(|n| {
            let x = n as f64 / TABLE_LEN as f64;
            harmonics
                .iter()
                .take(TABLE_LEN / 2 - 1)
                .enumerate()
                .map(|(k, &a)| f64::from(a) * (TAU * (k + 1) as f64 * x).sin())
                .sum::<f64>() as f32
        })
        .collect();
    let peak = samples
        .iter()
        .fold(0.0_f32, |m, v| m.max(v.abs()))
        .max(1e-30);
    let points: Vec<(f32, f32)> = samples
        .iter()
        .enumerate()
        .map(|(n, &y)| (n as f32 / TABLE_LEN as f32, 0.999 * y / peak))
        .collect();
    let kept = thin(&points, WAVE_TOLERANCE);
    let segs = vec![Interp::Linear; kept.len() - 1];
    Curve::new(kept.iter().map(|&(x, y)| Point::new(x, y)).collect(), segs)
        .map_err(|e| format!("{e:?}"))
}

/// A level envelope through `levels` (one per frame), thinned as the engine draws it
/// ([`thin_level`]) so quiet stretches keep their shape too.
fn level_envelope(levels: &[f32], time: impl Fn(usize) -> f32) -> Result<Envelope, String> {
    let points: Vec<(f32, f32)> = levels
        .iter()
        .enumerate()
        .map(|(j, &v)| (time(j), v.clamp(0.0, 1.0)))
        .collect();
    let kept = thin_level(&points, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &[]);
    envelope(&kept.iter().map(|&j| points[j]).collect::<Vec<_>>())
}

/// The points of `points` that [`rdp::simplify`] keeps.
fn thin(points: &[(f32, f32)], tolerance: f32) -> Vec<(f32, f32)> {
    rdp::simplify(points, tolerance)
        .into_iter()
        .map(|i| points[i])
        .collect()
}

fn envelope(points: &[(f32, f32)]) -> Result<Envelope, String> {
    envelopes::envelope(points, None)
}

/// Renders `instrument` playing `key` at full velocity for `len` samples through the
/// engine at `sample_rate`: the left channel (an audition note plays in the centre).
pub fn render(instrument: &Instrument, key: u8, sample_rate: f32, len: usize) -> Vec<f32> {
    let mut offline = Offline::new(sample_rate);
    let inst = Arc::new(InstrumentBaker::new().bake(instrument));
    offline.send(Command::SetInstrument { slot: 0, inst });
    offline.send(Command::NoteOn {
        slot: 0,
        key,
        vel: 1.0,
    });
    let stereo = offline.render(len);
    stereo.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;
    use std::ops::RangeInclusive;

    use synth_core::instrument::{FilterMode, MAX_KEYFRAMES, NoiseFilter};

    use super::*;
    use crate::analysis::analyse;
    use crate::measure::compare;

    const SR: f32 = 44_100.0;

    #[test]
    fn a_fast_vibratos_depth_is_kept_in_the_pitch_envelope() {
        // A 10 Hz vibrato ±15 cents, as the violin's high notes waver.
        let steady = crate::synthetic::Sustained {
            vibrato_cents: 0.0,
            drift_cents: 0.0,
            ..crate::synthetic::Sustained::flute()
        };
        let mut note = analyse(&steady.signal(), SR, 440.0);
        let fr = note.frame_rate();
        let cents = |j: usize| 15.0 * (2.0 * PI * 10.0 * j as f32 / fr).sin();
        for (j, f) in note.f0.iter_mut().enumerate() {
            *f = f.map(|_| 440.0 * (cents(j) / 1200.0).exp2());
        }
        let sustain = note.sustain();
        let played: Vec<f32> = pitch_track(&note, 69)[sustain.clone()]
            .iter()
            .map(|s| 100.0 * s)
            .collect();
        let recorded: Vec<f32> = sustain.map(cents).collect();
        let depth = |c: &[f32]| crate::pitch::wobble(c, fr).unwrap().depth_cents;
        let ratio = depth(&played) / depth(&recorded);
        // Measured: the full depth; median-filtered over 50 ms, 27 % shallow, past the
        // vibrato depth target (20 %).
        assert!(ratio > 0.9, "{ratio}");
    }

    /// The pitch envelope (cents from A4) of a steady A4 whose pitch readings, from its
    /// first, are `onset(k)` cents at its k-th frame.
    fn onset_track(onset: impl Fn(usize) -> f32) -> Vec<f32> {
        let steady = crate::synthetic::Sustained {
            vibrato_cents: 0.0,
            drift_cents: 0.0,
            ..crate::synthetic::Sustained::flute()
        };
        let mut note = analyse(&steady.signal(), SR, 440.0);
        let first = note.f0.iter().position(Option::is_some).unwrap();
        for (j, f) in note.f0.iter_mut().enumerate().skip(first) {
            *f = f.map(|_| 440.0 * (onset(j - first) / 1200.0).exp2());
        }
        pitch_track(&note, 69).iter().map(|s| 100.0 * s).collect()
    }

    #[test]
    fn a_slide_in_from_the_previous_note_is_dropped_from_the_pitch_envelope() {
        // Read on the previous note, two semitones down, for 120 ms, then sliding up over
        // 50 ms, as the violin's mf E4 cut from its scale run does.
        let track = onset_track(|k| match k {
            0..12 => -200.0,
            12..17 => -200.0 + 40.0 * (k - 11) as f32,
            _ => 0.0,
        });
        assert!(track[0].abs() <= 30.0, "{:?}", &track[..20]);
    }

    #[test]
    fn a_small_scoop_into_the_note_is_kept_in_the_pitch_envelope() {
        // 40 cents flat for 50 ms, rising onto the pitch over 70 ms.
        let track = onset_track(|k| match k {
            0..5 => -40.0,
            5..12 => -40.0 + 40.0 * (k - 4) as f32 / 7.0,
            _ => 0.0,
        });
        assert!(track[0] < -35.0, "{:?}", &track[..20]);
    }

    /// A 1.2 s A4 whose overtones change from bright to dark, swelling in and out.
    fn changing_note() -> Vec<f32> {
        (0..(1.2 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                let swell = (t / 0.1).min(1.0) * ((1.2 - t) / 0.1).clamp(0.0, 1.0);
                let tilt = 0.4 + 0.4 * t;
                (1..=16)
                    .map(|k| {
                        0.1 * swell * tilt.powi(k - 1) * (2.0 * PI * k as f32 * 440.0 * t).sin()
                    })
                    .sum()
            })
            .collect()
    }

    fn quiet_band() -> Band {
        Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 4000.0,
                q: 1.0,
            },
            gain: 0.0,
        }
    }

    #[test]
    fn more_keyframes_follow_a_changing_spectrum_better() {
        let note = analyse(&changing_note(), SR, 440.0);
        let frames = note.active();
        let errors: Vec<f32> = [1, 2, 4]
            .iter()
            .map(|&n| keyframe_error(&note, &frames, &pick_keyframes(&note, &frames, n)))
            .collect();
        assert!(errors[0] > 2.0, "{errors:?}");
        assert!(errors.windows(2).all(|w| w[1] < w[0]), "{errors:?}");
        assert!(errors[2] < 1.0, "{errors:?}");
    }

    #[test]
    fn keyframes_blend_scaled_as_the_engine_bakes_them() {
        // Two spectra whose waves peak differently against their power.
        let mut baker = Baker::new();
        for amps in [vec![1.0, 0.0, 0.5, 0.0, 0.3], vec![0.2, 1.0, 0.1, 0.05]] {
            let shape = keyframe_shape(&mut baker, &amps);
            let wave = Harmonics::new(amps.clone(), vec![0.0; amps.len()]).unwrap();
            let baked = *baker
                .bake_wave_from(&Wave::Harmonics(wave), 0, false)
                .harmonics();
            for (k, (s, b)) in shape.iter().zip(&baked).enumerate() {
                assert!(
                    (s - b).abs() < 1e-5,
                    "{amps:?}, overtone {k}: {s} against {b}"
                );
            }
        }
    }

    #[test]
    fn the_keyframes_picked_are_the_best_any_as_many_reach() {
        let note = analyse(&changing_note(), SR, 440.0);
        let frames: Vec<usize> = note.active().into_iter().step_by(8).collect();
        let picked = keyframe_error(&note, &frames, &pick_keyframes(&note, &frames, 3));
        let mut best = f32::INFINITY;
        for a in 0..frames.len() {
            for b in a..frames.len() {
                for c in b..frames.len() {
                    let mut keys = vec![frames[a], frames[b], frames[c]];
                    keys.dedup();
                    best = best.min(keyframe_error(&note, &frames, &keys));
                }
            }
        }
        assert!(picked <= best + 1e-4, "{picked} against {best} dB");
    }

    #[test]
    fn refined_keyframes_follow_the_note_closer_than_its_frames() {
        // Two keyframes, bright and dark, blended linearly: halfway the weaker overtones
        // are too loud, which spectra set for the frames between them make up for.
        let note = analyse(&changing_note(), SR, 440.0);
        let frames = note.active();
        let keys = pick_keyframes(&note, &frames, 2);
        let spectra = refine_keyframes(&note, &frames, &keys, None);
        let own = keyframe_error(&note, &frames, &keys);
        let refined = morph_error(&note, &frames, &keys, &spectra);
        // Measured: 1.6 dB against 2.0 dB from the frames' own spectra.
        assert!(refined < own - 0.2, "{refined} against {own} dB");
        // Tied keyframes share one spectrum.
        let keys = pick_keyframes(&note, &frames, 3);
        let spectra = refine_keyframes(&note, &frames, &keys, Some((0, 2)));
        assert_eq!(spectra[0], spectra[2]);
    }

    #[test]
    fn a_keyframe_keeps_an_overtone_under_the_range_where_the_note_has_it_under() {
        // The 12th overtone gone but for one frame just past the first keyframe, where it
        // is 10 dB under the strongest: met there by the second keyframe alone, whose share
        // is small, it would be played far over the range everywhere else.
        let mut note = analyse(&changing_note(), SR, 440.0);
        let frames = note.active();
        let keys = pick_keyframes(&note, &frames, 2);
        let spike = keys[0] + 2;
        for (j, amps) in note.overtones.amps.iter_mut().enumerate() {
            let strongest = amps.iter().copied().fold(0.0_f32, f32::max);
            amps[11] = if j == spike { 0.3 * strongest } else { 0.0 };
        }
        let spectra = refine_keyframes(&note, &frames, &keys, None);
        let over: f32 = frames
            .iter()
            .filter(|&&j| j != spike)
            .map(|&j| {
                let amps = &note.overtones.amps[j];
                let shape = morph_shape(&keys, &spectra, j);
                let level = dot(amps, &shape) / dot(&shape, &shape);
                let strongest = amps.iter().copied().fold(0.0_f32, f32::max);
                20.0 * (level * shape[11] / strongest).max(1e-12).log10() + RANGE_DB
            })
            .fold(f32::NEG_INFINITY, f32::max);
        // Measured: at most the floor; met at the one frame alone, 28.7 dB over it.
        assert!(over < 0.5, "{over} dB over the range's floor");
    }

    /// How long the darkening notes' releases last, seconds.
    const RELEASE: f32 = 0.2;
    /// Overtones in the darkening notes, the fundamental included.
    const OVERTONES: usize = 12;

    /// A4 held until its release at `release` seconds, which darkens fast: as the
    /// fundamental falls 10 dB in 0.2 s, the 12th overtone falls 40 dB, the ones between in
    /// proportion, so the top overtones fade 30 dB faster.
    #[derive(Clone, Copy)]
    struct Darkening {
        release: f32,
    }

    impl Darkening {
        /// The note lasts this long, seconds: swelling in over 50 ms, held, released, and
        /// swelling out over the last 100 ms.
        fn len(self) -> f32 {
            self.release + 0.6
        }

        /// How far through the release `t` is, 0 to 1.
        fn released(self, t: f32) -> f32 {
            ((t - self.release) / RELEASE).clamp(0.0, 1.0)
        }

        /// Overtone `k`'s level against the fundamental at `t`, dB.
        fn db(self, k: usize, t: f32) -> f32 {
            let faster = 30.0 * (k - 1) as f32 / (OVERTONES - 1) as f32;
            -20.0 * (k as f32).log10() - faster * self.released(t)
        }

        fn signal(self) -> Vec<f32> {
            let len = self.len();
            (0..(len * SR) as usize)
                .map(|i| {
                    let t = i as f32 / SR;
                    let swell = (t / 0.05).min(1.0) * ((len - t) / 0.1).clamp(0.0, 1.0);
                    let fundamental = 0.2 * swell * 10.0_f32.powf(-0.5 * self.released(t));
                    (1..=OVERTONES)
                        .map(|k| {
                            let level = fundamental * 10.0_f32.powf(self.db(k, t) / 20.0);
                            level * (2.0 * PI * k as f32 * 440.0 * t).sin()
                        })
                        .sum()
                })
                .collect()
        }
    }

    /// The engine playing `note`, a measured [`Darkening`], from harmonics keyframes taken
    /// at frames `keys`, with a morph through them at their times: how far, at most, its
    /// overtones are from their true level against the fundamental, dB, over `frames` and
    /// the overtones within 40 dB of the fundamental.
    fn worst_overtone(
        darkening: Darkening,
        note: &Note,
        keys: &[usize],
        frames: RangeInclusive<usize>,
    ) -> f32 {
        let time = |j: usize| j as f32 / note.frame_rate();
        let mut waves = keys.iter().map(|&k| {
            let amps = note.overtones.amps[k].clone();
            let phases = vec![0.0; amps.len()];
            Harmonics::new(amps, phases).unwrap()
        });
        let mut sound = Sound::init();
        *sound.wave_mut(0).unwrap() = waves.next().unwrap().into();
        for wave in waves {
            sound.push_wave(wave).unwrap();
        }
        let last = (keys.len() - 1) as f32;
        let mut morph = vec![(0.0, 0.0)];
        morph.extend(
            keys.iter()
                .enumerate()
                .map(|(i, &k)| (time(k), i as f32 / last)),
        );
        sound.morph = envelope(&morph).unwrap();
        let len = (darkening.len() * SR) as usize;
        let rendered = render(&Instrument::new("Darkening", sound), 69, SR, len);
        let measured = analyse(&rendered, SR, 440.0);
        let mut worst = 0.0_f32;
        for j in frames {
            let amps = &measured.overtones.amps[j];
            for k in 2..=OVERTONES {
                let truth = darkening.db(k, time(j));
                if truth >= -RANGE_DB {
                    let got = 20.0 * (amps[k - 1] / amps[0]).log10();
                    worst = worst.max((got - truth).abs());
                }
            }
        }
        worst
    }

    #[test]
    fn a_release_darkening_30_db_faster_than_its_fundamental_stays_within_3_db_between_keyframes() {
        let darkening = Darkening { release: 0.6 };
        let note = analyse(&darkening.signal(), SR, 440.0);
        let frame = |t: f32| (t * note.frame_rate()).round() as usize;
        let keys = pick_keyframes(&note, &note.active(), MAX_KEYFRAMES);
        assert_eq!(keys.len(), MAX_KEYFRAMES);
        // The keyframes span the release, no two neighbours more than 12 dB apart.
        let (start, end) = (frame(darkening.release), frame(darkening.release + RELEASE));
        assert!(keys[0] <= start && keys[keys.len() - 1] >= end, "{keys:?}");
        for pair in keys.windows(2) {
            let step = step_db(&note, pair[0], pair[1]);
            assert!(step <= MAX_STEP_DB, "{pair:?}: {step} dB");
        }
        // Measured: 1.9 dB.
        let between = keys[0]..=keys[keys.len() - 1];
        let worst = worst_overtone(darkening, &note, &keys, between);
        assert!(worst < 3.0, "{keys:?}: {worst} dB");
        // A bright keyframe where the release starts and a dark one where it ends lag it,
        // as the analysis spike found (finding 8): measured 8.2 dB.
        let two = worst_overtone(darkening, &note, &[start, end], start..=end);
        assert!(two > 6.0, "{two} dB");
    }

    #[test]
    fn a_fast_release_after_a_long_steady_sustain_still_gets_its_keyframes() {
        // By error alone, every keyframe went to the first 70 ms, which the swell in makes
        // differ the most, and the release was 20.7 dB off; it is now 1.1 dB.
        let darkening = Darkening { release: 2.0 };
        let note = analyse(&darkening.signal(), SR, 440.0);
        let frame = |t: f32| (t * note.frame_rate()).round() as usize;
        let keys = pick_keyframes(&note, &note.active(), MAX_KEYFRAMES);
        let release = frame(darkening.release)..=frame(darkening.release + RELEASE);
        let worst = worst_overtone(darkening, &note, &keys, release);
        assert!(worst < 3.0, "{keys:?}: {worst} dB");
    }

    #[test]
    fn the_engine_playing_a_fitted_instrument_measures_close_to_the_note() {
        let signal = changing_note();
        let note = analyse(&signal, SR, 440.0);
        let fit = fit_poc(&note, 69, 4, quiet_band(), &note.noise_profile(0.0)).unwrap();
        assert_eq!(fit.instrument.zones()[0].sound.waves().len(), 4);
        let rendered = render(&fit.instrument, 69, SR, signal.len());
        let m = compare(&note, &analyse(&rendered, SR, 440.0));
        assert!(m.overtones_db < 1.5, "{m:?}");
        assert!(m.level_db < 1.0, "{m:?}");
        assert!(m.pitch_cents.abs() < 1.0, "{m:?}");
    }

    #[test]
    fn a_drawn_wave_keeps_its_harmonics() {
        let harmonics: Vec<f32> = (1..=20).map(|k| 1.0 / k as f32).collect();
        let curve = wave_curve(&harmonics).unwrap();
        assert!(
            curve.points().len() < 600,
            "{} points",
            curve.points().len()
        );
        let baked = Baker::new().bake_curve(&curve);
        let h = baked.harmonics();
        for k in 1..20 {
            let ratio_db = 20.0 * ((h[k] / h[0]) / (harmonics[k] / harmonics[0])).log10();
            assert!(ratio_db.abs() < 0.3, "harmonic {}: {ratio_db} dB", k + 1);
        }
    }
}
