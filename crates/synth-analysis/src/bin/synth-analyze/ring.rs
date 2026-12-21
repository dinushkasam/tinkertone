//! The ringing instruments' spike (T19.7, #59): how uneven the guitar's and piano's notes
//! are from key to key, in each dynamic. Their notes ring, so they are mostly attack and
//! decay: each note is measured at its level, how bright it starts, how fast each overtone
//! falls, and the noise of its attack.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use synth_analysis::analysis::{Note, analyse, key_name, levels_db};
use synth_analysis::audio;
use synth_analysis::build::{Recorded, gather, measure_note, parallel, plan, scale_sound};
use synth_analysis::check;
use synth_analysis::manifest::Manifest;
use synth_analysis::measure::{mean, spectrum_difference_db};
use synth_analysis::model::{Measured, Model, delta, retimbre};
use synth_core::engine::{Command, key_freq};
use synth_core::instrument::{Instrument, InstrumentBaker, MAX_NOISE_GAIN, MAX_ZONES, Zone};
use synth_core::loudness;
use synth_core::offline::Offline;

/// Frames from the peak the start is read over: 30 ms at the analysis's 10 ms.
const START_FRAMES: usize = 3;
/// Overtones whose fall is measured.
const DECAY_OVERTONES: usize = 8;
/// The fall is read over this long from the peak, s.
const DECAY_SECONDS: f32 = 1.0;
/// An overtone's frames more than this far under its own loudest are left out of its fall.
const DECAY_RANGE_DB: f32 = 40.0;

/// One recorded note, measured.
pub struct Rung {
    pub name: String,
    pub key: u8,
    pub layer: usize,
    /// Its source: a string, for the guitar.
    pub group: usize,
    /// Its loudest frame, dBFS.
    pub level_db: f32,
    /// Its overtones over its first 30 ms from its loudest frame, dB against their total.
    pub start: Vec<f32>,
    /// How fast each of its first overtones falls over its first second, dB/s; NaN where too
    /// few frames are left to tell.
    pub decay: Vec<f32>,
    /// Its noise against its tone over the same 30 ms, dB.
    pub noise_db: f32,
}

/// `note`, from `recorded`, measured.
pub fn measure(recorded: &Recorded, note: &Note) -> Rung {
    let (name, key, layer, group) = (
        &recorded.name,
        recorded.key,
        recorded.layer,
        recorded.source,
    );
    measure_as(name, key, layer, group, note)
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
    let end = (peak + (DECAY_SECONDS * rate) as usize).min(amps.len());
    let decay = (0..DECAY_OVERTONES.min(count))
        .map(|k| {
            let loudest = (peak..end).map(|j| amps[j][k]).fold(0.0_f32, f32::max);
            let keep = loudest * 10.0_f32.powf(-DECAY_RANGE_DB / 20.0);
            let points: Vec<(f32, f32)> = (peak..end)
                .filter(|&j| amps[j][k] > keep && amps[j][k] > 0.0)
                .map(|j| ((j - peak) as f32 / rate, 20.0 * amps[j][k].log10()))
                .collect();
            slope(&points)
        })
        .collect();
    let f0 = note.nominal_f0;
    let noise = mean(
        frames
            .clone()
            .map(|j| note.noise[j].iter().sum::<f32>() * f0),
    );
    let tone = mean(frames.map(|j| amps[j].iter().map(|a| a * a / 2.0).sum::<f32>()));
    Rung {
        name: name.to_owned(),
        key,
        layer,
        group,
        level_db: levels[peak],
        start,
        decay,
        noise_db: 10.0 * (noise / tone.max(1e-30)).max(1e-12).log10(),
    }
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

/// The mean difference between two notes' falls, dB/s, over the overtones both have.
fn decay_difference(a: &[f32], b: &[f32]) -> f32 {
    mean(
        (a.iter().zip(b))
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (x - y).abs()),
    )
}

