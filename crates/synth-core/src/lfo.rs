//! LFOs (v0.5 design §3, D39): up to two per instrument, each moving its voices' pitch,
//! volume, tone filter or pan. The voice works them out once a block, at its start and
//! end, and ramps between the two across the block, as it does its envelopes.

use std::f64::consts::TAU;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::noise::Xorshift32;

/// Most LFOs an instrument has.
pub const MAX_LFOS: usize = 2;
/// Range of a rate in Hz.
pub const LFO_HZ_RANGE: RangeInclusive<f32> = 0.05..=30.0;
/// Range of a rate as a note value, a fraction of a whole note: a 64th to a whole note,
/// as the delay's.
pub const LFO_NOTE_RANGE: RangeInclusive<f32> = 0.015_625..=1.0;
/// Range of the fade-in, in seconds.
pub const LFO_FADE_RANGE: RangeInclusive<f32> = 0.0..=4.0;

/// The cycle an LFO repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LfoShape {
    Sine,
    Triangle,
    Square,
    /// Rising.
    Saw,
    /// A new random value each cycle, held through it (sample and hold).
    Random,
}

/// How fast an LFO cycles.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LfoRate {
    /// Cycles a second.
    Hz(f32),
    /// One cycle each note value at the song's tempo, as a fraction of a whole note: 0.25
    /// is a quarter note.
    Note(f32),
}

/// What an LFO moves, and the unit of its depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LfoTarget {
    /// Cents either way.
    Pitch,
    /// dB down from the note's level at most: it dips, never boosts.
    Volume,
    /// The tone filter's cutoff, octaves either way.
    Filter,
    /// The voice's place, either way: 1 moves a centred voice hard left and right.
    Pan,
}

/// Where an LFO's cycle starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LfoSync {
    /// Each note starts its own, at the start of a cycle.
    Note,
    /// Every note follows the song's position: the beat for a note value, the seconds for
    /// Hz. While the song is stopped, the engine's own clock.
    Beat,
}

/// One LFO's settings.
///
/// Invariants: the rate in [`LFO_HZ_RANGE`] or [`LFO_NOTE_RANGE`], the depth in its
/// target's [`LfoTarget::depth_range`] and the fade-in in [`LFO_FADE_RANGE`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lfo {
    pub shape: LfoShape,
    pub rate: LfoRate,
    /// How far it moves its target, in the target's unit.
    pub depth: f32,
    /// How long it takes from each note's start to reach its depth, in seconds.
    pub fade_in: f32,
    pub target: LfoTarget,
    pub sync: LfoSync,
}

impl Default for Lfo {
    /// A vibrato: a sine at 5 Hz, 20 cents either way, each note starting its own.
    fn default() -> Self {
        Self {
            shape: LfoShape::Sine,
            rate: LfoRate::Hz(5.0),
            depth: LfoTarget::Pitch.default_depth(),
            fade_in: 0.0,
            target: LfoTarget::Pitch,
            sync: LfoSync::Note,
        }
    }
}

impl LfoTarget {
    /// The depths it takes, in its unit.
    pub fn depth_range(self) -> RangeInclusive<f32> {
        match self {
            Self::Pitch => 0.0..=1200.0,
            Self::Volume => 0.0..=24.0,
            Self::Filter => 0.0..=4.0,
            Self::Pan => 0.0..=1.0,
        }
    }

    /// The depth an LFO takes when it is set to move this.
    pub fn default_depth(self) -> f32 {
        match self {
            Self::Pitch => 20.0,
            Self::Volume => 6.0,
            Self::Filter => 1.0,
            Self::Pan => 0.5,
        }
    }
}

impl Lfo {
    pub(crate) fn in_range(&self) -> bool {
        let rate = match self.rate {
            LfoRate::Hz(hz) => LFO_HZ_RANGE.contains(&hz),
            LfoRate::Note(value) => LFO_NOTE_RANGE.contains(&value),
        };
        rate && self.target.depth_range().contains(&self.depth)
            && LFO_FADE_RANGE.contains(&self.fade_in)
    }

    /// Cycles a second at `bpm` quarter notes a minute.
    fn hz(&self, bpm: f64) -> f64 {
        self.rate.hz(bpm)
    }
}

impl LfoRate {
    /// Cycles a second at `bpm` quarter notes a minute.
    pub(crate) fn hz(self, bpm: f64) -> f64 {
        match self {
            LfoRate::Hz(hz) => f64::from(hz),
            LfoRate::Note(value) => bpm / (60.0 * 4.0 * f64::from(value)),
        }
    }

    /// Cycles a quarter note, for a note value: the song's position's own unit.
    pub(crate) fn per_quarter(self) -> Option<f64> {
        match self {
            LfoRate::Hz(_) => None,
            LfoRate::Note(value) => Some(1.0 / (4.0 * f64::from(value))),
        }
    }
}

