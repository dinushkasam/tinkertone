//! How close a render is to its recording, by the measures of MVP design §5.3.

use std::ops::Range;

use synth_core::bake::{level_for, level_in, top_harmonic, top_harmonic_in};

use crate::analysis::{Note, RANGE_DB, Tracking, median};
use crate::noise::{OCTAVES, from_hz, noise_from_hz, octave_bands};
use crate::pitch::{self, Vibrato};

/// Noise bands more than this far under the recording's loudest are left out, dB.
pub const NOISE_RANGE_DB: f32 = 30.0;

/// A note's pitch over its sustain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSummary {
    /// Median f0, Hz.
    pub f0: f32,
    /// The strongest periodic wobble, vibrato or not ([`pitch::wobble`]).
    pub wobble: Option<Vibrato>,
}

impl PitchSummary {
    /// The wobble, if it is deep enough to be vibrato.
    pub fn vibrato(&self) -> Option<Vibrato> {
        self.wobble.filter(Vibrato::is_vibrato)
    }
}

/// The pitch over a note's sustain ([`pitch_over`]).
pub fn pitch_summary(note: &Note) -> Option<PitchSummary> {
    pitch_over(note, note.sustain())
}

/// The pitch over `frames` of a note. Frames without a pitch take the nearest earlier
/// one's, so the track stays evenly spaced for the wobble fit.
pub fn pitch_over(note: &Note, frames: Range<usize>) -> Option<PitchSummary> {
    let frames = &note.f0[frames.start.min(note.f0.len())..frames.end.min(note.f0.len())];
    let f0 = median(frames.iter().flatten().copied().collect())?;
    let mut last = f0;
    let cents: Vec<f32> = frames
        .iter()
        .map(|f| {
            last = f.unwrap_or(last);
            pitch::cents(last, f0)
        })
        .collect();
    Some(PitchSummary {
        f0,
        wobble: pitch::wobble(&cents, note.frame_rate()),
    })
}

/// Mean noise density over `frames` in each octave band ([`OCTAVES`]), dB per Hz.
pub fn noise_bands_db(note: &Note, frames: Range<usize>) -> [Option<f32>; OCTAVES.len()] {
    octave_bands(&note.noise_mean(frames), &note.noise_freqs).map(|d| d.map(db_power))
}

/// The harmonic spectrum averaged over the sustain, in dB relative to its total power.
pub fn mean_spectrum_db(note: &Note) -> Vec<f32> {
    let sustain = note.sustain();
    let mut mean = vec![0.0; note.overtones.count()];
    for frame in &note.overtones.amps[sustain.clone()] {
        for (m, a) in mean.iter_mut().zip(frame) {
            *m += a / sustain.len() as f32;
        }
    }
    let total: f32 = mean.iter().map(|a| a * a).sum();
    mean.iter()
        .map(|a| db_power(a * a / total.max(1e-30)))
        .collect()
}

/// The mean difference in dB between two spectra (as from [`mean_spectrum_db`]) over the
/// overtones of `target` within [`RANGE_DB`] of its strongest that `source` has a level
/// for (a model's has none, NaN, where no note does).
pub fn spectrum_difference_db(source: &[f32], target: &[f32]) -> f32 {
    let strongest = target.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    mean(
        source
            .iter()
            .zip(target)
            .filter(|&(s, &t)| t >= strongest - RANGE_DB && !s.is_nan())
            .map(|(s, t)| (s - t).abs()),
    )
}

/// How far a render is from its recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    /// The level difference taken out before comparing: what the render needs added, dB.
    pub gain_db: f32,
    /// Overtone levels: mean difference, frame by frame, over the overtones within
    /// [`RANGE_DB`] of the strongest, dB.
    pub overtones_db: f32,
    /// The overtone error per overtone (0 the fundamental): the sum of its frames'
    /// differences, dB, and how many frames counted it.
    pub overtone_errors: Vec<(f32, usize)>,
    /// The highest overtone the engine's band-limited tables hold at the render's pitch:
    /// one table per octave (MVP design §4.2), so a note plays none of its overtones above
    /// it, though they lie below half the sample rate. For unpitched notes, every mode.
    pub tables_top: usize,
    /// Overtone levels as [`Measures::overtones_db`], over the overtones up to
    /// [`Measures::tables_top`] alone.
    pub overtones_in_tables_db: f32,
    /// Level over time: mean difference over the frames within [`RANGE_DB`] of the
    /// peak, dB.
    pub level_db: f32,
    /// The level's difference at each of those frames, render minus recording, dB, with
    /// the frame's time, seconds.
    pub level_errors: Vec<(f32, f32)>,
    /// Median pitch over the sustain, render minus recording, cents.
    pub pitch_cents: f32,
    /// The recording's vibrato, and the render's: its wobble when the recording has
    /// vibrato (so a render can't miss by dipping under the vibrato threshold), its
    /// vibrato otherwise (so added vibrato shows).
    pub vibrato: (Option<Vibrato>, Option<Vibrato>),
    /// Noise band levels: mean difference over the octave bands where the recording's or
    /// the render's is within [`NOISE_RANGE_DB`] of the recording's loudest
    /// ([`noise_bands_compared`]), dB.
    pub noise_db: f32,
    /// Where the recording's noise is loudest over its sustain (a pick's, at the
    /// attack): how far under it the render's is, dB (the render's with `gain_db` added).
    pub noise_short_db: f32,
    /// Per octave band: its lower edge (Hz), and the recording's and render's density
    /// (dB per Hz, the render's with `gain_db` added).
    pub noise_bands: Vec<(f32, f32, f32)>,
}

