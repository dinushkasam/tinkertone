//! A recorded note measured over time: level, pitch, overtones and noise (MVP design
//! §5.2), and recordings of several notes cut into single ones.

use std::ops::Range;

use crate::noise::{from_hz, gap_centre, track_noise};
use crate::pitch;
use crate::spectrum::{
    Overtones, Spectra, blackman_harris, fit_stretch, peak, refine_f0, track_overtones,
};

/// Analysis frames are this far apart, seconds.
pub const HOP_SECONDS: f32 = 0.01;
/// Overtones are tracked up to this frequency, Hz (and below 45 % of the sample rate).
const TOP_HZ: f32 = 20_000.0;
/// The pitch of a note is searched within this factor of the expected one.
const PITCH_SPAN: f32 = 1.5;
/// Its nominal pitch is the median over frames within this many dB of its peak.
const NOMINAL_DB: f32 = 20.0;
/// Pitch readings further than this from the nominal pitch are dropped, cents.
const MAX_JUMP_CENTS: f32 = 300.0;
/// Where YIN finds a period in fewer than half a note's loud frames, it reads the note
/// low-passed above this many of its overtones.
const LOW_OVERTONES: f32 = 6.0;

/// Measures cover a note's first 3 s (MVP design §5.3).
pub const MEASURE_SECONDS: f32 = 3.0;
/// Frames, and overtones within a frame, more than this far under the strongest are
/// left out of the measures, dB.
pub const RANGE_DB: f32 = 40.0;
/// The sustain runs from the first to the last frame within this much of the peak, dB.
pub const SUSTAIN_DB: f32 = 15.0;
/// A drum's or a plucked string's recording plays on into the room's background noise,
/// which the instrument doesn't play. The background is the median level over the
/// note's last this many seconds...
const BACKGROUND_SECONDS: f32 = 0.3;
/// ...leaving out digital silence, below this many dBFS, where a file fades out.
const DIGITAL_SILENCE_DB: f32 = -120.0;
/// A note's frames count in the measures only this far over its background, dB, where
/// the background adds at most 0.4 dB.
const OVER_BACKGROUND_DB: f32 = 10.0;

/// Splitting: notes are where the level rises this far above the recording's floor (dB)...
const SPLIT_ABOVE_FLOOR_DB: f32 = 12.0;
/// ...taking the floor as this quantile of the frame levels.
const FLOOR_QUANTILE: f32 = 0.1;
/// Quieter stretches shorter than this don't end a note, seconds.
const MIN_GAP: f32 = 0.1;
/// Louder stretches shorter than this aren't notes, seconds.
const MIN_NOTE: f32 = 0.15;
/// A note's range starts this long before it crosses the threshold...
const LEAD_IN: f32 = 0.05;
/// ...and ends this long after it falls back, seconds.
const TAIL: f32 = 0.1;
/// A cut note starts where it last rises out of a stretch of at least this many 1 ms
/// blocks...
const ONSET_QUIET_MS: usize = 10;
/// ...lying this far under its loudest sample, dB ([`onset`])...
const ONSET_UNDER_PEAK_DB: f32 = 30.0;
/// ...less this much, seconds, so its first rise stays in it.
const ONSET_PRE_ROLL: f32 = 0.005;
/// A note needs a pitch in at least this fraction of its middle frames.
const MIN_VOICED: f32 = 0.6;
/// A note named for its key is heard at it only if its frames with a pitch add up to
/// this long, seconds ([`detect_named_key`]): a click or a breath has less.
const NAMED_VOICED_SECONDS: f32 = 0.15;

/// Frames whose pitch the stretch is fitted from: the loudest this many.
const STRETCH_FRAMES: usize = 12;

/// Modes of unpitched sounds are found and tracked through windows this long, seconds:
/// long enough to tell modes about 40 Hz apart, short enough to follow a drum's decay.
pub const MODE_WINDOW: f32 = 0.1;
/// The level of an unpitched note is measured over this long, seconds: two periods of
/// a bass drum's lowest mode (43 Hz). Over the 20 ms that suits pitched notes, the level
/// of a bass drum swings by up to 7 dB from frame to frame as its modes beat, which no
/// resynthesis follows.
pub const UNPITCHED_LEVEL_SECONDS: f32 = 0.05;
/// An unpitched note is measured from its strike: the first sample within this many dB
/// of its loudest...
const STRIKE_DB: f32 = 30.0;
/// ...less this long, seconds.
const STRIKE_LEAD: f32 = 0.002;
/// Modes are found in the spectrum this long after a note's peak, seconds, past the
/// strike's click.
const MODE_AFTER_PEAK: f32 = 0.03;
/// Modes are peaks within this many dB of the strongest...
const MODE_RANGE_DB: f32 = 40.0;
/// ...between these frequencies, Hz (the top also under 45 % of the sample rate).
const MODE_SPAN: (f32, f32) = (30.0, 16_000.0);
/// The noise of an unpitched note is measured in third-octave bands from this
/// frequency up to the top of [`MODE_SPAN`], Hz...
const NOISE_BANDS_FROM: f32 = 100.0;
/// ...leaving out the bins this close to a mode, in main-lobe half-widths.
const NOISE_CLEAR_LOBES: f32 = 1.5;

/// A mode counts in a frame while its peak stands this far over the noise of its
/// third-octave band, dB.
const MODE_CLEAR_DB: f32 = 10.0;

/// How a note's overtones are found.
#[derive(Clone, Debug, PartialEq)]
pub enum Tracking {
    /// Near multiples of the pitch, stretched by B ([`crate::spectrum::overtone_freq`];
    /// 0 for harmonic sounds).
    Harmonic { stretch: f32 },
    /// At fixed frequencies, Hz: the modes of an unpitched sound such as a drum.
    Modes(Vec<f32>),
}

/// One note's measurements, frame by frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub sample_rate: f32,
    /// Samples between frames; frame `j` is centred on sample `j * hop`.
    pub hop: usize,
    /// The note's pitch: the median over its loud frames, Hz. For an unpitched note, its
    /// strongest mode.
    pub nominal_f0: f32,
    /// RMS level per frame, dBFS.
    pub levels_db: Vec<f32>,
    /// Pitch per frame, refined from the overtones, Hz; `None` throughout for unpitched
    /// notes.
    pub f0: Vec<Option<f32>>,
    pub tracking: Tracking,
    /// The overtones per frame: harmonics (stretched or not) or modes, by [`Tracking`].
    pub overtones: Overtones,
    /// Noise density per frame at each of [`Note::noise_freqs`]: in each gap between
    /// overtones (see [`crate::noise::track_noise`]), or in third-octave bands clear of
    /// the modes.
    pub noise: Vec<Vec<f32>>,
    /// Where the noise is measured, Hz.
    pub noise_freqs: Vec<f32>,
}

impl Note {
    /// Frames per second.
    pub fn frame_rate(&self) -> f32 {
        self.sample_rate / self.hop as f32
    }

    /// Leaves out every frame from `frames` on.
    pub fn truncate(&mut self, frames: usize) {
        self.levels_db.truncate(frames);
        self.f0.truncate(frames);
        self.overtones.amps.truncate(frames);
        self.overtones.freqs.truncate(frames);
        self.noise.truncate(frames);
    }

    /// The loudest frame's level, dBFS.
    pub fn peak_db(&self) -> f32 {
        self.levels_db
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
    }

    /// The frames that measures cover: the first [`MEASURE_SECONDS`].
    pub fn measured(&self) -> Range<usize> {
        0..self
            .levels_db
            .len()
            .min((MEASURE_SECONDS * self.frame_rate()) as usize)
    }

    /// The level a frame needs to count in the measures: within [`RANGE_DB`] of the
    /// peak, and [`OVER_BACKGROUND_DB`] over its recording's background
    /// ([`BACKGROUND_SECONDS`]); for a pitched note, only where that background lies past
    /// its last frame within [`SUSTAIN_DB`] of the peak, so a recording cut before the note
    /// dies away, or where it stops, has none.
    pub fn floor_db(&self) -> f32 {
        let floor = self.peak_db() - RANGE_DB;
        let last = (BACKGROUND_SECONDS * self.frame_rate()).round() as usize;
        let background: Vec<usize> = (0..self.levels_db.len())
            .rev()
            .filter(|&j| self.levels_db[j] > DIGITAL_SILENCE_DB)
            .take(last)
            .collect();
        // Over the whole note, not only the measured seconds: the Iowa trumpet's notes run
        // past them and stop dead with no room after, so their last 0.3 s is the note.
        let loud = self.peak_db() - SUSTAIN_DB;
        let last_loud = (0..self.levels_db.len()).rfind(|&j| self.levels_db[j] >= loud);
        let past_sustain = background
            .last()
            .is_some_and(|&j| last_loud.is_some_and(|l| j > l));
        if !past_sustain && !matches!(self.tracking, Tracking::Modes(_)) {
            return floor;
        }
        median(background.iter().map(|&j| self.levels_db[j]).collect())
            .map_or(floor, |b| floor.max(b + OVER_BACKGROUND_DB))
    }

