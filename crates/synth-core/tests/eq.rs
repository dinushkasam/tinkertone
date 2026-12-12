//! The EQ (T6.6): each band's response, measured from the FFT of an impulse response,
//! against its analogue prototype, and a sweep that doesn't click.

use realfft::RealFftPlanner;
use realfft::num_complex::Complex64;
use synth_core::effects::{Eq, EqCoefficients, EqParams, LowCut, Peak, Shelf};

const SR: f32 = 48_000.0;
/// A second of impulse response: its FFT's bins fall on whole Hz.
const N: usize = 48_000;
/// How far a measured gain may be from the analogue prototype's, in dB, up to 5 kHz: the
/// bilinear transform squeezes the response towards half the sample rate, which takes a
/// wide peak at 1 kHz 0.08 dB lower at 5 kHz.
const TOLERANCE_DB: f64 = 0.1;

fn flat() -> EqParams {
    EqParams::default()
}

/// The EQ's gain on the left in dB at each whole Hz from 0 to 24 kHz.
fn response_db(params: EqParams) -> Vec<f64> {
    let mut eq = Eq::new(SR, EqCoefficients::new(params, SR));
    let mut left = vec![0.0_f32; N];
    let mut right = vec![0.0_f32; N];
    left[0] = 1.0;
    eq.process(&mut left, &mut right);
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(N);
    let mut spectrum = fft.make_output_vec();
    fft.process(&mut left, &mut spectrum).unwrap();
    spectrum
        .iter()
        .map(|c| 20.0 * f64::from(c.norm()).log10())
        .collect()
}

fn db(h: Complex64) -> f64 {
    20.0 * h.norm().log10()
}

/// The analogue 12 dB/octave Butterworth high-pass, at `s` = j f / corner.
fn high_pass(s: Complex64) -> Complex64 {
    s * s / (s * s + std::f64::consts::SQRT_2 * s + 1.0)
}

/// The analogue low shelf with `a` = 10^(gain / 40) and Butterworth damping.
fn low_shelf(s: Complex64, a: f64) -> Complex64 {
    let k = std::f64::consts::SQRT_2 * a.sqrt();
    a * (s * s + k * s + a) / (a * s * s + k * s + 1.0)
}

/// The analogue high shelf with `a` = 10^(gain / 40) and Butterworth damping.
fn high_shelf(s: Complex64, a: f64) -> Complex64 {
    let k = std::f64::consts::SQRT_2 * a.sqrt();
    a * (a * s * s + k * s + 1.0) / (s * s + k * s + a)
}

/// The analogue peak with `a` = 10^(gain / 40).
fn peak(s: Complex64, a: f64, q: f64) -> Complex64 {
    (s * s + s * (a / q) + 1.0) / (s * s + s / (a * q) + 1.0)
}

/// `s` = j f / f0.
fn s(freq: f64, f0: f64) -> Complex64 {
    Complex64::new(0.0, freq / f0)
}

/// The largest difference between `measured` and `prototype` from 20 Hz to 5 kHz.
fn worst_db(measured: &[f64], prototype: impl Fn(f64) -> Complex64) -> f64 {
    (20..=5_000)
        .map(|hz| (measured[hz] - db(prototype(hz as f64))).abs())
        .fold(0.0, f64::max)
}

#[test]
fn the_low_cut_falls_12_db_an_octave_and_is_3_db_down_at_its_corner() {
    let params = EqParams {
        low_cut: LowCut {
            on: true,
            freq_hz: 100.0,
        },
        ..flat()
    };
    let response = response_db(params);
    let corner = response[100];
    assert!((corner + 3.0103).abs() < 0.001, "corner: {corner:.4} dB");
    // Two and three octaves down, the slope is the prototype's: 12.03 dB an octave.
    let slope = response[25] - response[12];
    let expected = db(high_pass(s(25.0, 100.0))) - db(high_pass(s(12.0, 100.0)));
    assert!((slope - expected).abs() < 0.01, "slope: {slope:.3} dB");
    let worst = worst_db(&response, |hz| high_pass(s(hz, 100.0)));
    assert!(worst < TOLERANCE_DB, "off by {worst:.4} dB");
    // Off, it passes everything.
    let off = response_db(EqParams {
        low_cut: LowCut {
            on: false,
            freq_hz: 100.0,
        },
        ..flat()
    });
    assert!(off.iter().all(|&g| g.abs() < 1e-5));
}

