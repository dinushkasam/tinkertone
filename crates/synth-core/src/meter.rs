//! A song's time signatures (beta design §3.2): the signature at its start and the changes
//! after it, each at the start of a bar. A change keeps its bar however the bars before it
//! change, so where it starts in ticks follows from the bars before it.

use std::iter;

use serde::{Deserialize, Serialize};

use crate::song::{SongError, TimeSignature};

/// From bar `bar` (counted from 0) on, bars of `signature`. `tick` is where that bar
/// starts, which the bars before it decide; files leave it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureChange {
    pub bar: u32,
    #[serde(skip)]
    pub tick: u32,
    #[serde(flatten)]
    pub signature: TimeSignature,
}

/// A song's time signatures: the one at its start, then the changes after it, each at a
/// later bar than the one before. Files hold it as `time_signature` and, only when there
/// are any, `signature_changes`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Meter {
    time_signature: TimeSignature,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    signature_changes: Vec<SignatureChange>,
}

impl Meter {
    /// `signature` throughout.
    pub fn new(signature: TimeSignature) -> Self {
        Self {
            time_signature: signature,
            signature_changes: Vec::new(),
        }
    }

    /// The start's signature and `changes` after it, timed; an error if a signature isn't
    /// valid or the changes break [`Meter::check`].
    pub(crate) fn with_changes(
        signature: TimeSignature,
        changes: Vec<SignatureChange>,
    ) -> Result<Self, SongError> {
        let mut meter = Self {
            time_signature: signature,
            signature_changes: changes,
        };
        // Before timing the changes, which takes each bar's length.
        meter.check_signatures()?;
        meter.retime();
        meter.check()?;
        Ok(meter)
    }

