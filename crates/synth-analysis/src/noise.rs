//! The noise between the overtones, and filter bands fitted to it (MVP design §5.2,
//! step 5).

use std::f32::consts::PI;

use synth_core::instrument::{FilterMode, NoiseFilter};

use crate::analysis::{Note, Tracking};
use crate::spectrum::{Spectra, blackman_harris, overtone_freq};

/// A pitched note's noise counts from this share of its pitch up (#60). Under it, a high
/// note's breath lies below the tone, which hides little below itself: the flute's top
/// notes, their noise under 1.5 kHz against a 2 kHz tone, scratched as they faded. A clean
/// sound leaves it out.
pub const NOISE_FROM_PITCH: f32 = 0.75;

/// Where `note`'s noise counts from, Hz ([`NOISE_FROM_PITCH`]); an unpitched note's from
/// the lowest frequency.
pub fn noise_from_hz(note: &Note) -> f32 {
    match note.tracking {
        Tracking::Harmonic { .. } => NOISE_FROM_PITCH * note.nominal_f0,
        Tracking::Modes(_) => 0.0,
    }
}

/// `densities` at `freqs`, those under `from_hz` held to next to nothing: a band fit takes
/// them as a ceiling ([`fit_bands_within`]), and the noise measure as noise the recording
/// hasn't.
pub fn from_hz(freqs: &[f32], densities: &[f32], from_hz: f32) -> Vec<f32> {
    (freqs.iter().zip(densities))
        .map(|(&f, &d)| {
            if f < from_hz {
                d.min(f32::MIN_POSITIVE)
            } else {
                d
            }
        })
        .collect()
}

/// Noise frames span this many periods: a Blackman–Harris main lobe then reaches a
/// quarter of f0 either side of each overtone, leaving the middle of each gap clear.
pub const NOISE_PERIODS: f32 = 16.0;
/// The part of each gap between overtones that counts as noise, as fractions of f0.
const GAP: (f32, f32) = (0.3, 0.7);
/// Lower edges of the octave bands in which noise levels are compared, Hz.
pub const OCTAVES: [f32; 8] = [
    125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0,
];
/// One-sided density of uniform white noise in [-1, 1) is this over the sample rate.
const WHITE_DENSITY: f32 = 2.0 / 3.0;

/// Noise density (one-sided power per Hz) per frame, in the gap above each overtone:
/// gap `g` lies between overtones `g` and `g + 1` (gap 0 below the fundamental), at
/// [`gap_centre`]. The overtones are where [`overtone_freq`] puts them for the frame's
/// pitch and `stretch`.
pub fn track_noise(
    signal: &[f32],
    sample_rate: f32,
    hop: usize,
    f0: &[Option<f32>],
    nominal: f32,
    gaps: usize,
    stretch: f32,
) -> Vec<Vec<f32>> {
    let window_len = (NOISE_PERIODS * sample_rate / nominal).round() as usize;
    let mut spectra = Spectra::new(blackman_harris(window_len), 2, sample_rate);
    let bin_hz = spectra.bin_hz();
    f0.iter()
        .enumerate()
        .map(|(j, pitch)| {
            let f = pitch.unwrap_or(nominal);
            let power = spectra.frame(signal, j * hop).to_vec();
            (0..gaps)
                .map(|g| {
                    let below = if g == 0 {
                        0.0
                    } else {
                        overtone_freq(g, f, stretch)
                    };
                    let width = overtone_freq(g + 1, f, stretch) - below;
                    let lo = ((below + GAP.0 * width) / bin_hz).ceil() as usize;
                    let hi =
                        (((below + GAP.1 * width) / bin_hz).floor() as usize).min(power.len() - 1);
                    if lo > hi {
                        return 0.0;
                    }
                    let mean = power[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
                    spectra.density(mean)
                })
                .collect()
        })
        .collect()
}

/// The middle of gap `g` (see [`track_noise`]) of a note at `f0` stretched by
/// `stretch`, Hz: `(g + 0.5) · f0` for a harmonic note.
pub fn gap_centre(g: usize, f0: f32, stretch: f32) -> f32 {
    let below = if g == 0 {
        0.0
    } else {
        overtone_freq(g, f0, stretch)
    };
    0.5 * (below + overtone_freq(g + 1, f0, stretch))
}

/// Mean density per octave band ([`OCTAVES`]) of the densities measured at `freqs` that
/// fall in it; `None` for bands with none.
pub fn octave_bands(densities: &[f32], freqs: &[f32]) -> [Option<f32>; OCTAVES.len()] {
    std::array::from_fn(|b| {
        let (lo, hi) = (OCTAVES[b], 2.0 * OCTAVES[b]);
        let inside: Vec<f32> = densities
            .iter()
            .zip(freqs)
            .filter(|&(_, f)| (lo..hi).contains(f))
            .map(|(&d, _)| d)
            .collect();
        (!inside.is_empty()).then(|| inside.iter().sum::<f32>() / inside.len() as f32)
    })
}

/// |H(f)|² of the engine's state-variable noise filter: the bilinear transform of the
/// analog prototype, prewarped at the cutoff, with the band-pass scaled to unity at its
/// centre (synth-core's `noise.rs`).
pub fn response(filter: NoiseFilter, freq: f32, sample_rate: f32) -> f32 {
    let cutoff = filter.cutoff_hz.min(0.49 * sample_rate);
    let w = (PI * freq.min(0.4999 * sample_rate) / sample_rate).tan()
        / (PI * cutoff / sample_rate).tan();
    let k = 1.0 / filter.q;
    let denominator = (1.0 - w * w).powi(2) + (k * w).powi(2);
    let numerator = match filter.mode {
        FilterMode::LowPass => 1.0,
        FilterMode::BandPass => (k * w).powi(2),
        FilterMode::HighPass => w.powi(4),
    };
    numerator / denominator
}

/// White noise in [-1, 1) through `filter` and scaled by `gain`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub filter: NoiseFilter,
    pub gain: f32,
}

