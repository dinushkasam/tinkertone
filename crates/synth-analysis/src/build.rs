//! `synth-analyze build`: a manifest's recordings made into an instrument and its report
//! (MVP design §5.2, §5.5). The recordings are read and cut into notes; the zones are
//! laid out over the keys and the velocity layers; each zone's note is measured, fitted
//! into a sound, rendered through the engine and compared with its recording, fitted
//! again with more keyframes or partials if its overtones miss; and the instrument and
//! the report are written beside the manifest.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use synth_core::bake::{level_in, top_harmonic_in};
use synth_core::engine::key_freq;
use synth_core::envelope::Sustain;
use synth_core::instrument::{Instrument, MAX_BOOST, MAX_KEYFRAMES, MAX_NOISE_GAIN, Sound, Zone};
use synth_core::partials::MAX_PARTIALS;

use crate::analysis::{
    Note, analyse, analyse_harmonic, analyse_unpitched, cut_notes, detect_named_key, key_name,
    median, onset, split_notes, strike,
};
use crate::audio;
use crate::check::{self, Check, Join, LEVEL_DB, NoiseAgainstTone};
use crate::envelopes;
use crate::fit::{LEVEL_FLOOR, LEVEL_TOLERANCE_DB};
use crate::manifest::{Layer, Manifest, layer_named, parse_key};
use crate::measure::{Measures, compare};
use crate::model::Modelled;
use crate::ring::{self, Laid, Moves};
use crate::sound::{Carrier, FEWEST_NOISE_BANDS, Fitted, Hold, Loop, Settings, fit_sound_with};
use crate::tones;
use crate::{model, report, resynth};

/// A sustain loop's join is measured over this many wraps.
const JOIN_WRAPS: usize = 3;
/// A note named by its file is checked to sound within this many semitones of its key.
const KEY_SLACK: f32 = 2.0;
/// A high-passed recording ([`Manifest::high_pass`]) is cut off at this share of its
/// lowest key's frequency: an octave under it.
const HIGH_PASS_UNDER: f32 = 0.5;
/// The velocity an instrument's levels are set and checked at ([`set_levels`]).
pub const REFERENCE_VELOCITY: f32 = 0.9;
/// Where the top layer's median zone peaks at [`REFERENCE_VELOCITY`], dBFS: about where
/// the presets peak there on G4 (−12 to −7 dBFS).
pub const PEAK_DBFS: f32 = -10.0;

/// One recorded note that may become a zone.
#[derive(Clone, Debug)]
pub struct Recorded {
    /// The file's name and the note's key, such as `Flute.vib.mf.B3B4 A4`.
    pub name: String,
    /// Its source, by its place in the manifest's.
    pub source: usize,
    /// Its layer, by its place in its source's layers.
    pub layer: usize,
    pub key: u8,
    /// Its detected pitch, Hz (the key's, for unpitched notes).
    pub f0: f32,
    pub sample_rate: f32,
    /// The note, mixed to mono.
    pub signal: Vec<f32>,
    pub choke: Option<u8>,
}

/// A zone laid out: where it plays, and which recorded note it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub keys: (u8, u8),
    pub velocities: (f32, f32),
    pub layer: usize,
    /// Its note, by its place among the recorded notes.
    pub recorded: usize,
}

/// One fit tried for a zone: the keyframes and partials it used, whether its noise was
/// fitted to what its partials leave ([`Settings::noise_past_partials`]), whether its
/// bands had levels of their own ([`Settings::noise_band_levels`]), whether its partials
/// could beat ([`Settings::beats`]), whether its tables were fine
/// ([`Settings::fine_tables`]), and its overtone and noise errors, dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempt {
    pub keyframes: usize,
    pub partials: usize,
    pub overtones_db: f32,
    pub noise_past_partials: bool,
    pub noise_band_levels: bool,
    /// How many noise bands it fitted.
    pub noise_bands: usize,
    pub beats: bool,
    pub fine_tables: bool,
    pub noise_db: f32,
}

/// A zone fitted and checked.
#[derive(Clone, Debug)]
pub struct Fit {
    pub planned: Planned,
    pub name: String,
    /// Its layer's name.
    pub layer: String,
    pub root: u8,
    /// The velocity it was checked at.
    pub velocity: f32,
    pub fitted: Fitted,
    pub check: Check,
    /// Every fit tried, the kept one among them.
    pub attempts: Vec<Attempt>,
    /// The sustain loop's join, for a looping zone.
    pub join: Option<Join>,
    /// What the ceiling reaches ([`crate::resynth::ceiling`]): the most a fit could.
    pub ceiling: Measures,
    /// What its amp carries ([`CARRIERS`]), chosen by [`choose_carriers`].
    pub carrier: Carrier,
    /// The zone fitted with each carrier it may use, its own among them.
    pub candidates: Vec<Candidate>,
    /// The gain its amp was scaled by to set its level ([`set_levels`]), dB: 0 for the
    /// zone that needs the most, negative for the rest.
    pub gain_db: f32,
    /// Its recorded note, as measured.
    pub note: Note,
    /// How its noise was held to its layer's ([`hold_noise`]): none for a drum's, or a
    /// zone without noise.
    pub noise: Option<HeldNoise>,
}

impl Fit {
    /// How much closer its noise comes to its tone as a held note starts than over its
    /// loop, as built, dB (#46): none for a note that doesn't loop, has no noise, or no
    /// start to measure.
    pub fn onset_noise_db(&self) -> Option<f32> {
        self.fitted.looped?;
        let closer = self.noise.as_ref()?.played.onset_over_held_db();
        (!closer.is_nan()).then_some(closer)
    }

    /// Whether its onset noise meets [`check::ONSET_NOISE_DB`], or isn't measured.
    pub fn onset_noise_met(&self) -> bool {
        self.onset_noise_db()
            .is_none_or(|closer| closer <= check::ONSET_NOISE_DB)
    }

    /// Whether it meets every target: each measure, against its ceiling, and its onset
    /// noise.
    pub fn meets_every_target(&self) -> bool {
        self.check.misses_against(&self.ceiling).is_empty() && self.onset_noise_met()
    }
}

/// How a zone's noise was held to its layer's (#46, [`hold_noise`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HeldNoise {
    /// Its noise against its tone as fitted.
    pub fitted: NoiseAgainstTone,
    /// Its measures as fitted, before the hold, whose overtone and noise measures the
    /// zone keeps ([`HeldNoise::keep_fitted`]).
    pub measures: Measures,
    /// Its layer's median noise against tone, held and above [`check::HISS_HZ`], dB.
    pub layer_held_db: f32,
    pub layer_hiss_db: f32,
    /// How far its noise was lowered, dB: 0 or less.
    pub lowered_db: f32,
    /// Its noise against its tone as built.
    pub played: NoiseAgainstTone,
}

impl HeldNoise {
    /// Puts its overtone and noise measures as fitted into `measures`: they check how
    /// closely the fit plays its recording, and the hold changes only the noise, which
    /// both read. The gaps between the overtones hold the recording's noise, and so do a
    /// weak overtone's bins and the frames where its noise led its tone. Lowered, the
    /// noise measure would not follow the bands where the tone's own spill sets it (a
    /// synthetic breath 12 dB over its neighbours', lowered to theirs, measured 6–12 dB
    /// over its recording lowered alike in the octaves from 125 Hz to 1 kHz), and capped
    /// as it starts, the flute's pp F4 read its overtones 0.1 dB further off, past their
    /// target. The hold is checked by its noise against its tone.
    fn keep_fitted(&self, measures: &mut Measures) {
        let m = &self.measures;
        (measures.overtones_db, measures.overtones_in_tables_db) =
            (m.overtones_db, m.overtones_in_tables_db);
        measures.tables_top = m.tables_top;
        measures.overtone_errors.clone_from(&m.overtone_errors);
        (measures.noise_db, measures.noise_short_db) = (m.noise_db, m.noise_short_db);
        measures.noise_bands.clone_from(&m.noise_bands);
    }
}

/// A zone fitted with one of the [`CARRIERS`]: its sound, its check, and its peak at amp
/// 1 and [`REFERENCE_VELOCITY`], dBFS.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub carrier: Carrier,
    pub fitted: Fitted,
    pub check: Check,
    pub peak_db: f32,
}

/// How an instrument's levels were set ([`set_levels`]), as played.
#[derive(Clone, Debug, PartialEq)]
pub struct Levels {
    /// The instrument's gain.
    pub gain: f32,
    /// The peak of the top layer's median zone at [`REFERENCE_VELOCITY`], dBFS (a kit's
    /// pieces each less its source's `level_db`).
    pub peak_dbfs: f32,
    /// Each layer under the top one, loudest first.
    pub steps: Vec<Step>,
    /// The zones that would need their amp over 1, which play too quietly.
    pub capped: Vec<Capped>,
    /// For a made instrument, levelled by its made zones ([`level_made`]): how much
    /// every made zone is boosted past the instrument's gain at 1, times (1 for none).
    /// `None` for one levelled by its fitted zones alone.
    pub made_boost: Option<f32>,
}

/// A layer's step under the next louder one at the same velocity: by the median over the
/// keys both have, of the difference in the zones' peaks.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The layer's name.
    pub layer: String,
    /// The step set for it, dB.
    pub set_db: f32,
    /// The step as played, dB.
    pub played_db: f32,
}

/// A zone that plays short of its level: its sound at amp 1 is too quiet, or the zone at
/// its keys in the next louder layer plays short and holds it under.
#[derive(Clone, Debug, PartialEq)]
pub struct Capped {
    /// The zone, by its place among the fits.
    pub zone: usize,
    /// The loudest it may play, its peak at gain 1 and [`REFERENCE_VELOCITY`], dBFS.
    pub ceiling_dbfs: f32,
    /// How far short of its level it plays, dB.
    pub short_db: f32,
}

/// What a build made.
#[derive(Debug)]
pub struct Built {
    pub instrument: Instrument,
    pub fits: Vec<Fit>,
    pub levels: Levels,
    /// The model and its zones, for a manifest with one (T19.6).
    pub modelled: Option<Modelled>,
    /// The made zones and what they took, for a made manifest (T19.11).
    pub made: Option<Laid>,
    /// Keys a layer has no recording near, and recordings left out, in words.
    pub notes: Vec<String>,
    pub report: String,
    pub instrument_path: PathBuf,
    pub report_path: PathBuf,
}

/// Builds the instrument `manifest_path` describes from the recordings under
/// `recordings`: writes `<name>.instrument.json` beside the manifest and the report
/// `reports/<name>.md` under its folder, `<name>` being the manifest's file name without
/// `.json`.
pub fn build(manifest_path: &Path, recordings: &Path) -> Result<Built, String> {
    let manifest = Manifest::read(manifest_path)?;
    let stem = manifest_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("{}: no file name", manifest_path.display()))?;
    let dir = manifest_path.parent().unwrap_or(Path::new(""));
    let mut notes = Vec::new();
    let recorded = gather(&manifest, recordings, &mut notes)?;
    if recorded.is_empty() {
        return Err("no recorded notes found for the manifest's sources".to_owned());
    }
    let planned = plan(&manifest, &recorded, &mut notes);
    eprintln!(
        "Fitting {} zones from {} recorded notes...",
        planned.len(),
        recorded.len()
    );
    let mut fits = fit_all(&manifest, &recorded, &planned)?;
    choose_carriers(&manifest, &recorded, &mut fits)?;
    if !manifest.unpitched {
        hold_noise(&manifest, &recorded, &mut fits)?;
    }
    let mut levels = set_levels(&manifest, &recorded, &mut fits)?;
    for f in &mut fits {
        if let Some(held) = &f.noise {
            held.keep_fitted(&mut f.check.measures);
        }
    }

    let mut zones: Vec<Zone> = fits
        .iter()
        .map(|f| Zone {
            keys: f.planned.keys,
            velocities: f.planned.velocities,
            root: f.root,
            fixed_pitch: manifest.unpitched,
            choke: recorded[f.planned.recorded].choke,
            sound: f.fitted.sound.clone(),
        })
        .collect();
    // Each zone's onset as played (#174), for the report.
    let onsets = (fits.iter().zip(&zones))
        .map(|(f, zone)| {
            let note = &recorded[f.planned.recorded];
            let rate = note.sample_rate;
            let len = note.signal.len();
            let rendered = check::render(zone, f.root, f.velocity, rate, f.fitted.held, len)?;
            Ok(check::onset_ms(&rendered, rate))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    // The model (T19.6): a zone on every key, each the fitted zone there moved to it.
    let modelled = match &manifest.model {
        Some(settings) => {
            eprintln!(
                "Fitting the model from {} recorded notes...",
                recorded.len()
            );
            let planned: Vec<&Planned> = fits.iter().map(|f| &f.planned).collect();
            let modelled = model::lay(
                &manifest,
                settings,
                &recorded,
                &planned,
                &zones,
                levels.gain,
            )?;
            zones.clone_from(&modelled.zones);
            Some(modelled)
        }
        None => None,
    };
    // Made (T19.11): every key's zone made from curves over the keys alone, laid on the
    // fitted zones, which give each layer's loudness and the attack noise as played. A
    // looping manifest's are held notes, fitted in its own form (T20.7, `ring::held`).
    let made = match manifest.made {
        true => {
            eprintln!("Making the zones from {} recorded notes...", recorded.len());
            let mut fitted = Instrument::from_zones(manifest.name.clone(), zones.clone())
                .map_err(|e| e.to_string())?;
            fitted.voice = manifest.voice;
            fitted.gain = levels.gain;
            let laid = ring::laid(&manifest, &recorded, &fitted, Moves::parse("made")?)?;
            zones = laid.instrument.zones().to_vec();
            level_made(&manifest, &mut zones, &laid.layers, &mut levels)?;
            Some(laid)
        }
        false => None,
    };
    let designed = design(&manifest, dir, levels.gain)?;
    add_designed(&mut zones, &manifest, &designed)?;
    let mut instrument =
        Instrument::from_zones(manifest.name.clone(), zones).map_err(|e| e.to_string())?;
    instrument.voice = manifest.voice;
    instrument.category = manifest.category;
    instrument.gain = levels.gain;
    instrument.check().map_err(|e| e.to_string())?;

    let instrument_path = dir.join(format!("{stem}.instrument.json"));
    let report_path = dir.join("reports").join(format!("{stem}.md"));
    let report = report::write(
        &manifest,
        manifest_path,
        &fits,
        &onsets,
        &levels,
        &designed,
        modelled.as_ref(),
        made.as_ref(),
        &notes,
    );
    // Plain JSON on one line, as the app embeds it (design §9).
    fs::write(
        &instrument_path,
        synth_core::file::instrument_to_json(&instrument),
    )
    .map_err(|e| format!("{}: {e}", instrument_path.display()))?;
    fs::create_dir_all(dir.join("reports")).map_err(|e| format!("{}: {e}", dir.display()))?;
    fs::write(&report_path, &report).map_err(|e| format!("{}: {e}", report_path.display()))?;
    Ok(Built {
        instrument,
        fits,
        levels,
        modelled,
        made,
        notes,
        report,
        instrument_path,
        report_path,
    })
}

/// Reads every source's files and cuts them into notes: one per file whose name (or
/// source) gives its key, every note of a run otherwise, within the source's keys. A key
/// and layer already recorded by an earlier source keeps that one. Recordings left out
/// go into `notes`.
pub fn gather(
    manifest: &Manifest,
    recordings: &Path,
    notes: &mut Vec<String>,
) -> Result<Vec<Recorded>, String> {
    let range = manifest.key_range()?;
    let mut out: Vec<Recorded> = Vec::new();
    for (index, source) in manifest.sources.iter().enumerate() {
        let layers = manifest.layers_of(source);
        let own = crate::manifest::key_range(&source.keys)?;
        let files = crate::manifest::expand(recordings, &source.files, layers)?;
        if files.is_empty() {
            notes.push(format!("No files match `{}`.", source.files));
        }
        for (path, named) in files {
            let file = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            let stem = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            let layer = match (named.layer, &source.layer) {
                (Some(layer), _) => layer,
                (None, Some(name)) => layer_named(layers, name).expect("checked with the manifest"),
                (None, None) if layers.len() == 1 => 0,
                (None, None) => {
                    notes.push(format!("`{file}`: its name gives no layer; left out."));
                    continue;
                }
            };
            let audio = audio::read(&path).map_err(|e| e.to_string())?;
            let sample_rate = audio.sample_rate as f32;
            let key = named
                .key
                .or_else(|| source.key.as_deref().and_then(parse_key));
            let mono = if manifest.high_pass {
                let lowest = key.or(named.range.map(|r| r.0)).unwrap_or(range.0);
                let cutoff = HIGH_PASS_UNDER * key_freq(lowest) as f32;
                audio::high_pass(&audio.mono(), sample_rate, cutoff)
            } else {
                audio.mono()
            };
            let mut found: Vec<Recorded> = Vec::new();
            if let Some(key) = key {
                let piece = split_notes(&mono, sample_rate)
                    .into_iter()
                    .max_by_key(|r| r.len())
                    .unwrap_or(0..mono.len());
                let start = piece.start + onset(&mono[piece.clone()], sample_rate);
                let signal = mono[start..piece.end].to_vec();
                let mut f0 = key_freq(key) as f32;
                if !manifest.unpitched {
                    let slack = 2.0_f32.powf(KEY_SLACK / 12.0);
                    let heard = detect_named_key(&signal, sample_rate, f0 / slack, f0 * slack);
                    match heard {
                        Some((k, f)) if k == key => f0 = f,
                        other => {
                            let heard = other.map_or("no pitch".to_owned(), |(k, _)| key_name(k));
                            notes.push(format!(
                                "`{file}`: named {}, heard {heard}; left out.",
                                key_name(key)
                            ));
                            continue;
                        }
                    }
                }
                found.push(Recorded {
                    name: stem.clone(),
                    source: index,
                    layer,
                    key,
                    f0,
                    sample_rate,
                    signal,
                    choke: source.choke,
                });
            } else {
                let keys = named.range.unwrap_or(range);
                for cut in cut_notes(&mono, sample_rate, keys) {
                    let start = cut.range.start + onset(&mono[cut.range.clone()], sample_rate);
                    found.push(Recorded {
                        name: format!("{stem} {}", key_name(cut.key)),
                        source: index,
                        layer,
                        key: cut.key,
                        f0: cut.f0,
                        sample_rate,
                        signal: mono[start..cut.range.end].to_vec(),
                        choke: source.choke,
                    });
                }
                // A run may cut a key twice, its note and a stray piece (the tail of the
                // note before, as its pitch wanders into the room's noise): keep the longest.
                found.sort_by_key(|n| (n.key, std::cmp::Reverse(n.signal.len())));
                found.dedup_by_key(|n| n.key);
            }
            for note in found {
                let taken = out.iter().any(|o| {
                    o.layer == note.layer
                        && o.key == note.key
                        && manifest.layers_of(&manifest.sources[o.source]) == layers
                });
                let wanted = |(lo, hi): (u8, u8)| (lo..=hi).contains(&note.key);
                if wanted(range) && wanted(own) && !taken {
                    out.push(note);
                }
            }
        }
    }
    out.sort_by_key(|r| (r.key, r.source, r.layer));
    Ok(out)
}

/// Lays out the zones (MVP design §5.2, step 6): one per recorded note chosen, its keys
/// up to halfway to its neighbours', and the velocity layers over the same keys.
///
/// Roots are every [`Manifest::zone_spacing`] semitones from the lowest key recorded
/// (each layer taking its recording nearest the root, within half the spacing), or every
/// key recorded. The outermost zones reach half the spacing beyond their roots. An
/// unpitched instrument has one zone per key recorded, on that key alone, with the
/// layers of the first source recording it. Where a layer has no recording, the layers
/// either side of it reach over its velocities instead; such gaps go into `notes`.
pub fn plan(manifest: &Manifest, recorded: &[Recorded], notes: &mut Vec<String>) -> Vec<Planned> {
    let mut keys: Vec<u8> = recorded.iter().map(|r| r.key).collect();
    keys.dedup();
    let spacing = if manifest.unpitched {
        0
    } else {
        manifest.zone_spacing
    };
    let roots: Vec<u8> = if spacing == 0 {
        keys.clone()
    } else {
        let (lo, hi) = (keys[0], keys[keys.len() - 1]);
        (lo..=hi)
            .step_by(usize::from(spacing))
            .filter(|&root| keys.iter().any(|&k| k.abs_diff(root) <= spacing / 2))
            .collect()
    };
    let reach = |i: usize| -> u8 {
        if spacing > 0 {
            spacing / 2
        } else if roots.len() > 1 {
            let neighbour = if i == 0 { roots[1] } else { roots[i - 1] };
            neighbour.abs_diff(roots[i]) / 2
        } else {
            0
        }
    };
    let mut planned = Vec::new();
    for (i, &root) in roots.iter().enumerate() {
        // The root's source: a key's recordings may come from several sources, but its
        // zones share one set of layers, the first source's.
        let first = recorded
            .iter()
            .filter(|r| r.key.abs_diff(root) <= spacing / 2)
            .min_by_key(|r| (r.key.abs_diff(root), r.source))
            .map_or(0, |r| r.source);
        let layers = manifest.layers_of(&manifest.sources[first]);
        let same = |r: &Recorded| manifest.layers_of(&manifest.sources[r.source]) == layers;
        let keys = if manifest.unpitched {
            (root, root)
        } else {
            let lo = if i == 0 {
                root.saturating_sub(reach(i))
            } else {
                ((u16::from(roots[i - 1]) + u16::from(root)) / 2 + 1) as u8
            };
            let hi = if i + 1 == roots.len() {
                root.saturating_add(reach(i)).min(127)
            } else {
                ((u16::from(root) + u16::from(roots[i + 1])) / 2) as u8
            };
            (lo, hi)
        };
        let tolerance = spacing / 2;
        let chosen: Vec<(usize, usize)> = (0..layers.len())
            .filter_map(|layer| {
                recorded
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        r.layer == layer && r.key.abs_diff(root) <= tolerance && same(r)
                    })
                    .min_by_key(|(_, r)| (r.key.abs_diff(root), r.key, r.source))
                    .map(|(at, _)| (layer, at))
            })
            .collect();
        if chosen.len() < layers.len() {
            let missing: Vec<&str> = (0..layers.len())
                .filter(|l| !chosen.iter().any(|(c, _)| c == l))
                .map(|l| layers[l].name.as_str())
                .collect();
            notes.push(format!(
                "{}: no {} recording; the other layers cover its velocities.",
                key_name(root),
                missing.join(", ")
            ));
        }
        let layers_present: Vec<usize> = chosen.iter().map(|&(l, _)| l).collect();
        for ((layer, at), velocities) in chosen.iter().zip(spread(layers, &layers_present)) {
            planned.push(Planned {
                keys,
                velocities,
                layer: *layer,
                recorded: *at,
            });
        }
    }
    planned
}

