//! The analysis spike (T4.1, MVP design §5.6). It measures a flute and a violin A4
//! from the Iowa recordings and renders each twice: the POC engine playing an
//! instrument fitted from the measurements, and the measured overtones played back
//! directly with noise bands (the ceiling). It compares both renders with the
//! recording, and works out the keyframe count, zone spacing and noise bands the MVP
//! needs.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use synth_analysis::analysis::{Note, analyse, detect_key, key_name, split_notes};
use synth_analysis::audio::{self, write_wav};
use synth_analysis::fit::{self, PocFit, fit_poc, keyframe_error, pick_keyframes};
use synth_analysis::measure::{
    Measures, compare, mean, mean_spectrum_db, pitch_summary, spectrum_difference_db,
};
use synth_analysis::noise::{BandFit, fit_bands};
use synth_analysis::pitch::{self, MIN_VIBRATO_CENTS};
use synth_analysis::resynth;
use synth_core::engine::key_freq;
use synth_core::instrument::FilterMode;

pub struct Options {
    pub recordings: PathBuf,
    pub out: PathBuf,
}

/// The note every study centres on.
const A4: u8 = 69;
/// Keyframe counts whose error is reported.
const KEYFRAME_COUNTS: [usize; 6] = [1, 2, 3, 4, 6, 8];
/// Keyframes in the fitted POC instrument: as many as the POC allows.
const POC_KEYFRAMES: usize = synth_core::instrument::MAX_KEYFRAMES;
/// Noise band counts whose fit is reported; the ceiling uses the last.
const NOISE_BAND_COUNTS: [usize; 3] = [1, 2, 3];
/// Distances between notes, in semitones, for the zone spacing.
const ZONE_DISTANCES: [u8; 4] = [1, 2, 3, 4];
/// Each set of WAV files is raised by one gain so its loudest peak reaches −3 dBFS.
const LISTENING_PEAK: f32 = 0.708;

/// The design's first-guess targets for sustained notes (§5.3).
const OVERTONES_DB: f32 = 3.0;
const LEVEL_DB: f32 = 2.0;
const PITCH_CENTS: f32 = 3.0;
const VIBRATO_RATE: f32 = 0.10;
const VIBRATO_DEPTH: f32 = 0.20;
const NOISE_DB: f32 = 3.0;

/// One instrument's recorded notes, by key.
struct Recorded {
    name: &'static str,
    slug: &'static str,
    source: String,
    sample_rate: f32,
    notes: Vec<(u8, Vec<f32>)>,
}

impl Recorded {
    fn a4(&self) -> Result<&[f32], String> {
        self.notes
            .iter()
            .find(|(k, _)| *k == A4)
            .map(|(_, s)| s.as_slice())
            .ok_or_else(|| format!("no A4 in the {} recordings", self.name))
    }
}

/// What the spike found for one instrument.
struct Study {
    recorded: Recorded,
    note: Note,
    length: f32,
    poc: PocFit,
    poc_measures: Measures,
    ceiling_measures: Measures,
    noise_fits: Vec<BandFit>,
    keyframe_errors: Vec<f32>,
    /// Per distance: mean and largest difference, and how many pairs.
    zones: Vec<(f32, f32, usize)>,
}

pub fn run(options: &Options) -> Result<(), String> {
    fs::create_dir_all(&options.out).map_err(|e| format!("{}: {e}", options.out.display()))?;
    let studies = [
        study(flute(&options.recordings)?, &options.out)?,
        study(violin(&options.recordings)?, &options.out)?,
    ];
    let report = report(&studies);
    let path = options.out.join("report.md");
    fs::write(&path, &report).map_err(|e| format!("{}: {e}", path.display()))?;
    print!("{report}");
    eprintln!("Wrote {} and the WAV files beside it.", path.display());
    Ok(())
}

fn read_mono(path: &Path) -> Result<(f32, Vec<f32>), String> {
    let audio = audio::read(path).map_err(|e| e.to_string())?;
    Ok((audio.sample_rate as f32, audio.mono()))
}

