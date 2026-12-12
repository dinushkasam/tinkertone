//! Short-time spectra, and the overtones tracked through them (MVP design §5.2, step 4).

use std::f32::consts::TAU;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

/// Overtone frames span this many periods. With a Blackman–Harris window, whose main
/// lobe is 8 bins wide and whose leakage beyond it stays under −92 dB, that keeps
/// neighbouring overtones apart.
pub const OVERTONE_PERIODS: f32 = 8.0;
/// Frames are zero-padded to at least this many times their length, for finer peaks.
const PAD: usize = 4;
/// Overtones are searched within this fraction of f0 of where they should be.
const SEARCH: f32 = 0.25;
/// f0 is refined from the overtones up to this one...
pub const REFINE_HARMONICS: usize = 12;
/// ...that are within this many dB of the strongest.
const REFINE_RANGE_DB: f32 = 30.0;

/// The 4-term Blackman–Harris window.
pub fn blackman_harris(len: usize) -> Vec<f32> {
    const A: [f32; 4] = [0.35875, 0.48829, 0.14128, 0.01168];
    let span = (len.max(2) - 1) as f32;
    (0..len)
        .map(|i| {
            let t = TAU * i as f32 / span;
            A[0] - A[1] * t.cos() + A[2] * (2.0 * t).cos() - A[3] * (3.0 * t).cos()
        })
        .collect()
}

/// Power spectra of windowed, zero-padded frames of a signal.
pub struct Spectra {
    window: Vec<f32>,
    fft: Arc<dyn RealToComplex<f32>>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    power: Vec<f32>,
    sample_rate: f32,
    window_sum: f32,
    window_energy: f32,
}

impl Spectra {
    /// Frames of `window` (applied as given), each zero-padded to a power of two of at
    /// least `pad` times its length.
    pub fn new(window: Vec<f32>, pad: usize, sample_rate: f32) -> Self {
        let len = (window.len() * pad).next_power_of_two();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(len);
        let window_sum = window.iter().sum();
        let window_energy = window.iter().map(|w| w * w).sum();
        Self {
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            power: vec![0.0; len / 2 + 1],
            fft,
            window,
            sample_rate,
            window_sum,
            window_energy,
        }
    }

    /// Hz between bins.
    pub fn bin_hz(&self) -> f32 {
        self.sample_rate / self.input.len() as f32
    }

    /// The power spectrum |X|² of the frame centred on sample `centre`; the signal counts
    /// as silent beyond its ends.
    pub fn frame(&mut self, signal: &[f32], centre: usize) -> &[f32] {
        let half = self.window.len() / 2;
        self.input.fill(0.0);
        for (i, (x, w)) in self.input.iter_mut().zip(&self.window).enumerate() {
            if let Some(&s) = (centre + i).checked_sub(half).and_then(|n| signal.get(n)) {
                *x = s * w;
            }
        }
        self.fft
            .process(&mut self.input, &mut self.output)
            .expect("buffers come from the plan");
        for (p, c) in self.power.iter_mut().zip(&self.output) {
            *p = c.norm_sqr();
        }
        &self.power
    }

    /// The amplitude of a sinusoid whose peak has power `power`.
    pub fn amplitude(&self, power: f32) -> f32 {
        2.0 * power.sqrt() / self.window_sum
    }

    /// One-sided power per Hz of noise whose bins have power `power`.
    pub fn density(&self, power: f32) -> f32 {
        2.0 * power / (self.sample_rate * self.window_energy)
    }
}