#[test]
fn the_shelves_reach_their_gains_and_are_half_way_at_their_corners() {
    let low = Shelf {
        freq_hz: 200.0,
        gain_db: 6.0,
    };
    let high = Shelf {
        freq_hz: 2_000.0,
        gain_db: -9.0,
    };
    let response = response_db(EqParams {
        low_shelf: low,
        ..flat()
    });
    assert!((response[200] - 3.0).abs() < 0.001, "{:.4}", response[200]);
    assert!((response[10] - 6.0).abs() < 0.01, "{:.4}", response[10]);
    let a = 10.0_f64.powf(6.0 / 40.0);
    let worst = worst_db(&response, |hz| low_shelf(s(hz, 200.0), a));
    assert!(worst < TOLERANCE_DB, "low shelf off by {worst:.4} dB");

    let response = response_db(EqParams {
        high_shelf: high,
        ..flat()
    });
    assert!(
        (response[2_000] + 4.5).abs() < 0.001,
        "{:.4}",
        response[2_000]
    );
    assert!(
        (response[20_000] + 9.0).abs() < 0.05,
        "{:.4}",
        response[20_000]
    );
    let a = 10.0_f64.powf(-9.0 / 40.0);
    let worst = worst_db(&response, |hz| high_shelf(s(hz, 2_000.0), a));
    assert!(worst < TOLERANCE_DB, "high shelf off by {worst:.4} dB");
}

/// Where `response` crosses `level` dB between `lo` and `hi` Hz, interpolated.
fn crossing(response: &[f64], level: f64, lo: usize, hi: usize) -> f64 {
    (lo..hi)
        .find_map(|hz| {
            let (a, b) = (response[hz] - level, response[hz + 1] - level);
            (a.signum() != b.signum()).then(|| hz as f64 + a / (a - b))
        })
        .unwrap()
}

#[test]
fn the_peak_has_its_gain_at_its_frequency_and_its_width_from_q() {
    for (gain_db, q) in [(9.0_f64, 2.0_f64), (-9.0, 2.0), (12.0, 0.7)] {
        let response = response_db(EqParams {
            peak: Peak {
                freq_hz: 1_000.0,
                gain_db: gain_db as f32,
                q: q as f32,
            },
            ..flat()
        });
        let top = (500..2_000)
            .max_by(|&a, &b| (gain_db * response[a]).total_cmp(&(gain_db * response[b])))
            .unwrap();
        assert_eq!(top, 1_000, "the peak is at {top} Hz");
        assert!((response[1_000] - gain_db).abs() < 0.001);
        // Half the gain in dB lies f0 / Q apart, at f0 × (√(1 + 1/4Q²) ∓ 1/2Q).
        let (lo, hi) = (
            crossing(&response, gain_db / 2.0, 100, 1_000),
            crossing(&response, gain_db / 2.0, 1_000, 10_000),
        );
        let root = (1.0 + 1.0 / (4.0 * q * q)).sqrt();
        let (lo_expected, hi_expected) = (1_000.0 * (root - 0.5 / q), 1_000.0 * (root + 0.5 / q));
        assert!((lo / lo_expected - 1.0).abs() < 0.005, "{lo:.1} Hz");
        assert!((hi / hi_expected - 1.0).abs() < 0.005, "{hi:.1} Hz");
        let a = 10.0_f64.powf(gain_db / 40.0);
        let worst = worst_db(&response, |hz| peak(s(hz, 1_000.0), a, q));
        assert!(worst < TOLERANCE_DB, "off by {worst:.4} dB");
    }
}

/// Every band at work: a low cut at 40 Hz, −4 dB below 150 Hz, +6 dB at 800 Hz and +3 dB
/// above 3 kHz.
fn busy() -> EqParams {
    EqParams {
        low_cut: LowCut {
            on: true,
            freq_hz: 40.0,
        },
        low_shelf: Shelf {
            freq_hz: 150.0,
            gain_db: -4.0,
        },
        peak: Peak {
            freq_hz: 800.0,
            gain_db: 6.0,
            q: 1.5,
        },
        high_shelf: Shelf {
            freq_hz: 3_000.0,
            gain_db: 3.0,
        },
        ..flat()
    }
}