/// The Iowa flute's B3–B4 run with vibrato at mf, cut into its notes.
fn flute(recordings: &Path) -> Result<Recorded, String> {
    let file = "Flute.vib.mf.B3B4.aiff";
    let (sample_rate, run) = read_mono(&recordings.join("iowa").join(file))?;
    let mut notes: Vec<(u8, Vec<f32>)> = Vec::new();
    for range in split_notes(&run, sample_rate) {
        let Some((key, _)) = detect_key(&run[range.clone()], sample_rate) else {
            continue;
        };
        // The run covers B3 to B4; anything else is a breath or a squeak.
        if (59..=71).contains(&key) && !notes.iter().any(|(k, _)| *k == key) {
            notes.push((key, run[range].to_vec()));
        }
    }
    Ok(Recorded {
        name: "Flute",
        slug: "flute",
        source: format!("Iowa `{file}`: a B3–B4 run, with vibrato, mf; A4 cut from it"),
        sample_rate,
        notes,
    })
}

/// The Iowa violin's 2012 single notes on the D string at ff, G4 to C5.
fn violin(recordings: &Path) -> Result<Recorded, String> {
    let mut sample_rate = 0.0;
    let mut notes = Vec::new();
    for (name, key) in [
        ("G4", 67),
        ("Ab4", 68),
        ("A4", 69),
        ("Bb4", 70),
        ("B4", 71),
        ("C5", 72),
    ] {
        let file = format!("Violin.arco.ff.sulD.{name}.stereo.aif");
        let (rate, signal) = read_mono(&recordings.join("iowa").join(&file))?;
        sample_rate = rate;
        let range = split_notes(&signal, rate)
            .into_iter()
            .max_by_key(|r| r.len())
            .ok_or_else(|| format!("{file}: no note found"))?;
        let detected = detect_key(&signal[range.clone()], rate).map(|(k, _)| k);
        if detected != Some(key) {
            return Err(format!("{file}: expected {name}, heard {detected:?}"));
        }
        notes.push((key, signal[range].to_vec()));
    }
    Ok(Recorded {
        name: "Violin",
        slug: "violin",
        source: "Iowa `Violin.arco.ff.sulD.A4.stereo.aif`: bowed on the D string, ff \
                 (mixed to mono)"
            .to_owned(),
        sample_rate,
        notes,
    })
}

fn study(recorded: Recorded, out: &Path) -> Result<Study, String> {
    eprintln!("Analysing the {} A4...", recorded.name.to_lowercase());
    let fs = recorded.sample_rate;
    let signal = recorded.a4()?.to_vec();
    let note = analyse(&signal, fs, key_freq(A4) as f32);
    let profile = note.noise_profile(0.0);
    let freqs = &note.noise_freqs;
    let modes = [
        FilterMode::LowPass,
        FilterMode::BandPass,
        FilterMode::HighPass,
    ];
    let noise_fits: Vec<BandFit> = NOISE_BAND_COUNTS
        .iter()
        .map(|&n| fit_bands(freqs, &profile.mean, fs, n, &modes))
        .collect();

    let active = note.active();
    let keyframe_errors = KEYFRAME_COUNTS
        .iter()
        .map(|&n| keyframe_error(&note, &active, &pick_keyframes(&note, &active, n)))
        .collect();

    eprintln!("  rendering through the POC engine...");
    let mut poc = fit_poc(&note, A4, POC_KEYFRAMES, noise_fits[0].bands[0], &profile)?;
    poc.instrument.name = format!("{} A4 (analysed)", recorded.name);
    let poc_render = fit::render(&poc.instrument, A4, fs, signal.len());
    let poc_measures = compare(&note, &analyse(&poc_render, fs, note.nominal_f0));

    eprintln!("  resynthesising the ceiling...");
    let (ceiling, _) = resynth::ceiling(&note, signal.len());
    let ceiling_measures = compare(&note, &analyse(&ceiling, fs, note.nominal_f0));

    // Each render at the recording's level, as its measures compare it.
    let matched = |render: &[f32], gain_db: f32| -> Vec<f32> {
        let gain = 10.0_f32.powf(gain_db / 20.0);
        render.iter().map(|s| s * gain).collect()
    };
    let poc_matched = matched(&poc_render, poc_measures.gain_db);
    let ceiling_matched = matched(&ceiling, ceiling_measures.gain_db);
    let set = [
        ("1-recording", &signal),
        ("2-poc-engine", &poc_matched),
        ("3-ceiling", &ceiling_matched),
    ];
    // One gain for the whole set, so the files stay level-matched for comparing.
    let peak = set
        .iter()
        .flat_map(|(_, s)| s.iter())
        .fold(0.0_f32, |m, v| m.max(v.abs()));
    let listening = LISTENING_PEAK / peak.max(1e-9);
    let stem = format!("{}-a4", recorded.slug);
    for (suffix, samples) in set {
        let path = out.join(format!("{stem}-{suffix}.wav"));
        let raised: Vec<f32> = samples.iter().map(|s| s * listening).collect();
        write_wav(&path, fs as u32, &raised).map_err(|e| e.to_string())?;
    }
    let preset = out.join(format!("{stem}-poc-engine.json"));
    let json = synth_core::file::instrument_to_json(&poc.instrument);
    fs::write(&preset, json).map_err(|e| format!("{}: {e}", preset.display()))?;

    eprintln!("  comparing neighbouring notes...");
    let zones = zone_spacing(&recorded);
    Ok(Study {
        length: signal.len() as f32 / fs,
        recorded,
        note,
        poc,
        poc_measures,
        ceiling_measures,
        noise_fits,
        keyframe_errors,
        zones,
    })
}

