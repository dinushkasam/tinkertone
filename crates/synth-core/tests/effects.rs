//! What every effect does (T6.6): it renders the same twice, however its blocks are cut,
//! and its feedback tails end in exact silence rather than subnormal numbers.

use synth_core::effects::{
    Compressor, CompressorCoefficients, CompressorParams, Delay, DelayCoefficients, DelayParams,
    DelayTime, Eq, EqCoefficients, EqParams, Limiter, LimiterCoefficients, LimiterParams, LowCut,
    Peak, Reverb, ReverbCoefficients, ReverbParams, Shelf,
};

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

fn eq_params(gain_db: f32) -> EqParams {
    EqParams {
        on: true,
        low_cut: LowCut {
            on: true,
            freq_hz: 60.0,
        },
        low_shelf: Shelf {
            freq_hz: 200.0,
            gain_db: -gain_db,
        },
        peak: Peak {
            freq_hz: 1_500.0,
            gain_db,
            q: 3.0,
        },
        high_shelf: Shelf {
            freq_hz: 6_000.0,
            gain_db,
        },
    }
}

fn compressor_params(threshold_db: f32) -> CompressorParams {
    CompressorParams {
        threshold_db,
        ratio: 4.0,
        knee_db: 6.0,
        attack_ms: 3.0,
        release_ms: 80.0,
        makeup_db: 4.0,
    }
}

fn reverb_params(size: f32) -> ReverbParams {
    ReverbParams {
        size,
        decay_s: 1.5,
        damping: 0.4,
        pre_delay_ms: 12.0,
        width: 0.8,
    }
}

fn delay_params(ms: f32) -> DelayParams {
    DelayParams {
        time: DelayTime::Ms(ms),
        feedback: 0.7,
        high_cut_hz: 5_000.0,
        ping_pong: true,
    }
}

/// One of each effect, built and then changed with `set`.
trait Effect {
    fn build() -> Self;
    fn change(&mut self);
    fn process(&mut self, left: &mut [f32], right: &mut [f32]);
}

impl Effect for Eq {
    fn build() -> Self {
        Eq::new(SR, EqCoefficients::new(eq_params(6.0), SR))
    }
    fn change(&mut self) {
        self.set(EqCoefficients::new(eq_params(-6.0), SR));
    }
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        Eq::process(self, left, right);
    }
}

impl Effect for Compressor {
    fn build() -> Self {
        Compressor::new(
            SR,
            CompressorCoefficients::new(compressor_params(-12.0), SR),
        )
    }
    fn change(&mut self) {
        self.set(CompressorCoefficients::new(compressor_params(-24.0), SR));
    }
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        Compressor::process(self, left, right);
    }
}

impl Effect for Reverb {
    fn build() -> Self {
        Reverb::new(SR, ReverbCoefficients::new(reverb_params(0.3), SR))
    }
    fn change(&mut self) {
        self.set(ReverbCoefficients::new(reverb_params(0.9), SR));
    }
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        Reverb::process(self, left, right);
    }
}

impl Effect for Delay {
    fn build() -> Self {
        Delay::new(SR, DelayCoefficients::new(delay_params(90.0), 120.0, SR))
    }
    fn change(&mut self) {
        self.set(DelayCoefficients::new(delay_params(130.0), 120.0, SR));
    }
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        Delay::process(self, left, right);
    }
}

impl Effect for Limiter {
    fn build() -> Self {
        Limiter::new(SR, LimiterCoefficients::new(LimiterParams::default(), SR))
    }
    fn change(&mut self) {
        self.set(LimiterCoefficients::new(
            LimiterParams { ceiling_db: -4.0 },
            SR,
        ));
    }
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        Limiter::process(self, left, right);
    }
}

/// Loud noise through a fresh effect, in blocks of the sizes `blocks` cycles through,
/// changing its setting a third of the way in.
fn render<E: Effect>(blocks: &[usize]) -> (Vec<f32>, Vec<f32>) {
    let n = 48_000;
    let mut effect = E::build();
    let mut left: Vec<f32> = noise(3, n).iter().map(|x| 1.5 * x).collect();
    let mut right: Vec<f32> = noise(4, n).iter().map(|x| 1.5 * x).collect();
    let mut sizes = blocks.iter().cycle();
    let mut start = 0;
    for stop in [n / 3, n] {
        while start < stop {
            let end = (start + sizes.next().unwrap()).min(stop);
            effect.process(&mut left[start..end], &mut right[start..end]);
            start = end;
        }
        effect.change();
    }
    (left, right)
}

