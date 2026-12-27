//! The report a build writes (MVP design §5.2, step 7, and §5.3): every zone's measures
//! against its targets, its sustain loop's join, the misses with the engine feature each
//! points at, and the keys or recordings the build could not use.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use synth_core::engine::key_freq;
use synth_core::instrument::{MAX_BOOST, MAX_ZONES};
use synth_core::partials::MAX_PARTIALS;

use crate::analysis::{Tracking, key_name, median};
use crate::build::{DesignedPiece, Fit, Levels, PEAK_DBFS, REFERENCE_VELOCITY};
use crate::check::{
    self, BALANCE_DB, Change, HISS_HZ, LEVEL_DB, LEVELS_DB, Measure, NOISE_DB,
    NOISE_WINDOW_SECONDS, ONSET_NOISE_DB, ONSET_SECONDS, OVERTONES_DB, PITCH_CENTS, SETTLED_DB,
    UNPITCHED_OVERTONES_DB, VIBRATO_DEPTH, VIBRATO_RATE,
};
use crate::manifest::Manifest;
use crate::measure::{Measures, mean};
use crate::model::{Evenness, JUMP_DB, MOST_DB, Modelled, Unseen};
use crate::pitch::cents;
use crate::ring::{self, Laid};
use crate::sound::{Carrier, Hold, PARTIAL_CENTS, PARTIAL_SECONDS};
use crate::spectrum::{REFINE_HARMONICS, overtone_freq};