impl Band {
    /// The band's one-sided density at `freq`, power per Hz.
    pub fn density(&self, freq: f32, sample_rate: f32) -> f32 {
        self.gain * self.gain * WHITE_DENSITY / sample_rate
            * response(self.filter, freq, sample_rate)
    }
}

/// Bands fitted to a noise spectrum, and how far the fit is from it: the RMS error in
/// dB over the points fitted.
#[derive(Clone, Debug, PartialEq)]
pub struct BandFit {
    pub bands: Vec<Band>,
    pub error_db: f32,
}

/// Cutoffs tried, log-spaced, Hz.
const CUTOFFS: usize = 60;
const CUTOFF_SPAN: (f32, f32) = (100.0, 18_000.0);
/// Q values tried.
const QS: [f32; 9] = [0.5, 0.71, 1.0, 1.41, 2.0, 2.83, 4.0, 5.66, 8.0];
/// Rounds of refitting each band with the others held.
const ROUNDS: usize = 2;

/// A harmonic note's noise spectrum (densities at the middle of each gap between its
/// overtones, [`gap_centre`]) with a point added under each overtone between two gaps,
/// where the noise can't be measured: the gaps' geometric mean, so a band fitted to them
/// can't hide a peak beneath an overtone (one under the fundamental pulls its pitch about).
pub fn under_overtones(freqs: &[f32], densities: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut f, mut d) = (freqs.to_vec(), densities.to_vec());
    for g in 1..freqs.len().min(densities.len()) {
        f.push(0.5 * (freqs[g - 1] + freqs[g]));
        d.push((densities[g - 1] * densities[g]).sqrt());
    }
    (f, d)
}

/// Fits `count` bands (filters of the given `modes`) to a noise spectrum given as
/// densities at frequencies, minimising the error in dB: greedily one band at a time,
/// then refitting each with the others held.
///
/// Points above 18 kHz or the Nyquist frequency are left out, and so are points more than
/// 40 dB under the strongest, except those past the highest or below the lowest point
/// within it and in the octaves the noise measure compares ([`OCTAVES`]): these count as
/// 40 dB under the strongest, and only where the bands play louder than that, so noise
/// the bands add beyond the spectrum's own (hiss up high over a note whose noise is all
/// low) is an error. Weak points between, where a mode or overtone left little to
/// measure, stay free.
pub fn fit_bands(
    freqs: &[f32],
    densities: &[f32],
    sample_rate: f32,
    count: usize,
    modes: &[FilterMode],
) -> BandFit {
    fit_bands_within(
        freqs,
        densities,
        sample_rate,
        count,
        modes,
        f32::INFINITY,
        false,
    )
}

