//! A song's tempo (beta design §3.1): its tempo at the start and the changes after it,
//! each a step at its tick; and [`TempoMap`], the one conversion between ticks and samples,
//! which everything that times the song goes through.

use std::iter;

use serde::{Deserialize, Serialize};

use crate::song::{BPM_RANGE, PPQ, SongError};

/// From `tick` on, `bpm` quarter notes a minute.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoChange {
    pub tick: u32,
    pub bpm: f64,
}

/// A song's tempo: the tempo at its start, then the changes after it, each later than the
/// one before. Files hold it as `bpm` and, only when there are any, `tempo_changes`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tempo {
    bpm: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tempo_changes: Vec<TempoChange>,
}

impl Tempo {
    /// `bpm` throughout.
    pub fn new(bpm: f64) -> Self {
        Self::with_changes(bpm, Vec::new())
    }

    pub(crate) fn with_changes(bpm: f64, tempo_changes: Vec<TempoChange>) -> Self {
        Self { bpm, tempo_changes }
    }

    /// Every change, the start's first, at tick 0.
    pub fn changes(&self) -> impl Iterator<Item = TempoChange> + '_ {
        iter::once(TempoChange {
            tick: 0,
            bpm: self.bpm,
        })
        .chain(self.tempo_changes.iter().copied())
    }

    /// The change in effect at `tick`: the last at or before it.
    pub fn at(&self, tick: u32) -> TempoChange {
        self.changes()
            .take_while(|change| change.tick <= tick)
            .last()
            .expect("the start's tempo is at tick 0")
    }

    /// The conversion between ticks and samples at `sample_rate`.
    pub fn map(&self, sample_rate: f32) -> TempoMap {
        let mut segments: Vec<Segment> = Vec::with_capacity(self.tempo_changes.len() + 1);
        for TempoChange { tick, bpm } in self.changes() {
            let start = segments.last().map_or(0.0, |s| {
                s.start + in_samples(f64::from(tick - s.tick), s.bpm, sample_rate)
            });
            segments.push(Segment { tick, bpm, start });
        }
        TempoMap {
            sample_rate,
            segments: segments.into_boxed_slice(),
        }
    }

    /// Every tempo in [`BPM_RANGE`]; the changes after the start, each later than the one
    /// before and before `last`.
    pub(crate) fn check(&self, last: u32) -> Result<(), SongError> {
        if let Some(change) = self.changes().find(|c| !BPM_RANGE.contains(&c.bpm)) {
            return Err(SongError::BpmOutOfRange(change.bpm));
        }
        let ticks = || self.changes().map(|c| c.tick);
        let mut pairs = ticks().zip(ticks().skip(1));
        if let Some((_, tick)) = pairs.find(|&(before, tick)| tick <= before || tick >= last) {
            return Err(SongError::TempoChange(tick));
        }
        Ok(())
    }

    /// The last change's tick: 0 without changes after the start.
    pub(crate) fn last_tick(&self) -> u32 {
        self.tempo_changes.last().map_or(0, |c| c.tick)
    }

    /// Sets the tempo from `tick` on, `bpm` clamped to [`BPM_RANGE`]: the change there, or
    /// a new one.
    pub(crate) fn set(&mut self, tick: u32, bpm: f64) {
        let bpm = bpm.clamp(*BPM_RANGE.start(), *BPM_RANGE.end());
        if tick == 0 {
            self.bpm = bpm;
            return;
        }
        let i = self.tempo_changes.partition_point(|c| c.tick < tick);
        match self.tempo_changes.get_mut(i) {
            Some(change) if change.tick == tick => change.bpm = bpm,
            _ => self.tempo_changes.insert(i, TempoChange { tick, bpm }),
        }
    }

    /// Removes the change after the start at `tick`; `false` if there is none.
    pub(crate) fn remove(&mut self, tick: u32) -> bool {
        let before = self.tempo_changes.len();
        self.tempo_changes.retain(|c| c.tick != tick || tick == 0);
        self.tempo_changes.len() < before
    }

    /// `len` ticks inserted at `at`: the changes at or after it move on. The start's stays,
    /// so bars inserted at the start play at its tempo.
    pub(crate) fn insert(&mut self, at: u32, len: u32) {
        for change in self.tempo_changes.iter_mut().filter(|c| c.tick >= at) {
            change.tick += len;
        }
    }

    /// Ticks `start..end` deleted from a song `length` long: the changes after them move
    /// back by their length. The changes from `start` to `end`, both included, become one
    /// at `start` with the tempo in effect at `end`, so the music after the cut keeps its
    /// tempo; none is made where nothing follows the cut.
    pub(crate) fn delete(&mut self, start: u32, end: u32, length: u32) {
        let bpm = self.at(end).bpm;
        let inside = |tick: u32| (start..=end).contains(&tick);
        let any = self.tempo_changes.iter().any(|c| inside(c.tick));
        self.tempo_changes.retain(|c| !inside(c.tick));
        for change in self.tempo_changes.iter_mut().filter(|c| c.tick > end) {
            change.tick -= end - start;
        }
        if start == 0 {
            self.bpm = bpm;
        } else if any && end < length {
            self.set(start, bpm);
        }
    }
}