/// The report for an instrument built from `manifest` (read from `manifest_path`) with
/// `fits`, one per recorded zone, each zone's onset as played (`onsets`, ms), its
/// `levels`, its `designed` pieces, one per [`Manifest::designed`], its model if it has
/// one (`modelled`), its made zones if it is made (`made`), and `notes` on what was left
/// out.
// Each is a part of the build the report shows, and the build calls it once.
#[allow(clippy::too_many_arguments)]
pub fn write(
    manifest: &Manifest,
    manifest_path: &Path,
    fits: &[Fit],
    onsets: &[f32],
    levels: &Levels,
    designed: &[DesignedPiece],
    modelled: Option<&Modelled>,
    made: Option<&Laid>,
    notes: &[String],
) -> String {
    let mut r = String::new();
    let w = &mut r;
    let meets = |f: &Fit| f.check.misses_against(&f.ceiling).is_empty() && f.onset_noise_met();
    let met = fits.iter().filter(|f| meets(f)).count();
    // Zones meeting every target only for being held to their ceiling somewhere.
    let held = (fits.iter())
        .filter(|f| meets(f) && !f.check.misses().is_empty())
        .count();
    line(w, &format!("# {}: analysis report", manifest.name));
    line(w, "");
    line(
        w,
        &format!(
            "Written by `synth-analyze build {}` from the recordings that \
             `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is \
             rendered through the engine at its key, velocity and sample rate, the key let go \
             where the player let go, and measured against its recording over its first 3 s \
             (§5.3). ✓ meets the target, ✗ misses it.",
            manifest_path.display()
        ),
    );
    line(w, "");
    if manifest.tune {
        line(
            w,
            "Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the \
             median pitch over its note's sustain sits on its root, its vibrato and drift kept, \
             and its pitch is checked against the recording shifted the same way. The Fits \
             table lists each shift.",
        );
        line(w, "");
    }
    let summary = if held > 0 {
        format!(
            "**{met} of {} fitted zones meet every target**, {held} of them held to their \
             ceiling for a measure it misses too (*Held to the ceiling*).",
            fits.len()
        )
    } else {
        format!(
            "**{met} of {} fitted zones meet every target.**",
            fits.len()
        )
    };
    line(w, &summary);
    line(w, "");

    line(w, "## Zones");
    line(w, "");
    line(
        w,
        "| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | \
         Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | \
         Balance |",
    );
    line(
        w,
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    );
    for (f, onset) in fits.iter().zip(onsets) {
        let m = &f.check.measures;
        // A measure missing §5.3's target where the ceiling misses it too is marked against
        // the zone's own target, the ceiling's, with a * (*Held to the ceiling*).
        let missed = f.check.misses();
        let held = |measure| {
            (missed.contains(&measure))
                .then(|| f.check.own_target(&f.ceiling, measure))
                .flatten()
        };
        let target = |measure| held(measure).unwrap_or_else(|| f.check.target(measure));
        let star = |cell: String, measure| {
            if held(measure).is_some() {
                cell + "*"
            } else {
                cell
            }
        };
        let (lo, hi) = f.planned.keys;
        let keys = if lo == hi {
            key_name(lo)
        } else {
            format!("{}–{}", key_name(lo), key_name(hi))
        };
        let (soft, loud) = f.planned.velocities;
        line(
            w,
            &format!(
                "| {} | {keys} | {soft:.2}–{loud:.2} (checked at {:.2}) | {} | {} | {onset:.0} ms \
                 | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                zone_name(f),
                f.velocity,
                f.name,
                hold(f.fitted.hold),
                f.fitted.keyframes.len(),
                match &f.fitted.sound.tones {
                    Some(tones) => format!("{} tones", tones.count()),
                    None => f.fitted.partials.len().to_string(),
                },
                star(
                    mark(m.overtones_db, target(Measure::Overtones), |v| format!(
                        "{v:.1} dB"
                    )),
                    Measure::Overtones
                ),
                star(
                    mark(m.level_db, target(Measure::Level), |v| format!("{v:.1} dB")),
                    Measure::Level
                ),
                star(
                    mark(m.pitch_cents.abs(), target(Measure::Pitch), |_| format!(
                        "{:+.1} cents",
                        m.pitch_cents
                    )),
                    Measure::Pitch
                ),
                star(
                    vibrato(m, m.vibrato_rate_error(), target(Measure::VibratoRate)),
                    Measure::VibratoRate
                ),
                star(
                    vibrato(m, m.vibrato_depth_error(), target(Measure::VibratoDepth)),
                    Measure::VibratoDepth
                ),
                star(
                    mark(m.noise_db, target(Measure::Noise), |v| format!("{v:.1} dB")),
                    Measure::Noise
                ),
                mark(
                    f.onset_noise_db().unwrap_or(f32::NAN),
                    ONSET_NOISE_DB,
                    |v| format!("{v:+.1} dB")
                ),
                mark(f.check.balance_db.abs(), BALANCE_DB, |_| format!(
                    "{:+.1} dB",
                    f.check.balance_db
                )),
            ),
        );
    }
    // An unpitched instrument plays at fixed pitch, without vibrato.
    let (overtones, pitch, rate, depth, noise, onset_noise) = if manifest.unpitched {
        let none = || "–".to_owned();
        (
            format!("≤ {UNPITCHED_OVERTONES_DB} dB"),
            none(),
            none(),
            none(),
            format!("≤ {NOISE_DB} dB"),
            none(),
        )
    } else {
        (
            format!(
                "≤ {OVERTONES_DB} dB ({} decaying)",
                check::DECAYING_OVERTONES_DB
            ),
            format!("≤ {PITCH_CENTS} cents"),
            format!("≤ {:.0} %", 100.0 * VIBRATO_RATE),
            format!("≤ {:.0} %", 100.0 * VIBRATO_DEPTH),
            format!("≤ {NOISE_DB} dB ({} decaying)", check::DECAYING_NOISE_DB),
            format!("≤ +{ONSET_NOISE_DB} dB (held notes)"),
        )
    };
    line(
        w,
        &format!(
            "| Target | | | | | | ≤ 8 | ≤ {MAX_PARTIALS} | {overtones} | ≤ {LEVEL_DB} dB | {pitch} | {rate} | \
             {depth} | {noise} | {onset_noise} | within ±{BALANCE_DB} dB |"
        ),
    );
    line(w, "");
    line(
        w,
        "Holds: *loop* sustains over a loop while the key is down and plays the recorded \
         release after it; *ring* plays the recorded decay while the key is down and fades \
         when it is let go; *once* plays the whole recording whatever the key does.",
    );
    line(w, "");
    line(
        w,
        &format!(
            "Balance: how much louder (−) or quieter (+) \
             a zone plays, at its velocity through the velocity curve ({}), against the median \
             zone of its layer than its recording does against theirs. The other measures match \
             each note's overall level first, so only this one shows a zone out of step with \
             its layer.",
            manifest.voice.velocity_curve
        ),
    );
    line(w, "");
    if !manifest.unpitched {
        // Said only where a looping zone's period outlasts a window (check::noise_window).
        let low = (fits.iter()).any(|f| {
            f.fitted.looped.is_some() && key_freq(f.root) as f32 * NOISE_WINDOW_SECONDS < 1.0
        });
        let low = if low {
            format!(
                " A note under {:.0} Hz is read in windows a period long, so each holds a \
                 whole cycle of its tone.",
                1.0 / NOISE_WINDOW_SECONDS
            )
        } else {
            String::new()
        };
        line(
            w,
            &format!(
                "Onset noise: for a note that loops, how much closer its noise comes to its \
                 tone as it starts than over its loop, each rendered apart (#46): the level 9 \
                 in 10 of its start's 10 ms windows stay under, against the same over its \
                 loop.{low} Its start lasts until its tone first comes within {SETTLED_DB} dB of \
                 its level over the loop, and at least {ONSET_SECONDS} s. Overtones and noise \
                 are checked as fitted, before the noise was held to its instrument's level \
                 (*Noise held to the instrument*)."
            ),
        );
        line(w, "");
    }

    line(w, "## Levels");
    line(w, "");
    let at_peak = |v: f32| mark((v - PEAK_DBFS).abs(), LEVELS_DB, |_| format!("{v:.1} dBFS"));
    // A made instrument is levelled by its made zones (T20.7); its fitted zones' steps
    // and caps below are as they were fitted.
    let levelled = match levels.made_boost {
        Some(boost) => format!(
            "The instrument is levelled by its made zones (*Made*): the top layer's median \
             made zone peaks at {} at velocity {REFERENCE_VELOCITY} (target {PEAK_DBFS} dBFS, \
             within ±{LEVELS_DB} dB), at the instrument's gain {:.2}{}. The layer steps that \
             follow, and the caps, are the fitted zones'.",
            at_peak(levels.peak_dbfs),
            levels.gain,
            match boost > 1.0 {
                true => format!(", every made zone boosted {:.1} dB", 20.0 * boost.log10()),
                false => String::new(),
            }
        ),
        None => format!(
            "The top layer's median zone peaks at {} at velocity {REFERENCE_VELOCITY} \
             (target {PEAK_DBFS} dBFS, within ±{LEVELS_DB} dB), at the instrument's gain \
             {:.2}.",
            at_peak(levels.peak_dbfs),
            levels.gain
        ),
    };
    line(
        w,
        &format!(
            "Levels. {levelled} Each layer plays under the next \
             louder one at the same velocity, on top of the velocity curve, by {}; the step is \
             the median over the keys both have of the difference in the zones' peaks (within \
             ±{LEVELS_DB} dB of the step set).",
            if manifest.recorded_dynamics {
                "as much as its recordings do (`recorded_dynamics`), less what the velocity \
                 curve gives between the layers' velocities, and never less than 0"
                    .to_owned()
            } else {
                format!("{} dB (`layer_step_db`)", manifest.layer_step_db)
            }
        ),
    );
    line(w, "");
    if !levels.steps.is_empty() {
        line(w, "| Layer | Step set | Step played |");
        line(w, "|---|---|---|");
        for s in &levels.steps {
            line(
                w,
                &format!(
                    "| {} | {:.1} dB | {} |",
                    s.layer,
                    s.set_db,
                    mark((s.played_db - s.set_db).abs(), LEVELS_DB, |_| format!(
                        "{:.1} dB",
                        s.played_db
                    ))
                ),
            );
        }
        line(w, "");
    }
    if !levels.capped.is_empty() {
        line(
            w,
            &format!(
                "Capped: these zones play short of their level, either because their sound \
                 is too quiet at amp 1 even boosted the most, +{:.0} dB (their amp stays at \
                 1), or because the zone at their keys in the next louder layer plays short, \
                 and no zone plays louder than that one at the same velocity. The ceiling is \
                 the loudest the zone may play, its peak at gain 1 and velocity \
                 {REFERENCE_VELOCITY}.",
                20.0 * MAX_BOOST.log10()
            ),
        );
        line(w, "");
        line(w, "| Zone | Ceiling | Short by |");
        line(w, "|---|---|---|");
        for c in &levels.capped {
            line(
                w,
                &format!(
                    "| {} | {:.1} dBFS | {:.1} dB |",
                    zone_name(&fits[c.zone]),
                    c.ceiling_dbfs,
                    c.short_db
                ),
            );
        }
        line(w, "");
    }

    if !designed.is_empty() {
        line(w, "## Designed");
        line(w, "");
        line(
            w,
            &format!(
                "Pieces designed rather than recorded (`designed`). Each plays its sound on its \
                 key over every velocity, which the velocity curve scales, and peaks at velocity \
                 {REFERENCE_VELOCITY} at the instrument's gain against {PEAK_DBFS} dBFS plus its \
                 `level_db` (within ±{LEVELS_DB} dB)."
            ),
        );
        line(w, "");
        line(w, "| Sound | Key | Target | Peak |");
        line(w, "|---|---|---|---|");
        for (d, piece) in manifest.designed.iter().zip(designed) {
            let target = PEAK_DBFS + d.level_db;
            line(
                w,
                &format!(
                    "| `{}` | {} | {target:.1} dBFS | {} |",
                    d.sound,
                    d.key,
                    mark((piece.peak_dbfs - target).abs(), LEVELS_DB, |_| format!(
                        "{:.1} dBFS",
                        piece.peak_dbfs
                    ))
                ),
            );
        }
        line(w, "");
    }
    if let Some(m) = modelled {
        model_section(w, manifest, m);
    }
    if let Some(m) = made {
        made_section(w, manifest, m);
    }

    if fits.iter().any(|f| f.noise.is_some()) {
        line(w, "## Noise held to the instrument");
        line(w, "");
        line(
            w,
            &format!(
                "Each zone's noise and tone are rendered apart, and the noise measured \
                 against the tone over the zone's loop (or its recording's sustain) and above \
                 {HISS_HZ} Hz. A zone whose noise comes closer to its tone than its layer's \
                 median zone's, either way, has its noise lowered to that median, by the \
                 further of the two; no zone is raised (#46). A note that loops also has its \
                 noise capped as it starts, until its tone comes within {SETTLED_DB} dB of its \
                 level over the loop and for at least {ONSET_SECONDS} s: no louder against the \
                 tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone \
                 has something above {HISS_HZ} \
                 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise \
                 columns check each zone as fitted, before its noise was held: the hold changes \
                 only the noise, which both read."
            ),
        );
        line(w, "");
        let lowered: Vec<&Fit> = (fits.iter())
            .filter(|f| f.noise.as_ref().is_some_and(|n| n.lowered_db < 0.0))
            .collect();
        if lowered.is_empty() {
            line(w, "No zone's noise was lowered.");
        } else {
            line(
                w,
                "| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | \
                 Lowered by |",
            );
            line(w, "|---|---|---|---|---|---|");
            let db = |v: f32| {
                if v.is_nan() {
                    "–".to_owned()
                } else {
                    format!("{v:.1} dB")
                }
            };
            for f in lowered {
                let n = f.noise.as_ref().expect("lowered, so held");
                line(
                    w,
                    &format!(
                        "| {} | {} | {} | {} | {} | {:.1} dB |",
                        zone_name(f),
                        db(n.fitted.held_db),
                        db(n.fitted.hiss_db),
                        db(n.layer_held_db),
                        db(n.layer_hiss_db),
                        -n.lowered_db
                    ),
                );
            }
        }
        line(w, "");
    }

    line(w, "## Ceiling");
    line(w, "");
    line(
        w,
        "Each zone's recording resynthesised outside the engine: its measured overtones played \
         back directly, with its noise whichever of three ways comes closest: 3 bands at its \
         measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own \
         measured level. Measured as the renders are, it shows how close any fit could come \
         with the analysis as it stands.",
    );
    if manifest.unpitched {
        line(w, "");
        line(
            w,
            "A drum's strike changes faster than the windows that measure it (100 ms for its \
             modes and noise), so played back from its measurements it is smeared twice, while \
             the fit undoes the smearing: a zone can come closer than its ceiling.",
        );
    }
    line(w, "");
    line(w, "| Zone | Overtones | Level | Pitch | Noise |");
    line(w, "|---|---|---|---|---|");
    for f in fits {
        let c = &f.ceiling;
        let shown = |v: f32, unit: &str| {
            if v.is_nan() {
                "–".to_owned()
            } else {
                format!("{v:.1} {unit}")
            }
        };
        line(
            w,
            &format!(
                "| {} | {} | {} | {} | {} |",
                zone_name(f),
                shown(c.overtones_db, "dB"),
                shown(c.level_db, "dB"),
                if c.pitch_cents.is_nan() {
                    "–".to_owned()
                } else {
                    format!("{:+.1} cents", c.pitch_cents)
                },
                shown(c.noise_db, "dB"),
            ),
        );
    }
    line(w, "");

    let looping: Vec<&Fit> = fits.iter().filter(|f| f.fitted.looped.is_some()).collect();
    if !looping.is_empty() {
        line(w, "## Sustain loops");
        line(w, "");
        line(
            w,
            "Each loop is rendered held through three wraps. A join is seamless when no wrap \
             changes the sound more, from the frame before it to the frame after, than the \
             loop does by itself across a frame: in level, pitch, the pitch's turn (the \
             change in its slope over two frames either side, which shows a vibrato cycle cut \
             short) and the overtones' shape (their mean difference after scaling each frame \
             to the same power). Each cell lists level, pitch, turn and overtones.",
        );
        line(w, "");
        line(
            w,
            "| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside \
             the loop | Seamless |",
        );
        line(w, "|---|---|---|---|---|---|");
        for f in looping {
            let looped = f.fitted.looped.expect("filtered");
            let cycles = looped
                .cycles
                .map_or("no vibrato".to_owned(), |c| format!("{c:.2}"));
            let (wraps, within, seamless) = match f.join {
                Some(join) => (
                    change(join.at_wraps),
                    change(join.within),
                    if join.seamless() { "✓" } else { "✗" },
                ),
                None => ("–".to_owned(), "–".to_owned(), "–"),
            };
            line(
                w,
                &format!(
                    "| {} | {:.2}–{:.2} s | {cycles} | {wraps} | {within} | {seamless} |",
                    zone_name(f),
                    looped.start,
                    looped.end
                ),
            );
        }
        line(w, "");
    }

    line(w, "## Misses");
    line(w, "");
    let mut any = false;
    for f in fits {
        let misses = f.check.misses_against(&f.ceiling);
        if misses.is_empty() && f.onset_noise_met() {
            continue;
        }
        any = true;
        let tried: Vec<String> = f
            .attempts
            .iter()
            .map(|a| match (manifest.unpitched, a.noise_past_partials) {
                (false, _) => format!(
                    "{} keyframes, {} partials{}{}: {:.1} dB",
                    a.keyframes,
                    a.partials,
                    if a.beats { " that may beat" } else { "" },
                    if a.fine_tables { ", fine tables" } else { "" },
                    a.overtones_db
                ),
                (true, past) => format!(
                    "{} partials{}, noise fitted to {} in {} bands{}: overtones {:.1} dB, noise \
                     {:.1} dB",
                    a.partials,
                    if a.beats { " that may beat" } else { "" },
                    if past { "what they leave" } else { "all of it" },
                    a.noise_bands,
                    if a.noise_band_levels {
                        ", each at its own level"
                    } else {
                        ""
                    },
                    a.overtones_db,
                    a.noise_db
                ),
            })
            .collect();
        line(
            w,
            &format!("- **{}** (fits tried: {}):", zone_name(f), tried.join("; ")),
        );
        for miss in misses {
            line(w, &format!("  - {}", missing_feature(miss, f)));
        }
        if let Some(closer) = f.onset_noise_db().filter(|_| !f.onset_noise_met()) {
            line(
                w,
                &format!(
                    "  - Onset noise: its start's noise stands {closer:+.1} dB closer to its \
                     tone than its loop's, against +{ONSET_NOISE_DB} dB."
                ),
            );
        }
    }
    if !any {
        line(w, "None.");
    }
    line(w, "");

    let held: Vec<String> = (fits.iter())
        .flat_map(|f| {
            let met = f.check.misses_against(&f.ceiling);
            (f.check.misses().into_iter())
                .filter(move |m| !met.contains(m))
                .map(move |miss| format!("- **{}**: {}", zone_name(f), missing_feature(miss, f)))
        })
        .collect();
    if !held.is_empty() {
        line(w, "## Held to the ceiling");
        line(w, "");
        line(
            w,
            "Where a zone misses a target and its ceiling (the recording resynthesised outside \
             the engine, *Ceiling*) misses it too, no fit within the engine's model is known to \
             come closer, so the zone is held to the ceiling's value instead, marked * in \
             *Zones* (#162). These zones meet those targets of their own; each line names the \
             limit.",
        );
        line(w, "");
        for held in &held {
            line(w, held);
        }
        line(w, "");
    }

    if !notes.is_empty() {
        line(w, "## Left out");
        line(w, "");
        for note in notes {
            line(w, &format!("- {note}"));
        }
        line(w, "");
    }

    line(w, "## Fits");
    line(w, "");
    line(
        w,
        "Gain: how far each zone's amp was scaled down to set its level (Levels), or above \
         0 dB its boost past amp 1; the zone that needs the most plays its loudest point at \
         1. Amp carries: for a zone with partials and keyframes, the keyframes' level at \
         their least share of the partials' (*keyframes*), at the share a tenth of the \
         frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), \
         whichever misses its targets least: by its worst miss relative to its target, the \
         level it falls short of at amp 1 counted against the balance target; then by how \
         many targets it holds, then by which plays louder at amp 1. Where the one chosen \
         so misses a target, the keyframes and partials may each take a level of their own \
         under an amp carrying the louder (*own levels*), kept if it misses less. Noise \
         bands: how many, and *own level* where the noise plays at its own level rather \
         than scaled by the amp; a pitched zone's noise is fitted both ways, and the way \
         kept is chosen along with what the amp carries, as above.",
    );
    line(w, "");
    line(
        w,
        "| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points \
         (amp, pitch, morph, noise) |",
    );
    line(w, "|---|---|---|---|---|---|---|");
    for f in fits {
        let times: Vec<String> = f
            .fitted
            .keyframes
            .iter()
            .map(|t| format!("{t:.2}"))
            .collect();
        let [amp, pitch, morph, noise] = f.fitted.envelope_points;
        let pitch_hz = key_freq(f.root);
        let tuned = if manifest.tune {
            format!(", tuned {:+.1} cents", f.fitted.tuned_cents)
        } else {
            String::new()
        };
        line(
            w,
            &format!(
                "| {} | {} ({pitch_hz:.1} Hz){tuned} | {:.1} dB | {} | {} s | {} | {amp}, \
                 {pitch}, {morph}, {noise} |",
                zone_name(f),
                key_name(f.root),
                f.gain_db,
                carries(f),
                times.join(", "),
                noise_way(f),
            ),
        );
    }
    r
}

