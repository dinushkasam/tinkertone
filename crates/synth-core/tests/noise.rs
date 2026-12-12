//! The noise layer, played through the engine (T1.4), and its bands (T6.5).

mod common;

use std::f64::consts::PI;
use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::Command;
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    FilterMode, Instrument, InstrumentBaker, NoiseBand, NoiseFilter, NoiseLayer, Sound,
};
use synth_core::offline::Offline;

const SR: f32 = 48_000.0;

/// A snare-like one-shot: tone and band-passed noise, both decaying over 200 ms.
fn snare(wave: Curve, tone_gain: f32) -> Instrument {
    let decay = || {
        let curve = Curve::new(
            vec![Point::new(0.0, 1.0), Point::new(0.2, 0.0)],
            vec![Interp::Linear],
        )
        .unwrap();
        Envelope::new(curve, None).unwrap()
    };
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = wave.into();
    sound.amp = decay();
    sound.tone_gain = tone_gain;
    sound.noise = Some(NoiseLayer::single(
        decay(),
        NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 2_000.0,
            q: 1.0,
        },
    ));
    Instrument::new("Snare", sound)
}

/// Two notes of `inst` from a fresh engine.
fn render(inst: &Instrument) -> Vec<f32> {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(inst)),
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key: 60,
        vel: 1.0,
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key: 64,
        vel: 1.0,
    });
    offline.render(12_000)
}

#[test]
fn the_same_notes_give_the_same_noise() {
    let inst = snare(Curve::triangle(), 0.5);
    let first = render(&inst);
    assert_eq!(first, render(&inst));
    // Each note has its own noise: the two notes' noise does not simply double.
    let mut one_note = Offline::new(SR);
    one_note.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&inst)),
    });
    one_note.send(Command::NoteOn {
        slot: 0,
        key: 60,
        vel: 1.0,
    });
    let single = one_note.render(12_000);
    assert!(
        first
            .iter()
            .zip(&single)
            .any(|(a, b)| (a - 2.0 * b).abs() > 1e-3)
    );
}

#[test]
fn with_tone_gain_0_only_the_noise_sounds() {
    let sine = render(&snare(Curve::sine(), 0.0));
    let square = render(&snare(Curve::square(), 0.0));
    assert_eq!(sine, square, "the wave makes no difference");
    assert!(sine.iter().any(|&s| s.abs() > 0.01), "the noise does");
}

/// Samples of noise measured: 2.7 s.
const NOISE: usize = 1 << 17;

fn band(mode: FilterMode, cutoff_hz: f32, q: f32, gain: f32) -> NoiseBand {
    NoiseBand {
        filter: NoiseFilter { mode, cutoff_hz, q },
        gain,
        level: None,
    }
}

/// The left channel of a held note of `bands` alone, no tone, after a 50 ms settling.
fn noise(bands: Vec<NoiseBand>) -> Vec<f32> {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.1, 1.0)],
        vec![Interp::Linear],
    )
    .unwrap();
    let held = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
    let mut sound = Sound::init();
    sound.tone_gain = 0.0;
    sound.amp = held.clone();
    sound.noise = Some(NoiseLayer::new(held, bands).unwrap());
    let mut inst = Instrument::new("Noise", sound);
    // Quiet enough that the master's clipper never bends it.
    inst.gain = 0.1;
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&inst)),
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key: 60,
        vel: 1.0,
    });
    let settle = (0.05 * SR) as usize;
    let out = offline.render(settle + NOISE);
    out.as_chunks::<2>().0[settle..]
        .iter()
        .map(|[l, _]| *l)
        .collect()
}

/// The power gain of `band` at `freq`: its filter's analogue response at the frequency
/// the bilinear transform maps there, times its gain squared.
fn response(band: &NoiseBand, freq: f64) -> f64 {
    let NoiseFilter { mode, cutoff_hz, q } = band.filter;
    let warp = |f: f64| (PI * f / f64::from(SR)).tan();
    let w = warp(freq) / warp(f64::from(cutoff_hz));
    let k = 1.0 / f64::from(q);
    let denominator = (1.0 - w * w).powi(2) + (k * w).powi(2);
    let numerator = match mode {
        FilterMode::LowPass => 1.0,
        FilterMode::BandPass => (k * w).powi(2),
        FilterMode::HighPass => w.powi(4),
    };
    f64::from(band.gain).powi(2) * numerator / denominator
}