/// Every note `manifest` gives, and each measured.
pub fn measure_all(
    manifest: &Manifest,
    recordings: &Path,
) -> Result<(Vec<Recorded>, Vec<Rung>), String> {
    let recorded = gather(manifest, recordings, &mut Vec::new())?;
    let mut rungs = parallel(recorded.len(), |i| {
        let note = measure_note(manifest, &recorded[i]);
        measure(&recorded[i], &note)
    });
    let strings = strings(manifest);
    rungs.iter_mut().for_each(|r| r.group = strings[r.group]);
    Ok((recorded, rungs))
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
/// each weighed by its nearness (tricube), or their mean under three. NaN with none.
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
    let w: f32 = near.iter().map(|p| p.2).sum();
    if near.is_empty() || w <= 0.0 {
        return f32::NAN;
    }
    let (mk, mv) = (
        near.iter().map(|p| p.2 * p.0).sum::<f32>() / w,
        near.iter().map(|p| p.2 * p.1).sum::<f32>() / w,
    );
    if near.len() < 3 {
        return mv;
    }
    let skk: f32 = near.iter().map(|p| p.2 * (p.0 - mk).powi(2)).sum();
    let skv: f32 = near.iter().map(|p| p.2 * (p.0 - mk) * (p.1 - mv)).sum();
    mv + skv / skk.max(1e-6) * (key - mk)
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
}