/// The highest peak between `lo_hz` and `hi_hz` in a power spectrum, refined by fitting a
/// parabola to the decibels around it: its frequency and power.
pub fn peak(power: &[f32], bin_hz: f32, lo_hz: f32, hi_hz: f32) -> Option<(f32, f32)> {
    let lo = ((lo_hz / bin_hz).ceil() as usize).max(1);
    let hi = ((hi_hz / bin_hz).floor() as usize).min(power.len().checked_sub(2)?);
    let m = (lo..=hi).max_by(|&a, &b| power[a].total_cmp(&power[b]))?;
    let db = |i: usize| 10.0 * power[i].max(1e-30).log10();
    let (a, b, c) = (db(m - 1), db(m), db(m + 1));
    let curvature = a - 2.0 * b + c;
    let p = if curvature < 0.0 {
        (0.5 * (a - c) / curvature).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let peak_db = b - 0.25 * (a - c) * p;
    Some(((m as f32 + p) * bin_hz, 10.0_f32.powf(0.1 * peak_db)))
}

/// Overtones over time: per frame, overtone `k`'s amplitude and frequency at index
/// `k - 1`.
#[derive(Clone, Debug, PartialEq)]
pub struct Overtones {
    pub amps: Vec<Vec<f32>>,
    pub freqs: Vec<Vec<f32>>,
}

impl Overtones {
    /// Overtones per frame.
    pub fn count(&self) -> usize {
        self.amps.first().map_or(0, Vec::len)
    }
}

/// The frequency of overtone `k` (1 is the fundamental) of a note at `f0` whose
/// overtones are stretched by `stretch`: fₖ = k·f₀·√(1 + B·k²), as a stiff string's are
/// (MVP design §5.2, step 4). B is 0 for harmonic sounds.
pub fn overtone_freq(k: usize, f0: f32, stretch: f32) -> f32 {
    let k = k as f32;
    k * f0 * (1.0 + stretch * k * k).sqrt()
}

/// Tracks overtones `1..=count` through `signal`, in frames `hop` samples apart, each
/// near [`overtone_freq`] for that frame's pitch (`nominal` where a frame has none) and
/// the stretch.
pub fn track_overtones(
    signal: &[f32],
    sample_rate: f32,
    hop: usize,
    f0: &[Option<f32>],
    nominal: f32,
    count: usize,
    stretch: f32,
) -> Overtones {
    // At high notes 8 periods are a few ms, whose peaks scatter in the noise by cents:
    // a frame spans at least the two hops its level does.
    let window_len = ((OVERTONE_PERIODS * sample_rate / nominal).round() as usize).max(2 * hop);
    let mut spectra = Spectra::new(blackman_harris(window_len), PAD, sample_rate);
    let bin_hz = spectra.bin_hz();
    let nyquist = 0.5 * sample_rate;
    let (mut amps, mut freqs) = (Vec::new(), Vec::new());
    for (j, pitch) in f0.iter().enumerate() {
        let f = pitch.unwrap_or(nominal);
        let power = spectra.frame(signal, j * hop);
        let (mut a, mut fr) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for k in 1..=count {
            let expected = overtone_freq(k, f, stretch);
            let found = peak(
                power,
                bin_hz,
                expected - SEARCH * f,
                (expected + SEARCH * f).min(nyquist),
            );
            let (freq, p) = found.unwrap_or((expected, 0.0));
            a.push(p);
            fr.push(freq);
        }
        amps.push(a.into_iter().map(|p| spectra.amplitude(p)).collect());
        freqs.push(fr);
    }
    Overtones { amps, freqs }
}

/// f0 refined from frame `j`'s overtones: the mean of `fₖ / (k·√(1 + B·k²))`, weighted
/// by power, over the low overtones within [`REFINE_RANGE_DB`] of the strongest.
pub fn refine_f0(overtones: &Overtones, j: usize, stretch: f32) -> Option<f32> {
    let amps = &overtones.amps[j];
    let freqs = &overtones.freqs[j];
    let strongest = amps.iter().copied().fold(0.0_f32, f32::max);
    if strongest <= 0.0 {
        return None;
    }
    let floor = strongest * 10.0_f32.powf(-REFINE_RANGE_DB / 20.0);
    let (mut sum, mut weight) = (0.0_f64, 0.0_f64);
    for (k, (&a, &f)) in amps.iter().zip(freqs).enumerate().take(REFINE_HARMONICS) {
        if a >= floor {
            let w = f64::from(a) * f64::from(a);
            sum += w * f64::from(f) / f64::from(overtone_freq(k + 1, 1.0, stretch));
            weight += w;
        }
    }
    (weight > 0.0).then(|| (sum / weight) as f32)
}

/// Overtones within this many dB of a frame's strongest count in the stretch fit.
const STRETCH_RANGE_DB: f32 = 30.0;
/// The stretch fit starts from this many overtones, doubling them each round: the low
/// overtones of even a strongly stretched string lie near their harmonic places.
const STRETCH_FIRST: usize = 4;
/// Fitted stretches that move no overtone counted by more than this are no stretch,
/// cents: a harmonic note's measured overtones scatter that far.
const STRETCH_MIN_CENTS: f32 = 1.0;

/// The stretch coefficient B of a note at about `f0`, fitted from the frames centred on
/// `centres` by fₖ = k·f₀·√(1 + B·k²), and the f₀ that goes with it.
///
/// Squared, the law is linear in k²: (fₖ / k)² = f₀² + f₀²·B·k². Each round finds the
/// overtones near where the last fit puts them, from the first [`STRETCH_FIRST`] up to
/// `count` (doubling each round), and fits that line by least squares over the frames'
/// overtones within [`STRETCH_RANGE_DB`] of each frame's strongest. A stretch that moves
/// none of them by [`STRETCH_MIN_CENTS`] counts as 0; so does a negative one.
pub fn fit_stretch(
    signal: &[f32],
    sample_rate: f32,
    centres: &[usize],
    f0: f32,
    count: usize,
) -> (f32, f32) {
    let window_len = (OVERTONE_PERIODS * sample_rate / f0).round() as usize;
    let mut spectra = Spectra::new(blackman_harris(window_len), PAD, sample_rate);
    let bin_hz = spectra.bin_hz();
    let nyquist = 0.5 * sample_rate;
    let frames: Vec<Vec<f32>> = centres
        .iter()
        .map(|&c| spectra.frame(signal, c).to_vec())
        .collect();
    let (mut fit_f0, mut stretch) = (f0, 0.0_f32);
    let mut used = STRETCH_FIRST.min(count);
    loop {
        // (k², (fₖ / k)²) for every overtone counted.
        let mut points: Vec<(f64, f64)> = Vec::new();
        let mut top = 0;
        for power in &frames {
            let found: Vec<Option<(f32, f32)>> = (1..=used)
                .map(|k| {
                    let expected = overtone_freq(k, fit_f0, stretch);
                    let hi = (expected + SEARCH * fit_f0).min(nyquist);
                    peak(power, bin_hz, expected - SEARCH * fit_f0, hi)
                })
                .collect();
            let strongest = found.iter().flatten().map(|p| p.1).fold(0.0_f32, f32::max);
            let floor = strongest * 10.0_f32.powf(-STRETCH_RANGE_DB / 10.0);
            for (k, p) in found.iter().enumerate() {
                if let Some((freq, power)) = *p
                    && power >= floor
                    && strongest > 0.0
                {
                    let k = (k + 1) as f64;
                    points.push((k * k, (f64::from(freq) / k).powi(2)));
                    top = top.max(k as usize);
                }
            }
        }
        if let Some((intercept, slope)) = line_fit(&points)
            && intercept > 0.0
        {
            fit_f0 = intercept.sqrt() as f32;
            stretch = (slope / intercept) as f32;
        }
        if used >= count {
            let moved =
                1200.0 * (overtone_freq(top.max(1), 1.0, stretch) / top.max(1) as f32).log2();
            if stretch <= 0.0 || moved < STRETCH_MIN_CENTS {
                stretch = 0.0;
            }
            return (fit_f0, stretch);
        }
        used = (2 * used).min(count);
    }
}

/// The least-squares line through `points`: its intercept and slope; `None` if the
/// points don't spread in x.
fn line_fit(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    let (sx, sy) = points
        .iter()
        .fold((0.0, 0.0), |(sx, sy), &(x, y)| (sx + x, sy + y));
    let (mx, my) = (sx / n, sy / n);
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for &(x, y) in points {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
    }
    (sxx > 0.0).then(|| {
        let slope = sxy / sxx;
        (my - slope * mx, slope)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 44_100.0;
    const HOP: usize = 441;

    fn harmonic_tone(f0: f32, amps: &[f32], seconds: f32) -> Vec<f32> {
        (0..(seconds * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                amps.iter()
                    .enumerate()
                    .map(|(k, a)| a * (TAU * (k + 1) as f32 * f0 * t).sin())
                    .sum()
            })
            .collect()
    }

    #[test]
    fn overtone_levels_and_frequencies_are_recovered() {
        // Levels from 0 down to −60 dB.
        let amps: Vec<f32> = (0..20)
            .map(|k| 0.2 * 10.0_f32.powf(-3.0 * k as f32 / 20.0))
            .collect();
        let signal = harmonic_tone(445.45, &amps, 0.5);
        let frames = signal.len() / HOP;
        let f0 = vec![Some(445.45); frames];
        let tracked = track_overtones(&signal, SR, HOP, &f0, 445.45, 20, 0.0);
        for j in frames / 4..3 * frames / 4 {
            for (k, (&a, &f)) in tracked.amps[j].iter().zip(&tracked.freqs[j]).enumerate() {
                let error_db = 20.0 * (a / amps[k]).log10();
                assert!(error_db.abs() < 0.05, "harmonic {}: {error_db} dB", k + 1);
                let cents = 1200.0 * (f / ((k + 1) as f32 * 445.45)).log2();
                assert!(cents.abs() < 0.1, "harmonic {}: {f} Hz", k + 1);
            }
            let refined = refine_f0(&tracked, j, 0.0).unwrap();
            assert!((refined - 445.45).abs() < 0.01, "{refined}");
        }
    }

    #[test]
    fn a_missing_overtone_measures_far_below_its_neighbours() {
        let mut amps = vec![0.2; 8];
        amps[4] = 0.0;
        let signal = harmonic_tone(440.0, &amps, 0.3);
        let frames = signal.len() / HOP;
        let f0 = vec![Some(440.0); frames];
        let tracked = track_overtones(&signal, SR, HOP, &f0, 440.0, 8, 0.0);
        let j = frames / 2;
        assert!(tracked.amps[j][4] < 0.2 * 1e-4, "{}", tracked.amps[j][4]);
    }

    #[test]
    fn white_noise_density_is_measured_in_power_per_hz() {
        // Uniform noise in [-1, 1) has variance 1/3: one-sided density 2 / (3 · SR).
        let mut state = 0x1234_5678_u32;
        let noise: Vec<f32> = (0..SR as usize)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as f32 / u32::MAX as f32 * 2.0 - 1.0
            })
            .collect();
        let mut spectra = Spectra::new(blackman_harris(2048), 1, SR);
        let mut total = 0.0;
        let mut count = 0;
        for centre in (2048..noise.len() - 2048).step_by(1024) {
            let power = spectra.frame(&noise, centre).to_vec();
            for &p in &power[10..power.len() - 10] {
                total += spectra.density(p);
                count += 1;
            }
        }
        let measured = total / count as f32;
        let expected = 2.0 / (3.0 * SR);
        assert!((10.0 * (measured / expected).log10()).abs() < 0.2);
    }
}