#[test]
fn all_four_bands_together_follow_their_prototypes_multiplied() {
    let response = response_db(busy());
    let (low, mid, high) = (
        10.0_f64.powf(-4.0 / 40.0),
        10.0_f64.powf(6.0 / 40.0),
        10.0_f64.powf(3.0 / 40.0),
    );
    let worst = worst_db(&response, |hz| {
        high_pass(s(hz, 40.0))
            * low_shelf(s(hz, 150.0), low)
            * peak(s(hz, 800.0), mid, 1.5)
            * high_shelf(s(hz, 3_000.0), high)
    });
    assert!(worst < TOLERANCE_DB, "off by {worst:.4} dB");
}

#[test]
fn the_response_the_mixer_draws_is_the_one_the_eq_filters_with() {
    let measured = response_db(busy());
    let coefficients = EqCoefficients::new(busy(), SR);
    let worst = (20..20_000)
        .map(|hz| (measured[hz] - f64::from(coefficients.gain_db(hz as f32, SR))).abs())
        .fold(0.0, f64::max);
    assert!(worst < 0.01, "off by {worst:.4} dB");
}

#[test]
fn switched_off_the_eq_passes_everything() {
    let off = EqParams {
        on: false,
        ..busy()
    };
    assert!(response_db(off).iter().all(|&g| g.abs() < 1e-5));
    let coefficients = EqCoefficients::new(off, SR);
    assert!((20..20_000).all(|hz| coefficients.gain_db(hz as f32, SR).abs() < 1e-4));
}

#[test]
fn a_flat_eq_passes_its_input_exactly() {
    let input: Vec<f32> = (0..4_096)
        .map(|i| ((i * 7919) % 2001) as f32 / 1000.0 - 1.0)
        .collect();
    let mut eq = Eq::new(SR, EqCoefficients::new(flat(), SR));
    let (mut left, mut right) = (input.clone(), input.iter().map(|x| -x).collect::<Vec<_>>());
    eq.process(&mut left, &mut right);
    assert_eq!(left, input);
    assert!(right.iter().zip(&input).all(|(r, x)| *r == -x));
}

/// The largest second difference of `signal`: a step or a kink in it shows up here.
fn roughness(signal: &[f32]) -> f32 {
    signal
        .windows(3)
        .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn jumping_between_far_apart_settings_does_not_click() {
    // A 1 kHz tone, while the settings jump every 1024 samples between a +12 dB peak at
    // 1 kHz with a 300 Hz low cut, and a −12 dB peak at 700 Hz without one: a drag far
    // faster than a hand moves.
    let tone = |i: usize| 0.25 * (2.0 * std::f32::consts::PI * 1_000.0 * i as f32 / SR).sin();
    let setting = |up: bool| {
        EqCoefficients::new(
            EqParams {
                low_cut: LowCut {
                    on: up,
                    freq_hz: 300.0,
                },
                peak: Peak {
                    freq_hz: if up { 1_000.0 } else { 700.0 },
                    gain_db: if up { 12.0 } else { -12.0 },
                    q: 2.0,
                },
                ..flat()
            },
            SR,
        )
    };
    let mut eq = Eq::new(SR, setting(false));
    let mut out = Vec::new();
    for block in 0..N / 128 {
        eq.set(setting(block % 16 < 8));
        let mut left: Vec<f32> = (block * 128..(block + 1) * 128).map(tone).collect();
        let mut right = left.clone();
        eq.process(&mut left, &mut right);
        out.extend(left);
    }
    // The tone at its loudest, +12 dB, curves by up to 4 × 0.25 × (2π · 1 kHz / SR)² a
    // sample. With the fades the output curves 2 % more; stepping the coefficients
    // instead makes it 89 times as much.
    let w = 2.0 * std::f32::consts::PI * 1_000.0 / SR;
    let bound = 1.1 * 4.0 * 0.25 * w * w;
    let measured = roughness(&out);
    assert!(measured < bound, "roughness {measured:.5} > {bound:.5}");
}
