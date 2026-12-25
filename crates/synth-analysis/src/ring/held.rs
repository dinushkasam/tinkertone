//! A made sustained note (T20.5, #81): a looping instrument's held note drawn from curves
//! over the keys, as a ringing one's is ([`super::make_zone`], T19.10), and fitted in the
//! manifest's own sustained form: its keyframes, a loop, tuned. The pipe organ and the
//! cello changed sound every 3 keys, a zone's width, as the guitar and piano did.

use std::f64::consts::TAU;
use std::ops::Range;

use super::shaped_noise;
use super::{MOST_LEVEL_DB, NOISE_OCTAVES, RATE, Rung, as_measured, curve_of, loudness_db};
use crate::analysis::{Note, analyse_harmonic, key_name, median};
use crate::build::{attempts, scale_sound};
use crate::manifest::Manifest;
use crate::measure::{mean, pitch_over, spectrum_difference_db};
use crate::model::{Measured, Model};
use crate::pitch;
use crate::sound::{Hold, Settings, fit_sound};
use synth_core::engine::key_freq;
use synth_core::instrument::{VoiceSettings, Zone};

/// Where a note's attack is read from, dB under its held level (the median over its
/// sustain).
const RISE_FROM_DB: f32 = 30.0;
/// ...and the points it's read at as it rises, dB under it, the last where the held part
/// starts: drawn straight in dB from 30 dB under to 3 dB under, a slow swell (the cello's
/// and violin's runs, 0.2–1.1 s) played its first 0.4 s far quieter than its recording,
/// and the loudness matched there left the violin's mf held 13 dB over today's.
const RISE_DB: [f32; 3] = [20.0, 10.0, 3.0];
/// How long a made note is drawn held once its spectrum has settled, s: room for the
/// longest loop, 1.2 s of vibrato cycles, and the half as long again its crossfade needs
/// before it.
const HELD_SECONDS: f32 = 2.0;
/// How long a drawn note takes to stop once held, s.
const STOP_SECONDS: f32 = 0.05;
/// The faintest overtone drawn, dB under the strongest: past the fit's 40, so the
/// keyframes hold what the analysis measures of the faint top.
const HELD_RANGE_DB: f32 = 60.0;

/// A sustained note's held part and its attack, measured.
#[derive(Clone, Debug)]
pub struct Held {
    /// Its overtones over the held part, dB against their total.
    pub spectrum: Vec<f32>,
    /// Its overtones over its attack, from [`RISE_FROM_DB`] under its held level to the
    /// last of [`RISE_DB`] under it, likewise.
    pub onset: Vec<f32>,
    /// How long it takes from [`RISE_FROM_DB`] under its held level to each of
    /// [`RISE_DB`] under it, s; NaN with no sustain.
    pub rise: [f32; 3],
    /// Its noise over the held part in each of [`NOISE_OCTAVES`] against its tone, dB, as
    /// [`Rung::noise_octaves`] reads the attack's.
    pub noise_octaves: Vec<f32>,
    /// Its vibrato over the held part: its rate, Hz (NaN without one), and its depth,
    /// cents (0 without).
    pub vibrato: (f32, f32),
}

impl Held {
    /// A note with no held part: nothing measured.
    pub fn none() -> Held {
        Held {
            spectrum: Vec::new(),
            onset: Vec::new(),
            rise: [f32::NAN; 3],
            noise_octaves: vec![f32::NAN; NOISE_OCTAVES.len()],
            vibrato: (f32::NAN, 0.0),
        }
    }
}

/// `note`'s held part and attack ([`Held`]).
pub fn measure(note: &Note) -> Held {
    let levels = &note.levels_db;
    let sustain = note.sustain();
    let Some(level) = median(levels[sustain.clone()].to_vec()) else {
        return Held::none();
    };
    let first = (0..sustain.end)
        .find(|&j| levels[j] >= level - RISE_FROM_DB)
        .unwrap_or(sustain.start);
    let rises = RISE_DB.map(|under| {
        (first..sustain.end)
            .find(|&j| levels[j] >= level - under)
            .unwrap_or(sustain.start)
    });
    let reached = rises[2];
    let held = reached..sustain.end;
    let fr = note.frame_rate();
    // A frame without a pitch carries the last one's, as the build reads a vibrato: read
    // at 0 cents, untracked frames damped a vibrato or made one up.
    let vibrato = pitch_over(note, held.clone()).and_then(|p| p.vibrato());
    Held {
        spectrum: spectrum_db(note, held.clone()),
        onset: spectrum_db(note, first..reached.max(first + 1)),
        rise: rises.map(|j| j.saturating_sub(first) as f32 / fr),
        noise_octaves: noise_octaves(note, held),
        vibrato: vibrato.map_or((f32::NAN, 0.0), |v| (v.rate_hz, v.depth_cents)),
    }
}