/// [`fit_bands`], with no band's gain above `max_gain`: where the noise is louder than
/// a narrow band plays within it, a wider one carries it. With `by_octave`, each octave
/// band ([`OCTAVES`], and the frequencies below them) weighs the same in the error, as
/// the noise measure compares them, rather than each point: a note's many gaps up high
/// otherwise outweigh the one or two under and just above its fundamental.
pub fn fit_bands_within(
    freqs: &[f32],
    densities: &[f32],
    sample_rate: f32,
    count: usize,
    modes: &[FilterMode],
    max_gain: f32,
    by_octave: bool,
) -> BandFit {
    let max_g2 = max_gain * max_gain;
    let strongest = densities.iter().copied().fold(0.0_f32, f32::max);
    let floor = strongest * 1e-4;
    let top = CUTOFF_SPAN.1.min(0.45 * sample_rate);
    let (lowest, highest) = (freqs.iter().zip(densities))
        .filter(|&(&f, &d)| f <= top && d >= floor)
        .fold((f32::INFINITY, 0.0_f32), |(lo, hi), (&f, _)| {
            (lo.min(f), hi.max(f))
        });
    // (frequency, target dB, whether only bands louder than it count)
    let points: Vec<(f32, f32, bool)> = freqs
        .iter()
        .zip(densities)
        .filter(|&(&f, &d)| {
            let beyond = (f < lowest || f > highest) && f >= OCTAVES[0];
            f <= top && d > 0.0 && (d >= floor || beyond)
        })
        .map(|(&f, &d)| (f, 10.0 * d.max(floor).log10(), d < floor))
        .collect();
    let octave = |f: f32| OCTAVES.iter().filter(|&&lo| f >= lo).count();
    let points: Vec<(f32, f32, f32, bool)> = points
        .iter()
        .map(|&(f, target, under)| {
            let alike = points.iter().filter(|p| octave(p.0) == octave(f)).count();
            (
                f,
                target,
                if by_octave { 1.0 / alike as f32 } else { 1.0 },
                under,
            )
        })
        .collect();
    let filters = candidate_filters(modes, sample_rate);
    // Each candidate's shape in dB at the points, at unity gain.
    let shapes: Vec<Vec<f32>> = filters
        .iter()
        .map(|&filter| {
            let unit = Band { filter, gain: 1.0 };
            points
                .iter()
                .map(|&(f, ..)| unit.density(f, sample_rate).max(1e-30))
                .collect()
        })
        .collect();
    let mut chosen: Vec<(usize, f32)> = Vec::new(); // (candidate, gain²)
    for _ in 0..count {
        let best = best_band(&points, &shapes, &chosen, None, max_g2);
        chosen.push(best);
    }
    for _ in 0..ROUNDS {
        for i in 0..chosen.len() {
            chosen[i] = best_band(&points, &shapes, &chosen, Some(i), max_g2);
        }
    }
    let error_db = rms_error(&points, &summed(&shapes, &chosen, None), None);
    BandFit {
        bands: chosen
            .iter()
            .map(|&(c, g2)| Band {
                filter: filters[c],
                gain: g2.sqrt(),
            })
            .collect(),
        error_db,
    }
}

fn candidate_filters(modes: &[FilterMode], sample_rate: f32) -> Vec<NoiseFilter> {
    let top = CUTOFF_SPAN.1.min(0.45 * sample_rate);
    let ratio = (top / CUTOFF_SPAN.0).ln();
    let mut out = Vec::new();
    for &mode in modes {
        for i in 0..CUTOFFS {
            let cutoff_hz = CUTOFF_SPAN.0 * (ratio * i as f32 / (CUTOFFS - 1) as f32).exp();
            for q in QS {
                out.push(NoiseFilter { mode, cutoff_hz, q });
            }
        }
    }
    out
}

/// The best candidate and gain² (at most `max_g2`) for one band, given the bands in
/// `chosen` except `skip` (the band being refitted).
fn best_band(
    points: &[(f32, f32, f32, bool)],
    shapes: &[Vec<f32>],
    chosen: &[(usize, f32)],
    skip: Option<usize>,
    max_g2: f32,
) -> (usize, f32) {
    let others = summed(shapes, chosen, skip);
    let mut best = (0, 1.0, f32::INFINITY);
    for (c, shape) in shapes.iter().enumerate() {
        // Start from the gain that would fit on its own, then search around it.
        let (sum, n) = points
            .iter()
            .zip(shape)
            .filter(|(p, _)| !p.3)
            .fold((0.0, 0), |(sum, n), (&(_, target, ..), &s)| {
                (sum + target - 10.0 * s.log10(), n + 1)
            });
        let alone = sum / n.max(1) as f32;
        let error_at = |offset_db: f32| {
            let g2 = 10.0_f32.powf(0.1 * (alone + offset_db)).min(max_g2);
            (g2, rms_error(points, &others, Some((shape, g2))))
        };
        let mut local = (0.0, f32::INFINITY, 1.0);
        for step in -15..=5 {
            let (g2, e) = error_at(2.0 * step as f32);
            if e < local.1 {
                local = (2.0 * step as f32, e, g2);
            }
        }
        let centre = local.0;
        for step in -8..=8 {
            let (g2, e) = error_at(centre + 0.25 * step as f32);
            if e < local.1 {
                local = (centre + 0.25 * step as f32, e, g2);
            }
        }
        if local.1 < best.2 {
            best = (c, local.2, local.1);
        }
    }
    (best.0, best.1)
}

