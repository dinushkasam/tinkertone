//! Checking a fitted zone through the engine (MVP design §5.2, step 7): rendering its
//! note at the recording's key, velocity and sample rate, comparing the render with the
//! recording by the measures and targets of §5.3, and measuring how seamlessly a sustain
//! loop joins.

use std::sync::Arc;

use synth_core::engine::Command;
use synth_core::instrument::{Instrument, InstrumentBaker, VoiceSettings, Zone};
use synth_core::offline::Offline;

use crate::analysis::{Note, RANGE_DB, median};
use crate::fit::unit;
use crate::measure::Measures;
use crate::pitch;
use crate::sound::Loop;

/// Overtone levels: mean difference, dB, for sustained notes (MVP design §5.3)...
pub const OVERTONES_DB: f32 = 3.0;
/// ...and for decaying pitched ones (rung, played once, or with partials): set in T7.4 and
/// agreed on 2026-12-01 (MVP design §5.3, Decaying pitched notes).
pub const DECAYING_OVERTONES_DB: f32 = 3.0;
/// ...and for unpitched ones, a drum's modes.
pub const UNPITCHED_OVERTONES_DB: f32 = 4.0;
/// Loudness over time: mean difference, dB.
pub const LEVEL_DB: f32 = 1.0;
/// Pitch over the sustain, cents.
pub const PITCH_CENTS: f32 = 2.0;
/// Vibrato rate and depth, relative to the recording's.
pub const VIBRATO_RATE: f32 = 0.10;
pub const VIBRATO_DEPTH: f32 = 0.20;
/// Noise band levels: mean difference by octave, dB...
pub const NOISE_DB: f32 = 2.0;
/// ...and for decaying pitched notes, whose pick or hammer noise is a burst the analysis
/// windows smear: set in T7.4 and agreed on 2026-12-01 (MVP design §5.3).
pub const DECAYING_NOISE_DB: f32 = 4.0;
/// Balance: how much louder or quieter a zone plays against the other zones of its layer
/// than its recording does against theirs, dB: set in T7.5 and agreed on 2026-12-01 (MVP
/// design §5.3), as close as loudness over time.
pub const BALANCE_DB: f32 = 1.0;
/// Levels: how far a layer's step under the next louder one, or the top layer's peak, as
/// played, lies from what was set for it, dB: as the balance.
pub const LEVELS_DB: f32 = 1.0;
/// A zone's peak is taken over its note's first 2 s: a bowed or blown note can swell for
/// over a second (the Iowa flute's ff G4 peaks at 1.3 s).
pub const PEAK_SECONDS: f32 = 2.0;

/// What a render at `velocity` (through velocity¹, as the check plays it) needs added to
/// sound as loud as its recording ([`Measures::gain_db`]), once played at
/// `velocity_curve` as the instrument plays it, dB.
pub fn needed(gain_db: f32, velocity: f32, velocity_curve: f32) -> f32 {
    gain_db - 20.0 * (velocity_curve - 1.0) * velocity.max(1e-6).log10()
}

/// Each zone's balance ([`Check::balance_db`]) from its zones' `(gain_db, velocity,
/// layer)`: what each [`needed`] against the median of its layer's (the layers by any
/// numbering; a kit's by their place under each piece's loudest). Positive: the zone plays
/// too quietly.
pub fn balance(zones: &[(f32, f32, usize)], velocity_curve: f32) -> Vec<f32> {
    let needed: Vec<f32> = zones
        .iter()
        .map(|&(gain_db, velocity, _)| needed(gain_db, velocity, velocity_curve))
        .collect();
    zones
        .iter()
        .zip(&needed)
        .map(|(&(_, _, layer), n)| {
            let of_layer = zones
                .iter()
                .zip(&needed)
                .filter(|((_, _, l), _)| *l == layer);
            n - median(of_layer.map(|(_, n)| *n).collect()).unwrap_or(0.0)
        })
        .collect()
}

