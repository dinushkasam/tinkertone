//! Unison, key-to-pan and per-hit variation (T6.5), measured on renders of held notes:
//! the copies' beating and frequencies, left and right levels against the placement law,
//! and each note's level, pitch and cutoff shifts against their ranges.

mod common;

use std::f64::consts::{FRAC_PI_4, SQRT_2};
use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    FilterMode, Instrument, InstrumentBaker, Sound, ToneFilter, VARIATION_CENTS, VARIATION_DB,
    VARIATION_OCTAVES, VoiceSettings,
};
use synth_core::offline::Offline;

const SR: f32 = 48_000.0;
/// How far a measured gain may be from the placement law's (measured: 4e-7).
const GAIN_TOLERANCE: f64 = 1e-5;
/// How far a note's measured level shift may be off, in dB (measured: 0.0007 dB).
const LEVEL_TOLERANCE_DB: f64 = 0.002;
/// How far a note's measured pitch shift may be off, in cents (measured: 0.00004 cents).
const PITCH_TOLERANCE_CENTS: f64 = 0.01;
/// How far a note's measured cutoff shift may be off, in octaves (measured: 0.0005).
const CUTOFF_TOLERANCE_OCTAVES: f64 = 0.002;

/// Full level from the start, held until note-off.
fn held() -> Envelope {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.1, 1.0)],
        vec![Interp::Linear],
    )
    .unwrap();
    Envelope::new(curve, Some(Sustain::Point(1))).unwrap()
}

/// `wave` held with `voice`, quiet enough that the master's clipper never bends it.
fn instrument(wave: Curve, voice: VoiceSettings) -> Instrument {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = wave.into();
    sound.amp = held();
    let mut inst = Instrument::new("Voice", sound);
    inst.gain = 0.05;
    inst.voice = voice;
    inst
}

fn unison(copies: u8, detune_cents: f32, spread: f32) -> VoiceSettings {
    VoiceSettings {
        unison: copies,
        detune_cents,
        spread,
        ..VoiceSettings::default()
    }
}

fn engine(inst: &Instrument) -> Offline {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(inst)),
    });
    offline
}

/// The left and right channels of `key` at full velocity on `inst`, from note-on for
/// `seconds`.
fn play(inst: &Instrument, key: u8, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut offline = engine(inst);
    offline.send(Command::NoteOn {
        slot: 0,
        key,
        vel: 1.0,
    });
    let out = offline.render((seconds * SR) as usize);
    out.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip()
}

/// The left and right gains the placement law gives `position`.
fn placement(position: f64) -> (f64, f64) {
    let theta = (position.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (SQRT_2 * theta.cos(), SQRT_2 * theta.sin())
}

/// `ratio` in cents.
fn cents(ratio: f64) -> f64 {
    1200.0 * ratio.log2()
}

#[test]
fn two_unison_copies_beat_at_the_difference_of_their_frequencies() {
    let detune = 20.0;
    let (left, _) = play(&instrument(Curve::sine(), unison(2, detune, 0.0)), 69, 1.7);
    // The power averaged over a cycle of the note keeps only its slow beat.
    let power: Vec<f64> = left[4_800..]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .collect();
    let cycle = (f64::from(SR) / 440.0).round() as usize;
    let smooth: Vec<f64> = power
        .windows(cycle)
        .map(|w| w.iter().sum::<f64>() / cycle as f64)
        .collect();
    let mean = smooth.iter().sum::<f64>() / smooth.len() as f64;
    let beat: Vec<f32> = smooth.iter().map(|&p| (p - mean) as f32).collect();
    let measured = common::zero_crossing_frequency(&beat, SR);
    let half = f64::from(detune / 2.0 / 1200.0);
    let expected = 440.0 * (half.exp2() - (-half).exp2());
    // Measured: within 0.003 %.
    assert!(
        (measured / expected - 1.0).abs() < 0.001,
        "beats at {measured:.4} Hz, not {expected:.4} Hz"
    );
}

#[test]
fn three_unison_copies_play_the_note_and_the_detune_either_side_equally() {
    let (left, _) = play(&instrument(Curve::sine(), unison(3, 100.0, 0.0)), 69, 1.5);
    let window = &left[4_800..4_800 + 65_536];
    let mut levels = Vec::new();
    for cents in [-100.0, 0.0, 100.0] {
        let expected = 440.0 * (cents / 1200.0_f64).exp2();
        let (freq, magnitude) = common::peak(window, SR, expected, 5.0);
        // Measured: within 0.0023 Hz.
        assert!(
            (freq - expected).abs() < 0.01,
            "{freq:.4} Hz, not {expected:.4} Hz"
        );
        levels.push(20.0 * magnitude.log10());
    }
    // Measured: within 0.03 dB, the window's scalloping between bins.
    for level in &levels {
        assert!((level - levels[1]).abs() < 0.05, "levels {levels:?} dB");
    }
}

/// Mean power of `signal` under a Hann window, which averages out beats many times
/// faster than its length.
fn mean_power(signal: &[f32]) -> f64 {
    let n = signal.len() as f64;
    let (mut power, mut weight) = (0.0, 0.0);
    for (i, &s) in signal.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        power += w * f64::from(s) * f64::from(s);
        weight += w;
    }
    power / weight
}