/// Where an engine block starts, for LFOs that follow the beat: the song's position, or
/// the engine's own clock while the song is stopped, and the tempo there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LfoClock {
    pub(crate) seconds: f64,
    /// Quarter notes.
    pub(crate) quarters: f64,
    pub(crate) bpm: f64,
}

impl LfoClock {
    /// The clock `seconds` on at a steady `bpm`.
    pub(crate) fn after(self, seconds: f64) -> Self {
        Self {
            seconds: self.seconds + seconds,
            quarters: self.quarters + seconds * self.bpm / 60.0,
            bpm: self.bpm,
        }
    }
}

/// The rate at `place` along an LFO's rate travel, from 0 (slowest) to 1, in the unit
/// `unit` is in (T25.6): log from 0.05 to 30 Hz, as the Rate knob turns; or log from a
/// whole note to a 64th, through the note values between, as the Tempo menu lists them
/// from slow to fast.
pub fn rate_at(place: f32, unit: LfoRate) -> LfoRate {
    let place = place.clamp(0.0, 1.0);
    match unit {
        LfoRate::Hz(_) => {
            let (low, high) = (*LFO_HZ_RANGE.start(), *LFO_HZ_RANGE.end());
            LfoRate::Hz(low * (high / low).powf(place))
        }
        LfoRate::Note(_) => {
            let (short, long) = (*LFO_NOTE_RANGE.start(), *LFO_NOTE_RANGE.end());
            LfoRate::Note(long * (short / long).powf(place))
        }
    }
}

/// Where `rate` lies along its travel, from 0 to 1: [`rate_at`]'s inverse.
pub fn rate_place(rate: LfoRate) -> f32 {
    let (low, high, at) = match rate {
        LfoRate::Hz(hz) => (*LFO_HZ_RANGE.start(), *LFO_HZ_RANGE.end(), hz),
        LfoRate::Note(value) => (*LFO_NOTE_RANGE.end(), *LFO_NOTE_RANGE.start(), value),
    };
    ((at / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
}

/// The depth at `place`, a share from 0 to 1 of `target`'s most, in its unit.
pub fn depth_at(place: f32, target: LfoTarget) -> f32 {
    place.clamp(0.0, 1.0) * target.depth_range().end()
}

/// The share of `target`'s most that `depth` is: [`depth_at`]'s inverse.
pub fn depth_place(depth: f32, target: LfoTarget) -> f32 {
    (depth / target.depth_range().end()).clamp(0.0, 1.0)
}

/// What a track's lanes do to its instrument's LFOs over one block (T25.6), at its start
/// and end: each LFO's rate in Hz where a line sets it, a beat-synced LFO's position in
/// cycles where its rate follows a line (the song's, which every voice shares), and its
/// depth in its target's unit where a line sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LfoLines {
    pub(crate) hz: [Option<[f64; 2]>; MAX_LFOS],
    pub(crate) cycles: [Option<[f64; 2]>; MAX_LFOS],
    pub(crate) depth: [Option<[f32; 2]>; MAX_LFOS],
}

impl LfoLines {
    /// No line: every LFO as its knobs set it.
    pub(crate) const NONE: LfoLines = LfoLines {
        hz: [None; MAX_LFOS],
        cycles: [None; MAX_LFOS],
        depth: [None; MAX_LFOS],
    };
}

/// What a voice's LFOs add over one block, at its start and its end, summed by target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LfoMoves {
    pub(crate) cents: [f32; 2],
    pub(crate) db: [f32; 2],
    pub(crate) octaves: [f32; 2],
    pub(crate) pan: [f32; 2],
}

/// A voice's own LFO state: each LFO's cycles since the note started, the note's age and
/// the seed of its random values.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LfoState {
    cycles: [f64; MAX_LFOS],
    age: f64,
    seed: u32,
}

impl LfoState {
    pub(crate) const START: LfoState = LfoState {
        cycles: [0.0; MAX_LFOS],
        age: 0.0,
        seed: 0,
    };

    /// The LFOs of note `note` on `slot` at its start: its random values are its own.
    pub(crate) fn new(slot: usize, note: u64) -> Self {
        Self {
            seed: (slot as u32).wrapping_mul(0x9E37_79B9) ^ note as u32,
            ..Self::START
        }
    }

