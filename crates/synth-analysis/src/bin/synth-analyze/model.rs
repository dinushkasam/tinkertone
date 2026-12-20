//! The instrument model spike (T19.4, #48): one model per instrument, fitted from all its
//! recordings, against today's zones (A).
//!
//! Each note's overtones, averaged over its sustain, split into two parts: the body's,
//! fixed in Hz (a level every sixth of an octave), and the player's, by overtone number,
//! dynamic (the manifest's layer) and string or register. Any key's overtones follow from
//! the two. Every recording the zones don't use tests both: today's zone at its key, and
//! the model built without it.
//!
//! With `--kit`, it also makes the model into instruments, B (today's zones, each one's
//! overtones moved to the model's at its root) and C (a zone on every key, each moved to
//! the model's at its key), and renders blind listening sets of A, B and C. Only the
//! overtones move: the noise, vibrato and onsets stay today's.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use synth_analysis::analysis::{RANGE_DB, analyse_harmonic, key_name};
use synth_analysis::audio::write_wav;
use synth_analysis::build::{self, Planned, Recorded};
use synth_analysis::manifest::Manifest;
use synth_analysis::measure::{mean, mean_spectrum_db, spectrum_difference_db};
use synth_core::engine::{Command, key_freq};
use synth_core::instrument::{Instrument, InstrumentBaker, MAX_ZONES, Sound, Zone};
use synth_core::offline::Offline;
use synth_core::wave::{Harmonics, Wave};
use synth_core::{file, loudness};

pub struct Options {
    pub manifests: Vec<PathBuf>,
    pub recordings: PathBuf,
    pub out: PathBuf,
    /// Where the listening kit goes, if one is wanted.
    pub kit: Option<PathBuf>,
}

/// How far each zone's overtones move from its recording's to the model's (#48's dial):
/// 1, all the way.
const DIAL: f32 = 1.0;
/// The most an overtone moves, dB.
const MOST_DB: f32 = 20.0;
/// The listening files' sample rate.
const RATE: f32 = 48_000.0;
/// The six orders three versions can take as X, Y and Z.
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];
const VERSIONS: [&str; 3] = [
    "A, today's zones",
    "B, the model at today's zones",
    "C, the model on every key",
];

/// The body's lowest level's centre, Hz, and the step between levels, octaves.
const BODY_LOW_HZ: f32 = 100.0;
const BODY_STEP: f32 = 1.0 / 6.0;
/// Levels from 100 Hz to about 20 kHz.
const BODY_BINS: usize = 46;
/// Rounds of the fit: each part fitted to what the others leave.
const ROUNDS: usize = 40;
/// A key's step to the next is uneven past this, dB.
const JUMP_DB: f32 = 3.0;

/// An unseen note's spectrum differences, dB: from today's zone at its key, the model,
/// and the model built without it.
type Errors = (f32, f32, f32);

/// One recorded note, measured.
struct Measured {
    name: String,
    key: u8,
    layer: usize,
    /// Its string or register.
    group: usize,
    f0: f32,
    /// Its overtones' levels over its sustain, dB against their total.
    spectrum: Vec<f32>,
    /// The highest overtone the analysis measures in its recording, Hz.
    top_hz: f32,
}

impl Measured {
    /// Its overtones within [`RANGE_DB`] of its strongest, by number from 0.
    fn counted(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        let strongest = self
            .spectrum
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        (self.spectrum.iter().copied().enumerate())
            .filter(move |&(_, db)| db >= strongest - RANGE_DB)
    }
}

/// The model: the body's levels, and the player's per layer and group, per overtone.
struct Model {
    body: Vec<f32>,
    player: BTreeMap<(usize, usize), Vec<Option<f32>>>,
    /// The highest overtone it predicts, Hz: as high as the analysis measures.
    top_hz: f32,
}

/// An instrument's strings or registers: each a key range, lowest first.
struct Groups(Vec<(u8, u8)>);

