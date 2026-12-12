//! Legato and quicker attacks (T6.5, #146): joined notes carry the voice on, and a note's
//! onset plays in its attack time.

mod common;

use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{Instrument, InstrumentBaker, Sound, Zone};
use synth_core::offline::Offline;
use synth_core::song::{Note, Project};

const SR: f32 = 48_000.0;

fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap();
    Envelope::new(curve, sustain).unwrap()
}

/// A sine that swells to `level` over 0.3 s, holds it, and fades over 0.1 s when let go.
fn swelling(level: f32) -> Sound {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    sound.amp = envelope(
        &[(0.0, 0.0), (0.3, level), (0.4, 0.0)],
        Some(Sustain::Point(1)),
    );
    sound
}

fn legato(mut inst: Instrument, glide: f32) -> Instrument {
    inst.voice.legato = true;
    inst.voice.glide = glide;
    inst
}

fn offline(inst: &Instrument) -> Offline {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(inst)),
    });
    offline
}

/// The left channel of the next `seconds` of `offline`'s output.
fn render(offline: &mut Offline, seconds: f32) -> Vec<f32> {
    let out = offline.render(at(seconds));
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

fn at(seconds: f32) -> usize {
    (seconds * SR).round() as usize
}

/// `inst` playing `notes` (start tick, length in ticks, key, velocity) as a song, for
/// `seconds`.
fn song(inst: &Instrument, notes: &[(u32, u32, u8, f32)], seconds: f32) -> Vec<f32> {
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    for &(start, len, key, vel) in notes {
        track
            .add_note(Note {
                start,
                len,
                key,
                vel,
            })
            .unwrap();
    }
    let mut offline = offline(inst);
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::Play);
    render(&mut offline, seconds)
}

/// A sine's amplitude over 10 ms from `from` seconds: its highest sample there, which is
/// exact whatever its pitch, as the window holds a whole cycle.
fn amplitude(out: &[f32], from: f32) -> f32 {
    out[at(from)..at(from + 0.01)]
        .iter()
        .fold(0.0, |m, s| m.max(s.abs()))
}

/// The highest and lowest amplitude in 10 ms windows from `from` to `to` seconds.
fn amplitude_range(out: &[f32], from: f32, to: f32) -> (f32, f32) {
    let windows = ((to - from) / 0.005) as usize;
    (0..windows)
        .map(|i| amplitude(out, from + 0.005 * i as f32))
        .fold((f32::MIN, f32::MAX), |(hi, lo), a| (hi.max(a), lo.min(a)))
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

#[test]
fn touching_and_overlapping_legato_notes_carry_on_without_a_new_attack() {
    let inst = legato(Instrument::new("Swell", swelling(1.0)), 0.05);
    // Touching at 0.5 s, then the third starts at 0.95 s while the second sounds.
    let notes = [(0, 960, 60, 0.8), (960, 960, 64, 0.8), (1824, 960, 62, 0.8)];
    let mut offline = offline(&inst);
    let mut project = Project::default();
    for &(start, len, key, vel) in &notes {
        let note = Note {
            start,
            len,
            key,
            vel,
        };
        project.track_mut(0).unwrap().add_note(note).unwrap();
    }
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::Play);
    let mut out = render(&mut offline, 0.52);
    assert_eq!(offline.active_voices(), 1, "one note at a time");
    out.extend(render(&mut offline, 0.98));
    assert_eq!(offline.active_voices(), 1, "one note at a time");
    // From the end of the first note's swell to the end of the third note, the level
    // never moves: no release, no new attack.
    let held = amplitude(&out, 0.32);
    let (hi, lo) = amplitude_range(&out, 0.32, 1.4);
    assert!(
        db(hi / held) < 0.3 && db(lo / held) > -0.3,
        "{hi} {lo} around {held}"
    );
    // Each note glides to its pitch within the 50 ms glide and is there after it.
    let freq = |from: f32, to: f32| common::zero_crossing_frequency(&out[at(from)..at(to)], SR);
    for (join, from, to) in [(0.5, 60, 64), (0.95, 64, 62)] {
        let gliding = freq(join + 0.01, join + 0.04);
        let (lo, hi) = (
            key_freq(from).min(key_freq(to)),
            key_freq(from).max(key_freq(to)),
        );
        assert!(
            gliding > lo + 1.0 && gliding < hi - 1.0,
            "{gliding} Hz gliding"
        );
        let there = freq(join + 0.05, join + 0.2);
        assert!(
            (there - key_freq(to)).abs() < 0.2,
            "{there} Hz for key {to}"
        );
    }
}

