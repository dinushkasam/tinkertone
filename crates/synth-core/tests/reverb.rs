//! The reverb (T6.6): decay times measured from impulse responses' energy decay curves,
//! damping, width and pre-delay.

use realfft::RealFftPlanner;
use synth_core::effects::{Reverb, ReverbCoefficients, ReverbParams};

const SR: f32 = 48_000.0;

fn params(size: f32, decay_s: f32, damping: f32) -> ReverbParams {
    ReverbParams {
        size,
        decay_s,
        damping,
        pre_delay_ms: 0.0,
        width: 1.0,
    }
}

/// The reverb's response, left and right, to an impulse on both sides.
fn impulse_response(params: ReverbParams, n: usize) -> (Vec<f32>, Vec<f32>) {
    let mut reverb = Reverb::new(SR, ReverbCoefficients::new(params, SR));
    let mut l = vec![0.0_f32; n];
    let mut r = vec![0.0_f32; n];
    l[0] = 1.0;
    r[0] = 1.0;
    reverb.process(&mut l, &mut r);
    (l, r)
}

/// The decay time (RT60) of a response's energy `power`, sample by sample: Schroeder's
/// backward integral in dB, with a straight line fitted by least squares between −5 and
/// −35 dB and extended to −60 dB (T30).
fn rt60(power: &[f64]) -> f64 {
    let mut remaining = power.iter().sum::<f64>();
    let total = remaining;
    let mut points = Vec::new();
    for (i, p) in power.iter().enumerate() {
        let level = 10.0 * (remaining / total).log10();
        if level < -35.0 {
            break;
        }
        if level <= -5.0 {
            points.push((i as f64 / f64::from(SR), level));
        }
        remaining -= p;
    }
    let n = points.len() as f64;
    let (mean_t, mean_l) = points
        .iter()
        .fold((0.0, 0.0), |(t, l), p| (t + p.0 / n, l + p.1 / n));
    let (cov, var) = points.iter().fold((0.0, 0.0), |(c, v), p| {
        (
            c + (p.0 - mean_t) * (p.1 - mean_l),
            v + (p.0 - mean_t).powi(2),
        )
    });
    -60.0 / (cov / var)
}

fn power(l: &[f32], r: &[f32]) -> Vec<f64> {
    l.iter()
        .zip(r)
        .map(|(&a, &b)| f64::from(a) * f64::from(a) + f64::from(b) * f64::from(b))
        .collect()
}

/// Samples enough for a response to fall well past −35 dB.
fn length(decay_s: f32) -> usize {
    (1.2 * decay_s * SR) as usize
}

#[test]
fn the_measured_decay_time_is_the_set_one_at_every_size() {
    // Within 10 % (MVP design §7); measured at most 0.9 %, at the largest size and the
    // shortest decay, where the fewest echoes make up the curve.
    for size in [0.0, 0.5, 1.0] {
        for decay_s in [0.5, 2.0, 6.0] {
            let (l, r) = impulse_response(params(size, decay_s, 0.0), length(decay_s));
            let measured = rt60(&power(&l, &r));
            let error = measured / f64::from(decay_s) - 1.0;
            assert!(
                error.abs() < 0.1,
                "size {size}, decay {decay_s} s: measured {measured:.3} s"
            );
        }
    }
}

/// `signal` through a Gaussian band-pass around `centre` Hz, `sigma` Hz wide: its
/// impulse response is a Gaussian burst, a fraction of a millisecond long, so it doesn't
/// lengthen the decay it measures.
fn band(signal: &[f32], centre: f32, sigma: f32) -> Vec<f32> {
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(signal.len());
    let inverse = planner.plan_fft_inverse(signal.len());
    let mut input = signal.to_vec();
    let mut bins = forward.make_output_vec();
    forward.process(&mut input, &mut bins).unwrap();
    let bin_hz = SR / signal.len() as f32;
    for (i, b) in bins.iter_mut().enumerate() {
        let off = (i as f32 * bin_hz - centre) / sigma;
        *b *= (-0.5 * off * off).exp();
    }
    let mut out = inverse.make_output_vec();
    inverse.process(&mut bins, &mut out).unwrap();
    out
}

#[test]
fn damping_shortens_the_decay_at_4_khz_and_leaves_the_bass_alone() {
    let decay_s = 2.0;
    // Each band's decay time, from narrow bands around 4 kHz and 100 Hz: 4 kHz within
    // 5 % of the set decay time × 10^−damping (measured at most 2.8 %), and 100 Hz
    // within 2 % of its undamped decay time (measured 1.1 %).
    let decays = |damping| {
        let (l, r) = impulse_response(params(0.5, decay_s, damping), length(decay_s));
        let decay_at = |hz, sigma| rt60(&power(&band(&l, hz, sigma), &band(&r, hz, sigma)));
        (decay_at(4_000.0, 200.0), decay_at(100.0, 20.0))
    };
    let (_, undamped_bass) = decays(0.0);
    for damping in [0.0, 0.5, 1.0] {
        let (high, low) = decays(damping);
        let expected = f64::from(decay_s) * 10.0_f64.powf(-f64::from(damping));
        assert!(
            (high / expected - 1.0).abs() < 0.05,
            "damping {damping}: 4 kHz decays in {high:.3} s, not {expected:.3}"
        );
        assert!(
            (low / undamped_bass - 1.0).abs() < 0.02,
            "damping {damping}: 100 Hz decays in {low:.3} s, not {undamped_bass:.3}"
        );
    }
}

/// White noise from a 32-bit linear congruential generator, in [-1, 1).
fn noise(seed: u32, n: usize) -> Vec<f32> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / 8_388_608.0 - 1.0
        })
        .collect()
}

#[test]
fn width_0_gives_mono_output() {
    for width in [0.0, 1.0] {
        let coefficients = ReverbCoefficients::new(
            ReverbParams {
                width,
                ..params(0.5, 1.0, 0.3)
            },
            SR,
        );
        let mut reverb = Reverb::new(SR, coefficients);
        let mut l = noise(1, 24_000);
        let mut r = noise(2, 24_000);
        reverb.process(&mut l, &mut r);
        assert_eq!(l == r, width == 0.0, "width {width}");
    }
}

#[test]
fn pre_delay_shifts_the_whole_response() {
    let n = 24_000;
    let (l0, r0) = impulse_response(params(0.3, 1.0, 0.3), n);
    let pre_delay = 40.0;
    let (l, r) = impulse_response(
        ReverbParams {
            pre_delay_ms: pre_delay,
            ..params(0.3, 1.0, 0.3)
        },
        n,
    );
    let shift = (pre_delay * 0.001 * SR) as usize;
    assert!(l[..shift].iter().chain(&r[..shift]).all(|&x| x == 0.0));
    assert_eq!(l[shift..], l0[..n - shift]);
    assert_eq!(r[shift..], r0[..n - shift]);
}