impl Groups {
    /// The violin's strings, by its sources' `keys`; otherwise the flute's registers,
    /// whose octaves start at D5 and D6.
    fn of(manifest: &Manifest) -> Groups {
        let mut ranges: Vec<(u8, u8)> = (manifest.sources.iter())
            .filter_map(|s| synth_analysis::manifest::key_range(&s.keys).ok())
            .filter(|&r| r != (0, 127))
            .collect();
        ranges.sort_unstable();
        ranges.dedup();
        if ranges.is_empty() {
            ranges = vec![(0, 73), (74, 85), (86, 127)];
        }
        Groups(ranges)
    }

    /// The group `key` is in: the first below every range, the last above.
    fn of_key(&self, key: u8) -> usize {
        (self.0.iter())
            .position(|&(lo, hi)| (lo..=hi).contains(&key))
            .unwrap_or(if key < self.0[0].0 {
                0
            } else {
                self.0.len() - 1
            })
    }
}

pub fn run(options: &Options) -> Result<(), String> {
    fs::create_dir_all(&options.out).map_err(|e| format!("{}: {e}", options.out.display()))?;
    for path in &options.manifests {
        let report = study(path, &options.recordings, options.kit.as_deref())?;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
        let file = options.out.join(format!("model-{name}.md"));
        fs::write(&file, &report).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("{report}");
    }
    Ok(())
}