/// A song's tempo in samples at one sample rate: the one conversion between ticks and
/// samples. Built off the audio thread; the engine only reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    sample_rate: f32,
    /// Each change and the sample it starts on, unrounded, the start's first.
    segments: Box<[Segment]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Segment {
    tick: u32,
    bpm: f64,
    start: f64,
}

impl TempoMap {
    /// The sample where `tick` falls: [`TempoMap::exact_sample`], rounded. With one tempo,
    /// `round(tick · sr · 60 / (bpm · PPQ))`.
    pub fn sample(&self, tick: u32) -> u64 {
        self.exact_sample(f64::from(tick)).round() as u64
    }

    /// Where `tick` falls, unrounded: the sample its tempo's change starts on, plus the
    /// ticks since the change at that tempo, in f64 from the change itself, so positions
    /// never drift however long the song.
    pub fn exact_sample(&self, tick: f64) -> f64 {
        let s = self.segment(self.segments.partition_point(|s| f64::from(s.tick) <= tick));
        s.start + in_samples(tick - f64::from(s.tick), s.bpm, self.sample_rate)
    }

    /// The tick at `sample`, unrounded: where to draw the playhead, or put a note played.
    pub fn tick(&self, sample: u64) -> f64 {
        let at = sample as f64;
        let s = self.segment(self.segments.partition_point(|s| s.start <= at));
        f64::from(s.tick)
            + (at - s.start) * s.bpm * f64::from(PPQ) / (60.0 * f64::from(self.sample_rate))
    }

    /// Where `sample` belongs under `to`, a new tempo of the same song, to stay on its
    /// tick: the playhead's place after a tempo edit.
    pub fn rescale(&self, sample: u64, to: &TempoMap) -> u64 {
        to.exact_sample(self.tick(sample)).round() as u64
    }

    /// The change in effect at `sample`: a change counts from the sample its tick falls
    /// on, as the engine plays it.
    pub fn change_at(&self, sample: u64) -> TempoChange {
        let s = self.segment(self.first_after(sample));
        TempoChange {
            tick: s.tick,
            bpm: s.bpm,
        }
    }

    /// The sample the first change after `sample` falls on, if there is one.
    pub fn next_change(&self, sample: u64) -> Option<u64> {
        let next = self.segments.get(self.first_after(sample))?;
        Some(next.start.round() as u64)
    }

    /// `ticks` as a length in samples at the tempo in effect at `sample`, unrounded.
    pub fn length_at(&self, ticks: u32, sample: u64) -> f64 {
        in_samples(
            f64::from(ticks),
            self.change_at(sample).bpm,
            self.sample_rate,
        )
    }

    /// The place of the first segment whose change falls after `sample`.
    fn first_after(&self, sample: u64) -> usize {
        self.segments
            .partition_point(|s| s.start.round() as u64 <= sample)
    }

    /// The segment before place `i` that a search found: there is always the start's.
    fn segment(&self, i: usize) -> Segment {
        self.segments[i.max(1) - 1]
    }
}