    /// Measured frames over [`Note::floor_db`] that have a pitch (any, for an unpitched
    /// note).
    pub fn active(&self) -> Vec<usize> {
        let floor = self.floor_db();
        self.measured()
            .filter(|&j| self.levels_db[j] >= floor && self.voiced(j))
            .collect()
    }

    /// Whether frame `j` has a pitch, or the note is unpitched and needs none.
    pub fn voiced(&self, j: usize) -> bool {
        self.f0[j].is_some() || matches!(self.tracking, Tracking::Modes(_))
    }

    /// Whether the note's overtones are stretched (or are modes): further than this many
    /// cents from the harmonic places for some overtone within [`RANGE_DB`] of the
    /// strongest, over the note's mean spectrum.
    pub fn inharmonic(&self, cents: f32) -> bool {
        let stretch = match self.tracking {
            Tracking::Modes(_) => return true,
            Tracking::Harmonic { stretch } => stretch,
        };
        let mut mean = vec![0.0_f32; self.overtones.count()];
        for frame in &self.overtones.amps {
            for (m, a) in mean.iter_mut().zip(frame) {
                *m += a;
            }
        }
        let strongest = mean.iter().copied().fold(0.0, f32::max);
        let floor = strongest * 10.0_f32.powf(-RANGE_DB / 20.0);
        mean.iter().enumerate().any(|(k, &a)| {
            let k = k + 1;
            a >= floor
                && pitch::cents(crate::spectrum::overtone_freq(k, 1.0, stretch), k as f32) > cents
        })
    }

    /// Measures `render`, a render of this note, the way this note was measured: at its
    /// pitch and stretch, or at its modes. The two then compare overtone by overtone.
    pub fn measure_render(&self, render: &[f32]) -> Note {
        match &self.tracking {
            Tracking::Harmonic { stretch } => {
                harmonic(render, self.sample_rate, self.nominal_f0, Some(*stretch))
            }
            Tracking::Modes(modes) => at_modes(render, self.sample_rate, modes.clone(), false),
        }
    }

    /// The body of the note: from the first to the last measured frame within
    /// [`SUSTAIN_DB`] of the peak.
    pub fn sustain(&self) -> Range<usize> {
        let floor = self.peak_db() - SUSTAIN_DB;
        let loud = || self.measured().filter(|&j| self.levels_db[j] >= floor);
        match (loud().next(), loud().next_back()) {
            (Some(first), Some(last)) => first..last + 1,
            _ => 0..0,
        }
    }

    /// The noise over the sustain from `from` Hz up ([`crate::noise::noise_from_hz`]): its
    /// mean density at each of [`Note::noise_freqs`], those under `from` held to next to
    /// nothing ([`from_hz`]), and how loud each frame's noise from `from` up is relative to
    /// that mean. A breath under a note's pitch then moves neither.
    pub fn noise_profile(&self, from: f32) -> NoiseProfile {
        let heard = |frame: &[f32]| -> f32 {
            (frame.iter().zip(&self.noise_freqs))
                .filter(|&(_, &f)| f >= from)
                .map(|(d, _)| d)
                .sum()
        };
        let mean = from_hz(&self.noise_freqs, &self.noise_mean(self.sustain()), from);
        let total = heard(&mean);
        let envelope = self
            .noise
            .iter()
            .map(|frame| {
                if total > 0.0 {
                    heard(frame) / total
                } else {
                    0.0
                }
            })
            .collect();
        NoiseProfile { mean, envelope }
    }

    /// The noise's mean density at each of [`Note::noise_freqs`] over `frames`, as far as
    /// the note goes.
    pub fn noise_mean(&self, frames: Range<usize>) -> Vec<f32> {
        let len = self.noise.len();
        let frames = &self.noise[frames.start.min(len)..frames.end.min(len)];
        let mut mean = vec![0.0; self.noise_freqs.len()];
        for frame in frames {
            for (m, d) in mean.iter_mut().zip(frame) {
                *m += d / frames.len() as f32;
            }
        }
        mean
    }
}

/// A note's noise: its spectrum over the sustain, and its level over time.
#[derive(Clone, Debug, PartialEq)]
pub struct NoiseProfile {
    /// Mean density at each of the note's noise frequencies over the sustain, power per
    /// Hz, next to nothing under where the noise counts from.
    pub mean: Vec<f32>,
    /// Each frame's noise power over the sustain's mean, from where the noise counts.
    pub envelope: Vec<f32>,
}

/// Samples between analysis frames at `sample_rate`.
pub fn hop(sample_rate: f32) -> usize {
    (HOP_SECONDS * sample_rate).round() as usize
}

/// RMS level in dBFS of each frame: the two hops around its centre.
pub fn levels_db(signal: &[f32], hop: usize) -> Vec<f32> {
    levels_db_over(signal, hop, hop)
}

/// RMS level in dBFS of each frame, `hop` samples apart: the `half` samples either side
/// of its centre.
fn levels_db_over(signal: &[f32], hop: usize, half: usize) -> Vec<f32> {
    (0..signal.len().div_ceil(hop))
        .map(|j| {
            let centre = j * hop;
            let span = &signal[centre.saturating_sub(half)..(centre + half).min(signal.len())];
            let power = span.iter().map(|v| v * v).sum::<f32>() / span.len().max(1) as f32;
            10.0 * power.max(1e-20).log10()
        })
        .collect()
}

/// Measures a note expected near `expected_f0` Hz: its pitch, the stretch of its
/// overtones ([`fit_stretch`], from its loudest frames), the overtones and the noise
/// between them.
pub fn analyse(signal: &[f32], sample_rate: f32, expected_f0: f32) -> Note {
    harmonic(signal, sample_rate, expected_f0, None)
}

/// [`analyse`] for a note whose overtones are played at their harmonic places, as
/// keyframes play them: they are measured there, with no stretch fitted.
pub fn analyse_harmonic(signal: &[f32], sample_rate: f32, expected_f0: f32) -> Note {
    harmonic(signal, sample_rate, expected_f0, Some(0.0))
}

