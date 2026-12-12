//! Pitch over time (YIN) and vibrato (MVP design §5.2, step 3).

use std::f64::consts::TAU;
use std::ops::RangeInclusive;

/// YIN's threshold on the normalised difference: the first lag below it is the period.
const YIN_THRESHOLD: f32 = 0.15;
/// Frames quieter than this (RMS) have no pitch.
const SILENCE: f32 = 1e-4;
/// Vibrato rates searched, Hz.
const VIBRATO_RATES: RangeInclusive<f64> = 3.0..=10.0;
/// Step of the vibrato rate search, Hz.
const VIBRATO_STEP: f64 = 0.01;
/// Shallower wobbles than this (peak deviation, cents) don't count as vibrato: below
/// it a player's wobble is too irregular to have a stable rate (the Iowa violin A4's
/// ±3-cent wobble measured 6.4 Hz here and 4.2 Hz in a check over slightly different
/// frames).
pub const MIN_VIBRATO_CENTS: f32 = 5.0;

/// The pitch of each frame in Hz, or `None` where the frame has no clear period.
///
/// Frame `j` is centred on sample `j * hop`; frames too close to either end to hold a
/// full analysis window have no pitch. Periods are searched between `f_min` and `f_max`.
pub fn track(
    signal: &[f32],
    sample_rate: f32,
    hop: usize,
    f_min: f32,
    f_max: f32,
) -> Vec<Option<f32>> {
    let tau_min = ((sample_rate / f_max).floor() as usize).max(2);
    let tau_max = (sample_rate / f_min).ceil() as usize;
    // Integrate over one longest period; the frame also needs a lag beyond it.
    let window = tau_max;
    let span = window + tau_max + 1;
    let mut diff = vec![0.0; tau_max + 2];
    (0..signal.len().div_ceil(hop))
        .map(|j| {
            let start = (j * hop).checked_sub(span / 2)?;
            let frame = signal.get(start..start + span)?;
            yin(frame, window, tau_min, tau_max, sample_rate, &mut diff)
        })
        .collect()
}

/// YIN on one frame (de Cheveigné and Kawahara, 2002): the cumulative-mean-normalised
/// difference, its first dip below [`YIN_THRESHOLD`], refined between lags.
fn yin(
    frame: &[f32],
    window: usize,
    tau_min: usize,
    tau_max: usize,
    sample_rate: f32,
    d: &mut [f32],
) -> Option<f32> {
    let head = &frame[..window];
    let rms = (head.iter().map(|v| v * v).sum::<f32>() / window as f32).sqrt();
    if rms < SILENCE {
        return None;
    }
    d[0] = 1.0;
    let mut running = 0.0;
    for tau in 1..=tau_max + 1 {
        let lagged = &frame[tau..tau + window];
        let s: f32 = head
            .iter()
            .zip(lagged)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        running += s;
        d[tau] = if running > 0.0 {
            s * tau as f32 / running
        } else {
            1.0
        };
    }
    let mut tau = (tau_min..=tau_max).find(|&t| d[t] < YIN_THRESHOLD)?;
    while tau < tau_max && d[tau + 1] < d[tau] {
        tau += 1;
    }
    let (a, b, c) = (d[tau - 1], d[tau], d[tau + 1]);
    let curvature = a - 2.0 * b + c;
    let shift = if curvature > 0.0 {
        (0.5 * (a - c) / curvature).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    Some(sample_rate / (tau as f32 + shift))
}

/// A periodic wobble in pitch: its rate, and its depth as the peak deviation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vibrato {
    pub rate_hz: f32,
    pub depth_cents: f32,
}

impl Vibrato {
    /// Whether the wobble is deep enough to count as vibrato ([`MIN_VIBRATO_CENTS`]).
    pub fn is_vibrato(&self) -> bool {
        self.depth_cents >= MIN_VIBRATO_CENTS
    }
}

