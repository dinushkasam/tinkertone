//! The instrument model spike (T19.4, #48): one model per instrument, fitted from all its
//! recordings, against today's zones (A).
//!
//! Each note's overtones, averaged over its sustain, split into two parts: the body's,
//! fixed in Hz (a level every sixth of an octave), and the player's, by overtone number,
//! dynamic (the manifest's layer) and string or register. Any key's overtones follow from
//! the two. Every recording the zones don't use tests both: today's zone at its key, and
//! the model built without it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use synth_analysis::analysis::{RANGE_DB, analyse_harmonic, key_name};
use synth_analysis::build::{self, Recorded};
use synth_analysis::manifest::Manifest;
use synth_analysis::measure::{mean, mean_spectrum_db, spectrum_difference_db};
use synth_core::engine::key_freq;

pub struct Options {
    pub manifests: Vec<PathBuf>,
    pub recordings: PathBuf,
    pub out: PathBuf,
}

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

    fn of_key(&self, key: u8) -> usize {
        (self.0.iter())
            .position(|&(lo, hi)| (lo..=hi).contains(&key))
            .unwrap_or(self.0.len() - 1)
    }

    fn name(&self, group: usize) -> String {
        let (lo, hi) = self.0[group];
        format!("{}–{}", key_name(lo.max(55)), key_name(hi.min(103)))
    }
}

pub fn run(options: &Options) -> Result<(), String> {
    fs::create_dir_all(&options.out).map_err(|e| format!("{}: {e}", options.out.display()))?;
    for path in &options.manifests {
        let report = study(path, &options.recordings)?;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
        let file = options.out.join(format!("model-{name}.md"));
        fs::write(&file, &report).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("{report}");
    }
    Ok(())
}

fn study(path: &Path, recordings: &Path) -> Result<String, String> {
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
            let unseen = Model::fit(&others).predict(n.layer, n.group, n.f0)?;
            let model = model.predict(n.layer, n.group, n.f0)?;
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
    for (&(layer, group), v) in &rows {
        row(w, &layer_names[layer], &groups.name(group), v);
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
    Ok(r)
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
