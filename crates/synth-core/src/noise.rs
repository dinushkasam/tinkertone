//! The noise layer's parts, which the tone filter shares: a white-noise generator and a
//! state-variable filter.

use std::f32::consts::PI;

use crate::effects::flush;
use crate::instrument::{FilterMode, NoiseFilter};

/// xorshift32 white noise: allocation-free and the same for the same seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Xorshift32(u32);

impl Xorshift32 {
    /// A fixed generator, for voices that have not started a note.
    pub(crate) const IDLE: Xorshift32 = Xorshift32(0x6D2B_79F5);

    /// A generator for note `note` (the engine's note-on counter) on `slot`: every note
    /// gets its own noise, and a render repeats exactly.
    pub(crate) fn for_note(slot: usize, note: u64) -> Self {
        Self::mixed(
            (slot as u32).wrapping_mul(0x9E37_79B9)
                ^ (note as u32)
                ^ ((note >> 32) as u32).rotate_left(16),
        )
    }

    /// The generator for noise band `band` of note `note` on `slot`. Band 0 has the note's
    /// own noise, [`Xorshift32::for_note`]; each further band hashes that seed again with
    /// its number, so it has noise of its own and the bands' powers add.
    pub(crate) fn for_band(slot: usize, note: u64, band: usize) -> Self {
        let first = Self::for_note(slot, note);
        if band == 0 {
            return first;
        }
        Self::mixed(first.0 ^ (band as u32).wrapping_mul(0x632B_E5AB))
    }

    /// The generator for note `note` on `slot`'s per-hit variation: the note's seed hashed
    /// again with a number no noise band uses, so the noise stays as it was.
    pub(crate) fn for_variation(slot: usize, note: u64) -> Self {
        Self::mixed(Self::for_note(slot, note).0 ^ 0xB529_7A4D)
    }

    /// A generator seeded by `x` through murmur3's 32-bit finaliser, which spreads
    /// neighbouring seeds far apart.
    pub(crate) fn mixed(mut x: u32) -> Self {
        x ^= x >> 16;
        x = x.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 13;
        x = x.wrapping_mul(0xC2B2_AE35);
        x ^= x >> 16;
        // xorshift never leaves the all-zero state.
        Self(if x == 0 { 0x6D2B_79F5 } else { x })
    }

    /// The next sample, uniform in [-1, 1).
    pub(crate) fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x as f32 / 2_147_483_648.0 - 1.0
    }
}

/// A topology-preserving-transform state-variable filter (Simper / Zavalishin): stable
/// under any cutoff change, so instrument edits can retune it mid-note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// A filter with no history.
    pub(crate) const RESET: Svf = Svf { ic1: 0.0, ic2: 0.0 };
}

/// [`Svf`] coefficients for one filter setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SvfCoefficients {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    /// The prewarped cutoff, tan(π · cutoff / sample rate).
    g: f32,
    mode: FilterMode,
}

impl SvfCoefficients {
    pub(crate) fn new(filter: NoiseFilter, sample_rate: f32) -> Self {
        // tan() runs away at half the sample rate; stay just below it.
        let cutoff = filter.cutoff_hz.min(0.49 * sample_rate);
        let g = (PI * cutoff / sample_rate).tan();
        let k = 1.0 / filter.q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            k,
            g,
            mode: filter.mode,
        }
    }

    /// The coefficients `w` of the way to `to`, which has the same Q and mode: the
    /// prewarped cutoff moves in a straight line, so each step is a filter setting of its
    /// own, as stable as any.
    pub(crate) fn between(&self, to: &Self, w: f32) -> Self {
        let g = self.g + w * (to.g - self.g);
        let a1 = 1.0 / (1.0 + g * (g + self.k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            g,
            ..*self
        }
    }
}

