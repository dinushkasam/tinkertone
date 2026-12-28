//! The delay (T6.6): echo times in ms and note values, repeats through the feedback and
//! the high cut, and ping-pong, measured from impulse responses.

use realfft::RealFftPlanner;
use synth_core::effects::{Delay, DelayCoefficients, DelayParams, DelayTime, QUIET_LEVEL};

const SR: f32 = 48_000.0;

fn params(time: DelayTime, feedback: f32, high_cut_hz: f32, ping_pong: bool) -> DelayParams {
    DelayParams {
        time,
        feedback,
        high_cut_hz,
        ping_pong,
    }
}

/// The delay's response, left and right, to an impulse of `left` and `right`.
fn impulse_response(
    params: DelayParams,
    bpm: f64,
    (left, right): (f32, f32),
    n: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut delay = Delay::new(SR, DelayCoefficients::new(params, bpm, SR));
    let mut l = vec![0.0_f32; n];
    let mut r = vec![0.0_f32; n];
    l[0] = left;
    r[0] = right;
    delay.process(&mut l, &mut r);
    (l, r)
}

#[test]
fn the_echo_arrives_at_the_set_time_in_ms_and_in_note_values() {
    let cases = [
        (DelayTime::Ms(250.0), 120.0, 12_000),
        // A dotted eighth at 120 bpm: 0.375 s.
        (DelayTime::Note(0.1875), 120.0, 18_000),
        // A quarter note at 90 bpm: 2/3 s.
        (DelayTime::Note(0.25), 90.0, 32_000),
        // An eighth-note triplet at 100 bpm: 0.2 s.
        (DelayTime::Note(1.0 / 12.0), 100.0, 9_600),
    ];
    for (time, bpm, samples) in cases {
        let (l, r) = impulse_response(params(time, 0.5, 20_000.0, false), bpm, (1.0, 1.0), 40_000);
        for side in [&l, &r] {
            let first = side.iter().position(|&x| x != 0.0).unwrap();
            assert_eq!(first, samples, "{time:?} at {bpm} bpm");
            // The first echo is the input itself; the high cut is in the feedback path.
            assert_eq!(side[first], 1.0);
        }
    }
}

#[test]
fn each_repeat_falls_by_the_feedback_and_the_high_cut_darkens_it() {
    // 100 ms, so each repeat's window of 4800 samples has bins every 10 Hz.
    let (feedback, cutoff, period) = (0.6_f32, 2_000.0_f32, 4_800);
    let (l, _) = impulse_response(
        params(DelayTime::Ms(100.0), feedback, cutoff, false),
        120.0,
        (1.0, 0.0),
        7 * period,
    );
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(period);
    let spectrum = |repeat: usize| {
        let mut window = l[repeat * period..(repeat + 1) * period].to_vec();
        let mut bins = fft.make_output_vec();
        fft.process(&mut window, &mut bins).unwrap();
        bins.iter()
            .map(|b| 20.0 * f64::from(b.norm()).log10())
            .collect::<Vec<_>>()
    };
    // The one-pole low-pass's gain: the analogue filter's at the frequency the bilinear
    // transform maps there.
    let high_cut_db = |hz: f32| {
        let ratio = f64::from((std::f32::consts::PI * hz / SR).tan())
            / f64::from((std::f32::consts::PI * cutoff / SR).tan());
        -10.0 * (1.0 + ratio * ratio).log10()
    };
    let feedback_db = 20.0 * f64::from(feedback).log10();
    // Each repeat within 0.01 dB of the one before times both (measured 0.0001 dB).
    for repeat in 1..6 {
        let (this, next) = (spectrum(repeat), spectrum(repeat + 1));
        for hz in [100.0, cutoff, 8_000.0] {
            let bin = (hz / 10.0) as usize;
            let fall = next[bin] - this[bin];
            let expected = feedback_db + high_cut_db(hz);
            assert!(
                (fall - expected).abs() < 0.01,
                "repeat {repeat} at {hz} Hz: {fall:.4} dB, not {expected:.4}"
            );
        }
    }
    // At the cutoff, each pass takes 3 dB more than the feedback does.
    assert!((high_cut_db(cutoff) + 3.0103).abs() < 1e-3);
}