/// The notes the fitted zones don't play, by layer and group (`groups`, their keys), each
/// against the fitted zone at its key, the model, and the model fitted without it.
fn unseen_table(w: &mut String, manifest: &Manifest, groups: &[String], m: &Modelled) {
    line(
        w,
        "Notes the fitted zones don't play, each against the fitted zone at its key, the \
         model, and the model fitted without it (unseen), at its key's pitch: medians of the \
         spectrum differences, dB (`spectrum_difference_db`).",
    );
    line(w, "");
    line(
        w,
        "| Layer | Group | Notes | Fitted zone | Model | Unseen | Unseen as close or closer |",
    );
    line(w, "|---|---|---|---|---|---|---|");
    let row = |w: &mut String, layer: &str, group: &str, v: &[Unseen]| {
        let med = |f: fn(&Unseen) -> f32| median(v.iter().map(f).collect()).unwrap_or(f32::NAN);
        let wins = v.iter().filter(|u| u.3 <= u.1).count();
        line(
            w,
            &format!(
                "| {layer} | {group} | {} | {:.1} dB | {:.1} dB | {:.1} dB | {wins} of {} |",
                v.len(),
                med(|u| u.1),
                med(|u| u.2),
                med(|u| u.3),
                v.len()
            ),
        );
    };
    let mut rows: BTreeMap<(usize, usize), Vec<Unseen>> = BTreeMap::new();
    for &u in &m.unseen {
        let n = &m.notes[u.0];
        rows.entry((n.layer, n.group)).or_default().push(u);
    }
    for (&(layer, group), v) in &rows {
        row(w, &manifest.layers[layer].name, &groups[group], v);
    }
    row(w, "**All**", "", &m.unseen);
}

