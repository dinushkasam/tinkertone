//! The look-ahead limiter (T6.6): it never passes its ceiling, and below it it is a pure
//! delay of its latency.

use proptest::prelude::*;
use synth_core::effects::{Limiter, LimiterCoefficients, LimiterParams};

const SR: f32 = 48_000.0;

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

fn sine(freq: f32, level: f32, i: usize) -> f32 {
    level * (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin()
}

fn square(half_period: usize, level: f32, i: usize) -> f32 {
    if (i / half_period).is_multiple_of(2) {
        level
    } else {
        -level
    }
}

/// Hard signals, left and right, each half a second.
fn hard_signals() -> Vec<(&'static str, Vec<f32>, Vec<f32>)> {
    let n = 24_000;
    let bursts = |freq: f32, level: f32| -> Vec<f32> {
        // 30 ms on, 30 ms off.
        (0..n)
            .map(|i: usize| {
                if (i / 1_440).is_multiple_of(2) {
                    sine(freq, level, i)
                } else {
                    0.0
                }
            })
            .collect()
    };
    let mut impulses = vec![0.0_f32; n];
    for (k, level) in [1.0, -8.0, 0.95, 3.0, -1.5].into_iter().enumerate() {
        impulses[1_000 + 4_000 * k] = level;
        // A second one right after, louder still.
        impulses[1_001 + 4_000 * k] = -2.0 * level;
    }
    let squares = |half_period: usize, level: f32| -> Vec<f32> {
        (0..n).map(|i| square(half_period, level, i)).collect()
    };
    let loud_noise: Vec<f32> = noise(7, n).iter().map(|x| 3.0 * x).collect();
    vec![
        (
            "full-scale 1 kHz bursts",
            bursts(1_000.0, 1.0),
            bursts(1_000.0, 1.0),
        ),
        (
            "+12 dB 100 Hz bursts",
            bursts(100.0, 4.0),
            bursts(100.0, 0.5),
        ),
        ("impulses", impulses.clone(), vec![0.0; n]),
        ("50 Hz square", squares(480, 1.0), squares(480, 1.0)),
        ("+6 dB 5 kHz square", squares(5, 2.0), squares(5, -2.0)),
        ("full-scale 12 kHz square", squares(2, 1.0), impulses),
        ("+10 dB noise", loud_noise, noise(8, n)),
    ]
}

#[test]
fn the_output_never_passes_the_ceiling() {
    for ceiling_db in [-1.0, -6.0, 0.0] {
        let coefficients = LimiterCoefficients::new(LimiterParams { ceiling_db }, SR);
        let ceiling = 10.0_f32.powf(ceiling_db / 20.0);
        for (name, mut left, mut right) in hard_signals() {
            let mut limiter = Limiter::new(SR, coefficients);
            limiter.process(&mut left, &mut right);
            let peak = left
                .iter()
                .chain(&right)
                .fold(0.0_f32, |p, x| p.max(x.abs()));
            assert!(
                peak <= ceiling,
                "{name} at {ceiling_db} dB: peak {peak} > {ceiling}"
            );
            // It turns the signal down no further than it must: every signal here
            // reaches the ceiling within 0.01 dB.
            assert!(
                peak > ceiling * 0.998_85,
                "{name} at {ceiling_db} dB: peak {peak}"
            );
        }
    }
}

proptest! {
    /// Noise up to +26 dB, each value held for a random number of samples, so it has
    /// steps, spikes and plateaus, under random ceilings.
    #[test]
    fn random_loud_signals_never_pass_the_ceiling(
        seed in any::<u32>(),
        level in 0.5_f32..20.0,
        hold in 1_usize..200,
        ceiling_db in -12.0_f32..0.0,
    ) {
        let held = |seed| -> Vec<f32> {
            let values = noise(seed, 4_800);
            (0..4_800).map(|i| level * values[i / hold]).collect()
        };
        let (mut left, mut right) = (held(seed), held(seed ^ 0x5555));
        let coefficients = LimiterCoefficients::new(LimiterParams { ceiling_db }, SR);
        let ceiling = 10.0_f32.powf(ceiling_db / 20.0);
        Limiter::new(SR, coefficients).process(&mut left, &mut right);
        let peak = left.iter().chain(&right).fold(0.0_f32, |p, x| p.max(x.abs()));
        prop_assert!(peak <= ceiling, "peak {} > {}", peak, ceiling);
    }
}

#[test]
fn a_steady_square_wave_comes_out_at_the_ceiling() {
    let mut limiter = Limiter::new(SR, LimiterCoefficients::new(LimiterParams::default(), SR));
    let mut left: Vec<f32> = (0..24_000).map(|i| square(480, 1.0, i)).collect();
    let mut right = left.clone();
    limiter.process(&mut left, &mut right);
    let reduction = limiter.gain_reduction_db();
    assert!((reduction - 1.0).abs() < 1e-4, "{reduction} dB shown");
    let level = 20.0 * left[left.len() - 1].abs().log10();
    assert!((level + 1.0).abs() < 1e-4, "{level} dB");
}

#[test]
fn under_the_ceiling_the_output_is_the_input_delayed_by_the_latency() {
    for (sample_rate, latency) in [(48_000.0, 96), (44_100.0, 88), (192_000.0, 384)] {
        let mut limiter = Limiter::new(
            sample_rate,
            LimiterCoefficients::new(LimiterParams::default(), sample_rate),
        );
        assert_eq!(limiter.latency(), latency);
        // Peaks of 0.89, just under −1 dBFS.
        let left: Vec<f32> = noise(1, 10_000).iter().map(|x| 0.89 * x).collect();
        let right: Vec<f32> = noise(2, 10_000).iter().map(|x| 0.89 * x).collect();
        let (mut l, mut r) = (left.clone(), right.clone());
        limiter.process(&mut l, &mut r);
        assert!(l[..latency].iter().chain(&r[..latency]).all(|&x| x == 0.0));
        assert_eq!(l[latency..], left[..10_000 - latency]);
        assert_eq!(r[latency..], right[..10_000 - latency]);
        assert_eq!(limiter.gain_reduction_db(), 0.0);
    }
}

#[test]
fn a_blocks_deepest_reduction_is_reported_wherever_in_it_it_falls() {
    let coefficients = LimiterCoefficients::new(LimiterParams::default(), SR);
    // A click four times over the ceiling at sample 400: its deepest reduction comes out
    // with it, a look-ahead later, at 496, halfway through a block of 32.
    let mut click = vec![0.0_f32; 1_024];
    click[400] = 4.0;
    let mut alone = Limiter::new(SR, coefficients);
    let deepest = (click.iter())
        .map(|&x| {
            alone.process(&mut [x], &mut [x]);
            alone.gain_reduction_db()
        })
        .fold(0.0_f32, f32::max);
    assert!(deepest > 12.0, "{deepest} dB");
    let mut limiter = Limiter::new(SR, coefficients);
    let (mut left, mut right) = (click.clone(), click);
    let reported = (left.chunks_mut(32).zip(right.chunks_mut(32)))
        .map(|(l, r)| {
            limiter.process(l, r);
            limiter.gain_reduction_db()
        })
        .fold(0.0_f32, f32::max);
    assert_eq!(reported, deepest);
}