/// `note`'s overtones' power over `frames`, dB against their total.
fn spectrum_db(note: &Note, frames: Range<usize>) -> Vec<f32> {
    let amps = &note.overtones.amps;
    let power: Vec<f32> = (0..note.overtones.count())
        .map(|k| mean(frames.clone().map(|j| amps[j][k] * amps[j][k])))
        .collect();
    let total = power.iter().sum::<f32>().max(1e-30);
    (power.iter())
        .map(|p| 10.0 * (p / total).max(1e-12).log10())
        .collect()
}

/// `note`'s noise over `frames` in each of [`NOISE_OCTAVES`] against its tone there, dB;
/// NaN in an octave with no gap between overtones in it.
fn noise_octaves(note: &Note, frames: Range<usize>) -> Vec<f32> {
    let amps = &note.overtones.amps;
    let tone = mean((frames.clone()).map(|j| amps[j].iter().map(|a| a * a / 2.0).sum::<f32>()));
    (NOISE_OCTAVES.iter())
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
        .collect()
}

/// `db` moved so its overtones' powers total 0 dB.
fn normalised(db: &[f32]) -> Vec<f32> {
    let total: f32 = (db.iter().filter(|d| d.is_finite()))
        .map(|d| 10.0_f32.powf(d / 10.0))
        .sum();
    db.iter()
        .map(|d| d - 10.0 * total.max(1e-30).log10())
        .collect()
}

/// A held note at `f0` drawn as `h` gives it: its level rising from [`RISE_FROM_DB`] under
/// its held level through each of [`RISE_DB`] under it when its rise gives, straight in
/// dB between them and on at the last one's slope to the held level, its
/// overtones at their onset's levels until the last, then moving to their held ones over as
/// long again, its vibrato growing in with them; held [`HELD_SECONDS`] from then, then
/// stopped: from the rise's end, a slow attack (1.1 s) left a loop (up to 1.2 s) the
/// overtones' move into the held spectrum to take in. The
/// onset is measured weighed by power, so mostly over the attack's loudest end: moving
/// over the rise itself, it read back less than half as far from the held spectrum as
/// drawn. Its tone, and its noise
/// (from `seed`) shaped octave by octave as `h` gives it, following the tone's level, at a
/// level of its own ([`with_noise`] sets it).
fn draw(f0: f32, h: &Held, seed: u32) -> [Vec<f32>; 2] {
    // Each point after the one before, 5 ms at least: the curves are fitted apart.
    let mut after = 0.0;
    let points = h.rise.map(|r| {
        after = (after + 0.005_f32).max(if r.is_finite() { r } else { 0.0 });
        after
    });
    let rise = points[2];
    // The level at `t`, dB under the held one.
    let level_at = |t: f32| -> f32 {
        let mut from = (0.0, -RISE_FROM_DB);
        for (&x, &under) in points.iter().zip(&RISE_DB) {
            if t < x {
                return from.1 + (-under - from.1) * (t - from.0) / (x - from.0);
            }
            from = (x, -under);
        }
        let slope = (RISE_DB[1] - RISE_DB[2]) / (points[2] - points[1]);
        (from.1 + slope * (t - from.0)).min(0.0)
    };
    let end = ((2.0 * rise + HELD_SECONDS) * RATE) as usize;
    let stop = (STOP_SECONDS * RATE) as usize;
    // Room after the stop for the analysis's last window.
    let len = end + stop + (0.1 * RATE) as usize;
    let (rate, depth) = match h.vibrato {
        (hz, cents) if hz.is_finite() && cents >= pitch::MIN_VIBRATO_CENTS => (hz, cents),
        _ => (0.0, 0.0),
    };
    let top = 0.45 * RATE / (f0 * 2.0_f32.powf(depth / 1200.0));
    let strongest = (h.spectrum.iter().copied())
        .filter(|d| d.is_finite())
        .fold(f32::NEG_INFINITY, f32::max);
    let count = h.spectrum.len().min(top as usize);
    let mut amps = vec![0.0_f64; count];
    let mut tone = vec![0.0_f32; len];
    let mut envelope = vec![0.0_f32; len];
    let mut phase = 0.0_f64;
    for i in 0..len {
        let t = i as f32 / RATE;
        // 1 over the attack, then down to 0 over as long again: the overtones' levels
        // change only while it's over 0.
        let attack = (2.0 - t / rise).clamp(0.0, 1.0);
        if i == 0 || attack > 0.0 {
            for (k, a) in amps.iter_mut().enumerate() {
                let held = h.spectrum[k];
                *a = if held.is_finite() && held >= strongest - HELD_RANGE_DB {
                    let onset = (h.onset.get(k).copied())
                        .filter(|d| d.is_finite())
                        .unwrap_or(held);
                    (2.0 * 10.0_f64.powf(f64::from(held + attack * (onset - held)) / 10.0)).sqrt()
                } else {
                    0.0
                };
            }
        }
        let level_db = level_at(t);
        let stopping = (1.0 - i.saturating_sub(end) as f32 / stop as f32).max(0.0);
        envelope[i] = 10.0_f32.powf(level_db / 20.0) * stopping;
        // Every overtone in phase, sin kφ by the Chebyshev recurrence: the fit keeps no
        // phases, and a sine per overtone per sample took seconds on the lowest notes.
        let (s, c) = phase.sin_cos();
        let (mut before, mut now, mut sum) = (0.0_f64, s, 0.0_f64);
        for a in &amps {
            sum += a * now;
            (before, now) = (now, 2.0 * c * now - before);
        }
        tone[i] = envelope[i] * sum as f32;
        let bend = depth * (1.0 - attack) * (std::f32::consts::TAU * rate * t).sin();
        phase = (phase
            + TAU * f64::from(f0) * 2.0_f64.powf(f64::from(bend) / 1200.0) / f64::from(RATE))
            % TAU;
    }
    let noise = (shaped_noise(len, seed, &h.noise_octaves)
        .iter()
        .zip(&envelope))
    .map(|(n, e)| n * e)
    .collect();
    [tone, noise]
}