/// The strongest periodic wobble in a pitch track given in cents (one value per frame,
/// `frame_rate` frames a second): the sinusoid between 3 and 10 Hz that fits best once
/// slow drift is removed. `None` if the track holds less than two cycles of the slowest.
pub fn wobble(cents: &[f32], frame_rate: f32) -> Option<Vibrato> {
    let frame_rate = f64::from(frame_rate);
    let seconds = cents.len() as f64 / frame_rate;
    if seconds * VIBRATO_RATES.start() < 2.0 {
        return None;
    }
    let wobble = detrend(cents);
    let fit_at = |rate: f64| sinusoid(&wobble, TAU * rate / frame_rate);
    let steps = ((VIBRATO_RATES.end() - VIBRATO_RATES.start()) / VIBRATO_STEP).round() as usize;
    let (rate, depth) = (0..=steps)
        .map(|i| VIBRATO_RATES.start() + i as f64 * VIBRATO_STEP)
        .map(|rate| (rate, fit_at(rate)))
        .fold(
            (0.0, 0.0),
            |best, next| if next.1 > best.1 { next } else { best },
        );
    Some(Vibrato {
        rate_hz: rate as f32,
        depth_cents: depth as f32,
    })
}

/// The track's [`wobble`], if it is deep enough to be vibrato.
pub fn vibrato(cents: &[f32], frame_rate: f32) -> Option<Vibrato> {
    wobble(cents, frame_rate).filter(Vibrato::is_vibrato)
}

/// `values` minus their least-squares parabola, which removes drift slower than vibrato.
fn detrend(values: &[f32]) -> Vec<f64> {
    let n = values.len();
    let u = |i: usize| i as f64 / n as f64 - 0.5;
    // Normal equations for a + b·u + c·u².
    let mut m = [[0.0; 3]; 3];
    let mut r = [0.0; 3];
    for (i, &v) in values.iter().enumerate() {
        let basis = [1.0, u(i), u(i) * u(i)];
        for (row, &bi) in m.iter_mut().zip(&basis) {
            for (cell, &bj) in row.iter_mut().zip(&basis) {
                *cell += bi * bj;
            }
        }
        for (ri, &bi) in r.iter_mut().zip(&basis) {
            *ri += bi * f64::from(v);
        }
    }
    let [a, b, c] = solve3(m, r);
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| f64::from(v) - (a + b * u(i) + c * u(i) * u(i)))
        .collect()
}

/// Solves a 3×3 linear system by Gaussian elimination with partial pivoting; a singular
/// system gives zeros.
fn solve3(mut m: [[f64; 3]; 3], mut r: [f64; 3]) -> [f64; 3] {
    for col in 0..3 {
        let pivot = (col..3)
            .max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))
            .unwrap_or(col);
        m.swap(col, pivot);
        r.swap(col, pivot);
        if m[col][col].abs() < 1e-12 {
            return [0.0; 3];
        }
        for row in col + 1..3 {
            let f = m[row][col] / m[col][col];
            let pivot_row = m[col];
            for (cell, p) in m[row].iter_mut().zip(pivot_row) {
                *cell -= f * p;
            }
            r[row] -= f * r[col];
        }
    }
    let mut x = [0.0; 3];
    for row in (0..3).rev() {
        let known: f64 = (row + 1..3).map(|c| m[row][c] * x[c]).sum();
        x[row] = (r[row] - known) / m[row][row];
    }
    x
}

/// Amplitude of the least-squares sinusoid at `omega` radians per sample in `values`.
fn sinusoid(values: &[f64], omega: f64) -> f64 {
    let (mut cc, mut ss, mut cs, mut vc, mut vs) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, &v) in values.iter().enumerate() {
        let (s, c) = (omega * i as f64).sin_cos();
        cc += c * c;
        ss += s * s;
        cs += c * s;
        vc += v * c;
        vs += v * s;
    }
    let det = cc * ss - cs * cs;
    if det.abs() < 1e-12 {
        return 0.0;
    }
    let a = (vc * ss - vs * cs) / det;
    let b = (vs * cc - vc * cs) / det;
    a.hypot(b)
}