/// The window around echo `k` of an echo every `period` samples.
fn echo(side: &[f32], k: usize, period: usize) -> &[f32] {
    &side[k * period..(k + 1) * period]
}

#[test]
fn ping_pong_alternates_sides_starting_on_the_left() {
    let period = 4_800;
    let pong = params(DelayTime::Ms(100.0), 0.5, 20_000.0, true);
    for input in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (l, r) = impulse_response(pong, 120.0, input, 7 * period);
        assert!(echo(&l, 0, period).iter().all(|&x| x == 0.0));
        assert!(echo(&r, 0, period).iter().all(|&x| x == 0.0));
        for k in 1..7 {
            let (lit, dark) = if k % 2 == 1 { (&l, &r) } else { (&r, &l) };
            assert!(
                echo(dark, k, period).iter().all(|&x| x == 0.0),
                "{input:?} echo {k}"
            );
            assert!(
                echo(lit, k, period).iter().any(|&x| x != 0.0),
                "{input:?} echo {k}"
            );
        }
        // The input, summed to mono, starts the first echo on the left.
        assert_eq!(l[period], 0.5 * (input.0 + input.1));
    }
    // Without ping-pong, each side echoes on its own side.
    let (l, r) = impulse_response(
        params(DelayTime::Ms(100.0), 0.5, 20_000.0, false),
        120.0,
        (1.0, 0.0),
        7 * period,
    );
    assert!(r.iter().all(|&x| x == 0.0));
    assert!((1..7).all(|k| echo(&l, k, period).iter().any(|&x| x != 0.0)));
}

#[test]
fn a_delay_falls_silent_with_its_last_echo_and_a_longer_time_then_replays_nothing() {
    let at = |ms| {
        let echoes = params(DelayTime::Ms(ms), 0.1, 20_000.0, false);
        DelayCoefficients::new(echoes, 120.0, SR)
    };
    // 2 s of a steady 0.5 fill its lines; then its echoes fall 20 dB every 100 ms.
    let mut delay = Delay::new(SR, at(100.0));
    let (mut l, mut r) = (vec![0.5_f32; 96_000], vec![0.5_f32; 96_000]);
    delay.process(&mut l, &mut r);
    // Silence in, a block at a time as the engine runs it, until it says it is silent.
    let mut out = Vec::new();
    while !delay.is_silent() {
        assert!(out.len() < 480_000, "still sounding after 10 s");
        let (mut l, mut r) = ([0.0_f32; 32], [0.0_f32; 32]);
        delay.process(&mut l, &mut r);
        out.extend(l.iter().zip(&r).map(|(l, r)| l.abs().max(r.abs())));
    }
    let last = out.iter().rposition(|&s| s >= QUIET_LEVEL).unwrap();
    let after = (out.len() - last) as f32 / SR;
    assert!(after < 0.01, "silent {after} s after its last echo");
    // The engine leaves it out now. A longer time later reaches back into the steady 0.5
    // its lines still hold, and must not play it.
    delay.set(at(1_000.0));
    let (mut l, mut r) = (vec![0.0_f32; 96_000], vec![0.0_f32; 96_000]);
    delay.process(&mut l, &mut r);
    assert!(l.iter().chain(&r).all(|&s| s == 0.0));
}