#[test]
fn detuned_unison_copies_keep_the_power_of_one() {
    // Two seconds hold about ten beats of copies 20 cents apart.
    let power = |copies| {
        let (left, _) = play(
            &instrument(Curve::sine(), unison(copies, 20.0, 0.0)),
            69,
            2.2,
        );
        mean_power(&left[4_800..4_800 + 96_000])
    };
    let one = power(1);
    for copies in [2, 3] {
        let db = 10.0 * (power(copies) / one).log10();
        // Measured: 0.0006 dB for two copies and 0.0008 dB for three; a share of 1/n instead
        // of 1/√n loses 3.01 and 4.77 dB.
        assert!(db.abs() < 0.01, "{copies} copies: {db:.4} dB from one");
    }
}

#[test]
fn unison_without_detune_plays_one_copy() {
    // Copies tuned alike would stay apart in phase for the whole note: a sine's would
    // cancel and a saw's lose harmonics. Without detune the note plays as one copy, and
    // the spread, with nothing to spread, leaves it at the voice's place.
    for wave in [Curve::sine(), Curve::saw()] {
        let one = play(&instrument(wave.clone(), unison(1, 0.0, 0.0)), 69, 0.5);
        assert!(common::rms(&one.0) > 0.01);
        for copies in [2, 3] {
            let many = play(&instrument(wave.clone(), unison(copies, 0.0, 0.8)), 69, 0.5);
            assert!(many == one, "{copies} copies at detune 0 differ from one");
        }
    }
}

#[test]
fn key_to_pan_places_the_lowest_key_left_the_middle_centre_and_the_highest_right() {
    let sine = |key_pan| {
        let voice = VoiceSettings {
            key_pan,
            ..VoiceSettings::default()
        };
        instrument(Curve::sine(), voice)
    };
    let centred = sine(0.0);
    for (key_pan, key) in [(1.0, 0), (1.0, 64), (1.0, 127), (-1.0, 0), (0.5, 32)] {
        let (centre_l, centre_r) = play(&centred, key, 0.5);
        let (left, right) = play(&sine(key_pan), key, 0.5);
        if key == 64 {
            assert!(
                left == centre_l && right == centre_r,
                "the middle key is centred"
            );
        }
        let position = f64::from(key_pan) * (f64::from(key) - 64.0) / 63.5;
        let (expected_l, expected_r) = placement(position);
        let (gain_l, gain_r) = (
            common::rms(&left) / common::rms(&centre_l),
            common::rms(&right) / common::rms(&centre_r),
        );
        assert!(
            (gain_l - expected_l).abs() < GAIN_TOLERANCE
                && (gain_r - expected_r).abs() < GAIN_TOLERANCE,
            "key {key} at key-to-pan {key_pan}: gains {gain_l:.5}, {gain_r:.5}, \
             not {expected_l:.5}, {expected_r:.5}"
        );
    }
}