/// [`analyse`], with the stretch given, or fitted if `None`.
fn harmonic(signal: &[f32], sample_rate: f32, expected_f0: f32, stretch: Option<f32>) -> Note {
    let hop = hop(sample_rate);
    let levels_db = levels_db(signal, hop);
    let track = |signal: &[f32]| {
        pitch::track(
            signal,
            sample_rate,
            hop,
            expected_f0 / PITCH_SPAN,
            expected_f0 * PITCH_SPAN,
        )
    };
    let mut rough = track(signal);
    let peak = levels_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let loud_frames = || (0..levels_db.len()).filter(|&j| levels_db[j] >= peak - NOMINAL_DB);
    let voiced = loud_frames().filter(|&j| rough[j].is_some()).count();
    // A stiff string's high overtones lie too far off its harmonics for YIN to find a
    // period while they are loud (a piano's bass, for its first second or more): YIN then
    // reads the frames without one through the note's lowest overtones, whose stretch is
    // slight, within MAX_JUMP_CENTS of its key, since once the fundamental has died away
    // they can read a fifth up (the Steinway's mf Bb0 at 43.5 Hz, not 29.1).
    if 2 * voiced < loud_frames().count() {
        let cutoff = (LOW_OVERTONES * expected_f0).min(0.45 * sample_rate);
        let low = track(&crate::audio::low_pass(signal, sample_rate, cutoff));
        for (f, low) in rough.iter_mut().zip(low) {
            if f.is_none() {
                *f = low.filter(|&l| pitch::cents(l, expected_f0).abs() <= MAX_JUMP_CENTS);
            }
        }
    }
    let loud = |f0: &[Option<f32>]| -> Vec<f32> {
        f0.iter()
            .zip(&levels_db)
            .filter(|&(_, &l)| l >= peak - NOMINAL_DB)
            .filter_map(|(f, _)| *f)
            .collect()
    };
    let nominal = median(loud(&rough)).unwrap_or(expected_f0);
    // A reading far from the note's pitch is the tracker caught by a squeak, the note
    // cracking to an overtone for a few frames: those frames count as unpitched, so
    // their overtones and noise are measured at the note's own pitch.
    let rough: Vec<Option<f32>> = rough
        .into_iter()
        .map(|f| f.filter(|&f| pitch::cents(f, nominal).abs() <= MAX_JUMP_CENTS))
        .collect();
    let top = TOP_HZ.min(0.45 * sample_rate);
    let count_at = |stretch: f32| {
        (1..)
            .take_while(|&k| crate::spectrum::overtone_freq(k, nominal, stretch) <= top)
            .count()
            .max(1)
    };
    let stretch = stretch.unwrap_or_else(|| {
        let mut loudest: Vec<usize> = (0..levels_db.len())
            .filter(|&j| rough[j].is_some())
            .collect();
        loudest.sort_by(|&a, &b| levels_db[b].total_cmp(&levels_db[a]));
        loudest.truncate(STRETCH_FRAMES);
        let centres: Vec<usize> = loudest.iter().map(|&j| j * hop).collect();
        if centres.is_empty() {
            0.0
        } else {
            fit_stretch(signal, sample_rate, &centres, nominal, count_at(0.0)).1
        }
    });
    let count = count_at(stretch);
    let overtones = track_overtones(signal, sample_rate, hop, &rough, nominal, count, stretch);
    let f0: Vec<Option<f32>> = rough
        .iter()
        .enumerate()
        .map(|(j, f)| f.and_then(|_| refine_f0(&overtones, j, stretch)))
        .collect();
    let nominal_f0 = median(loud(&f0)).unwrap_or(nominal);
    let noise = track_noise(signal, sample_rate, hop, &f0, nominal_f0, count, stretch);
    Note {
        sample_rate,
        hop,
        nominal_f0,
        levels_db,
        f0,
        tracking: Tracking::Harmonic { stretch },
        overtones,
        noise,
        noise_freqs: (0..count)
            .map(|g| gap_centre(g, nominal_f0, stretch))
            .collect(),
    }
}

/// Measures an unpitched note, such as a drum's, from its strike (the first sample within
/// [`STRIKE_DB`] of its loudest, less [`STRIKE_LEAD`]): its `count` strongest modes
/// (peaks in the spectrum [`MODE_AFTER_PEAK`] after its loudest frame, within
/// [`MODE_RANGE_DB`] of the strongest and at least a main lobe apart), tracked over
/// time while they stand clear of the noise, and its noise.
pub fn analyse_unpitched(signal: &[f32], sample_rate: f32, count: usize) -> Note {
    let signal = &signal[strike(signal, sample_rate)..];
    let hop = hop(sample_rate);
    let levels = levels_db(signal, hop);
    let loudest = (0..levels.len())
        .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
        .unwrap_or(0);
    let centre = loudest * hop + (MODE_AFTER_PEAK * sample_rate) as usize;
    let window = mode_window(sample_rate);
    let lobe = 4.0 * sample_rate / window.len() as f32;
    let mut spectra = Spectra::new(window, 4, sample_rate);
    let bin_hz = spectra.bin_hz();
    let power = spectra.frame(signal, centre).to_vec();
    let top = MODE_SPAN.1.min(0.45 * sample_rate);
    let mut peaks: Vec<(f32, f32)> = (1..power.len() - 1)
        .filter(|&i| power[i] > power[i - 1] && power[i] >= power[i + 1])
        .filter_map(|i| {
            let f = i as f32 * bin_hz;
            peak(&power, bin_hz, f - bin_hz, f + bin_hz)
        })
        .filter(|&(f, _)| (MODE_SPAN.0..=top).contains(&f))
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let strongest = peaks.first().map_or(0.0, |p| p.1);
    let floor = strongest * 10.0_f32.powf(-MODE_RANGE_DB / 10.0);
    let mut modes: Vec<f32> = Vec::new();
    for (f, p) in peaks {
        if modes.len() == count || p < floor {
            break;
        }
        if modes.iter().all(|&m| (m - f).abs() >= lobe) {
            modes.push(f);
        }
    }
    at_modes(signal, sample_rate, modes, true)
}

/// Where an unpitched note's strike starts: [`STRIKE_LEAD`] before the first sample within
/// [`STRIKE_DB`] of its loudest.
pub fn strike(signal: &[f32], sample_rate: f32) -> usize {
    let loudest = signal.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let floor = loudest * 10.0_f32.powf(-STRIKE_DB / 20.0);
    let first = signal.iter().position(|v| v.abs() >= floor).unwrap_or(0);
    first.saturating_sub((STRIKE_LEAD * sample_rate) as usize)
}

/// The window modes are found and tracked through: [`MODE_WINDOW`] of Blackman–Harris.
fn mode_window(sample_rate: f32) -> Vec<f32> {
    blackman_harris((MODE_WINDOW * sample_rate).round() as usize)
}

/// Measures an unpitched note at the given modes (in order of strength, strongest
/// first): its level over [`UNPITCHED_LEVEL_SECONDS`], each mode's amplitude per frame,
/// from the highest peak within half the way to its nearest neighbour, and the noise in
/// third-octave bands clear of them. With `clear_of_noise`, a mode's amplitude is 0 in
/// frames where its peak is less than [`MODE_CLEAR_DB`] over the noise of its band: the
/// highest of a few bins of noise alone is a few dB over their mean, so a cymbal's
/// weaker modes, sunk in its noise, would be read off the noise's random peaks.
fn at_modes(signal: &[f32], sample_rate: f32, modes: Vec<f32>, clear_of_noise: bool) -> Note {
    let hop = hop(sample_rate);
    let half = (0.5 * UNPITCHED_LEVEL_SECONDS * sample_rate).round() as usize;
    let levels_db = levels_db_over(signal, hop, half);
    let window = mode_window(sample_rate);
    let lobe = 4.0 * sample_rate / window.len() as f32;
    let mut spectra = Spectra::new(window, 4, sample_rate);
    let bin_hz = spectra.bin_hz();
    let reach: Vec<f32> = modes
        .iter()
        .map(|&m| {
            let nearest = modes
                .iter()
                .filter(|&&o| o != m)
                .map(|&o| (o - m).abs())
                .fold(f32::INFINITY, f32::min);
            (0.5 * nearest).min(lobe)
        })
        .collect();
    let top = MODE_SPAN.1.min(0.45 * sample_rate);
    let centres: Vec<f32> = (0..)
        .map(|i| NOISE_BANDS_FROM * 2.0_f32.powf(i as f32 / 3.0))
        .take_while(|&f| f <= top)
        .collect();
    let clear = NOISE_CLEAR_LOBES * lobe;
    let (mut amps, mut freqs, mut noise) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..levels_db.len() {
        let power = spectra.frame(signal, j * hop).to_vec();
        let power = power.as_slice();
        // Each band's mean power per bin, over the bins clear of the modes.
        let bands: Vec<Option<f32>> = centres
            .iter()
            .map(|&c| {
                let (lo, hi) = (c * 2.0_f32.powf(-1.0 / 6.0), c * 2.0_f32.powf(1.0 / 6.0));
                let bins: Vec<f32> = ((lo / bin_hz).ceil() as usize
                    ..=((hi / bin_hz) as usize).min(power.len() - 1))
                    .filter(|&i| {
                        let f = i as f32 * bin_hz;
                        modes.iter().all(|&m| (m - f).abs() > clear)
                    })
                    .map(|i| power[i])
                    .collect();
                (!bins.is_empty()).then(|| bins.iter().sum::<f32>() / bins.len() as f32)
            })
            .collect();
        let sunk = |f: f32, p: f32| -> bool {
            let band = centres.iter().position(|&c| {
                f < c * 2.0_f32.powf(1.0 / 6.0) && f >= c * 2.0_f32.powf(-1.0 / 6.0)
            });
            band.and_then(|b| bands[b])
                .is_some_and(|noise| p < noise * 10.0_f32.powf(MODE_CLEAR_DB / 10.0))
        };
        let (a, f): (Vec<f32>, Vec<f32>) = modes
            .iter()
            .zip(&reach)
            .map(|(&m, &r)| {
                let (f, p) = peak(power, bin_hz, m - r, m + r).unwrap_or((m, 0.0));
                if clear_of_noise && sunk(f, p) {
                    (0.0, f)
                } else {
                    (spectra.amplitude(p), f)
                }
            })
            .unzip();
        amps.push(a);
        freqs.push(f);
        noise.push(
            bands
                .iter()
                .map(|b| b.map_or(0.0, |p| spectra.density(p)))
                .collect(),
        );
    }
    Note {
        sample_rate,
        hop,
        nominal_f0: modes.first().copied().unwrap_or(0.0),
        f0: vec![None; levels_db.len()],
        levels_db,
        tracking: Tracking::Modes(modes),
        overtones: Overtones { amps, freqs },
        noise,
        noise_freqs: centres,
    }
}

