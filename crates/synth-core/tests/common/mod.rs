//! Signal analysis for the render tests.

// Each test file compiles this module on its own and uses only some of the helpers.
#![allow(dead_code)]

use realfft::RealFftPlanner;

/// Frequency of a periodic signal, from its rising zero crossings (linearly interpolated).
pub fn zero_crossing_frequency(signal: &[f32], sample_rate: f32) -> f64 {
    let crossings: Vec<f64> = signal
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + f64::from(w[0]) / f64::from(w[0] - w[1]))
        .collect();
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (crossings.len() - 1) as f64 / (last - first) * f64::from(sample_rate)
}

/// Magnitude spectrum under a 4-term Blackman-Harris window (side lobes below -92 dB),
/// with the width of one bin in Hz.
fn spectrum(signal: &[f32], sample_rate: f32) -> (Vec<f64>, f64) {
    let n = signal.len();
    let mut input: Vec<f32> = signal
        .iter()
        .enumerate()
        .map(|(i, &s)| s * blackman_harris(i, n))
        .collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
    let mut bins = fft.make_output_vec();
    fft.process(&mut input, &mut bins).unwrap();
    let magnitudes = bins.iter().map(|b| f64::from(b.norm())).collect();
    (magnitudes, f64::from(sample_rate) / n as f64)
}

fn blackman_harris(i: usize, n: usize) -> f32 {
    let x = std::f64::consts::TAU * i as f64 / n as f64;
    (0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos()) as f32
}

/// The strongest magnitude within 8 bins of `freq`.
fn peak_near(magnitudes: &[f64], bin_hz: f64, freq: f64) -> f64 {
    let centre = (freq / bin_hz).round() as usize;
    let range = centre.saturating_sub(8)..(centre + 9).min(magnitudes.len());
    magnitudes[range].iter().copied().fold(0.0, f64::max)
}

/// The strongest spectral component that is not near a harmonic of `f0` (or DC), in dB
/// relative to the fundamental. "Near" means within 8 bins, beyond the window's leakage.
pub fn inharmonic_db(signal: &[f32], sample_rate: f32, f0: f64) -> f64 {
    let (magnitudes, bin_hz) = spectrum(signal, sample_rate);
    let worst = magnitudes
        .iter()
        .enumerate()
        .filter(|&(k, _)| {
            let freq = k as f64 * bin_hz;
            (freq - (freq / f0).round() * f0).abs() > 8.0 * bin_hz
        })
        .map(|(_, &m)| m)
        .fold(0.0, f64::max);
    20.0 * (worst / peak_near(&magnitudes, bin_hz, f0)).log10()
}

/// Level of harmonic `h` of `f0`, in dB relative to the fundamental.
pub fn harmonic_db(signal: &[f32], sample_rate: f32, f0: f64, h: u32) -> f64 {
    let (magnitudes, bin_hz) = spectrum(signal, sample_rate);
    let harmonic = peak_near(&magnitudes, bin_hz, f64::from(h) * f0);
    20.0 * (harmonic / peak_near(&magnitudes, bin_hz, f0)).log10()
}

/// Magnitude of harmonic `h` of `f0`, in the windowed spectrum's own units: comparable
/// between signals of the same length.
pub fn harmonic_magnitude(signal: &[f32], sample_rate: f32, f0: f64, h: u32) -> f64 {
    let (magnitudes, bin_hz) = spectrum(signal, sample_rate);
    peak_near(&magnitudes, bin_hz, f64::from(h) * f0)
}

/// The strongest spectral peak within `range` Hz of `freq`: its frequency and magnitude,
/// placed between bins by a parabola through the log magnitudes of the bins around it.
/// Magnitudes are in the windowed spectrum's own units, as for [`harmonic_magnitude`].
pub fn peak(signal: &[f32], sample_rate: f32, freq: f64, range: f64) -> (f64, f64) {
    let (magnitudes, bin_hz) = spectrum(signal, sample_rate);
    let low = (((freq - range) / bin_hz).floor() as usize).max(1);
    let high = (((freq + range) / bin_hz).ceil() as usize).min(magnitudes.len() - 2);
    let k = (low..=high)
        .max_by(|&a, &b| magnitudes[a].total_cmp(&magnitudes[b]))
        .unwrap();
    let [a, b, c] = [k - 1, k, k + 1].map(|i| magnitudes[i].ln());
    let offset = 0.5 * (a - c) / (a - 2.0 * b + c);
    let height = b - 0.25 * (a - c) * offset;
    ((k as f64 + offset) * bin_hz, height.exp())
}

/// What an oscillator without band-limiting produces: one table, read with linear
/// interpolation at any pitch.
pub fn naive_render(table: &[f32], freq: f64, sample_rate: f32, n: usize) -> Vec<f32> {
    let len = table.len() - 1;
    let inc = freq / f64::from(sample_rate);
    (0..n)
        .map(|i| {
            let pos = (i as f64 * inc).fract() * len as f64;
            let j = (pos as usize).min(len - 1);
            let frac = (pos - j as f64) as f32;
            table[j] + frac * (table[j + 1] - table[j])
        })
        .collect()
}

/// Root mean square.
pub fn rms(signal: &[f32]) -> f64 {
    (signal
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / signal.len() as f64)
        .sqrt()
}

/// Mean power per bin of `signal`'s spectrum between `lo` and `hi` Hz, unwindowed: for
/// noise, whose spectrum has no peaks to leak.
pub fn band_power(signal: &[f32], sample_rate: f32, lo: f64, hi: f64) -> f64 {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(signal.len());
    let mut input = signal.to_vec();
    let mut bins = fft.make_output_vec();
    fft.process(&mut input, &mut bins).unwrap();
    let bin_hz = f64::from(sample_rate) / signal.len() as f64;
    let range = (lo / bin_hz).round() as usize..=(hi / bin_hz).round() as usize;
    let count = range.clone().count() as f64;
    bins[range]
        .iter()
        .map(|b| f64::from(b.norm_sqr()))
        .sum::<f64>()
        / count
}