fn study(path: &Path, recordings: &Path, kit: Option<&Path>) -> Result<String, String> {
    let manifest = Manifest::read(path)?;
    let mut notes_left = Vec::new();
    let recorded = build::gather(&manifest, recordings, &mut notes_left)?;
    let planned = build::plan(&manifest, &recorded, &mut notes_left);
    let groups = Groups::of(&manifest);
    eprintln!("{}: measuring {} notes...", manifest.name, recorded.len());
    let notes: Vec<Measured> = build::parallel(recorded.len(), |i| measure(&recorded[i], &groups));
    // Today's zone at each layer and key: the note it plays.
    let zone_at = |layer: usize, key: u8| -> Option<usize> {
        (planned.iter())
            .find(|p| p.layer == layer && (p.keys.0..=p.keys.1).contains(&key))
            .map(|p| p.recorded)
    };
    let used: Vec<bool> = (0..notes.len())
        .map(|i| planned.iter().any(|p| p.recorded == i))
        .collect();
    let everyone: Vec<&Measured> = notes.iter().collect();
    let model = Model::fit(&everyone);

    let mut r = String::new();
    let w = &mut r;
    line(
        w,
        &format!("# {}: the model against today's zones", manifest.name),
    );
    line(w, "");
    line(
        w,
        &format!(
            "{} notes measured, {} of them in today's {} zones. Spectra are each note's \
             overtones over its sustain, dB against their total; two spectra differ by the \
             mean of their overtones' differences within {RANGE_DB} dB of the recording's \
             strongest (`spectrum_difference_db`).",
            notes.len(),
            used.iter().filter(|&&u| u).count(),
            planned.len()
        ),
    );
    line(w, "");

    // Unseen notes: each the zones don't use, against today's zone at its key, the model
    // and the model built without it.
    line(w, "## Unseen notes");
    line(w, "");
    line(
        w,
        "Each note today's zones don't play, against today's zone at its key (A), the model \
         from every note, and the model built without it (unseen). The model passes where \
         unseen comes out at least as close as A.",
    );
    line(w, "");
    line(
        w,
        "| Layer | Group | Notes | A | Model | Unseen | Unseen ≤ A |",
    );
    line(w, "|---|---|---|---|---|---|---|");
    let layer_names: Vec<String> = manifest.layers.iter().map(|l| l.name.clone()).collect();
    let tested: Vec<(usize, f32, f32, f32)> = (0..notes.len())
        .filter(|&i| !used[i])
        .filter_map(|i| {
            let n = &notes[i];
            let a = zone_at(n.layer, n.key)?;
            let others: Vec<&Measured> = (notes.iter().enumerate())
                .filter(|&(j, _)| j != i)
                .map(|(_, m)| m)
                .collect();
            // At its key's pitch, as B and C play it: its own measured pitch would tell the
            // model its intonation.
            let f0 = key_freq(n.key) as f32;
            let unseen = Model::fit(&others).predict(n.layer, n.group, f0)?;
            let model = model.predict(n.layer, n.group, f0)?;
            Some((
                i,
                spectrum_difference_db(&notes[a].spectrum, &n.spectrum),
                spectrum_difference_db(&model, &n.spectrum),
                spectrum_difference_db(&unseen, &n.spectrum),
            ))
        })
        .collect();
    let mut rows: BTreeMap<(usize, usize), Vec<Errors>> = BTreeMap::new();
    for &(i, a, m, u) in &tested {
        rows.entry((notes[i].layer, notes[i].group))
            .or_default()
            .push((a, m, u));
    }
    let row = |w: &mut String, layer: &str, group: &str, v: &[Errors]| {
        let med = |f: fn(&Errors) -> f32| median(v.iter().map(f).collect());
        let wins = v.iter().filter(|t| t.2 <= t.0).count();
        line(
            w,
            &format!(
                "| {layer} | {group} | {} | {:.1} dB | {:.1} dB | {:.1} dB | {wins} of {} |",
                v.len(),
                med(|t| t.0),
                med(|t| t.1),
                med(|t| t.2),
                v.len()
            ),
        );
    };
    // Each group by the keys its notes were measured at.
    let group_name = |group: usize| {
        let keys = notes.iter().filter(|n| n.group == group).map(|n| n.key);
        let (lo, hi) = keys.fold((u8::MAX, 0), |(lo, hi), k| (lo.min(k), hi.max(k)));
        format!("{}–{}", key_name(lo), key_name(hi))
    };
    for (&(layer, group), v) in &rows {
        row(w, &layer_names[layer], &group_name(group), v);
    }
    let all: Vec<Errors> = rows.values().flatten().copied().collect();
    row(w, "**All**", "", &all);
    line(w, "");
    line(
        w,
        "Medians. The worst ten unseen notes, by how far the model built without them misses:",
    );
    line(w, "");
    line(w, "| Note | A | Unseen |");
    line(w, "|---|---|---|");
    let mut worst = tested.clone();
    worst.sort_by(|x, y| y.3.total_cmp(&x.3));
    for &(i, a, _, u) in worst.iter().take(10) {
        line(w, &format!("| {} | {a:.1} dB | {u:.1} dB |", notes[i].name));
    }
    line(w, "");

    // Evenness: each key's spectrum against the next, today's zones and the model at
    // every key (C).
    line(w, "## Evenness");
    line(
        w,
        &format!(
            "\nEach key's spectrum against the next key's, in each layer: today's zones (A), \
             each key playing its zone's note, and the model at every key (C). Steps over \
             {JUMP_DB} dB are listed, with the string or register changes."
        ),
    );
    line(w, "");
    line(
        w,
        "| Layer | A: median, most | A: steps over | C: median, most | C: steps over |",
    );
    line(w, "|---|---|---|---|---|");
    let (lo, hi) = (planned.iter()).fold((u8::MAX, 0), |(lo, hi), p| {
        (lo.min(p.keys.0), hi.max(p.keys.1))
    });
    for (layer, name) in layer_names.iter().enumerate() {
        let a_at = |key: u8| zone_at(layer, key).map(|z| notes[z].spectrum.clone());
        let c_at = |key: u8| model.predict(layer, groups.of_key(key), key_freq(key) as f32);
        let steps = |at: &dyn Fn(u8) -> Option<Vec<f32>>| -> Vec<(u8, f32)> {
            (lo..hi)
                .filter_map(|k| Some((k, spectrum_difference_db(&at(k)?, &at(k + 1)?))))
                .collect()
        };
        let (a, c) = (steps(&a_at), steps(&c_at));
        let summary = |s: &[(u8, f32)]| -> (String, String) {
            let most = s
                .iter()
                .fold((0, 0.0_f32), |m, &(k, d)| if d > m.1 { (k, d) } else { m });
            let over: Vec<String> = (s.iter())
                .filter(|&&(_, d)| d > JUMP_DB)
                .map(|&(k, d)| {
                    let change = groups.of_key(k) != groups.of_key(k + 1);
                    let mark = if change { " (change)" } else { "" };
                    format!("{}–{} {d:.1}{mark}", key_name(k), key_name(k + 1))
                })
                .collect();
            (
                format!(
                    "{:.1}, {:.1} dB ({}–{})",
                    median(s.iter().map(|x| x.1).collect()),
                    most.1,
                    key_name(most.0),
                    key_name(most.0 + 1)
                ),
                if over.is_empty() {
                    "none".to_owned()
                } else {
                    over.join("; ")
                },
            )
        };
        let ((am, ao), (cm, co)) = (summary(&a), summary(&c));
        line(w, &format!("| {name} | {am} | {ao} | {cm} | {co} |"));
    }
    line(w, "");

    // The body, as fitted.
    line(w, "## The body");
    line(w, "");
    line(
        w,
        "Its level every sixth of an octave, dB, centred on 0 over where notes reach:",
    );
    line(w, "");
    line(w, "| Hz | dB |");
    line(w, "|---|---|");
    for (b, db) in model.body.iter().enumerate() {
        line(w, &format!("| {:.0} | {db:+.1} |", bin_hz(b)));
    }
    line(w, "");
    if let Some(kit) = kit {
        let made = Made {
            manifest: &manifest,
            planned: &planned,
            notes: &notes,
            model: &model,
            groups: &groups,
        };
        listening(
            path,
            &made,
            (lo, hi),
            &kit.join(manifest.name.to_lowercase()),
            w,
        )?;
    }
    Ok(r)
}