/// `ticks` as a length in samples at `bpm`, unrounded.
fn in_samples(ticks: f64, bpm: f64, sample_rate: f32) -> f64 {
    ticks * f64::from(sample_rate) * 60.0 / (bpm * f64::from(PPQ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 120 BPM, then 60 from bar 2 and 240 from bar 3, in 4/4.
    fn three() -> Tempo {
        let mut tempo = Tempo::new(120.0);
        tempo.set(4 * PPQ, 60.0);
        tempo.set(8 * PPQ, 240.0);
        tempo
    }

    #[test]
    fn a_tempo_change_keeps_a_sample_on_its_beat() {
        let one = |bpm| Tempo::new(bpm).map(48_000.0);
        // Beat 3 at 120 BPM and 48 kHz is sample 48 000; at 60 BPM it is 96 000.
        assert_eq!(one(120.0).rescale(48_000, &one(60.0)), 96_000);
        assert_eq!(one(120.0).rescale(0, &one(173.0)), 0);
        // A change to 60 at bar 2 leaves a sample before it where it is, and moves one
        // after it: bar 2's second beat goes from 120 000 to 144 000.
        let mut slower = Tempo::new(120.0);
        slower.set(4 * PPQ, 60.0);
        let slower = slower.map(48_000.0);
        assert_eq!(one(120.0).rescale(24_000, &slower), 24_000);
        assert_eq!(one(120.0).rescale(120_000, &slower), 144_000);
    }

    #[test]
    fn ticks_and_samples_go_through_each_tempo_in_turn() {
        // At 48 kHz a beat is 24 000 samples at 120 BPM, 48 000 at 60 and 12 000 at 240.
        let map = three().map(48_000.0);
        let bar_2 = 4 * 24_000;
        let bar_3 = bar_2 + 4 * 48_000;
        for (tick, sample) in [
            (PPQ, 24_000),
            (4 * PPQ, bar_2),
            (5 * PPQ, bar_2 + 48_000),
            (8 * PPQ, bar_3),
            (9 * PPQ + PPQ / 2, bar_3 + 12_000 + 6_000),
        ] {
            assert_eq!(map.sample(tick), sample, "tick {tick}");
            assert_eq!(map.tick(sample), f64::from(tick), "sample {sample}");
        }
        let at = |sample| {
            let change = map.change_at(sample);
            (change.tick, change.bpm)
        };
        assert_eq!(at(bar_2 - 1), (0, 120.0));
        assert_eq!(at(bar_2), (4 * PPQ, 60.0));
        assert_eq!(at(bar_3), (8 * PPQ, 240.0));
        assert_eq!(map.next_change(0), Some(bar_2));
        assert_eq!(map.next_change(bar_2 - 1), Some(bar_2));
        assert_eq!(map.next_change(bar_2), Some(bar_3));
        assert_eq!(map.next_change(bar_3), None);
        assert_eq!(map.length_at(PPQ, bar_2 + 5), 48_000.0);
    }

    #[test]
    fn a_change_starts_on_its_unrounded_sample_and_rounds_like_a_note() {
        // At 173 BPM and 44.1 kHz a beat is 15 294.8 samples.
        let mut tempo = Tempo::new(173.0);
        tempo.set(PPQ, 100.0);
        let map = tempo.map(44_100.0);
        assert_eq!(map.sample(PPQ), 15_295);
        assert_eq!(map.next_change(0), Some(15_295));
        let bpm = |sample| map.change_at(sample).bpm;
        assert_eq!((bpm(15_294), bpm(15_295)), (173.0, 100.0));
        // Half a beat at 100 BPM on from 15 294.8: 13 230 samples.
        assert_eq!(map.sample(PPQ + PPQ / 2), 28_525);
    }

    #[test]
    fn deleting_ticks_keeps_the_tempo_after_the_cut_and_inserting_moves_changes_on() {
        let bar = 4 * PPQ;
        let mut cut = three();
        // Bar 2, at 60, goes: bar 3's 240 now starts at bar 2.
        cut.delete(bar, 2 * bar, 4 * bar);
        assert_eq!(
            cut.tempo_changes,
            [TempoChange {
                tick: bar,
                bpm: 240.0
            }]
        );
        // Half of bar 2 goes: the music after the cut is still at 60 from where it starts.
        let mut cut = three();
        cut.delete(bar + PPQ, bar + 3 * PPQ, 4 * bar);
        assert_eq!(cut.tempo_changes[1].tick, 6 * PPQ);
        assert_eq!(cut.at(bar + PPQ).bpm, 60.0);
        // Cut from the start: the start takes the tempo in effect at the cut's end.
        let mut cut = three();
        cut.delete(0, bar + PPQ, 4 * bar);
        assert_eq!(cut.changes().next().unwrap().bpm, 60.0);
        assert_eq!(
            cut.tempo_changes,
            [TempoChange {
                tick: 3 * PPQ,
                bpm: 240.0
            }]
        );
        // Nothing follows a cut to the end, so no change is left at it.
        let mut cut = three();
        cut.delete(2 * bar, 3 * bar, 3 * bar);
        assert_eq!(cut.last_tick(), bar);

        let mut moved = three();
        moved.insert(bar, bar);
        let ticks: Vec<u32> = moved.changes().map(|c| c.tick).collect();
        assert_eq!(ticks, [0, 2 * bar, 3 * bar]);
        moved.insert(0, bar);
        assert_eq!(
            moved.at(bar).bpm,
            120.0,
            "the start's tempo stays at the start"
        );
    }
}