#[test]
fn under_a_tempo_ramp_each_echo_lands_where_the_tempo_puts_its_tap() {
    // A quarter note while the tempo glides from 90 to 130 BPM over 2 s, given block by
    // block as the engine gives it: each block's tap glides to the time at its end.
    const BLOCK: usize = 32;
    let ramp = 96_000.0;
    let bpm = |at: f64| 90.0 + 40.0 * (at / ramp).min(1.0);
    let time = |at: f64| 60.0 / bpm(at) * f64::from(SR);
    let quarter = params(DelayTime::Note(0.25), 0.0, 20_000.0, false);
    let mut delay = Delay::new(SR, DelayCoefficients::new(quarter, bpm(0.0), SR));
    let n = 160_000;
    let impulses: Vec<usize> = (0..130_000).step_by(3_001).collect();
    let mut l = vec![0.0_f32; n];
    for &i in &impulses {
        l[i] = 1.0;
    }
    let mut r = l.clone();
    for (block, (bl, br)) in l.chunks_mut(BLOCK).zip(r.chunks_mut(BLOCK)).enumerate() {
        delay.glide_tempo(bpm(((block + 1) * BLOCK) as f64), SR);
        delay.process(bl, br);
    }
    for &i in &impulses {
        // Each block's tap reaches the time at its end on its last sample, so sample m
        // reads time(m + 1) back: its echo of i is where m - time(m + 1) = i.
        let (mut lo, mut hi) = (i as f64, i as f64 + 40_000.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if mid - time(mid + 1.0) < i as f64 {
                lo = mid
            } else {
                hi = mid
            }
        }
        let around = (lo as usize - 4)..(lo as usize + 6);
        let weight: f32 = l[around.clone()].iter().sum();
        let centre: f64 = around
            .clone()
            .map(|m| m as f64 * f64::from(l[m]))
            .sum::<f64>()
            / f64::from(weight);
        // The shortening tap squeezes each echo, as a tape's pitch rises: under the ramp
        // it sums to a little under 1.
        assert!((0.8..=1.0).contains(&weight), "impulse {i}: {weight}");
        assert!(
            (centre - lo).abs() < 0.1,
            "impulse {i}: at {centre}, not {lo}"
        );
        l[around].fill(0.0);
    }
    // Nothing else sounds: no crossfade's second tap.
    assert!(l.iter().all(|&s| s == 0.0));
}

#[test]
fn a_new_time_or_setting_mid_ramp_crossfades_from_the_tap_between_samples() {
    // A 3 kHz sine through a quarter note's echo, the tap glided to 24 000.5 samples
    // and held there; then a tempo step, or a new feedback, crossfades it away. A jump
    // to a whole sample would put a kink in the sine, a peak in its second difference.
    const BLOCK: usize = 32;
    let half = 2_880_000.0 / 24_000.5;
    let quarter = params(DelayTime::Note(0.25), 0.0, 20_000.0, false);
    let w = 2.0 * std::f64::consts::PI * 3_000.0 / f64::from(SR);
    let n = 30_000;
    let interrupted = 28_000;
    for interrupt in [
        (|delay: &mut Delay| delay.set_tempo(120.0, SR)) as fn(&mut Delay),
        |delay| {
            let fed = params(DelayTime::Note(0.25), 0.3, 20_000.0, false);
            delay.set(DelayCoefficients::new(fed, 2_880_000.0 / 24_000.5, SR));
        },
    ] {
        let mut delay = Delay::new(SR, DelayCoefficients::new(quarter, 120.0, SR));
        let mut l: Vec<f32> = (0..n).map(|i| (w * i as f64).sin() as f32).collect();
        let mut r = l.clone();
        let blocks = l.chunks_mut(BLOCK).zip(r.chunks_mut(BLOCK)).enumerate();
        for (block, (bl, br)) in blocks {
            let at = block * BLOCK;
            if at == interrupted {
                interrupt(&mut delay);
            } else if at < interrupted {
                // Over 16 blocks from sample 25 600, the tap glides by half a sample.
                let along = (at.saturating_sub(25_600) as f64 / (16 * BLOCK) as f64).min(1.0);
                delay.glide_tempo(120.0 + (half - 120.0) * along, SR);
            }
            delay.process(bl, br);
        }
        let kink = |from: usize, to: usize| {
            (from..to)
                .map(|i| (l[i + 1] - 2.0 * l[i] + l[i - 1]).abs())
                .fold(0.0, f32::max)
        };
        let held = kink(26_500, interrupted);
        assert!(held > 0.1, "the echo sounds: {held}");
        let after = kink(interrupted - 10, interrupted + 1_200);
        assert!(after < 1.05 * held, "{after} after, {held} before");
    }
}