/// The model's section (T19.6): what it is, the notes the fitted zones don't play, the
/// scales' evenness as played, and how far the overtones moved.
fn model_section(w: &mut String, manifest: &Manifest, m: &Modelled) {
    let (lo, hi) = (m.zones.iter()).fold((u8::MAX, 0), |(lo, hi), z| {
        (lo.min(z.keys.0), hi.max(z.keys.1))
    });
    let ranges = m.groups.ranges(lo, hi);
    let range = |g: usize| format!("{}–{}", key_name(ranges[g].0), key_name(ranges[g].1));
    let groups: Vec<String> = (0..ranges.len()).map(range).collect();
    line(w, "## The model");
    line(w, "");
    line(
        w,
        &format!(
            "The instrument plays a zone on every key, {} in all (T19.6): in each layer, the \
             fitted zone at that key, its overtones moved to one model of the instrument's, \
             by at most {MOST_DB} dB. Each keeps its recording's noise, vibrato and onset; the \
             tables above are the fitted zones'. The model is fitted from all {} notes the \
             recordings give, {} of them in the fitted zones: an overtone's level is the \
             body's at its frequency (a level every sixth of an octave, fixed in Hz), the \
             player's for its number, layer and string or register ({}), and a level of the \
             note's own.",
            m.zones.len(),
            m.notes.len(),
            m.used.iter().filter(|&&u| u).count(),
            groups.join(", ")
        ),
    );
    line(w, "");
    if m.unseen.is_empty() {
        line(
            w,
            "The fitted zones play every note the recordings give: none is left to test the \
             model on.",
        );
    } else {
        unseen_table(w, manifest, &groups, m);
    }
    line(w, "");
    line(
        w,
        &format!(
            "Scales as played, at each layer's velocity, each note against the next key's: the \
             median and the most, dB, and the steps over {JUMP_DB} dB within a string or \
             register. Short notes (0.3 s) are mostly their onsets; held ones (1.2 s) are \
             measured from 0.4 s."
        ),
    );
    line(w, "");
    line(w, "| Layer | Notes | Fitted zones | The model |");
    line(w, "|---|---|---|---|");
    let cell = |e: &Evenness| format!("{:.1}, {:.1} dB; {} over", e.median, e.most, e.over);
    for (layer, p) in manifest.layers.iter().zip(&m.played) {
        let name = &layer.name;
        line(
            w,
            &format!("| {name} | short | {} | {} |", cell(&p[0]), cell(&p[1])),
        );
        line(
            w,
            &format!("| {name} | held | {} | {} |", cell(&p[2]), cell(&p[3])),
        );
    }
    line(w, "");
    let size: Vec<f32> = m.moves.iter().map(|d| d.abs()).collect();
    line(
        w,
        &format!(
            "The overtones each recording counts moved {:.1} dB at the median and {:.1} dB at \
             most; {} of {} by the most allowed.",
            median(size.clone()).unwrap_or(0.0),
            size.iter().copied().fold(0.0, f32::max),
            size.iter().filter(|&&d| d >= MOST_DB - 1e-3).count(),
            size.len()
        ),
    );
    line(w, "");
}

