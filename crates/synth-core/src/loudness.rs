//! Loudness as ITU-R BS.1770-4 measures it, in LUFS (loudness units relative to full
//! scale): each side K-weighted (a high shelf, then a high-pass, much as the ear hears),
//! its mean square taken over 400 ms blocks every 100 ms, and the blocks gated.
//!
//! [`Meter`] does the real-time part, safe on the audio thread: it sums the K-weighted
//! energy of each 100 ms step. [`integrated`] and [`short_term`] gate and average those
//! steps, off it. [`Tracker`] follows the steps the engine sends while the song plays
//! ([`Metered`]), for the Master strip and the lessons.

use std::collections::VecDeque;
use std::f64::consts::PI;

/// Blocks quieter than this are left out of the integrated loudness, LUFS.
const ABSOLUTE_GATE: f64 = -70.0;
/// Then so are blocks this far under the loudness of the rest, LU.
const RELATIVE_GATE: f64 = -10.0;
/// 100 ms steps in a 400 ms block, which starts every step (75 % overlap).
const BLOCK_STEPS: usize = 4;
/// 100 ms steps in the 3 s the short-term loudness covers.
pub const SHORT_TERM_STEPS: usize = 30;

/// One stage of the K-weighting: a biquad, its coefficients normalised so a₀ is 1.
#[derive(Clone, Copy, Debug)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

impl Biquad {
    /// Filters `x` through the stage, its state `z` (transposed direct form II).
    fn run(&self, z: &mut [f64; 2], x: f64) -> f64 {
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The K-weighting's two stages at `sample_rate`: the analog filters BS.1770 gives at
/// 48 kHz, bilinear-transformed for the rate, as libebur128 does.
fn k_weighting(sample_rate: f64) -> [Biquad; 2] {
    let (f0, gain_db, q) = (
        1_681.974_450_955_533,
        3.999_843_853_973_347,
        0.707_175_236_955_419_6,
    );
    let k = (PI * f0 / sample_rate).tan();
    let vh = 10_f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    };
    let (f0, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let k = (PI * f0 / sample_rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    };
    [shelf, high_pass]
}

/// Sums a stereo signal's K-weighted energy over 100 ms steps. Real-time safe.
#[derive(Clone, Debug)]
pub struct Meter {
    stages: [Biquad; 2],
    /// Each side's state in each stage.
    z: [[[f64; 2]; 2]; 2],
    /// Samples in a step.
    step: u32,
    /// The step under way: its energy so far, and its samples.
    sum: f64,
    count: u32,
}

impl Meter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            stages: k_weighting(f64::from(sample_rate)),
            z: [[[0.0; 2]; 2]; 2],
            step: (sample_rate / 10.0).round().max(1.0) as u32,
            sum: 0.0,
            count: 0,
        }
    }

    /// Takes one frame. Once it ends a step, returns the step's mean square, both sides'
    /// summed: the "energy" [`integrated`] and [`short_term`] gate and average.
    pub fn push(&mut self, frame: [f32; 2]) -> Option<f64> {
        for (x, z) in frame.into_iter().zip(&mut self.z) {
            let y = (self.stages.iter().zip(z)).fold(f64::from(x), |y, (s, z)| s.run(z, y));
            self.sum += y * y;
        }
        self.count += 1;
        if self.count < self.step {
            return None;
        }
        let energy = self.sum / f64::from(self.step);
        (self.sum, self.count) = (0.0, 0);
        Some(energy)
    }

    /// Forgets the signal and the step under way.
    pub fn restart(&mut self) {
        self.z = [[[0.0; 2]; 2]; 2];
        self.cut();
    }

    /// Drops the step under way, so the next starts here; the filters run on.
    pub fn cut(&mut self) {
        (self.sum, self.count) = (0.0, 0);
    }
}

/// The loudness of an energy (a mean square, both sides summed), in LUFS.
fn lufs(energy: f64) -> f64 {
    -0.691 + 10.0 * energy.log10()
}