/// The peak of `zone` played alone at its root at `velocity` through `voice`, at gain 1,
/// over its first [`PEAK_SECONDS`] at 48 kHz in either channel, dBFS. The zone plays as
/// recorded, without the voice's attack or legato, as the check measures it.
pub fn peak_db(zone: &Zone, voice: VoiceSettings, velocity: f32) -> Result<f32, String> {
    let sample_rate = 48_000.0;
    let mut instrument = alone(zone, zone.root)?;
    instrument.voice = VoiceSettings {
        attack: 0.0,
        legato: false,
        ..voice
    };
    // 20 dB down, clear of the limiter: unison copies can sum over full scale. A boosted
    // zone plays that much quieter again, and its peak is scaled back up.
    let boost = zone.sound.boost;
    instrument.gain = 0.1 / boost;
    let len = (PEAK_SECONDS * sample_rate) as usize;
    let stereo = play(&instrument, zone.root, velocity, sample_rate, None, len);
    let peak = boost * stereo.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    Ok(20.0 * peak.max(1e-9).log10() + 20.0)
}

/// An instrument of `zone` alone, on `key`.
fn alone(zone: &Zone, key: u8) -> Result<Instrument, String> {
    let mut alone = zone.clone();
    alone.keys = (key, key);
    alone.velocities = (0.0, 1.0);
    Instrument::from_zones("Check", vec![alone]).map_err(|e| e.to_string())
}

/// Renders `zone` alone, playing `key` at `velocity` through the engine at `sample_rate`
/// for `len` samples, the key let go after `held` seconds (or never): the left channel
/// (the note plays in the centre), without the limiter's latency, and clear of its
/// ceiling: it plays 36 dB down (a boosted zone that much further), and its render is
/// scaled back up.
pub fn render(
    zone: &Zone,
    key: u8,
    velocity: f32,
    sample_rate: f32,
    held: Option<f32>,
    len: usize,
) -> Result<Vec<f32>, String> {
    let mut instrument = alone(zone, key)?;
    // 36 dB down, then back up (exactly for an unboosted zone, by a power of two): a zone
    // whose noise bands' gains pass 1, or that is boosted, can sum over full scale, which
    // the limiter would hold down.
    let down = 64.0 * zone.sound.boost;
    instrument.gain /= down;
    let stereo = play(&instrument, key, velocity, sample_rate, held, len);
    Ok(stereo
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[l, _]| down * l)
        .collect())
}

/// Plays `key` on `instrument` at `velocity` through the engine at `sample_rate` for `len`
/// samples, the key let go after `held` seconds (or never): interleaved stereo, without
/// the limiter's latency.
fn play(
    instrument: &Instrument,
    key: u8,
    velocity: f32,
    sample_rate: f32,
    held: Option<f32>,
    len: usize,
) -> Vec<f32> {
    let mut offline = Offline::new(sample_rate);
    let latency = offline.latency();
    let inst = Arc::new(InstrumentBaker::new().bake(instrument));
    offline.send(Command::SetInstrument { slot: 0, inst });
    offline.send(Command::NoteOn {
        slot: 0,
        key,
        vel: velocity,
    });
    let total = len + latency;
    let down = held.map_or(total, |h| {
        ((h * sample_rate).round() as usize + latency).min(total)
    });
    let mut stereo = offline.render(down);
    if down < total {
        offline.send(Command::NoteOff { key });
        stereo.extend(offline.render(total - down));
    }
    stereo.split_off(2 * latency)
}

/// How long `rendered` takes to come within 20 dB of its loudest sample, ms: the time from
/// its key to its 1 ms block that first does (#174).
pub fn onset_ms(rendered: &[f32], sample_rate: f32) -> f32 {
    let block = ((sample_rate / 1000.0) as usize).max(1);
    let peak = rendered.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let first = (rendered.chunks(block))
        .position(|b| b.iter().any(|s| s.abs() >= 0.1 * peak))
        .unwrap_or(0);
    1000.0 * (first * block) as f32 / sample_rate
}

/// A measure of §5.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Overtones,
    Level,
    Pitch,
    VibratoRate,
    VibratoDepth,
    Noise,
    Balance,
}