/// The velocities of `present` layers (places in `layers`, in order): each its own,
/// except that where layers are missing, the softest present starts at 0, the loudest
/// present ends at 1, and two present layers with a gap between them meet in the middle
/// of it.
fn spread(layers: &[Layer], present: &[usize]) -> Vec<(f32, f32)> {
    let mut v: Vec<(f32, f32)> = present
        .iter()
        .map(|&l| {
            let [soft, loud] = layers[l].velocities;
            (soft, loud)
        })
        .collect();
    let Some(&first) = present.first() else {
        return v;
    };
    if first != 0 {
        v[0].0 = 0.0;
    }
    if present[present.len() - 1] != layers.len() - 1 {
        let last = v.len() - 1;
        v[last].1 = 1.0;
    }
    for i in 1..v.len() {
        if v[i - 1].1 < v[i].0 {
            let middle = 0.5 * (v[i - 1].1 + v[i].0);
            v[i - 1].1 = middle;
            v[i].0 = middle;
        }
    }
    v
}

/// Fits every planned zone, on as many threads as the machine has.
fn fit_all(
    manifest: &Manifest,
    recorded: &[Recorded],
    planned: &[Planned],
) -> Result<Vec<Fit>, String> {
    let done = AtomicUsize::new(0);
    parallel(planned.len(), |i| {
        let zone = &planned[i];
        let fit = fit_zone(manifest, &recorded[zone.recorded], zone);
        let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
        eprintln!(
            "  [{finished}/{}] {}",
            planned.len(),
            recorded[zone.recorded].name
        );
        fit.map_err(|e| format!("{}: {e}", recorded[zone.recorded].name))
    })
    .into_iter()
    .collect()
}

/// `work` for each index under `count`, on as many threads as the machine has, in order.
pub fn parallel<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(count.max(1));
    let mut results: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            break;
                        }
                        mine.push((i, work(i)));
                    }
                    mine
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("a fitting thread panicked"))
            .collect()
    });
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, r)| r).collect()
}

/// Sets every zone's level and the instrument's gain (MVP design §5.3, Levels). Each
/// zone's note was fitted with its loudest point at 1, which left the recordings' levels
/// to the velocity curve alone. Now:
/// - each zone plays as loud against the others of its layer as its recording does
///   against theirs ([`check::balance`]), recordings of one layer being a fair guide
///   across the keyboard; a kit's pieces, recorded apart, are each levelled on their own;
/// - each layer peaks, at the same velocity and on top of the velocity curve,
///   [`Manifest::layer_step_db`] under the next louder one, or as far under it as its
///   recordings do with `recorded_dynamics` (but never louder), by the median over the
///   keys both have;
/// - the top layer's median zone peaks at [`PEAK_DBFS`] at [`REFERENCE_VELOCITY`] (a kit
///   piece's at its source's `level_db` under that), or as near as keeps at least half the
///   top layer's zones within amp 1 ([`piece_shift`]): the amps are scaled to that at gain
///   1; a zone that would need its amp over 1 keeps it at 1 and is boosted the rest of
///   the way ([`synth_core::instrument::Sound::boost`], at most [`MAX_BOOST`]), and no
///   zone plays louder than the zone at its keys in the next louder layer at the same
///   velocity where that one still plays short (both listed in [`Levels::capped`]); the
///   headroom left over goes into the instrument's gain, so the zone that needs the most
///   plays its loudest point at 1.
///
/// The zones are then checked again, and each one's balance and each layer's step are
/// measured on what now plays.
fn set_levels(
    manifest: &Manifest,
    recorded: &[Recorded],
    fits: &mut [Fit],
) -> Result<Levels, String> {
    let curve = manifest.voice.velocity_curve;
    let peaks = |fits: &[Fit]| -> Result<Vec<f32>, String> {
        parallel(fits.len(), |i| {
            let f = &fits[i];
            let zone = zone_for(
                manifest,
                &recorded[f.planned.recorded],
                &f.planned,
                &f.fitted,
            );
            check::peak_db(&zone, manifest.voice, REFERENCE_VELOCITY)
        })
        .into_iter()
        .collect()
    };
    let before = peaks(fits)?;
    let needed: Vec<f32> = (fits.iter())
        .map(|f| check::needed(f.check.measures.gain_db, f.velocity, curve))
        .collect();
    let Plan {
        ranks,
        pieces,
        groups,
        layer_pairs,
        wanted,
    } = plan_levels(manifest, recorded, fits, &before, &needed)?;
    let top = layer_pairs.len() - 1;
    // No zone plays louder than its amp at 1 and the most boost allow, nor louder at the
    // same velocity than a zone it steps under that plays short ([`hold_under`]).
    let most = 20.0 * MAX_BOOST.log10();
    let mut gains: Vec<f32> = wanted.iter().map(|g| g.min(most)).collect();
    hold_under(&mut gains, &wanted, &before, &layer_pairs);
    let capped: Vec<Capped> = (0..fits.len())
        .filter(|&i| wanted[i] > gains[i])
        .map(|i| Capped {
            zone: i,
            ceiling_dbfs: before[i] + gains[i],
            short_db: wanted[i] - gains[i],
        })
        .collect();
    let headroom = (gains.iter().copied())
        .fold(f32::NEG_INFINITY, f32::max)
        .min(0.0);
    gains.iter_mut().for_each(|g| *g -= headroom);
    let gain = 10.0_f32.powf(headroom / 20.0);

    let shared: &[Fit] = fits;
    let rechecked = parallel(shared.len(), |i| {
        let f = &shared[i];
        let mut fitted = f.fitted.clone();
        scale_sound(&mut fitted.sound, 10.0_f32.powf(gains[i] / 20.0))?;
        let r = &recorded[f.planned.recorded];
        let check = check_fit(manifest, r, &f.planned, &f.note, &fitted, f.velocity)?;
        Ok::<_, String>((fitted, check))
    });
    for ((f, result), g) in fits.iter_mut().zip(rechecked).zip(gains) {
        let (fitted, check) = result.map_err(|e| format!("{}: {e}", f.name))?;
        (f.gain_db, f.fitted, f.check) = (g, fitted, check);
    }
    let zones: Vec<(f32, f32, usize)> = (0..fits.len())
        .map(|i| (fits[i].check.measures.gain_db, fits[i].velocity, groups[i]))
        .collect();
    for (f, b) in fits.iter_mut().zip(check::balance(&zones, curve)) {
        f.check.balance_db = b;
    }

    let after = peaks(fits)?;
    let tops: Vec<f32> = (0..fits.len())
        .filter(|&i| ranks[i] == 0)
        .map(|i| after[i] - manifest.sources[pieces[i]].level_db)
        .collect();
    let steps = (1..=top)
        .filter(|rank| !layer_pairs[*rank].is_empty())
        .map(|rank| {
            let pairs = &layer_pairs[rank];
            Step {
                layer: layer_label(fits, &ranks, rank),
                set_db: median(pairs.iter().map(|p| p.2).collect()).unwrap_or(0.0),
                played_db: median(pairs.iter().map(|&(j, i, _)| after[j] - after[i]).collect())
                    .unwrap_or(0.0),
            }
        })
        .collect();
    Ok(Levels {
        gain,
        peak_dbfs: median(tops).unwrap_or(f32::NAN) + db(gain),
        steps,
        capped,
        made_boost: None,
    })
}

/// A made instrument levelled by its made `zones` (each in its layer of `layers`), as
/// every instrument is by its own: the top layer's median zone at [`PEAK_DBFS`] at
/// [`REFERENCE_VELOCITY`]. Laid by loudness on the fitted zones' levels, a made note peaks
/// lower than a fitted one as loud (the made organ's G4 at −18.2 dBFS, past the Library's
/// −16). One scale over every zone, so they keep their steps: the instrument's gain up to
/// 1, then a boost to every zone, at most what the most boosted allows. The top layer's
/// zones by their layer, not by playing its check velocity: where layers overlap there,
/// the one under it would pull the median down, and the top layer play too loud.
fn level_made(
    manifest: &Manifest,
    zones: &mut [Zone],
    layers: &[usize],
    levels: &mut Levels,
) -> Result<(), String> {
    let top = manifest.layers.len() - 1;
    let tops: Vec<&Zone> = (zones.iter().zip(layers))
        .filter(|&(_, &layer)| layer == top)
        .map(|(z, _)| z)
        .collect();
    let peaks = parallel(tops.len(), |i| {
        check::peak_db(tops[i], manifest.voice, REFERENCE_VELOCITY)
    })
    .into_iter()
    .collect::<Result<Vec<f32>, String>>()?;
    let peak = median(peaks).ok_or("no made zone plays the top layer")?;
    let wanted = 10.0_f32.powf((PEAK_DBFS - peak) / 20.0);
    let room = (zones.iter())
        .map(|z| MAX_BOOST / z.sound.boost)
        .fold(f32::INFINITY, f32::min);
    let boost = wanted.clamp(1.0, room.max(1.0));
    if boost > 1.0 {
        for z in zones.iter_mut() {
            scale_sound(&mut z.sound, boost)?;
        }
    }
    levels.gain = (wanted / boost).min(1.0);
    levels.peak_dbfs = peak + db(levels.gain * boost);
    levels.made_boost = Some(boost);
    Ok(())
}

/// `x` in dB.
fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Plays `sound` `scale` times as loud: under amp 1 its amp is scaled, and its noise with
/// it where the noise has a level of its own; past amp 1 the whole sound is boosted
/// instead, on top of any boost it has, to the most ([`MAX_BOOST`]).
pub fn scale_sound(sound: &mut Sound, scale: f32) -> Result<(), String> {
    if scale > 1.0 {
        // Past amp 1: the whole sound is boosted, its amp and noise left as they are.
        // Within the most even where dB to gain and back rounds over it.
        sound.boost = (sound.boost * scale).min(MAX_BOOST);
    } else {
        sound.amp = envelopes::scaled(&sound.amp, scale)?;
        // Noise at its own level is not scaled by the amp, so it is scaled with it.
        if let Some(noise) = sound.noise.as_mut().filter(|n| !n.follows_amp) {
            noise.level = envelopes::scaled(&noise.level, scale)?;
        }
    }
    Ok(())
}

/// A designed piece made into a zone ([`design`]), and its peak as played, at
/// [`REFERENCE_VELOCITY`] and the instrument's gain, dBFS.
#[derive(Clone, Debug)]
pub struct DesignedPiece {
    pub zone: Zone,
    pub peak_dbfs: f32,
}