/// What the versions are made from.
struct Made<'a> {
    manifest: &'a Manifest,
    planned: &'a [Planned],
    notes: &'a [Measured],
    model: &'a Model,
    groups: &'a Groups,
}

/// Makes B and C from today's instrument beside the manifest at `path`, reports their
/// cost, and writes the blind listening sets to `dir`, their answers apart.
fn listening(
    path: &Path,
    made: &Made,
    (lo, hi): (u8, u8),
    dir: &Path,
    w: &mut String,
) -> Result<(), String> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
    let file_path = path.with_file_name(format!("{stem}.instrument.json"));
    let text =
        fs::read_to_string(&file_path).map_err(|e| format!("{}: {e}", file_path.display()))?;
    let today = file::instrument_from_json(&text)?;
    // Today's zones are the build's plan, in its order.
    let planned = made.planned;
    let matches = today.zones().len() == planned.len()
        && (today.zones().iter().zip(planned))
            .all(|(z, p)| z.keys == p.keys && z.velocities == p.velocities);
    if !matches {
        return Err(format!(
            "{}: its zones aren't its manifest's plan",
            file_path.display()
        ));
    }
    // Every move made, over the overtones each recording counts, for the report.
    let mut moves: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut moved = |version: usize, from: &Measured, delta: &[f32]| {
        let counted = from.counted().filter_map(|(h, _)| delta.get(h).copied());
        moves[version].extend(counted);
    };
    let mut zones = today.zones().to_vec();
    for (zone, p) in zones.iter_mut().zip(planned) {
        let group = made.groups.of_key(zone.root);
        if let Some(m) = made
            .model
            .predict(p.layer, group, key_freq(zone.root) as f32)
        {
            let from = &made.notes[p.recorded];
            let d = delta(&from.spectrum, &m);
            moved(0, from, &d);
            retimbre(&mut zone.sound, &d)?;
        }
    }
    let b = like(&today, zones)?;
    let layers = made.manifest.layers.len();
    let c: Vec<Instrument> = (0..layers)
        .map(|layer| {
            let mut zones = Vec::new();
            for key in lo..=hi {
                let Some(i) = (planned.iter())
                    .position(|p| p.layer == layer && (p.keys.0..=p.keys.1).contains(&key))
                else {
                    continue;
                };
                let mut zone = today.zones()[i].clone();
                zone.keys = (key, key);
                zone.velocities = (0.0, 1.0);
                let group = made.groups.of_key(key);
                if let Some(m) = made.model.predict(layer, group, key_freq(key) as f32) {
                    let from = &made.notes[planned[i].recorded];
                    let d = delta(&from.spectrum, &m);
                    moved(1, from, &d);
                    retimbre(&mut zone.sound, &d)?;
                }
                zones.push(zone);
            }
            like(&today, zones)
        })
        .collect::<Result<_, _>>()?;
    line(w, "## Moves");
    line(w, "");
    line(
        w,
        &format!(
            "How far the overtones each recording counts moved, dB: the median and the most \
             either way, and how many reached the most allowed, {MOST_DB} dB."
        ),
    );
    line(w, "");
    line(w, "| Version | Median | Most | At the most |");
    line(w, "|---|---|---|---|");
    for (name, m) in ["B", "C"].iter().zip(&moves) {
        let size: Vec<f32> = m.iter().map(|d| d.abs()).collect();
        let most = size.iter().copied().fold(0.0_f32, f32::max);
        let at_most = size.iter().filter(|&&d| d >= MOST_DB - 1e-3).count();
        line(
            w,
            &format!(
                "| {name} | {:.1} | {most:.1} | {at_most} of {} |",
                median(size.clone()),
                size.len()
            ),
        );
    }
    line(w, "");

    // Cost: zones, the file as the app embeds it, and a bake.
    line(w, "## Cost");
    line(w, "");
    line(w, "| Version | Zones | File | Bake |");
    line(w, "|---|---|---|---|");
    let cost = |instruments: &[&Instrument]| {
        let zones: usize = instruments.iter().map(|i| i.zones().len()).sum();
        let bytes: usize = instruments
            .iter()
            .map(|i| file::instrument_to_json(i).len())
            .sum();
        let start = Instant::now();
        for i in instruments {
            let _ = InstrumentBaker::new().bake(i);
        }
        (zones, bytes, start.elapsed().as_secs_f32() * 1000.0)
    };
    let c_refs: Vec<&Instrument> = c.iter().collect();
    for (name, instruments) in [("A", vec![&today]), ("B", vec![&b]), ("C", c_refs)] {
        let (zones, bytes, ms) = cost(&instruments);
        let over = if zones > MAX_ZONES {
            format!(", over the {MAX_ZONES} allowed")
        } else {
            String::new()
        };
        line(
            w,
            &format!(
                "| {name} | {zones}{over} | {:.2} MB | {ms:.0} ms |",
                bytes as f32 / 1e6
            ),
        );
    }
    line(w, "");

    // The sets: a scale at each layer's velocity and a melody at the middle one's.
    let velocity = |layer: usize| made.manifest.layers[layer].check_velocity();
    let mut sets: Vec<(String, [Vec<f32>; 3])> = Vec::new();
    let scale: Vec<(f32, u8, f32)> = (lo..=hi)
        .enumerate()
        .map(|(i, k)| (i as f32 * 0.4, k, 0.3))
        .collect();
    // Up an octave's arpeggio and down the scale, crossing zones: 0.5 s a note.
    let tune: Vec<(f32, u8, f32)> = [0, 4, 7, 12, 11, 9, 7, 5, 4, 2, 0]
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            (
                i as f32 * 0.5,
                lo + 14 + s,
                if i == 10 { 1.2 } else { 0.45 },
            )
        })
        .collect();
    line(w, "## Evenness as played");
    line(w, "");
    line(
        w,
        &format!(
            "Each scale's notes as rendered, measured against the next key's: the median and \
             the most, dB, and the steps over {JUMP_DB} dB away from a string or register \
             change. Short notes (0.3 s, as in the listening scales) are mostly their onsets; \
             held notes (1.2 s) are measured over their sustain, from 0.4 s on."
        ),
    );
    line(w, "");
    line(w, "| Layer | Notes | A | B | C |");
    line(w, "|---|---|---|---|---|");
    let held: Vec<(f32, u8, f32)> = (lo..=hi)
        .enumerate()
        .map(|(i, k)| (i as f32 * 1.4, k, 1.2))
        .collect();
    let evenness = |s: Vec<Vec<f32>>| -> String {
        let steps: Vec<(u8, f32)> = (0..s.len() - 1)
            .map(|i| (lo + i as u8, spectrum_difference_db(&s[i], &s[i + 1])))
            .collect();
        let most = steps.iter().map(|x| x.1).fold(0.0_f32, f32::max);
        let uneven = (steps.iter())
            .filter(|&&(k, d)| d > JUMP_DB && made.groups.of_key(k) == made.groups.of_key(k + 1))
            .count();
        format!(
            "{:.1}, {most:.1}; {uneven} over",
            median(steps.iter().map(|x| x.1).collect())
        )
    };
    for (layer, l) in made.manifest.layers.iter().enumerate() {
        let versions = [&today, &b, &c[layer]];
        let short = with_velocity(&scale, velocity(layer));
        let renders = versions.map(|v| play(v, &short));
        let cells: Vec<String> = (renders.iter())
            .map(|r| evenness(played_spectra(r, lo, hi, 0.4, (0.0, 0.3))))
            .collect();
        line(
            w,
            &format!("| {} | short | {} |", l.name, cells.join(" | ")),
        );
        let long = with_velocity(&held, velocity(layer));
        let cells: Vec<String> = (versions.iter())
            .map(|v| evenness(played_spectra(&play(v, &long), lo, hi, 1.4, (0.4, 1.2))))
            .collect();
        line(w, &format!("| {} | held | {} |", l.name, cells.join(" | ")));
        sets.push((format!("scale-{}", l.name), renders));
    }
    line(w, "");
    let mid = layers / 2;
    // An octave from the melody's first key, held: the sustain, across zones.
    let octave: Vec<(f32, u8, f32)> = (0..=12_u8)
        .map(|i| (f32::from(i) * 1.4, lo + 14 + i, 1.2))
        .collect();
    let notes = with_velocity(&octave, velocity(mid));
    let name = format!("held-{}", made.manifest.layers[mid].name);
    sets.push((name, [&today, &b, &c[mid]].map(|v| play(v, &notes))));
    let notes = with_velocity(&tune, velocity(mid));
    let name = format!("melody-{}", made.manifest.layers[mid].name);
    sets.push((
        name,
        [
            play(&today, &notes),
            play(&b, &notes),
            play(&c[mid], &notes),
        ],
    ));

    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut answers = format!("# {}: which is which\n\n", made.manifest.name);
    line(w, "## Listening");
    line(w, "");
    line(
        w,
        &format!(
            "In `{}`, each set as X, Y and Z, each matched in loudness: A, B and C in an \
             order of its own, given in `answers.md`. Only the overtones differ: the noise, \
             vibrato and onsets are today's. The dial is at {DIAL}.",
            dir.display()
        ),
    );
    line(w, "");
    for (name, renders) in &sets {
        let order = order_for(&format!("{}{name}", made.manifest.name));
        let lufs: Vec<f64> = renders.iter().map(|s| lufs(s)).collect();
        let target = lufs.iter().sum::<f64>() / 3.0;
        let matched: Vec<Vec<f32>> = (renders.iter().zip(&lufs))
            .map(|(s, l)| {
                let g = 10f64.powf((target - l) / 20.0) as f32;
                s.iter().map(|x| x * g).collect()
            })
            .collect();
        let peak = matched
            .iter()
            .flatten()
            .fold(0.0_f32, |m, x| m.max(x.abs()));
        let g = 10.0_f32.powf(-1.0 / 20.0) / peak.max(1e-9);
        for (letter, &version) in ["X", "Y", "Z"].iter().zip(&order) {
            let samples: Vec<f32> = matched[version].iter().map(|x| x * g).collect();
            let file = dir.join(format!("{name}-{letter}.wav"));
            write_wav(&file, RATE as u32, &samples)
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
        line(w, &format!("- `{name}`: X, Y and Z"));
        answers.push_str(&format!(
            "- `{name}`: X is {}; Y is {}; Z is {}.\n",
            VERSIONS[order[0]], VERSIONS[order[1]], VERSIONS[order[2]]
        ));
    }
    let file = dir.join("answers.md");
    fs::write(&file, answers).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(())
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

/// `notes` (start, key, length) at `velocity`.
fn with_velocity(notes: &[(f32, u8, f32)], velocity: f32) -> Vec<(f32, u8, f32, f32)> {
    notes
        .iter()
        .map(|&(t, k, len)| (t, k, velocity, len))
        .collect()
}

/// An instrument of `zones` with `today`'s name, category, voice and gain.
fn like(today: &Instrument, zones: Vec<Zone>) -> Result<Instrument, String> {
    let mut i = Instrument::from_zones(today.name.clone(), zones).map_err(|e| e.to_string())?;
    i.category = today.category;
    i.voice = today.voice;
    i.gain = today.gain;
    Ok(i)
}

/// How far each overtone moves from `from` (a recording's spectrum) to `to` (the
/// model's), dB, by the dial and within [`MOST_DB`].
fn delta(from: &[f32], to: &[f32]) -> Vec<f32> {
    (from.iter().zip(to))
        .map(|(f, t)| (DIAL * (t - f)).clamp(-MOST_DB, MOST_DB))
        .collect()
}

/// `sound`'s keyframes, each overtone `delta_db` louder (those past its end unmoved).
/// The bake scales each keyframe to the same peak, so the zone keeps its peak.
fn retimbre(sound: &mut Sound, delta_db: &[f32]) -> Result<(), String> {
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
    stereo[2 * latency..]
        .chunks(2)
        .map(|f| DOWN * f[0])
        .collect()
}

fn lufs(signal: &[f32]) -> f64 {
    let frames: Vec<[f32; 2]> = signal.iter().map(|&s| [s, s]).collect();
    loudness::of(&frames, RATE)
}

/// The order a set's versions play as X, Y and Z: one of six, from its name.
fn order_for(name: &str) -> [usize; 3] {
    let hash = (name.bytes()).fold(2_166_136_261_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    ORDERS[(hash % 6) as usize]
}

/// `recorded`, measured: its overtones' levels over its sustain.
fn measure(recorded: &Recorded, groups: &Groups) -> Measured {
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

impl Model {
    /// Fits the body and the player to `notes`, each part in turn to what the others
    /// leave, with a level of each note's own.
    fn fit(notes: &[&Measured]) -> Model {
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
                    (
                        g,
                        s.iter()
                            .map(|&(t, c)| (c > 0).then(|| t / c as f32))
                            .collect(),
                    )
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
            let centre = mean(
                (bins.iter().zip(&body))
                    .filter(|(b, _)| b.1 > 0)
                    .map(|(_, &d)| d),
            );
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
    /// total, over the overtones the analysis would measure; none for a layer and group it
    /// has no notes in. An overtone the layer and group have no level for takes the mean
    /// of the layer's other groups that have one, or failing those of every layer's.
    fn predict(&self, layer: usize, group: usize, f0: f32) -> Option<Vec<f32>> {
        let own = self.player.get(&(layer, group))?;
        let borrowed = |h: usize, same_layer: bool| -> Option<f32> {
            let have: Vec<f32> = (self.player.iter())
                .filter(|&(&(l, _), _)| !same_layer || l == layer)
                .filter_map(|(_, p)| p.get(h).copied().flatten())
                .collect();
            (!have.is_empty()).then(|| mean(have.into_iter()))
        };
        let db: Vec<f32> = (0..)
            .take_while(|&h| overtone_hz(f0, h) <= self.top_hz)
            .map_while(|h| {
                let p = (own.get(h).copied().flatten())
                    .or_else(|| borrowed(h, true))
                    .or_else(|| borrowed(h, false))?;
                Some(p + body_at(&self.body, overtone_hz(f0, h)))
            })
            .collect();
        let total: f32 = db.iter().map(|d| 10.0_f32.powf(d / 10.0)).sum();
        Some(
            db.iter()
                .map(|d| d - 10.0 * total.max(1e-30).log10())
                .collect(),
        )
    }
}

fn overtone_hz(f0: f32, h: usize) -> f32 {
    f0 * (h + 1) as f32
}

fn bin_hz(b: usize) -> f32 {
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
            let near = had
                .iter()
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

fn median(mut v: Vec<f32>) -> f32 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 {
        v[m]
    } else {
        0.5 * (v[m - 1] + v[m])
    }
}

fn line(report: &mut String, text: &str) {
    report.push_str(text);
    report.push('\n');
}