fn renders_alike<E: Effect>(name: &str) {
    let once = render::<E>(&[512]);
    assert!(once.0.iter().any(|&x| x != 0.0), "{name} renders sound");
    assert_eq!(once, render::<E>(&[512]), "{name} renders the same twice");
    assert_eq!(
        once,
        render::<E>(&[1, 37, 512, 4_000, 3]),
        "{name} renders the same in other blocks"
    );
}

#[test]
fn every_effect_renders_bit_identically_twice_and_in_any_blocks() {
    renders_alike::<Eq>("the EQ");
    renders_alike::<Compressor>("the compressor");
    renders_alike::<Reverb>("the reverb");
    renders_alike::<Delay>("the delay");
    renders_alike::<Limiter>("the limiter");
}

/// An impulse on both sides through `process`, `seconds` long.
fn tail(seconds: f32, mut process: impl FnMut(&mut [f32], &mut [f32])) -> Vec<f32> {
    let n = (seconds * SR) as usize;
    let mut left = vec![0.0_f32; n];
    let mut right = vec![0.0_f32; n];
    left[0] = 1.0;
    right[0] = 1.0;
    process(&mut left, &mut right);
    left.extend(right);
    left
}

/// Checks that `tail` (both sides) holds no subnormal number, and that it is silent
/// from `silent_from` seconds on.
fn ends_in_zero(name: &str, tail: &[f32], silent_from: f32) {
    assert!(
        tail.iter().all(|x| !x.is_subnormal()),
        "{name}'s tail holds subnormals"
    );
    let half = tail.len() / 2;
    let from = (silent_from * SR) as usize;
    for side in [&tail[..half], &tail[half..]] {
        assert!(side[..from].iter().any(|&x| x != 0.0), "{name} sounds");
        assert!(
            side[from..].iter().all(|&x| x == 0.0),
            "{name} is still sounding at {silent_from} s"
        );
    }
}

#[test]
fn feedback_tails_reach_exact_zero_instead_of_subnormals() {
    // Each tail falls below 10⁻²⁰ well before the time given, and would linger for
    // longer still in subnormals (below 1.2 × 10⁻³⁸) without the flush.

    // Halving every 10 ms: below 10⁻²⁰ after 67 repeats, 0.67 s.
    let mut delay = Delay::new(
        SR,
        DelayCoefficients::new(
            DelayParams {
                time: DelayTime::Ms(10.0),
                feedback: 0.5,
                high_cut_hz: 20_000.0,
                ping_pong: false,
            },
            120.0,
            SR,
        ),
    );
    ends_in_zero("the delay", &tail(1.5, |l, r| delay.process(l, r)), 0.8);

    // 60 dB per 0.2 s: 400 dB down after 1.33 s.
    let mut reverb = Reverb::new(
        SR,
        ReverbCoefficients::new(
            ReverbParams {
                size: 0.2,
                decay_s: 0.2,
                damping: 0.0,
                pre_delay_ms: 0.0,
                width: 1.0,
            },
            SR,
        ),
    );
    ends_in_zero("the reverb", &tail(2.5, |l, r| reverb.process(l, r)), 1.6);

    // A +12 dB peak with Q 10 at 1 kHz rings on poles of Q 20, falling 8.7 dB every
    // 2 × 20 / ω = 6.4 ms: 400 dB down after 0.3 s.
    let ringing = EqParams {
        peak: Peak {
            freq_hz: 1_000.0,
            gain_db: 12.0,
            q: 10.0,
        },
        ..EqParams::default()
    };
    let mut eq = Eq::new(SR, EqCoefficients::new(ringing, SR));
    ends_in_zero("the EQ", &tail(1.0, |l, r| eq.process(l, r)), 0.4);

    // The compressor's gain reduction releases to exactly 0 dB.
    let mut compressor = Compressor::new(
        SR,
        CompressorCoefficients::new(compressor_params(-30.0), SR),
    );
    let mut left = vec![0.5_f32; 4_800];
    left.extend(vec![0.0_f32; 4 * 48_000]);
    let mut right = left.clone();
    compressor.process(&mut left, &mut right);
    assert_eq!(compressor.gain_reduction_db(), 0.0);
}