/// The mean of `energies`, or 0 for none.
fn mean(energies: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = energies.fold((0.0, 0_u32), |(s, n), e| (s + e, n + 1));
    if n == 0 { 0.0 } else { sum / f64::from(n) }
}

/// The integrated loudness of the 100 ms steps' `energies` ([`Meter::push`]), in LUFS:
/// the 400 ms blocks over −70 LUFS, then of those the ones less than 10 LU under their
/// loudness, averaged. −∞ when no block passes.
pub fn integrated(energies: &[f64]) -> f64 {
    let blocks: Vec<f64> = (energies.windows(BLOCK_STEPS))
        .map(|w| w.iter().sum::<f64>() / BLOCK_STEPS as f64)
        .filter(|&e| lufs(e) > ABSOLUTE_GATE)
        .collect();
    let relative = lufs(mean(blocks.iter().copied())) + RELATIVE_GATE;
    lufs(mean(blocks.into_iter().filter(|&e| lufs(e) > relative)))
}

/// The short-term loudness at the end of the steps' `energies`: their last 3 s's, or
/// all of them if they cover less, in LUFS; −∞ for silence.
pub fn short_term(energies: impl DoubleEndedIterator<Item = f64>) -> f64 {
    lufs(mean(energies.rev().take(SHORT_TERM_STEPS)))
}

/// The integrated loudness of `frames` at `sample_rate`, in LUFS.
pub fn of(frames: &[[f32; 2]], sample_rate: f32) -> f64 {
    let mut meter = Meter::new(sample_rate);
    let energies: Vec<f64> = frames.iter().filter_map(|&f| meter.push(f)).collect();
    integrated(&energies)
}

/// What the engine sends of the master's loudness while the song plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metered {
    /// A 100 ms step of the output: its energy ([`Meter::push`]), and the limiter's
    /// deepest gain reduction in it, dB.
    Step { energy: f64, limiter_db: f32 },
    /// A full play begins: the song from its start, or the loop from its start.
    Start,
    /// The song's end, or the loop's end, is reached: with the limiter's deepest gain
    /// reduction since the last step, dB, and the song's revision if the whole play was
    /// of it ([`crate::engine::Command::Revision`]).
    End {
        limiter_db: f32,
        revision: Option<u64>,
    },
    /// Playing stopped or jumped, or steps were lost: the play under way isn't full.
    Broken,
    /// Another song: what came before was the old one's ([`Tracker::forget`]).
    Reset,
}

/// A full play's measure: the song from its start to its end, or one whole pass of the
/// loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FullPlay {
    /// Its integrated loudness, LUFS.
    pub lufs: f64,
    /// The limiter's largest gain reduction during it, dB.
    pub limiter_db: f32,
}

/// The UI's side of the meter: it gathers what the engine sends ([`Metered`]).
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    /// The last 3 s of steps' energies.
    recent: VecDeque<f64>,
    /// The energies of the full play under way, if one is.
    play: Option<Vec<f64>>,
    /// The limiter's largest gain reduction since the play under way began, dB.
    largest: f32,
    last: Option<FullPlay>,
    /// The song's revision the last full play was all of, if it was.
    last_revision: Option<u64>,
    /// Forgotten for another song, until [`Metered::Reset`] comes: what comes before it
    /// is the old song's, and is ignored.
    forgotten: bool,
}

impl Tracker {
    pub fn take(&mut self, metered: Metered) {
        if self.forgotten && metered != Metered::Reset {
            return;
        }
        match metered {
            Metered::Step { energy, limiter_db } => {
                if self.recent.len() == SHORT_TERM_STEPS {
                    self.recent.pop_front();
                }
                self.recent.push_back(energy);
                if let Some(play) = &mut self.play {
                    play.push(energy);
                }
                self.largest = self.largest.max(limiter_db);
            }
            Metered::Start => {
                self.play = Some(Vec::new());
                self.largest = 0.0;
            }
            Metered::End {
                limiter_db,
                revision,
            } => {
                self.largest = self.largest.max(limiter_db);
                if let Some(play) = self.play.take() {
                    self.last = Some(FullPlay {
                        lufs: integrated(&play),
                        limiter_db: self.largest,
                    });
                    self.last_revision = revision;
                }
            }
            Metered::Broken => {
                self.play = None;
                self.largest = 0.0;
            }
            Metered::Reset => *self = Self::default(),
        }
    }

