//! Offline renders, checked by signal analysis.

mod common;

use std::f32::consts::TAU;
use std::sync::Arc;

use synth_core::bake::{BakedWave, Baker, TABLE_LEN};
use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    BakedInstrument, FilterMode, Instrument, InstrumentBaker, NoiseFilter, NoiseLayer, Sound, Zone,
};
use synth_core::offline::Offline;

const SR: f32 = 48_000.0;
/// Analysis starts 100 ms after note-on, well past the 5 ms attack.
const SETTLED: usize = 4_800;

fn instrument(wave: BakedWave) -> Command {
    Command::SetInstrument {
        slot: 0,
        inst: Arc::new(BakedInstrument::from_wave(wave)),
    }
}

/// The left channel of interleaved stereo frames.
fn left(frames: Vec<f32>) -> Vec<f32> {
    frames.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

/// Holds `key` on a fresh engine for `seconds` and returns the left channel.
fn play(wave: BakedWave, key: u8, seconds: f32) -> Vec<f32> {
    let mut offline = Offline::new(SR);
    offline.send(instrument(wave));
    offline.send(Command::NoteOn {
        slot: 0,
        key,
        vel: 1.0,
    });
    left(offline.render((seconds * SR) as usize))
}

#[test]
fn a4_renders_at_440_hz() {
    let sine: Vec<f32> = (0..TABLE_LEN)
        .map(|k| (TAU * k as f32 / TABLE_LEN as f32).sin())
        .collect();
    let out = play(Baker::new().bake_samples(&sine), 69, 1.2);
    let freq = common::zero_crossing_frequency(&out[SETTLED..SETTLED + 48_000], SR);
    assert!((freq - 440.0).abs() < 0.01, "{freq} Hz");
}

#[test]
fn a_drawn_saw_at_c7_is_alias_free_where_a_naive_lookup_is_not() {
    let wave = Baker::new().bake_curve(&Curve::saw());
    let freq = key_freq(96);
    let n = 1 << 16;

    let out = play(wave.clone(), 96, 1.5);
    let baked = common::inharmonic_db(&out[SETTLED..SETTLED + n], SR, freq);
    assert!(
        baked <= -60.0,
        "band-limited render: inharmonic peak at {baked:.1} dB"
    );

    // The same cycle without band-limiting: level 0 keeps 1023 harmonics.
    let naive = common::naive_render(wave.table(0), freq, SR, n);
    let naive = common::inharmonic_db(&naive, SR, freq);
    assert!(
        naive > -60.0,
        "naive render: inharmonic peak at {naive:.1} dB"
    );
}

#[test]
fn an_edit_reaches_a_sounding_note_without_restarting_it() {
    let mut baker = Baker::new();
    let mut offline = Offline::new(SR);
    offline.send(instrument(baker.bake_curve(&Curve::saw())));
    offline.send(Command::NoteOn {
        slot: 0,
        key: 57,
        vel: 1.0,
    });
    let saw = left(offline.render(24_000));
    offline.send(instrument(baker.bake_curve(&Curve::square())));
    let square = left(offline.render(24_000));

    // The timbre changed: a saw has every harmonic, a square only odd ones.
    let f0 = key_freq(57);
    let saw_h2 = common::harmonic_db(&saw[SETTLED..SETTLED + 16_384], SR, f0, 2);
    let square_h2 = common::harmonic_db(&square[4_096..4_096 + 16_384], SR, f0, 2);
    assert!(
        saw_h2 > -10.0 && square_h2 < -60.0,
        "2nd harmonic: saw {saw_h2:.1} dB, square {square_h2:.1} dB"
    );
    // The note kept its level: no new 5 ms attack after the swap, heard the limiter's
    // look-ahead later.
    let swap = offline.latency();
    let first = common::rms(&square[swap..swap + 240]);
    let steady = common::rms(&square[4_800..9_600]);
    assert!(
        first > 0.9 * steady,
        "level right after the swap {first:.3}, steady {steady:.3}"
    );
}

/// `sound` over `keys` and `velocities`, measured at middle C.
fn zone(sound: &Sound, keys: (u8, u8), velocities: (f32, f32)) -> Zone {
    Zone {
        keys,
        velocities,
        ..Zone::everywhere(sound.clone())
    }
}

/// Plays `key` at `vel` on `zones` on a fresh engine at `sample_rate` for `frames`, and
/// returns the left channel and the voices sounding at the end.
fn play_zones(
    zones: Vec<Zone>,
    (key, vel): (u8, f32),
    sample_rate: f32,
    frames: usize,
) -> (Vec<f32>, u32) {
    let inst = Instrument::from_zones("Zones", zones).unwrap();
    let mut offline = Offline::new(sample_rate);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&inst)),
    });
    offline.send(Command::NoteOn { slot: 0, key, vel });
    let out = left(offline.render(frames));
    (out, offline.active_voices())
}

