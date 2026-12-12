//! Baking: turning one wave cycle into band-limited lookup tables, and converting
//! keyframes between curves and harmonics.
//!
//! A drawn cycle can contain harmonics far above what a sample rate can represent;
//! played back directly they fold down as harsh, inharmonic aliasing. Baking keeps
//! [`LEVELS`] copies of the cycle with progressively fewer harmonics, one per octave, and
//! the oscillator plays the richest copy whose harmonics all stay below half the sample
//! rate. A wave baked fine keeps [`FINE_LEVELS`]: below 32 harmonics, one per harmonic
//! count, so a high note plays every harmonic that fits rather than as few as half.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Weak};

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use crate::curve::{Curve, Interp, Point};
use crate::wave::{Harmonics, MAX_HARMONICS, Wave, fit_curve};

/// Samples a curve is baked from, and the longest table: one cycle.
pub const TABLE_LEN: usize = 2048;
/// Band-limited levels per wave.
pub const LEVELS: usize = 10;
/// Band-limited levels per wave baked fine: the octave levels down to 31 harmonics
/// (level 5), then one level per harmonic count, 30 down to 1.
pub const FINE_LEVELS: usize = 36;
/// Fewest samples a table holds per cycle of its top harmonic. With 64, linear
/// interpolation in a shortened table stays more than 60 dB below the note (RMS against
/// its peak); 32 is not enough at the top level, a lone sine (MVP design §4.2).
pub const MIN_CYCLE_SAMPLES: usize = 64;
/// Harmonics reported for the editor's bar chart.
pub const DISPLAY_HARMONICS: usize = 32;
/// A level-0 peak below this counts as a flat (silent) wave.
const SILENT_PEAK: f32 = 1e-6;
/// Converting harmonics to a curve keeps the spectral error
/// ([`Harmonics::spectral_error_db`]) within this, dB. Converting a curve to harmonics
/// loses nothing within it (bar what lies above [`MAX_HARMONICS`]), so curves round-trip
/// within it too. At 0.5 dB, the coarsest tolerance already meets it for most waves; a
/// tighter bound would cost the square and drawn curves twice the points.
pub const CONVERSION_ERROR_DB: f32 = 0.5;
/// The tolerances, peak 1, that harmonics try in turn as they become a curve, coarsest
/// (fewest points) first. A curve through every sample, which the bake reads exactly,
/// is the last resort.
pub const CURVE_TOLERANCES: [f32; 6] = [0.03, 0.01, 3e-3, 1e-3, 3e-4, 1e-4];

/// The highest harmonic kept at `level`: 1023, 511, 255, …, 3, 1.
pub const fn top_harmonic(level: usize) -> usize {
    (TABLE_LEN / 2 - 1) >> level
}

/// Levels per wave, baked `fine` or by octaves.
pub const fn levels(fine: bool) -> usize {
    if fine { FINE_LEVELS } else { LEVELS }
}

/// The highest harmonic kept at `level` of a wave baked `fine` or by octaves: fine, 1023,
/// 511, …, 31, then 30, 29, …, 1.
pub const fn top_harmonic_in(level: usize, fine: bool) -> usize {
    if fine && level > 5 {
        FINE_LEVELS - level
    } else {
        top_harmonic(level)
    }
}

/// Samples in `level`'s table, before its guard sample: the shortest power of two with at
/// least [`MIN_CYCLE_SAMPLES`] samples per cycle of its top harmonic, and at most
/// [`TABLE_LEN`].
pub const fn table_len(level: usize) -> usize {
    table_len_in(level, false)
}

/// [`table_len`] of a wave baked `fine` or by octaves.
pub const fn table_len_in(level: usize, fine: bool) -> usize {
    let len = (MIN_CYCLE_SAMPLES * top_harmonic_in(level, fine)).next_power_of_two();
    if len < TABLE_LEN { len } else { TABLE_LEN }
}

/// The level to play at `freq` Hz: the first whose top harmonic stays below half the
/// sample rate. `None` when even the fundamental is at or above it: a component exactly
/// at half the sample rate has no defined level (it depends on its phase).
pub fn level_for(freq: f32, sample_rate: f32) -> Option<usize> {
    level_in(freq, sample_rate, false)
}

/// [`level_for`] in a wave baked `fine` or by octaves.
pub fn level_in(freq: f32, sample_rate: f32, fine: bool) -> Option<usize> {
    let nyquist = 0.5 * sample_rate;
    (0..levels(fine)).find(|&level| (top_harmonic_in(level, fine) as f32 * freq) < nyquist)
}