/// The median of `values`, if there are any.
pub fn median(mut values: Vec<f32>) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        0.5 * (values[mid - 1] + values[mid])
    } else {
        values[mid]
    })
}

/// Where a cut note starts sounding, in samples from its start: [`ONSET_PRE_ROLL`] before
/// it last rises, ahead of its loudest sample, out of [`ONSET_QUIET_MS`] or more lying
/// [`ONSET_UNDER_PEAK_DB`] under that sample; 0 where it never lies so quiet so long, as a
/// slurred note, loud from its start, doesn't. [`split_notes`] starts each note
/// [`LEAD_IN`] ahead of where it crosses the room's noise, which kept 50–130 ms of near
/// silence ahead of the Iowa guitar's plucks: played, its notes spoke that much late
/// (#174). Measured in 1 ms blocks' loudest samples, so even a B0's zero crossings stay
/// within 21 dB of its peak.
pub fn onset(signal: &[f32], sample_rate: f32) -> usize {
    let block = ((sample_rate / 1000.0) as usize).max(1);
    let peaks: Vec<f32> = (signal.chunks(block))
        .map(|b| b.iter().fold(0.0_f32, |m, s| m.max(s.abs())))
        .collect();
    let Some((loudest, &peak)) = (peaks.iter().enumerate()).max_by(|a, b| a.1.total_cmp(b.1))
    else {
        return 0;
    };
    let quiet = peak * 10_f32.powf(-ONSET_UNDER_PEAK_DB / 20.0);
    let (mut run, mut rises) = (0, None);
    for (i, &p) in peaks[..loudest].iter().enumerate() {
        if p < quiet {
            run += 1;
            if run >= ONSET_QUIET_MS {
                rises = Some(i + 1);
            }
        } else {
            run = 0;
        }
    }
    rises.map_or(0, |b| {
        (b * block).saturating_sub((ONSET_PRE_ROLL * sample_rate) as usize)
    })
}

/// Cuts a recording of separate notes (a scale run, or one note with silence around
/// it) at the quiet gaps between them: one sample range per note, from a little before
/// it starts to a little after it fades.
pub fn split_notes(signal: &[f32], sample_rate: f32) -> Vec<Range<usize>> {
    let hop = hop(sample_rate);
    let levels = levels_db(signal, hop);
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let quantile = |v: &[f32]| v.get((FLOOR_QUANTILE * v.len() as f32) as usize).copied();
    let Some(floor) = quantile(&sorted) else {
        return Vec::new();
    };
    // A file edited to over a tenth digital silence (the Iowa violin's scale runs, VCSL's
    // hi-hats) puts the floor there, and the room's noise ahead of a note (−80 dBFS) counted
    // as the note: the violin's mf G3 started 1 s late. Its notes start where they rise
    // over the room's noise instead, and run on through the room after them to the silence,
    // as before: a note's background is the room in its last 0.3 s (`Note::floor_db`).
    let edited = floor <= DIGITAL_SILENCE_DB;
    let room = if edited {
        quantile(&sorted[sorted.partition_point(|&l| l <= DIGITAL_SILENCE_DB)..])
    } else {
        None
    };
    let threshold = room.unwrap_or(floor) + SPLIT_ABOVE_FLOOR_DB;
    let frames = |seconds: f32| (seconds * sample_rate / hop as f32).round() as usize;

    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut j = 0;
    while j < levels.len() {
        if levels[j] > threshold {
            let start = j;
            while j < levels.len() && levels[j] > threshold {
                j += 1;
            }
            match runs.last_mut() {
                Some(last) if start - last.end < frames(MIN_GAP) => last.end = j,
                _ => runs.push(start..j),
            }
        } else {
            j += 1;
        }
    }
    runs.retain(|r| r.len() >= frames(MIN_NOTE));

    let ends: Vec<(usize, usize)> = runs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            // Through the room, short of the next note's lead-in: run on over it, and a bow
            // set down before the Iowa violin's pp G5 took the note itself.
            let next = (runs.get(i + 1)).map_or(levels.len(), |n| {
                n.start.saturating_sub(frames(LEAD_IN)).max(r.end)
            });
            let through_room = if edited {
                (levels[r.end..next].iter())
                    .take_while(|&&l| l > DIGITAL_SILENCE_DB)
                    .count()
            } else {
                0
            };
            let end = ((r.end + through_room) * hop).min(signal.len());
            (r.start * hop, end)
        })
        .collect();
    ends.iter()
        .enumerate()
        .map(|(i, &(start, end))| {
            let earliest = if i == 0 { 0 } else { ends[i - 1].1 };
            let latest = ends.get(i + 1).map_or(signal.len(), |next| next.0);
            let lead = (LEAD_IN * sample_rate) as usize;
            let tail = (TAIL * sample_rate) as usize;
            start.saturating_sub(lead).max(earliest)..(end + tail).min(latest)
        })
        .collect()
}

/// The MIDI key nearest the pitch in the middle of a note, and that pitch in Hz; `None`
/// if too little of the middle has a pitch (a breath or a click).
pub fn detect_key(signal: &[f32], sample_rate: f32) -> Option<(u8, f32)> {
    detect_key_between(signal, sample_rate, 60.0, 2000.0)
}

/// [`detect_key`], searching pitches between `f_min` and `f_max` Hz.
pub fn detect_key_between(
    signal: &[f32],
    sample_rate: f32,
    f_min: f32,
    f_max: f32,
) -> Option<(u8, f32)> {
    let hop = hop(sample_rate);
    let middle = &signal[signal.len() * 3 / 10..signal.len() * 7 / 10];
    let frames = pitch::track(middle, sample_rate, hop, f_min, f_max);
    let voiced: Vec<f32> = frames.iter().flatten().copied().collect();
    if (voiced.len() as f32) < MIN_VOICED * frames.len() as f32 {
        return None;
    }
    let f0 = median(voiced)?;
    let key = key_of(f0).round();
    (0.0..=127.0).contains(&key).then_some((key as u8, f0))
}

/// The key a note named for one sounds at, searching pitches between `f_min` and `f_max`
/// Hz, and its pitch: the median over every frame of it with a pitch, if they add up to
/// [`NAMED_VOICED_SECONDS`]. Not only its middle, as [`detect_key_between`] takes for a
/// note cut from a run: a struck string's recording plays on long into the room, so its
/// middle may hold only the room, and a piano's bass is too inharmonic for a clear
/// period while it is loud (39 of the VCSL Steinway's 126 notes had no pitch in their
/// middle).
pub fn detect_named_key(
    signal: &[f32],
    sample_rate: f32,
    f_min: f32,
    f_max: f32,
) -> Option<(u8, f32)> {
    let hop = hop(sample_rate);
    // Searched down an octave lower, so YIN's window (its longest period) spans two of the
    // note's periods: over one, a top note's readings scatter by up to a semitone.
    let voiced: Vec<f32> = pitch::track(signal, sample_rate, hop, f_min / 2.0, f_max)
        .into_iter()
        .flatten()
        .filter(|f| (f_min..=f_max).contains(f))
        .collect();
    if ((voiced.len() * hop) as f32) < NAMED_VOICED_SECONDS * sample_rate {
        return None;
    }
    let f0 = median(voiced)?;
    let key = key_of(f0).round();
    (0.0..=127.0).contains(&key).then_some((key as u8, f0))
}

/// The MIDI key of `freq` Hz, as a fractional key.
fn key_of(freq: f32) -> f32 {
    69.0 + 12.0 * (freq / 440.0).log2()
}

