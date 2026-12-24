//! The instrument model (T19.6, from the spike T19.4, #48): one model of an instrument's
//! overtones, fitted from every note its recordings give, and a zone on every key moved
//! to it.
//!
//! Each note's overtones, averaged over its sustain, split into three parts: the body's,
//! fixed in Hz (a level every sixth of an octave), the player's, by overtone number,
//! dynamic (the manifest's layer) and string or register, and a level of the note's own.
//! Any key's overtones follow from the first two. Only the overtones move: each zone keeps
//! its recording's noise, vibrato and onset.

use std::collections::BTreeMap;
use std::sync::Arc;

use synth_core::engine::{Command, key_freq};
use synth_core::instrument::{Instrument, InstrumentBaker, Sound, Zone};
use synth_core::offline::Offline;
use synth_core::wave::{Harmonics, Wave};

use crate::analysis::{RANGE_DB, analyse_harmonic, key_name};
use crate::build::{Planned, Recorded, parallel};
use crate::manifest::{Manifest, ModelSettings};
use crate::measure::{mean, mean_spectrum_db, spectrum_difference_db};

/// The most an overtone moves to the model's, dB.
pub const MOST_DB: f32 = 20.0;
/// A key's step to the next is uneven past this, dB.
pub const JUMP_DB: f32 = 3.0;
/// The body's lowest level's centre, Hz, and the step between levels, octaves.
const BODY_LOW_HZ: f32 = 100.0;
const BODY_STEP: f32 = 1.0 / 6.0;
/// Levels from 100 Hz to about 20 kHz.
const BODY_BINS: usize = 46;
/// Rounds of the fit: each part fitted to what the others leave.
const ROUNDS: usize = 40;
/// The sample rate scales are played at for the report.
const RATE: f32 = 48_000.0;

/// An instrument's strings or registers: where each after the first starts, lowest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Groups(Vec<u8>);

impl Groups {
    pub fn new(starts: Vec<u8>) -> Groups {
        Groups(starts)
    }

    /// The group `key` is in, from 0.
    pub fn of_key(&self, key: u8) -> usize {
        self.0.iter().filter(|&&start| key >= start).count()
    }

    /// Each group's keys within `lo` to `hi`.
    pub fn ranges(&self, lo: u8, hi: u8) -> Vec<(u8, u8)> {
        let starts = std::iter::once(lo).chain(self.0.iter().copied());
        let ends = (self.0.iter().map(|&s| s.saturating_sub(1))).chain(std::iter::once(hi));
        starts.zip(ends).collect()
    }
}

/// Refuses a group's start (`starts`) at or under the lowest key the zones cover (`lo`),
/// or past the highest (`hi`): its group, or the one before it, would hold no key.
fn starts_within(starts: &[u8], lo: u8, hi: u8) -> Result<(), String> {
    match starts.iter().find(|&&s| s <= lo || s > hi) {
        Some(&s) => Err(format!(
            "the model's group starting at {} holds no key: the zones cover {} to {}",
            key_name(s),
            key_name(lo),
            key_name(hi)
        )),
        None => Ok(()),
    }
}

/// One recorded note, measured.
#[derive(Clone, Debug)]
pub struct Measured {
    pub name: String,
    pub key: u8,
    pub layer: usize,
    /// Its string or register.
    pub group: usize,
    pub f0: f32,
    /// Its overtones' levels over its sustain, dB against their total.
    pub spectrum: Vec<f32>,
    /// The highest overtone the analysis measures in its recording, Hz.
    pub top_hz: f32,
}

impl Measured {
    /// Its overtones within [`RANGE_DB`] of its strongest, by number from 0.
    fn counted(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        let strongest = (self.spectrum.iter().copied()).fold(f32::NEG_INFINITY, f32::max);
        (self.spectrum.iter().copied().enumerate())
            .filter(move |&(_, db)| db >= strongest - RANGE_DB)
    }
}

/// `recorded`, measured: its overtones' levels over its sustain.
pub fn measure(recorded: &Recorded, groups: &Groups) -> Measured {
    let note = analyse_harmonic(&recorded.signal, recorded.sample_rate, recorded.f0);
    Measured {
        name: recorded.name.clone(),
        key: recorded.key,
        layer: recorded.layer,
        group: groups.of_key(recorded.key),
        f0: recorded.f0,
        spectrum: mean_spectrum_db(&note),
        // As `analysis::analyse_harmonic` tracks them.
        top_hz: (0.45 * recorded.sample_rate).min(20_000.0),
    }
}