/// One cycle as band-limited tables: levels `first_level()` to [`BakedWave::levels`] − 1.
///
/// Level ℓ's table holds [`table_len_in`]`(ℓ)` samples plus a guard sample equal to the
/// first, so linear interpolation never wraps. All levels share one gain, level 0's
/// (which peaks at 1.0), also when level 0 isn't kept.
#[derive(Clone, Debug, PartialEq)]
pub struct BakedWave {
    first_level: usize,
    /// Baked with [`FINE_LEVELS`] rather than [`LEVELS`].
    fine: bool,
    /// Where each level's table starts in `tables`, and where the last one ends. Levels
    /// below `first_level` start and end at 0.
    starts: [usize; FINE_LEVELS + 1],
    tables: Box<[f32]>,
    harmonics: [f32; DISPLAY_HARMONICS],
}

impl BakedWave {
    /// The lowest level kept; every level above it is kept too.
    pub fn first_level(&self) -> usize {
        self.first_level
    }

    /// Whether it was baked with [`FINE_LEVELS`].
    pub fn fine(&self) -> bool {
        self.fine
    }

    /// The table for `level`, with its guard sample.
    ///
    /// # Panics
    /// If `level` is below [`BakedWave::first_level`] or not below its levels.
    pub fn table(&self, level: usize) -> &[f32] {
        assert!(level >= self.first_level, "level {level} is not kept");
        &self.tables[self.starts[level]..self.starts[level + 1]]
    }

    /// Bytes the tables take.
    pub fn table_bytes(&self) -> usize {
        size_of_val(&*self.tables)
    }

    /// Amplitudes of harmonics 1 to [`DISPLAY_HARMONICS`], in the baked output's units.
    pub fn harmonics(&self) -> &[f32; DISPLAY_HARMONICS] {
        &self.harmonics
    }

    /// Room for levels `first_level` and up, each `len(level)` samples plus a guard.
    fn empty(first_level: usize, fine: bool, len: impl Fn(usize) -> usize) -> Self {
        let mut starts = [0; FINE_LEVELS + 1];
        for level in first_level..levels(fine) {
            starts[level + 1] = starts[level] + len(level) + 1;
        }
        Self {
            first_level,
            fine,
            tables: vec![0.0; starts[levels(fine)]].into_boxed_slice(),
            starts,
            harmonics: [0.0; DISPLAY_HARMONICS],
        }
    }

    /// A wave keeping levels `first_level` and up, whose level `l` table holds `values[l]`
    /// everywhere, so tests can tell which level an oscillator reads.
    #[cfg(test)]
    pub(crate) fn constant_levels(first_level: usize, values: [f32; LEVELS]) -> Self {
        let mut wave = Self::empty(first_level, false, table_len);
        for level in first_level..LEVELS {
            let (start, end) = (wave.starts[level], wave.starts[level + 1]);
            wave.tables[start..end].fill(values[level]);
        }
        wave
    }
}

/// Bakes waves; keeps its FFT plans and buffers between bakes.
pub struct Baker {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    time: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    level_spectrum: Vec<Complex<f32>>,
}

impl Default for Baker {
    fn default() -> Self {
        Self::new()
    }
}