/// The made zones' section (T19.11): what they are, how evenly the fitted zones and the
/// made ones play, and how far the made ones' loudness lies from the recordings'. A
/// looping manifest's are held notes (T20.7).
fn made_section(w: &mut String, manifest: &Manifest, made: &Laid) {
    line(w, "## Made");
    line(w, "");
    if ring::held::sustained(manifest) {
        held_made(w, manifest, made);
    } else {
        ringing_made(w, manifest, made);
    }
    let size: Vec<f32> = made.moved.iter().map(|d| d.abs()).collect();
    line(
        w,
        &format!(
            "A made zone's loudness lies {:.1} dB from that of the recording whose zone played \
             its key before, at the median, and {:.1} dB at most.",
            median(size.clone()).unwrap_or(0.0),
            size.iter().copied().fold(0.0, f32::max)
        ),
    );
    line(w, "");
}

/// Where the made zones lie, in words: on every key, or past [`MAX_ZONES`] at the fitted
/// zones' roots.
fn made_laid(made: &Laid) -> String {
    match made.on_every_key <= MAX_ZONES {
        true => "a zone on every key".to_owned(),
        false => format!(
            "a zone at each fitted zone's root over its keys (one on every key would take \
             {}, past the {MAX_ZONES} an instrument holds)",
            made.on_every_key
        ),
    }
}

/// A looping manifest's made zones (T20.5, T20.7): what each held note is drawn from and
/// what's left out, and its steps as played, the held spectrum's beside the others; a
/// held note has no fall to step.
fn held_made(w: &mut String, manifest: &Manifest, made: &Laid) {
    let noise = match (manifest.made_noise, manifest.noise_bands > 0) {
        (true, true) => {
            "its noise over the held part, octave by octave from 250 Hz to 16 kHz against \
             its tone, following the tone's level"
        }
        _ => "no noise (the manifest leaves it out)",
    };
    line(
        w,
        &format!(
            "The instrument plays {}, {} in all, each a held note made from smooth curves \
             over the keys alone, one per layer, fitted from all {} notes the recordings \
             give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: \
             its held spectrum, each overtone between the model's level and its own curve's; \
             its attack, the time its level takes to rise to 20, 10 and 3 dB under its held \
             level, and its overtones over that rise; its vibrato, where the curves give 5 \
             cents or more; and {noise}. It is then fitted as the manifest's first fit is, \
             with its keyframes, a loop and its tuning. Left out: the slow changes over a \
             held note (its swells and beating: a made note holds still once its attack \
             ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone \
             rising at a time of its own, and each string's own timbre (one curve runs \
             across the strings). Its loudness is the recordings', A-weighted over its first \
             0.4 s. The tables above are the fitted zones'.",
            made_laid(made),
            made.instrument.zones().len(),
            made.rungs.len()
        ),
    );
    line(w, "");
    line(
        w,
        "Every key as played at each layer's velocity, held 1.5 s, against the next key: \
         the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of \
         loudness and 6 dB of held spectrum. Fitted zones → made.",
    );
    line(w, "");
    line(
        w,
        "| Layer | Level | Start | Noise | Loudness | Held spectrum |",
    );
    line(w, "|---|---|---|---|---|---|");
    let [fitted, laid] = made.played.each_ref().map(|p| ring::evenness(manifest, p));
    let [held_fitted, held_laid] =
        (made.played.each_ref()).map(|p| ring::held::evenness(manifest, p));
    for (l, layer) in manifest.layers.iter().enumerate() {
        let mut steps: Vec<String> = [0, 1, 3, 4]
            .iter()
            .map(|&m| format!("{} → {}", fitted[l][m].2, laid[l][m].2))
            .collect();
        steps.push(format!("{} → {}", held_fitted[l].2, held_laid[l].2));
        line(w, &format!("| {} | {} |", layer.name, steps.join(" | ")));
    }
    line(w, "");
}

/// A ringing manifest's made zones (T19.11): what they're made from, and their steps as
/// played.
fn ringing_made(w: &mut String, manifest: &Manifest, made: &Laid) {
    let laid = made_laid(made);
    let noise = match (manifest.made_noise, manifest.noise_bands > 0) {
        (true, true) => {
            "Its attack noise is shaped octave by octave like the recordings' (T19.12), set \
             by the fitted zones' noise against their tone as played, smoothed over the keys, \
             with the noise and the tone rendered apart over a note's first 30 ms, and set \
             again so the made zone plays it (T20.3)"
        }
        (true, false) => "It plays no attack noise: the manifest gives it no noise bands",
        (false, _) => "It plays no attack noise (T19.13)",
    };
    line(
        w,
        &format!(
            "The instrument plays {laid}, {} in all, each made from smooth \
             curves over the keys alone, one per layer, fitted from all {} notes the \
             recordings give. A made zone's overtones are partials: each starts between the \
             model's level and its own curve's, and falls as its curves do. {noise}; its \
             loudness is the recordings', A-weighted over its first 0.4 s. The tables above \
             are the fitted zones'.",
            made.instrument.zones().len(),
            made.rungs.len()
        ),
    );
    line(w, "");
    line(
        w,
        "Every key as played at each layer's velocity, held 1.5 s, against the next key: \
         the steps one hears, over 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of \
         attack noise and 3 dB of loudness. Fitted zones → made.",
    );
    line(w, "");
    line(
        w,
        "| Layer | Level | Start | Fall | Attack noise | Loudness |",
    );
    line(w, "|---|---|---|---|---|---|");
    let [fitted, laid] = made.played.each_ref().map(|p| ring::evenness(manifest, p));
    for (l, layer) in manifest.layers.iter().enumerate() {
        let steps: Vec<String> = (0..5)
            .map(|m| format!("{} → {}", fitted[l][m].2, laid[l][m].2))
            .collect();
        line(w, &format!("| {} | {} |", layer.name, steps.join(" | ")));
    }
    line(w, "");
    let gaps = ring::made_noise_gaps(manifest, &made.played[0], &made.played[1]);
    if gaps.iter().any(|g| g.0.is_finite()) {
        line(
            w,
            "Once fitted, a made zone's attack noise against its tone, apart, lands this far \
             from what it was set to (median, largest gap):",
        );
        line(w, "");
        for (layer, (mid, most)) in manifest.layers.iter().zip(gaps) {
            line(w, &format!("- {}: {mid:+.1} dB, {most:+.1} dB", layer.name));
        }
        line(w, "");
    }
}

