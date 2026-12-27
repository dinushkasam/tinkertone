//! A song's scales (v0.5 design §4): the scale at its start and the changes after it, each
//! at the start of a bar, as time signature changes are ([`crate::meter`]). A change keeps
//! its bar however the bars before it change.

use std::iter;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::song::{Scale, SongError};

/// From bar `bar` (counted from 0) on, `scale`, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaleChange {
    pub bar: u32,
    pub scale: Option<Scale>,
}

/// A song's scales: the one at its start, then the changes after it, each at a later bar
/// than the one before. Files hold it as `scale` and, only when there are any,
/// `scale_changes`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Scales {
    scale: Option<Scale>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scale_changes: Vec<ScaleChange>,
}

impl Scales {
    /// The start's scale and `changes` after it; an error if a root isn't a pitch class or
    /// a change isn't at a later bar than the one before it.
    pub(crate) fn with_changes(
        scale: Option<Scale>,
        changes: Vec<ScaleChange>,
    ) -> Result<Self, SongError> {
        let scales = Self {
            scale,
            scale_changes: changes,
        };
        if let Some(root) = scales
            .changes()
            .find_map(|c| c.scale.filter(|s| s.root >= 12))
        {
            return Err(SongError::ScaleRoot(root.root));
        }
        let broken = (scales.changes().zip(&scales.scale_changes))
            .find(|(before, c)| c.bar <= before.bar)
            .map(|(_, c)| c.bar);
        match broken {
            Some(bar) => Err(SongError::ScaleChange(bar)),
            None => Ok(scales),
        }
    }