impl Measures {
    /// The vibrato rate's error relative to the recording's, if both have vibrato.
    pub fn vibrato_rate_error(&self) -> Option<f32> {
        let (Some(a), Some(b)) = self.vibrato else {
            return None;
        };
        Some((b.rate_hz - a.rate_hz).abs() / a.rate_hz)
    }

    /// The vibrato depth's error relative to the recording's, if both have vibrato.
    pub fn vibrato_depth_error(&self) -> Option<f32> {
        let (Some(a), Some(b)) = self.vibrato else {
            return None;
        };
        Some((b.depth_cents - a.depth_cents).abs() / a.depth_cents)
    }

    /// The overtones the tables hold, and their error, for a render whose keyframes are
    /// baked fine ([`synth_core::bake::FINE_LEVELS`]) at `nominal_f0`.
    pub fn fine_tables(&mut self, nominal_f0: f32, sample_rate: f32) {
        self.tables_top =
            level_in(nominal_f0, sample_rate, true).map_or(0, |l| top_harmonic_in(l, true));
        let held = self.tables_top.min(self.overtone_errors.len());
        self.overtones_in_tables_db = overtones_mean(&self.overtone_errors[..held]);
    }
}

/// The mean of overtone errors summed with their counts, dB: NaN with none counted.
fn overtones_mean(errors: &[(f32, usize)]) -> f32 {
    let (sum, count) = errors
        .iter()
        .fold((0.0, 0), |(s, c), &(e, n)| (s + e, c + n));
    if count > 0 {
        sum / count as f32
    } else {
        f32::NAN
    }
}