impl Moves {
    /// From a comma list of `level`, `start`, `fall` and `noise`.
    pub fn parse(list: &str) -> Result<Moves, String> {
        let names: Vec<&str> = list.split(',').map(str::trim).collect();
        if let Some(bad) = names
            .iter()
            .find(|n| !["level", "start", "fall", "noise"].contains(n))
        {
            return Err(format!(
                "{bad} is not a measure: level, start, fall or noise"
            ));
        }
        Ok(Moves {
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
    // Its loudest frame's level, as the analysis reads a note's (and the curves are of).
    let peak_at = |zone: &Zone, key: u8, velocity: f32| -> Result<f32, String> {
        let played = check::render(zone, key, velocity, RATE, Some(1.5), (2.0 * RATE) as usize)?;
        let hop = (RATE / 100.0) as usize;
        Ok(levels_db(&played, hop)
            .into_iter()
            .fold(f32::NEG_INFINITY, f32::max))
    };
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
            if moves.fall && was < 0.0 && now < 0.0 {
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

/// `instrument`'s zones (fitted as `manifest` plans them from `recorded`) moved to curves
/// fitted to every note in `rungs`: a zone on every key its zones cover, in each layer,
/// each the zone playing that layer there moved at that key to that layer's curves, over
/// the layer's own velocities, where those fit in [`MAX_ZONES`]; otherwise each zone moved
/// at its root. Where a layer wasn't recorded at a key, the zone playing it there today
/// is another layer's, spread over its velocities. The instrument, how far each zone's
/// level moved (dB), and how many zones a zone on every key takes.
pub fn lay(
    manifest: &Manifest,
    recorded: &[Recorded],
    rungs: &[Rung],
    instrument: &Instrument,
    moves: Moves,
) -> Result<(Instrument, Vec<f32>, usize), String> {
    let planned = plan(manifest, recorded, &mut Vec::new());
    let zones = instrument.zones();
    if zones.len() != planned.len() {
        return Err(format!(
            "{} zones, {} planned: rebuild the instrument",
            zones.len(),
            planned.len()
        ));
    }
    let all: Vec<&Rung> = rungs.iter().collect();
    let start = Model::fit(
        &rungs
            .iter()
            .map(as_measured)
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
            let velocity = l.check_velocity();
            if let Some(z) = planned.iter().position(|p| {
                (p.keys.0..=p.keys.1).contains(&key)
                    && (p.velocities.0..=p.velocities.1).contains(&velocity)
            }) {
                jobs.push((z, key, layer));
            }
        }
    }
    let on_every_key = jobs.len();
    let every_key = on_every_key <= MAX_ZONES;
    if !every_key {
        jobs = (0..zones.len())
            .map(|z| (z, zones[z].root, planned[z].layer))
            .collect();
    }
    let laid = parallel(jobs.len(), |j| {
        let (z, key, layer) = jobs[j];
        let from = &rungs[planned[z].recorded];
        let mut zone = zones[z].clone();
        if every_key {
            zone.keys = (key, key);
            let [soft, loud] = manifest.layers[layer].velocities;
            zone.velocities = (soft, loud);
        }
        let moved = move_zone(
            &mut zone,
            from,
            &all,
            &start,
            (key, layer, from.group),
            (
                manifest.layers[from.layer].check_velocity(),
                manifest.layers[layer].check_velocity(),
            ),
            moves,
        )?;
        Ok((zone, moved))
    })
    .into_iter()
    .collect::<Result<Vec<(Zone, f32)>, String>>()?;
    let (zones, moves): (Vec<Zone>, Vec<f32>) = laid.into_iter().unzip();
    let mut out =
        Instrument::from_zones(instrument.name.clone(), zones).map_err(|e| e.to_string())?;
    out.voice = instrument.voice;
    out.category = instrument.category;
    out.gain = instrument.gain;
    Ok((out, moves, on_every_key))
}

/// The spike for one manifest: its notes measured, the curves tested on those no zone
/// plays, its zones laid on them, both instruments played key by key and compared, and,
/// given `kit`, a blind listening kit, the recordings' own kit and the model's instrument
/// written there.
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
    let (recorded, rungs) = measure_all(&manifest, recordings)?;
    let mut out = report(&manifest, &rungs);
    out += &unseen(&manifest, &recorded, &rungs);
    let (model, levels, on_every_key) = lay(&manifest, &recorded, &rungs, &today, moves)?;
    let mut abs: Vec<f32> = levels.iter().map(|m| m.abs()).collect();
    abs.sort_by(f32::total_cmp);
    out += &format!(
        "{}: {} zones laid, {} (a zone on every key takes {on_every_key}); levels moved {:.1} dB at the median, {:.1} at most\n",
        manifest.name,
        model.zones().len(),
        if on_every_key <= MAX_ZONES {
            "one on every key"
        } else {
            "each moved at its root"
        },
        abs.get(abs.len() / 2).copied().unwrap_or(0.0),
        abs.last().copied().unwrap_or(0.0),
    );
    // Each key's string: that of the zone playing it today at the layer's velocity, as
    // `as_played` picks it; where a layer wasn't recorded at a key, another layer's zone
    // spreads over its velocities.
    let planned = plan(&manifest, &recorded, &mut Vec::new());
    let group_of = |layer: usize, key: u8| {
        let velocity = manifest.layers[layer].check_velocity();
        (planned.iter())
            .find(|p| {
                (p.keys.0..=p.keys.1).contains(&key)
                    && (p.velocities.0..=p.velocities.1).contains(&velocity)
            })
            .map(|p| rungs[p.recorded].group)
    };
    let (a, b) = (
        as_played(&manifest, &today, &group_of)?,
        as_played(&manifest, &model, &group_of)?,
    );
    let (ea, eb) = (evenness(&manifest, &a), evenness(&manifest, &b));
    out += "As played, key to key on a string: median, most, steps over 3 dB / 6 dB / 10 dB/s / 6 dB (today -> the model)\n";
    for (l, layer) in manifest.layers.iter().enumerate() {
        let cell = |x: (f32, f32, usize), y: (f32, f32, usize)| {
            format!(
                "{:.1}, {:.1}, {} -> {:.1}, {:.1}, {}",
                x.0, x.1, x.2, y.0, y.1, y.2
            )
        };
        out += &format!(
            "  {}: level {} | start {} | fall {} | noise {}\n",
            layer.name,
            cell(ea[l][0], eb[l][0]),
            cell(ea[l][1], eb[l][1]),
            cell(ea[l][2], eb[l][2]),
            cell(ea[l][3], eb[l][3]),
        );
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

/// Every key `instrument` plays in each of `manifest`'s layers, alone at the layer's
/// velocity, held 1.5 s, measured as a recording is; each under the string (`group_of`)
/// its key's zone was recorded on.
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
        let mut played =
            check::render(zone, key, velocity, RATE, Some(1.5), (2.0 * RATE) as usize)?;
        played.iter_mut().for_each(|s| *s *= instrument.gain);
        let note = analyse(&played, RATE, key_freq(key) as f32);
        Ok(measure_as(&key_name(key), key, layer, group, &note))
    })
    .into_iter()
    .collect()
}

/// Per layer, each measure's steps from key to key on the same string as played: the
/// median, the most, and how many pass a step one hears (3 dB of level, 6 dB of start,
/// 10 dB/s of fall, 6 dB of noise).
pub fn evenness(manifest: &Manifest, played: &[Rung]) -> Vec<[(f32, f32, usize); 4]> {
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
    let mf = manifest
        .layers
        .get(1)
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
        let fall: Vec<f32> = (0..n.decay.len())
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