#[test]
fn a_note_in_a_velocity_crossfade_renders_the_weighted_sum_of_each_zone_alone() {
    let saw = {
        let mut sound = Sound::init();
        *sound.wave_mut(0).unwrap() = Curve::saw().into();
        sound
    };
    // Square with band-passed noise, held while the key is.
    let noisy = {
        let mut sound = Sound::init();
        *sound.wave_mut(0).unwrap() = Curve::square().into();
        let held = Curve::new(
            vec![
                Point::new(0.0, 0.3),
                Point::new(0.1, 0.3),
                Point::new(0.2, 0.0),
            ],
            vec![Interp::Linear; 2],
        )
        .unwrap();
        sound.noise = Some(NoiseLayer::single(
            Envelope::new(held, Some(Sustain::Point(1))).unwrap(),
            NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2_000.0,
                q: 2.0,
            },
        ));
        sound
    };
    let note = (64, 0.45);
    let (both, _) = play_zones(
        vec![
            zone(&saw, (60, 71), (0.0, 0.6)),
            zone(&noisy, (60, 71), (0.4, 1.0)),
        ],
        note,
        SR,
        4_800,
    );
    let (soft, _) = play_zones(vec![zone(&saw, (60, 71), (0.0, 1.0))], note, SR, 4_800);
    let (loud, _) = play_zones(vec![zone(&noisy, (60, 71), (0.0, 1.0))], note, SR, 4_800);
    // 0.45 is a quarter of the way through the overlap from 0.4 to 0.6.
    for (k, ((&b, &s), &l)) in both.iter().zip(&soft).zip(&loud).enumerate() {
        let sum = 0.75 * s + 0.25 * l;
        assert!((b - sum).abs() < 1e-6, "sample {k}: {b} vs {sum}");
    }
    assert!(both.iter().any(|&s| s != 0.0));
}

#[test]
fn a_fixed_pitch_zone_plays_its_root_on_every_key() {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    let drum = Zone {
        root: 57,
        fixed_pitch: true,
        ..zone(&sound, (0, 127), (0.0, 1.0))
    };
    for key in [30, 57, 90, 127] {
        let (out, _) = play_zones(vec![drum.clone()], (key, 1.0), SR, 57_600);
        let freq = common::zero_crossing_frequency(&out[SETTLED..SETTLED + 48_000], SR);
        assert!((freq - 220.0).abs() < 0.01, "key {key}: {freq} Hz");
    }
}

#[test]
fn a_note_sounds_if_its_zone_plays_it_below_half_the_sample_rate() {
    // At 22.05 kHz, key 127 (12.5 kHz) is above half the sample rate; a drum rooted at
    // C2 plays it at 65 Hz.
    let sound = Sound::init();
    let drum = Zone {
        root: 36,
        fixed_pitch: true,
        ..zone(&sound, (0, 127), (0.0, 1.0))
    };
    let (out, voices) = play_zones(vec![drum], (127, 1.0), 22_050.0, 1_000);
    assert_eq!(voices, 1);
    assert!(out.iter().any(|&s| s != 0.0));
    let tuned = zone(&sound, (0, 127), (0.0, 1.0));
    let (out, voices) = play_zones(vec![tuned], (127, 1.0), 22_050.0, 1_000);
    assert_eq!(voices, 0);
    assert!(out.iter().all(|&s| s == 0.0));
}