    /// Forgets everything, for another song, and ignores what the engine sends until its
    /// [`Metered::Reset`] ([`crate::engine::Command::ResetLoudness`]): the old song's
    /// steps and plays it may still send before it.
    pub fn forget(&mut self) {
        *self = Self {
            forgotten: true,
            ..Self::default()
        };
    }

    /// The last full play's measure, if it was all of the song's revision `revision`.
    pub fn last_of(&self, revision: u64) -> Option<FullPlay> {
        self.last.filter(|_| self.last_revision == Some(revision))
    }

    /// Forgets the last 3 s, once the song has stopped, so the next play's short-term
    /// loudness starts afresh.
    pub fn stopped(&mut self) {
        self.recent.clear();
    }

    /// The short-term loudness of the last 3 s played, LUFS.
    pub fn short_term(&self) -> f64 {
        short_term(self.recent.iter().copied())
    }

    /// The limiter's largest gain reduction since the play under way began, dB.
    pub fn largest(&self) -> f32 {
        self.largest
    }

    /// The last full play's measure, if there was one.
    pub fn last(&self) -> Option<FullPlay> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stereo 1 kHz sine at `sample_rate`, in both sides, through `parts`: each a level
    /// in dBFS (its peak) and a length in seconds.
    fn sine(sample_rate: f32, parts: &[(f32, f32)]) -> Vec<[f32; 2]> {
        let mut n = 0_u64;
        let mut frames = Vec::new();
        for &(db, seconds) in parts {
            let amplitude = 10_f64.powf(f64::from(db) / 20.0);
            for _ in 0..(seconds * sample_rate).round() as u64 {
                let phase = 2.0 * PI * 1000.0 * n as f64 / f64::from(sample_rate);
                let x = (amplitude * phase.sin()) as f32;
                frames.push([x, x]);
                n += 1;
            }
        }
        frames
    }

    const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

