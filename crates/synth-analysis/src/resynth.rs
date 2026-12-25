//! Resynthesis outside the engine: the measured overtones played back directly, plus
//! noise in filter bands. The spike's ceiling (MVP design §5.6).

use std::f32::consts::PI;
use std::f64::consts::TAU;

use synth_core::instrument::{FilterMode, MAX_NOISE_BANDS};

use crate::analysis::Note;
use crate::measure::{Measures, compare};
use crate::noise::{Band, fit_bands, noise_from_hz};
use crate::sound::FEWEST_NOISE_BANDS;
use crate::spectrum::Overtones;

/// Seed of the ceiling's noise.
const CEILING_SEED: u32 = 41;

/// The ceiling (MVP design §5.6), `len` samples long, and its measures: `note`'s measured
/// overtones played back directly ([`additive`]), plus its noise through bands fitted to
/// its mean spectrum ([`noise`]), whichever of three ways comes closest: 3 bands at its
/// measured level frame by frame (as before the engine's bands had levels of their own),
/// or 3 or [`MAX_NOISE_BANDS`] bands each at its own. More bands, fitted point by point,
/// can play the octaves the noise measure compares further off. Measured as a render is,
/// it shows how close any fit could come with the analysis as it stands.
pub fn ceiling(note: &Note, len: usize) -> (Vec<f32>, Measures) {
    // Without the noise under a pitched note's pitch, as a fit leaves it out (#60, #78).
    let from = noise_from_hz(note);
    let profile = note.noise_profile(from);
    let modes = [
        FilterMode::LowPass,
        FilterMode::BandPass,
        FilterMode::HighPass,
    ];
    let sr = note.sample_rate;
    let tone = additive(&note.overtones, note.hop, sr, len);
    let ways = [
        (FEWEST_NOISE_BANDS, false),
        (FEWEST_NOISE_BANDS, true),
        (MAX_NOISE_BANDS, true),
    ];
    (ways.into_iter())
        .map(|(count, own)| {
            let fit = fit_bands(&note.noise_freqs, &profile.mean, sr, count, &modes);
            let mut out = tone.clone();
            if own {
                for (b, band) in fit.bands.iter().enumerate() {
                    // The band's share of each frame's noise, against its share of the mean.
                    let weighed = |densities: &[f32]| -> f32 {
                        (densities.iter().zip(&note.noise_freqs))
                            .filter(|&(_, &f)| f >= from)
                            .map(|(d, &f)| d * band.density(f, sr))
                            .sum()
                    };
                    let whole = weighed(&profile.mean).max(1e-30);
                    let levels: Vec<f32> = note
                        .noise
                        .iter()
                        .map(|d| (weighed(d) / whole).sqrt())
                        .collect();
                    let seed = CEILING_SEED.wrapping_add(b as u32);
                    let played = noise(&[*band], &levels, note.hop, sr, len, seed);
                    out.iter_mut().zip(played).for_each(|(o, p)| *o += p);
                }
            } else {
                let levels: Vec<f32> = profile.envelope.iter().map(|e| e.sqrt()).collect();
                let played = noise(&fit.bands, &levels, note.hop, sr, len, CEILING_SEED);
                out.iter_mut().zip(played).for_each(|(o, p)| *o += p);
            }
            let measures = compare(note, &note.measure_render(&out));
            (out, measures)
        })
        .min_by(|a, b| a.1.noise_db.total_cmp(&b.1.noise_db))
        .expect("three ways to play the noise")
}

/// Sums one sinusoid per overtone, each following its measured amplitude and frequency
/// from frame to frame (frames `hop` samples apart, frame `j` centred on `j * hop`),
/// `len` samples long. Overtones above half the sample rate are left out.
pub fn additive(overtones: &Overtones, hop: usize, sample_rate: f32, len: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; len];
    let frames = overtones.amps.len();
    if frames == 0 {
        return out;
    }
    let nyquist = 0.5 * sample_rate;
    for k in 0..overtones.count() {
        let mut phase = 0.0_f64;
        for (n, o) in out.iter_mut().enumerate() {
            let (j, w) = frame_at(n, hop, frames);
            let lerp = |track: &[Vec<f32>]| {
                let next = track[(j + 1).min(frames - 1)][k];
                track[j][k] + w * (next - track[j][k])
            };
            let freq = lerp(&overtones.freqs);
            phase = (phase + f64::from(freq / sample_rate)).fract();
            if freq < nyquist {
                *o += lerp(&overtones.amps) * (TAU * phase).sin() as f32;
            }
        }
    }
    out
}