#[test]
fn unison_copies_sit_the_spread_either_side_of_the_voice() {
    // Three copies around the centre, and two around a voice placed right by its key, the
    // right one held at the edge.
    let three = unison(3, 100.0, 0.5);
    let two = VoiceSettings {
        key_pan: 1.0,
        ..unison(2, 100.0, 0.75)
    };
    let place = 32.0 / 63.5;
    let cases = [
        (three, 64, vec![(-100.0, -0.5), (0.0, 0.0), (100.0, 0.5)]),
        (two, 96, vec![(-50.0, place - 0.75), (50.0, place + 0.75)]),
    ];
    for (voice, key, copies) in cases {
        let (left, right) = play(&instrument(Curve::sine(), voice), key, 1.5);
        let measure =
            |signal: &[f32], freq| common::peak(&signal[4_800..4_800 + 65_536], SR, freq, 5.0).1;
        let mut powers = Vec::new();
        for (cents, position) in copies {
            let freq = key_freq(key) * (cents / 1200.0_f64).exp2();
            let (l, r) = (measure(&left, freq), measure(&right, freq));
            let (expected_l, expected_r) = placement(position);
            // The share of the copy's level on each side, against the law's.
            let norm = l.hypot(r);
            let expected_norm = expected_l.hypot(expected_r);
            assert!(
                (l / norm - expected_l / expected_norm).abs() < GAIN_TOLERANCE
                    && (r / norm - expected_r / expected_norm).abs() < GAIN_TOLERANCE,
                "copy at {cents} cents: {:.5}, {:.5} of its level, not {:.5}, {:.5}",
                l / norm,
                r / norm,
                expected_l / expected_norm,
                expected_r / expected_norm
            );
            powers.push(20.0 * norm.log10());
        }
        // Measured: within 0.008 dB, the window's scalloping between bins.
        for power in &powers {
            assert!((power - powers[0]).abs() < 0.05, "powers {powers:?} dB");
        }
    }
}

/// `count` notes on `key`, one after another on one engine, each held for a quarter of a
/// second and let go: each one's left channel from 0.05 s after its note-on, 8192 samples.
fn notes(inst: &Instrument, key: u8, count: usize) -> Vec<Vec<f32>> {
    let mut offline = engine(inst);
    (0..count)
        .map(|_| {
            offline.send(Command::NoteOn {
                slot: 0,
                key,
                vel: 1.0,
            });
            let out = offline.render((0.25 * SR) as usize);
            offline.send(Command::NoteOff { key });
            offline.render((0.02 * SR) as usize);
            let left: Vec<f32> = out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect();
            left[2_400..2_400 + 8_192].to_vec()
        })
        .collect()
}

/// A sine's RMS level over its whole cycles, from its first rising zero crossing to its
/// last, and its frequency.
fn level_and_freq(sine: &[f32]) -> (f64, f64) {
    let rising: Vec<usize> = sine
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, _)| i + 1)
        .collect();
    let whole = &sine[rising[0]..rising[rising.len() - 1]];
    (
        common::rms(whole),
        common::zero_crossing_frequency(sine, SR),
    )
}

/// Each note's level shift in dB and pitch shift in cents, for `count` notes of a sine on
/// `key` at `variation`, against the same note without variation.
fn shifts(variation: f32, key: u8, count: usize) -> Vec<(f64, f64)> {
    let sine = |variation| {
        let voice = VoiceSettings {
            variation,
            ..VoiceSettings::default()
        };
        instrument(Curve::sine(), voice)
    };
    let (plain_level, plain_freq) = level_and_freq(&notes(&sine(0.0), key, 1)[0]);
    notes(&sine(variation), key, count)
        .iter()
        .map(|note| {
            let (level, freq) = level_and_freq(note);
            (
                20.0 * (level / plain_level).log10(),
                cents(freq / plain_freq),
            )
        })
        .collect()
}