/// A zone's noise bands, and whether they play at their own level.
fn noise_way(f: &Fit) -> String {
    match &f.fitted.sound.noise {
        Some(noise) if !noise.follows_amp => format!("{}, own level", f.fitted.noise_bands),
        _ => f.fitted.noise_bands.to_string(),
    }
}

/// What a zone's amp carries, in words; "–" for a zone without both partials and
/// keyframes, whose amp carries what it plays.
fn carries(f: &Fit) -> String {
    if f.fitted.partials.is_empty() || f.fitted.sound.tone_gain == 0.0 {
        return "–".to_owned();
    }
    match f.carrier {
        Carrier::Keyframes(0.0) => "keyframes".to_owned(),
        Carrier::Keyframes(share) => format!("keyframes, {:.0} %", 100.0 * share),
        Carrier::Partials => "partials".to_owned(),
        Carrier::Own => "own levels".to_owned(),
    }
}

/// A zone's name: its layer and root key, as in `mf A4`.
fn zone_name(f: &Fit) -> String {
    format!("{} {}", f.layer, key_name(f.root))
}

fn hold(hold: Hold) -> &'static str {
    match hold {
        Hold::Loop => "loop",
        Hold::Ring => "ring",
        Hold::Once => "once",
        Hold::Auto => "auto",
    }
}

fn change(c: Change) -> String {
    format!(
        "{:.2} dB, {:.2} cents, {:.2} cents, {:.2} dB",
        c.level_db, c.pitch_cents, c.turn_cents, c.overtones_db
    )
}