/// Cents from `reference` to `freq`.
pub fn cents(freq: f32, reference: f32) -> f32 {
    1200.0 * (freq / reference).log2()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 44_100.0;
    const HOP: usize = 441;

    /// A tone of `harmonics` harmonics with falling levels, its pitch following
    /// `freq(t)` (Hz at t seconds).
    fn tone(seconds: f32, harmonics: usize, freq: impl Fn(f64) -> f64) -> Vec<f32> {
        let mut phase = 0.0_f64;
        (0..(seconds * SR) as usize)
            .map(|i| {
                phase += freq(i as f64 / f64::from(SR)) / f64::from(SR);
                (1..=harmonics)
                    .map(|k| (TAU * k as f64 * phase).sin() / k as f64)
                    .sum::<f64>() as f32
                    * 0.3
            })
            .collect()
    }

    #[test]
    fn yin_finds_a_steady_pitch_within_a_cent() {
        // Close enough to centre the overtone search, which then refines the pitch.
        let signal = tone(0.5, 12, |_| 445.45);
        let frames = track(&signal, SR, HOP, 300.0, 700.0);
        let found: Vec<f32> = frames.iter().flatten().copied().collect();
        assert!(found.len() > 30, "{} voiced frames", found.len());
        for f in found {
            assert!(cents(f, 445.45).abs() < 1.0, "{f} Hz");
        }
    }

    #[test]
    fn yin_finds_no_pitch_in_silence() {
        let frames = track(&vec![0.0; 22_050], SR, HOP, 60.0, 2000.0);
        assert!(frames.iter().all(Option::is_none));
    }

    #[test]
    fn yin_follows_a_pitch_from_bass_to_treble_without_octave_errors() {
        for f0 in [82.41, 196.0, 440.0, 1046.5] {
            let signal = tone(0.4, 8, |_| f0);
            let frames = track(&signal, SR, HOP, 60.0, 2000.0);
            let found: Vec<f32> = frames.iter().flatten().copied().collect();
            assert!(!found.is_empty());
            for f in found {
                assert!(cents(f, f0 as f32).abs() < 1.0, "{f} Hz for {f0} Hz");
            }
        }
    }

    #[test]
    fn vibrato_rate_and_depth_are_recovered() {
        // 5.5 Hz, ±20 cents around 440 Hz, on a slow upward drift.
        let rate = 5.5;
        let freq = |t: f64| 440.0 * ((20.0 * (TAU * rate * t).sin() + 4.0 * t) / 1200.0).exp2();
        let signal = tone(2.0, 6, freq);
        let frames = track(&signal, SR, HOP, 300.0, 700.0);
        let cents_track: Vec<f32> = frames.iter().flatten().map(|&f| cents(f, 440.0)).collect();
        let v = vibrato(&cents_track, SR / HOP as f32).expect("vibrato");
        assert!((v.rate_hz - 5.5).abs() < 0.05, "{v:?}");
        assert!((v.depth_cents - 20.0).abs() < 1.0, "{v:?}");
    }

    #[test]
    fn a_steady_pitch_has_no_vibrato() {
        let drift: Vec<f32> = (0..200).map(|i| 0.02 * i as f32).collect();
        assert_eq!(vibrato(&drift, 100.0), None);
    }

    #[test]
    fn a_shallow_wobble_is_measured_but_is_not_vibrato() {
        let shallow: Vec<f32> = (0..200)
            .map(|i| 3.0 * (TAU * 6.0 * i as f64 / 100.0).sin() as f32)
            .collect();
        let w = wobble(&shallow, 100.0).expect("long enough");
        assert!((w.rate_hz - 6.0).abs() < 0.05 && (w.depth_cents - 3.0).abs() < 0.1);
        assert_eq!(vibrato(&shallow, 100.0), None);
    }

    #[test]
    fn too_short_a_track_has_no_vibrato() {
        let wobble: Vec<f32> = (0..50)
            .map(|i| 30.0 * (TAU * 5.0 * i as f64 / 100.0).sin() as f32)
            .collect();
        assert_eq!(vibrato(&wobble, 100.0), None);
    }
}