/// The lowest and highest of `values`.
fn extremes(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

const NOTES: usize = 32;

/// Checks that `shifts` stay within ±`range` and use most of it both ways.
fn within_and_spread_over(shifts: impl Iterator<Item = f64>, range: f64, tolerance: f64) {
    let (lo, hi) = extremes(shifts);
    assert!(
        lo >= -range - tolerance && hi <= range + tolerance,
        "{lo:.4}..{hi:.4} leaves ±{range}"
    );
    assert!(
        lo < -0.75 * range && hi > 0.75 * range,
        "{lo:.4}..{hi:.4} uses little of ±{range}"
    );
}

#[test]
fn variation_shifts_each_note_s_level_and_pitch_within_their_ranges() {
    let full = shifts(1.0, 69, NOTES);
    let db = f64::from(VARIATION_DB);
    within_and_spread_over(full.iter().map(|s| s.0), db, LEVEL_TOLERANCE_DB);
    let cents = f64::from(VARIATION_CENTS);
    within_and_spread_over(full.iter().map(|s| s.1), cents, PITCH_TOLERANCE_CENTS);
    // At half the variation, each note moves half as far.
    let half = shifts(0.5, 69, NOTES);
    for ((db, pitch), (half_db, half_pitch)) in full.iter().zip(&half) {
        assert!(
            (half_db - db / 2.0).abs() < LEVEL_TOLERANCE_DB,
            "{half_db:.4} dB for {db:.4} dB"
        );
        assert!(
            (half_pitch - pitch / 2.0).abs() < PITCH_TOLERANCE_CENTS,
            "{half_pitch:.4} cents for {pitch:.4} cents"
        );
    }
}

#[test]
fn variation_follows_the_note_number_so_renders_repeat() {
    let voice = VoiceSettings {
        variation: 1.0,
        ..VoiceSettings::default()
    };
    let inst = instrument(Curve::sine(), voice);
    assert!(
        notes(&inst, 69, 8) == notes(&inst, 69, 8),
        "the same notes render the same"
    );
    // The same note numbers on another key vary the same way.
    let a4 = shifts(1.0, 69, NOTES);
    let c4 = shifts(1.0, 60, NOTES);
    for ((db, pitch), (c4_db, c4_pitch)) in a4.iter().zip(&c4) {
        assert!(
            (db - c4_db).abs() < LEVEL_TOLERANCE_DB,
            "{db:.4} dB and {c4_db:.4} dB"
        );
        assert!(
            (pitch - c4_pitch).abs() < PITCH_TOLERANCE_CENTS,
            "{pitch:.4} and {c4_pitch:.4} cents"
        );
    }
    // Different note numbers vary differently.
    for (i, a) in a4.iter().enumerate() {
        for b in &a4[i + 1..] {
            assert!(
                (a.0 - b.0).abs() > LEVEL_TOLERANCE_DB || (a.1 - b.1).abs() > PITCH_TOLERANCE_CENTS,
                "{a:?} and {b:?}"
            );
        }
    }
}

/// Each note's tone filter cutoff shift in octaves, for `count` notes of a saw on A4 at
/// `variation`. The saw goes through a low-pass at its 4th harmonic that follows the
/// note, so only the variation moves the cutoff against the harmonics. The same notes
/// without the filter share each note's level and pitch shifts, which leaves the cutoff's.
fn cutoff_shifts(variation: f32, count: usize) -> Vec<f64> {
    let voice = VoiceSettings {
        variation,
        ..VoiceSettings::default()
    };
    let open = instrument(Curve::saw(), voice);
    let mut filtered = open.clone();
    filtered.filter = Some(ToneFilter {
        mode: FilterMode::LowPass,
        // The 4th harmonic of the root, C4, and so of A4 at A4.
        cutoff_hz: 4.0 * key_freq(60) as f32,
        resonance: 0.0,
        key_track: 1.0,
        velocity_octaves: 0.0,
        envelope: None,
    });
    notes(&filtered, 69, count)
        .iter()
        .zip(notes(&open, 69, count))
        .map(|(filtered, open)| {
            let gain = common::harmonic_magnitude(filtered, SR, 440.0, 4)
                / common::harmonic_magnitude(&open, SR, 440.0, 4);
            // A Butterworth low-pass passes |H|² = 1 / (1 + (f / cutoff)⁴), and the
            // harmonic sits at 2^-shift of the shifted cutoff.
            -(gain.powi(-2) - 1.0).log2() / 4.0
        })
        .collect()
}

#[test]
fn variation_shifts_each_note_s_cutoff_within_its_range() {
    let full = cutoff_shifts(1.0, NOTES);
    let range = f64::from(VARIATION_OCTAVES);
    within_and_spread_over(full.iter().copied(), range, CUTOFF_TOLERANCE_OCTAVES);
    for (shift, half) in full.iter().zip(cutoff_shifts(0.5, NOTES)) {
        assert!(
            (half - shift / 2.0).abs() < CUTOFF_TOLERANCE_OCTAVES,
            "{half:.4} octaves for {shift:.4}"
        );
    }
    // Without variation the cutoff stays.
    for shift in cutoff_shifts(0.0, 4) {
        assert!(shift.abs() < CUTOFF_TOLERANCE_OCTAVES, "{shift:.4} octaves");
    }
}
