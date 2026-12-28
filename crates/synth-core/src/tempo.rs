//! A song's tempo (beta design §3.1): its tempo at the start and the changes after it,
//! each a step at its tick or a glide to the next (v0.5 design §4); and [`TempoMap`], the one conversion between ticks and samples,
//! which everything that times the song goes through.

use std::iter;

use serde::{Deserialize, Serialize};

use crate::song::{BPM_RANGE, PPQ, SongError};

/// From `tick` on, `bpm` quarter notes a minute; with `ramp`, gliding from there to the
/// next change's tempo, linear in BPM over the ticks between them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoChange {
    pub tick: u32,
    pub bpm: f64,
    /// Saved only when set, so a song without ramps saves as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ramp: bool,
}

/// A song's tempo: the tempo at its start, then the changes after it, each later than the
/// one before. Files hold it as `bpm`, `tempo_ramp` when the start glides, and, only when
/// there are any, `tempo_changes`. The last change never glides: nothing follows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tempo {
    bpm: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    tempo_ramp: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tempo_changes: Vec<TempoChange>,
}

impl Tempo {
    /// `bpm` throughout.
    pub fn new(bpm: f64) -> Self {
        Self::with_changes(bpm, false, Vec::new())
    }

    pub(crate) fn with_changes(
        bpm: f64,
        tempo_ramp: bool,
        tempo_changes: Vec<TempoChange>,
    ) -> Self {
        Self {
            bpm,
            tempo_ramp,
            tempo_changes,
        }
    }