/// `tone` at `f0` with `noise` mixed in at the level `octaves` give it against the tone,
/// as [`measure`] reads it: a first guess from their powers, then once more from the
/// reading, which counts the tone's own smear between its overtones (its vibrato's) as
/// noise, as it does on the recordings. Without a measured octave, the tone alone.
fn with_noise(f0: f32, tone: &[f32], noise: &[f32], octaves: &[f32]) -> Vec<f32> {
    let wanted: f32 = (octaves.iter().filter(|o| o.is_finite()))
        .map(|o| 10.0_f32.powf(o / 10.0))
        .sum();
    if wanted == 0.0 {
        return tone.to_vec();
    }
    let power = |s: &[f32]| mean(s.iter().map(|x| x * x));
    let mix = |gain: f32| -> Vec<f32> {
        (tone.iter().zip(noise))
            .map(|(t, n)| t + gain * n)
            .collect()
    };
    let gain = (power(tone) * wanted / power(noise).max(1e-30)).sqrt();
    let read = measure(&analyse_harmonic(&mix(gain), RATE, f0)).noise_octaves;
    let off = mean(
        (octaves.iter().zip(&read))
            .filter(|(w, r)| w.is_finite() && r.is_finite())
            .map(|(w, r)| w - r),
    );
    mix(if off.is_finite() {
        gain * 10.0_f32.powf(off / 20.0)
    } else {
        gain
    })
}

/// Whether `manifest`'s made zones are held notes: it loops. Made, any other is a ringing
/// one ([`super::make_zone`]).
pub fn sustained(manifest: &Manifest) -> bool {
    manifest.hold == Hold::Loop
}

/// The form a made sustained zone is fitted in: the manifest's own, as its build first
/// tries it, with no noise where `made_noise` leaves it out, as a made ringing zone has
/// none.
pub(super) fn settings(manifest: &Manifest) -> Settings {
    let settings = attempts(manifest)[0];
    Settings {
        noise_bands: if manifest.made_noise {
            settings.noise_bands
        } else {
            0
        },
        ..settings
    }
}

/// `r` measured over its held part, for the model.
pub(super) fn as_held(r: &Rung) -> Measured {
    Measured {
        spectrum: r.held.spectrum.clone(),
        ..as_measured(r)
    }
}