/// Makes each of the manifest's designed pieces ([`Manifest::designed`]) into a zone, its
/// sound read from its file in `dir`: its sound on its key at fixed pitch over every
/// velocity, levelled as a recorded piece's top layer is ([`set_levels`]), peaking at
/// [`PEAK_DBFS`] plus its `level_db` at [`REFERENCE_VELOCITY`] and the instrument's
/// `gain`. The velocity curve alone scales it: a kit's recorded layers step little under
/// each other where their dynamics are recorded (the Drums' 0 to 1.9 dB).
pub fn design(manifest: &Manifest, dir: &Path, gain: f32) -> Result<Vec<DesignedPiece>, String> {
    let mut pieces = Vec::new();
    for d in &manifest.designed {
        let path = dir.join(&d.sound);
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sound: Sound =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let key = parse_key(&d.key).expect("checked with the manifest");
        let mut zone = Zone {
            keys: (key, key),
            velocities: (0.0, 1.0),
            root: key,
            fixed_pitch: true,
            choke: d.choke,
            sound,
        };
        let voice = manifest.voice;
        let as_designed = check::peak_db(&zone, voice, REFERENCE_VELOCITY)?;
        let wanted_db = PEAK_DBFS + d.level_db - db(gain) - as_designed;
        scale_sound(&mut zone.sound, 10.0_f32.powf(wanted_db / 20.0))?;
        let peak_dbfs = check::peak_db(&zone, voice, REFERENCE_VELOCITY)? + db(gain);
        pieces.push(DesignedPiece { zone, peak_dbfs });
    }
    Ok(pieces)
}

/// Adds each designed piece's zone to `zones`, refusing one on a key another zone plays:
/// a recorded zone there over the same velocities would crossfade into it as a layer.
fn add_designed(
    zones: &mut Vec<Zone>,
    manifest: &Manifest,
    designed: &[DesignedPiece],
) -> Result<(), String> {
    for (d, piece) in manifest.designed.iter().zip(designed) {
        let key = piece.zone.root;
        if zones.iter().any(|z| (z.keys.0..=z.keys.1).contains(&key)) {
            return Err(format!(
                "`{}` is on {}, which another zone plays",
                d.sound, d.key
            ));
        }
        zones.push(piece.zone.clone());
    }
    Ok(())
}

/// Holds each zone's noise to its layer's (#46). Each zone's noise and tone are rendered
/// apart ([`check::noise_against_tone`]); where its noise comes closer to its tone than its
/// layer's median zone's does, over its held part or above [`check::HISS_HZ`], its noise
/// bands are lowered by the further of the two. No zone is raised. A held note's noise is
/// then capped as it starts ([`cap_onset`]). The zone keeps its overtone and noise
/// measures as fitted ([`HeldNoise::keep_fitted`]). Recordings of one layer stand alike before
/// the room and the microphone, so a zone much noisier than its layer's carries its
/// recording's noise, not its instrument's: the violin's ff E5, its noise 3 dB over its
/// tone for its first 60 ms, and the flute's ff A♭5, its hiss over 2 kHz 8 dB closer to
/// its tone than the median's.
fn hold_noise(manifest: &Manifest, recorded: &[Recorded], fits: &mut [Fit]) -> Result<(), String> {
    let measure = |fits: &[Fit]| -> Result<Vec<Option<NoiseAgainstTone>>, String> {
        parallel(fits.len(), |i| {
            let f = &fits[i];
            let r = &recorded[f.planned.recorded];
            let zone = zone_for(manifest, r, &f.planned, &f.fitted);
            let len = r.signal.len();
            check::noise_against_tone(
                &zone,
                f.root,
                f.velocity,
                r.sample_rate,
                f.fitted.held,
                len,
                held_part(f),
            )
        })
        .into_iter()
        .collect()
    };
    let fitted = measure(fits)?;
    let layers: Vec<&str> = fits.iter().map(|f| f.layer.as_str()).collect();
    let held = held_to_layers(&layers, &fitted);
    for (f, held) in fits.iter_mut().zip(&held) {
        let Some((_, _, lowered_db)) = *held else {
            continue;
        };
        let noise = f
            .fitted
            .sound
            .noise
            .as_mut()
            .expect("measured, so it has noise");
        let gain = 10.0_f32.powf(lowered_db / 20.0);
        noise.bands_mut().iter_mut().for_each(|b| b.gain *= gain);
        if let Some(looped) = f.fitted.looped {
            let r = &recorded[f.planned.recorded];
            let mut zone = zone_for(manifest, r, &f.planned, &f.fitted);
            let (rate, len) = (r.sample_rate, r.signal.len());
            cap_played(&mut zone, &looped, f.velocity, rate, f.fitted.held, len)?;
            f.fitted.sound = zone.sound;
            // The report counts the noise level's points, which the cap resampled.
            if let Some(noise) = &f.fitted.sound.noise {
                f.fitted.envelope_points[3] = noise.level.curve().points().len();
            }
        }
    }
    let played = measure(fits)?;
    for (((f, fitted), held), played) in fits.iter_mut().zip(fitted).zip(held).zip(played) {
        if let (Some(fitted), Some((layer_held_db, layer_hiss_db, lowered_db)), Some(played)) =
            (fitted, held, played)
        {
            f.noise = Some(HeldNoise {
                fitted,
                measures: f.check.measures.clone(),
                layer_held_db,
                layer_hiss_db,
                lowered_db,
                played,
            });
        }
    }
    Ok(())
}

/// The samples a zone's noise is held over ([`hold_noise`]): its loop, or its recording's
/// sustain for a note that doesn't loop.
fn held_part(f: &Fit) -> Range<usize> {
    let rate = f.note.sample_rate;
    match f.fitted.looped {
        Some(l) => (l.start * rate) as usize..(l.end * rate) as usize,
        None => {
            let sustain = f.note.sustain();
            sustain.start * f.note.hop..sustain.end * f.note.hop
        }
    }
}

/// For each zone with noise, from each zone's layer (`layers`) and noise against tone
/// (`measured`, none without noise): its layer's median noise against tone, held and above
/// [`check::HISS_HZ`], and how far to lower its noise to reach both, dB (0 or less). Hiss
/// not measured (NaN) counts in no median and lowers nothing.
fn held_to_layers(
    layers: &[&str],
    measured: &[Option<NoiseAgainstTone>],
) -> Vec<Option<(f32, f32, f32)>> {
    (measured.iter().zip(layers))
        .map(|(&m, &layer)| {
            let m = m?;
            let of_layer = || {
                (measured.iter().zip(layers))
                    .filter(move |&(_, &l)| l == layer)
                    .filter_map(|(m, _)| *m)
            };
            let held = median(of_layer().map(|o| o.held_db).collect())?;
            let measured_hiss = of_layer().map(|o| o.hiss_db).filter(|h| !h.is_nan());
            let hiss = median(measured_hiss.collect()).unwrap_or(f32::NAN);
            // NaN's min is the other value: hiss not measured lowers nothing.
            let lowered = (held - m.held_db).min(hiss - m.hiss_db).min(0.0);
            Some((held, hiss, lowered))
        })
        .collect()
}

/// Caps `zone`'s noise as it starts ([`cap_onset`]) against its tone played alone as the
/// check plays it: at `velocity`, let go after `held`, `len` samples at `sample_rate`; over
/// the start the check judges ([`check::start_ends`]), and read over at least a period of
/// its root. Read in 5 ms steps against the mean of those over its loop, a low note's tone
/// was capped short of that start: the cello's ff A2, 4–5 dB under its level until past
/// 140 ms, was capped to 100 ms and checked 19 dB noisier as it starts than over its loop.
fn cap_played(
    zone: &mut Zone,
    looped: &Loop,
    velocity: f32,
    sample_rate: f32,
    held: Option<f32>,
    len: usize,
) -> Result<(), String> {
    let mut alone = zone.clone();
    alone.sound.noise = None;
    let tone = check::render(&alone, zone.root, velocity, sample_rate, held, len)?;
    let at = |t: f32| ((t * sample_rate) as usize).min(tone.len());
    let held_from = at(looped.start);
    let part = &tone[held_from..at(looped.end)];
    let level = (part.iter().map(|x| x * x).sum::<f32>() / part.len().max(1) as f32).sqrt();
    let window = check::noise_window(zone.root, sample_rate);
    let settled = check::start_ends(&tone, sample_rate, window, level, held_from);
    let settled = settled as f32 / sample_rate;
    let step = TONE_STEP_SECONDS.max(1.0 / key_freq(zone.root) as f32);
    let tone = rms_every(&tone, sample_rate, step);
    cap_onset(&mut zone.sound, looped, &tone, settled)
}

/// A signal's level every `step` seconds, as RMS over each step: a function of time,
/// seconds, straight between the steps' middles and held past the first and last. Read at
/// a step's start instead, a fast attack read a level the step ends at.
fn rms_every(signal: &[f32], sample_rate: f32, step: f32) -> impl Fn(f32) -> f32 {
    let step = ((step * sample_rate) as usize).max(1);
    let levels: Vec<f32> = (signal.chunks(step))
        .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    move |t: f32| {
        let last = levels.len().saturating_sub(1);
        let at = (t.max(0.0) * sample_rate / step as f32 - 0.5).max(0.0);
        let i = (at as usize).min(last);
        let (a, b) = (levels.get(i), levels.get((i + 1).min(last)));
        a.zip(b)
            .map_or(0.0, |(a, b)| a + (b - a) * (at - i as f32).min(1.0))
    }
}

/// The steps a held note's tone is read in for [`cap_onset`], seconds, unless a period of
/// its root is longer ([`cap_played`]).
const TONE_STEP_SECONDS: f32 = 0.005;

/// Caps a looping sound's noise as it starts (#46): until `settled`, seconds, or its loop's
/// start if sooner, the noise's level stands no louder against the tone than over
/// [`check::NOISE_SHARE`] of the loop's moments, read every [`TONE_STEP_SECONDS`] and at
/// each of its points, then thinned as the fit thins a level: held only at its own points,
/// it rose between them ahead of a fast attack (the flute's ff B5, 7 dB closer to its tone
/// over its first 20 ms than over its loop). `tone` is the tone's level at a
/// time, seconds, as rendered: its amp alone misreads it as the note starts, its keyframes
/// scaled to their peaks rather than their power (the violin's ff B♭3 at 75 ms: amp 3.7 dB
/// under its mean over the loop, tone 7.5 dB under its level there). A bow's scratch or a
/// breath before the tone is a recording's, which a clean sound leaves out.
fn cap_onset(
    sound: &mut Sound,
    looped: &Loop,
    tone: &dyn Fn(f32) -> f32,
    settled: f32,
) -> Result<(), String> {
    let Some(noise) = sound.noise.as_mut() else {
        return Ok(());
    };
    let amp = sound.amp.curve();
    let follows_amp = noise.follows_amp;
    // What the noise's level stands against: the amp scales noise that follows it.
    let against = |t: f32| {
        if follows_amp {
            tone(t) / amp.eval(t).max(1e-9)
        } else {
            tone(t)
        }
    };
    let ms = |from: f32, to: f32| {
        (0..)
            .map(move |i| from + i as f32 * 0.001)
            .take_while(move |&t| t <= to)
    };
    let loop_ms = || ms(looped.start, looped.end);
    let settled = settled.min(looped.start);
    let level = noise.level.curve();
    let mut ratios: Vec<f32> = loop_ms()
        .map(|t| level.eval(t) / against(t).max(1e-9))
        .collect();
    ratios.sort_by(f32::total_cmp);
    let share = (ratios.len().max(1) - 1) as f32 * check::NOISE_SHARE;
    let Some(&limit) = ratios.get(share as usize) else {
        return Ok(());
    };
    let points = level.points();
    let held_from = points
        .iter()
        .position(|p| p.x >= settled)
        .unwrap_or(points.len());
    let mut times: Vec<f32> = (points[..held_from].iter().map(|p| p.x))
        .chain(
            (0..)
                .map(|i| i as f32 * TONE_STEP_SECONDS)
                .take_while(|&t| t < settled),
        )
        .collect();
    times.sort_by(f32::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let start: Vec<(f32, f32)> = (times.iter())
        .map(|&t| (t, level.eval(t).min(limit * against(t))))
        .collect();
    let kept = envelopes::thin_level(&start, LEVEL_TOLERANCE_DB, LEVEL_FLOOR, &[]);
    let mut capped: Vec<(f32, f32)> = kept.iter().map(|&i| start[i]).collect();
    // The loop's points lie past the start, so its sustain moves with the points added.
    let moved = |i: usize| i + capped.len() - held_from;
    let sustain = noise.level.sustain().map(|s| match s {
        Sustain::Point(i) => Sustain::Point(moved(i)),
        Sustain::Loop(i, j) => Sustain::Loop(moved(i), moved(j)),
    });
    capped.extend(points[held_from..].iter().map(|p| (p.x, p.y)));
    noise.level = envelopes::envelope(&capped, sustain)?;
    Ok(())
}

/// The levels [`set_levels`] sets, before any zone is held to its amp at 1.
struct Plan {
    /// Each zone's layer, by its place under the loudest of its source's.
    ranks: Vec<usize>,
    /// Each zone's piece: its source in a kit, 0 otherwise.
    pieces: Vec<usize>,
    /// Each zone's layer group, levelled on its own: its piece's rank.
    groups: Vec<usize>,
    /// For each rank, its zones with the zone each steps under, as `(louder, softer,
    /// step set)`.
    layer_pairs: Vec<Vec<(usize, usize, f32)>>,
    /// How far each zone's amp is scaled to play its level, dB (over 0: past amp 1).
    wanted: Vec<f32>,
}

/// Plans [`set_levels`]' levels from each zone's peak at amp 1 (`before`) and what it
/// [`check::needed`] to sound as recorded (`needed`).
fn plan_levels(
    manifest: &Manifest,
    recorded: &[Recorded],
    fits: &[Fit],
    before: &[f32],
    needed: &[f32],
) -> Result<Plan, String> {
    let curve = manifest.voice.velocity_curve;
    let ranks: Vec<usize> = fits
        .iter()
        .map(|f| {
            let source = &manifest.sources[recorded[f.planned.recorded].source];
            manifest.layers_of(source).len() - 1 - f.planned.layer
        })
        .collect();
    let recorded_peak = |f: &Fit| {
        let signal = &recorded[f.planned.recorded].signal;
        db(signal.iter().fold(0.0_f32, |m, s| m.max(s.abs())))
    };
    // Each zone with the zone at its keys in the nearest louder layer there, and the step
    // set between them.
    let pairs = |rank: usize| -> Vec<(usize, usize, f32)> {
        (0..fits.len())
            .filter(|&i| ranks[i] == rank)
            .filter_map(|i| {
                let j = (0..fits.len())
                    .filter(|&j| ranks[j] < rank && fits[j].planned.keys == fits[i].planned.keys)
                    .max_by_key(|&j| ranks[j])?;
                let (louder, softer) = (&fits[j], &fits[i]);
                let step = if manifest.recorded_dynamics {
                    let velocities = 20.0 * curve * (louder.velocity / softer.velocity).log10();
                    (recorded_peak(louder) - recorded_peak(softer) - velocities).max(0.0)
                } else {
                    (rank - ranks[j]) as f32 * manifest.layer_step_db
                };
                Some((j, i, step))
            })
            .collect()
    };
    let top = ranks.iter().copied().max().unwrap_or(0);
    let layer_pairs: Vec<Vec<(usize, usize, f32)>> = (0..=top).map(pairs).collect();

    // A kit's pieces were recorded apart, so each is levelled on its own, its top layer
    // peaking at its source's `level_db` from the reference (the kit's mix); a pitched
    // instrument is one piece, its layers balanced across the keyboard.
    let sources: Vec<usize> = fits
        .iter()
        .map(|f| recorded[f.planned.recorded].source)
        .collect();
    let pieces: Vec<usize> = (sources.iter())
        .map(|&s| if manifest.unpitched { s } else { 0 })
        .collect();
    let groups: Vec<usize> = (0..fits.len())
        .map(|i| pieces[i] * (top + 1) + ranks[i])
        .collect();

    // Each zone's peak at the reference velocity, gain 1, sounding as its recording does
    // against the others; then each layer's offset from its piece's top layer.
    let level: Vec<f32> = before.iter().zip(needed).map(|(p, n)| p + n).collect();
    let mut offsets = vec![0.0_f32; groups.iter().max().map_or(0, |g| g + 1)];
    for (rank, pairs) in layer_pairs.iter().enumerate().skip(1) {
        let mut wanted: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        for &(j, i, step) in pairs {
            let offset = offsets[groups[j]] + level[j] - level[i] - step;
            wanted.entry(groups[i]).or_default().push(offset);
        }
        let unpaired =
            (0..fits.len()).find(|&i| ranks[i] == rank && !wanted.contains_key(&groups[i]));
        if let Some(i) = unpaired {
            return Err(format!("{}: no louder layer to step under", fits[i].name));
        }
        for (g, w) in wanted {
            offsets[g] = median(w).unwrap_or(0.0);
        }
    }
    let mut tops: BTreeMap<usize, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
    for i in (0..fits.len()).filter(|&i| ranks[i] == 0) {
        let (levels, needs) = tops.entry(pieces[i]).or_default();
        levels.push(level[i]);
        needs.push(needed[i]);
    }
    let shifts: BTreeMap<usize, f32> = (tops.into_iter())
        .map(|(p, (levels, needs))| {
            let target = PEAK_DBFS + manifest.sources[p].level_db;
            (p, piece_shift(target, levels, needs))
        })
        .collect();
    let wanted: Vec<f32> = (0..fits.len())
        .map(|i| needed[i] + offsets[groups[i]] + shifts.get(&pieces[i]).copied().unwrap_or(0.0))
        .collect();
    Ok(Plan {
        ranks,
        pieces,
        groups,
        layer_pairs,
        wanted,
    })
}

/// Chooses each zone's carrier among its [`Candidate`]s ([`choose`]) by the level
/// [`set_levels`] wants for it, before the levels are set: they are planned with every
/// zone at its loudest candidate, as loud as it can play; a candidate then falls short of
/// its zone's level by as far as it would need its amp over 1 and its boost past the most
/// ([`MAX_BOOST`]).
fn choose_carriers(
    manifest: &Manifest,
    recorded: &[Recorded],
    fits: &mut [Fit],
) -> Result<(), String> {
    let curve = manifest.voice.velocity_curve;
    let needed =
        |f: &Fit, c: &Candidate| check::needed(c.check.measures.gain_db, f.velocity, curve);
    // Planned from the carriers before the keyframes' own level, so zones that keep theirs
    // keep their levels too.
    let loudest: Vec<(f32, f32)> = (fits.iter())
        .map(|f| {
            let c = (f.candidates.iter())
                .filter(|c| c.carrier != Carrier::Own)
                .max_by(|a, b| a.peak_db.total_cmp(&b.peak_db))
                .expect("a fit has a candidate");
            (c.peak_db, needed(f, c))
        })
        .collect();
    let (before, needs): (Vec<f32>, Vec<f32>) = loudest.into_iter().unzip();
    let wanted = plan_levels(manifest, recorded, fits, &before, &needs)?.wanted;
    for (i, f) in fits.iter_mut().enumerate() {
        // The zone's shift from sounding as recorded, the same whatever carries its amp, less
        // the most it may be boosted past amp 1 (`set_levels`): only beyond that is it short.
        let lift = wanted[i] - needs[i] - 20.0 * MAX_BOOST.log10();
        let short = |c: &Candidate| (needed(f, c) + lift).max(0.0);
        let c = &f.candidates[choose_kept(&f.candidates, short)];
        if c.fitted != f.fitted {
            (f.carrier, f.fitted, f.check) = (c.carrier, c.fitted.clone(), c.check.clone());
            let r = &recorded[f.planned.recorded];
            f.join = join_of(manifest, r, &f.planned, &f.note, &f.fitted, f.velocity)?;
        }
    }
    Ok(())
}

/// [`choose`] among `candidates`, each falling `short` of its level (dB): among those
/// before the keyframes' own level ([`Carrier::Own`], the last), if the one it picks
/// there meets every target, so that a zone that met them keeps its fit; otherwise among
/// all of them.
fn choose_kept(candidates: &[Candidate], short: impl Fn(&Candidate) -> f32) -> usize {
    let scored = |n: usize| (candidates[..n].iter()).map(|c| (&c.check, short(c), c.peak_db));
    let before = (candidates.iter())
        .take_while(|c| c.carrier != Carrier::Own)
        .count();
    let kept = choose(scored(before));
    let c = &candidates[kept];
    if c.check.misses().is_empty() && short(c) <= check::BALANCE_DB {
        kept
    } else {
        choose(scored(candidates.len()))
    }
}

/// Which of a zone's candidates to keep, by place, from each one's check, how far short
/// of its level it plays (dB) and its peak at amp 1: the one whose worst miss relative to
/// its target is least ([`Check::worst_miss`], the shortfall judged as balance), then the
/// one missing fewest targets, then the louder, then the first.
fn choose<'a>(candidates: impl Iterator<Item = (&'a Check, f32, f32)>) -> usize {
    let score = |(check, short, peak): (&Check, f32, f32)| {
        let misses = check.misses().len() + usize::from(short > check::BALANCE_DB);
        (check.worst_miss(short), misses, -peak)
    };
    candidates
        .map(score)
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            (a.0.total_cmp(&b.0))
                .then(a.1.cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        })
        .map_or(0, |(i, _)| i)
}