/// Third-octave bands from 100 Hz to 16 kHz, as (low, centre, high) in Hz.
fn third_octaves() -> impl Iterator<Item = (f64, f64, f64)> {
    (0..=22).map(|i| {
        let centre = 100.0 * 2_f64.powf(f64::from(i) / 3.0);
        let edge = 2_f64.powf(1.0 / 6.0);
        (centre / edge, centre, centre * edge)
    })
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

#[test]
fn three_bands_give_the_spectrum_of_their_filters_powers_added() {
    let bands = vec![
        band(FilterMode::LowPass, 300.0, 0.7, 1.0),
        band(FilterMode::BandPass, 2_000.0, 2.0, 0.5),
        band(FilterMode::HighPass, 8_000.0, 1.0, 0.25),
    ];
    let signal = noise(bands.clone());
    // Measured power over expected, in each third-octave band where the noise is within
    // 30 dB of its loudest: one constant, the white noise's own power, within 1 dB (0.6 dB
    // measured; a third-octave's power varies with the noise and the response across it).
    let ratios: Vec<(f64, f64)> = third_octaves()
        .filter_map(|(low, centre, high)| {
            let expected: f64 = bands.iter().map(|b| response(b, centre)).sum();
            (expected > 1e-3).then(|| {
                let measured = common::band_power(&signal, SR, low, high);
                (centre, db(measured / expected))
            })
        })
        .collect();
    let mean = ratios.iter().map(|(_, r)| r).sum::<f64>() / ratios.len() as f64;
    for (centre, ratio) in ratios {
        assert!(
            (ratio - mean).abs() < 1.0,
            "at {centre:.0} Hz the shape is off by {:.2} dB",
            ratio - mean
        );
    }
}

#[test]
fn overlapping_bands_add_in_power() {
    let a = band(FilterMode::BandPass, 1_000.0, 1.0, 1.0);
    let b = band(FilterMode::BandPass, 1_400.0, 1.0, 0.7);
    let alone_a = noise(vec![a.clone()]);
    let alone_b = noise(vec![b.clone()]);
    let both = noise(vec![a, b]);
    for (low, centre, high) in third_octaves().filter(|&(_, c, _)| (400.0..4_000.0).contains(&c)) {
        let power = |signal: &[f32]| common::band_power(signal, SR, low, high);
        let added = db(power(&both) / (power(&alone_a) + power(&alone_b)));
        // Within 0.5 dB (0.26 dB measured): each render has noise of its own.
        assert!(
            added.abs() < 0.5,
            "at {centre:.0} Hz the bands' powers add to {added:.2} dB off"
        );
    }
}

/// A linear envelope through `points` (time, value), without a sustain.
fn linear(points: &[(f32, f32)]) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(t, v)| Point::new(t, v)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap();
    Envelope::new(curve, None).unwrap()
}

#[test]
fn a_bands_own_level_changes_its_share_of_the_noise_over_the_note() {
    // Low-passed at 500 Hz throughout, and high-passed at 4 kHz falling from 1 to 0.1
    // over the first second: the noise darkens.
    let low = band(FilterMode::LowPass, 500.0, 0.7, 0.5);
    let high = NoiseBand {
        level: Some(linear(&[(0.0, 1.0), (1.0, 0.1)])),
        ..band(FilterMode::HighPass, 4_000.0, 0.7, 0.5)
    };
    let signal = noise(vec![low, high]);
    // Over 0.5 s from the start (after the 50 ms settling), and from 1.2 s on.
    let window = |from: f32| &signal[(from * SR) as usize..((from + 0.5) * SR) as usize];
    let fall = |lo, hi| {
        let power = |from| common::band_power(window(from), SR, lo, hi);
        db(power(0.0) / power(1.2))
    };
    let (high_fall, low_fall) = (fall(6_000.0, 16_000.0), fall(50.0, 400.0));
    // The high band's level falls from a mean power of 0.55 over the first window to
    // 0.01: 17.4 dB (17.4 measured); the low one stays (0.9 dB measured: a half-second's
    // noise under 400 Hz varies that much).
    assert!((16.4..18.4).contains(&high_fall), "{high_fall:.1} dB");
    assert!(low_fall.abs() < 1.5, "{low_fall:.1} dB");
}