impl Baker {
    pub fn new() -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(TABLE_LEN);
        let inverse = planner.plan_fft_inverse(TABLE_LEN);
        let spectrum = forward.make_output_vec();
        Self {
            time: forward.make_input_vec(),
            level_spectrum: spectrum.clone(),
            spectrum,
            forward,
            inverse,
        }
    }

    /// Bakes every level of one cycle of `curve`, sampled at phases k / [`TABLE_LEN`]
    /// across its x range.
    pub fn bake_curve(&mut self, curve: &Curve) -> BakedWave {
        self.bake_curve_from(curve, 0)
    }

    /// Bakes levels `first_level` to [`LEVELS`] − 1 of one cycle of `curve`.
    ///
    /// # Panics
    /// If `first_level` is not below [`LEVELS`].
    pub fn bake_curve_from(&mut self, curve: &Curve, first_level: usize) -> BakedWave {
        self.bake(&curve.sample(TABLE_LEN), first_level, false, table_len)
    }

    /// Bakes every level of one cycle given as [`TABLE_LEN`] samples.
    ///
    /// # Panics
    /// If `samples` is not [`TABLE_LEN`] long.
    pub fn bake_samples(&mut self, samples: &[f32]) -> BakedWave {
        self.bake(samples, 0, false, table_len)
    }

    /// Every level of `curve` at the full [`TABLE_LEN`], as the POC baked them, to compare
    /// shortened tables with.
    #[cfg(test)]
    pub(crate) fn bake_curve_full(&mut self, curve: &Curve) -> BakedWave {
        self.bake(&curve.sample(TABLE_LEN), 0, false, |_| TABLE_LEN)
    }

    /// Bakes levels `first_level` and up of `wave`, `fine` or by octaves: a curve as
    /// [`Baker::bake_curve_from`] does, harmonics straight from their spectrum, with the
    /// same levels, table lengths and gain.
    ///
    /// # Panics
    /// If `first_level` is not below its levels.
    pub fn bake_wave_from(&mut self, wave: &Wave, first_level: usize, fine: bool) -> BakedWave {
        let len = |level| table_len_in(level, fine);
        match wave {
            Wave::Curve(curve) => self.bake(&curve.sample(TABLE_LEN), first_level, fine, len),
            Wave::Harmonics(harmonics) => {
                self.load_harmonics(harmonics);
                self.bake_spectrum(first_level, fine, len)
            }
        }
    }

    /// The first [`MAX_HARMONICS`] harmonics of `curve`, a wave in
    /// [`crate::curve::Domain::WAVE`], from the FFT a bake starts with. Its DC offset and
    /// any harmonics above those are dropped.
    pub fn curve_to_harmonics(&mut self, curve: &Curve) -> Harmonics {
        self.load_samples(&curve.sample(TABLE_LEN));
        let scale = 2.0 / TABLE_LEN as f32;
        let (amps, phases) = self.spectrum[1..=MAX_HARMONICS]
            .iter()
            .map(|bin| {
                // A bin of a·sin(θ + φ) is (N / 2)·a·(sin φ − i·cos φ).
                let phase = bin.arg() + FRAC_PI_2;
                (
                    bin.norm() * scale,
                    if phase > PI { phase - TAU } else { phase },
                )
            })
            .unzip();
        Harmonics::new(amps, phases).expect("a wave's spectrum is finite")
    }

    /// A curve that sounds as `harmonics` do. The wave is sampled at [`TABLE_LEN`]
    /// phases, scaled to peak at 1, and fitted with the fewest points that keep its
    /// spectrum within [`CONVERSION_ERROR_DB`] (see [`Harmonics::spectral_error_db`]):
    /// each of [`CURVE_TOLERANCES`] in turn, coarsest first, until one does. Silent
    /// harmonics give a flat line.
    pub fn harmonics_to_curve(&mut self, harmonics: &Harmonics) -> Curve {
        self.load_harmonics(harmonics);
        self.level_spectrum.copy_from_slice(&self.spectrum);
        self.inverse
            .process(&mut self.level_spectrum, &mut self.time)
            .expect("buffers come from the plan");
        let peak = self.time.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        if peak / TABLE_LEN as f32 <= SILENT_PEAK {
            return Curve::new(
                vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0)],
                vec![Interp::Linear],
            )
            .expect("a flat line is a valid curve");
        }
        let samples: Vec<f32> = self.time.iter().map(|v| v / peak).collect();
        for tolerance in CURVE_TOLERANCES {
            let curve = fit_curve(&samples, tolerance);
            let error = harmonics.spectral_error_db(&self.curve_to_harmonics(&curve));
            if error <= CONVERSION_ERROR_DB {
                return curve;
            }
        }
        // Through every sample: the bake reads exactly them.
        fit_curve(&samples, 0.0)
    }

    /// Bakes levels `first_level` and up of `samples`, `fine` or by octaves, level ℓ's
    /// table `len(ℓ)` samples long (a power of two that divides [`TABLE_LEN`]).
    fn bake(
        &mut self,
        samples: &[f32],
        first_level: usize,
        fine: bool,
        len: impl Fn(usize) -> usize,
    ) -> BakedWave {
        self.load_samples(samples);
        self.bake_spectrum(first_level, fine, len)
    }

    /// Puts the spectrum of `samples`, one cycle, in `spectrum`.
    fn load_samples(&mut self, samples: &[f32]) {
        assert_eq!(samples.len(), TABLE_LEN, "a cycle is {TABLE_LEN} samples");
        self.time.copy_from_slice(samples);
        self.forward
            .process(&mut self.time, &mut self.spectrum)
            .expect("buffers come from the plan");
        // No DC offset, and never the table's own Nyquist bin.
        self.spectrum[0] = Complex::ZERO;
        self.spectrum[TABLE_LEN / 2] = Complex::ZERO;
    }

    /// Puts the spectrum of `harmonics` in `spectrum`, scaled as the FFT of their wave
    /// sampled at [`TABLE_LEN`] phases would be, with the largest amplitude taken as 1:
    /// only their ratios matter, so amplitudes too small to count or so large they would
    /// overflow bake as any others do. Silent harmonics stay silent.
    fn load_harmonics(&mut self, harmonics: &Harmonics) {
        self.spectrum.fill(Complex::ZERO);
        let largest = harmonics.amps().iter().copied().fold(0.0_f32, f32::max);
        if largest == 0.0 {
            return;
        }
        let half = 0.5 * TABLE_LEN as f32;
        let bins = self.spectrum[1..].iter_mut();
        for (bin, (&amp, &phase)) in bins.zip(harmonics.amps().iter().zip(harmonics.phases())) {
            let (sin, cos) = phase.sin_cos();
            let amp = half * (amp / largest);
            *bin = Complex::new(amp * sin, -amp * cos);
        }
    }

    /// Bakes levels `first_level` and up, `fine` or by octaves, of the wave whose spectrum
    /// is in `spectrum`.
    fn bake_spectrum(
        &mut self,
        first_level: usize,
        fine: bool,
        len: impl Fn(usize) -> usize,
    ) -> BakedWave {
        assert!(
            first_level < levels(fine),
            "level {first_level} does not exist"
        );
        let mut wave = BakedWave::empty(first_level, fine, &len);
        // realfft's inverse is unnormalised.
        let scale = 1.0 / TABLE_LEN as f32;
        let mut peak = 0.0_f32;
        // Level 0 sets the gain, so it is built even when it isn't kept.
        for level in (0..levels(fine)).filter(|&l| l == 0 || l >= first_level) {
            self.level_spectrum.copy_from_slice(&self.spectrum);
            self.level_spectrum[top_harmonic_in(level, fine) + 1..].fill(Complex::ZERO);
            self.inverse
                .process(&mut self.level_spectrum, &mut self.time)
                .expect("buffers come from the plan");
            if level == 0 {
                peak = self.time.iter().fold(0.0, |m, v| m.max((v * scale).abs()));
            }
            if level >= first_level {
                // The level has no harmonic at or above half its length, so every
                // step-th sample is exactly its shorter table.
                let len = len(level);
                let (start, end) = (wave.starts[level], wave.starts[level + 1]);
                let table = &mut wave.tables[start..end];
                let samples = self.time.iter().step_by(TABLE_LEN / len);
                for (out, v) in table.iter_mut().zip(samples) {
                    *out = v * scale;
                }
                table[len] = table[0];
            }
        }

        let gain = if peak > SILENT_PEAK { 1.0 / peak } else { 0.0 };
        wave.tables.iter_mut().for_each(|v| *v *= gain);
        for (h, amplitude) in wave.harmonics.iter_mut().enumerate() {
            *amplitude = self.spectrum[h + 1].norm() * 2.0 * scale * gain;
        }
        wave
    }
}