/// How far a piece's amps are scaled from playing as their recordings do (by what each
/// zone [`check::needed`]), dB: so its top layer's median zone peaks at `target`, from
/// the top layer's zones' peaks as recorded (`levels`, at gain 1), or as near as keeps at
/// least half of them within amp 1, from what each needs (`needs`).
fn piece_shift(target: f32, levels: Vec<f32>, needs: Vec<f32>) -> f32 {
    let wanted = target - median(levels).unwrap_or(target);
    wanted.min(-median(needs).unwrap_or(0.0))
}

/// Lowers each zone's amp `gains` (dB) so it peaks no louder at the same velocity than the
/// zone it steps under in `layer_pairs` (by rank, loudest first, as `(louder, softer,
/// step)`) where that zone plays short of what it `wanted`, from their peaks at amp 1
/// (`before`): velocity then still makes a note louder where a louder zone can't reach
/// its level. (Elsewhere the steps keep it louder by the median over the keys; holding
/// every softer zone under its louder one cost the flute 6 zones' balance and the guitar
/// 8.)
fn hold_under(
    gains: &mut [f32],
    wanted: &[f32],
    before: &[f32],
    layer_pairs: &[Vec<(usize, usize, f32)>],
) {
    for pairs in layer_pairs.iter().skip(1) {
        for &(j, i, _) in pairs {
            if gains[j] < wanted[j] {
                gains[i] = gains[i].min(before[j] + gains[j] - before[i]);
            }
        }
    }
}

/// The name of the layer `rank` places under the loudest: its zones' layer, or for a kit
/// whose pieces name theirs differently, its place.
fn layer_label(fits: &[Fit], ranks: &[usize], rank: usize) -> String {
    let mut names = (fits.iter().zip(ranks))
        .filter(|(_, r)| **r == rank)
        .map(|(f, _)| f.layer.as_str());
    let first = names.next().unwrap_or_default();
    if names.all(|n| n == first) {
        first.to_owned()
    } else {
        format!("{rank} under the loudest")
    }
}

/// The settings each fit of a zone may use: the manifest's, then more keyframes and
/// partials on a miss, up to 8 and [`MAX_PARTIALS`], then 16 keyframes. An unpitched
/// note's modes are measured once, as many as its partials, so more would find nothing:
/// it is fitted eight ways instead, its noise fitted to all the recording's, then to what
/// its partials leave; with its bands at one level, then each at its own; and with
/// [`FEWEST_NOISE_BANDS`] bands, then as many as the manifest allows. Each with partials
/// is tried as it is, then with partials that may beat ([`Settings::beats`]).
pub(crate) fn attempts(manifest: &Manifest) -> Vec<Settings> {
    let settings = |keyframes, partials, noise_past_partials, noise_band_levels| Settings {
        keyframes,
        partials,
        stretched: manifest.stretched,
        noise_bands: manifest.noise_bands,
        hold: manifest.hold,
        release: manifest.release,
        noise_past_partials,
        noise_band_levels,
        carrier: Carrier::Keyframes(0.0),
        fine_tables: false,
        noise_follows_amp: true,
        tune: manifest.tune,
        beats: false,
    };
    let (keyframes, partials) = (manifest.keyframes, manifest.partials);
    let mut out = if manifest.unpitched {
        let fewest = FEWEST_NOISE_BANDS.min(manifest.noise_bands);
        let counts: &[usize] = if fewest < manifest.noise_bands {
            &[fewest, manifest.noise_bands]
        } else {
            &[fewest]
        };
        (counts.iter())
            .flat_map(|&noise_bands| {
                [(false, false), (true, false), (false, true), (true, true)].map(|(past, own)| {
                    Settings {
                        noise_bands,
                        ..settings(keyframes, partials, past, own)
                    }
                })
            })
            .collect()
    } else {
        vec![
            settings(keyframes, partials, false, false),
            settings(
                keyframes.clamp(6, MAX_KEYFRAMES),
                (2 * partials).min(MAX_PARTIALS),
                false,
                false,
            ),
            settings(
                keyframes.clamp(8, MAX_KEYFRAMES),
                if partials == 0 { 0 } else { MAX_PARTIALS },
                false,
                false,
            ),
            settings(
                MAX_KEYFRAMES,
                if partials == 0 { 0 } else { MAX_PARTIALS },
                false,
                false,
            ),
        ]
    };
    out.dedup();
    out.into_iter()
        .flat_map(|s| {
            let beating = Settings { beats: true, ..s };
            std::iter::once(s).chain((s.partials > 0).then_some(beating))
        })
        .collect()
}

/// Measures a recorded note: at its modes for an unpitched manifest; at its harmonic
/// places for one without partials, whose keyframes play every overtone there, so a
/// stretch fitted to scattered peaks can't misplace the overtones the keyframes are
/// drawn from; otherwise at the places its fitted stretch puts them.
pub fn measure_note(manifest: &Manifest, recorded: &Recorded) -> Note {
    let sr = recorded.sample_rate;
    if manifest.unpitched {
        analyse_unpitched(&recorded.signal, sr, manifest.partials.max(1))
    } else if manifest.partials == 0 {
        analyse_harmonic(&recorded.signal, sr, recorded.f0)
    } else {
        analyse(&recorded.signal, sr, recorded.f0)
    }
}

/// How far a check falls short of its targets: its misses, then its overtones, level
/// and noise over their targets, summed.
fn shortfall(check: &Check) -> (usize, f32) {
    let m = &check.measures;
    let over = [
        m.overtones_db / check.overtones_target(),
        m.level_db / LEVEL_DB,
        m.noise_db / check.noise_target(),
    ];
    let sum = over.iter().filter(|v| !v.is_nan()).sum();
    (check.misses().len(), sum)
}
/// The carriers a zone with partials and keyframes may use ([`Carrier`]): the keyframes'
/// level at their least share, at the share a tenth of the counted frames fall under, the
/// partials' level, and, last, the keyframes at a level of their own.
const CARRIERS: [Carrier; 4] = [
    Carrier::Keyframes(0.0),
    Carrier::Keyframes(0.1),
    Carrier::Partials,
    Carrier::Own,
];

/// Measures, fits and checks one zone, fitting again with more keyframes and partials
/// while its overtones miss, each fit with partials with beats too, and keeping the
/// closest fit: by its overtones, or for an unpitched note by its [`shortfall`]. A zone
/// with partials and keyframes is then fitted with each of the other [`CARRIERS`] too
/// ([`Fit::candidates`]), and keeps the one [`choose`] prefers, none playing short of its
/// level yet: the build chooses again once it knows the levels ([`choose_carriers`]; MVP
/// design §5.3, Levels).
pub fn fit_zone(
    manifest: &Manifest,
    recorded: &Recorded,
    planned: &Planned,
) -> Result<Fit, String> {
    let note = measure_note(manifest, recorded);
    let source = &manifest.sources[recorded.source];
    let layer = &manifest.layers_of(source)[planned.layer];
    let velocity = layer.check_velocity();
    // A cymbal's modes as tones, from the recording as the note was measured: from its
    // strike.
    let tones = source
        .tones
        .filter(|_| manifest.unpitched)
        .and_then(|most| {
            let sr = recorded.sample_rate;
            let struck = &recorded.signal[strike(&recorded.signal, sr)..];
            tones::fit(struck, sr, &note, most)
        });
    let mut tried = Vec::new();
    let mut best: Option<(Fitted, Check, Settings)> = None;
    let fit_checked = |settings: &Settings| -> Result<(Fitted, Check), String> {
        let fitted = fit_sound_with(&note, recorded.key, settings, tones.as_ref())?;
        let check = check_fit(manifest, recorded, planned, &note, &fitted, velocity)?;
        let calibrated = calibrate_noise(&fitted, &check, |f| {
            check_fit(manifest, recorded, planned, &note, f, velocity)
        })?;
        Ok(calibrated.unwrap_or((fitted, check)))
    };
    let attempt = |settings: Settings,
                   best: &mut Option<(Fitted, Check, Settings)>,
                   tried: &mut Vec<Attempt>|
     -> Result<(bool, bool), String> {
        let (fitted, check) = fit_checked(&settings)?;
        let has_partials = !fitted.partials.is_empty();
        tried.push(Attempt {
            keyframes: fitted.keyframes.len(),
            partials: fitted.partials.len(),
            overtones_db: check.measures.overtones_db,
            noise_past_partials: settings.noise_past_partials,
            noise_band_levels: settings.noise_band_levels,
            noise_bands: fitted.noise_bands,
            beats: settings.beats,
            fine_tables: settings.fine_tables,
            noise_db: check.measures.noise_db,
        });
        let met = check.overtones_met() && !manifest.unpitched;
        let better = best.as_ref().is_none_or(|(_, b, _)| {
            let had = b.misses();
            if settings.beats && check.misses().iter().any(|m| !had.contains(m)) {
                // A fit with beats is kept only if it adds no miss: a beat on an overtone the
                // pitch is read from moves the pitch, as the guitar's ff Db5 came 0.1 dB
                // closer in its overtones and missed its pitch by 2.4 cents.
                false
            } else if manifest.unpitched {
                shortfall(&check) < shortfall(b)
            } else {
                check.measures.overtones_db < b.measures.overtones_db
                    || b.measures.overtones_db.is_nan()
            }
        });
        if better {
            *best = Some((fitted, check, settings));
        }
        Ok((met, has_partials))
    };
    // Whether the last fit had partials, so its try with beats may differ from it.
    let mut had_partials = false;
    // Tones fill the modes, so their noise is fitted only to what they leave, each band
    // at its own level ([`fit_sound_with`]): one attempt for each count of bands.
    let past_tones =
        |s: &Settings| tones.is_none() || (s.noise_past_partials && s.noise_band_levels);
    for settings in attempts(manifest).into_iter().filter(past_tones) {
        if settings.beats && !had_partials {
            continue;
        }
        let met;
        (met, had_partials) = attempt(settings, &mut best, &mut tried)?;
        // A fit's beats are tried even where it meets the target: its overtones may only
        // just do, and a carrier chosen for its level may then miss them.
        if met && (settings.beats || !had_partials) {
            break;
        }
    }
    // A note high enough that the octave tables drop overtones below half the sample rate,
    // whose best fit misses its overtones, is fitted again with fine tables, its best
    // settings otherwise.
    let (f0, sr) = (note.nominal_f0, note.sample_rate);
    let holds = |fine| level_in(f0, sr, fine).map_or(0, |l| top_harmonic_in(l, fine));
    let met = best.as_ref().is_some_and(|(_, c, _)| c.overtones_met());
    if !met && !manifest.unpitched && holds(true) > holds(false) {
        let settings = best.as_ref().expect("at least one attempt").2;
        let fine = Settings {
            fine_tables: true,
            ..settings
        };
        attempt(fine, &mut best, &mut tried)?;
    }
    let (fitted, check, settings) = best.expect("at least one attempt");
    let peak = |fitted: &Fitted| {
        let zone = zone_for(manifest, recorded, planned, fitted);
        check::peak_db(&zone, manifest.voice, REFERENCE_VELOCITY)
    };
    let several =
        !manifest.unpitched && !fitted.partials.is_empty() && fitted.sound.tone_gain > 0.0;
    let others = if several { &CARRIERS[1..] } else { &[] };
    // A pitched note's noise may also play at its own level.
    let ways: &[bool] = if !manifest.unpitched && fitted.sound.noise.is_some() {
        &[true, false]
    } else {
        &[true]
    };
    let tries: Vec<Settings> = (std::iter::once(settings.carrier).chain(others.iter().copied()))
        .flat_map(|carrier| {
            ways.iter().map(move |&noise_follows_amp| Settings {
                carrier,
                noise_follows_amp,
                ..settings
            })
        })
        .skip(1)
        .collect();
    let mut candidates = vec![Candidate {
        carrier: settings.carrier,
        peak_db: peak(&fitted)?,
        fitted,
        check,
    }];
    for tried in tries {
        let (fitted, check) = fit_checked(&tried)?;
        candidates.push(Candidate {
            carrier: tried.carrier,
            check,
            peak_db: peak(&fitted)?,
            fitted,
        });
    }
    let chosen = candidates[choose_kept(&candidates, |_| 0.0)].clone();
    let (_, ceiling) = resynth::ceiling(&note, recorded.signal.len());
    let join = join_of(manifest, recorded, planned, &note, &chosen.fitted, velocity)?;
    Ok(Fit {
        planned: planned.clone(),
        name: recorded.name.clone(),
        layer: layer.name.clone(),
        root: recorded.key,
        velocity,
        fitted: chosen.fitted,
        check: chosen.check,
        attempts: tried,
        join,
        ceiling,
        carrier: chosen.carrier,
        candidates,
        gain_db: 0.0,
        note,
        noise: None,
    })
}

/// The sustain loop's join of `fitted`, the sound of `recorded` (measured as `note`) laid
/// out as `planned`, at `velocity`, if it loops.
fn join_of(
    manifest: &Manifest,
    recorded: &Recorded,
    planned: &Planned,
    note: &Note,
    fitted: &Fitted,
    velocity: f32,
) -> Result<Option<Join>, String> {
    let Some(looped) = fitted.looped else {
        return Ok(None);
    };
    let zone = zone_for(manifest, recorded, planned, fitted);
    check::measure_join(note, &zone, recorded.key, velocity, &looped, JOIN_WRAPS).map(Some)
}