#[test]
fn a_legato_note_after_a_gap_plays_as_without_legato() {
    let plain = Instrument::new("Swell", swelling(1.0));
    let joined = legato(plain.clone(), 0.05);
    // A gap of a tick (25 samples), the first note ending within the engine's last block
    // before the second starts; then a gap of a tenth of a second.
    let notes = [(0, 767, 60, 0.8), (768, 768, 64, 0.5), (1736, 400, 67, 1.0)];
    let without = song(&plain, &notes, 1.5);
    let with = song(&joined, &notes, 1.5);
    assert!(
        without
            .iter()
            .zip(&with)
            .all(|(a, b)| a.to_bits() == b.to_bits())
    );
}

#[test]
fn letting_go_of_the_newer_of_two_held_keys_goes_back_to_the_older() {
    let inst = legato(Instrument::new("Swell", swelling(1.0)), 0.05);
    let mut offline = offline(&inst);
    let on = |key| Command::NoteOn {
        slot: 0,
        key,
        vel: 0.8,
    };
    offline.send(on(60));
    let mut out = render(&mut offline, 0.4);
    offline.send(on(67));
    out.extend(render(&mut offline, 0.3));
    offline.send(Command::NoteOff { key: 67 });
    out.extend(render(&mut offline, 0.3));
    assert_eq!(offline.active_voices(), 1);
    let freq = |out: &[f32], from: f32| {
        common::zero_crossing_frequency(&out[at(from)..at(from + 0.2)], SR)
    };
    assert!((freq(&out, 0.48) - key_freq(67)).abs() < 0.2);
    assert!(
        (freq(&out, 0.78) - key_freq(60)).abs() < 0.2,
        "{} Hz",
        freq(&out, 0.78)
    );
    let held = amplitude(&out, 0.32);
    let (hi, lo) = amplitude_range(&out, 0.32, 0.98);
    assert!(
        db(hi / held) < 0.3 && db(lo / held) > -0.3,
        "{hi} {lo} around {held}"
    );
    // Letting go of the older key while the newer is held changes nothing.
    offline.send(on(67));
    out.extend(render(&mut offline, 0.3));
    offline.send(Command::NoteOff { key: 60 });
    out.extend(render(&mut offline, 0.3));
    assert!((freq(&out, 1.35) - key_freq(67)).abs() < 0.2);
    assert!(db(amplitude(&out, 1.45) / held).abs() < 0.3);
    // Letting go of the last key releases the note.
    offline.send(Command::NoteOff { key: 67 });
    let tail = render(&mut offline, 0.2);
    assert!(tail[at(0.15)..].iter().all(|s| s.abs() < 1e-4));
}

#[test]
fn a_legato_note_in_another_zone_crossfades_into_that_zones_sustain() {
    // The upper zone swells to half the level: a note joining it settles there at once.
    let zone = |keys: (u8, u8), root, level| Zone {
        keys,
        root,
        ..Zone::everywhere(swelling(level))
    };
    let zones = vec![zone((0, 63), 60, 1.0), zone((64, 127), 64, 0.5)];
    let inst = legato(Instrument::from_zones("Two", zones).unwrap(), 0.0);
    let out = song(&inst, &[(0, 960, 60, 1.0), (960, 960, 64, 1.0)], 1.0);
    let (low, high) = (amplitude(&out, 0.4), amplitude(&out, 0.56));
    assert!(db(high / low * 2.0).abs() < 0.3, "{low} then {high}");
    // On the way, the level moves straight from one zone's to the other's.
    let (hi, lo) = amplitude_range(&out, 0.4, 0.6);
    assert!(hi < low * 1.02 && lo > high * 0.98, "{hi} {lo}");
    let freq = common::zero_crossing_frequency(&out[at(0.51)..at(0.7)], SR);
    assert!((freq - key_freq(64)).abs() < 0.2, "{freq} Hz");
}