/// A render's measures against its recording, and the targets they are held to.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub measures: Measures,
    /// Whether the note decays (rings, plays once or has partials), which sets the
    /// overtone and noise targets.
    pub decaying: bool,
    /// Whether the note is unpitched, a drum's, which sets the overtone and noise targets.
    pub unpitched: bool,
    /// The zone's [`balance`] against the other zones of its layer, dB (NaN until every
    /// zone is checked).
    pub balance_db: f32,
}

impl Check {
    /// The overtone target for this note, dB.
    pub fn overtones_target(&self) -> f32 {
        if self.unpitched {
            UNPITCHED_OVERTONES_DB
        } else if self.decaying {
            DECAYING_OVERTONES_DB
        } else {
            OVERTONES_DB
        }
    }

    /// Whether the overtones meet their target.
    pub fn overtones_met(&self) -> bool {
        self.measures.overtones_db <= self.overtones_target()
    }

    /// The noise target for this note, dB.
    pub fn noise_target(&self) -> f32 {
        if self.decaying && !self.unpitched {
            DECAYING_NOISE_DB
        } else {
            NOISE_DB
        }
    }

    /// The measures that miss their targets. Measures that don't apply (no pitch, no
    /// vibrato in either, no noise) don't miss; vibrato the render lacks or adds does.
    pub fn misses(&self) -> Vec<Measure> {
        let m = &self.measures;
        let over = |value: f32, target: f32| !value.is_nan() && value > target;
        let mut misses = Vec::new();
        if !self.overtones_met() {
            misses.push(Measure::Overtones);
        }
        if over(m.level_db, LEVEL_DB) {
            misses.push(Measure::Level);
        }
        if over(m.pitch_cents.abs(), PITCH_CENTS) {
            misses.push(Measure::Pitch);
        }
        match m.vibrato {
            (Some(_), Some(_)) => {
                if over(m.vibrato_rate_error().unwrap_or(0.0), VIBRATO_RATE) {
                    misses.push(Measure::VibratoRate);
                }
                if over(m.vibrato_depth_error().unwrap_or(0.0), VIBRATO_DEPTH) {
                    misses.push(Measure::VibratoDepth);
                }
            }
            (None, None) => {}
            _ => misses.extend([Measure::VibratoRate, Measure::VibratoDepth]),
        }
        if over(m.noise_db, self.noise_target()) {
            misses.push(Measure::Noise);
        }
        if over(self.balance_db.abs(), BALANCE_DB) {
            misses.push(Measure::Balance);
        }
        misses
    }

    /// How far its worst measure lies past its target, relative to the target: 0 when all
    /// meet theirs. The zone plays `short_db` short of the level the build wants for it,
    /// judged against the balance target (its balance isn't measured yet); vibrato the
    /// render lacks or adds is 100 % off.
    pub fn worst_miss(&self, short_db: f32) -> f32 {
        let m = &self.measures;
        let (rate, depth) = match m.vibrato {
            (None, None) => (f32::NAN, f32::NAN),
            _ => (
                m.vibrato_rate_error().unwrap_or(1.0),
                m.vibrato_depth_error().unwrap_or(1.0),
            ),
        };
        [
            (m.overtones_db, self.overtones_target()),
            (m.level_db, LEVEL_DB),
            (m.pitch_cents.abs(), PITCH_CENTS),
            (rate, VIBRATO_RATE),
            (depth, VIBRATO_DEPTH),
            (m.noise_db, self.noise_target()),
            (short_db, BALANCE_DB),
        ]
        .into_iter()
        // A measure that doesn't apply is NaN, which `max` passes over.
        .fold(0.0, |worst, (value, target)| {
            worst.max((value - target) / target)
        })
    }

    /// §5.3's target for `measure`.
    pub fn target(&self, measure: Measure) -> f32 {
        match measure {
            Measure::Overtones => self.overtones_target(),
            Measure::Level => LEVEL_DB,
            Measure::Pitch => PITCH_CENTS,
            Measure::VibratoRate => VIBRATO_RATE,
            Measure::VibratoDepth => VIBRATO_DEPTH,
            Measure::Noise => self.noise_target(),
            Measure::Balance => BALANCE_DB,
        }
    }