#[test]
fn a_band_whose_own_level_holds_at_1_plays_as_one_without_it() {
    let plain = band(FilterMode::BandPass, 2_000.0, 1.0, 0.5);
    let held = NoiseBand {
        level: Some(linear(&[(0.0, 1.0), (0.5, 1.0)])),
        ..plain.clone()
    };
    assert_eq!(noise(vec![held]), noise(vec![plain]));
}

/// The left channel of a note of one band of noise, no tone, held for `samples`: its
/// amp and noise level drawn through `amp` and `level` (time, value), each held at its
/// last point if `held`, the noise following the amp or at its own level.
fn under_amp(
    amp: &[(f32, f32)],
    level: &[(f32, f32)],
    held: bool,
    follows_amp: bool,
    samples: usize,
) -> Vec<f32> {
    let envelope = |points: &[(f32, f32)]| {
        let curve = Curve::new(
            points.iter().map(|&(t, v)| Point::new(t, v)).collect(),
            vec![Interp::Linear; points.len() - 1],
        )
        .unwrap();
        Envelope::new(curve, held.then_some(Sustain::Point(points.len() - 1))).unwrap()
    };
    let mut sound = Sound::init();
    sound.tone_gain = 0.0;
    sound.amp = envelope(amp);
    let mut noise = NoiseLayer::new(
        envelope(level),
        vec![band(FilterMode::BandPass, 2_000.0, 1.0, 1.0)],
    )
    .unwrap();
    noise.follows_amp = follows_amp;
    sound.noise = Some(noise);
    let mut inst = Instrument::new("Noise", sound);
    // Quiet enough that the master's clipper never bends it.
    inst.gain = 0.1;
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&inst)),
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key: 60,
        vel: 1.0,
    });
    let out = offline.render(samples);
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

#[test]
fn noise_at_its_own_level_ignores_the_amp_and_noise_following_it_is_scaled_by_it() {
    let level = [(0.0, 1.0), (0.05, 0.5), (0.1, 0.5)];
    let render = |amp: &[(f32, f32)], follows_amp| under_amp(amp, &level, true, follows_amp, 9_600);
    let full = [(0.0, 1.0), (0.1, 1.0)];
    let followed = render(&full, true);
    assert!(followed.iter().any(|&s| s.abs() > 0.01));
    // At its own level the noise plays exactly as under an amp held at 1, whatever the
    // amp does: held at a half, or falling to a tenth and rising again.
    let half = [(0.0, 0.5), (0.1, 0.5)];
    assert_eq!(render(&half, false), followed);
    let moving = [(0.0, 1.0), (0.05, 0.1), (0.1, 0.8)];
    assert_eq!(render(&moving, false), followed);
    // Following the amp, the noise is scaled by it: by exactly a half (a power of two,
    // so the product is exact) under an amp held at a half.
    let halved: Vec<f32> = followed.iter().map(|s| 0.5 * s).collect();
    assert_eq!(render(&half, true), halved);
}

#[test]
fn noise_at_its_own_level_plays_out_after_the_amp_ends() {
    // The amp falls to silence in 50 ms; the noise holds until 200 ms, then falls to
    // silence by 250 ms.
    let amp = [(0.0, 1.0), (0.05, 0.0)];
    let level = [(0.0, 1.0), (0.2, 1.0), (0.25, 0.0)];
    let render = |follows_amp| under_amp(&amp, &level, false, follows_amp, 14_400);
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    let ms = |t: usize| t * SR as usize / 1000;
    let (own, followed) = (render(false), render(true));
    assert_eq!(rms(&followed[ms(60)..]), 0.0, "the amp ended the note");
    assert!(rms(&own[ms(100)..ms(200)]) > 0.01, "its own noise plays on");
    assert_eq!(rms(&own[ms(260)..]), 0.0, "and ends the note when it ends");
}