    /// Every change, the start's first, at bar 0.
    pub fn changes(&self) -> impl Iterator<Item = ScaleChange> + '_ {
        iter::once(self.start()).chain(self.scale_changes.iter().copied())
    }

    /// Whether there are changes after the start.
    pub fn has_changes(&self) -> bool {
        !self.scale_changes.is_empty()
    }

    /// The change in effect in bar `bar`, counted from 0.
    pub fn at_bar(&self, bar: u32) -> ScaleChange {
        let i = self.scale_changes.partition_point(|c| c.bar <= bar);
        i.checked_sub(1)
            .map_or(self.start(), |i| self.scale_changes[i])
    }

    /// The bars the change in effect in bar `bar` holds for: from its bar to the next
    /// change's, or to `u32::MAX` after the last.
    pub fn stretch(&self, bar: u32) -> Range<u32> {
        let i = self.scale_changes.partition_point(|c| c.bar <= bar);
        let start = i.checked_sub(1).map_or(0, |i| self.scale_changes[i].bar);
        start..self.scale_changes.get(i).map_or(u32::MAX, |c| c.bar)
    }

    /// The last change's bar; 0 without changes.
    pub(crate) fn last_bar(&self) -> u32 {
        self.scale_changes.last().map_or(0, |c| c.bar)
    }

    /// `scale` from bar `bar` on: the change there (the start's at 0), or a new one.
    pub(crate) fn set(&mut self, bar: u32, scale: Option<Scale>) {
        if bar == 0 {
            self.scale = scale;
            return;
        }
        let i = self.scale_changes.partition_point(|c| c.bar < bar);
        match self.scale_changes.get_mut(i) {
            Some(change) if change.bar == bar => change.scale = scale,
            _ => self.scale_changes.insert(i, ScaleChange { bar, scale }),
        }
    }

    /// Removes the change after the start at bar `bar`; `false` if there is none.
    pub(crate) fn remove(&mut self, bar: u32) -> bool {
        let before = self.scale_changes.len();
        self.scale_changes.retain(|c| c.bar != bar);
        self.scale_changes.len() < before
    }

    /// `count` bars inserted before bar `bar`: the changes there or later move on, so the
    /// new bars take the scale before them. The start's stays at bar 0.
    pub(crate) fn insert(&mut self, bar: u32, count: u32) {
        for change in self.scale_changes.iter_mut().filter(|c| c.bar >= bar) {
            change.bar += count;
        }
    }

    /// Bars `start..end` deleted from a song `bars` long, as [`crate::meter::Meter`] deletes
    /// them: the changes after them move back as many bars, and the changes from `start`
    /// to `end`, both included, become one at `start` with the scale in effect at `end`, so
    /// the music after the cut keeps its scale; none is made where nothing follows the cut.
    pub(crate) fn delete(&mut self, start: u32, end: u32, bars: u32) {
        let scale = self.at_bar(end).scale;
        let inside = |bar: u32| (start..=end).contains(&bar);
        let any = self.scale_changes.iter().any(|c| inside(c.bar));
        self.scale_changes.retain(|c| !inside(c.bar));
        for change in self.scale_changes.iter_mut().filter(|c| c.bar > end) {
            change.bar -= end - start;
        }
        if start == 0 {
            self.scale = scale;
        } else if any && end < bars {
            self.set(start, scale);
        }
    }

    /// The start's change.
    fn start(&self) -> ScaleChange {
        ScaleChange {
            bar: 0,
            scale: self.scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::ScaleKind;

    const C: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    const D: Scale = Scale { root: 2, ..C };
    const E: Scale = Scale { root: 4, ..C };

    /// C major, then D major from bar 3 and E major from bar 5.
    fn three() -> Scales {
        let mut scales = Scales::default();
        scales.set(0, Some(C));
        scales.set(2, Some(D));
        scales.set(4, Some(E));
        scales
    }

    fn bars(scales: &Scales) -> Vec<(u32, Option<Scale>)> {
        scales.changes().map(|c| (c.bar, c.scale)).collect()
    }

    #[test]
    fn each_bar_has_the_scale_of_the_last_change_at_or_before_it() {
        let scales = three();
        let at = |bar| scales.at_bar(bar).scale;
        assert_eq!(
            [at(0), at(1), at(2), at(3), at(4), at(99)].map(|s| s.unwrap().root),
            [0, 0, 2, 2, 4, 4]
        );
        assert_eq!(scales.stretch(0), 0..2);
        assert_eq!(scales.stretch(3), 2..4);
        assert_eq!(scales.stretch(4), 4..u32::MAX);
        assert_eq!(Scales::default().stretch(7), 0..u32::MAX);
    }

    #[test]
    fn deleting_bars_keeps_the_scale_after_the_cut_and_inserting_moves_changes_on() {
        // Bars 3 to 4 go: bar 5's E major now starts at bar 3.
        let mut cut = three();
        cut.delete(2, 4, 8);
        assert_eq!(bars(&cut), [(0, Some(C)), (2, Some(E))]);
        // Bar 3 goes: bar 4 is still in D major, and E moves back a bar.
        let mut cut = three();
        cut.delete(2, 3, 8);
        assert_eq!(bars(&cut), [(0, Some(C)), (2, Some(D)), (3, Some(E))]);
        // From the start: the start takes the scale at the cut's end.
        let mut cut = three();
        cut.delete(0, 3, 8);
        assert_eq!(bars(&cut), [(0, Some(D)), (1, Some(E))]);
        // Nothing follows a cut to the end, so no change is left at it.
        let mut cut = three();
        cut.delete(3, 8, 8);
        assert_eq!(bars(&cut), [(0, Some(C)), (2, Some(D))]);

        let mut moved = three();
        moved.insert(2, 1);
        assert_eq!(bars(&moved), [(0, Some(C)), (3, Some(D)), (5, Some(E))]);
        assert_eq!(moved.at_bar(2).scale, Some(C));
        moved.insert(0, 1);
        assert_eq!(moved.at_bar(0).scale, Some(C));
        assert!(moved.remove(4) && !moved.remove(4) && !moved.remove(0));
    }

    #[test]
    fn changes_out_of_order_or_with_a_root_past_b_are_refused() {
        let change = |bar, scale| ScaleChange { bar, scale };
        let scales = |changes| Scales::with_changes(Some(C), changes);
        assert!(scales(vec![change(2, None), change(3, Some(D))]).is_ok());
        for bad in [
            vec![change(0, Some(D))],
            vec![change(3, Some(D)), change(2, None)],
            vec![change(3, Some(D)), change(3, Some(E))],
        ] {
            assert!(matches!(scales(bad), Err(SongError::ScaleChange(_))));
        }
        let odd = Scale { root: 12, ..C };
        assert_eq!(
            scales(vec![change(1, Some(odd))]),
            Err(SongError::ScaleRoot(12))
        );
    }
}