/// Renders `fitted`, the sound of `recorded` (measured as `note`) laid out as `planned`,
/// through the engine at `velocity`, and compares the render with the recording. A looping
/// zone is compared only up to its loop's end, where it is let go: its release is a fade
/// designed, not fitted, so the render's frames after it are left out.
fn check_fit(
    manifest: &Manifest,
    recorded: &Recorded,
    planned: &Planned,
    note: &Note,
    fitted: &Fitted,
    velocity: f32,
) -> Result<Check, String> {
    let zone = zone_for(manifest, recorded, planned, fitted);
    let rendered = check::render(
        &zone,
        recorded.key,
        velocity,
        recorded.sample_rate,
        fitted.held,
        recorded.signal.len(),
    )?;
    let mut render = note.measure_render(&rendered);
    if let Some(l) = fitted.looped {
        render.truncate((l.end * note.frame_rate()).round() as usize + 1);
    }
    let mut measures = compare(note, &render);
    // A tuned render is compared with the recording shifted as its pitch was.
    measures.pitch_cents -= fitted.tuned_cents;
    if fitted.sound.fine_tables {
        measures.fine_tables(render.nominal_f0, render.sample_rate);
    }
    Ok(Check {
        measures,
        decaying: fitted.hold != Hold::Loop || !fitted.partials.is_empty(),
        unpitched: manifest.unpitched,
        balance_db: f32::NAN,
    })
}

/// Noise renders off by less than this on the whole, dB, are left as fitted.
const NOISE_CALIBRATION_DB: f32 = 0.25;

/// `fitted`, whose noise misses its target in `check`, with its noise bands' gains moved
/// by how far the render's noise sits from the recording's on the whole (the median over
/// the octaves compared), if that brings its noise closer and its [`shortfall`] down
/// (noise moved near a drum's modes can push its overtones further off); `check_fit`
/// checks a fit. The fit's own estimate of the noise misses what the render shows by a
/// share common to every octave, as where the strike smears it.
fn calibrate_noise(
    fitted: &Fitted,
    check: &Check,
    check_fit: impl Fn(&Fitted) -> Result<Check, String>,
) -> Result<Option<(Fitted, Check)>, String> {
    let Some(noise) = fitted.sound.noise.as_ref() else {
        return Ok(None);
    };
    if !check.misses().contains(&check::Measure::Noise) {
        return Ok(None);
    }
    let bands = &check.measures.noise_bands;
    let Some(offset) = median(bands.iter().map(|&(_, a, b)| a - b).collect()) else {
        return Ok(None);
    };
    if offset.abs() < NOISE_CALIBRATION_DB {
        return Ok(None);
    }
    let mut calibrated = fitted.clone();
    let mut layer = noise.clone();
    for band in layer.bands_mut() {
        band.gain = (band.gain * 10.0_f32.powf(offset / 20.0)).min(MAX_NOISE_GAIN);
    }
    calibrated.sound.noise = Some(layer);
    let again = check_fit(&calibrated)?;
    let better =
        again.measures.noise_db < check.measures.noise_db && shortfall(&again) < shortfall(check);
    Ok(better.then_some((calibrated, again)))
}

/// The zone a fitted note makes.
fn zone_for(manifest: &Manifest, recorded: &Recorded, planned: &Planned, fitted: &Fitted) -> Zone {
    Zone {
        keys: planned.keys,
        velocities: planned.velocities,
        root: recorded.key,
        fixed_pitch: manifest.unpitched,
        choke: recorded.choke,
        sound: fitted.sound.clone(),
    }
}

#[cfg(test)]
mod tests {
    use synth_core::curve::{Curve, Interp, Point};
    use synth_core::envelope::Sustain;
    use synth_core::instrument::{FilterMode, InstrumentBaker, NoiseBand, NoiseFilter, NoiseLayer};

    use super::*;
    use crate::sound::fit_sound;
    use crate::synthetic::{SR, Sustained};

    /// A run of notes at `keys`, each 0.9 s with vibrato, let go at 0.65 s, with 0.3 s of
    /// a quiet room's noise around each; `harmonics` overtones (fewer for a softer layer)
    /// at `gain`.
    fn run(keys: &[u8], harmonics: usize, gain: f32) -> Vec<f32> {
        let notes: Vec<(u8, f32)> = keys.iter().map(|&key| (key, 1.0)).collect();
        run_with(&notes, harmonics, gain)
    }