/// The pitch track's key is median-filtered over this many frames before onsets are
/// looked for in it.
const ONSET_MEDIAN: usize = 7;
/// A slurred note: the pitch moves half a semitone from the note's (its median over the
/// frames since the note started, at most this many of them) and stays there. A note
/// played near the halfway point between two keys, as the Iowa violin's runs often are,
/// wavers across that point without moving so far from its own pitch.
const ONSET_CENTRE_FRAMES: usize = 50;
/// A level onset: the level rises at least this far, dB...
const ONSET_RISE_DB: f32 = 9.0;
/// ...within this many frames...
const ONSET_RISE_FRAMES: usize = 4;
/// ...to within this many dB of a level the note already reached: the note is bowed or
/// tongued again, rather than still swelling from its start.
const ONSET_AGAIN_DB: f32 = 6.0;
/// A part of a stretch whose loudest is this far under the stretch's loudest, dB, is no
/// note: a ringing note's tail, its pitch wandering in the room's noise.
const PART_UNDER_PIECE_DB: f32 = 20.0;

/// A note cut from a recording: where it lies, its key and its pitch.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// Its samples in the recording.
    pub range: Range<usize>,
    pub key: u8,
    /// Its pitch in the middle, Hz.
    pub f0: f32,
}

/// Cuts a recording of notes (a chromatic run, slurred or not, or one note) into single
/// notes by onset detection, keeping those whose key is in `keys`:
/// - at the quiet gaps between notes ([`split_notes`]);
/// - inside a stretch with no gap, where the pitch moves half a semitone from the note's
///   and stays there for at least [`MIN_NOTE`] (a slurred note), or where the level
///   rises [`ONSET_RISE_DB`] within [`ONSET_RISE_FRAMES`] frames back to a level the note
///   had (a note tongued or bowed again).
///
/// Each note's key is its detected pitch ([`detect_key_between`]), searched within two
/// semitones of `keys`. A piece without a clear pitch (a breath, a click) is left out, as
/// is a part [`PART_UNDER_PIECE_DB`] under the loudest of its stretch.
///
/// A run whose quiet gaps part exactly as many notes as `keys` holds (pieces with a pitch;
/// a bow set down or a breath is no note) is a chromatic run played one note per key:
/// each piece is the next key, from its first to its last part sounding within a
/// semitone of it, so a note the player pushed a quarter-tone sharp keeps its key and its
/// attack rather than being cut where its pitch wavers across the halfway point.
pub fn cut_notes(signal: &[f32], sample_rate: f32, keys: (u8, u8)) -> Vec<Cut> {
    let f_min = synth_core::engine::key_freq(keys.0) as f32 * 2.0_f32.powf(-2.0 / 12.0);
    let f_max = synth_core::engine::key_freq(keys.1) as f32 * 2.0_f32.powf(2.0 / 12.0);
    let pieces = split_notes(signal, sample_rate);
    let pitched: Vec<_> = pieces
        .iter()
        .filter(|r| detect_key_between(&signal[(*r).clone()], sample_rate, f_min, f_max).is_some())
        .cloned()
        .collect();
    if keys.0 <= keys.1 && pitched.len() == usize::from(keys.1 - keys.0) + 1 {
        let semitone = 2.0_f32.powf(1.0 / 12.0);
        return (keys.0..=keys.1)
            .zip(pitched)
            .filter_map(|(key, piece)| {
                let f = synth_core::engine::key_freq(key) as f32;
                let near = |r: &Range<usize>| {
                    detect_key_between(&signal[r.clone()], sample_rate, f / semitone, f * semitone)
                        .is_some()
                };
                let parts = segments(signal, sample_rate, piece, f_min, f_max);
                let first = parts.iter().position(near)?;
                let last = parts.iter().rposition(near)?;
                let range = parts[first].start..parts[last].end;
                let (_, f0) = detect_key_between(
                    &signal[range.clone()],
                    sample_rate,
                    f / semitone,
                    f * semitone,
                )?;
                Some(Cut { range, key, f0 })
            })
            .collect();
    }
    let loudest = |r: &Range<usize>| {
        let levels = levels_db(&signal[r.clone()], hop(sample_rate));
        levels.into_iter().fold(f32::NEG_INFINITY, f32::max)
    };
    let mut cuts = Vec::new();
    for piece in pieces {
        let peak = loudest(&piece);
        for range in segments(signal, sample_rate, piece, f_min, f_max) {
            if loudest(&range) < peak - PART_UNDER_PIECE_DB {
                continue;
            }
            let Some((key, f0)) =
                detect_key_between(&signal[range.clone()], sample_rate, f_min, f_max)
            else {
                continue;
            };
            if (keys.0..=keys.1).contains(&key) {
                cuts.push(Cut { range, key, f0 });
            }
        }
    }
    cuts
}

/// The parts of `piece` (a stretch between quiet gaps) that [`cut_notes`] cuts it into:
/// where the pitch, searched between `f_min` and `f_max` Hz, moves half a semitone from
/// the note's and stays there, or the level rises sharply back to where the note was.
fn segments(
    signal: &[f32],
    sample_rate: f32,
    piece: Range<usize>,
    f_min: f32,
    f_max: f32,
) -> Vec<Range<usize>> {
    let hop = hop(sample_rate);
    let min_note = (MIN_NOTE * sample_rate / hop as f32).round() as usize;
    let samples = &signal[piece.clone()];
    let levels = levels_db(samples, hop);
    let track = pitch::track(samples, sample_rate, hop, f_min, f_max);
    // Each frame's pitch as a fractional key, median-filtered, held through frames
    // without a pitch.
    let half = ONSET_MEDIAN / 2;
    let mut last = None;
    let frame_keys: Vec<Option<f32>> = (0..track.len())
        .map(|j| {
            let window = &track[j.saturating_sub(half)..(j + half + 1).min(track.len())];
            last = median(window.iter().flatten().map(|&f| key_of(f)).collect()).or(last);
            last
        })
        .collect();
    let keys_over = |r: Range<usize>| median(frame_keys[r].iter().flatten().copied().collect());
    let mut starts = vec![0];
    // Where the current note's pitch is measured from: its start, or where its pitch
    // settled after moving within its first `min_note` frames.
    let mut from = 0;
    let mut j = 1;
    while j < frame_keys.len() {
        let start = starts[starts.len() - 1];
        let since = j - start;
        let rise = j >= ONSET_RISE_FRAMES
            && levels[j] - levels[j - ONSET_RISE_FRAMES] >= ONSET_RISE_DB
            && levels[start..j - ONSET_RISE_FRAMES]
                .iter()
                .any(|&l| l >= levels[j] - ONSET_AGAIN_DB)
            && since >= min_note;
        let current = keys_over(from.max(j.saturating_sub(ONSET_CENTRE_FRAMES))..j);
        let ahead = keys_over(j..(j + min_note).min(frame_keys.len()));
        let moved = match (current, frame_keys[j], ahead) {
            (Some(c), Some(k), Some(a)) => (k - c).abs() >= 0.5 && (a - c).abs() >= 0.5,
            _ => false,
        };
        if moved && since >= min_note {
            starts.push(j);
            from = j;
            j += min_note;
        } else if rise {
            starts.push(j - ONSET_RISE_FRAMES);
            from = j;
            j += min_note;
        } else {
            if moved {
                from = j;
            }
            j += 1;
        }
    }
    starts.push(frame_keys.len());
    starts
        .windows(2)
        .map(|pair| piece.start + pair[0] * hop..(piece.start + pair[1] * hop).min(piece.end))
        .filter(|r| r.end > r.start)
        .collect()
}