    /// Every change, the start's first, at tick 0.
    pub fn changes(&self) -> impl Iterator<Item = TempoChange> + '_ {
        iter::once(TempoChange {
            tick: 0,
            bpm: self.bpm,
            ramp: self.tempo_ramp,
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

    /// The tempo at `tick`, a ramp's part of the way to the next change.
    pub fn bpm_at(&self, tick: u32) -> f64 {
        let change = self.at(tick);
        match self.changes().find(|c| c.tick > tick) {
            Some(next) if change.ramp => {
                let part = f64::from(tick - change.tick) / f64::from(next.tick - change.tick);
                change.bpm + (next.bpm - change.bpm) * part
            }
            _ => change.bpm,
        }
    }

    /// Whether any change glides to the next.
    pub fn has_ramps(&self) -> bool {
        self.changes().any(|c| c.ramp)
    }

    /// The conversion between ticks and samples at `sample_rate`.
    pub fn map(&self, sample_rate: f32) -> TempoMap {
        let mut segments: Vec<Segment> = Vec::with_capacity(self.tempo_changes.len() + 1);
        let nexts = self.changes().skip(1).map(Some).chain(iter::once(None));
        for (TempoChange { tick, bpm, ramp }, next) in self.changes().zip(nexts) {
            let start = segments.last().map_or(0.0, |s| {
                s.start + s.samples(f64::from(tick - s.tick), sample_rate)
            });
            let slope = match next {
                Some(next) if ramp => (next.bpm - bpm) / f64::from(next.tick - tick),
                _ => 0.0,
            };
            segments.push(Segment {
                tick,
                bpm,
                slope,
                start,
            });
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
        match self.changes().last() {
            Some(change) if change.ramp => Err(SongError::TempoRamp(change.tick)),
            _ => Ok(()),
        }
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
            _ => self.tempo_changes.insert(
                i,
                TempoChange {
                    tick,
                    bpm,
                    ramp: false,
                },
            ),
        }
    }

    /// Makes the change at `tick` glide to the next, or step; `false` (and no change) if
    /// there is no change there, or it is the last and so has nothing to glide to.
    pub(crate) fn set_ramp(&mut self, tick: u32, ramp: bool) -> bool {
        if ramp && tick >= self.last_tick() {
            return false;
        }
        if tick == 0 {
            self.tempo_ramp = ramp;
            return true;
        }
        match self.tempo_changes.iter_mut().find(|c| c.tick == tick) {
            Some(change) => change.ramp = ramp,
            None => return false,
        }
        true
    }

    /// Removes the change after the start at `tick`; `false` if there is none. A change
    /// left last stops gliding.
    pub(crate) fn remove(&mut self, tick: u32) -> bool {
        let before = self.tempo_changes.len();
        self.tempo_changes.retain(|c| c.tick != tick || tick == 0);
        self.settle();
        self.tempo_changes.len() < before
    }

    /// Moves the change after the start at `from` to `to`, free of another, with its tempo
    /// and glide.
    pub(crate) fn move_change(&mut self, from: u32, to: u32) {
        let Some(i) = self.tempo_changes.iter().position(|c| c.tick == from) else {
            return;
        };
        let mut change = self.tempo_changes.remove(i);
        change.tick = to;
        let i = self.tempo_changes.partition_point(|c| c.tick < to);
        self.tempo_changes.insert(i, change);
        self.settle();
    }

    /// The last change stops gliding: nothing follows it.
    fn settle(&mut self) {
        match self.tempo_changes.last_mut() {
            Some(change) => change.ramp = false,
            None => self.tempo_ramp = false,
        }
    }

    /// `len` ticks inserted at `at`: the changes at or after it move on. The start's stays,
    /// so bars inserted at the start play at its tempo. A ramp gliding into `at` holds
    /// its tempo there over the new ticks, then glides on from their end, so the music
    /// either side keeps its tempo.
    pub(crate) fn insert(&mut self, at: u32, len: u32) {
        let held = self.at(at.saturating_sub(1)).ramp.then(|| self.bpm_at(at));
        for change in self.tempo_changes.iter_mut().filter(|c| c.tick >= at) {
            change.tick += len;
        }
        if let Some(bpm) = held {
            let resumes = self.at(at + len).tick != at + len;
            self.set(at, bpm);
            self.set_ramp(at, false);
            if resumes {
                self.set(at + len, bpm);
                self.set_ramp(at + len, true);
            }
        }
    }

    /// Ticks `start..end` deleted from a song `length` long: the changes after them move
    /// back by their length. The changes from `start` to `end`, both included, become one
    /// at `start` with the tempo in effect at `end`, so the music after the cut keeps its
    /// tempo; none is made where nothing follows the cut. A ramp across the cut makes one
    /// too, gliding on from its tempo at `end`; the ramp before the cut then glides to it.
    pub(crate) fn delete(&mut self, start: u32, end: u32, length: u32) {
        let (bpm, ramp) = (self.bpm_at(end), self.at(end).ramp);
        let inside = |tick: u32| (start..=end).contains(&tick);
        let any = self.tempo_changes.iter().any(|c| inside(c.tick));
        self.tempo_changes.retain(|c| !inside(c.tick));
        for change in self.tempo_changes.iter_mut().filter(|c| c.tick > end) {
            change.tick -= end - start;
        }
        if start == 0 {
            self.bpm = bpm;
            self.tempo_ramp = ramp;
        } else if (any || ramp) && end < length {
            self.set(start, bpm);
            self.set_ramp(start, ramp);
        }
        self.settle();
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
    /// BPM a tick: 0 for a step.
    slope: f64,
    start: f64,
}

impl Segment {
    /// `ticks` on from its change, as a length in samples, unrounded: the integral of
    /// 60/BPM, a log under a ramp.
    fn samples(&self, ticks: f64, sample_rate: f32) -> f64 {
        if self.slope == 0.0 {
            return in_samples(ticks, self.bpm, sample_rate);
        }
        per_tick(sample_rate) / self.slope * (self.slope * ticks / self.bpm).ln_1p()
    }

    /// The ticks on from its change that `samples` take: [`Segment::samples`] undone.
    fn ticks(&self, samples: f64, sample_rate: f32) -> f64 {
        if self.slope == 0.0 {
            return samples * self.bpm / per_tick(sample_rate);
        }
        self.bpm / self.slope * (self.slope * samples / per_tick(sample_rate)).exp_m1()
    }
}

impl TempoMap {
    /// The rate it maps at.
    pub(crate) fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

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
        s.start + s.samples(tick - f64::from(s.tick), self.sample_rate)
    }

    /// The tick at `sample`, unrounded: where to draw the playhead, or put a note played.
    pub fn tick(&self, sample: u64) -> f64 {
        let at = sample as f64;
        let s = self.segment(self.segments.partition_point(|s| s.start <= at));
        f64::from(s.tick) + s.ticks(at - s.start, self.sample_rate)
    }

    /// The tempo at `sample`, a ramp's part of the way to the next change.
    pub fn bpm(&self, sample: u64) -> f64 {
        let s = self.segment(self.first_after(sample));
        s.bpm + s.slope * s.ticks(sample as f64 - s.start, self.sample_rate)
    }

    /// Whether the tempo glides at `sample`.
    pub fn ramps(&self, sample: u64) -> bool {
        self.segment(self.first_after(sample)).slope != 0.0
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
            ramp: s.slope != 0.0,
        }
    }

    /// The sample the first change after `sample` falls on, if there is one.
    pub fn next_change(&self, sample: u64) -> Option<u64> {
        let next = self.segments.get(self.first_after(sample))?;
        Some(next.start.round() as u64)
    }

    /// `ticks` as a length in samples at the tempo at `sample`, held, unrounded.
    pub fn length_at(&self, ticks: u32, sample: u64) -> f64 {
        in_samples(f64::from(ticks), self.bpm(sample), self.sample_rate)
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
    ticks * per_tick(sample_rate) / bpm
}

/// Samples a tick takes at 1 BPM.
fn per_tick(sample_rate: f32) -> f64 {
    f64::from(sample_rate) * 60.0 / f64::from(PPQ)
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

    /// 60 BPM gliding to 120 over bar 1, then 120, in 4/4.
    fn ramp() -> Tempo {
        let mut tempo = Tempo::new(60.0);
        tempo.set(4 * PPQ, 120.0);
        assert!(tempo.set_ramp(0, true));
        tempo
    }

    #[test]
    fn a_ramp_times_each_tick_by_the_integral_of_its_tempo() {
        let map = ramp().map(48_000.0);
        // The integral of 60/BPM, summed in a million steps.
        let summed = |tick: u32| {
            let steps = 1_000_000;
            let dt = f64::from(tick) / f64::from(steps);
            let bpm = |t: f64| 60.0 + 60.0 * t / f64::from(4 * PPQ);
            let seconds_a_tick = |t: f64| 60.0 / (bpm(t) * f64::from(PPQ));
            let midpoints = (0..steps).map(|i| seconds_a_tick((f64::from(i) + 0.5) * dt));
            48_000.0 * dt * midpoints.sum::<f64>()
        };
        for tick in [PPQ / 3, PPQ, 2 * PPQ + 7, 4 * PPQ] {
            let at = map.exact_sample(f64::from(tick));
            assert!((at - summed(tick)).abs() < 1e-3, "tick {tick}: {at}");
            assert!((map.tick(at.round() as u64) - f64::from(tick)).abs() < 0.03);
        }
        // Closed: 60 → 120 over 4 beats is 4 · ln 2 seconds.
        let bar_2 = 48_000.0 * 4.0 * 2_f64.ln();
        assert!((map.exact_sample(f64::from(4 * PPQ)) - bar_2).abs() < 1e-6);
        // Then 120 BPM: a beat every 24 000 samples.
        let beat = map.exact_sample(f64::from(5 * PPQ)) - bar_2;
        assert!((beat - 24_000.0).abs() < 1e-6);
        // Halfway in ticks, the tempo is halfway.
        let halfway = map.sample(2 * PPQ);
        assert!((map.bpm(halfway) - 90.0).abs() < 0.01);
        assert!(map.ramps(halfway) && !map.ramps(map.sample(4 * PPQ)));
        assert_eq!(map.bpm(map.sample(4 * PPQ)), 120.0);
    }

    #[test]
    fn a_ramp_down_times_its_ticks_as_one_up_does() {
        // 120 gliding down to 60 over 4 beats also takes 4 · ln 2 seconds.
        let mut down = Tempo::new(120.0);
        down.set(4 * PPQ, 60.0);
        assert!(down.set_ramp(0, true));
        let map = down.map(48_000.0);
        let bar = 48_000.0 * 4.0 * 2_f64.ln();
        assert!((map.exact_sample(f64::from(4 * PPQ)) - bar).abs() < 1e-6);
        // Its first beat, from 120 to 105, takes 4 · ln(120 / 105) seconds.
        let beat = 48_000.0 * 4.0 * (120.0_f64 / 105.0).ln();
        assert!((map.exact_sample(f64::from(PPQ)) - beat).abs() < 1e-6);
        let halfway = map.sample(2 * PPQ);
        assert!((map.bpm(halfway) - 90.0).abs() < 0.01);
        for tick in [PPQ / 3, PPQ, 3 * PPQ + 5] {
            let sample = map.sample(tick);
            assert!(
                (map.tick(sample) - f64::from(tick)).abs() < 0.03,
                "tick {tick}"
            );
        }
    }

    #[test]
    fn a_ramp_between_equal_tempos_is_a_step() {
        // The same samples to the bit.
        let mut level = Tempo::new(100.0);
        level.set(4 * PPQ, 100.0);
        assert!(level.set_ramp(0, true));
        let (level, plain) = (level.map(48_000.0), Tempo::new(100.0).map(48_000.0));
        for tick in [1, PPQ, 4 * PPQ, 9 * PPQ + 7] {
            let tick = f64::from(tick);
            assert_eq!(level.exact_sample(tick), plain.exact_sample(tick));
        }
        assert!(!level.ramps(1_000) && level.bpm(1_000) == 100.0);
    }

    #[test]
    fn a_ramp_late_in_a_long_song_keeps_its_ticks_both_ways() {
        // 20 BPM gliding to 300 over the last billion ticks a song can hold, then 300: a
        // tick's sample is near 10^11, and a sample there is under 0.1 of a tick.
        let mut tempo = Tempo::new(120.0);
        tempo.set(3_000_000_000, 20.0);
        tempo.set(4_000_000_000, 300.0);
        assert!(tempo.set_ramp(3_000_000_000, true));
        let map = tempo.map(48_000.0);
        let ticks = [3_000_000_000, 3_000_000_001, 3_000_123_457, 3_600_000_000];
        for tick in ticks
            .into_iter()
            .chain([3_999_999_999, 4_000_000_000, 4_294_000_000])
        {
            let sample = map.sample(tick);
            let back = map.tick(sample);
            assert!((back - f64::from(tick)).abs() < 0.06, "{tick}: {back}");
            assert!(
                (map.bpm(sample) - tempo.bpm_at(tick)).abs() < 1e-4,
                "{tick}"
            );
        }
    }

    #[test]
    fn bars_inserted_or_deleted_inside_a_ramp_keep_the_tempo_either_side() {
        // 60 BPM gliding to 120 over four bars, then 120.
        let bar = 4 * PPQ;
        let mut ramp = Tempo::new(60.0);
        ramp.set(4 * bar, 120.0);
        assert!(ramp.set_ramp(0, true));
        let old = ramp.map(48_000.0);
        let span = |map: &TempoMap, from: u32, to: u32| {
            map.exact_sample(f64::from(to)) - map.exact_sample(f64::from(from))
        };
        // Bar 2 deleted: the music after the cut starts at 90, as it did, and keeps its
        // timing to the ramp's end and on.
        let mut cut = ramp.clone();
        cut.delete(bar, 2 * bar, 8 * bar);
        let pair = |c: TempoChange| (c.tick, c.bpm, c.ramp);
        let changes: Vec<_> = cut.changes().map(pair).collect();
        assert_eq!(
            changes,
            [(0, 60.0, true), (bar, 90.0, true), (3 * bar, 120.0, false)]
        );
        let new = cut.map(48_000.0);
        let after = span(&old, 2 * bar, 5 * bar) - span(&new, bar, 4 * bar);
        assert!(after.abs() < 1e-6, "{after}");
        // A bar inserted at bar 2 plays at the ramp's 75 there, and the music either side
        // keeps its timing.
        for at in [bar, 0] {
            let mut grown = ramp.clone();
            grown.insert(at, bar);
            let new = grown.map(48_000.0);
            assert_eq!(
                new.exact_sample(f64::from(at)),
                old.exact_sample(f64::from(at))
            );
            let held = span(&new, at, at + bar) - 4.0 * 48_000.0 * 60.0 / ramp.bpm_at(at);
            assert!(held.abs() < 1e-6, "inserted at {at}: {held}");
            let after = span(&old, at, 5 * bar) - span(&new, at + bar, 6 * bar);
            assert!(after.abs() < 1e-6, "inserted at {at}: {after}");
        }
    }

    #[test]
    fn the_last_change_never_glides() {
        let mut tempo = ramp();
        assert!(!tempo.set_ramp(4 * PPQ, true), "nothing to glide to");
        assert_eq!(tempo.check(8 * PPQ), Ok(()));
        // Moved, the ramp goes with its change; the change left last stops gliding.
        tempo.set(2 * PPQ, 90.0);
        assert!(tempo.set_ramp(2 * PPQ, true));
        tempo.move_change(2 * PPQ, PPQ);
        assert!(tempo.at(PPQ).ramp);
        assert!(tempo.remove(4 * PPQ));
        assert!(!tempo.at(PPQ).ramp && tempo.at(0).ramp);
        assert!(tempo.remove(PPQ));
        assert!(!tempo.has_ramps());
        // A file whose last change glides is refused.
        let mut file = ramp();
        file.tempo_changes[0].ramp = true;
        assert_eq!(file.check(8 * PPQ), Err(SongError::TempoRamp(4 * PPQ)));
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
                bpm: 240.0,
                ramp: false,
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
                bpm: 240.0,
                ramp: false,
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