/// Compares `render` with `recording`, both measured at the same frame rate, after
/// matching their overall levels.
pub fn compare(recording: &Note, render: &Note) -> Measures {
    let floor = recording.floor_db();
    let frames: Vec<usize> = recording
        .measured()
        .filter(|&j| j < render.levels_db.len() && recording.levels_db[j] >= floor)
        .collect();
    let gain_db = median(
        frames
            .iter()
            .map(|&j| recording.levels_db[j] - render.levels_db[j])
            .collect(),
    )
    .unwrap_or(0.0);
    let level_errors: Vec<(f32, f32)> = (frames.iter())
        .map(|&j| {
            let t = j as f32 / recording.frame_rate();
            (t, render.levels_db[j] + gain_db - recording.levels_db[j])
        })
        .collect();
    let level_db = mean(level_errors.iter().map(|(_, e)| e.abs()));

    let harmonics = recording.overtones.count().min(render.overtones.count());
    let tables_top = match render.tracking {
        Tracking::Modes(_) => harmonics,
        _ => level_for(render.nominal_f0, render.sample_rate).map_or(0, top_harmonic),
    };
    let mut overtone_errors = vec![(0.0_f32, 0_usize); harmonics];
    for j in recording.active() {
        let Some(theirs) = render.overtones.amps.get(j) else {
            continue;
        };
        let ours = &recording.overtones.amps[j];
        let strongest = ours.iter().copied().fold(0.0_f32, f32::max);
        let keep = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
        // An unpitched note's modes read 0 where they sink in its noise: not counted.
        for (k, (&a, &b)) in ours.iter().zip(theirs).take(harmonics).enumerate() {
            if a >= keep && a > 0.0 {
                overtone_errors[k].0 += (db_amplitude(b) + gain_db - db_amplitude(a)).abs();
                overtone_errors[k].1 += 1;
            }
        }
    }

    // Over the recording's sustain for both, as far as the render goes (a looping one is
    // cut at its loop's end), from the first frame both have a pitch: a vibrato this
    // shallow and irregular fits differently over a few frames more or less, and the
    // frames before a track's first pitch hold its median, so the violin's ff E7, its
    // attack's first frame read 128 cents flat and not at all in the render, fitted its
    // vibrato a fifth deeper than the render's.
    let sustain = recording.sustain();
    let end = sustain.end.min(render.f0.len()).max(sustain.start);
    let pitched = |n: &Note, j: usize| n.f0.get(j).is_some_and(Option::is_some);
    let start = (sustain.start..end)
        .find(|&j| pitched(recording, j) && pitched(render, j))
        .unwrap_or(sustain.start);
    let (ours, theirs) = (
        pitch_over(recording, start..end),
        pitch_over(render, start..end),
    );
    let pitch_cents = match (ours, theirs) {
        (Some(a), Some(b)) => pitch::cents(b.f0, a.f0),
        _ => f32::NAN,
    };

    // The recording's noise over its sustain, and the render's over its own cut to the
    // recording's: a render's sustain starting before its recording's or running on past
    // it (a drum's pp Db3: frames 0–58 recorded, 0–74 rendered) would average its noise
    // over frames the recording's leaves out, missing by a share common to every octave.
    // A pitched note's noise counts from three quarters of its pitch up (#60).
    let held = render.sustain();
    let start = held.start.max(sustain.start);
    let from = noise_from_hz(recording);
    let noise_bands = noise_bands_compared(
        &noise_bands_db(recording, sustain.clone()),
        &noise_bands_db(render, start..held.end.min(sustain.end).max(start)),
        gain_db,
        from,
    );
    let total =
        |n: &Note, j: usize| db_power(from_hz(&n.noise_freqs, &n.noise[j], from).iter().sum());
    let noise_short_db = (recording.sustain())
        .filter(|&j| j < render.noise.len())
        .max_by(|&a, &b| total(recording, a).total_cmp(&total(recording, b)))
        .map_or(f32::NAN, |j| {
            total(recording, j) - total(render, j) - gain_db
        });

    Measures {
        gain_db,
        overtones_db: overtones_mean(&overtone_errors),
        tables_top,
        overtones_in_tables_db: overtones_mean(
            &overtone_errors[..tables_top.min(overtone_errors.len())],
        ),
        overtone_errors,
        level_db,
        level_errors,
        pitch_cents,
        vibrato: match ours.and_then(|p| p.vibrato()) {
            Some(v) => (Some(v), theirs.and_then(|p| p.wobble)),
            None => (None, theirs.and_then(|p| p.vibrato())),
        },
        noise_db: mean(noise_bands.iter().map(|&(_, a, b)| (b - a).abs())),
        noise_short_db,
        noise_bands,
    }
}

/// Noise levels by octave band, compared: each band's lower edge, the recording's density
/// and the render's (dB per Hz, the render's with `gain_db` added), over the bands from
/// `from_hz` up ([`crate::noise::noise_from_hz`]) where either is within
/// [`NOISE_RANGE_DB`] of the recording's loudest of those. Where only the render's is,
/// the recording's counts as that floor, so noise the render adds where the recording has
/// little (hiss up high) is an error.
pub fn noise_bands_compared(
    recording: &[Option<f32>],
    render: &[Option<f32>],
    gain_db: f32,
    from_hz: f32,
) -> Vec<(f32, f32, f32)> {
    // The noise left out sets no floor: louder than all the rest, it would leave none.
    let compared =
        || (OCTAVES.iter().zip(recording.iter().zip(render))).filter(|&(&lo, _)| lo >= from_hz);
    let loudest = compared()
        .filter_map(|(_, (a, _))| *a)
        .fold(f32::NEG_INFINITY, f32::max);
    let floor = loudest - NOISE_RANGE_DB;
    compared()
        .filter_map(|(&lo, (a, b))| Some((lo, (*a)?, (*b)? + gain_db)))
        .filter(|&(_, a, b)| a >= floor || b >= floor)
        .map(|(lo, a, b)| (lo, a.max(floor), b))
        .collect()
}

/// The mean of `values`, NaN if there are none.
pub fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = values.fold((0.0, 0), |(s, n), v| (s + v, n + 1));
    if n == 0 { f32::NAN } else { sum / n as f32 }
}

fn db_amplitude(a: f32) -> f32 {
    20.0 * a.max(1e-9).log10()
}