    /// The zone's own target for `measure` where its ceiling (the recording resynthesised
    /// outside the engine, `resynth::ceiling`) misses §5.3's too: the ceiling's value, as no
    /// fit within the engine's model is known to come closer (#162).
    pub fn own_target(&self, ceiling: &Measures, measure: Measure) -> Option<f32> {
        let reached = value(ceiling, measure)?;
        (reached > self.target(measure)).then_some(reached)
    }

    /// [`Check::misses`], each measure held to the zone's own target where it has one.
    pub fn misses_against(&self, ceiling: &Measures) -> Vec<Measure> {
        (self.misses().into_iter())
            .filter(|&measure| {
                let own = self.own_target(ceiling, measure);
                !own.zip(value(&self.measures, measure))
                    .is_some_and(|(own, v)| v <= own)
            })
            .collect()
    }
}

/// `m`'s value for `measure`, as its target holds it: none where it doesn't apply (vibrato
/// one of the two lacks, or the balance, which the build measures across zones).
fn value(m: &Measures, measure: Measure) -> Option<f32> {
    let v = match measure {
        Measure::Overtones => m.overtones_db,
        Measure::Level => m.level_db,
        Measure::Pitch => m.pitch_cents.abs(),
        Measure::VibratoRate => m.vibrato_rate_error()?,
        Measure::VibratoDepth => m.vibrato_depth_error()?,
        Measure::Noise => m.noise_db,
        Measure::Balance => return None,
    };
    (!v.is_nan()).then_some(v)
}

/// How much a render changes across one frame: in level (dB), pitch (cents) and the
/// overtones' shape (mean difference in dB over those within [`RANGE_DB`] of the
/// strongest, each frame scaled to unit power) from the frame before it to the frame
/// after; and how much the pitch turns there (the change in its slope over two frames
/// either side, cents), which shows a vibrato's cycle cut short or reversed even where
/// the pitch itself joins up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub level_db: f32,
    pub pitch_cents: f32,
    pub overtones_db: f32,
    pub turn_cents: f32,
}

impl Change {
    /// The larger of each part.
    fn max(self, other: Change) -> Change {
        Change {
            level_db: self.level_db.max(other.level_db),
            pitch_cents: self.pitch_cents.max(other.pitch_cents),
            overtones_db: self.overtones_db.max(other.overtones_db),
            turn_cents: self.turn_cents.max(other.turn_cents),
        }
    }

    /// Whether no part is larger than `other`'s, or than [`UNHEARD`]'s.
    fn within(self, other: Change) -> bool {
        let other = other.max(UNHEARD);
        self.level_db <= other.level_db
            && self.pitch_cents <= other.pitch_cents
            && self.overtones_db <= other.overtones_db
            && self.turn_cents <= other.turn_cents
    }
}

/// Changes across a frame this small are too small to hear, whatever the loop does by
/// itself: a loop that barely moves would otherwise call a join a seam over a thousandth
/// of a dB.
pub const UNHEARD: Change = Change {
    level_db: 0.1,
    pitch_cents: 1.0,
    overtones_db: 0.1,
    turn_cents: 1.0,
};

/// A sustain loop's join, measured on a render held through several wraps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Join {
    /// The largest change across a wrap.
    pub at_wraps: Change,
    /// The largest change across a frame inside the loop, on its first pass: how much
    /// the loop moves by itself.
    pub within: Change,
}

impl Join {
    /// Whether the loop joins seamlessly: no wrap changes the sound more than the loop
    /// does by itself across a frame (or than [`UNHEARD`]), in level, pitch, the pitch's
    /// turn or overtones.
    pub fn seamless(&self) -> bool {
        self.at_wraps.within(self.within)
    }
}