/// How far each note's spectrum is from its neighbours', per distance in semitones: a
/// zone measured at one key, played at another, sounds with the first key's spectrum.
fn zone_spacing(recorded: &Recorded) -> Vec<(f32, f32, usize)> {
    let spectra: Vec<(u8, Vec<f32>)> = recorded
        .notes
        .iter()
        .map(|(key, signal)| {
            let note = analyse(signal, recorded.sample_rate, key_freq(*key) as f32);
            (*key, mean_spectrum_db(&note))
        })
        .collect();
    ZONE_DISTANCES
        .iter()
        .map(|&d| {
            let diffs: Vec<f32> = spectra
                .iter()
                .flat_map(|(ka, sa)| {
                    spectra
                        .iter()
                        .filter(move |(kb, _)| ka.abs_diff(*kb) == d)
                        .map(move |(_, sb)| spectrum_difference_db(sa, sb))
                })
                .collect();
            let max = diffs.iter().copied().fold(f32::NAN, f32::max);
            (mean(diffs.iter().copied()), max, diffs.len())
        })
        .collect()
}

fn report(studies: &[Study]) -> String {
    let mut r = String::new();
    let w = &mut r;
    line(w, "# Analysis spike (T4.1): measurements");
    line(w, "");
    line(
        w,
        "Generated by `cargo run --release -p synth-analysis --bin synth-analyze -- spike`, \
         from the recordings `tools/fetch-recordings.sh` downloads.",
    );
    line(w, "");

    line(w, "## The notes");
    line(w, "");
    line(w, "| Note | Recording | Length | Pitch | Vibrato |");
    line(w, "|---|---|---|---|---|");
    for s in studies {
        let summary = pitch_summary(&s.note);
        let vibrato = match summary.and_then(|p| p.wobble) {
            Some(v) if v.is_vibrato() => {
                format!("{:.2} Hz, ±{:.1} cents", v.rate_hz, v.depth_cents)
            }
            Some(v) => format!(
                "none: a ±{:.1}-cent wobble near {:.1} Hz, under the ±{MIN_VIBRATO_CENTS}-cent \
                 threshold",
                v.depth_cents, v.rate_hz
            ),
            None => "none".to_owned(),
        };
        let f0 = s.note.nominal_f0;
        line(
            w,
            &format!(
                "| {} A4 | {} | {:.2} s | {f0:.2} Hz ({:+.1} cents from 440 Hz) | {vibrato} |",
                s.recorded.name,
                s.recorded.source,
                s.length,
                pitch::cents(f0, 440.0)
            ),
        );
    }
    line(w, "");

    line(w, "## Renders against the recordings (MVP design §5.3)");
    line(w, "");
    line(
        w,
        "Each render's level is matched to the recording's first. The POC engine plays an \
         instrument fitted from the measurements: 8 drawn keyframes, the measured amp and \
         pitch envelopes, and one noise band. The ceiling plays the measured overtones \
         directly, with three noise bands. ✓ meets the design's first-guess target, ✗ \
         misses it.",
    );
    line(w, "");
    line(
        w,
        "| Note | Render | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise bands |",
    );
    line(w, "|---|---|---|---|---|---|---|---|");
    for s in studies {
        for (render, m) in [
            ("POC engine", &s.poc_measures),
            ("Ceiling", &s.ceiling_measures),
        ] {
            line(
                w,
                &format!(
                    "| {} A4 | {render} | {} | {} | {} | {} | {} | {} |",
                    s.recorded.name,
                    mark(m.overtones_db, OVERTONES_DB, |v| format!("{v:.1} dB")),
                    mark(m.level_db, LEVEL_DB, |v| format!("{v:.1} dB")),
                    mark(m.pitch_cents.abs(), PITCH_CENTS, |_| format!(
                        "{:+.1} cents",
                        m.pitch_cents
                    )),
                    m.vibrato_rate_error().map_or_else(
                        || vibrato_missing(m),
                        |e| mark(e, VIBRATO_RATE, |v| format!("{:.0} %", 100.0 * v))
                    ),
                    m.vibrato_depth_error().map_or_else(
                        || vibrato_missing(m),
                        |e| mark(e, VIBRATO_DEPTH, |v| format!("{:.0} %", 100.0 * v))
                    ),
                    mark(m.noise_db, NOISE_DB, |v| format!("{v:.1} dB")),
                ),
            );
        }
    }
    line(
        w,
        &format!(
            "| First-guess target | | ≤ {OVERTONES_DB} dB | ≤ {LEVEL_DB} dB | ≤ {PITCH_CENTS} \
             cents | ≤ {:.0} % | ≤ {:.0} % | ≤ {NOISE_DB} dB |",
            100.0 * VIBRATO_RATE,
            100.0 * VIBRATO_DEPTH
        ),
    );
    line(w, "");

    line(w, "### Noise per octave band");
    line(w, "");
    line(
        w,
        "The recording's noise between the overtones (dB per Hz), and each render's \
         difference from it, over the bands within 30 dB of the loudest.",
    );
    line(w, "");
    line(w, "| Note | Band | Recording | POC engine | Ceiling |");
    line(w, "|---|---|---|---|---|");
    for s in studies {
        for (&(lo, rec, poc), &(_, _, ceiling)) in s
            .poc_measures
            .noise_bands
            .iter()
            .zip(&s.ceiling_measures.noise_bands)
        {
            line(
                w,
                &format!(
                    "| {} A4 | {}–{} Hz | {rec:.1} | {:+.1} | {:+.1} |",
                    s.recorded.name,
                    lo,
                    2.0 * lo,
                    poc - rec,
                    ceiling - rec
                ),
            );
        }
    }
    line(w, "");

    line(w, "## Spectral keyframes needed");
    line(
        w,
        "\nThe overtone error of following each note with N spectral keyframes morphed in \
         time, with its level fitted frame by frame (the overtone measure, shape only).\n",
    );
    let names: Vec<String> = studies
        .iter()
        .map(|s| format!("{} A4", s.recorded.name))
        .collect();
    line(w, &format!("| Keyframes | {} |", names.join(" | ")));
    line(w, &format!("|---|{}", "---|".repeat(studies.len())));
    for (i, n) in KEYFRAME_COUNTS.iter().enumerate() {
        let cells: Vec<String> = studies
            .iter()
            .map(|s| format!("{:.2} dB", s.keyframe_errors[i]))
            .collect();
        line(w, &format!("| {n} | {} |", cells.join(" | ")));
    }
    line(w, "");

    line(w, "## Zone spacing");
    line(
        w,
        "\nHow far the spectrum of one recorded note is from another's, by how many \
         semitones apart they are: the overtone error of playing a zone that far from the \
         key it was measured at. Mean (largest) over every pair of notes that far apart.\n",
    );
    line(
        w,
        &format!(
            "| Semitones apart | {} |",
            studies
                .iter()
                .map(|s| format!("{} ({})", s.recorded.name, notes_range(&s.recorded)))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    );
    line(w, &format!("|---|{}", "---|".repeat(studies.len())));
    for (i, d) in ZONE_DISTANCES.iter().enumerate() {
        let cells: Vec<String> = studies
            .iter()
            .map(|s| {
                let (avg, max, pairs) = s.zones[i];
                if pairs == 0 {
                    "–".to_owned()
                } else {
                    format!("{avg:.1} dB ({max:.1}), {pairs} pairs")
                }
            })
            .collect();
        line(w, &format!("| {d} | {} |", cells.join(" | ")));
    }
    line(w, "");

    line(w, "## Noise bands needed");
    line(
        w,
        "\nRMS error in dB of filter bands fitted to each note's noise spectrum (low-, \
         band- or high-pass each), over the points within 40 dB of the loudest.\n",
    );
    line(w, &format!("| Bands | {} |", names.join(" | ")));
    line(w, &format!("|---|{}", "---|".repeat(studies.len())));
    for (i, n) in NOISE_BAND_COUNTS.iter().enumerate() {
        let cells: Vec<String> = studies
            .iter()
            .map(|s| {
                let fit = &s.noise_fits[i];
                let bands: Vec<String> = fit
                    .bands
                    .iter()
                    .map(|b| {
                        format!(
                            "{:?} {:.0} Hz Q {:.1}",
                            b.filter.mode, b.filter.cutoff_hz, b.filter.q
                        )
                    })
                    .collect();
                format!("{:.1} dB: {}", fit.error_db, bands.join(", "))
            })
            .collect();
        line(w, &format!("| {n} | {} |", cells.join(" | ")));
    }
    line(w, "");

    line(w, "## The fitted POC instruments");
    line(w, "");
    line(
        w,
        "| Note | Keyframes from | Points per drawn keyframe | Drawn keyframes' overtone \
         error | Envelope points (amp, pitch, morph, noise) |",
    );
    line(w, "|---|---|---|---|---|");
    for s in studies {
        let times: Vec<String> = s
            .poc
            .keyframes
            .iter()
            .map(|&j| format!("{:.2}", j as f32 / s.note.frame_rate()))
            .collect();
        let points: Vec<String> = s.poc.wave_points.iter().map(usize::to_string).collect();
        let [amp, pitch, morph, noise] = s.poc.envelope_points;
        line(
            w,
            &format!(
                "| {} A4 | {} s | {} | {:.2} dB at most | {amp}, {pitch}, {morph}, {noise} |",
                s.recorded.name,
                times.join(", "),
                points.join(", "),
                s.poc.wave_error_db
            ),
        );
    }
    r
}

fn line(report: &mut String, text: &str) {
    writeln!(report, "{text}").expect("writing to a String");
}

/// `value` formatted, marked against `target` (lower is better).
fn mark(value: f32, target: f32, format: impl Fn(f32) -> String) -> String {
    if value.is_nan() {
        return "–".to_owned();
    }
    let sign = if value <= target { "✓" } else { "✗" };
    format!("{} {sign}", format(value))
}

/// The vibrato cell when one side has none.
fn vibrato_missing(m: &Measures) -> String {
    match m.vibrato {
        (None, None) => "no vibrato".to_owned(),
        (Some(_), None) => "missing ✗".to_owned(),
        (None, Some(_)) => "added ✗".to_owned(),
        (Some(_), Some(_)) => unreachable!("both have vibrato"),
    }
}

/// The recorded keys, such as "B3–B4, 13 notes".
fn notes_range(recorded: &Recorded) -> String {
    let keys = recorded.notes.iter().map(|(k, _)| *k);
    match (keys.clone().min(), keys.max()) {
        (Some(lo), Some(hi)) => format!(
            "{}–{}, {} notes",
            key_name(lo),
            key_name(hi),
            recorded.notes.len()
        ),
        _ => "no notes".to_owned(),
    }
}