/// The model: the body's levels, and the player's per layer and group, per overtone.
#[derive(Clone, Debug)]
pub struct Model {
    /// The body's level every sixth of an octave from 100 Hz, dB, centred on 0 over where
    /// notes reach.
    pub body: Vec<f32>,
    player: BTreeMap<(usize, usize), Vec<Option<f32>>>,
    /// The highest overtone it predicts, Hz: as high as the analysis measures.
    top_hz: f32,
}

impl Model {
    /// Fits the body and the player to `notes`, each part in turn to what the others
    /// leave, with a level of each note's own.
    pub fn fit(notes: &[&Measured]) -> Model {
        let mut body = vec![0.0_f32; BODY_BINS];
        let mut level = vec![0.0_f32; notes.len()];
        let mut player: BTreeMap<(usize, usize), Vec<Option<f32>>> = BTreeMap::new();
        for _ in 0..ROUNDS {
            // The player: each layer and group's mean, per overtone.
            let mut sums: BTreeMap<(usize, usize), Vec<(f32, usize)>> = BTreeMap::new();
            for (n, l) in notes.iter().zip(&level) {
                let sum = sums.entry((n.layer, n.group)).or_default();
                for (h, db) in n.counted() {
                    if sum.len() <= h {
                        sum.resize(h + 1, (0.0, 0));
                    }
                    sum[h].0 += db - body_at(&body, overtone_hz(n.f0, h)) - l;
                    sum[h].1 += 1;
                }
            }
            player = (sums.into_iter())
                .map(|(g, s)| {
                    let means = s.iter().map(|&(t, c)| (c > 0).then(|| t / c as f32));
                    (g, means.collect())
                })
                .collect();
            // Each note's level.
            for (n, l) in notes.iter().zip(level.iter_mut()) {
                let p = &player[&(n.layer, n.group)];
                *l = mean(n.counted().filter_map(|(h, db)| {
                    Some(db - body_at(&body, overtone_hz(n.f0, h)) - p.get(h).copied()??)
                }));
            }
            // The body: what's left, by frequency, smoothed and centred.
            let mut bins = vec![(0.0_f32, 0_usize); BODY_BINS];
            for (n, l) in notes.iter().zip(&level) {
                let p = &player[&(n.layer, n.group)];
                for (h, db) in n.counted() {
                    let Some(Some(ph)) = p.get(h).copied() else {
                        continue;
                    };
                    let b = bin_of(overtone_hz(n.f0, h));
                    bins[b].0 += db - ph - l;
                    bins[b].1 += 1;
                }
            }
            body = smooth(&fill(&bins));
            let reached = (bins.iter().zip(&body)).filter(|(b, _)| b.1 > 0);
            let centre = mean(reached.map(|(_, &d)| d));
            body.iter_mut().for_each(|d| *d -= centre);
        }
        let top_hz = notes.iter().map(|n| n.top_hz).fold(0.0, f32::max);
        Model {
            body,
            player,
            top_hz,
        }
    }

    /// The spectrum the model gives a note in `layer` and `group` at `f0`, dB against its
    /// total, over the overtones the analysis would measure. An overtone the layer and
    /// group have no level for, as where the layer has no notes in the group, takes the
    /// mean of the layer's other groups that have one, or failing those of every layer's;
    /// one no note has a level for is NaN, which [`delta`] leaves where it is.
    pub fn predict(&self, layer: usize, group: usize, f0: f32) -> Vec<f32> {
        let own = self.player.get(&(layer, group));
        let borrowed = |h: usize, same_layer: bool| -> Option<f32> {
            let have: Vec<f32> = (self.player.iter())
                .filter(|&(&(l, _), _)| !same_layer || l == layer)
                .filter_map(|(_, p)| p.get(h).copied().flatten())
                .collect();
            (!have.is_empty()).then(|| mean(have.into_iter()))
        };
        let db: Vec<f32> = (0..)
            .take_while(|&h| overtone_hz(f0, h) <= self.top_hz)
            .map(|h| {
                (own.and_then(|p| p.get(h).copied().flatten()))
                    .or_else(|| borrowed(h, true))
                    .or_else(|| borrowed(h, false))
                    .map_or(f32::NAN, |p| p + body_at(&self.body, overtone_hz(f0, h)))
            })
            .collect();
        let total: f32 = (db.iter().filter(|d| !d.is_nan()))
            .map(|d| 10.0_f32.powf(d / 10.0))
            .sum();
        db.iter()
            .map(|d| d - 10.0 * total.max(1e-30).log10())
            .collect()
    }
}

