//! The voice follows the instrument's envelopes: pitch, morph and amp (T1.3).

mod common;

use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{BakedInstrument, Instrument, InstrumentBaker, Sound};
use synth_core::offline::Offline;
use synth_core::wave::Harmonics;

const SR: f32 = 48_000.0;

fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap();
    Envelope::new(curve, sustain).unwrap()
}

/// Init's sound with a sine as its only keyframe.
fn sine() -> Sound {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    sound
}

fn baked(sound: &Sound) -> Arc<BakedInstrument> {
    let instrument = Instrument::new("Sine", sound.clone());
    Arc::new(InstrumentBaker::new().bake(&instrument))
}

fn start(sound: &Sound, key: u8) -> Offline {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: baked(sound),
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key,
        vel: 1.0,
    });
    offline
}

/// The left channel of `seconds` of `offline`'s output.
fn render(offline: &mut Offline, seconds: f32) -> Vec<f32> {
    let out = offline.render(at(seconds));
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

/// The sample index `seconds` into the note.
fn at(seconds: f32) -> usize {
    (seconds * SR) as usize
}

#[test]
fn a_pitch_envelope_starting_at_plus_12_semitones_plays_an_octave_up() {
    let mut sound = sine();
    sound.pitch = envelope(&[(0.0, 12.0), (0.3, 12.0), (0.3, 0.0), (1.0, 0.0)], None);
    let out = render(&mut start(&sound, 69), 0.8);
    let first = common::zero_crossing_frequency(&out[at(0.05)..at(0.25)], SR);
    let later = common::zero_crossing_frequency(&out[at(0.4)..at(0.75)], SR);
    assert!((first - 880.0).abs() < 0.05, "{first} Hz");
    assert!((later - 440.0).abs() < 0.05, "{later} Hz");
}

#[test]
fn a_note_comes_back_cleanly_after_its_pitch_passes_the_sample_rate() {
    let mut sound = sine();
    // Key 110 is 4.7 kHz: 48 semitones up is 75 kHz, past the 48 kHz sample rate.
    sound.pitch = envelope(&[(0.0, 48.0), (0.3, 48.0), (0.3, 0.0), (0.5, 0.0)], None);
    let out = render(&mut start(&sound, 110), 0.5);
    let peak = |part: &[f32]| part.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert_eq!(
        peak(&out[..at(0.29)]),
        0.0,
        "silent above half the sample rate"
    );
    // Then the sine at Init's gain of 0.5, −3 dB at the centre of the stereo mix.
    let after = peak(&out[at(0.31)..]);
    assert!((after - 0.5 * FRAC_1_SQRT_2).abs() < 0.01, "peak {after}");
}

#[test]
fn morphing_from_a_sine_to_a_square_brings_in_its_odd_harmonics() {
    let mut sound = sine();
    sound.push_wave(Curve::square()).unwrap();
    sound.morph = envelope(&[(0.0, 0.0), (1.0, 1.0)], None);
    let out = render(&mut start(&sound, 57), 1.0);
    let f0 = key_freq(57);
    let n = 8_192;
    let early = common::harmonic_db(&out[..n], SR, f0, 3);
    let late = common::harmonic_db(&out[at(1.0) - n..at(1.0)], SR, f0, 3);
    assert!(
        early < -25.0 && late > -14.0,
        "3rd harmonic: {early:.1} dB early, {late:.1} dB late"
    );
}

#[test]
fn morphing_between_harmonics_with_shared_phases_moves_each_level_smoothly() {
    let phases = vec![0.0, 1.0, 2.0, -1.5, 0.5];
    let dark = Harmonics::new(vec![1.0, 0.5, 0.2, 0.0, 0.1], phases.clone()).unwrap();
    let bright = Harmonics::new(vec![0.8, 0.6, 0.6, 0.4, 0.1], phases).unwrap();
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = dark.into();
    sound.push_wave(bright).unwrap();
    // Each keyframe alone for 0.25 s, with a 1 s morph between.
    sound.morph = envelope(&[(0.0, 0.0), (0.25, 0.0), (1.25, 1.0)], None);
    let out = render(&mut start(&sound, 57), 1.5);
    let half = 2_048;
    let level = |t: f32, h| {
        let window = &out[at(t) - half..at(t) + half];
        common::harmonic_magnitude(window, SR, key_freq(57), h)
    };
    for h in 1..=5 {
        let (from, to) = (level(0.125, h), level(1.375, h));
        // Sharing phases, the harmonic's amplitude runs straight from one keyframe's to
        // the other's, without dips.
        for step in 1..10 {
            let m = f64::from(step) / 10.0;
            let got = level(0.25 + m as f32, h);
            let expected = from + m * (to - from);
            assert!(
                (got - expected).abs() <= 0.01 * from.max(to),
                "harmonic {h} at morph {m}: {got:.2}, expected {expected:.2}"
            );
        }
    }
}

#[test]
fn the_level_follows_the_amp_envelope() {
    let mut sound = sine();
    sound.amp = envelope(
        &[(0.0, 0.0), (0.2, 1.0), (0.6, 0.5), (0.8, 0.0)],
        Some(Sustain::Point(2)),
    );
    let out = render(&mut start(&sound, 69), 1.0);
    // Init's gain is 0.5, the centre of the stereo mix −3 dB, and a sine peaking at 1 has
    // an RMS of 1/√2.
    let full = 0.5 * f64::from(FRAC_1_SQRT_2) / 2.0_f64.sqrt();
    for (t, expected) in [(0.1, 0.5), (0.2, 1.0), (0.4, 0.75), (0.9, 0.5)] {
        let level = common::rms(&out[at(t) - 480..at(t) + 480]) / full;
        assert!(
            (level - expected).abs() < 0.03,
            "at {t} s: {level:.3}, expected {expected}"
        );
    }
}

#[test]
fn a_sounds_boost_scales_everything_it_plays() {
    let mut sound = sine();
    sound.amp = envelope(
        &[(0.0, 0.0), (0.05, 0.5), (0.1, 0.5)],
        Some(Sustain::Point(2)),
    );
    let quiet = render(&mut start(&sound, 69), 0.3);
    sound.boost = 1.5;
    let loud = render(&mut start(&sound, 69), 0.3);
    for (q, l) in quiet.iter().zip(&loud) {
        assert!((1.5 * q - l).abs() < 1e-6, "{q} {l}");
    }
    assert!(quiet.iter().any(|&q| q.abs() > 0.1));
}

#[test]
fn fine_tables_play_every_harmonic_a_high_note_has_room_for() {
    // G6 (1568 Hz) at 44.1 kHz has room for 14 harmonics; octave tables hold 7.
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::saw().into();
    sound.amp = envelope(&[(0.0, 1.0), (0.1, 1.0)], Some(Sustain::Point(1)));
    let play = |sound: &Sound| {
        let mut offline = Offline::new(44_100.0);
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: baked(sound),
        });
        offline.send(Command::NoteOn {
            slot: 0,
            key: 91,
            vel: 1.0,
        });
        let out = offline.render(16_384);
        out.as_chunks::<2>()
            .0
            .iter()
            .map(|[l, _]| *l)
            .collect::<Vec<f32>>()
    };
    let f0 = key_freq(91);
    let level = |out: &[f32], h| common::harmonic_db(&out[4_096..], 44_100.0, f0, h);
    let coarse = play(&sound);
    sound.fine_tables = true;
    let fine = play(&sound);
    // A saw's harmonic h is 1/h of the fundamental: −22.9 dB at 14.
    assert!(level(&coarse, 14) < -60.0, "{}", level(&coarse, 14));
    assert!(
        (level(&fine, 14) + 22.9).abs() < 1.0,
        "{}",
        level(&fine, 14)
    );
    assert!((level(&fine, 7) - level(&coarse, 7)).abs() < 0.1);
    // And nothing folds back: the 15th, past half the sample rate, would alias to 20.58 kHz.
    let folded = |out: &[f32]| {
        let at = |freq: f64| common::peak(&out[4_096..], 44_100.0, freq, 50.0).1;
        20.0 * (at(44_100.0 - 15.0 * f0) / at(f0)).log10()
    };
    assert!(folded(&fine) < -60.0, "{}", folded(&fine));
}