/// Renders `zone` (whose note `note` is, and whose sound loops over `looped`) playing
/// `key` at `velocity`, held through `wraps` wraps of the loop, and measures the joins.
pub fn measure_join(
    note: &Note,
    zone: &Zone,
    key: u8,
    velocity: f32,
    looped: &Loop,
    wraps: usize,
) -> Result<Join, String> {
    let sr = note.sample_rate;
    let held = looped.end + wraps as f32 * looped.len() + 0.05;
    let len = ((held + 0.1) * sr) as usize;
    let rendered = render(zone, key, velocity, sr, Some(held), len)?;
    let measured = note.measure_render(&rendered);
    let fr = measured.frame_rate();
    let frames = measured.levels_db.len();
    let change = |j: usize| -> Option<Change> {
        if j < 2 || j + 2 >= frames {
            return None;
        }
        let (a, b) = (j - 1, j + 1);
        let cents = |x: usize, y: usize| match (measured.f0[x], measured.f0[y]) {
            (Some(x), Some(y)) => Some(pitch::cents(y, x)),
            _ => None,
        };
        let turn_cents = match (cents(j - 2, j), cents(j, j + 2)) {
            (Some(before), Some(after)) => (after - before).abs(),
            _ => 0.0,
        };
        Some(Change {
            level_db: (measured.levels_db[b] - measured.levels_db[a]).abs(),
            pitch_cents: cents(a, b).map_or(0.0, f32::abs),
            overtones_db: shape_change(&measured.overtones.amps[a], &measured.overtones.amps[b]),
            turn_cents,
        })
    };
    let within = (looped.start_frame + 2..looped.end_frame - 1)
        .filter_map(change)
        .fold(Change::default(), Change::max);
    let at_wraps = (0..wraps)
        .map(|i| ((looped.end + i as f32 * looped.len()) * fr).round() as usize)
        .filter_map(change)
        .fold(Change::default(), Change::max);
    Ok(Join { at_wraps, within })
}