    /// EBU Tech 3341's stereo test signals for the integrated loudness, cases 1 to 5, read
    /// within 0.1 LU at each rate: a steady sine, and the sequences that need the
    /// absolute and relative gates to read −23.
    #[test]
    fn ebu_tech_3341_integrated_cases_read_within_a_tenth_of_a_lu() {
        let cases: [(&[(f32, f32)], f64); 5] = [
            (&[(-23.0, 20.0)], -23.0),
            (&[(-33.0, 20.0)], -33.0),
            (&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], -23.0),
            (
                &[
                    (-72.0, 10.0),
                    (-36.0, 10.0),
                    (-23.0, 20.0),
                    (-36.0, 10.0),
                    (-72.0, 10.0),
                ],
                -23.0,
            ),
            (&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], -23.0),
        ];
        for rate in RATES {
            for (case, (parts, want)) in cases.iter().enumerate() {
                let read = of(&sine(rate, parts), rate);
                assert!(
                    (read - want).abs() < 0.1,
                    "case {} at {rate} Hz: {read:.2} LUFS",
                    case + 1
                );
            }
        }
    }

    /// EBU Tech 3341's case 9: 20 periods of 1.34 s at −20 dBFS and 1.66 s at −30 dBFS
    /// read a short-term loudness of −23 within 0.1 LU at every step from 3 s on.
    #[test]
    fn ebu_tech_3341_short_term_case_reads_within_a_tenth_of_a_lu() {
        for rate in RATES {
            let frames = sine(rate, &[(-20.0, 1.34), (-30.0, 1.66)].repeat(20));
            let mut meter = Meter::new(rate);
            let energies: Vec<f64> = frames.iter().filter_map(|&f| meter.push(f)).collect();
            for end in SHORT_TERM_STEPS..=energies.len() {
                let read = short_term(energies[..end].iter().copied());
                assert!((read + 23.0).abs() < 0.1, "{read:.2} LUFS at {rate} Hz");
            }
        }
    }

    /// At 48 kHz the K-weighting is the standard's own filters.
    #[test]
    fn at_48_khz_the_k_weighting_is_bs_1770s() {
        let [shelf, high_pass] = k_weighting(48_000.0);
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(close(
            &shelf.b,
            &[
                1.535_124_859_586_97,
                -2.691_696_189_406_38,
                1.198_392_810_852_85
            ]
        ));
        assert!(close(
            &shelf.a,
            &[-1.690_659_293_182_41, 0.732_480_774_215_85]
        ));
        assert!(close(
            &high_pass.a,
            &[-1.990_047_454_833_98, 0.990_072_250_366_21]
        ));
    }

    /// A full play's loudness and largest reduction come at its end, the reduction after
    /// its last step included; a play broken off gives none, and a play begun after its
    /// start doesn't count. Forgotten, the last full play is gone, and what of the old
    /// play is still to come ends none.
    #[test]
    fn the_tracker_measures_only_full_plays() {
        let step = |db: f64, limiter_db: f32| Metered::Step {
            energy: 10_f64.powf((db + 0.691) / 10.0),
            limiter_db,
        };
        let end = |limiter_db: f32| Metered::End {
            limiter_db,
            revision: Some(1),
        };
        let mut t = Tracker::default();
        // Begun after the start: its end doesn't count.
        t.take(Metered::Broken);
        (0..10).for_each(|_| t.take(step(-10.0, 5.0)));
        t.take(end(0.0));
        assert_eq!(t.last(), None);
        t.stopped();
        t.take(Metered::Start);
        (0..10).for_each(|_| t.take(step(-20.0, 1.5)));
        t.take(step(-20.0, 2.0));
        assert!((t.short_term() + 20.0).abs() < 1e-9);
        t.take(end(3.0));
        let last = t.last().unwrap();
        assert!((last.lufs + 20.0).abs() < 1e-9, "{last:?}");
        assert_eq!(last.limiter_db, 3.0);
        // It was all of revision 1, and counts for it alone.
        assert_eq!((t.last_of(1), t.last_of(2)), (Some(last), None));
        // Broken off: the last full play stays.
        t.take(Metered::Start);
        t.take(step(-5.0, 9.0));
        t.take(Metered::Broken);
        t.take(end(0.0));
        assert_eq!(t.last(), Some(last));
        // A play the revision changed during is shown, but is of no revision.
        t.take(Metered::Start);
        (0..10).for_each(|_| t.take(step(-20.0, 1.0)));
        t.take(Metered::End {
            limiter_db: 0.0,
            revision: None,
        });
        assert!(t.last().is_some());
        assert_eq!(t.last_of(1), None);
        // Another song: until the engine's reset, what comes is the old song's, a whole
        // pass of its loop included.
        t.take(Metered::Start);
        t.take(step(-5.0, 9.0));
        t.forget();
        assert_eq!((t.last(), t.largest()), (None, 0.0));
        assert!(t.short_term().is_infinite(), "{}", t.short_term());
        t.take(end(0.0));
        t.take(Metered::Start);
        (0..10).for_each(|_| t.take(step(-8.0, 4.0)));
        t.take(end(4.0));
        assert_eq!(t.last(), None);
        assert!(t.short_term().is_infinite());
        // After it, the new song's plays count.
        t.take(Metered::Reset);
        t.take(Metered::Start);
        (0..10).for_each(|_| t.take(step(-14.0, 0.5)));
        t.take(end(0.0));
        let new = t.last().unwrap();
        assert!((new.lufs + 14.0).abs() < 1e-9, "{new:?}");
        assert_eq!(new.limiter_db, 0.5);
        assert_eq!(t.last_of(1), Some(new));
    }
}