/// What a miss points at in the engine: the feature a closer fit would need.
fn missing_feature(miss: Measure, f: &Fit) -> String {
    let m = &f.check.measures;
    let c = &f.ceiling;
    match miss {
        Measure::Overtones if f.check.unpitched => format!(
            "Overtones {:.1} dB (target {} dB, ceiling {:.1} dB): partials. Each of the drum's \
             modes is one partial with one attack and one or two exponential decays, or a beat \
             with one other sine, at most {MAX_PARTIALS}; a cymbal's modes are many and close \
             together, beat as they decay and come and go in its noise.",
            m.overtones_db,
            f.check.overtones_target(),
            c.overtones_db
        ),
        Measure::Level if f.check.unpitched => format!(
            "Level {:.1} dB (target {LEVEL_DB} dB, ceiling {:.1} dB): the partials' and the \
             noise's level envelopes. Each follows its share of the recording, so what is in \
             neither, such as modes sunk in the noise or beyond those fitted, is missing.",
            m.level_db, c.level_db
        ),
        Measure::Noise if f.check.unpitched => format!(
            "Noise bands {:.1} dB (target {NOISE_DB} dB, ceiling {:.1} dB): noise bands. Up \
             to eight filters, under one level envelope or each with its own, and their gains \
             moved by the offset common to every octave, still leave the noise this far off \
             by octave.",
            m.noise_db, c.noise_db
        ),
        Measure::Overtones if !f.fitted.partials.is_empty() => {
            let split = OvertoneSplit::of(m, &f.fitted.partials);
            let limit = match out_of_tune(m, &f.fitted.partials, &f.note.tracking, usize::MAX) {
                _ if split.keyframes.0 <= split.partials.0 => {
                    "the partials' shape. Each has one attack and one exponential decay, or two \
                     meeting at a knee, or a beat with one other sine, so an overtone that beats \
                     with more than one or swells again otherwise can't follow"
                        .to_owned()
                }
                Some((k, off)) => format!(
                    "the keyframes' tuning. They play every overtone at its harmonic place, and \
                     the partials, at most {MAX_PARTIALS}, take only the strongest of a stretched \
                     string's overtones the measure hears for {PARTIAL_SECONDS} s or more, so the \
                     rest play out of tune: overtone {k} lies {off:.0} cents above where the \
                     keyframes play it"
                ),
                None => format!(
                    "the keyframes. The spectrum changes faster than {} keyframes morphed \
                     linearly follow",
                    f.fitted.keyframes.len()
                ),
            };
            format!(
                "Overtones {:.1} dB (target {} dB): {limit}. Of the error, {:.0} % lies in the \
                 {} overtones played as partials ({:.1} dB on average; with their shared level \
                 exact, their attacks and decays come to {:.1} dB) and {:.0} % in the {} \
                 the keyframes play ({:.1} dB on average; with every frame's level exact, \
                 they come to {:.1} dB).",
                m.overtones_db,
                f.check.overtones_target(),
                split.share(split.partials),
                f.fitted.partials.len(),
                split.mean(split.partials),
                f.fitted.partial_error_db,
                split.share(split.keyframes),
                split.keyframe_overtones,
                split.mean(split.keyframes),
                f.fitted.keyframe_error_db,
            )
        }
        // Where the overtones the tables hold meet the target, those above them are the miss.
        Measure::Overtones if m.overtones_in_tables_db <= f.check.overtones_target() => format!(
            "Overtones {:.1} dB (target {} dB): band-limited tables. At {} the engine's tables \
             hold the first {} overtones, to {:.1} kHz, {}, so the recording's overtones above \
             them, within 40 dB of its strongest and below half the sample rate, don't play; \
             over the {} it holds, the overtones are within {:.1} dB.",
            m.overtones_db,
            f.check.overtones_target(),
            key_name(f.root),
            m.tables_top,
            m.tables_top as f64 * key_freq(f.root) / 1000.0,
            if f.fitted.sound.fine_tables {
                "even with a table for each count of overtones"
            } else {
                "as it keeps one table per octave"
            },
            m.tables_top,
            m.overtones_in_tables_db
        ),
        Measure::Overtones => format!(
            "Overtones {:.1} dB (target {} dB): keyframes. The spectrum changes faster than {} \
             keyframes morphed linearly follow, as a vibrato's shimmer does (analysis spike, \
             findings 3 and 8): placed and shaped to fit, they alone come to {:.1} dB with \
             every frame's level exact.",
            m.overtones_db,
            f.check.overtones_target(),
            f.fitted.keyframes.len(),
            f.fitted.keyframe_error_db
        ),
        Measure::Level => {
            let split = LevelSplit::of(&m.level_errors);
            let ceiling = if c.level_db > LEVEL_DB {
                format!(
                    " The ceiling misses too ({:.1} dB): the measure reads this note's level no \
                     closer.",
                    c.level_db
                )
            } else {
                String::new()
            };
            format!(
                "Level {:.1} dB (target {LEVEL_DB} dB): the amp's fit. The amp, and the \
                 keyframes' and partials' levels under it, are fitted to the overtones as \
                 measured, through the blended keyframes and the partials' fitted decays, not to \
                 the level the render plays, so where those part, the render's level does: \
                 {:.0} % of the error lies in the first {HEAD_SECONDS} s ({:+.1} dB there on \
                 average), {:.0} % in the second half ({:+.1} dB), and from frame to frame it \
                 changes by {:.1} dB.{ceiling}",
                m.level_db, split.head.0, split.head.1, split.late.0, split.late.1, split.wavers_db
            )
        }
        Measure::Pitch => {
            let limit = match out_of_tune(m, &f.fitted.partials, &f.note.tracking, REFINE_HARMONICS)
            {
                Some((k, off)) => format!(
                    "the keyframes' tuning. The pitch is read from the first {REFINE_HARMONICS} \
                     overtones where the string's stretch puts them, and the keyframes play \
                     overtone {k} at its harmonic place, {off:.0} cents under its own"
                ),
                None => "the pitch envelope. It moves every overtone together, so overtones \
                         that drift apart in pitch are heard at their mix"
                    .to_owned(),
            };
            let ceiling = if c.pitch_cents.abs() > PITCH_CENTS {
                format!(
                    " The ceiling misses too ({:+.1} cents): the measure reads this note's pitch \
                     no closer.",
                    c.pitch_cents
                )
            } else {
                String::new()
            };
            format!(
                "Pitch {:+.1} cents (target {PITCH_CENTS} cents): {limit}.{ceiling}",
                m.pitch_cents
            )
        }
        Measure::VibratoRate | Measure::VibratoDepth => match f.fitted.looped {
            Some(looped) => format!(
                "Vibrato {} (target rate within {:.0} %, depth within {:.0} %): envelope loops. \
                 A loop's ends must meet, so its last vibrato cycle is bent by the step between \
                 them, {:.1} cents here, which a vibrato this shallow shows; envelopes that \
                 crossfade across a loop's wrap, as samplers do, would keep the cycle as \
                 recorded.",
                vibrato_summary(m),
                100.0 * VIBRATO_RATE,
                100.0 * VIBRATO_DEPTH,
                looped.step_cents.abs()
            ),
            None => format!(
                "Vibrato {} (target rate within {:.0} %, depth within {:.0} %): the pitch \
                 envelope.",
                vibrato_summary(m),
                100.0 * VIBRATO_RATE,
                100.0 * VIBRATO_DEPTH
            ),
        },
        // The ceiling plays its noise at the measured levels frame by frame: where it
        // meets the target and the render's noise, following the amp, falls short where
        // the recording's is loudest, the level the engine allows is what is missing, not
        // the bands. Noise at its own level has no such ceiling against the tone.
        Measure::Noise
            if c.noise_db <= f.check.noise_target()
                && m.noise_short_db > 0.0
                && f.fitted.sound.noise.as_ref().is_some_and(|n| n.follows_amp) =>
        {
            format!(
                "Noise bands {:.1} dB (target {} dB, ceiling {:.1} dB): the noise level. The \
                 noise follows the amp, having done no better at its own level, and its level \
                 goes no higher than 1 nor a band's gain than 16, so noise louder against the \
                 tone than that, as a pick's or a bow's scratch at the attack, can't play: \
                 where the recording's noise is loudest, the render's is {:.1} dB under it.",
                m.noise_db,
                f.check.noise_target(),
                c.noise_db,
                m.noise_short_db
            )
        }
        Measure::Noise => format!(
            "Noise bands {:.1} dB (target {} dB, ceiling {:.1} dB): noise bands. Up to \
             eight, with one spectrum for the whole note under one level envelope where \
             a pitched note's noise is fitted.",
            m.noise_db,
            f.check.noise_target(),
            c.noise_db
        ),
        Measure::Balance => format!(
            "Balance {:+.1} dB (target within ±{BALANCE_DB} dB): the zone plays {:.1} dB {} \
             against the other zones of its layer than its recording does.",
            f.check.balance_db,
            f.check.balance_db.abs(),
            if f.check.balance_db > 0.0 {
                "too quietly"
            } else {
                "too loudly"
            }
        ),
    }
}

fn vibrato_summary(m: &Measures) -> String {
    match m.vibrato {
        (Some(a), Some(b)) => format!(
            "{:.2} Hz ±{:.1} cents against the recording's {:.2} Hz ±{:.1} cents",
            b.rate_hz, b.depth_cents, a.rate_hz, a.depth_cents
        ),
        (Some(a), None) => format!(
            "missing: the recording's is {:.2} Hz ±{:.1} cents",
            a.rate_hz, a.depth_cents
        ),
        (None, Some(b)) => format!(
            "added: {:.2} Hz ±{:.1} cents where the recording has none",
            b.rate_hz, b.depth_cents
        ),
        (None, None) => "none".to_owned(),
    }
}

/// A vibrato cell: the error marked against its target, or why there is none.
fn vibrato(m: &Measures, error: Option<f32>, target: f32) -> String {
    match (error, m.vibrato) {
        (Some(e), _) => mark(e, target, |v| format!("{:.0} %", 100.0 * v)),
        (None, (None, None)) => "no vibrato".to_owned(),
        (None, (Some(_), None)) => "missing ✗".to_owned(),
        (None, _) => "added ✗".to_owned(),
    }
}

fn line(report: &mut String, text: &str) {
    writeln!(report, "{text}").expect("writing to a String");
}

/// `value` formatted, marked against `target` (lower is better); "–" if there is none.
fn mark(value: f32, target: f32, format: impl Fn(f32) -> String) -> String {
    if value.is_nan() {
        return "–".to_owned();
    }
    let sign = if value <= target { "✓" } else { "✗" };
    format!("{} {sign}", format(value))
}

/// How long after the note is first heard a level miss's start is told apart, seconds.
const HEAD_SECONDS: f32 = 0.2;

/// Where a render's level error lies ([`Measures::level_errors`]): the share of it (%) in
/// the first [`HEAD_SECONDS`] and in the second half of the frames' time, with the mean
/// error there (dB, render minus recording), and how much it changes from one frame to
/// the next, dB.
struct LevelSplit {
    head: (f32, f32),
    late: (f32, f32),
    wavers_db: f32,
}