/// The bands in `chosen` (except `skip`) summed at each point, in order.
fn summed(shapes: &[Vec<f32>], chosen: &[(usize, f32)], skip: Option<usize>) -> Vec<f32> {
    let len = shapes.first().map_or(0, Vec::len);
    (0..len)
        .map(|p| {
            (chosen.iter().enumerate())
                .filter(|&(i, _)| Some(i) != skip)
                .map(|(_, &(c, g2))| g2 * shapes[c][p])
                .sum()
        })
        .collect()
}

/// RMS error in dB of bands summed to `model` ([`summed`]) plus `extra`, a shape at its
/// gain², against the points (those under the floor only where the bands are louder).
fn rms_error(points: &[(f32, f32, f32, bool)], model: &[f32], extra: Option<(&[f32], f32)>) -> f32 {
    let sum: f32 = points
        .iter()
        .enumerate()
        .map(|(p, &(_, target, weight, under))| {
            let model = match extra {
                Some((shape, g2)) => model[p] + g2 * shape[p],
                None => model[p],
            };
            let error = 10.0 * model.max(1e-30).log10() - target;
            let error = if under { error.max(0.0) } else { error };
            weight * error.powi(2)
        })
        .sum();
    let weights: f32 = points.iter().map(|p| p.2).sum();
    (sum / weights.max(1e-30)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 44_100.0;

    #[test]
    fn the_band_pass_response_is_unity_at_its_centre_and_falls_away() {
        let filter = NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 2000.0,
            q: 2.0,
        };
        assert!((response(filter, 2000.0, SR) - 1.0).abs() < 1e-4);
        assert!(response(filter, 500.0, SR) < 0.1);
        assert!(response(filter, 8000.0, SR) < 0.1);
    }

    #[test]
    fn the_low_and_high_pass_responses_pass_their_own_side() {
        let low = NoiseFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 1000.0,
            q: 0.71,
        };
        let high = NoiseFilter {
            mode: FilterMode::HighPass,
            ..low
        };
        assert!((response(low, 50.0, SR) - 1.0).abs() < 0.01);
        assert!(response(low, 10_000.0, SR) < 0.001);
        assert!((response(high, 15_000.0, SR) - 1.0).abs() < 0.05);
        assert!(response(high, 100.0, SR) < 0.001);
    }

    #[test]
    fn a_single_band_spectrum_is_fitted_almost_exactly() {
        let truth = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2500.0,
                q: 1.41,
            },
            gain: 0.01,
        };
        let freqs: Vec<f32> = (1..40).map(|g| (g as f32 + 0.5) * 440.0).collect();
        let densities: Vec<f32> = freqs.iter().map(|&f| truth.density(f, SR)).collect();
        let fit = fit_bands(&freqs, &densities, SR, 1, &[FilterMode::BandPass]);
        assert!(fit.error_db < 0.5, "{fit:?}");
        let band = fit.bands[0];
        assert!(
            (band.filter.cutoff_hz / 2500.0 - 1.0).abs() < 0.1,
            "{band:?}"
        );
        assert!((20.0 * (band.gain / 0.01).log10()).abs() < 1.0, "{band:?}");
    }

    #[test]
    fn more_bands_fit_a_two_humped_spectrum_better() {
        let humps = [(800.0, 1e-3), (6000.0, 3e-3)].map(|(cutoff_hz, gain)| Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz,
                q: 2.0,
            },
            gain,
        });
        let freqs: Vec<f32> = (0..40).map(|g| (g as f32 + 0.5) * 440.0).collect();
        let densities: Vec<f32> = freqs
            .iter()
            .map(|&f| humps.iter().map(|b| b.density(f, SR)).sum())
            .collect();
        let modes = [
            FilterMode::LowPass,
            FilterMode::BandPass,
            FilterMode::HighPass,
        ];
        let one = fit_bands(&freqs, &densities, SR, 1, &modes);
        let two = fit_bands(&freqs, &densities, SR, 2, &modes);
        assert!(two.error_db < 1.0, "{two:?}");
        assert!(two.error_db < 0.5 * one.error_db, "{one:?} vs {two:?}");
    }

    #[test]
    fn a_band_held_under_a_gain_is_fitted_wider() {
        let narrow = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2500.0,
                q: 8.0,
            },
            gain: 0.01,
        };
        let freqs: Vec<f32> = (0..40).map(|g| (g as f32 + 0.5) * 440.0).collect();
        let densities: Vec<f32> = freqs.iter().map(|&f| narrow.density(f, SR)).collect();
        let modes = [FilterMode::BandPass];
        let fit = fit_bands_within(&freqs, &densities, SR, 1, &modes, 0.004, false);
        let band = fit.bands[0];
        assert!(band.gain <= 0.004 * 1.0001, "{band:?}");
        assert!(band.filter.q < 8.0, "{band:?}");
    }

    #[test]
    fn bands_add_no_hiss_where_the_noise_is_all_low() {
        // A peak at 374 Hz whose noise is gone from 1.5 kHz up, as on the Steinway's mf
        // B♭0: a resonant high-pass plays the peak exactly, and white noise above it.
        let peak = Band {
            filter: NoiseFilter {
                mode: FilterMode::HighPass,
                cutoff_hz: 374.0,
                q: 8.0,
            },
            gain: 0.01,
        };
        let freqs: Vec<f32> = (0..500).map(|g| gap_centre(g, 29.14, 0.0)).collect();
        let densities: Vec<f32> = freqs
            .iter()
            .map(|&f| peak.density(f, SR) * if f < 1500.0 { 1.0 } else { 1e-6 })
            .collect();
        let modes = [
            FilterMode::LowPass,
            FilterMode::BandPass,
            FilterMode::HighPass,
        ];
        let floor = 1e-4 * densities.iter().copied().fold(0.0, f32::max);
        for by_octave in [false, true] {
            let fit = fit_bands_within(&freqs, &densities, SR, 3, &modes, 1.0, by_octave);
            // From 4 kHz up, the bands play no more than 3 dB over 40 dB under the peak
            // (measured: 0.5 dB over, by octave); a resonant high-pass plays 22 dB over.
            let loudest_high = (freqs.iter())
                .filter(|&&f| f >= 4000.0)
                .map(|&f| fit.bands.iter().map(|b| b.density(f, SR)).sum::<f32>())
                .fold(0.0, f32::max);
            assert!(loudest_high < 2.0 * floor, "{fit:?}");
        }
    }

    #[test]
    fn a_weak_point_inside_the_spectrum_leaves_the_fit_alone() {
        // A cymbal's third-octave bands, one of them all but empty where its modes leave
        // no bins clear: that is no sign the noise is quiet there.
        let hump = Band {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 3000.0,
                q: 0.71,
            },
            gain: 0.01,
        };
        let mut freqs: Vec<f32> = (0..22)
            .map(|b| 100.0 * 2.0_f32.powf(b as f32 / 3.0))
            .collect();
        let mut densities: Vec<f32> = freqs.iter().map(|&f| hump.density(f, SR)).collect();
        densities[10] *= 1e-8;
        let modes = [FilterMode::LowPass, FilterMode::BandPass];
        let with = fit_bands(&freqs, &densities, SR, 2, &modes);
        // The same spectrum without that band at all.
        freqs.remove(10);
        densities.remove(10);
        let without = fit_bands(&freqs, &densities, SR, 2, &modes);
        assert_eq!(with.bands, without.bands);
    }

    #[test]
    fn a_point_under_each_overtone_lies_between_the_gaps_either_side() {
        // Gaps of A4 at 220, 660 and 1100 Hz.
        let freqs: Vec<f32> = (0..3).map(|g| gap_centre(g, 440.0, 0.0)).collect();
        let (f, d) = under_overtones(&freqs, &[1e-6, 1e-8, 1e-8]);
        assert_eq!(f, [220.0, 660.0, 1100.0, 440.0, 880.0]);
        // Halfway in dB: −70 dB under the fundamental, −80 dB under the second overtone.
        assert!((10.0 * d[3].log10() + 70.0).abs() < 1e-3, "{d:?}");
        assert!((10.0 * d[4].log10() + 80.0).abs() < 1e-3, "{d:?}");
    }

    #[test]
    fn octave_bands_average_the_densities_inside_them() {
        let gaps = [1.0, 2.0, 3.0, 4.0, 5.0];
        // Centres at 220, 660, 1100, 1540, 1980 Hz.
        let freqs: Vec<f32> = (0..5).map(|g| gap_centre(g, 440.0, 0.0)).collect();
        let bands = octave_bands(&gaps, &freqs);
        assert_eq!(bands[0], Some(1.0)); // 125–250
        assert_eq!(bands[1], None); // 250–500
        assert_eq!(bands[2], Some(2.0)); // 500–1000
        assert_eq!(bands[3], Some(4.0)); // 1000–2000: 1100, 1540, 1980
    }
}