#[test]
fn a_legato_glide_into_another_zone_starts_from_the_pitch_heard() {
    // The lower zone holds its pitch a semitone up, so its C4 sounds as C♯4: the glide
    // into the upper zone starts there, not at C4.
    let zone = |keys: (u8, u8), root, semitones| {
        let mut sound = swelling(1.0);
        sound.pitch = envelope(
            &[(0.0, semitones), (0.3, semitones)],
            Some(Sustain::Point(1)),
        );
        Zone {
            keys,
            root,
            ..Zone::everywhere(sound)
        }
    };
    let zones = vec![zone((0, 63), 60, 1.0), zone((64, 127), 64, 0.0)];
    let inst = legato(Instrument::from_zones("Two", zones).unwrap(), 1.0);
    let out = song(&inst, &[(0, 960, 60, 1.0), (960, 960, 64, 1.0)], 0.7);
    let freq = |from: f32, to: f32| common::zero_crossing_frequency(&out[at(from)..at(to)], SR);
    let before = freq(0.3, 0.5);
    assert!((before - key_freq(61)).abs() < 0.2, "{before} Hz");
    // Once the lower zone has faded out, 50 to 100 ms into the 1 s glide from C♯4 to E4.
    let expected = key_freq(60) * ((1.0 + 3.0 * 0.075) / 12.0_f64).exp2();
    let heard = freq(0.55, 0.6);
    assert!((heard - expected).abs() < 1.0, "{heard} Hz for {expected}");
}

#[test]
fn a_legato_note_joining_at_a_velocity_near_0_stays_under_the_note_it_joins() {
    // A file may hold a velocity far under MIDI's softest (1/127), which the app never
    // sets: the level the join carried over overflowed into NaN, which played as a burst
    // at full scale.
    let mut inst = legato(Instrument::new("Swell", swelling(1.0)), 0.05);
    inst.voice.velocity_curve = 4.0;
    let out = song(&inst, &[(0, 960, 60, 1.0), (960, 960, 62, 1e-20)], 1.2);
    let held = amplitude(&out, 0.4);
    let after = out[at(0.5)..].iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(out.iter().all(|s| s.is_finite()));
    assert!(
        after <= held * 1.01,
        "{after} after the join, {held} before"
    );
}

#[test]
fn a_legato_note_on_the_same_key_plays_afresh() {
    // Touching notes on one key would otherwise join into one long note.
    let inst = legato(Instrument::new("Swell", swelling(1.0)), 0.05);
    let out = song(&inst, &[(0, 960, 60, 1.0), (960, 960, 60, 1.0)], 1.0);
    let held = amplitude(&out, 0.4);
    // The first lets go over 0.1 s as the second swells in over 0.3 s, from the start.
    let swelling_in = amplitude(&out, 0.65);
    assert!(swelling_in < 0.75 * held, "{swelling_in} for {held}");
    assert!(db(amplitude(&out, 0.85) / held).abs() < 0.3);
}

/// When `out` first comes within 3 dB of its level from 1.5 s on, in seconds: its first
/// sample that loud, at most half a cycle late.
fn onset(out: &[f32]) -> f32 {
    let held = amplitude(out, 1.5);
    let near = held * 10.0_f32.powf(-3.0 / 20.0);
    out.iter().position(|s| s.abs() >= near).unwrap() as f32 / SR
}

#[test]
fn a_notes_onset_plays_in_its_attack_time_by_velocity() {
    // A second's swell, its onset (to within 3 dB) at 0.708 s, and a pitch envelope that
    // falls a semitone to the key by 0.7 s, within the onset.
    let mut sound = swelling(1.0);
    sound.amp = envelope(
        &[(0.0, 0.0), (1.0, 1.0), (1.1, 0.0)],
        Some(Sustain::Point(1)),
    );
    sound.pitch = envelope(&[(0.0, 1.0), (0.7, 0.0), (1.0, 0.0)], None);
    let mut inst = Instrument::new("Slow", sound);
    inst.voice.attack = 0.05;
    for (vel, target) in [
        (1.0, 0.05),
        (1.0 / 127.0, 0.05 * (1.0 + 4.0 * 126.0 / 127.0)),
    ] {
        let out = song(&inst, &[(0, 4000, 69, vel)], 1.8);
        let took = onset(&out);
        assert!(
            (took / target - 1.0).abs() < 0.1,
            "vel {vel}: {took} s for {target} s"
        );
        // The pitch envelope plays as quickly: the key's pitch just after the onset.
        let after = target + 0.01;
        let freq = common::zero_crossing_frequency(&out[at(after)..at(after + 0.1)], SR);
        assert!((freq - 440.0).abs() < 0.5, "vel {vel}: {freq} Hz");
    }
    // An onset already quicker than the attack plays as recorded.
    let mut quick = Instrument::new("Quick", swelling(1.0));
    quick.voice.attack = 0.4;
    let mut recorded = quick.clone();
    recorded.voice.attack = 0.0;
    let notes = [(0, 1000, 60, 1.0)];
    let (a, b) = (song(&quick, &notes, 1.0), song(&recorded, &notes, 1.0));
    assert!(a.iter().zip(&b).all(|(a, b)| a.to_bits() == b.to_bits()));
}