impl LevelSplit {
    fn of(errors: &[(f32, f32)]) -> Self {
        let (first, last) = match (errors.first(), errors.last()) {
            (Some(a), Some(b)) => (a.0, b.0),
            _ => (0.0, 0.0),
        };
        let total: f32 = errors.iter().map(|(_, e)| e.abs()).sum();
        let part = |within: &dyn Fn(f32) -> bool| {
            let es: Vec<f32> = (errors.iter())
                .filter(|(t, _)| within(*t))
                .map(|&(_, e)| e)
                .collect();
            let share = es.iter().map(|e| e.abs()).sum::<f32>() / total.max(1e-9);
            (100.0 * share, mean(es.into_iter()))
        };
        Self {
            head: part(&|t| t < first + HEAD_SECONDS),
            late: part(&|t| t >= 0.5 * (first + last)),
            wavers_db: mean(errors.windows(2).map(|w| (w[1].1 - w[0].1).abs())),
        }
    }
}

/// A render's overtone error split between the overtones played as partials and the rest,
/// which the keyframes play: each part's error summed over its frames, and its count.
struct OvertoneSplit {
    partials: (f32, usize),
    keyframes: (f32, usize),
    /// How many overtones not played as partials the measure counted.
    keyframe_overtones: usize,
}

impl OvertoneSplit {
    fn of(m: &Measures, partials: &[usize]) -> Self {
        let mut split = OvertoneSplit {
            partials: (0.0, 0),
            keyframes: (0.0, 0),
            keyframe_overtones: 0,
        };
        for (k, &(sum, count)) in m.overtone_errors.iter().enumerate() {
            let part = if partials.contains(&k) {
                &mut split.partials
            } else {
                split.keyframe_overtones += usize::from(count > 0);
                &mut split.keyframes
            };
            part.0 += sum;
            part.1 += count;
        }
        split
    }

    /// A part's share of the whole error, %.
    fn share(&self, part: (f32, usize)) -> f32 {
        100.0 * part.0 / (self.partials.0 + self.keyframes.0).max(1e-9)
    }

    /// A part's mean error, dB (0 if it was never counted).
    fn mean(&self, part: (f32, usize)) -> f32 {
        if part.1 == 0 {
            0.0
        } else {
            part.0 / part.1 as f32
        }
    }
}

/// The highest overtone under `below` (1 the fundamental) that the measure counted, the
/// keyframes play (not one of `partials`, as indices) and a stretched note has
/// [`PARTIAL_CENTS`] or more above its harmonic place, where the keyframes play it, with
/// how far, cents.
fn out_of_tune(
    m: &Measures,
    partials: &[usize],
    tracking: &Tracking,
    below: usize,
) -> Option<(usize, f32)> {
    let Tracking::Harmonic { stretch } = *tracking else {
        return None;
    };
    (m.overtone_errors.iter().enumerate())
        .filter(|&(k, &(_, count))| k < below && count > 0 && !partials.contains(&k))
        .map(|(k, _)| {
            (
                k + 1,
                cents(overtone_freq(k + 1, 1.0, stretch), (k + 1) as f32),
            )
        })
        .rfind(|&(_, off)| off >= PARTIAL_CENTS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overtone_miss_is_split_between_the_partials_and_the_keyframes() {
        // Overtones 1 and 2 are partials, 2 dB off on average; overtone 4, which the
        // keyframes play, 6 dB off; overtone 3 was never counted.
        let m = Measures {
            gain_db: 0.0,
            overtones_db: 10.0 / 3.0,
            overtone_errors: vec![(10.0, 10), (30.0, 10), (0.0, 0), (60.0, 10)],
            tables_top: 4,
            overtones_in_tables_db: 10.0 / 3.0,
            level_db: 0.0,
            level_errors: Vec::new(),
            pitch_cents: 0.0,
            vibrato: (None, None),
            noise_db: 0.0,
            noise_short_db: 0.0,
            noise_bands: Vec::new(),
        };
        let split = OvertoneSplit::of(&m, &[0, 1]);
        assert_eq!((split.partials, split.keyframes), ((40.0, 20), (60.0, 10)));
        assert_eq!(split.keyframe_overtones, 1);
        // As a string stretched by 4e-4, overtone 4 lies 5.5 cents sharp of its harmonic
        // place, where the keyframes play it; under the 3rd there are only partials.
        let stretched = Tracking::Harmonic { stretch: 4e-4 };
        let (k, off) = out_of_tune(&m, &[0, 1], &stretched, usize::MAX).unwrap();
        assert_eq!(k, 4);
        assert!((off - 5.5).abs() < 0.05, "{off}");
        assert_eq!(out_of_tune(&m, &[0, 1], &stretched, 3), None);
        let harmonic = Tracking::Harmonic { stretch: 0.0 };
        assert_eq!(out_of_tune(&m, &[0, 1], &harmonic, usize::MAX), None);
        // Stretched by 2e-3, overtones 2 to 4 all lie 5 cents or more off: the highest the
        // keyframes play and the measure counted is named, never a partial or the 3rd.
        let stiff = Tracking::Harmonic { stretch: 2e-3 };
        assert_eq!(out_of_tune(&m, &[0], &stiff, usize::MAX).unwrap().0, 4);
        assert_eq!(out_of_tune(&m, &[0, 3], &stiff, usize::MAX).unwrap().0, 2);
        assert_eq!(out_of_tune(&m, &[0, 1, 3], &stiff, usize::MAX), None);
        assert_eq!(split.share(split.keyframes), 60.0);
        assert_eq!(split.mean(split.partials), 2.0);
    }

    #[test]
    fn a_level_miss_is_split_between_the_start_the_second_half_and_its_wavering() {
        // A frame each 0.125 s from 0 to 1.25 s: 4 dB quiet then 2 dB quiet over the first
        // 0.2 s, 1 dB loud over the second half, 0 between.
        let errors: Vec<(f32, f32)> = (0..11)
            .map(|i| {
                let e = match i {
                    0 => -4.0,
                    1 => -2.0,
                    5.. => 1.0,
                    _ => 0.0,
                };
                (0.125 * i as f32, e)
            })
            .collect();
        let split = LevelSplit::of(&errors);
        // 6 of the 12 dB summed lie in the start, 6 in the second half.
        assert!((split.head.0 - 50.0).abs() < 1e-3, "{:?}", split.head);
        assert!((split.head.1 + 3.0).abs() < 1e-6, "{:?}", split.head);
        assert!((split.late.0 - 50.0).abs() < 1e-3, "{:?}", split.late);
        assert!((split.late.1 - 1.0).abs() < 1e-6, "{:?}", split.late);
        // Steps of 2, 2, 0, 0, 1 and five of 0, over 10 steps.
        assert!((split.wavers_db - 0.5).abs() < 1e-6, "{}", split.wavers_db);
    }
}