    /// What `lfos` add over a block of `seconds` from `clock`, and on to its end, with
    /// what the track's `lines` do to them.
    pub(crate) fn block(
        &mut self,
        lfos: &[Option<Lfo>; MAX_LFOS],
        clock: LfoClock,
        seconds: f64,
        lines: &LfoLines,
    ) -> LfoMoves {
        let mut moves = LfoMoves::default();
        for (i, (lfo, cycles)) in lfos.iter().zip(&mut self.cycles).enumerate() {
            let Some(lfo) = lfo else {
                continue;
            };
            // A rate line's mean through the block, so the phase runs on without a step.
            let hz = lines.hz[i].map_or_else(|| lfo.hz(clock.bpm), |[a, b]| 0.5 * (a + b));
            let (from, to, seed) = match (lfo.sync, lines.cycles[i]) {
                (LfoSync::Note, _) => (*cycles, *cycles + hz * seconds, self.seed ^ i as u32),
                // Every voice reads the same position and the same random values.
                (LfoSync::Beat, Some([from, to])) => (from, to, i as u32),
                (LfoSync::Beat, None) => {
                    let at = match lfo.rate {
                        LfoRate::Hz(hz) => clock.seconds * f64::from(hz),
                        LfoRate::Note(value) => clock.quarters / (4.0 * f64::from(value)),
                    };
                    // The tempo of a note value is read each block, so it follows any
                    // change.
                    (at, at + hz * seconds, i as u32)
                }
            };
            *cycles = to;
            let depth = lines.depth[i].unwrap_or([lfo.depth; 2]);
            let fade = |age: f64| {
                if lfo.fade_in > 0.0 {
                    (age / f64::from(lfo.fade_in)).min(1.0) as f32
                } else {
                    1.0
                }
            };
            let at = |cycles: f64, age: f64, depth: f32| {
                let v = value(lfo.shape, cycles, seed);
                let v = if lfo.target == LfoTarget::Volume {
                    0.5 * (v - 1.0)
                } else {
                    v
                };
                depth * fade(age) * v
            };
            let sum = match lfo.target {
                LfoTarget::Pitch => &mut moves.cents,
                LfoTarget::Volume => &mut moves.db,
                LfoTarget::Filter => &mut moves.octaves,
                LfoTarget::Pan => &mut moves.pan,
            };
            sum[0] += at(from, self.age, depth[0]);
            sum[1] += at(to, self.age + seconds, depth[1]);
        }
        self.age += seconds;
        moves
    }
}

/// `shape` `cycles` in, from -1 to 1: sine, triangle and saw start at 0 rising, square at
/// 1. Random draws each cycle's value from `seed` and the cycle's number.
fn value(shape: LfoShape, cycles: f64, seed: u32) -> f32 {
    let phase = cycles.fract();
    match shape {
        LfoShape::Sine => (TAU * phase).sin() as f32,
        LfoShape::Triangle => {
            let p = phase as f32;
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoShape::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::Saw => 2.0 * (phase + 0.5).fract() as f32 - 1.0,
        LfoShape::Random => Xorshift32::mixed(seed ^ (cycles as u64 as u32)).next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOPPED: LfoClock = LfoClock {
        seconds: 0.0,
        quarters: 0.0,
        bpm: 120.0,
    };

    #[test]
    fn each_shape_takes_its_values_through_a_cycle() {
        let at = |shape, cycles| value(shape, cycles, 7);
        for (cycles, sine, triangle, square, saw) in [
            (0.0, 0.0, 0.0, 1.0, 0.0),
            (0.25, 1.0, 1.0, 1.0, 0.5),
            (0.5, 0.0, 0.0, -1.0, -1.0),
            (0.75, -1.0, -1.0, -1.0, -0.5),
            (1.25, 1.0, 1.0, 1.0, 0.5),
        ] {
            let got = [
                at(LfoShape::Sine, cycles),
                at(LfoShape::Triangle, cycles),
                at(LfoShape::Square, cycles),
                at(LfoShape::Saw, cycles),
            ];
            for (got, want) in got.into_iter().zip([sine, triangle, square, saw]) {
                assert!((got - want).abs() < 1e-6, "{cycles}: {got} for {want}");
            }
        }
        // Random holds through a cycle and changes with the next.
        let random = |cycles| at(LfoShape::Random, cycles);
        assert_eq!(random(3.1), random(3.9));
        assert_ne!(random(3.9), random(4.1));
        assert!((-1.0..1.0).contains(&random(4.1)));
    }

    #[test]
    fn a_note_value_follows_the_tempo_each_block() {
        let lfo = Lfo {
            rate: LfoRate::Note(0.25),
            ..Lfo::default()
        };
        let mut state = LfoState::START;
        let lfos = [Some(lfo), None];
        // A quarter note at 120 bpm is 0.5 s: a quarter of it reaches the sine's peak.
        state.block(&lfos, STOPPED, 0.125, &LfoLines::NONE);
        assert!((state.cycles[0] - 0.25).abs() < 1e-12);
        // At 60 bpm the next 0.125 s goes half as far.
        let slower = LfoClock {
            bpm: 60.0,
            ..STOPPED
        };
        state.block(&lfos, slower, 0.125, &LfoLines::NONE);
        assert!((state.cycles[0] - 0.375).abs() < 1e-12);
    }
}