    /// A run as [`run`], each note `(key, noise)` with its breath noise `noise` times the
    /// flute's.
    fn run_with(notes: &[(u8, f32)], harmonics: usize, gain: f32) -> Vec<f32> {
        let mut seed = 1_u32;
        let mut room = || -> Vec<f32> {
            (0..(0.3 * SR) as usize)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    1e-5 * ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5)
                })
                .collect()
        };
        let mut out = room();
        for &(key, noise) in notes {
            let mut bands = Sustained::flute().bands;
            bands.iter_mut().for_each(|b| b.gain *= noise);
            let note = Sustained {
                f0: key_freq(key) as f32,
                harmonics,
                release: 0.65,
                seconds: 0.9,
                bands,
                ..Sustained::flute()
            };
            out.extend(note.signal().iter().map(|s| gain * s));
            out.extend(room());
        }
        out
    }

    #[test]
    fn a_pitched_notes_noise_under_its_pitch_is_left_out_and_not_missed() {
        // B6, its breath at 3 kHz and as much again under 1 kHz: under three quarters of
        // its pitch (1.48 kHz), as the flute's top notes have it.
        let under = crate::noise::Band {
            filter: NoiseFilter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1000.0,
                q: 0.707,
            },
            gain: 0.004,
        };
        let flute = Sustained {
            f0: key_freq(95) as f32,
            harmonics: 5,
            bands: [Sustained::flute().bands, vec![under]].concat(),
            ..Sustained::flute()
        };
        let signal = flute.signal();
        let note = crate::analysis::analyse(&signal, SR, flute.f0);
        let settings = Settings {
            keyframes: 4,
            partials: 0,
            stretched: false,
            noise_bands: 3,
            noise_past_partials: false,
            noise_band_levels: false,
            carrier: Carrier::Keyframes(0.0),
            noise_follows_amp: true,
            hold: Hold::Auto,
            release: 0.15,
            tune: false,
            beats: false,
            fine_tables: false,
        };
        let fitted = fit_sound(&note, 95, &settings).unwrap();
        // Recorded as loud under 1 kHz as at the breath, the bands play over 20 dB less
        // there, as far as their skirts, 12 dB an octave, let them fall: measured 25.7 dB,
        // and 4.5 dB with the noise under the pitch fitted.
        let bands = fitted.sound.noise.as_ref().unwrap().bands();
        let db = |hz: f32| {
            let density = (bands.iter()).map(|b| {
                let band = crate::noise::Band {
                    filter: b.filter,
                    gain: b.gain,
                };
                band.density(hz, SR)
            });
            10.0 * density.sum::<f32>().log10()
        };
        assert!(
            db(3000.0) - db(600.0) > 20.0,
            "{} {}",
            db(3000.0),
            db(600.0)
        );
        // Checked from three quarters of its pitch up, the noise left out isn't missed:
        // measured 2.2 dB, and 5.9 dB with every octave compared.
        let mut zone = Zone::everywhere(fitted.sound.clone());
        zone.root = 95;
        let rendered = check::render(&zone, 95, 0.8, SR, fitted.held, signal.len()).unwrap();
        let measures = compare(&note, &note.measure_render(&rendered));
        assert!(measures.noise_db < 3.0, "{measures:?}");
    }

    #[test]
    fn noise_missing_by_a_share_common_to_every_octave_is_moved_by_it() {
        let signal = Sustained::flute().signal();
        let note = crate::analysis::analyse(&signal, SR, 440.0);
        let settings = Settings {
            keyframes: 4,
            partials: 16,
            stretched: false,
            noise_bands: 3,
            noise_past_partials: false,
            noise_band_levels: false,
            carrier: Carrier::Keyframes(0.0),
            noise_follows_amp: true,
            hold: Hold::Auto,
            release: 0.15,
            tune: false,
            beats: false,
            fine_tables: false,
        };
        let fitted = fit_sound(&note, 69, &settings).unwrap();
        let check_fit = |f: &Fitted| -> Result<Check, String> {
            let mut zone = Zone::everywhere(f.sound.clone());
            zone.root = 69;
            let rendered = check::render(&zone, 69, 0.8, SR, f.held, signal.len())?;
            let mut render = note.measure_render(&rendered);
            if let Some(l) = f.looped {
                render.truncate((l.end * note.frame_rate()).round() as usize + 1);
            }
            Ok(Check {
                measures: compare(&note, &render),
                decaying: false,
                unpitched: false,
                balance_db: f32::NAN,
            })
        };
        // Its bands' gains a quarter of the fit's: the noise 12 dB short in every octave.
        let mut quiet = fitted.clone();
        let mut layer = quiet.sound.noise.clone().unwrap();
        layer.bands_mut().iter_mut().for_each(|b| b.gain *= 0.25);
        quiet.sound.noise = Some(layer);
        let check = check_fit(&quiet).unwrap();
        let (moved, again) = calibrate_noise(&quiet, &check, check_fit).unwrap().unwrap();
        // Measured: the gains back within 0.14 dB of the fit's; the noise 0.4 dB off, from
        // 9.8 dB.
        let gains = |f: &Fitted| -> Vec<f32> {
            let noise = f.sound.noise.as_ref().unwrap();
            noise.bands().iter().map(|b| b.gain).collect()
        };
        for (m, f) in gains(&moved).iter().zip(gains(&fitted)) {
            assert!((20.0 * (m / f).log10()).abs() < 0.5, "{m} against {f}");
        }
        assert!(again.measures.noise_db < 1.0, "{:?}", again.measures);
        // A fit whose noise meets its target is left alone.
        assert!(
            calibrate_noise(&moved, &again, check_fit)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_zone_noisier_than_its_layers_median_is_lowered_to_it_and_none_is_raised() {
        let m = |held_db, hiss_db| {
            Some(NoiseAgainstTone {
                held_db,
                hiss_db,
                onset_db: f32::NAN,
                held_windows_db: f32::NAN,
            })
        };
        let layers = ["pp", "pp", "pp", "mf", "mf", "mf", "ff", "ff", "ff", "ff"];
        let measured = [
            m(-30.0, -21.0),
            m(-32.0, -22.0),
            m(-22.0, -20.0),
            m(-24.0, f32::NAN),
            m(-28.0, -20.0),
            m(-30.0, -24.0),
            m(-35.0, -30.0),
            m(-35.0, -14.0),
            m(-36.0, -31.0),
            None,
        ];
        assert_eq!(
            held_to_layers(&layers, &measured),
            [
                // pp's medians: −30 dB held, −21 dB above 2 kHz. Its third zone is lowered
                // by its held noise, 8 dB over; its second, quieter, isn't raised.
                Some((-30.0, -21.0, 0.0)),
                Some((-30.0, -21.0, 0.0)),
                Some((-30.0, -21.0, -8.0)),
                // mf's hiss median leaves out its first zone's, not measured; that zone is
                // lowered by its held noise alone.
                Some((-28.0, -22.0, -4.0)),
                Some((-28.0, -22.0, -2.0)),
                Some((-28.0, -22.0, 0.0)),
                // ff's, over its zones with noise: its second zone is lowered by its hiss.
                Some((-35.0, -30.0, 0.0)),
                Some((-35.0, -30.0, -16.0)),
                Some((-35.0, -30.0, 0.0)),
                None,
            ]
        );
    }

    /// Where [`noisy`]'s sounds loop.
    const LOOPED: Loop = Loop {
        start_frame: 50,
        end_frame: 100,
        start: 0.5,
        end: 1.0,
        cycles: None,
        fade_frames: 0,
        step_cents: 0.0,
    };

    /// A sound whose amp is `amp` and its noise's level `level`, both looping over
    /// [`LOOPED`]: the noise at its own level, or following the amp.
    fn noisy(amp: &[(f32, f32)], level: &[(f32, f32)], follows_amp: bool) -> Sound {
        let loop_of = |points: &[(f32, f32)]| {
            let at = |x: f32| points.iter().position(|p| p.0 == x).unwrap();
            Sustain::Loop(at(0.5), at(1.0))
        };
        let mut sound = Sound::init();
        sound.amp = envelopes::envelope(amp, Some(loop_of(amp))).unwrap();
        let filter = NoiseFilter {
            mode: FilterMode::HighPass,
            cutoff_hz: 3000.0,
            q: 0.707,
        };
        let envelope = envelopes::envelope(level, Some(loop_of(level))).unwrap();
        let mut noise = NoiseLayer::new(envelope, vec![NoiseBand::new(filter, 1.0)]).unwrap();
        noise.follows_amp = follows_amp;
        sound.noise = Some(noise);
        sound
    }

    /// [`noisy`]'s noise level capped as it starts ([`cap_onset`]) against `tone`, until
    /// `settled`, seconds.
    fn capped(
        amp: &[(f32, f32)],
        level: &[(f32, f32)],
        follows_amp: bool,
        tone: &dyn Fn(f32) -> f32,
        settled: f32,
    ) -> synth_core::envelope::Envelope {
        let mut sound = noisy(amp, level, follows_amp);
        cap_onset(&mut sound, &LOOPED, tone, settled).unwrap();
        sound.noise.unwrap().level
    }

    #[test]
    fn a_tones_level_is_read_where_it_stands_not_a_step_ahead() {
        // A 1 kHz sine rising straight from silence to 1 over 0.1 s: at 50 ms, 0.5 over √2,
        // where the 5 ms step from 50 ms on stands 5 % higher.
        let signal: Vec<f32> = (0..(0.2 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                (t / 0.1).min(1.0) * (std::f32::consts::TAU * 1000.0 * t).sin()
            })
            .collect();
        let level = rms_every(&signal, SR, TONE_STEP_SECONDS);
        let expected = 0.5 / 2.0_f32.sqrt();
        assert!(
            (level(0.05) / expected - 1.0).abs() < 0.02,
            "{}",
            level(0.05)
        );
    }

    #[test]
    fn a_held_notes_noise_is_capped_under_its_tone_as_it_starts() {
        // A note swelling to its loop, its tone at a tenth of its level at 50 ms, where its
        // noise stands at 0.3; over the loop the noise moves between 0.05 and 0.08, against
        // its tone at 1. Its tone as rendered is here its amp.
        let amp = [
            (0.0, 0.0),
            (0.05, 0.1),
            (0.2, 1.0),
            (0.5, 1.0),
            (1.0, 1.0),
            (1.3, 0.0),
        ];
        let level = [
            (0.0, 0.0),
            (0.05, 0.3),
            (0.2, 0.05),
            (0.5, 0.05),
            (0.75, 0.08),
            (1.0, 0.05),
            (1.3, 0.0),
        ];
        let by_amp = envelopes::envelope(&amp, None).unwrap();
        let by_amp = |t: f32| by_amp.curve().eval(t);
        let fitted = envelopes::envelope(&level, None).unwrap();
        let at = |e: &synth_core::envelope::Envelope, t: f32| e.curve().eval(t);
        // Its start lasts until its tone comes within 3 dB of its level over the loop, at
        // 151 ms (check::start_ends).
        let settled = 0.151;
        // At its own level, the noise at 50 ms stands against the tone there no louder than
        // over 9 in 10 of the loop's moments: within the loop's 0.05 to 0.08 times 0.1.
        let own = capped(&amp, &level, false, &by_amp, settled);
        assert!(
            (0.1 * 0.05..0.1 * 0.08).contains(&at(&own, 0.05)),
            "{own:?}"
        );
        // Following the amp, it stands against the tone over the amp, 1 throughout.
        let follows = capped(&amp, &level, true, &by_amp, settled);
        assert!((0.05..0.08).contains(&at(&follows, 0.05)), "{follows:?}");
        // From the first point past its start, the noise is as fitted: the loop's loudest
        // moment too.
        for e in [&own, &follows] {
            assert_eq!(at(e, 0.0), 0.0);
            for t in [0.2, 0.35, 0.5, 0.75, 1.0, 1.2] {
                assert_eq!(at(e, t), at(&fitted, t), "{t} s: {e:?}");
            }
        }
        // Against a tone coming in slower than its amp, as an early keyframe quieter for
        // its peak plays, the noise is held lower, and between its own points too: at
        // 100 ms the tone, there at a quarter of its amp, holds the noise under 0.08 times
        // it, where a straight line between the points capped at 50 and 200 ms stands at
        // 0.017.
        let slow = |t: f32| by_amp(t) * (t / 0.2).min(1.0).powi(2);
        let slower = capped(&amp, &level, false, &slow, settled);
        assert!(at(&slower, 0.1) <= 0.08 * slow(0.1) * 1.06, "{slower:?}");
        // A tone at its level by 20 ms: its start lasts 100 ms all the same, so a burst of
        // breath at 60 ms is held under the tone too; at 150 ms, it isn't.
        let quick = [(0.0, 0.0), (0.02, 1.0), (0.5, 1.0), (1.0, 1.0), (1.3, 0.0)];
        let burst = [
            (0.0, 0.0),
            (0.06, 0.3),
            (0.15, 0.3),
            (0.5, 0.05),
            (0.75, 0.08),
            (1.0, 0.05),
            (1.3, 0.0),
        ];
        let by_quick = envelopes::envelope(&quick, None).unwrap();
        let by_quick = |t| by_quick.curve().eval(t);
        let late = capped(&quick, &burst, false, &by_quick, check::ONSET_SECONDS);
        assert!((0.05..0.08).contains(&at(&late, 0.06)), "{late:?}");
        assert_eq!(at(&late, 0.15), 0.3, "{late:?}");
    }

    #[test]
    fn a_slow_low_notes_noise_is_capped_over_the_whole_start_the_check_judges() {
        // C2, its period 15 ms, 3 of the cap's 5 ms steps: its tone 4 dB under its loop's
        // level until 250 ms, as a bow's slow start plays, and its noise surging from
        // 120 ms, past the 100 ms a quick note's start lasts, to 4 times its level over the
        // loop. Its wave a narrow pulse: read over 5 ms, its tone is silent in two steps of
        // three, as the cello's pp C2 reads 4–7 dB apart from one 10 ms to the next.
        let amp = [
            (0.0, 0.0),
            (0.02, 0.63),
            (0.25, 0.63),
            (0.3, 1.0),
            (0.5, 1.0),
            (1.0, 1.0),
            (1.3, 0.0),
        ];
        let level = [
            (0.0, 0.0),
            (0.02, 0.03),
            (0.12, 0.03),
            (0.15, 0.2),
            (0.25, 0.05),
            (0.5, 0.05),
            (1.0, 0.05),
            (1.3, 0.0),
        ];
        let mut zone = Zone {
            keys: (36, 36),
            velocities: (0.0, 1.0),
            root: 36,
            fixed_pitch: false,
            choke: None,
            sound: noisy(&amp, &level, false),
        };
        let pulse = [
            (0.0, 0.0),
            (0.03, 1.0),
            (0.06, -1.0),
            (0.09, 0.0),
            (1.0, 0.0),
        ];
        let pulse = pulse.iter().map(|&(x, y)| Point::new(x, y)).collect();
        let pulse = Curve::new(pulse, vec![Interp::Linear; 4]).unwrap();
        *zone.sound.wave_mut(0).unwrap() = pulse.into();
        let len = (1.5 * SR) as usize;
        let onset_over_held = |zone: &Zone| {
            let held = (0.5 * SR) as usize..(1.0 * SR) as usize;
            let against = check::noise_against_tone(zone, 36, 0.9, SR, None, len, held);
            against.unwrap().unwrap().onset_over_held_db()
        };
        let fitted = onset_over_held(&zone);
        assert!(fitted > 10.0, "{fitted}");
        cap_played(&mut zone, &LOOPED, 0.9, SR, None, len).unwrap();
        let capped = onset_over_held(&zone);
        assert!(capped <= check::ONSET_NOISE_DB, "{capped}");
    }

    #[test]
    fn a_zone_noisier_than_its_layer_is_held_to_it_and_checked_there() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-noise-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        // One run over C4, D4 and E4, D4's breath 12 dB louder than the others'.
        let signal = run_with(&[(60, 1.0), (62, 4.0), (64, 1.0)], 10, 1.0);
        let file = recordings.join("test").join("Test.ff.C4E4.wav");
        audio::write_wav(&file, SR as u32, &signal).unwrap();
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [{ "name": "ff", "velocities": [0.0, 1.0], "velocity": 0.9 }],
                "zone_spacing": 2,
                "keyframes": 3
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        let at = |key: u8| built.fits.iter().find(|f| f.root == key).unwrap();
        let held = |key: u8| at(key).noise.as_ref().unwrap();
        // D4 is lowered by about its 12 dB, to its layer's median; its neighbours, as
        // noisy as each other, by little or nothing.
        let d4 = held(62);
        assert!((-15.0..-9.0).contains(&d4.lowered_db), "{d4:?}");
        assert!((d4.played.held_db - d4.layer_held_db).abs() < 1.5, "{d4:?}");
        for key in [60, 64] {
            assert!(held(key).lowered_db > -1.5, "{key}: {:?}", held(key));
        }
        // Its overtones and noise are measured as fitted, which the hold leaves alone.
        let fitted = &held(62).measures;
        let measures = &at(62).check.measures;
        assert_eq!(
            (measures.overtones_db, measures.noise_db),
            (fitted.overtones_db, fitted.noise_db)
        );
        // Its noise is checked as fitted, so every zone still meets every target; and the
        // report counts each noise level's points as capped.
        for fit in &built.fits {
            let noise = fit.fitted.sound.noise.as_ref().unwrap();
            assert_eq!(
                fit.fitted.envelope_points[3],
                noise.level.curve().points().len(),
                "{}",
                fit.name
            );
            assert_eq!(
                fit.check.misses(),
                [],
                "{}: {:?}",
                fit.name,
                fit.check.measures
            );
            assert!(fit.onset_noise_met(), "{}: {:?}", fit.name, fit.noise);
        }
        // A zone whose noise comes too close to its tone as it starts misses a target,
        // though every measure meets its own.
        let mut loud_onset = built.fits[0].clone();
        let played = &mut loud_onset.noise.as_mut().unwrap().played;
        played.onset_db = played.held_windows_db + check::ONSET_NOISE_DB + 1.0;
        assert!(loud_onset.onset_noise_db().is_some());
        assert!(!loud_onset.meets_every_target());
        let report = &built.report;
        let section = &report[report.find("## Noise held to the instrument").unwrap()..];
        let section = &section[..section.find("## Ceiling").unwrap()];
        assert!(section.contains("| ff D4 |"), "{section}");
        assert!(
            report.contains("**3 of 3 fitted zones meet every target.**"),
            "{report}"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_manifest_with_a_model_lays_a_zone_on_every_key() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-model-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        // A run from C4 to E4, its zones every other key: C♯4 and D♯4 are the model's alone.
        let signal = run(&[60, 61, 62, 63, 64], 10, 1.0);
        let file = recordings.join("test").join("Test.ff.C4E4.wav");
        audio::write_wav(&file, SR as u32, &signal).unwrap();
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [{ "name": "ff", "velocities": [0.0, 1.0], "velocity": 0.9 }],
                "zone_spacing": 2,
                "keyframes": 3,
                "model": { "groups": ["D4"] }
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        // The fitted zones cover B3 to F4; the instrument plays a zone on each of those
        // keys, each the fitted zone there.
        let fitted: Vec<_> = built.fits.iter().map(|f| f.planned.keys).collect();
        assert_eq!(fitted, [(59, 61), (62, 63), (64, 65)]);
        let zones: Vec<_> = (built.instrument.zones().iter())
            .map(|z| (z.keys, z.root))
            .collect();
        let expected: Vec<_> = (59..=65)
            .map(|k| ((k, k), [60, 60, 60, 62, 62, 64, 64][usize::from(k - 59)]))
            .collect();
        assert_eq!(zones, expected);
        // C♯4 and D♯4, which no fitted zone plays, are tested against the model, and only
        // they; and each scale is measured as played.
        let modelled = built.modelled.as_ref().unwrap();
        let unseen: Vec<u8> = (modelled.unseen.iter())
            .map(|u| modelled.notes[u.0].key)
            .collect();
        assert_eq!(unseen, [61, 63]);
        assert_eq!(modelled.played.len(), 1);
        assert!(modelled.played[0].iter().all(|e| e.median.is_finite()));
        let report = &built.report;
        assert!(report.contains("## The model"), "{report}");
        assert!(report.contains("(B3–Db4, D4–F4)"), "{report}");
        assert!(report.contains("| **All** |  | 2 |"), "{report}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_made_manifest_makes_an_even_zone_on_every_key() {
        let root = std::env::temp_dir().join(format!("synth-analysis-made-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        // Plucked strings on C4, D4 and E4, their zones every other key.
        for (name, key) in [("C4", 60), ("D4", 62), ("E4", 64)] {
            let f0 = key_freq(key) as f32;
            let signal = crate::synthetic::plucked(f0, 4e-4, 12, |k| 3.0 / (k as f32).sqrt(), 2.0);
            let file = recordings.join("test").join(format!("Test.ff.{name}.wav"));
            audio::write_wav(&file, SR as u32, &signal).unwrap();
        }
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{key}.wav" }],
                "layers": [{ "name": "ff", "velocities": [0.0, 1.0], "velocity": 0.9 }],
                "zone_spacing": 2,
                "partials": 0,
                "made": true,
                "voice": { "unison": 3, "detune_cents": 1.5 }
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        // The fitted zones cover B3 to F4; the instrument plays a made zone on each key,
        // its partials as drawn, its keyframe silent.
        let fitted: Vec<_> = built.fits.iter().map(|f| f.planned.keys).collect();
        assert_eq!(fitted, [(59, 61), (62, 63), (64, 65)]);
        let zones: Vec<_> = (built.instrument.zones().iter())
            .map(|z| (z.keys, z.root))
            .collect();
        let expected: Vec<_> = (59..=65).map(|k| ((k, k), k)).collect();
        assert_eq!(zones, expected);
        for z in built.instrument.zones() {
            assert!(z.sound.partials.is_some() && z.sound.tone_gain == 0.0);
        }
        // As played through the voice, whose unison plays the fitted zones' keyframes three
        // times, a third of a cycle apart, and the made zones' partials once, no key is a
        // step you'd hear from the next in loudness, and the made zones play as loud as the
        // fitted ones.
        let made = built.made.as_ref().unwrap();
        let [fitted, played] = &made.played;
        assert_eq!(played.len(), 7);
        let read = Manifest::read(&manifest).unwrap();
        assert_eq!(ring::evenness(&read, played)[0][4].2, 0);
        let loudness = |p: &[ring::Rung]| median(p.iter().map(|r| r.loudness_db).collect());
        let (fitted, played) = (loudness(fitted).unwrap(), loudness(played).unwrap());
        assert!((played - fitted).abs() < 1.0, "{fitted} {played}");
        assert!(built.report.contains("## Made"), "{}", built.report);
        assert_made_level(&built);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_looping_made_manifest_makes_a_held_note_on_every_key() {
        let root = std::env::temp_dir().join(format!("synth-analysis-held-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        // A run of held notes on C4, D4 and E4, its zones every other key.
        let signal = run(&[60, 62, 64], 10, 1.0);
        let file = recordings.join("test").join("Test.ff.C4E4.wav");
        audio::write_wav(&file, SR as u32, &signal).unwrap();
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [{ "name": "ff", "velocities": [0.0, 1.0], "velocity": 0.9 }],
                "zone_spacing": 2,
                "keyframes": 3,
                "partials": 0,
                "hold": "loop",
                "tune": true,
                "made": true,
                "made_noise": false
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        // A made zone on every key from B3 to F4, each a held note: keyframes looping
        // while the key is down, no partials, and no noise, which the manifest leaves out.
        let zones: Vec<_> = (built.instrument.zones().iter())
            .map(|z| (z.keys, z.root))
            .collect();
        let expected: Vec<_> = (59..=65).map(|k| ((k, k), k)).collect();
        assert_eq!(zones, expected);
        for z in built.instrument.zones() {
            let held = matches!(z.sound.amp.sustain(), Some(Sustain::Loop(..)));
            assert!(held && z.sound.partials.is_none(), "{:?}", z.keys);
            assert!(z.sound.noise.is_none(), "{:?}", z.keys);
        }
        // No key is a loudness step you'd hear from the next as played, and the report
        // says what a held note is drawn from, its held spectrum's steps beside the rest.
        let made = built.made.as_ref().unwrap();
        let read = Manifest::read(&manifest).unwrap();
        assert_eq!(ring::evenness(&read, &made.played[1])[0][4].2, 0);
        let report = &built.report;
        assert!(report.contains("each a held note made"), "{report}");
        assert!(report.contains("| Held spectrum |"), "{report}");
        assert_made_level(&built);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A made build is levelled by its made zones, as every instrument by its own: the top
    /// layer's median made zone, as played at the instrument's gain, peaks at
    /// [`PEAK_DBFS`], and its report says so. Levelled by its fitted zones, the made organ
    /// peaked 2.3 dB under.
    fn assert_made_level(built: &Built) {
        let instrument = &built.instrument;
        let layers = &built.made.as_ref().unwrap().layers;
        let peaks: Vec<f32> = (instrument.zones().iter().zip(layers))
            .filter(|&(_, &layer)| layer == 0)
            .map(|(z, _)| check::peak_db(z, instrument.voice, REFERENCE_VELOCITY).unwrap())
            .collect();
        let peak = median(peaks).unwrap() + db(instrument.gain);
        assert!((peak - PEAK_DBFS).abs() < 1.0, "{peak}");
        assert!(
            (built.levels.peak_dbfs - peak).abs() < 0.1,
            "{:?}",
            built.levels
        );
        assert!(
            built.report.contains("levelled by its made zones"),
            "{}",
            built.report
        );
    }

    #[test]
    fn made_zones_too_quiet_for_the_gain_are_all_boosted_alike_within_the_most() {
        // Two layers of Init's sound on C4–E4, the loud one 6 dB under where the
        // instrument peaks: its gain at 1 can't bring it up, so every zone is boosted by
        // the same, soft ones too, so the layers keep their step. The layers overlap where
        // the loud one is checked, so only their own layer tells its zones: counted by
        // playing 0.7, the soft ones, 10 dB under, pulled the median down.
        let manifest: Manifest = serde_json::from_str(
            r#"{
                "name": "Test",
                "sources": [],
                "layers": [
                    { "name": "pp", "velocities": [0.0, 0.8] },
                    { "name": "ff", "velocities": [0.6, 1.0], "velocity": 0.7 }
                ]
            }"#,
        )
        .unwrap();
        let zone = |key: u8, velocities: (f32, f32), db: f32| {
            let mut sound = Sound::init();
            scale_sound(&mut sound, 10.0_f32.powf(db / 20.0)).unwrap();
            Zone {
                keys: (key, key),
                velocities,
                root: key,
                fixed_pitch: false,
                choke: None,
                sound,
            }
        };
        let peak = |z: &Zone| check::peak_db(z, manifest.voice, REFERENCE_VELOCITY).unwrap();
        // The loud layer's median over the soft C4.
        let step_of = |zones: &[Zone]| -> f32 {
            let loud = (zones.iter().filter(|z| z.velocities.1 == 1.0)).map(peak);
            median(loud.collect()).unwrap() - peak(&zones[0])
        };
        let full = peak(&zone(60, (0.0, 1.0), 0.0));
        let under = 6.0;
        let loud = PEAK_DBFS - under - full;
        let mut zones: Vec<Zone> = (60..=64)
            .flat_map(|k| [zone(k, (0.0, 0.8), loud - 10.0), zone(k, (0.6, 1.0), loud)])
            .collect();
        let layers: Vec<usize> = (0..zones.len()).map(|i| i % 2).collect();
        let step = step_of(&zones);
        let mut levels = Levels {
            gain: 0.5,
            peak_dbfs: f32::NAN,
            steps: Vec::new(),
            capped: Vec::new(),
            made_boost: None,
        };
        level_made(&manifest, &mut zones, &layers, &mut levels).unwrap();
        assert_eq!(levels.gain, 1.0);
        let boost = levels.made_boost.unwrap();
        assert!((db(boost) - under).abs() < 0.2, "{boost}");
        assert!((levels.peak_dbfs - PEAK_DBFS).abs() < 0.1, "{levels:?}");
        assert!((peak(&zones[1]) - PEAK_DBFS).abs() < 0.2);
        assert!((step_of(&zones) - step).abs() < 0.1);
        // One zone already boosted near the most holds every zone's boost to what it has
        // room for: the instrument then plays short of its peak, its zones still alike.
        let mut zones: Vec<Zone> = (60..=64).map(|k| zone(k, (0.0, 1.0), -30.0)).collect();
        zones[4].sound.boost = MAX_BOOST / 2.0;
        level_made(&manifest, &mut zones, &[1; 5], &mut levels).unwrap();
        assert_eq!(levels.made_boost, Some(2.0));
        assert_eq!(zones[4].sound.boost, MAX_BOOST);
        assert!(levels.peak_dbfs < PEAK_DBFS - 1.0, "{levels:?}");
    }

    #[test]
    fn a_manifest_builds_an_instrument_and_its_report() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-build-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        // A soft run over C4, D4 and E4, and a loud one that lacks D4. The soft run is
        // 20 dB quieter, 10 dB more than its checked velocity (0.3) plays it.
        let write = |name: &str, signal: &[f32]| {
            audio::write_wav(&recordings.join("test").join(name), SR as u32, signal).unwrap();
        };
        write("Test.pp.C4E4.wav", &run(&[60, 62, 64], 4, 0.1));
        write("Test.ff.C4E4.wav", &run(&[60, 64], 10, 1.0));
        write("Other.ff.C4E4.wav", &run(&[60], 10, 1.0));
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "category": "Woodwinds",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [
                    { "name": "pp", "velocities": [0.0, 0.6], "velocity": 0.3 },
                    { "name": "ff", "velocities": [0.4, 1.0], "velocity": 0.9 }
                ],
                "zone_spacing": 2,
                "keyframes": 3
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        // The instrument is written beside the manifest, on one line (the Library embeds
        // it), and reads back as built.
        assert_eq!(built.instrument_path, library.join("test.instrument.json"));
        assert_eq!(
            built.instrument.category,
            synth_core::instrument::Category::Woodwinds
        );
        let saved = fs::read_to_string(&built.instrument_path).unwrap();
        assert_eq!(saved.lines().count(), 1);
        assert_eq!(
            synth_core::file::instrument_from_json(&saved).unwrap(),
            built.instrument
        );
        // One zone per recorded note chosen, keys halfway to the neighbours', the layers
        // overlapping where both were recorded and the soft one alone at D4.
        let places: Vec<_> = built
            .instrument
            .zones()
            .iter()
            .map(|z| (z.keys, z.velocities, z.root))
            .collect();
        assert_eq!(
            places,
            [
                ((59, 61), (0.0, 0.6), 60),
                ((59, 61), (0.4, 1.0), 60),
                ((62, 63), (0.0, 1.0), 62),
                ((64, 65), (0.0, 0.6), 64),
                ((64, 65), (0.4, 1.0), 64),
            ]
        );
        let baked = InstrumentBaker::new().bake(&built.instrument);
        assert_eq!(baked.choose(60, 0.5).unwrap().zones().len(), 2);
        assert_eq!(baked.choose(62, 0.9).unwrap().zones().len(), 1);
        // Every zone loops, joins seamlessly and meets its targets.
        for fit in &built.fits {
            assert_eq!(fit.fitted.hold, Hold::Loop, "{}", fit.name);
            assert!(fit.join.unwrap().seamless(), "{}: {:?}", fit.name, fit.join);
            assert_eq!(
                fit.check.misses(),
                [],
                "{}: {:?}",
                fit.name,
                fit.check.measures
            );
            // Its ceiling, the measured note played back directly, comes closer still.
            let ceiling = &fit.ceiling;
            assert!(
                ceiling.overtones_db < 1.0 && ceiling.level_db < 0.5 && ceiling.noise_db < 2.0,
                "{}: {ceiling:?}",
                fit.name
            );
        }
        // The soft run, 20 dB quieter, plays 6 dB under the loud one at the same velocity
        // (the default step), each layer's zones as loud as each other as recorded, and
        // the loud zones peak at −10 dBFS at velocity 0.9, the headroom in the gain.
        let levels = &built.levels;
        assert_eq!(levels.steps.len(), 1, "{levels:?}");
        let step = &levels.steps[0];
        assert_eq!((step.layer.as_str(), step.set_db), ("pp", 6.0));
        assert!((step.played_db - 6.0).abs() < 1.0, "{levels:?}");
        assert!((levels.peak_dbfs - PEAK_DBFS).abs() < 1.0, "{levels:?}");
        assert_eq!(built.instrument.gain, levels.gain);
        let gains = |layer: &str| -> Vec<f32> {
            (built.fits.iter())
                .filter(|f| f.layer == layer)
                .map(|f| f.gain_db)
                .collect()
        };
        let (soft, loud) = (gains("pp"), gains("ff"));
        let spread = |g: &[f32]| {
            g.iter().fold(f32::MIN, |a, &b| a.max(b)) - g.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        assert!(
            spread(&soft) < 0.5 && spread(&loud) < 0.5,
            "{soft:?} {loud:?}"
        );
        assert_eq!(
            loud.iter().fold(f32::MIN, |a, &b| a.max(b)),
            0.0,
            "{loud:?}"
        );
        assert!(levels.gain > 0.0 && levels.gain <= 1.0, "{levels:?}");
        // The report lists every zone and what was missing.
        let report = fs::read_to_string(library.join("reports").join("test.md")).unwrap();
        assert_eq!(report, built.report);
        for zone in ["pp C4", "ff C4", "pp D4", "pp E4", "ff E4"] {
            assert!(report.contains(&format!("| {zone} |")), "{zone}:\n{report}");
        }
        assert!(
            report.contains("**5 of 5 fitted zones meet every target.**"),
            "{report}"
        );
        assert!(report.contains("D4: no ff recording"), "{report}");
        assert!(report.contains("## Ceiling"), "{report}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_high_passed_run_cuts_into_its_notes_under_rumble_louder_than_they_are() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-rumble-{}", std::process::id()));
        let recordings = root.join("recordings");
        fs::create_dir_all(recordings.join("test")).unwrap();
        // Two quiet notes over a 6 Hz rumble 15 dB louder, as under the Iowa guitar's.
        let notes = run(&[60, 64], 6, 0.1);
        let rumbling: Vec<f32> = notes
            .iter()
            .enumerate()
            .map(|(n, s)| s + 0.4 * (std::f32::consts::TAU * 6.0 * n as f32 / SR).sin())
            .collect();
        let path = recordings.join("test").join("Test.mf.C4E4.wav");
        audio::write_wav(&path, SR as u32, &rumbling).unwrap();
        let manifest = |high_pass: bool| -> Manifest {
            serde_json::from_str(&format!(
                r#"{{
                    "name": "Test",
                    "sources": [{{ "files": "test/Test.{{layer}}.{{range}}.wav" }}],
                    "layers": [{{ "name": "mf", "velocities": [0.0, 1.0] }}],
                    "high_pass": {high_pass}
                }}"#
            ))
            .unwrap()
        };
        let cut = |high_pass: bool| -> Vec<(u8, f32)> {
            gather(&manifest(high_pass), &recordings, &mut Vec::new())
                .unwrap()
                .iter()
                .map(|r| (r.key, r.signal.len() as f32 / SR))
                .collect()
        };
        let high_passed = cut(true);
        assert_eq!(high_passed.len(), 2, "{high_passed:?}");
        for ((key, seconds), expected) in high_passed.iter().zip([60, 64]) {
            assert_eq!(*key, expected);
            assert!((0.8..1.2).contains(seconds), "{seconds} s");
        }
        // Unfiltered, the rumble hides the gaps between the notes.
        assert_ne!(cut(false).len(), 2);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_run_that_cuts_a_key_twice_keeps_its_longest_note() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-twice-{}", std::process::id()));
        let recordings = root.join("recordings");
        fs::create_dir_all(recordings.join("test")).unwrap();
        // A stray 0.3 s piece at C4, then the run's C4 and E4, 0.9 s each.
        let stray = Sustained {
            f0: key_freq(60) as f32,
            release: 0.2,
            seconds: 0.3,
            ..Sustained::flute()
        };
        let mut signal = stray.signal();
        signal.extend(run(&[60, 64], 6, 1.0));
        let path = recordings.join("test").join("Test.mf.C4E4.wav");
        audio::write_wav(&path, SR as u32, &signal).unwrap();
        let manifest: Manifest = serde_json::from_str(
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [{ "name": "mf", "velocities": [0.0, 1.0] }]
            }"#,
        )
        .unwrap();
        let notes: Vec<(u8, f32)> = gather(&manifest, &recordings, &mut Vec::new())
            .unwrap()
            .iter()
            .map(|r| (r.key, r.signal.len() as f32 / SR))
            .collect();
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert_eq!(notes[0].0, 60);
        assert!(notes[0].1 > 0.8, "{notes:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_kit_gives_each_piece_its_own_key_layers_and_choke_group() {
        let root = std::env::temp_dir().join(format!("synth-analysis-kit-{}", std::process::id()));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("kit")).unwrap();
        fs::create_dir_all(&library).unwrap();
        let write = |name: &str, gain: f32, modes: &[(f32, f32)]| {
            let signal: Vec<f32> = crate::synthetic::drum(modes, 0.6)
                .iter()
                .map(|s| gain * s)
                .collect();
            audio::write_wav(&recordings.join("kit").join(name), SR as u32, &signal).unwrap();
        };
        let kick = [(60.0, 0.4), (110.0, 0.3), (170.0, 0.2)];
        let hat = [(3500.0, 0.1), (5200.0, 0.08), (7100.0, 0.06)];
        write("Kick_v2.wav", 0.02, &kick);
        write("Kick_v7.wav", 1.0, &kick);
        write("Hat_closed_mf.wav", 0.5, &hat);
        write("Hat_closed_ff.wav", 0.9, &hat);
        write("Hat_open.wav", 0.7, &hat);
        let manifest = library.join("kit.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Kit",
                "category": "Drums",
                "unpitched": true,
                "recorded_dynamics": true,
                "partials": 4,
                "layers": [
                    { "name": "mf", "velocities": [0.0, 0.6] },
                    { "name": "ff", "velocities": [0.5, 1.0] }
                ],
                "sources": [
                    {
                        "files": "kit/Kick_{layer}.wav", "key": "C2",
                        "layers": [
                            { "name": "v2", "velocities": [0.0, 0.25] },
                            { "name": "v5", "velocities": [0.25, 0.75] },
                            { "name": "v7", "velocities": [0.75, 1.0] }
                        ]
                    },
                    {
                        "files": "kit/Hat_closed_{layer}.wav", "key": "F#2", "choke": 1,
                        "level_db": -6
                    },
                    {
                        "files": "kit/Hat_open.wav", "key": "A#2", "choke": 1,
                        "layers": [{ "name": "all", "velocities": [0.0, 1.0] }]
                    }
                ]
            }"#,
        )
        .unwrap();

        let built = build(&manifest, &recordings).unwrap();

        // One zone per key at fixed pitch, each with its source's layers (the kick's v5
        // missing, its neighbours meeting in the middle) and choke group.
        let places: Vec<_> = built
            .instrument
            .zones()
            .iter()
            .map(|z| (z.keys, z.velocities, z.root, z.fixed_pitch, z.choke))
            .collect();
        assert_eq!(
            places,
            [
                ((36, 36), (0.0, 0.5), 36, true, None),
                ((36, 36), (0.5, 1.0), 36, true, None),
                ((42, 42), (0.0, 0.6), 42, true, Some(1)),
                ((42, 42), (0.5, 1.0), 42, true, Some(1)),
                ((46, 46), (0.0, 1.0), 46, true, Some(1)),
            ]
        );
        // Each is checked at its own layer's velocity and named for it.
        let checked: Vec<_> = built
            .fits
            .iter()
            .map(|f| (f.layer.as_str(), f.velocity))
            .collect();
        assert_eq!(
            checked,
            [
                ("v2", 0.125),
                ("v7", 0.875),
                ("mf", 0.3),
                ("ff", 0.75),
                ("all", 0.5)
            ]
        );
        for zone in ["v2 C2", "v7 C2", "mf Gb2", "ff Gb2", "all Bb2"] {
            assert!(
                built.report.contains(&format!("| {zone} |")),
                "{zone}:\n{}",
                built.report
            );
        }
        assert!(
            built.report.contains("C2: no v5 recording"),
            "{}",
            built.report
        );
        // Held to the targets for unpitched notes: no pitch, no vibrato.
        assert!(built.fits.iter().all(|f| f.check.unpitched));
        assert!(
            built.report.contains(
                "| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 4 dB | ≤ 1 dB | – | – | – | ≤ 2 dB |"
            ),
            "{}",
            built.report
        );
        // Each is fitted sixteen times, its noise to all the recording's, then to what its
        // partials leave; its bands at one level, then each at its own; with 3 bands, then
        // up to 8; each without beats and with them.
        for fit in &built.fits {
            let tried: Vec<(bool, bool, bool)> = (fit.attempts.iter())
                .map(|a| (a.noise_past_partials, a.noise_band_levels, a.beats))
                .collect();
            let all = [(false, false), (true, false), (false, true), (true, true)];
            let want: Vec<_> = (all.iter())
                .flat_map(|&(past, own)| [(past, own, false), (past, own, true)])
                .collect();
            assert_eq!(tried, [&want[..], &want[..]].concat(), "{}", fit.name);
            assert!(fit.attempts[..8].iter().all(|a| a.noise_bands == 3));
        }
        // Steps as recorded, less the velocity curve's between the layers' velocities: the
        // kick's v2 is 34 dB under its v7, 16.9 dB more than 0.125 against 0.875 gives,
        // and stands for the missing v5 too; the closed hat's mf, 5.1 dB under its ff,
        // would play louder than it at the same velocity (0.3 against 0.75 gives 8 dB), so
        // it plays as loud.
        let steps: Vec<(&str, f32)> = (built.levels.steps.iter())
            .map(|s| (s.layer.as_str(), s.set_db))
            .collect();
        assert_eq!(steps.len(), 2, "{steps:?}");
        assert_eq!(steps[0], ("mf", 0.0));
        assert_eq!(steps[1].0, "v2");
        assert!((steps[1].1 - 17.1).abs() < 0.5, "{steps:?}");
        for s in &built.levels.steps {
            assert!((s.played_db - s.set_db).abs() < 1.0, "{:?}", built.levels);
        }
        // Each piece's loudest layer peaks at the reference at velocity 0.9, less its
        // level in the kit's mix: the closed hat's 6 dB under the kick's and open hat's.
        let zones = built.instrument.zones();
        let peak = |z: usize| {
            check::peak_db(&zones[z], built.instrument.voice, REFERENCE_VELOCITY).unwrap()
                + 20.0 * built.instrument.gain.log10()
        };
        let tops = [peak(1), peak(3), peak(4)];
        for (top, level) in tops.iter().zip([0.0, -6.0, 0.0]) {
            assert!((top - PEAK_DBFS - level).abs() < 1.0, "{tops:?}");
        }
        assert!(
            (built.levels.peak_dbfs - PEAK_DBFS).abs() < 1.0,
            "{:?}",
            built.levels
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_piece_peaks_at_its_target_or_as_near_as_half_its_top_zones_reach() {
        // Top zones peaking at −2, 0 and 2 dBFS as recorded, needing their amps 5, 4 and
        // 3 dB down: 10 dB down puts the median at −10 dBFS.
        assert_eq!(
            piece_shift(-10.0, vec![-2.0, 0.0, 2.0], vec![-5.0, -4.0, -3.0]),
            -10.0
        );
        // Zones too quiet at amp 1 for −10 dBFS: their amps go only as far up as keeps the
        // median zone within 1.
        assert_eq!(
            piece_shift(-10.0, vec![-30.0, -28.0, -26.0], vec![5.0, 6.0, 7.0]),
            -6.0
        );
    }

    #[test]
    fn a_zone_plays_no_louder_than_one_it_steps_under_that_plays_short() {
        // ff (0) at amp 1 peaks at −20 dBFS, held there 5 dB short of its level; pp (1),
        // whose sound peaks at −4 dBFS at amp 1, would play at −14 dBFS, over it: it is
        // held at −20. mf (2), stepping under pp, follows. A zone (4) louder than the one
        // it steps under (3), which plays its level, keeps its amp.
        let wanted = vec![5.0, -10.0, -12.0, -20.0, -14.0];
        let mut gains = vec![0.0, -10.0, -12.0, -20.0, -14.0];
        let before = [-20.0, -4.0, -4.0, -4.0, -4.0];
        let pairs = vec![vec![], vec![(0, 1, 6.0), (3, 4, 6.0)], vec![(1, 2, 6.0)]];
        hold_under(&mut gains, &wanted, &before, &pairs);
        assert_eq!(gains, [0.0, -16.0, -16.0, -20.0, -14.0]);
    }

    /// Two notes of each layer, C4 recorded `louder` times as loud as E4: with the median
    /// of the ff zones at −10 dBFS, ff C4 peaks 20·log₁₀(louder) / 2 dB over it, and pp C4,
    /// 6 dB under it at the same velocity, too.
    fn built_apart(louder: f32) -> Built {
        let root = std::env::temp_dir().join(format!(
            "synth-analysis-capped-{}-{louder}",
            std::process::id()
        ));
        let recordings = root.join("recordings");
        let library = root.join("library");
        fs::create_dir_all(recordings.join("test")).unwrap();
        fs::create_dir_all(&library).unwrap();
        let write = |name: &str, signal: &[f32]| {
            audio::write_wav(&recordings.join("test").join(name), SR as u32, signal).unwrap();
        };
        for layer in ["pp", "ff"] {
            write(&format!("Test.{layer}.C4C4.wav"), &run(&[60], 10, 1.0));
            write(
                &format!("Test.{layer}.E4E4.wav"),
                &run(&[64], 10, 1.0 / louder),
            );
        }
        let manifest = library.join("test.json");
        fs::write(
            &manifest,
            r#"{
                "name": "Test",
                "sources": [{ "files": "test/Test.{layer}.{range}.wav" }],
                "layers": [
                    { "name": "pp", "velocities": [0.0, 0.6], "velocity": 0.3 },
                    { "name": "ff", "velocities": [0.4, 1.0], "velocity": 0.9 }
                ],
                "keyframes": 3
            }"#,
        )
        .unwrap();
        let built = build(&manifest, &recordings).unwrap();
        fs::remove_dir_all(&root).unwrap();
        built
    }

    #[test]
    fn zones_too_quiet_at_full_amp_for_their_level_are_boosted_up_to_12_db() {
        // 30 dB apart: ff C4 would peak 15 dB over −10 dBFS, past full scale at amp 1.
        let built = built_apart(31.6);
        assert!(built.levels.capped.is_empty(), "{:?}", built.levels.capped);
        for f in &built.fits {
            let boost = f.fitted.sound.boost;
            assert_eq!(boost > 1.0, f.root == 60, "{} {}: {boost}", f.layer, f.root);
            assert!(f.check.balance_db.abs() <= 1.0, "{}: {:?}", f.name, f.check);
        }
    }

    #[test]
    fn zones_too_quiet_even_boosted_the_most_are_capped() {
        // 60 dB apart: ff C4 would peak 30 dB over −10 dBFS, past full scale and 12 dB more.
        let built = built_apart(1000.0);
        let capped: Vec<(&str, u8, f32, f32)> = (built.levels.capped.iter())
            .map(|c| {
                let f = &built.fits[c.zone];
                (f.layer.as_str(), f.root, c.ceiling_dbfs, c.short_db)
            })
            .collect();
        assert_eq!(capped.len(), 2, "{capped:?}");
        let (ff, pp) = (capped[1], capped[0]);
        assert_eq!((ff.0, ff.1, pp.0, pp.1), ("ff", 60, "pp", 60), "{capped:?}");
        assert!(ff.3 > 3.0 && ff.2 > 6.0, "{capped:?}");
        let boost = built.fits[capped_zone(&built, "ff")].fitted.sound.boost;
        assert!((boost - MAX_BOOST).abs() < 1e-4, "{boost}");
        // As loud as ff C4 at its peak.
        assert!((pp.2 - ff.2).abs() < 0.01 && pp.3 > 1.0, "{capped:?}");
        assert!(built.report.contains("| ff C4 |"), "{}", built.report);
        assert!(built.report.contains("Short by"), "{}", built.report);
    }

    #[test]
    fn every_row_of_the_reports_zone_table_has_a_cell_for_each_column() {
        // 10 dB apart: a louder value of its own keeps its fixture's folder apart.
        let built = built_apart(3.16);
        // Under "## Zones": the header, the rule, a row per zone and the targets.
        let rows: Vec<&str> = (built.report.lines())
            .skip_while(|l| *l != "## Zones")
            .skip(2)
            .take_while(|l| l.starts_with('|'))
            .collect();
        assert_eq!(rows.len(), built.fits.len() + 3, "{rows:?}");
        let cells = |row: &str| row.matches('|').count();
        for row in &rows {
            assert_eq!(cells(row), cells(rows[0]), "{row}");
        }
    }

    /// The place of `layer`'s capped zone.
    fn capped_zone(built: &Built, layer: &str) -> usize {
        (built.levels.capped.iter())
            .map(|c| c.zone)
            .find(|&z| built.fits[z].layer == layer)
            .unwrap()
    }

    /// A3 stretched as a piano string, overtone k dying away in 4 / √k s, with 4 partials,
    /// as one zone.
    fn string() -> (Manifest, Recorded, Planned) {
        let manifest: Manifest = serde_json::from_str(
            r#"{ "name": "Test", "sources": [{ "files": "test/Test.wav" }], "partials": 4 }"#,
        )
        .unwrap();
        let signal = crate::synthetic::plucked(220.0, 4e-4, 12, |k| 4.0 / (k as f32).sqrt(), 2.0);
        let recorded = Recorded {
            name: "Test A3".to_owned(),
            source: 0,
            layer: 0,
            key: 57,
            f0: 220.0,
            sample_rate: SR,
            signal,
            choke: None,
        };
        let planned = Planned {
            keys: (57, 57),
            velocities: (0.0, 1.0),
            layer: 0,
            recorded: 0,
        };
        (manifest, recorded, planned)
    }

    #[test]
    fn a_string_keeps_the_carrier_that_misses_least_and_plays_loudest() {
        // Its amp carrying the keyframes, the string plays 25 dB or more under the partials
        // at amp 1, and misses its noise by 2 dB (half its 4 dB target); the partials, by
        // their overtones 0.9 dB past their 3 dB target, a third of it.
        let (manifest, recorded, planned) = string();
        let fit = fit_zone(&manifest, &recorded, &planned).unwrap();
        // Each carrier, with its noise following the amp and at its own level.
        assert_eq!(fit.candidates.len(), 2 * CARRIERS.len());
        assert_eq!(fit.carrier, Carrier::Partials, "{:?}", fit.check.measures);
        let worst = fit.check.worst_miss(0.0);
        for c in &fit.candidates {
            assert!(c.check.worst_miss(0.0) >= worst, "{:?}", c.check.measures);
        }
        let zone = zone_for(&manifest, &recorded, &planned, &fit.fitted);
        let peak = check::peak_db(&zone, manifest.voice, REFERENCE_VELOCITY).unwrap();
        assert!(peak > -10.0, "{peak} dBFS, {:?}", fit.carrier);
    }

    #[test]
    fn a_fit_with_partials_is_tried_with_beats_even_where_it_meets_its_target() {
        // The string with every overtone a partial meets its overtones at once; its beats
        // are tried all the same, and nothing more.
        let (mut manifest, recorded, planned) = string();
        manifest.partials = 12;
        let fit = fit_zone(&manifest, &recorded, &planned).unwrap();
        let tried: Vec<(usize, bool)> = (fit.attempts.iter())
            .map(|a| (a.partials, a.beats))
            .collect();
        assert_eq!(tried, [(12, false), (12, true)], "{:?}", fit.attempts);
        assert!(fit.attempts[0].overtones_db <= 3.0, "{:?}", fit.attempts);
    }

    #[test]
    fn a_zone_far_short_of_its_level_takes_the_carrier_that_reaches_it() {
        // The string fitted with the keyframes at their least share, every carrier's noise
        // taken as met, and the partials' overtones missing by `overtones` dB; its level,
        // as the only zone, is to peak at −10 dBFS, which the keyframes fall over 10 dB
        // short of at amp 1, and the partials reach.
        let (manifest, recorded, planned) = string();
        let mut fit = fit_zone(&manifest, &recorded, &planned).unwrap();
        // The carriers before the keyframes' own level, each with its noise following the
        // amp.
        (fit.candidates).retain(|c| {
            c.carrier != Carrier::Own && c.fitted.sound.noise.as_ref().is_none_or(|n| n.follows_amp)
        });
        for c in &mut fit.candidates {
            c.check.measures.noise_db = 0.0;
        }
        let least = fit.candidates[0].clone();
        assert_eq!(least.carrier, Carrier::Keyframes(0.0));
        (fit.carrier, fit.fitted, fit.check) = (least.carrier, least.fitted, least.check);
        let carrier = |overtones: f32| {
            let mut fits = vec![fit.clone()];
            fits[0].candidates[2].check.measures.overtones_db = overtones;
            choose_carriers(&manifest, std::slice::from_ref(&recorded), &mut fits).unwrap();
            (fits[0].carrier, fits[0].fitted.sound.tone_gain)
        };
        let partials = fit.candidates[2].fitted.sound.tone_gain;
        // The partials' overtones 1.5 dB past their 3 dB target: the partials.
        assert_eq!(carrier(4.5), (Carrier::Partials, partials));
        // 60 dB past: the keyframes, at the share that plays louder.
        let tenth = fit.candidates[1].fitted.sound.tone_gain;
        assert_eq!(carrier(60.0), (Carrier::Keyframes(0.1), tenth));
        // Needing 15 dB more than the partials, which play 8 dB over the zone's level at
        // amp 1, the keyframes would need their amp 7 dB over 1: a boost lifts them that far
        // (#162), so they aren't short, and take the zone where the partials' overtones miss
        // by 1.5 dB.
        let mut near = fit.clone();
        let gain_db = near.candidates[2].check.measures.gain_db;
        for c in &mut near.candidates[..2] {
            c.check.measures.gain_db = gain_db + 15.0;
        }
        near.candidates[2].check.measures.overtones_db = 4.5;
        let mut fits = vec![near];
        choose_carriers(&manifest, std::slice::from_ref(&recorded), &mut fits).unwrap();
        assert_eq!(fits[0].carrier, Carrier::Keyframes(0.1));
    }

    #[test]
    fn a_zone_meeting_its_targets_keeps_its_carrier_and_one_missing_them_may_take_own_levels() {
        let (manifest, recorded, planned) = string();
        let mut candidates = fit_zone(&manifest, &recorded, &planned).unwrap().candidates;
        let own = (candidates.iter())
            .position(|c| c.carrier == Carrier::Own)
            .unwrap();
        for c in &mut candidates {
            let m = &mut c.check.measures;
            (m.overtones_db, m.level_db, m.noise_db) = (2.0, 0.5, 1.0);
        }
        // Every carrier meets its targets, its own levels closest: the zone keeps the
        // others' choice.
        candidates[own].check.measures.overtones_db = 0.5;
        let kept = &candidates[choose_kept(&candidates, |_| 0.0)];
        assert!(kept.check.misses().is_empty(), "{:?}", kept.check);
        assert_ne!(kept.carrier, Carrier::Own);
        // The others miss their overtones: its own levels, which meet them.
        for c in &mut candidates[..own] {
            c.check.measures.overtones_db = 4.0;
        }
        let chosen = &candidates[choose_kept(&candidates, |_| 0.0)];
        assert_eq!(chosen.carrier, Carrier::Own);
    }

    #[test]
    fn a_note_too_high_for_octave_tables_to_hold_its_overtones_is_fitted_with_fine_tables() {
        // G6 with 14 harmonics, each 4 dB under the last: at 44.1 kHz all 14 lie below half
        // the sample rate, and the 10 within 40 dB of the first are measured, but octave
        // tables hold 7.
        let manifest: Manifest =
            serde_json::from_str(r#"{ "name": "Test", "sources": [{ "files": "t.wav" }] }"#)
                .unwrap();
        let f0 = key_freq(91) as f32;
        let recorded = Recorded {
            name: "Test G6".to_owned(),
            source: 0,
            layer: 0,
            key: 91,
            f0,
            sample_rate: SR,
            signal: Sustained {
                f0,
                harmonics: 14,
                ..Sustained::flute()
            }
            .signal(),
            choke: None,
        };
        let planned = Planned {
            keys: (91, 91),
            velocities: (0.0, 1.0),
            layer: 0,
            recorded: 0,
        };
        let fit = fit_zone(&manifest, &recorded, &planned).unwrap();
        assert!(fit.fitted.sound.fine_tables, "{:?}", fit.attempts);
        let octaves = (fit.attempts.iter())
            .filter(|a| !a.fine_tables)
            .map(|a| a.overtones_db)
            .fold(f32::INFINITY, f32::min);
        let fine = fit.check.measures.overtones_db;
        assert!(
            fit.check.overtones_met() && octaves > fine + 3.0,
            "{octaves} {fine} dB"
        );
    }

    #[test]
    fn a_zone_takes_the_carrier_whose_worst_miss_against_its_target_is_least() {
        let check = |overtones_db| Check {
            measures: Measures {
                gain_db: 0.0,
                overtones_db,
                overtone_errors: Vec::new(),
                tables_top: 0,
                overtones_in_tables_db: overtones_db,
                level_db: 0.5,
                level_errors: Vec::new(),
                pitch_cents: 0.0,
                vibrato: (None, None),
                noise_db: 2.0,
                noise_short_db: 0.0,
                noise_bands: Vec::new(),
            },
            decaying: true,
            unpitched: false,
            balance_db: f32::NAN,
        };
        let keyframes = check(2.0);
        // Each as (keyframes short, partials' overtones): the keyframes peak at −56 dBFS at
        // amp 1, the partials at −12, reaching the zone's level.
        let choice = |short: f32, overtones: f32| {
            let partials = check(overtones);
            choose([(&keyframes, short, -56.0), (&partials, 0.0, -12.0)].into_iter())
        };
        // Keyframes 40 dB short, as B♭0's, against partials 1 dB past the 3 dB overtone
        // target: the partials.
        assert_eq!(choice(40.0, 4.0), 1);
        // 2 dB short (one balance target past it) against partials 6 dB past (two
        // overtone targets): the keyframes.
        assert_eq!(choice(2.0, 9.0), 0);
        // Relative to each target: 3 dB short (two past it) is worse than overtones 4.5 dB
        // past theirs (one and a half).
        assert_eq!(choice(3.0, 7.5), 1);
        // Both within their targets: the louder.
        assert_eq!(choice(0.5, 2.5), 1);
    }

    #[test]
    fn each_source_gives_only_its_own_keys() {
        let root =
            std::env::temp_dir().join(format!("synth-analysis-strings-{}", std::process::id()));
        fs::create_dir_all(root.join("test")).unwrap();
        // The same run played on two strings; each key is taken from the one chosen for it.
        for string in ["sulG", "sulD"] {
            let name = format!("Test.pp.{string}.C4E4.wav");
            audio::write_wav(
                &root.join("test").join(name),
                SR as u32,
                &run(&[60, 62, 64], 4, 0.5),
            )
            .unwrap();
        }
        let manifest: Manifest = serde_json::from_str(
            r#"{
                "name": "Test",
                "sources": [
                    { "files": "test/Test.{layer}.sulG.{range}.wav", "keys": ["C4", "C4"] },
                    { "files": "test/Test.{layer}.sulD.{range}.wav", "keys": ["D4", "E4"] }
                ],
                "layers": [{ "name": "pp", "velocities": [0.0, 1.0] }]
            }"#,
        )
        .unwrap();

        let recorded = gather(&manifest, &root, &mut Vec::new()).unwrap();

        let names: Vec<_> = recorded.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Test.pp.sulG.C4E4 C4",
                "Test.pp.sulD.C4E4 D4",
                "Test.pp.sulD.C4E4 E4"
            ]
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_designed_piece_plays_on_its_key_at_its_level() {
        let dir =
            std::env::temp_dir().join(format!("synth-analysis-designed-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // A sine whose amp peaks at `amp`, for half a second, boosted by `boost`.
        let sine = |amp: f32, boost: f32| {
            let flat = r#"{ "curve": { "points": [{ "x": 0.0, "y": 0.0 }, { "x": 0.5, "y": 0.0 }],
                "segs": ["Linear"] }, "sustain": null }"#;
            format!(
                r#"{{ "waves": [{{ "amps": [1.0], "phases": [0.0] }}], "tone_gain": 1.0,
                "boost": {boost}, "morph": {flat},
                "pitch": {flat}, "amp": {{ "curve": {{ "points": [{{ "x": 0.0, "y": 0.0 }},
                {{ "x": 0.002, "y": {amp} }}, {{ "x": 0.5, "y": 0.0 }}],
                "segs": ["Linear", "Linear"] }}, "sustain": null }} }}"#
            )
        };
        fs::write(dir.join("loud.json"), sine(1.0, 1.0)).unwrap();
        fs::write(dir.join("quiet.json"), sine(0.35, 1.5)).unwrap();
        let manifest: Manifest = serde_json::from_str(
            r#"{
                "name": "Kit",
                "unpitched": true,
                "sources": [{ "files": "kit/Kick.wav", "key": "C2" }],
                "designed": [
                    { "sound": "loud.json", "key": "B1", "level_db": -4, "choke": 2 },
                    { "sound": "quiet.json", "key": "C#1" }
                ]
            }"#,
        )
        .unwrap();
        let gain = 0.5;
        let pieces = design(&manifest, &dir, gain).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let (loud, quiet) = (&pieces[0].zone, &pieces[1].zone);
        assert_eq!(
            (
                loud.keys,
                loud.root,
                loud.velocities,
                loud.fixed_pitch,
                loud.choke
            ),
            ((35, 35), 35, (0.0, 1.0), true, Some(2))
        );
        assert_eq!((quiet.keys, quiet.root, quiet.choke), ((25, 25), 25, None));
        // Each peaks at its level as played, at the instrument's gain: the loud sine
        // scaled under amp 1, the quiet one boosted further past it.
        for (piece, level_db) in pieces.iter().zip([-4.0, 0.0]) {
            let played = check::peak_db(&piece.zone, manifest.voice, REFERENCE_VELOCITY).unwrap();
            let played = played + db(gain);
            assert!(
                (played - (PEAK_DBFS + level_db)).abs() < 0.1,
                "{played} dBFS"
            );
            assert!((piece.peak_dbfs - played).abs() < 1e-3);
        }
        assert_eq!(loud.sound.boost, 1.0);
        assert!(quiet.sound.boost > 1.5 && quiet.sound.boost < MAX_BOOST);
        // Each takes a key of its own: none another zone plays, recorded or designed.
        let mut zones = Vec::new();
        add_designed(&mut zones, &manifest, &pieces).unwrap();
        assert_eq!(zones, [loud.clone(), quiet.clone()]);
        let mut zones = vec![quiet.clone()];
        assert!(add_designed(&mut zones, &manifest, &pieces).is_err());
    }
}