/// `zone` (today's, its recording measured as `from`) made over as a held note drawn from
/// the curves alone (fitted to `rungs`, the held spectrum's model to `model`) at `key`, in
/// `layer` and `group`, to be played at `velocity`: its held overtones between the
/// model's and their curves, its onset's overtones, rise, vibrato and held noise by
/// their curves ([`draw`]); then fitted in `settings` ([`settings`]). It plays the
/// loudness's curve at `key`, `anchor` dB over it, its layer's, as a made ringing zone
/// does. Returns how far its loudness moved from its recording's, dB.
pub(super) fn make_zone(
    zone: &mut Zone,
    from: &Rung,
    rungs: &[&Rung],
    model: &Model,
    (key, layer, group): (u8, usize, usize),
    (velocity, anchor, voice): (f32, f32, VoiceSettings),
    settings: &Settings,
) -> Result<f32, String> {
    let at = |value: &dyn Fn(&Rung) -> f32| curve_of(rungs, layer, group, key, value);
    let f0 = key_freq(key) as f32;
    let modelled = model.predict(layer, group, f0);
    let curves = |of: &dyn Fn(&Held) -> &[f32]| -> Vec<f32> {
        (0..modelled.len())
            .map(|k| at(&|r| of(&r.held).get(k).copied().unwrap_or(f32::NAN)))
            .collect()
    };
    // Each held overtone the mean, in dB, of the model's and its own curve's, as a made
    // ringing note's start is: the model holds the body's resonances in Hz, which a curve
    // by overtone smears over the keys it weighs.
    let spectrum: Vec<f32> = (modelled.iter().zip(curves(&|h| &h.spectrum)))
        .map(|(&m, c)| match (m.is_finite(), c.is_finite()) {
            (true, true) => (m + c) / 2.0,
            (true, false) => m,
            _ => c,
        })
        .collect();
    let held = Held {
        spectrum: normalised(&spectrum),
        onset: curves(&|h| &h.onset),
        rise: [0, 1, 2].map(|i| at(&|r| r.held.rise[i])),
        noise_octaves: (0..NOISE_OCTAVES.len())
            .map(|o| at(&|r| r.held.noise_octaves.get(o).copied().unwrap_or(f32::NAN)))
            .collect(),
        vibrato: (at(&|r| r.held.vibrato.0), at(&|r| r.held.vibrato.1)),
    };
    let seed = 0x9E37_79B9 ^ u32::from(key) ^ ((layer as u32) << 8);
    let [tone, noise] = draw(f0, &held, seed);
    let signal = match settings.noise_bands {
        0 => tone,
        _ => with_noise(f0, &tone, &noise, &held.noise_octaves),
    };
    let err = |e: &dyn std::fmt::Display| format!("{} in layer {layer}: {e}", key_name(key));
    let fitted =
        fit_sound(&analyse_harmonic(&signal, RATE, f0), key, settings).map_err(|e| err(&e))?;
    if fitted.hold != Hold::Loop {
        return Err(err(&"no loop found in the drawn note"));
    }
    zone.sound = fitted.sound;
    zone.root = key;
    let level_db = at(&|r| r.loudness_db) - from.loudness_db;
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

/// The held spectrum's step one hears from key to key, dB, as the start's.
pub const HELD_STEP_DB: f32 = 6.0;

/// Per layer, the held spectrum's steps from key to key on the same string as `played`:
/// the median, the most, and how many pass [`HELD_STEP_DB`].
pub fn evenness(manifest: &Manifest, played: &[Rung]) -> Vec<(f32, f32, usize)> {
    (0..manifest.layers.len())
        .map(|l| {
            let mut notes: Vec<&Rung> = played.iter().filter(|r| r.layer == l).collect();
            notes.sort_by_key(|r| (r.group, r.key));
            let mut v: Vec<f32> = (notes.windows(2))
                .filter(|w| w[0].group == w[1].group && w[1].key == w[0].key + 1)
                .map(|w| spectrum_difference_db(&w[0].held.spectrum, &w[1].held.spectrum))
                .filter(|x| x.is_finite())
                .collect();
            v.sort_by(f32::total_cmp);
            (
                v.get(v.len() / 2).copied().unwrap_or(f32::NAN),
                v.last().copied().unwrap_or(f32::NAN),
                v.iter().filter(|&&x| x > HELD_STEP_DB).count(),
            )
        })
        .collect()
}

/// [`evenness`] per layer, today's (`played[0]`) and the made instrument's.
pub(super) fn steps(manifest: &Manifest, played: [&[Rung]; 2]) -> String {
    let mut out =
        "Held spectrum as played, key to key: median, most, steps over 6 dB (today -> made)\n"
            .to_owned();
    let [a, b] = played.map(|p| evenness(manifest, p));
    for (l, layer) in manifest.layers.iter().enumerate() {
        let [a, b] = [a[l], b[l]].map(|(median, most, n)| format!("{median:.1}, {most:.1}, {n}"));
        out += &format!("  {}: {a} -> {b}\n", layer.name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_held_note_reads_back_as_drawn() {
        // A3, each overtone 1.5 dB under the one below held, 0.75 dB at its onset, rising
        // over 0.15 s, with ±20 cents of vibrato at 6 Hz and noise 30 dB under its tone in
        // each octave.
        let ramp = |db: f32| normalised(&(0..40).map(|k| -db * k as f32).collect::<Vec<_>>());
        let h = Held {
            spectrum: ramp(1.5),
            onset: ramp(0.75),
            rise: [0.03, 0.08, 0.15],
            noise_octaves: vec![-30.0; NOISE_OCTAVES.len()],
            vibrato: (6.0, 20.0),
        };
        let [tone, noise] = draw(220.0, &h, 1);
        let read = measure(&analyse_harmonic(&tone, RATE, 220.0));
        let held = spectrum_difference_db(&read.spectrum, &h.spectrum);
        assert!(held < 1.0, "{held}: {:?}", &read.spectrum[..10]);
        for (got, drawn) in read.rise.iter().zip(h.rise) {
            assert!((got - drawn).abs() < 0.02, "{:?}", read.rise);
        }
        // Its onset brighter than its held part, as drawn: the 11th overtone 7.5 dB more.
        let brighter = (read.onset[10] - read.onset[0]) - (read.spectrum[10] - read.spectrum[0]);
        assert!((brighter - 7.5).abs() < 1.5, "{brighter}");
        let (rate, depth) = read.vibrato;
        assert!(
            (rate - 6.0).abs() < 0.3 && (depth - 20.0).abs() < 3.0,
            "{:?}",
            read.vibrato
        );
        // Mixed in, the noise reads at its level in each octave clear of the ends, and
        // over them within half a dB: set by its power alone, it read 1.2 dB under.
        let mixed = measure(&analyse_harmonic(
            &with_noise(220.0, &tone, &noise, &h.noise_octaves),
            RATE,
            220.0,
        ));
        let over = mean(mixed.noise_octaves[1..5].iter().map(|o| o + 30.0));
        assert!(over.abs() < 0.5, "{over}: {:?}", mixed.noise_octaves);
        for o in &mixed.noise_octaves[1..5] {
            assert!((o + 30.0).abs() < 3.0, "{:?}", mixed.noise_octaves);
        }
    }

    #[test]
    fn a_slow_attack_still_leaves_the_whole_held_part_steady() {
        // A3 rising over 1 s, the slowest the cello's and violin's runs rise, its onset
        // brighter: its overtones move into the held spectrum until 2 s, and from there it
        // holds that spectrum, at its level, for all of the held part.
        let ramp = |db: f32| normalised(&(0..40).map(|k| -db * k as f32).collect::<Vec<_>>());
        let h = Held {
            spectrum: ramp(1.5),
            onset: ramp(0.5),
            rise: [0.3, 0.6, 1.0],
            noise_octaves: vec![f32::NAN; NOISE_OCTAVES.len()],
            vibrato: (f32::NAN, 0.0),
        };
        let [tone, _] = draw(220.0, &h, 1);
        let note = analyse_harmonic(&tone, RATE, 220.0);
        let frame = |t: f32| (t * note.frame_rate()) as usize;
        // Ended short, the note stops within the window: kept within the note, its level
        // then falls away there.
        let steady = frame(2.0 + 0.05)..frame(2.0 + HELD_SECONDS - 0.05).min(note.levels_db.len());
        let held = spectrum_db(&note, steady.clone());
        let off = spectrum_difference_db(&held, &h.spectrum);
        assert!(off < 1.0, "{off}");
        let levels = &note.levels_db[steady];
        let spread = levels.iter().copied().fold(f32::MIN, f32::max)
            - levels.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread < 1.0, "{spread}");
    }

    #[test]
    fn untracked_frames_neither_damp_a_vibrato_nor_make_one_up() {
        // A3 with ±20 cents at 6 Hz, every third frame of its held part left untracked, as
        // a bow's scratch can leave frames without a clear period.
        let h = Held {
            spectrum: normalised(&(0..40).map(|k| -1.5 * k as f32).collect::<Vec<_>>()),
            onset: Vec::new(),
            rise: [0.03, 0.08, 0.15],
            noise_octaves: vec![f32::NAN; NOISE_OCTAVES.len()],
            vibrato: (6.0, 20.0),
        };
        let [tone, _] = draw(220.0, &h, 1);
        let mut note = analyse_harmonic(&tone, RATE, 220.0);
        let sustain = note.sustain();
        (sustain.step_by(3)).for_each(|j| note.f0[j] = None);
        let (rate, depth) = measure(&note).vibrato;
        assert!(
            (rate - 6.0).abs() < 0.3 && (depth - 20.0).abs() < 3.0,
            "{rate} Hz, {depth} cents"
        );
    }
}
