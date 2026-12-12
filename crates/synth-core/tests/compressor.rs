//! The compressor (T6.6): its static gain curve, and its attack and release, measured on
//! square waves, whose peak level stays put.

use synth_core::effects::{Compressor, CompressorCoefficients, CompressorParams};

const SR: f32 = 48_000.0;
/// How far a measured level may be from the curve's, in dB (measured at most 0.00005 dB).
const TOLERANCE_DB: f64 = 0.001;

/// A 100 Hz square wave at `level_db` dBFS, `n` samples long.
fn square(level_db: f64, n: usize) -> Vec<f32> {
    let level = 10.0_f64.powf(level_db / 20.0) as f32;
    (0..n)
        .map(|i| {
            if (i / 240).is_multiple_of(2) {
                level
            } else {
                -level
            }
        })
        .collect()
}

fn db(x: f32) -> f64 {
    20.0 * f64::from(x.abs()).log10()
}

/// The level out for `input` dB in, from the curve's definition: unchanged below the
/// knee, `threshold + (input − threshold) / ratio` above it, a parabola in it, then the
/// make-up gain.
fn curve(params: CompressorParams, input: f64) -> f64 {
    let threshold = f64::from(params.threshold_db);
    let knee = f64::from(params.knee_db);
    let slope = 1.0 / f64::from(params.ratio) - 1.0;
    let over = input - threshold;
    let compressed = if 2.0 * over <= -knee {
        input
    } else if 2.0 * over > knee {
        threshold + over / f64::from(params.ratio)
    } else {
        input + slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
    };
    compressed + f64::from(params.makeup_db)
}

#[test]
fn steady_levels_follow_the_curve_below_in_and_above_the_knee() {
    let settings = [
        // A soft knee from −25 to −15 dB, with make-up gain.
        (-20.0, 4.0, 10.0, 6.0),
        // A hard knee.
        (-10.0, 2.0, 0.0, 0.0),
        // A limiter's curve: nothing passes the threshold.
        (-30.0, f32::INFINITY, 6.0, -3.0),
    ];
    for (threshold_db, ratio, knee_db, makeup_db) in settings {
        let params = CompressorParams {
            threshold_db,
            ratio,
            knee_db,
            attack_ms: 1.0,
            release_ms: 5.0,
            makeup_db,
        };
        let coefficients = CompressorCoefficients::new(params, SR);
        for step in 0..=24 {
            let input = -60.0 + 2.5 * f64::from(step);
            let mut compressor = Compressor::new(SR, coefficients);
            let mut left = square(input, 24_000);
            let mut right = left.clone();
            compressor.process(&mut left, &mut right);
            let out = db(left[left.len() - 1]);
            let expected = curve(params, input);
            assert!(
                (out - expected).abs() < TOLERANCE_DB,
                "{params:?} at {input} dB: {out:.4} dB, not {expected:.4}"
            );
            assert_eq!(left, right);
            // The meter shows the reduction, make-up gain aside.
            let reduction = input - out + f64::from(makeup_db);
            let shown = f64::from(compressor.gain_reduction_db());
            assert!((shown - reduction).abs() < TOLERANCE_DB, "{shown} dB shown");
        }
    }
}

/// The first sample at which `reached` holds.
fn first(signal: &[f64], reached: impl Fn(f64) -> bool) -> usize {
    signal.iter().position(|&x| reached(x)).unwrap()
}

#[test]
fn the_gain_reduction_rises_and_falls_with_the_set_time_constants() {
    let (attack_ms, release_ms) = (5.0, 50.0);
    let params = CompressorParams {
        threshold_db: -30.0,
        ratio: f32::INFINITY,
        knee_db: 0.0,
        attack_ms,
        release_ms,
        makeup_db: 0.0,
    };
    let mut compressor = Compressor::new(SR, CompressorCoefficients::new(params, SR));
    // Quiet, then 20 dB over the threshold for half a second, then quiet again.
    let quiet = square(-50.0, 4_800);
    let loud = square(-10.0, 24_000);
    let input: Vec<f32> = [&quiet[..], &loud, &square(-50.0, 24_000)].concat();
    let mut left = input.clone();
    let mut right = input.clone();
    compressor.process(&mut left, &mut right);
    let reduction: Vec<f64> = input
        .iter()
        .zip(&left)
        .map(|(&x, &y)| db(x) - db(y))
        .collect();
    assert!(reduction[..quiet.len()].iter().all(|&r| r.abs() < 1e-9));

    // A time constant is how long it takes to go 1 − 1/e of the way.
    let share = 1.0 - (-1.0_f64).exp();
    let rise = &reduction[quiet.len()..];
    let attack = first(rise, |r| r >= 20.0 * share) + 1;
    let fall = &reduction[quiet.len() + loud.len()..];
    let release = first(fall, |r| r <= 20.0 * (1.0 - share)) + 1;
    let expected_attack = (attack_ms * 0.001 * SR) as usize;
    let expected_release = (release_ms * 0.001 * SR) as usize;
    assert!(
        attack.abs_diff(expected_attack) <= 1,
        "attack {attack} samples"
    );
    assert!(
        release.abs_diff(expected_release) <= 1,
        "release {release} samples"
    );
}
