//! Swing (v0.5 design §4, D46): one setting for the song, applied as it is compiled for
//! playing, so the notes stay where they're written.
//!
//! Each pair of 8ths (or 16ths) is warped so the first takes `amount` of the pair's time,
//! and every tick in between moves in proportion: a straight line from the pair's start to
//! its swung middle, and another on to its end. Pairs count from each bar line, so a bar
//! of an odd number of them (7/8 in 8ths, say) plays its last one straight; bar lines,
//! like every pair's start, never move. A note's start and end are each warped where they
//! fall, so one across a pair or a bar line keeps both ends on the swung grid.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::meter::Meter;
use crate::song::PPQ;

/// From straight (half the pair each) to hard (the first note three times the second).
pub const AMOUNT_RANGE: RangeInclusive<f32> = 0.5..=0.75;

/// The note value that swings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwingUnit {
    Eighths,
    Sixteenths,
}

/// A song's swing: files hold it as `"swing": {"unit": "Eighths", "amount": 0.6}`, only
/// when it is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Swing {
    pub unit: SwingUnit,
    /// The first note's share of its pair, in [`AMOUNT_RANGE`].
    pub amount: f32,
}

impl Swing {
    /// A pair's length in ticks.
    fn pair(self) -> u32 {
        match self.unit {
            SwingUnit::Eighths => PPQ,
            SwingUnit::Sixteenths => PPQ / 2,
        }
    }

    /// Where the whole pair `tick` falls in starts, counted from its bar line; none in the
    /// odd note a bar may end with.
    fn pair_start(self, meter: &Meter, tick: u32) -> Option<u32> {
        let change = meter.at(tick);
        let bar = change.signature.bar();
        let into_bar = (tick - change.tick) % bar;
        let into_pairs = into_bar / self.pair() * self.pair();
        (into_pairs + self.pair() <= bar).then_some(tick - into_bar + into_pairs)
    }

    /// Where `tick` plays, in ticks, unrounded.
    pub fn warp(self, meter: &Meter, tick: u32) -> f64 {
        let Some(start) = self.pair_start(meter, tick) else {
            return f64::from(tick);
        };
        let (half, x) = (f64::from(self.pair()) / 2.0, f64::from(tick - start));
        let split = f64::from(self.amount) * f64::from(self.pair());
        let warped = if x < half {
            x * split / half
        } else {
            split + (x - half) * (2.0 * half - split) / half
        };
        f64::from(start) + warped
    }

    /// The written tick that plays at `tick`: [`Swing::warp`] undone, for a note recorded
    /// against swung playback.
    pub fn unwarp(self, meter: &Meter, tick: f64) -> f64 {
        // A pair's start plays where it's written, so the pair is the played tick's.
        let Some(start) = self.pair_start(meter, tick.max(0.0) as u32) else {
            return tick;
        };
        let half = f64::from(self.pair()) / 2.0;
        let split = f64::from(self.amount) * f64::from(self.pair());
        let y = tick - f64::from(start);
        let written = if y < split {
            y * half / split
        } else {
            half + (y - split) * half / (2.0 * half - split)
        };
        f64::from(start) + written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{BAR, TimeSignature};

    const HARD: Swing = Swing {
        unit: SwingUnit::Eighths,
        amount: 0.75,
    };

    #[test]
    fn each_pair_swings_from_its_bar_line_and_an_odd_last_note_plays_straight() {
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        // A pair of 8ths is a beat: its middle goes to three quarters of it, and the ticks
        // on either side move in proportion, so its start and end stay.
        for (tick, played) in [(0, 0.0), (240, 360.0), (480, 720.0), (720, 840.0)] {
            assert_eq!(HARD.warp(&four, tick), played, "tick {tick}");
            assert_eq!(
                HARD.warp(&four, BAR + PPQ + tick),
                f64::from(BAR + PPQ) + played
            );
        }
        let sixteenths = Swing {
            unit: SwingUnit::Sixteenths,
            ..HARD
        };
        assert_eq!(sixteenths.warp(&four, PPQ + 240), f64::from(PPQ + 360));

        // In 7/8 the bar's seventh 8th has no partner; the next bar swings from its line.
        let seven = Meter::new(TimeSignature { beats: 7, unit: 8 });
        let bar = 7 * PPQ / 2;
        assert_eq!(HARD.warp(&seven, 2 * PPQ + 480), f64::from(2 * PPQ + 720));
        assert_eq!(HARD.warp(&seven, 3 * PPQ + 240), f64::from(3 * PPQ + 240));
        assert_eq!(HARD.warp(&seven, bar + 480), f64::from(bar + 720));
    }

    #[test]
    fn unwarp_gives_back_the_written_tick() {
        let seven = Meter::new(TimeSignature { beats: 7, unit: 8 });
        for unit in [SwingUnit::Eighths, SwingUnit::Sixteenths] {
            for amount in [0.5, 0.58, 0.66, 0.75] {
                let swing = Swing { unit, amount };
                for tick in (0..3 * BAR).step_by(37) {
                    let back = swing.unwarp(&seven, swing.warp(&seven, tick));
                    assert!((back - f64::from(tick)).abs() < 1e-9, "{swing:?} {tick}");
                }
            }
        }
    }
}