/// White noise through each band's filter, each band from its own generator so their
/// powers add, scaled per frame by `levels` (amplitude; frames as in [`additive`]),
/// `len` samples long. Repeats exactly for the same `seed`.
pub fn noise(
    bands: &[Band],
    levels: &[f32],
    hop: usize,
    sample_rate: f32,
    len: usize,
    seed: u32,
) -> Vec<f32> {
    let mut out = vec![0.0_f32; len];
    if levels.is_empty() {
        return out;
    }
    for (b, band) in bands.iter().enumerate() {
        let mut rng = seed.wrapping_add(0x9E37_79B9_u32.wrapping_mul(b as u32 + 1)) | 1;
        let mut svf = Svf::new(band, sample_rate);
        for (n, o) in out.iter_mut().enumerate() {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let (j, w) = frame_at(n, hop, levels.len());
            let next = levels[(j + 1).min(levels.len() - 1)];
            let level = levels[j] + w * (next - levels[j]);
            *o += band.gain * level * svf.process(white);
        }
    }
    out
}

/// The frame at or before sample `n`, and how far `n` is towards the next one.
fn frame_at(n: usize, hop: usize, frames: usize) -> (usize, f32) {
    let j = n / hop;
    if j + 1 >= frames {
        (frames - 1, 0.0)
    } else {
        (j, (n % hop) as f32 / hop as f32)
    }
}

/// The engine's topology-preserving state-variable filter (synth-core's `noise.rs`),
/// with the band-pass scaled to unity at its centre.
struct Svf {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    mode: FilterMode,
    ic1: f32,
    ic2: f32,
}

impl Svf {
    fn new(band: &Band, sample_rate: f32) -> Self {
        let cutoff = band.filter.cutoff_hz.min(0.49 * sample_rate);
        let g = (PI * cutoff / sample_rate).tan();
        let k = 1.0 / band.filter.q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            k,
            mode: band.filter.mode,
            ic1: 0.0,
            ic2: 0.0,
        }
    }

    fn process(&mut self, v0: f32) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match self.mode {
            FilterMode::LowPass => v2,
            FilterMode::BandPass => self.k * v1,
            FilterMode::HighPass => v0 - self.k * v1 - v2,
        }
    }
}

#[cfg(test)]
mod tests {
    use synth_core::instrument::NoiseFilter;

    use super::*;
    use crate::analysis::analyse;
    use crate::measure::compare;

    const SR: f32 = 44_100.0;

    #[test]
    fn resynthesised_overtones_measure_as_the_originals() {
        let original: Vec<f32> = (0..(1.2 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                let swell = (t / 0.3).min(1.0) * (1.0 - 0.3 * t);
                (1..=12)
                    .map(|k| {
                        let tilt = 0.7_f32.powi(k - 1) * (1.0 + 0.3 * (k as f32 * t).sin());
                        0.2 * swell * tilt * (2.0 * PI * k as f32 * 330.0 * t).sin()
                    })
                    .sum()
            })
            .collect();
        let note = analyse(&original, SR, 330.0);
        let copy = additive(&note.overtones, note.hop, SR, original.len());
        let m = compare(&note, &analyse(&copy, SR, 330.0));
        assert!(m.gain_db.abs() < 0.1, "{m:?}");
        assert!(m.overtones_db < 0.2, "{m:?}");
        assert!(m.level_db < 0.2, "{m:?}");
        assert!(m.pitch_cents.abs() < 0.1, "{m:?}");
    }

    #[test]
    fn band_noise_has_the_density_its_band_predicts() {
        let band = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 3000.0,
                q: 1.0,
            },
            gain: 0.1,
        };
        let hop = 441;
        let len = SR as usize;
        let out = noise(&[band], &vec![1.0; len / hop + 1], hop, SR, len, 7);
        let mut spectra =
            crate::spectrum::Spectra::new(crate::spectrum::blackman_harris(4096), 1, SR);
        let bin = spectra.bin_hz();
        let at = (3000.0 / bin).round() as usize;
        let mut sum = 0.0;
        let mut frames = 0;
        for centre in (4096..len - 4096).step_by(2048) {
            let power = spectra.frame(&out, centre);
            sum += power[at - 5..=at + 5].iter().sum::<f32>() / 11.0;
            frames += 1;
        }
        let measured = spectra.density(sum / frames as f32);
        let expected = band.density(3000.0, SR);
        assert!((10.0 * (measured / expected).log10()).abs() < 0.5);
    }
}