impl Svf {
    /// Filters one sample. The band-pass is scaled to unity gain at its centre, so Q
    /// changes its width but not its level. Its state is flushed to zero below
    /// [`DENORMAL_FLOOR`], so a filter whose input stops settles to silence rather than
    /// to the CPU's slow subnormal numbers.
    ///
    /// [`DENORMAL_FLOOR`]: crate::effects::DENORMAL_FLOOR
    pub(crate) fn process(&mut self, c: &SvfCoefficients, v0: f32) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        match c.mode {
            FilterMode::LowPass => v2,
            FilterMode::BandPass => c.k * v1,
            FilterMode::HighPass => v0 - c.k * v1 - v2,
        }
    }
}

#[cfg(test)]
mod tests {
    use realfft::RealFftPlanner;

    use super::*;

    const SR: f32 = 48_000.0;
    const N: usize = 1 << 16;

    fn noise(seed: u64) -> Vec<f32> {
        let mut rng = Xorshift32::for_note(0, seed);
        (0..N).map(|_| rng.next()).collect()
    }

    fn filtered(mode: FilterMode, cutoff_hz: f32, input: &[f32]) -> Vec<f32> {
        let c = SvfCoefficients::new(
            NoiseFilter {
                mode,
                cutoff_hz,
                q: std::f32::consts::FRAC_1_SQRT_2,
            },
            SR,
        );
        let mut svf = Svf::default();
        input.iter().map(|&x| svf.process(&c, x)).collect()
    }

    /// Mean power of `signal` between `lo` and `hi` Hz.
    fn band_power(signal: &[f32], lo: f32, hi: f32) -> f64 {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(signal.len());
        let mut input = signal.to_vec();
        let mut spectrum = fft.make_output_vec();
        fft.process(&mut input, &mut spectrum).unwrap();
        let bin = SR / signal.len() as f32;
        let bins = (lo / bin) as usize..=(hi / bin) as usize;
        let count = bins.clone().count() as f64;
        spectrum[bins]
            .iter()
            .map(|c| f64::from(c.norm_sqr()))
            .sum::<f64>()
            / count
    }

    fn db(ratio: f64) -> f64 {
        10.0 * ratio.log10()
    }

    #[test]
    fn noise_is_white_bounded_and_repeats_for_the_same_note() {
        let a = noise(7);
        assert_eq!(a, noise(7));
        assert_ne!(a, noise(8));
        assert!(a.iter().all(|s| (-1.0..1.0).contains(s)));
        let mean = a.iter().map(|&s| f64::from(s)).sum::<f64>() / N as f64;
        assert!(mean.abs() < 0.01, "mean {mean}");
        // Flat: low and high bands carry the same power within 1 dB.
        let tilt = db(band_power(&a, 200.0, 2_000.0) / band_power(&a, 12_000.0, 20_000.0));
        assert!(tilt.abs() < 1.0, "tilt {tilt:.2} dB");
    }

    #[test]
    fn a_5_khz_high_pass_takes_a_500_hz_band_down_by_30_db() {
        let input = noise(1);
        let out = filtered(FilterMode::HighPass, 5_000.0, &input);
        let cut = db(band_power(&out, 400.0, 600.0) / band_power(&input, 400.0, 600.0));
        let kept =
            db(band_power(&out, 12_000.0, 16_000.0) / band_power(&input, 12_000.0, 16_000.0));
        assert!(cut < -30.0, "500 Hz band: {cut:.1} dB");
        assert!(kept > -1.0, "12–16 kHz band: {kept:.1} dB");
    }

    #[test]
    fn the_low_pass_and_band_pass_keep_their_bands() {
        let input = noise(2);
        let low = filtered(FilterMode::LowPass, 1_000.0, &input);
        assert!(
            db(band_power(&low, 8_000.0, 12_000.0) / band_power(&input, 8_000.0, 12_000.0)) < -30.0
        );
        let band = filtered(FilterMode::BandPass, 2_000.0, &input);
        let centre = db(band_power(&band, 1_900.0, 2_100.0) / band_power(&input, 1_900.0, 2_100.0));
        assert!(
            centre.abs() < 1.0,
            "unity gain at the centre: {centre:.2} dB"
        );
        assert!(db(band_power(&band, 100.0, 200.0) / band_power(&input, 100.0, 200.0)) < -15.0);
    }
}