/// How far each overtone moves from `from` (a recording's spectrum) to `to` (the
/// model's), dB, within [`MOST_DB`]; not at all where the model has no level (NaN).
pub fn delta(from: &[f32], to: &[f32]) -> Vec<f32> {
    (from.iter().zip(to))
        .map(|(f, t)| {
            if t.is_nan() {
                0.0
            } else {
                (t - f).clamp(-MOST_DB, MOST_DB)
            }
        })
        .collect()
}

/// Refuses fitted zones that play partials: the model moves the keyframes' overtones,
/// and partials play at ratios of their own.
fn refuse_partials(zones: &[Zone]) -> Result<(), String> {
    match zones.iter().find(|z| z.sound.partials.is_some()) {
        Some(z) => Err(format!(
            "the zone on {}–{} at velocities {:.2}–{:.2} plays partials, which the model \
             doesn't move: build the instrument without `model`",
            key_name(z.keys.0),
            key_name(z.keys.1),
            z.velocities.0,
            z.velocities.1
        )),
        None => Ok(()),
    }
}

/// `sound`'s keyframes, each overtone `delta_db` louder (those past its end unmoved).
/// The bake scales each keyframe to the same peak, so the zone keeps its peak.
pub fn retimbre(sound: &mut Sound, delta_db: &[f32]) -> Result<(), String> {
    for i in 0..sound.waves().len() {
        if let Some(Wave::Harmonics(h)) = sound.wave_mut(i) {
            let amps: Vec<f32> = (h.amps().iter().enumerate())
                .map(|(k, a)| a * 10.0_f32.powf(delta_db.get(k).copied().unwrap_or(0.0) / 20.0))
                .collect();
            *h = Harmonics::new(amps, h.phases().to_vec()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// A scale's evenness as played: each note's overtones against the next key's, dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evenness {
    pub median: f32,
    pub most: f32,
    /// How many steps stand over [`JUMP_DB`] within a string or register.
    pub over: usize,
}

/// A note no fitted zone plays: its place among the notes, then dB from the fitted zone at
/// its key, from the model, and from the model fitted without it.
pub type Unseen = (usize, f32, f32, f32);

/// What the model made of an instrument, and what its report shows.
#[derive(Debug)]
pub struct Modelled {
    /// A zone on every key of every layer: the fitted zone there, moved to the model's
    /// overtones at that key.
    pub zones: Vec<Zone>,
    /// Every recorded note, measured, and whether a fitted zone plays it.
    pub notes: Vec<Measured>,
    pub used: Vec<bool>,
    pub groups: Groups,
    pub model: Model,
    /// Each note no fitted zone plays.
    pub unseen: Vec<Unseen>,
    /// How far the overtones each recording counts moved, dB.
    pub moves: Vec<f32>,
    /// Per layer, scales played short (0.3 s a note, mostly onset) and held (1.2 s,
    /// measured from 0.4 s): the fitted zones', then the model's, short then held.
    pub played: Vec<[Evenness; 4]>,
}

/// Fits the model to every note in `recorded` and lays a zone on every key `planned`'s
/// zones cover, in each layer: `zones`' there (the fitted zones, as `planned`), moved to
/// the model at that key. Scales played as the instrument plays them, `voice` at `gain`,
/// show how even the fitted zones and the model's are.
pub fn lay(
    manifest: &Manifest,
    settings: &ModelSettings,
    recorded: &[Recorded],
    planned: &[&Planned],
    zones: &[Zone],
    gain: f32,
) -> Result<Modelled, String> {
    refuse_partials(zones)?;
    let (lo, hi) = (planned.iter()).fold((u8::MAX, 0), |(lo, hi), p| {
        (lo.min(p.keys.0), hi.max(p.keys.1))
    });
    let starts = settings.starts()?;
    starts_within(&starts, lo, hi)?;
    let groups = Groups::new(starts);
    let notes: Vec<Measured> = parallel(recorded.len(), |i| measure(&recorded[i], &groups));
    let used: Vec<bool> = (0..notes.len())
        .map(|i| planned.iter().any(|p| p.recorded == i))
        .collect();
    let model = Model::fit(&notes.iter().collect::<Vec<_>>());
    let zone_at = |layer: usize, key: u8| {
        (planned.iter()).position(|p| p.layer == layer && (p.keys.0..=p.keys.1).contains(&key))
    };

    // Each note no zone plays, against the zone at its key, the model, and the model fitted
    // without it, each at its key's pitch, as the zones play it.
    let unseen: Vec<Unseen> = parallel(notes.len(), |i| {
        let n = &notes[i];
        let z = zone_at(n.layer, n.key).filter(|_| !used[i])?;
        let others: Vec<&Measured> = (notes.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .map(|(_, m)| m)
            .collect();
        let f0 = key_freq(n.key) as f32;
        let without = Model::fit(&others).predict(n.layer, n.group, f0);
        let with = model.predict(n.layer, n.group, f0);
        let near = &notes[planned[z].recorded].spectrum;
        Some((
            i,
            spectrum_difference_db(near, &n.spectrum),
            spectrum_difference_db(&with, &n.spectrum),
            spectrum_difference_db(&without, &n.spectrum),
        ))
    })
    .into_iter()
    .flatten()
    .collect();

    let mut laid = Vec::new();
    let mut moves = Vec::new();
    for key in lo..=hi {
        for layer in 0..manifest.layers.len() {
            let Some(z) = zone_at(layer, key) else {
                continue;
            };
            let mut zone = zones[z].clone();
            zone.keys = (key, key);
            let group = groups.of_key(key);
            let from = &notes[planned[z].recorded];
            let d = delta(
                &from.spectrum,
                &model.predict(layer, group, key_freq(key) as f32),
            );
            moves.extend(from.counted().filter_map(|(h, _)| d.get(h).copied()));
            retimbre(&mut zone.sound, &d)?;
            laid.push(zone);
        }
    }

    let instrument = |zones: Vec<Zone>| -> Result<Instrument, String> {
        let mut i =
            Instrument::from_zones(manifest.name.clone(), zones).map_err(|e| e.to_string())?;
        i.voice = manifest.voice;
        i.gain = gain;
        Ok(i)
    };
    let (fitted, modelled) = (instrument(zones.to_vec())?, instrument(laid.clone())?);
    let played = (0..manifest.layers.len())
        .map(|layer| {
            let velocity = manifest.layers[layer].check_velocity();
            let even = |i: &Instrument, (gap, length, from): (f32, f32, f32)| {
                let notes: Vec<(f32, u8, f32, f32)> = (lo..=hi)
                    .enumerate()
                    .map(|(n, k)| (n as f32 * gap, k, velocity, length))
                    .collect();
                let render = play(i, &notes);
                evenness(
                    &played_spectra(&render, lo, hi, gap, (from, length)),
                    lo,
                    &groups,
                )
            };
            let (short, held) = ((0.4, 0.3, 0.0), (1.4, 1.2, 0.4));
            [
                even(&fitted, short),
                even(&modelled, short),
                even(&fitted, held),
                even(&modelled, held),
            ]
        })
        .collect();
    Ok(Modelled {
        zones: laid,
        notes,
        used,
        groups,
        model,
        unseen,
        moves,
        played,
    })
}

/// How even `spectra` are, one a key from `lo`: each against the next key's.
fn evenness(spectra: &[Vec<f32>], lo: u8, groups: &Groups) -> Evenness {
    let steps: Vec<(u8, f32)> = (0..spectra.len().saturating_sub(1))
        .map(|i| {
            (
                lo + i as u8,
                spectrum_difference_db(&spectra[i], &spectra[i + 1]),
            )
        })
        .collect();
    Evenness {
        median: crate::analysis::median(steps.iter().map(|s| s.1).collect()).unwrap_or(f32::NAN),
        most: steps.iter().map(|s| s.1).fold(0.0, f32::max),
        over: (steps.iter())
            .filter(|&&(k, d)| d > JUMP_DB && groups.of_key(k) == groups.of_key(k + 1))
            .count(),
    }
}

/// Each note of a scale's render, from `lo` to `hi`, `step` seconds apart: its overtones
/// as played ([`mean_spectrum_db`]) between `span`'s seconds into it.
fn played_spectra(render: &[f32], lo: u8, hi: u8, step: f32, span: (f32, f32)) -> Vec<Vec<f32>> {
    (lo..=hi)
        .enumerate()
        .map(|(i, key)| {
            let at = |s: f32| (((i as f32 * step + s) * RATE) as usize).min(render.len());
            let part = &render[at(span.0)..at(span.1)];
            mean_spectrum_db(&analyse_harmonic(part, RATE, key_freq(key) as f32))
        })
        .collect()
}

/// Plays `notes` (start, key, velocity, length, in seconds) on `instrument`, and a second
/// after: the left channel, 36 dB down and back up, clear of the master limiter.
fn play(instrument: &Instrument, notes: &[(f32, u8, f32, f32)]) -> Vec<f32> {
    const DOWN: f32 = 64.0;
    let mut instrument = instrument.clone();
    instrument.gain /= DOWN;
    let mut offline = Offline::new(RATE);
    let latency = offline.latency();
    let inst = Arc::new(InstrumentBaker::new().bake(&instrument));
    offline.send(Command::SetInstrument { slot: 0, inst });
    // Each key let go before any note starting then.
    let mut marks: Vec<(f32, bool, u8, f32)> = (notes.iter())
        .flat_map(|&(t, key, vel, len)| [(t, true, key, vel), (t + len, false, key, 0.0)])
        .collect();
    marks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (mut stereo, mut at) = (Vec::new(), 0);
    for (t, on, key, vel) in marks {
        let frame = (t * RATE).round() as usize;
        stereo.extend(offline.render(frame - at));
        at = frame;
        offline.send(if on {
            Command::NoteOn { slot: 0, key, vel }
        } else {
            Command::NoteOff { key }
        });
    }
    stereo.extend(offline.render((RATE as usize) + latency));
    (stereo[2 * latency..].chunks(2))
        .map(|f| DOWN * f[0])
        .collect()
}

fn overtone_hz(f0: f32, h: usize) -> f32 {
    f0 * (h + 1) as f32
}

/// The body's level `b`'s centre, Hz.
pub fn bin_hz(b: usize) -> f32 {
    BODY_LOW_HZ * 2.0_f32.powf(b as f32 * BODY_STEP)
}

fn bin_of(hz: f32) -> usize {
    ((hz / BODY_LOW_HZ).log2() / BODY_STEP)
        .round()
        .clamp(0.0, (BODY_BINS - 1) as f32) as usize
}

/// The body's level at `hz`, straight between its levels in octaves.
fn body_at(body: &[f32], hz: f32) -> f32 {
    let x = ((hz / BODY_LOW_HZ).log2() / BODY_STEP).clamp(0.0, (BODY_BINS - 1) as f32);
    let (i, t) = (x.floor() as usize, x.fract());
    let j = (i + 1).min(BODY_BINS - 1);
    body[i] * (1.0 - t) + body[j] * t
}

/// Each level's mean, those with nothing taking the nearest level that has something.
fn fill(bins: &[(f32, usize)]) -> Vec<f32> {
    let had: Vec<usize> = (0..bins.len()).filter(|&b| bins[b].1 > 0).collect();
    (0..bins.len())
        .map(|b| {
            let near = (had.iter())
                .min_by_key(|&&h| h.abs_diff(b))
                .copied()
                .unwrap_or(b);
            if bins[near].1 > 0 {
                bins[near].0 / bins[near].1 as f32
            } else {
                0.0
            }
        })
        .collect()
}

/// Each level averaged with its neighbours, 1:2:1.
fn smooth(levels: &[f32]) -> Vec<f32> {
    (0..levels.len())
        .map(|b| {
            let left = levels[b.saturating_sub(1)];
            let right = levels[(b + 1).min(levels.len() - 1)];
            0.25 * left + 0.5 * levels[b] + 0.25 * right
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_starts_within_the_keys_the_zones_cover() {
        // Zones covering G3 to E7.
        assert!(starts_within(&[66, 84], 55, 100).is_ok());
        // The first group, from G3, would hold nothing.
        assert!(starts_within(&[55], 55, 100).is_err());
        // From E7 the last group holds that key alone; past it, nothing.
        assert!(starts_within(&[100], 55, 100).is_ok());
        assert!(starts_within(&[101], 55, 100).is_err());
    }

    #[test]
    fn a_key_is_in_the_group_starting_at_or_below_it() {
        // The violin's strings: G from G3, D from G♭4, A from C6, E from A6.
        let groups = Groups::new(vec![66, 84, 93]);
        let at = [55, 65, 66, 83, 84, 93, 100].map(|k| groups.of_key(k));
        assert_eq!(at, [0, 0, 1, 1, 2, 3, 3]);
        let ranges = groups.ranges(55, 100);
        assert_eq!(ranges, [(55, 65), (66, 83), (84, 92), (93, 100)]);
    }

    #[test]
    fn the_model_hears_a_body_fixed_in_hz_and_plays_a_key_it_never_heard() {
        // Overtones falling 3 dB each, through a body 8 dB louder around 1.6 kHz: one
        // layer, one register, every other key from C3 to C5, C♯4 unheard.
        let body = |hz: f32| 8.0 * (-((hz / 1600.0).log2() * 3.0).powi(2)).exp();
        let spectrum = |key: u8| -> Vec<f32> {
            let f0 = key_freq(key) as f32;
            let db: Vec<f32> = (0..12)
                .map(|h| -3.0 * h as f32 + body(f0 * (h + 1) as f32))
                .collect();
            let total: f32 = db.iter().map(|d| 10.0_f32.powf(d / 10.0)).sum();
            db.iter().map(|d| d - 10.0 * total.log10()).collect()
        };
        let notes: Vec<Measured> = (48..=72)
            .step_by(2)
            .map(|key| Measured {
                name: key.to_string(),
                key,
                layer: 0,
                group: 0,
                f0: key_freq(key) as f32,
                spectrum: spectrum(key),
                top_hz: 20_000.0,
            })
            .collect();
        let model = Model::fit(&notes.iter().collect::<Vec<_>>());
        let heard = model.predict(0, 0, key_freq(61) as f32);
        let worst = (heard.iter().zip(spectrum(61)))
            .take(12)
            .map(|(p, t)| (p - t).abs())
            .fold(0.0, f32::max);
        // The same overtone of every note, its mean: what a model without the body plays.
        let flat: Vec<f32> = (0..12)
            .map(|h| mean(notes.iter().map(|n| n.spectrum[h])))
            .collect();
        let flat_worst = (flat.iter().zip(spectrum(61)))
            .map(|(p, t)| (p - t).abs())
            .fold(0.0, f32::max);
        // Its body, a level every sixth of an octave smoothed 1:2:1, rounds the peak a little.
        assert!(worst < 1.5 && flat_worst > 3.0, "{worst} {flat_worst}");
    }

    fn note(layer: usize, group: usize, key: u8, spectrum: Vec<f32>) -> Measured {
        Measured {
            name: key.to_string(),
            key,
            layer,
            group,
            f0: key_freq(key) as f32,
            spectrum,
            top_hz: 20_000.0,
        }
    }

    #[test]
    fn a_layer_with_no_notes_in_a_group_plays_its_other_groups() {
        // Layer 1 has notes only in group 0: there, group 1's keys play its group 0.
        let falling = |db: f32| (0..8).map(|h| -db * h as f32).collect::<Vec<f32>>();
        let notes = [
            note(0, 0, 60, falling(3.0)),
            note(0, 1, 72, falling(6.0)),
            note(1, 0, 60, falling(4.0)),
        ];
        let model = Model::fit(&notes.iter().collect::<Vec<_>>());
        let f0 = key_freq(72) as f32;
        assert_eq!(model.predict(1, 1, f0)[..8], model.predict(1, 0, f0)[..8]);
    }

    #[test]
    fn an_overtone_no_note_has_moves_nothing_and_those_above_it_still_move() {
        // Every note's second overtone 50 dB under its first, past the 40 dB counted.
        let notes: Vec<Measured> = [60, 64, 67]
            .map(|key| note(0, 0, key, vec![0.0, -50.0, -10.0, -12.0]))
            .into();
        let model = Model::fit(&notes.iter().collect::<Vec<_>>());
        let m = model.predict(0, 0, key_freq(64) as f32);
        assert!(
            m[1].is_nan() && m[2..4].iter().all(|d| d.is_finite()),
            "{m:?}"
        );
        // A recording 6 dB louder in its third overtone than the model comes down there.
        let from = [m[0], -50.0, m[2] + 6.0, m[3]];
        let d = delta(&from, &m);
        assert_eq!(d[1], 0.0);
        assert!((d[2] + 6.0).abs() < 1e-4, "{d:?}");
    }

    #[test]
    fn a_fitted_zone_playing_partials_is_refused() {
        use synth_core::partials::{Partial, Partials};
        let plain = Zone::everywhere(Sound::init());
        let mut sound = Sound::init();
        let partial = Partial {
            ratio: 1.0,
            gain: 0.5,
            attack: 0.01,
            decay: 1.0,
            knee: None,
            decay2: None,
            beat: None,
        };
        sound.partials = Some(Partials::new(Sound::init().amp, vec![partial]).unwrap());
        let mut with = Zone::everywhere(sound);
        with.keys = (60, 62);
        assert!(refuse_partials(std::slice::from_ref(&plain)).is_ok());
        let refused = refuse_partials(&[plain, with]).unwrap_err();
        assert!(
            refused.contains("C4–D4") && refused.contains("partials"),
            "{refused}"
        );
    }
}