/// The bakes of keyframes that share a hash, with their keyframes.
type SameHash = Vec<(Wave, Weak<BakedWave>)>;

/// Baked keyframes by their content, first level and fineness, so a wave used in several
/// zones, instruments or tracks is baked and stored once (MVP design §4.2).
///
/// Entries are weak: a bake that nothing holds any more is freed, and its entry goes at a
/// later insert. Lookups hash the keyframe's exact contents, so they take no longer with
/// more entries.
#[derive(Debug, Default)]
pub struct WaveCache {
    /// Bakes by (keyframe hash, first level, fine); keyframes with the same hash share a
    /// list.
    entries: HashMap<(u64, usize, bool), SameHash>,
    /// Entries stored, freed ones included.
    stored: usize,
    /// When `stored` reaches this, freed entries are swept out.
    sweep_at: usize,
}

impl WaveCache {
    /// Entries kept before the first sweep.
    const FIRST_SWEEP: usize = 64;

    /// The bake of `wave` from `first_level`, `fine` or by octaves, if something still
    /// holds it.
    pub fn get(&self, wave: &Wave, first_level: usize, fine: bool) -> Option<Arc<BakedWave>> {
        self.entries
            .get(&(content_hash(wave), first_level, fine))?
            .iter()
            .find(|(w, _)| w == wave)
            .and_then(|(_, baked)| baked.upgrade())
    }

    /// Stores `baked` as the bake of `wave` from `first_level` (baked fine or not, as it
    /// says) and returns it; or, when another baker stored one first, returns that one,
    /// so both share it.
    pub fn insert(
        &mut self,
        wave: &Wave,
        first_level: usize,
        baked: Arc<BakedWave>,
    ) -> Arc<BakedWave> {
        if self.stored >= self.sweep_at {
            self.sweep();
        }
        let list = self
            .entries
            .entry((content_hash(wave), first_level, baked.fine))
            .or_default();
        match list.iter_mut().find(|(w, _)| w == wave) {
            Some((_, entry)) => match entry.upgrade() {
                Some(stored) => return stored,
                None => *entry = Arc::downgrade(&baked),
            },
            None => {
                list.push((wave.clone(), Arc::downgrade(&baked)));
                self.stored += 1;
            }
        }
        baked
    }