#[test]
fn a_voice_is_freed_when_its_amp_envelope_ends() {
    let mut sound = sine();
    // A one-shot: no sustain, so the held key does not keep it going.
    sound.amp = envelope(&[(0.0, 1.0), (0.2, 0.0)], None);
    let mut offline = start(&sound, 69);
    render(&mut offline, 0.19);
    assert_eq!(offline.active_voices(), 1);
    render(&mut offline, 0.02);
    assert_eq!(offline.active_voices(), 0);
}

#[test]
fn a_released_one_shot_still_ends_after_switching_to_a_sustained_instrument() {
    let mut one_shot = sine();
    one_shot.amp = envelope(&[(0.0, 1.0), (0.4, 0.0)], None);
    let mut offline = start(&one_shot, 69);
    render(&mut offline, 0.05);
    offline.send(Command::NoteOff { key: 69 });
    render(&mut offline, 0.05);
    // During the tail, the slot gets an instrument that holds at 0.2 s while the key is down.
    let mut sustained = sine();
    sustained.amp = envelope(
        &[(0.0, 0.0), (0.01, 1.0), (0.2, 1.0), (0.5, 0.0)],
        Some(Sustain::Point(2)),
    );
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: baked(&sustained),
    });
    render(&mut offline, 1.0);
    assert_eq!(offline.active_voices(), 0);
}

#[test]
fn switching_the_keyframes_level_off_while_a_note_sounds_brings_them_back() {
    // Held at 0 the keyframes are silent; without a keyframes level they play at 1.
    let mut sound = sine();
    sound.amp = envelope(
        &[(0.0, 0.0), (0.01, 1.0), (0.3, 0.0)],
        Some(Sustain::Point(1)),
    );
    sound.tone_level = Some(envelope(&[(0.0, 0.0), (0.1, 0.0)], Some(Sustain::Point(1))));
    let mut offline = start(&sound, 69);
    let silent = render(&mut offline, 0.2);
    sound.tone_level = None;
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: baked(&sound),
    });
    let back = render(&mut offline, 0.2);
    let peak = |s: &[f32]| s.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    assert!(peak(&silent) < 1e-6, "{}", peak(&silent));
    assert!(peak(&back[at(0.1)..]) > 0.1, "{}", peak(&back));
}

#[test]
fn switching_fine_tables_off_while_a_high_note_sounds_plays_on() {
    // E7 at 48 kHz takes fine level 27 (9 harmonics); octave tables have 10 levels, and the
    // tone crossfading from level 27 into them panicked the audio thread.
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::saw().into();
    sound.fine_tables = true;
    let mut offline = start(&sound, 100);
    let fine = render(&mut offline, 0.1);
    sound.fine_tables = false;
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: baked(&sound),
    });
    let octaves = render(&mut offline, 0.1);
    let peak = |s: &[f32]| s.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    assert!(octaves.iter().all(|s| s.is_finite()));
    assert!(
        peak(&octaves) > 0.5 * peak(&fine),
        "{} after {}",
        peak(&octaves),
        peak(&fine)
    );
}