/// The mean difference in dB between two frames' overtones, each scaled to unit power,
/// over those within [`RANGE_DB`] of the first's strongest.
fn shape_change(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (unit(a), unit(b));
    let strongest = a.iter().copied().fold(0.0_f32, f32::max);
    let keep = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
    let diffs: Vec<f32> = a
        .iter()
        .zip(&b)
        .filter(|&(&x, _)| x >= keep && x > 0.0)
        .map(|(&x, &y)| (20.0 * (y.max(1e-12) / x).log10()).abs())
        .collect();
    diffs.iter().sum::<f32>() / diffs.len().max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decaying_pitched_notes_are_held_to_their_own_noise_target() {
        let check = |decaying, unpitched| Check {
            measures: Measures {
                gain_db: 0.0,
                overtones_db: 3.5,
                overtone_errors: Vec::new(),
                tables_top: 0,
                overtones_in_tables_db: 3.5,
                level_db: 0.0,
                level_errors: Vec::new(),
                pitch_cents: 0.0,
                vibrato: (None, None),
                noise_db: 3.5,
                noise_short_db: 0.0,
                noise_bands: Vec::new(),
            },
            decaying,
            unpitched,
            balance_db: f32::NAN,
        };
        // A plucked string: overtones as a sustained note's, noise looser.
        assert_eq!(check(true, false).misses(), [Measure::Overtones]);
        assert_eq!(
            check(false, false).misses(),
            [Measure::Overtones, Measure::Noise]
        );
        // A drum keeps the drums' targets.
        assert_eq!(check(true, true).misses(), [Measure::Noise]);
    }

    #[test]
    fn a_zone_whose_ceiling_misses_too_is_held_to_the_ceiling() {
        let measures = |noise_db, pitch_cents| Measures {
            gain_db: 0.0,
            overtones_db: 1.0,
            overtone_errors: Vec::new(),
            tables_top: 0,
            overtones_in_tables_db: 1.0,
            level_db: 0.0,
            level_errors: Vec::new(),
            pitch_cents,
            vibrato: (None, None),
            noise_db,
            noise_short_db: 0.0,
            noise_bands: Vec::new(),
        };
        // A held note (noise target 2 dB) whose noise plays 2.5 dB off, out of balance.
        let check = Check {
            measures: measures(2.5, 0.0),
            decaying: false,
            unpitched: false,
            balance_db: 3.0,
        };
        // Its ceiling misses the noise too, at 2.9 dB: the zone is held to that and meets it.
        // The balance has no ceiling, so it misses as before.
        let ceiling = measures(2.9, 0.0);
        assert_eq!(check.own_target(&ceiling, Measure::Noise), Some(2.9));
        assert_eq!(check.misses_against(&ceiling), [Measure::Balance]);
        // A ceiling meeting the target holds the zone to it; one missing it by less than
        // the zone does still leaves the zone missing.
        for ceiling in [measures(1.5, 0.0), measures(2.4, 0.0)] {
            assert_eq!(
                check.misses_against(&ceiling),
                [Measure::Noise, Measure::Balance]
            );
        }
        // Pitch: a ceiling 5.3 cents off holds a zone 3.8 cents off to it.
        let flat = Check {
            measures: measures(0.0, -3.8),
            ..check.clone()
        };
        assert_eq!(flat.misses(), [Measure::Pitch, Measure::Balance]);
        assert_eq!(
            flat.misses_against(&measures(0.0, -5.3)),
            [Measure::Balance]
        );
    }

    #[test]
    fn a_zone_quieter_than_its_recording_against_its_layer_is_out_of_balance() {
        // Three zones played at velocity 0.5 need 10, 10 and 13 dB to sound as recorded:
        // the third plays 3 dB too quietly.
        let b = balance(&[(10.0, 0.5, 0), (10.0, 0.5, 0), (13.0, 0.5, 0)], 1.0);
        assert_eq!(b, [0.0, 0.0, 3.0]);
        // Each layer against its own median: a soft layer as a whole playing 10 dB
        // quieter than the loud one is no zone out of balance.
        let b = balance(
            &[
                (10.0, 0.9, 0),
                (12.0, 0.9, 0),
                (0.0, 0.3, 1),
                (-1.0, 0.3, 1),
            ],
            1.0,
        );
        assert_eq!(b, [-1.0, 1.0, 0.5, -0.5]);
        // Two pieces of a kit, each its loudest layer, at velocities 1 and 0.25 (12 dB
        // down) with recordings as far apart, need the same at velocity¹; played at the
        // instrument's curve 2 the second is 12 dB quieter still.
        let b = balance(&[(0.0, 1.0, 0), (0.0, 0.25, 0), (0.0, 1.0, 0)], 2.0);
        assert!((b[1] - 12.04).abs() < 0.01, "{b:?}");
        let check = Check {
            measures: Measures {
                gain_db: 0.0,
                overtones_db: 0.0,
                overtone_errors: Vec::new(),
                tables_top: 0,
                overtones_in_tables_db: 0.0,
                level_db: 0.0,
                level_errors: Vec::new(),
                pitch_cents: 0.0,
                vibrato: (None, None),
                noise_db: 0.0,
                noise_short_db: 0.0,
                noise_bands: Vec::new(),
            },
            decaying: false,
            unpitched: false,
            balance_db: -1.5,
        };
        assert_eq!(check.misses(), [Measure::Balance]);
    }

    #[test]
    fn a_checks_worst_miss_is_the_measure_furthest_past_its_target_relative_to_it() {
        let check = |vibrato| Check {
            measures: Measures {
                gain_db: 0.0,
                overtones_db: 4.5,
                overtone_errors: Vec::new(),
                tables_top: 0,
                overtones_in_tables_db: 4.5,
                level_db: 0.5,
                level_errors: Vec::new(),
                pitch_cents: -3.0,
                vibrato,
                noise_db: f32::NAN,
                noise_short_db: 0.0,
                noise_bands: Vec::new(),
            },
            decaying: true,
            unpitched: false,
            balance_db: f32::NAN,
        };
        // Overtones 1.5 dB and pitch 1 cent past their targets, half of each; the noise
        // unmeasured.
        assert_eq!(check((None, None)).worst_miss(0.0), 0.5);
        // 4 dB short of its level: three times the balance target past it.
        assert_eq!(check((None, None)).worst_miss(4.0), 3.0);
        // Vibrato the render lacks is 100 % off: the rate nine times its target past it.
        let vibrato = crate::pitch::Vibrato {
            rate_hz: 5.0,
            depth_cents: 20.0,
        };
        assert!((check((Some(vibrato), None)).worst_miss(0.0) - 9.0).abs() < 1e-5);
    }
}