    /// Drops the entries of freed bakes.
    fn sweep(&mut self) {
        self.entries.retain(|_, list| {
            list.retain(|(_, baked)| baked.strong_count() > 0);
            !list.is_empty()
        });
        self.stored = self.entries.values().map(Vec::len).sum();
        self.sweep_at = (2 * self.stored).max(Self::FIRST_SWEEP);
    }
}

/// A hash of `wave`'s kind and exact values (0.0 and −0.0 alike, as `==` has them).
fn content_hash(wave: &Wave) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut value = |v: f32| (v + 0.0).to_bits().hash(&mut hasher);
    match wave {
        Wave::Curve(curve) => {
            for point in curve.points() {
                value(point.x);
                value(point.y);
            }
            for seg in curve.segs() {
                match *seg {
                    Interp::Linear => value(-1.0),
                    Interp::Hold => value(-2.0),
                    Interp::Bezier { c1, c2 } => {
                        [c1.t, c1.dy, c2.t, c2.dy].into_iter().for_each(&mut value)
                    }
                }
            }
        }
        Wave::Harmonics(harmonics) => {
            // Marks the kind: a curve's values never start with NaN.
            value(f32::NAN);
            harmonics.amps().iter().copied().for_each(&mut value);
            harmonics.phases().iter().copied().for_each(&mut value);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;
    use std::ops::Range;

    use super::*;
    use crate::curve::{Domain, Handle};

    /// Each kept level's table without its guard sample.
    fn levels(wave: &BakedWave) -> impl Iterator<Item = (usize, &[f32])> {
        (wave.first_level()..LEVELS).map(|l| {
            let table = wave.table(l);
            (l, &table[..table.len() - 1])
        })
    }

    fn line(y0: f32, y1: f32) -> Curve {
        Curve::new(
            vec![Point::new(0.0, y0), Point::new(1.0, y1)],
            vec![Interp::Linear],
        )
        .unwrap()
    }

    #[test]
    fn dc_offset_is_removed_at_every_level() {
        let wave = Baker::new().bake_curve(&line(0.2, 0.9));
        for (level, table) in levels(&wave) {
            let mean = table.iter().sum::<f32>() / table.len() as f32;
            assert!(mean.abs() < 1e-6, "level {level}: mean {mean}");
        }
    }

    #[test]
    fn no_level_has_energy_above_its_top_harmonic() {
        let wave = Baker::new().bake_curve(&Curve::saw());
        let mut planner = RealFftPlanner::<f32>::new();
        for (level, table) in levels(&wave) {
            let fft = planner.plan_fft_forward(table.len());
            let mut spectrum = fft.make_output_vec();
            let mut input = table.to_vec();
            fft.process(&mut input, &mut spectrum).unwrap();
            let fundamental = spectrum[1].norm();
            let leak = spectrum[top_harmonic(level) + 1..]
                .iter()
                .fold(0.0_f32, |m, c| m.max(c.norm()));
            assert!(
                leak < 1e-5 * fundamental,
                "level {level}: {leak} vs {fundamental}"
            );
        }
    }

    #[test]
    fn level_0_peaks_at_one_and_every_table_ends_with_its_first_sample() {
        let wave = Baker::new().bake_curve(&Curve::saw());
        let peak = wave.table(0).iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!((peak - 1.0).abs() < 1e-6, "peak {peak}");
        for level in 0..LEVELS {
            let table = wave.table(level);
            assert_eq!(table[table.len() - 1], table[0]);
        }
    }

    #[test]
    fn a_sine_stays_a_sine_at_every_level() {
        let sine: Vec<f32> = (0..TABLE_LEN)
            .map(|k| (TAU * k as f32 / TABLE_LEN as f32).sin())
            .collect();
        let wave = Baker::new().bake_samples(&sine);
        for (level, table) in levels(&wave) {
            let n = table.len() as f32;
            let err = table.iter().enumerate().fold(0.0_f32, |m, (k, a)| {
                m.max((a - (TAU * k as f32 / n).sin()).abs())
            });
            assert!(err < 1e-5, "level {level}: error {err}");
        }
        assert!((wave.harmonics()[0] - 1.0).abs() < 1e-5);
        assert!(wave.harmonics()[1..].iter().all(|&a| a < 1e-5));
    }

    #[test]
    fn a_flat_curve_bakes_to_silence() {
        let wave = Baker::new().bake_curve(&line(0.3, 0.3));
        assert!(wave.tables.iter().all(|&v| v == 0.0));
        assert!(wave.harmonics().iter().all(|&a| a == 0.0));
    }

    #[test]
    fn the_level_is_the_richest_that_stays_below_nyquist() {
        let sr = 48_000.0;
        assert_eq!(level_for(20.0, sr), Some(0));
        assert_eq!(level_for(23.46, sr), Some(0)); // 1023 × 23.46 = 23 999.6 Hz
        assert_eq!(level_for(23.47, sr), Some(1));
        assert_eq!(level_for(2093.0, sr), Some(7)); // C7: 7 harmonics, up to 14.7 kHz
        assert_eq!(level_for(23_999.0, sr), Some(9));
        assert_eq!(level_for(24_000.0, sr), None);
    }

    #[test]
    fn tables_are_as_short_as_their_top_harmonic_allows() {
        let lens: Vec<usize> = (0..LEVELS).map(table_len).collect();
        let s = MIN_CYCLE_SAMPLES;
        for (level, &len) in lens.iter().enumerate() {
            let needed = s * top_harmonic(level);
            assert!(len.is_power_of_two() && (s..=TABLE_LEN).contains(&len));
            // Long enough unless capped, and no longer than it needs.
            assert!(len == TABLE_LEN || len >= needed, "level {level}: {len}");
            assert!(len / 2 < needed, "level {level}: {len}");
        }
        assert_eq!(lens[LEVELS - 1], s);
        assert_eq!(lens[0], TABLE_LEN);
    }

    #[test]
    fn a_wave_baked_from_a_higher_level_keeps_the_full_waves_gain_and_tables() {
        let mut baker = Baker::new();
        let curve = line(-0.4, 0.9);
        let full = baker.bake_curve(&curve);
        let culled = baker.bake_curve_from(&curve, 4);
        assert_eq!(culled.first_level(), 4);
        assert_eq!(culled.harmonics(), full.harmonics());
        for level in 4..LEVELS {
            assert_eq!(culled.table(level), full.table(level), "level {level}");
        }
        assert!(culled.table_bytes() < full.table_bytes());
    }

    #[test]
    fn shortened_tables_hold_the_full_tables_samples() {
        let mut baker = Baker::new();
        let short = baker.bake_curve(&Curve::square());
        let full = baker.bake_curve_full(&Curve::square());
        for level in 0..LEVELS {
            let (short, full) = (short.table(level), full.table(level));
            let step = TABLE_LEN / (short.len() - 1);
            for (k, &v) in short.iter().enumerate() {
                assert_eq!(v, full[k * step], "level {level}, sample {k}");
            }
        }
    }

    #[test]
    fn the_cache_finds_a_bake_by_its_keyframe_and_first_level_while_something_holds_it() {
        let (mut cache, mut baker) = (WaveCache::default(), Baker::new());
        let saw = Wave::Curve(Curve::saw());
        let baked = cache.insert(&saw, 3, Arc::new(baker.bake_wave_from(&saw, 3, false)));
        assert!(Arc::ptr_eq(&cache.get(&saw, 3, false).unwrap(), &baked));
        // Other levels, fine tables, or another curve, are other bakes.
        assert!(cache.get(&saw, 4, false).is_none());
        assert!(cache.get(&saw, 3, true).is_none());
        assert!(cache.get(&Curve::square().into(), 3, false).is_none());
        // Harmonics are found by their contents too, and are not the curve they came from.
        let h = baker.curve_to_harmonics(&Curve::saw());
        let bars = Wave::Harmonics(h.clone());
        assert!(cache.get(&bars, 3, false).is_none());
        let baked_bars = cache.insert(&bars, 3, Arc::new(baker.bake_wave_from(&bars, 3, false)));
        let again = Wave::Harmonics(baker.curve_to_harmonics(&Curve::saw()));
        assert!(Arc::ptr_eq(
            &cache.get(&again, 3, false).unwrap(),
            &baked_bars
        ));
        let mut amps = h.amps().to_vec();
        amps[1] *= 0.5;
        let other = Harmonics::new(amps, h.phases().to_vec()).unwrap();
        assert!(cache.get(&other.into(), 3, false).is_none());
        drop(baked);
        assert!(
            cache.get(&saw, 3, false).is_none(),
            "freed once nothing holds it"
        );
        assert!(cache.get(&bars, 3, false).is_some());
    }

    #[test]
    fn a_fine_wave_keeps_a_level_per_harmonic_count_below_32_and_the_octave_levels_as_they_were() {
        let tops: Vec<usize> = (0..FINE_LEVELS).map(|l| top_harmonic_in(l, true)).collect();
        let mut expected = vec![1023, 511, 255, 127, 63];
        expected.extend((1..=31).rev());
        assert_eq!(tops, expected);
        // G6 (1568 Hz) at 44.1 kHz: 14 harmonics fit below 22.05 kHz, but an octave level
        // holds 7.
        assert_eq!(
            level_in(1568.0, 44_100.0, true).map(|l| top_harmonic_in(l, true)),
            Some(14)
        );
        assert_eq!(level_for(1568.0, 44_100.0).map(top_harmonic), Some(7));
        let mut baker = Baker::new();
        let saw = Wave::Curve(Curve::saw());
        let (coarse, fine) = (
            baker.bake_wave_from(&saw, 2, false),
            baker.bake_wave_from(&saw, 2, true),
        );
        assert!(fine.fine() && !coarse.fine());
        // Each octave level is the same table at its place among the fine ones.
        for level in 2..LEVELS {
            let at = (2..FINE_LEVELS).find(|&l| top_harmonic_in(l, true) == top_harmonic(level));
            assert_eq!(
                coarse.table(level),
                fine.table(at.unwrap()),
                "level {level}"
            );
        }
        // And no fine level has energy above its top harmonic.
        let mut planner = RealFftPlanner::<f32>::new();
        for level in 2..FINE_LEVELS {
            let table = fine.table(level);
            let table = &table[..table.len() - 1];
            let fft = planner.plan_fft_forward(table.len());
            let (mut input, mut spectrum) = (table.to_vec(), fft.make_output_vec());
            fft.process(&mut input, &mut spectrum).unwrap();
            let top = top_harmonic_in(level, true);
            let leak = spectrum[top + 1..]
                .iter()
                .fold(0.0_f32, |m, c| m.max(c.norm()));
            assert!(leak < 1e-5 * spectrum[1].norm(), "level {level}: {leak}");
            assert!(
                spectrum[top].norm() > 1e-3 * spectrum[1].norm(),
                "level {level}"
            );
        }
    }

    /// A drawn cycle: bezier, straight and held segments, with a jump.
    fn drawn() -> Curve {
        let h = |t, dy| Handle { t, dy };
        let points = [
            (0.0, 0.0),
            (0.2, 0.9),
            (0.45, 0.4),
            (0.45, -0.6),
            (0.8, -0.2),
            (1.0, 0.0),
        ];
        let segs = vec![
            Interp::Bezier {
                c1: h(0.4, 0.3),
                c2: h(0.5, 0.1),
            },
            Interp::Linear,
            Interp::Hold,
            Interp::Bezier {
                c1: h(0.3, -0.3),
                c2: h(0.3, 0.2),
            },
            Interp::Linear,
        ];
        Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            segs,
        )
        .unwrap()
    }

    /// Harmonics as analysis writes them: 40 overtones falling with a formant's bumps,
    /// sharing sine phases.
    fn analysed() -> Harmonics {
        let amps: Vec<f32> = (1..=40)
            .map(|k| {
                let k = k as f32;
                (1.0 + 0.8 * (0.7 * k).sin()) * (-k / 25.0).exp() / k
            })
            .collect();
        Harmonics::new(amps, vec![0.0; 40]).unwrap()
    }

    #[test]
    fn a_curve_converted_to_harmonics_bakes_to_the_same_tables() {
        let mut baker = Baker::new();
        let largest_difference =
            |a: &BakedWave, b: &BakedWave, levels: Range<usize>, scale: f32| {
                levels
                    .map(|l| {
                        let pairs = a.table(l).iter().zip(b.table(l));
                        pairs.fold(0.0_f32, |m, (x, y)| m.max((x - y * scale).abs()))
                    })
                    .fold(0.0_f32, f32::max)
            };
        // A sine has nothing above harmonic 512: every level is the same within float
        // error (measured 6.0e-7), culled or not.
        let sine = Curve::sine();
        let bars = Wave::Harmonics(baker.curve_to_harmonics(&sine));
        for first in [0, 3] {
            let (curve, harmonics) = (
                baker.bake_curve_from(&sine, first),
                baker.bake_wave_from(&bars, first, false),
            );
            assert_eq!(harmonics.first_level(), first);
            let error = largest_difference(&curve, &harmonics, first..LEVELS, 1.0);
            assert!(error < 1e-6, "from level {first}: {error}");
        }
        // Other curves lose their harmonics above 512, which changes level 0 and, through
        // its peak, the gain shared by every level: 1.1 dB for a saw. Levels 1 and up
        // are the same within float error (measured 7.5e-7) once scaled alike.
        for curve in [Curve::triangle(), Curve::saw(), Curve::square(), drawn()] {
            let full = baker.bake_curve(&curve);
            let bars = Wave::Harmonics(baker.curve_to_harmonics(&curve));
            let harmonics = baker.bake_wave_from(&bars, 0, false);
            let scale = full.harmonics()[0] / harmonics.harmonics()[0];
            let error = largest_difference(&full, &harmonics, 1..LEVELS, scale);
            assert!(error < 1e-6, "{curve:?}: {error}");
            assert_eq!(full.table_bytes(), harmonics.table_bytes());
        }
    }

    #[test]
    fn conversions_round_trip_within_half_a_db_with_few_points() {
        // The spectral error: with both spectra scaled to their strongest harmonic, every
        // harmonic within 40 dB of it keeps its level within CONVERSION_ERROR_DB (0.5 dB),
        // and no quieter one rises more than that above −40 dB. Measured worst: 0.49 dB
        // (the drawn curve). Points measured: triangle 4, saw 23, square 41, drawn 20,
        // analysed 12, its scattered-phase twin 47.
        let mut baker = Baker::new();
        let check = |baker: &mut Baker, harmonics: &Harmonics| {
            let curve = baker.harmonics_to_curve(harmonics);
            assert!(Domain::WAVE.contains(&curve));
            assert!(
                curve.points().len() <= 48,
                "{} points",
                curve.points().len()
            );
            let back = baker.curve_to_harmonics(&curve);
            let error = harmonics.spectral_error_db(&back);
            assert!(error <= CONVERSION_ERROR_DB, "{error} dB");
        };
        // Curve → harmonics → curve.
        for curve in [Curve::saw(), Curve::square(), Curve::triangle(), drawn()] {
            let harmonics = baker.curve_to_harmonics(&curve);
            check(&mut baker, &harmonics);
        }
        // Harmonics → curve → harmonics.
        let analysed = analysed();
        check(&mut baker, &analysed);
        let scattered: Vec<f32> = (1..=40)
            .map(|k| (1.3 * (k * k) as f32) % TAU - PI)
            .collect();
        let scattered = Harmonics::new(analysed.amps().to_vec(), scattered).unwrap();
        check(&mut baker, &scattered);
    }

    #[test]
    fn silent_harmonics_become_a_flat_line() {
        let mut baker = Baker::new();
        let silent = Harmonics::new(vec![0.0; 8], vec![0.0; 8]).unwrap();
        let curve = baker.harmonics_to_curve(&silent);
        assert!(curve.points().iter().all(|p| p.y == 0.0));
        let baked = baker.bake_wave_from(&silent.into(), 0, false);
        assert!(baked.tables.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn harmonics_bake_alike_at_any_scale() {
        // Analysis gives a recording's measured amplitudes: a quiet late keyframe can be
        // far below 1, and nothing bounds them above. Only their ratios matter.
        let mut baker = Baker::new();
        let analysed = analysed();
        let scaled = |scale: f32| {
            let amps = analysed.amps().iter().map(|a| a * scale).collect();
            Harmonics::new(amps, analysed.phases().to_vec()).unwrap()
        };
        let one = baker.bake_wave_from(&analysed.clone().into(), 0, false);
        for scale in [1e-9, 1e30, 1e36] {
            let harmonics = scaled(scale);
            let wave = baker.bake_wave_from(&harmonics.clone().into(), 0, false);
            assert!(wave.tables.iter().all(|v| v.is_finite()), "at {scale}");
            let error = (0..LEVELS)
                .flat_map(|l| one.table(l).iter().zip(wave.table(l)))
                .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
            assert!(error < 1e-6, "at {scale}: {error}");
            let curve = baker.harmonics_to_curve(&harmonics);
            assert!(curve.points().iter().any(|p| p.y != 0.0), "at {scale}");
        }
    }

    #[test]
    fn harmonics_bake_with_their_phases() {
        // Harmonic 2 a quarter cycle on (a cosine), at half the fundamental's level.
        let bars = Harmonics::new(vec![1.0, 0.5], vec![0.0, FRAC_PI_2]).unwrap();
        let wave = Baker::new().bake_wave_from(&bars.into(), 0, false);
        let table = wave.table(0);
        let n = TABLE_LEN as f32;
        let expected = |k: usize| {
            let x = TAU * k as f32 / n;
            x.sin() + 0.5 * (2.0 * x).cos()
        };
        let peak = (0..TABLE_LEN).fold(0.0_f32, |m, k| m.max(expected(k).abs()));
        for (k, &v) in table[..TABLE_LEN].iter().enumerate() {
            assert!((v - expected(k) / peak).abs() < 1e-5, "sample {k}");
        }
    }
}