/// A power in dB.
pub fn db_power(p: f32) -> f32 {
    10.0 * p.max(1e-30).log10()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::analysis::analyse;

    const SR: f32 = 44_100.0;

    /// A 1.5 s note with a 50 ms attack and release, overtones falling 6 dB each, a
    /// 5 Hz vibrato of ±`vibrato` cents, and white noise at `noise` RMS.
    fn note(gain: f32, vibrato: f32, noise: f32) -> Vec<f32> {
        let mut phase = 0.0_f32;
        let mut state = 0x9E37_79B9_u32;
        let len = (1.5 * SR) as usize;
        (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                let f = 440.0 * (vibrato * (TAU * 5.0 * t).sin() / 1200.0).exp2();
                phase += f / SR;
                let edge = (t / 0.05).min((1.5 - t) / 0.05).clamp(0.0, 1.0);
                let tone: f32 = (1..=10)
                    .map(|k| 0.5_f32.powi(k - 1) * (TAU * k as f32 * phase).sin())
                    .sum();
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let white = (state as f32 / u32::MAX as f32 * 2.0 - 1.0) * 3.0_f32.sqrt();
                gain * edge * (0.2 * tone + noise * white)
            })
            .collect()
    }

    #[test]
    fn a_note_compared_with_itself_scaled_differs_only_in_gain() {
        let a = analyse(&note(1.0, 20.0, 0.002), SR, 440.0);
        let b = analyse(&note(0.5, 20.0, 0.002), SR, 440.0);
        let m = compare(&a, &b);
        assert!((m.gain_db - 6.02).abs() < 0.05, "{m:?}");
        assert!(m.overtones_db < 0.05, "{m:?}");
        assert!(m.level_db < 0.05, "{m:?}");
        assert!(m.pitch_cents.abs() < 0.01, "{m:?}");
        assert!(m.noise_db < 0.5, "{m:?}");
        let (ours, theirs) = m.vibrato;
        let ours = ours.expect("vibrato");
        assert!((ours.rate_hz - 5.0).abs() < 0.1 && (ours.depth_cents - 20.0).abs() < 1.5);
        assert_eq!(ours.rate_hz, theirs.unwrap().rate_hz);
    }

    #[test]
    fn louder_noise_shows_in_the_noise_bands_and_not_the_overtones() {
        let a = analyse(&note(1.0, 0.0, 0.001), SR, 440.0);
        let b = analyse(&note(1.0, 0.0, 0.002), SR, 440.0);
        let m = compare(&a, &b);
        assert!((m.noise_db - 6.02).abs() < 0.6, "{m:?}");
        // Where the recording's noise is loudest, at the attack, the tone's own spread
        // fills its gaps too. Measured: −4.1 dB.
        assert!(m.noise_short_db < -3.0, "{m:?}");
        assert!(compare(&b, &a).noise_short_db > 3.0, "{m:?}");
        assert!(m.overtones_db < 0.1, "{m:?}");
        assert_eq!(m.vibrato, (None, None));
    }

    #[test]
    fn noise_the_render_adds_up_high_counts_against_it() {
        // The recording's noise is all under 2 kHz; the render plays hiss above it.
        let recording = [-50.0, -40.0, -45.0, -60.0, -90.0, -100.0, -110.0, -110.0].map(Some);
        let render = [-50.0, -40.0, -45.0, -60.0, -60.0, -55.0, -50.0, -45.0].map(Some);
        let compared = noise_bands_compared(&recording, &render, 0.0, 0.0);
        let errors: Vec<f32> = compared.iter().map(|&(_, a, b)| b - a).collect();
        // The four octaves up high are each as far over the 30 dB floor (−70) as the
        // render plays them.
        assert_eq!(errors, [0.0, 0.0, 0.0, 0.0, 10.0, 15.0, 20.0, 25.0]);
        // Hiss under the floor isn't compared.
        let quiet = [-50.0, -40.0, -45.0, -60.0, -75.0, -80.0, -80.0, -80.0].map(Some);
        assert_eq!(noise_bands_compared(&recording, &quiet, 0.0, 0.0).len(), 4);
    }

    #[test]
    fn noise_left_out_under_the_pitch_sets_no_floor_for_the_rest() {
        // A 2 kHz pitch: loud in the four octaves starting under 1.5 kHz, 40 dB quieter
        // from 2 kHz up, where the render plays one octave 6 dB short.
        let recording = [-40.0, -40.0, -40.0, -40.0, -80.0, -85.0, -90.0, -95.0].map(Some);
        let mut render = recording;
        render[5] = Some(-91.0);
        let compared = noise_bands_compared(&recording, &render, 0.0, 1500.0);
        let errors: Vec<(f32, f32)> = compared.iter().map(|&(lo, a, b)| (lo, b - a)).collect();
        assert_eq!(
            errors,
            [
                (2000.0, 0.0),
                (4000.0, -6.0),
                (8000.0, 0.0),
                (16_000.0, 0.0)
            ]
        );
    }

    #[test]
    fn a_renders_vibrato_is_measured_over_the_recordings_sustain() {
        // A shallow vibrato whose pitch droops 30 cents over the sustain's last 80 ms, and
        // a render with the same pitch whose level falls out of its sustain just before.
        let mut a = analyse(&note(1.0, 6.0, 0.0), SR, 440.0);
        let end = a.sustain().end;
        for (i, j) in (end - 8..end).enumerate() {
            a.f0[j] = a.f0[j].map(|f| f * (-30.0 * (i + 1) as f32 / 8.0 / 1200.0).exp2());
        }
        let mut b = a.clone();
        for level in &mut b.levels_db[end - 9..end] {
            *level -= 20.0;
        }
        let m = compare(&a, &b);
        // Measured: equal; over the render's own sustain, the depth 9 % off, the rate 2 %.
        let (rate, depth) = (m.vibrato_rate_error(), m.vibrato_depth_error());
        assert!(rate < Some(0.01) && depth < Some(0.01), "{m:?}");
    }

    #[test]
    fn a_renders_noise_is_measured_over_the_recordings_sustain() {
        // Noise fading 30 dB over the sustain, and a render with the same noise frame by
        // frame whose sustain runs on a third longer than its recording's, as a drum's
        // render ringing on past its recording's does.
        let mut b = analyse(&note(1.0, 0.0, 0.002), SR, 440.0);
        let sustain = b.sustain();
        for (i, frame) in b.noise[sustain.clone()].iter_mut().enumerate() {
            let fade = 10.0_f32.powf(-3.0 * i as f32 / sustain.len() as f32);
            frame.iter_mut().for_each(|d| *d *= fade);
        }
        let mut a = b.clone();
        let cut = sustain.end - sustain.len() / 3;
        for level in &mut a.levels_db[cut..sustain.end] {
            *level -= 50.0;
        }
        assert!(a.sustain().end <= cut);
        let m = compare(&a, &b);
        // Measured: 0 dB; over the render's own sustain, 1.7 dB.
        assert!(m.noise_db < 0.01, "{m:?}");
    }

    #[test]
    fn pitch_is_compared_from_the_first_frame_both_notes_have_one() {
        // A shallow vibrato whose attack frames read 128 cents flat in the recording, the
        // first of them no pitch at all in the render, as the violin's ff E7 did.
        let mut a = analyse(&note(1.0, 6.0, 0.0), SR, 440.0);
        let start = a.sustain().start;
        for f in &mut a.f0[start..start + 3] {
            *f = f.map(|f| f * (-128.0 / 1200.0_f32).exp2());
        }
        let mut b = a.clone();
        b.f0[start] = None;
        let m = compare(&a, &b);
        // Measured: equal; from the sustain's start, the depth 20 % off.
        let (rate, depth) = (m.vibrato_rate_error(), m.vibrato_depth_error());
        assert!(rate < Some(0.01) && depth < Some(0.01), "{m:?}");
    }

    #[test]
    fn overtones_above_the_engines_tables_are_measured_apart() {
        // An A6 with 11 overtones under half the sample rate, falling 2 dB each, against
        // a render with the 7 its tables hold at A6 (15 would reach 26.4 kHz).
        let tone = |overtones: i32| -> Vec<f32> {
            (0..(1.0 * SR) as usize)
                .map(|i| {
                    let t = i as f32 / SR;
                    (1..=overtones)
                        .map(|k| 0.1 * 0.8_f32.powi(k - 1) * (TAU * 1760.0 * k as f32 * t).sin())
                        .sum()
                })
                .collect()
        };
        let recording = analyse(&tone(11), SR, 1760.0);
        let render = recording.measure_render(&tone(7));
        let m = compare(&recording, &render);
        assert_eq!(m.tables_top, 7);
        // Within the tables only the levels' match differs: the render lacks the top four.
        assert!(m.overtones_in_tables_db < 0.5, "{m:?}");
        assert!(m.overtones_db > 10.0, "{m:?}");
    }

    #[test]
    fn identical_spectra_differ_by_nothing_and_a_tilt_by_its_mean() {
        let flat = [0.0, -6.0, -12.0, -50.0];
        assert_eq!(spectrum_difference_db(&flat, &flat), 0.0);
        let tilted = [0.0, -7.0, -14.0, -50.0];
        // Only the first three are within 40 dB of the strongest.
        assert!((spectrum_difference_db(&tilted, &flat) - 1.0).abs() < 1e-6);
    }
}