/// A key's name, such as "A4" or "Bb4" (flats, as Iowa's file names use).
pub fn key_name(key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(key % 12)],
        i32::from(key / 12) - 1
    )
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const SR: f32 = 44_100.0;

    fn tone(freq: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                0.3 * (TAU * freq * t).sin() + 0.1 * (TAU * 2.0 * freq * t).sin()
            })
            .collect()
    }

    /// `lead` seconds of a quiet room (−80 dB under full scale, a seeded xorshift's noise),
    /// then `note`.
    fn after_room(lead: f32, note: &[f32]) -> Vec<f32> {
        let mut seed = 7_u32;
        let mut room: Vec<f32> = (0..(lead * SR) as usize)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                1e-4 * (seed as f32 / u32::MAX as f32 - 0.5)
            })
            .collect();
        room.extend_from_slice(note);
        room
    }

    #[test]
    fn a_cut_note_starts_just_before_it_rises_out_of_its_lead_in() {
        let ms = |samples: usize| 1000.0 * samples as f32 / SR;
        // A pluck at 220 Hz and one at B0, the electric bass's lowest, whose zero crossings
        // mustn't count as quiet, each after 80 ms of the room: they start 5 ms before it.
        let pluck = |freq: f32| -> Vec<f32> {
            (0..(1.0 * SR) as usize)
                .map(|i| {
                    let t = i as f32 / SR;
                    0.5 * (-3.0 * t).exp() * (TAU * freq * t).sin()
                })
                .collect()
        };
        for freq in [220.0, 30.87] {
            let start = onset(&after_room(0.08, &pluck(freq)), SR);
            assert!(
                (74.0..=76.0).contains(&ms(start)),
                "{freq} Hz: {} ms",
                ms(start)
            );
        }
        // A finger's squeak 40 ms ahead of the pluck, as the Iowa guitar's runs have, is no
        // onset: the note starts at its last rise.
        let mut squeaked = after_room(0.04, &tone(3_000.0, 0.005));
        squeaked.extend(after_room(0.04, &pluck(220.0)));
        assert!((79.0..=81.0).contains(&ms(onset(&squeaked, SR))));
        // Nor is a 4 ms dropout 20 ms into a note still rising to its peak.
        let rising: Vec<f32> = (0..(0.5 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                (0.1 + 2.0 * t).min(0.5) * (TAU * 220.0 * t).sin()
            })
            .collect();
        let mut dropped = after_room(0.08, &rising);
        let at = (0.1 * SR) as usize;
        dropped[at..at + (0.004 * SR) as usize].fill(0.0);
        assert!((74.0..=76.0).contains(&ms(onset(&dropped, SR))));
        // A slurred note, loud from its start, starts where it is.
        assert_eq!(onset(&tone(440.0, 0.5), SR), 0);
        // A bow's swell, 50 dB over 0.3 s after 50 ms of the room, keeps its rise from 30 dB
        // under its peak, at 0.12 s into the swell.
        let swell: Vec<f32> = (0..(0.6 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                let db = -50.0 * (1.0 - (t / 0.3).min(1.0));
                0.3 * 10_f32.powf(db / 20.0) * (TAU * 440.0 * t).sin()
            })
            .collect();
        let start = ms(onset(&after_room(0.05, &swell), SR));
        assert!(
            (160.0..=171.0).contains(&start),
            "the swell's start: {start} ms"
        );
    }

    #[test]
    fn a_run_of_notes_is_cut_at_the_gaps_and_each_named() {
        let quiet = vec![1e-4; (0.5 * SR) as usize];
        let mut run = quiet.clone();
        for f in [440.0, 466.16, 493.88] {
            run.extend(tone(f, 0.8));
            run.extend(&quiet);
        }
        let notes = split_notes(&run, SR);
        assert_eq!(notes.len(), 3, "{notes:?}");
        let keys: Vec<u8> = notes
            .iter()
            .map(|r| detect_key(&run[r.clone()], SR).unwrap().0)
            .collect();
        assert_eq!(keys, [69, 70, 71]);
        // Each range holds its whole note plus the lead-in.
        let note_len = (0.8 * SR) as usize;
        for r in &notes {
            assert!(r.len() >= note_len, "{r:?}");
        }
    }

    #[test]
    fn a_string_dying_into_the_room_is_measured_only_over_it() {
        // A3 plucked, falling 30 dB a second for 3 s into a room's hiss 45 dB under its
        // peak: frames count only 10 dB over the hiss.
        let mut seed = 1_u32;
        let pluck: Vec<f32> = crate::synthetic::plucked(220.0, 1e-4, 12, |_| 2.0, 3.0)
            .iter()
            .map(|s| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                s + 3e-3 * ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5)
            })
            .collect();
        let note = analyse(&pluck, SR, 220.0);
        let over = note.floor_db() - note.peak_db();
        // Measured: −35.3 dB.
        assert!((-38.0..-32.0).contains(&over), "{over} dB");
        // Cut 0.4 s in, before it falls 15 dB, it has no background of its own.
        let cut = analyse(&pluck[..(0.4 * SR) as usize], SR, 220.0);
        assert_eq!(cut.floor_db(), cut.peak_db() - RANGE_DB);
    }

    #[test]
    fn a_held_note_past_the_measures_that_stops_dead_has_no_background() {
        // A4 held 4 s, stopping in 0.1 s with nothing after it, as the Iowa trumpet's
        // notes do: its last 0.3 s is the note, not a room.
        let mut held = tone(440.0, 4.0);
        let fade = (0.1 * SR) as usize;
        let len = held.len();
        for (i, s) in held[len - fade..].iter_mut().enumerate() {
            *s *= 1.0 - i as f32 / fade as f32;
        }
        let note = analyse(&held, SR, 440.0);
        assert_eq!(note.floor_db(), note.peak_db() - RANGE_DB);
        assert!(!note.active().is_empty());
    }

    #[test]
    fn a_slurred_run_is_cut_where_the_pitch_moves() {
        // A4, Bb4, B4 and C5, 0.6 s each with no gap between them, then silence.
        let steps = [440.0, 466.16, 493.88, 523.25];
        let mut phase = 0.0_f32;
        let mut run: Vec<f32> = vec![1e-4; (0.3 * SR) as usize];
        for i in 0..(2.4 * SR) as usize {
            let f = steps[(i as f32 / SR / 0.6) as usize];
            phase = (phase + f / SR).fract();
            run.push(0.3 * (TAU * phase).sin() + 0.1 * (TAU * 2.0 * phase).sin());
        }
        run.extend(vec![1e-4; (0.3 * SR) as usize]);
        let cuts = cut_notes(&run, SR, (60, 84));
        let keys: Vec<u8> = cuts.iter().map(|c| c.key).collect();
        assert_eq!(keys, [69, 70, 71, 72], "{cuts:?}");
        // Each cut starts within 30 ms of its note.
        for (i, cut) in cuts.iter().enumerate().skip(1) {
            let truth = 0.3 + 0.6 * i as f32;
            let start = cut.range.start as f32 / SR;
            assert!((start - truth).abs() < 0.03, "note {i}: {start} s");
        }
        // Keys outside the range given are left out.
        assert_eq!(cut_notes(&run, SR, (60, 70)).len(), 2);
    }

    #[test]
    fn a_run_with_a_gap_after_each_note_gives_each_note_its_key_however_sharp() {
        // A4, Bb4 and B4 with quiet gaps, the Bb4 played 60 cents sharp: nearer B4.
        let quiet = vec![1e-4; (0.5 * SR) as usize];
        let mut run = quiet.clone();
        for f in [440.0, 466.16 * 2.0_f32.powf(0.6 / 12.0), 493.88] {
            run.extend(tone(f, 0.8));
            run.extend(&quiet);
        }
        let cuts = cut_notes(&run, SR, (69, 71));
        let keys: Vec<u8> = cuts.iter().map(|c| c.key).collect();
        assert_eq!(keys, [69, 70, 71], "{cuts:?}");
        assert!(
            (pitch::cents(cuts[1].f0, 466.16) - 60.0).abs() < 2.0,
            "{cuts:?}"
        );
        // Over a wider range than its notes, each is named by its pitch.
        let keys: Vec<u8> = cut_notes(&run, SR, (60, 84))
            .iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(keys, [69, 71, 71]);
    }

    #[test]
    fn a_ringing_notes_tail_wandering_in_pitch_takes_no_key() {
        // A4, its tail 28 dB down wandering to E4 with no gap, then B4: the Iowa guitar's
        // pp G string gave a 0.28 s E4 like this, which took the key from the D string's.
        let quiet = vec![1e-4; (0.5 * SR) as usize];
        let mut run = quiet.clone();
        run.extend(tone(440.0, 1.0));
        run.extend(tone(329.63, 0.4).iter().map(|s| 0.04 * s));
        run.extend(&quiet);
        run.extend(tone(493.88, 0.8));
        run.extend(&quiet);
        let keys: Vec<u8> = cut_notes(&run, SR, (60, 72))
            .iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(keys, [69, 71]);
    }

    #[test]
    fn a_noise_between_a_runs_notes_does_not_take_a_key() {
        // A4, a 0.3 s burst of noise (the bow set down, say), Bb4 and B4, in a run named
        // A4–C5: as many pieces as keys, but only three notes, each named by its pitch.
        let quiet = vec![1e-4; (0.5 * SR) as usize];
        let mut seed = 1_u32;
        let noise: Vec<f32> = (0..(0.3 * SR) as usize)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                0.3 * ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5)
            })
            .collect();
        let mut run = quiet.clone();
        for piece in [
            tone(440.0, 0.8),
            noise,
            tone(466.16, 0.8),
            tone(493.88, 0.8),
        ] {
            run.extend(piece);
            run.extend(&quiet);
        }
        assert_eq!(split_notes(&run, SR).len(), 4);
        let keys: Vec<u8> = cut_notes(&run, SR, (69, 72))
            .iter()
            .map(|c| c.key)
            .collect();
        assert_eq!(keys, [69, 70, 71]);
    }

    /// A note whose pitch (as a fractional key) and level (dB) follow `key` and `db` over
    /// `seconds`, with a quiet gap after it.
    fn bowed(seconds: f32, key: impl Fn(f32) -> f32, db: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut phase = 0.0_f32;
        let mut out: Vec<f32> = (0..(seconds * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                phase = (phase + 440.0 * 2.0_f32.powf((key(t) - 69.0) / 12.0) / SR).fract();
                let gain = 10.0_f32.powf(db(t) / 20.0);
                gain * (0.3 * (TAU * phase).sin() + 0.1 * (TAU * 2.0 * phase).sin())
            })
            .collect();
        out.extend(vec![1e-4; (0.5 * SR) as usize]);
        out
    }

    #[test]
    fn a_note_wavering_across_the_halfway_point_between_keys_is_one_note() {
        // A4 played half a semitone sharp, wavering 15 cents either side of the halfway
        // point, then B4: two notes, though the first crosses into Bb4 and back.
        let mut run = vec![1e-4; (0.5 * SR) as usize];
        run.extend(bowed(3.0, |t| 69.5 + 0.15 * (TAU * 0.7 * t).sin(), |_| 0.0));
        run.extend(bowed(1.0, |_| 71.0, |_| 0.0));
        let cuts = cut_notes(&run, SR, (60, 84));
        let lengths: Vec<f32> = cuts.iter().map(|c| c.range.len() as f32 / SR).collect();
        assert_eq!(lengths.len(), 2, "{cuts:?}");
        assert!(lengths[0] > 3.0, "{lengths:?}");
    }

    #[test]
    fn a_bow_stroke_is_cut_where_it_is_bowed_again_not_where_its_attack_swells() {
        // A4 starting softly, swelling 15 dB after 0.12 s, then bowed again at 1.5 s: a
        // 60 ms dip 15 dB down, with no quiet gap.
        let swell = |t: f32| -15.0 * (1.0 - ((t - 0.12) / 0.03).clamp(0.0, 1.0));
        let dip = |t: f32| if (1.5..1.56).contains(&t) { -15.0 } else { 0.0 };
        let mut run = vec![1e-4; (0.5 * SR) as usize];
        run.extend(bowed(3.0, |_| 69.0, |t| swell(t) + dip(t)));
        let cuts = cut_notes(&run, SR, (60, 84));
        let starts: Vec<f32> = cuts
            .iter()
            .map(|c| c.range.start as f32 / SR - 0.5)
            .collect();
        assert_eq!(starts.len(), 2, "{starts:?}");
        // The first starts with its soft attack (less the split's lead-in).
        assert!(starts[0] < 0.0, "{starts:?}");
        assert!((starts[1] - 1.5).abs() < 0.05, "{starts:?}");
    }

    #[test]
    fn a_squeak_is_measured_at_the_notes_own_pitch() {
        // A4 cracking to its 12th (1320 Hz) for 40 ms in the middle.
        let mut signal = tone(440.0, 1.0);
        let at = (0.5 * SR) as usize;
        let squeak: Vec<f32> = (0..(0.04 * SR) as usize)
            .map(|i| 0.3 * (TAU * 1320.0 * (at + i) as f32 / SR).sin())
            .collect();
        signal[at..at + squeak.len()].copy_from_slice(&squeak);
        let note = analyse(&signal, SR, 440.0);
        let frames = at / note.hop + 1..(at + squeak.len()) / note.hop;
        for j in frames.clone() {
            // No pitch read a fifth up, where the tracker finds the squeak's second period.
            assert!(
                note.f0[j].is_none_or(|f| pitch::cents(f, 440.0).abs() < 100.0),
                "frame {j}: {:?}",
                note.f0[j]
            );
        }
        // The squeak shows as the note's third overtone.
        let middle = &note.overtones.amps[(frames.start + frames.end) / 2];
        let strongest = (0..middle.len()).max_by(|&a, &b| middle[a].total_cmp(&middle[b]));
        assert_eq!(strongest, Some(2), "{middle:?}");
    }

    #[test]
    fn a_struck_note_dying_into_a_long_room_is_heard_at_its_named_key() {
        // A3 dying away 60 dB in a second, then 3 s of the room: the middle is all room.
        let mut seed = 1_u32;
        let mut room = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            1e-3 * ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5)
        };
        let mut signal = crate::synthetic::plucked(220.0, 4e-4, 12, |_| 1.0, 1.0);
        signal.extend((0..(3.0 * SR) as usize).map(|_| room()));
        let (lo, hi) = (220.0 / 1.12, 220.0 * 1.12);
        assert_eq!(detect_key_between(&signal, SR, lo, hi), None);
        assert_eq!(
            detect_named_key(&signal, SR, lo, hi).map(|(k, _)| k),
            Some(57)
        );
        // The room alone, or a click in it, is no note.
        let mut click: Vec<f32> = (0..(2.0 * SR) as usize).map(|_| room()).collect();
        click[(SR as usize)..(SR as usize) + 200].fill(0.5);
        assert_eq!(detect_named_key(&click, SR, lo, hi), None);
    }

    /// `partials` overtones of a note at `f0` stretched by `stretch`, overtone k at
    /// 0.2 / k, steady, `seconds` long.
    fn stretched(f0: f32, stretch: f32, partials: usize, seconds: f32) -> Vec<f32> {
        crate::synthetic::plucked(f0, stretch, partials, |_| 1e6, seconds)
    }

    #[test]
    fn a_stretched_strings_overtones_and_stretch_are_recovered() {
        let stretch = 4e-4;
        let note = analyse(&stretched(110.0, stretch, 24, 1.0), SR, 110.0);
        let Tracking::Harmonic { stretch: found } = note.tracking else {
            panic!("{:?}", note.tracking);
        };
        // Measured: 4.0009e-4 (0.02 % off) and 109.9998 Hz.
        assert!((found / stretch - 1.0).abs() < 0.01, "{found}");
        assert!(
            pitch::cents(note.nominal_f0, 110.0).abs() < 0.1,
            "{}",
            note.nominal_f0
        );
        let j = note.f0.len() / 2;
        let (mut worst_cents, mut worst_db) = (0.0_f32, 0.0_f32);
        for k in 1..=24 {
            let truth = crate::spectrum::overtone_freq(k, 110.0, stretch);
            let cents = pitch::cents(note.overtones.freqs[j][k - 1], truth);
            let db = 20.0 * (note.overtones.amps[j][k - 1] * k as f32 / 0.2).log10();
            worst_cents = worst_cents.max(cents.abs());
            worst_db = worst_db.max(db.abs());
        }
        // Measured: 0.88 cents (the 24th overtone) and 0.07 dB at worst.
        assert!(worst_cents < 1.0, "{worst_cents} cents");
        assert!(worst_db < 0.1, "{worst_db} dB");
        // The 24th overtone sits 180 cents above its harmonic place: tracked as if
        // harmonic, it would be lost.
        assert!(note.inharmonic(5.0));
        // A harmonic note has no stretch.
        let harmonic = analyse(&stretched(110.0, 0.0, 24, 1.0), SR, 110.0);
        assert_eq!(harmonic.tracking, Tracking::Harmonic { stretch: 0.0 });
        assert!(!harmonic.inharmonic(5.0));
    }

    #[test]
    fn a_stiff_bass_strings_pitch_is_read_through_its_lowest_overtones() {
        // C1 as a piano's bass string: 60 overtones, as loud as each other, stretched so
        // the 60th lies 6 semitones above its harmonic place.
        let (f0, stretch) = (32.7, 3e-4);
        let len = SR as usize;
        let signal: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                (1..=60)
                    .map(|k| {
                        let freq = crate::spectrum::overtone_freq(k, f0, stretch);
                        0.02 * (TAU * (freq * t).fract()).sin()
                    })
                    .sum()
            })
            .collect();
        let note = analyse(&signal, SR, f0);
        let voiced = note.f0.iter().filter(|f| f.is_some()).count();
        // Without the low-passed rerun YIN finds no period in any frame.
        assert!(2 * voiced > note.f0.len(), "{voiced} of {}", note.f0.len());
        assert!(
            pitch::cents(note.nominal_f0, f0).abs() < 1.0,
            "{}",
            note.nominal_f0
        );
    }

    #[test]
    fn noise_between_the_overtones_is_recovered_in_three_bands() {
        use synth_core::instrument::{FilterMode, NoiseFilter};

        use crate::noise::{Band, OCTAVES, fit_bands, octave_bands};

        let bands = [
            (FilterMode::LowPass, 600.0, 0.71, 0.02),
            (FilterMode::BandPass, 3000.0, 2.0, 0.01),
            (FilterMode::HighPass, 9000.0, 0.71, 0.004),
        ]
        .map(|(mode, cutoff_hz, q, gain)| Band {
            filter: NoiseFilter { mode, cutoff_hz, q },
            gain,
        });
        let len = (1.5 * SR) as usize;
        let noise = crate::resynth::noise(&bands, &vec![1.0; len / 441 + 1], 441, SR, len, 9);
        // The tone swells in and out over 0.1 s, as a played note does: one starting at full
        // level would splash across the spectrum where the frames cut it off.
        let signal: Vec<f32> = tone(220.0, 1.5)
            .iter()
            .zip(&noise)
            .enumerate()
            .map(|(i, (t, n))| {
                let s = i as f32 / SR;
                t * (s / 0.1).min((1.5 - s) / 0.1).min(1.0) + n
            })
            .collect();
        let note = analyse(&signal, SR, 220.0);
        let profile = note.noise_profile(0.0);
        let fit = fit_bands(
            &note.noise_freqs,
            &profile.mean,
            SR,
            3,
            &[
                FilterMode::LowPass,
                FilterMode::BandPass,
                FilterMode::HighPass,
            ],
        );
        // By octave, as the noise measure compares them: the truth, the measurement, and
        // the bands fitted to it.
        let truth: Vec<f32> = note
            .noise_freqs
            .iter()
            .map(|&f| bands.iter().map(|b| b.density(f, SR)).sum())
            .collect();
        let fitted: Vec<f32> = note
            .noise_freqs
            .iter()
            .map(|&f| fit.bands.iter().map(|b| b.density(f, SR)).sum())
            .collect();
        let by_octave = |d: &[f32]| octave_bands(d, &note.noise_freqs);
        let (truth, measured, fitted) = (
            by_octave(&truth),
            by_octave(&profile.mean),
            by_octave(&fitted),
        );
        let db = |a: f32, b: f32| (10.0 * (a / b).log10()).abs();
        let (mut measured_errors, mut fitted_errors) = (Vec::new(), Vec::new());
        for b in 0..OCTAVES.len() {
            if let (Some(t), Some(m), Some(f)) = (truth[b], measured[b], fitted[b]) {
                measured_errors.push(db(m, t));
                fitted_errors.push(db(f, t));
            }
        }
        let worst = |e: &[f32]| e.iter().copied().fold(0.0_f32, f32::max);
        let mean = |e: &[f32]| e.iter().sum::<f32>() / e.len() as f32;
        // The noise between the overtones, by octave: measured 0.15 dB from the truth on
        // average, 0.3 dB at worst; the three bands fitted to it 0.7 dB, 1.8 dB at worst.
        assert!(worst(&measured_errors) < 0.5, "{measured_errors:?}");
        assert!(mean(&fitted_errors) < 1.0, "{fitted_errors:?}");
        assert!(worst(&fitted_errors) < 2.0, "{fitted_errors:?}");
    }

    #[test]
    fn a_click_is_not_a_note() {
        let mut signal = vec![1e-4; SR as usize];
        signal.extend(std::iter::repeat_n(0.5, 50));
        signal.extend(vec![1e-4; SR as usize]);
        assert!(split_notes(&signal, SR).is_empty());
    }

    #[test]
    fn digital_silence_is_no_floor_so_notes_start_over_the_room_and_run_on_through_it() {
        // An edited run, as the Iowa violin's are: zeros, the room's noise at −80 dBFS, two
        // notes with the room between them, the room again and zeros, over a tenth of it
        // digital silence.
        let mut seed = 1_u32;
        let mut room = |seconds: f32| -> Vec<f32> {
            (0..(seconds * SR) as usize)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    // Uniform within ±1.73e-4: −80 dBFS RMS.
                    (seed as f32 / u32::MAX as f32 * 2.0 - 1.0) * 1.73e-4
                })
                .collect()
        };
        let mut run = vec![0.0; SR as usize];
        let mut onsets = Vec::new();
        for f in [440.0, 493.88] {
            run.extend(room(1.0));
            onsets.push(run.len());
            run.extend(tone(f, 0.8).iter().map(|s| 0.1 * s));
        }
        run.extend(room(1.0));
        run.extend(vec![0.0; (SR / 2.0) as usize]);
        let notes = split_notes(&run, SR);
        assert_eq!(notes.len(), 2, "{notes:?}");
        // Each starts a lead-in (and a frame) before its note, not where the room does,
        // the first 1 s earlier, nor where the first note's run through the room ends...
        for (note, &onset) in notes.iter().zip(&onsets) {
            let early = (onset as f32 - note.start as f32) / SR;
            assert!(
                (0.0..=LEAD_IN + 0.02).contains(&early),
                "{early} s, {notes:?}"
            );
        }
        // ...and the last runs on through the room after it to the silence, the room its
        // background is measured over.
        let silence = run.len() - (SR / 2.0) as usize;
        assert!(notes[1].end >= silence, "{notes:?}, silence from {silence}");
    }

    #[test]
    fn a_note_is_measured_at_its_own_pitch() {
        let note = analyse(&tone(445.45, 1.0), SR, 440.0);
        assert!(
            (note.nominal_f0 - 445.45).abs() < 0.01,
            "{}",
            note.nominal_f0
        );
        assert_eq!(note.overtones.count(), 44);
        let j = note.f0.len() / 2;
        let a = &note.overtones.amps[j];
        assert!(
            (a[0] - 0.3).abs() < 0.003 && (a[1] - 0.1).abs() < 0.001,
            "{a:?}"
        );
    }

    #[test]
    fn a_high_notes_pitch_is_read_steadily_through_its_noise() {
        // A steady E7 with bow noise around its fundamental reads as steady as it is played.
        let note = crate::synthetic::Sustained {
            f0: 2637.0,
            harmonics: 7,
            vibrato_cents: 0.0,
            drift_cents: 0.0,
            bands: vec![crate::noise::Band {
                gain: 0.05,
                ..crate::synthetic::Sustained::flute().bands[0]
            }],
            ..crate::synthetic::Sustained::flute()
        };
        let note = analyse_harmonic(&note.signal(), SR, 2637.0);
        let cents: Vec<f32> = note.f0[note.sustain()]
            .iter()
            .flatten()
            .map(|&f| pitch::cents(f, 2637.0).abs())
            .collect();
        let scatter = cents.iter().sum::<f32>() / cents.len() as f32;
        assert!(scatter < 1.0, "{scatter} cents");
    }

    #[test]
    fn the_sustain_is_the_loud_middle_of_a_note() {
        // 0.2 s of silence, a 1 s tone, 0.2 s of silence.
        let mut signal = vec![0.0; (0.2 * SR) as usize];
        signal.extend(tone(440.0, 1.0));
        signal.extend(vec![0.0; (0.2 * SR) as usize]);
        let note = analyse(&signal, SR, 440.0);
        let sustain = note.sustain();
        assert!((19..=21).contains(&sustain.start), "{sustain:?}");
        assert!((119..=121).contains(&sustain.end), "{sustain:?}");
        assert!(note.active().iter().all(|j| sustain.contains(j)));
    }

    #[test]
    fn keys_are_named_with_flats() {
        assert_eq!(key_name(69), "A4");
        assert_eq!(key_name(70), "Bb4");
        assert_eq!(key_name(59), "B3");
    }
}