    /// Every change, the start's first, at bar 0.
    pub fn changes(&self) -> impl Iterator<Item = SignatureChange> + '_ {
        iter::once(self.start()).chain(self.signature_changes.iter().copied())
    }

    /// The last change whose tick `reached` holds for, which must hold for every tick up
    /// to some and none after: the change in effect there. The start's at least.
    pub fn last_reached(&self, reached: impl Fn(u32) -> bool) -> SignatureChange {
        self.nth(self.signature_changes.partition_point(|c| reached(c.tick)))
    }

    /// The change in effect at `tick`: the last at or before it.
    pub fn at(&self, tick: u32) -> SignatureChange {
        self.last_reached(|t| t <= tick)
    }

    /// The change in effect in bar `bar`, counted from 0.
    pub fn at_bar(&self, bar: u32) -> SignatureChange {
        self.nth(self.signature_changes.partition_point(|c| c.bar <= bar))
    }

    /// The bar `tick` falls in, counted from 0.
    pub fn bar(&self, tick: u32) -> u32 {
        let c = self.at(tick);
        c.bar + (tick - c.tick) / c.signature.bar()
    }

    /// Where bar `bar` (counted from 0) starts; none past the last tick.
    pub fn bar_tick(&self, bar: u32) -> Option<u32> {
        let c = self.at_bar(bar);
        (bar - c.bar)
            .checked_mul(c.signature.bar())?
            .checked_add(c.tick)
    }

    /// Whether a bar starts at `tick`.
    pub fn is_bar_line(&self, tick: u32) -> bool {
        let c = self.at(tick);
        (tick - c.tick).is_multiple_of(c.signature.bar())
    }

    /// The longest a song can be: the last whole bar a `u32` of ticks holds. Notes end by
    /// it.
    pub fn max_length(&self) -> u32 {
        let last = self.nth(self.signature_changes.len());
        let bar = last.signature.bar();
        last.tick + (u32::MAX - last.tick) / bar * bar
    }

    /// Where the last change's first bar ends, which a song reaches at least; 0 without
    /// changes.
    pub(crate) fn last_bar_end(&self) -> u32 {
        self.signature_changes
            .last()
            .map_or(0, |c| c.tick + c.signature.bar())
    }

    /// Every signature valid; the changes after the start each at a later bar than the one
    /// before, with their first bar ending by the last tick. Nothing that takes a bar's
    /// length is sound until it passes.
    pub(crate) fn check(&self) -> Result<(), SongError> {
        self.check_signatures()?;
        let mut pairs = self.changes().zip(&self.signature_changes);
        let broken = pairs.find(|(before, c)| {
            c.bar <= before.bar || c.tick.checked_add(c.signature.bar()).is_none()
        });
        match broken {
            Some((_, c)) => Err(SongError::SignatureChange(c.bar)),
            None => Ok(()),
        }
    }

    /// Every signature, the start's included, valid.
    fn check_signatures(&self) -> Result<(), SongError> {
        match self.changes().find(|c| !c.signature.is_valid()) {
            Some(c) => Err(SongError::TimeSignature(c.signature)),
            None => Ok(()),
        }
    }

    /// Bars of `signature` from bar `bar` on: the change there (the start's at 0), or a
    /// new one. The changes after it keep their bars.
    pub(crate) fn set(&mut self, bar: u32, signature: TimeSignature) {
        if bar == 0 {
            self.time_signature = signature;
        } else {
            let i = self.signature_changes.partition_point(|c| c.bar < bar);
            match self.signature_changes.get_mut(i) {
                Some(change) if change.bar == bar => change.signature = signature,
                _ => self.signature_changes.insert(
                    i,
                    SignatureChange {
                        bar,
                        tick: 0,
                        signature,
                    },
                ),
            }
        }
        self.retime();
    }

    /// Removes the change after the start at bar `bar`; `false` if there is none.
    pub(crate) fn remove(&mut self, bar: u32) -> bool {
        let before = self.signature_changes.len();
        self.signature_changes.retain(|c| c.bar != bar);
        self.retime();
        self.signature_changes.len() < before
    }

    /// `count` bars inserted before bar `bar`: the changes there or later move on, so the
    /// new bars take the signature before them. The start's stays at bar 0.
    pub(crate) fn insert(&mut self, bar: u32, count: u32) {
        for change in self.signature_changes.iter_mut().filter(|c| c.bar >= bar) {
            change.bar += count;
        }
        self.retime();
    }

    /// Bars `start..end` deleted from a song `bars` long: the changes after them move back
    /// as many bars. The changes from `start` to `end`, both included, become one at
    /// `start` with the signature in effect at `end`, so the music after the cut keeps its
    /// signature; none is made where nothing follows the cut.
    pub(crate) fn delete(&mut self, start: u32, end: u32, bars: u32) {
        let signature = self.at_bar(end).signature;
        let inside = |bar: u32| (start..=end).contains(&bar);
        let any = self.signature_changes.iter().any(|c| inside(c.bar));
        self.signature_changes.retain(|c| !inside(c.bar));
        for change in self.signature_changes.iter_mut().filter(|c| c.bar > end) {
            change.bar -= end - start;
        }
        if start == 0 {
            self.time_signature = signature;
        } else if any && end < bars {
            self.set(start, signature);
        }
        self.retime();
    }

    /// The start's change.
    fn start(&self) -> SignatureChange {
        SignatureChange {
            bar: 0,
            tick: 0,
            signature: self.time_signature,
        }
    }

    /// The change before place `i` of the list after the start: the start's before 0.
    fn nth(&self, i: usize) -> SignatureChange {
        i.checked_sub(1)
            .map_or(self.start(), |i| self.signature_changes[i])
    }

    /// Times each change from the bars before it; a tick past the last saturates, which
    /// [`Meter::check`] refuses.
    fn retime(&mut self) {
        let mut before = self.start();
        for change in &mut self.signature_changes {
            let bars = change.bar.saturating_sub(before.bar);
            change.tick = bars
                .saturating_mul(before.signature.bar())
                .saturating_add(before.tick);
            before = *change;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::BAR;

    const THREE_FOUR: TimeSignature = TimeSignature { beats: 3, unit: 4 };
    const SIX_EIGHT: TimeSignature = TimeSignature { beats: 6, unit: 8 };

    /// 4/4, then 3/4 from bar 3 and 6/8 from bar 5.
    fn three() -> Meter {
        let mut meter = Meter::new(TimeSignature::FOUR_FOUR);
        meter.set(2, THREE_FOUR);
        meter.set(4, SIX_EIGHT);
        meter
    }

    fn bars(meter: &Meter) -> Vec<(u32, u32, TimeSignature)> {
        meter
            .changes()
            .map(|c| (c.bar, c.tick, c.signature))
            .collect()
    }

    #[test]
    fn bars_are_counted_through_each_signature_in_turn() {
        let meter = three();
        let (three, six) = (THREE_FOUR.bar(), SIX_EIGHT.bar());
        let bar_5 = 2 * BAR + 2 * three;
        assert_eq!(
            bars(&meter),
            [
                (0, 0, TimeSignature::FOUR_FOUR),
                (2, 2 * BAR, THREE_FOUR),
                (4, bar_5, SIX_EIGHT)
            ]
        );
        for (bar, tick) in [
            (1, BAR),
            (3, 2 * BAR + three),
            (4, bar_5),
            (6, bar_5 + 2 * six),
        ] {
            assert_eq!(meter.bar_tick(bar), Some(tick), "bar {bar}");
            assert_eq!(meter.bar(tick), bar);
            assert_eq!(meter.bar(tick - 1), bar - 1);
            assert!(meter.is_bar_line(tick) && !meter.is_bar_line(tick - 1));
        }
        assert_eq!(meter.at(bar_5 - 1).signature, THREE_FOUR);
        assert_eq!(meter.at_bar(4).signature, SIX_EIGHT);
        assert_eq!(meter.bar_tick(u32::MAX), None);
        assert_eq!(meter.max_length(), bar_5 + (u32::MAX - bar_5) / six * six);
    }

    #[test]
    fn a_new_signature_keeps_the_bars_of_the_changes_after_it() {
        let mut meter = three();
        meter.set(0, THREE_FOUR);
        assert_eq!(meter.at_bar(2).tick, 2 * THREE_FOUR.bar());
        assert_eq!(meter.at_bar(4).bar, 4);
        assert!(meter.remove(2) && !meter.remove(2) && !meter.remove(0));
        assert_eq!(bars(&meter)[1], (4, 4 * THREE_FOUR.bar(), SIX_EIGHT));
    }

    #[test]
    fn deleting_bars_keeps_the_signature_after_the_cut_and_inserting_moves_changes_on() {
        // Bars 3 and 4, in 3/4, go: bar 5's 6/8 now starts at bar 3.
        let mut cut = three();
        cut.delete(2, 4, 8);
        assert_eq!(bars(&cut)[1..], [(2, 2 * BAR, SIX_EIGHT)]);
        // Bar 3 goes: bar 4 is still in 3/4.
        let mut cut = three();
        cut.delete(2, 3, 8);
        assert_eq!(bars(&cut)[1].2, THREE_FOUR);
        assert_eq!(bars(&cut)[2].0, 3);
        // From the start: the start takes the signature at the cut's end.
        let mut cut = three();
        cut.delete(0, 3, 8);
        assert_eq!(
            bars(&cut)[..2],
            [(0, 0, THREE_FOUR), (1, THREE_FOUR.bar(), SIX_EIGHT)]
        );
        // Nothing follows a cut to the end, so no change is left at it.
        let mut cut = three();
        cut.delete(3, 8, 8);
        assert_eq!(cut.changes().count(), 2);

        let mut moved = three();
        moved.insert(2, 1);
        assert_eq!(
            moved.changes().map(|c| c.bar).collect::<Vec<_>>(),
            [0, 3, 5]
        );
        assert_eq!(moved.at_bar(2).signature, TimeSignature::FOUR_FOUR);
        moved.insert(0, 1);
        assert_eq!(moved.at_bar(0).signature, TimeSignature::FOUR_FOUR);
    }

    #[test]
    fn changes_out_of_order_or_past_the_last_tick_are_refused() {
        let change = |bar, signature| SignatureChange {
            bar,
            tick: 0,
            signature,
        };
        let four = TimeSignature::FOUR_FOUR;
        let meter = |changes| Meter::with_changes(four, changes);
        assert!(meter(vec![change(2, THREE_FOUR), change(3, four)]).is_ok());
        for bad in [
            vec![change(0, THREE_FOUR)],
            vec![change(3, THREE_FOUR), change(2, four)],
            vec![change(3, THREE_FOUR), change(3, four)],
            vec![change(u32::MAX / BAR, four)],
        ] {
            assert!(matches!(meter(bad), Err(SongError::SignatureChange(_))));
        }
        let odd = TimeSignature { beats: 3, unit: 0 };
        assert_eq!(
            meter(vec![change(1, odd)]),
            Err(SongError::TimeSignature(odd))
        );
    }
}
