//! Automation (beta design §3.3): a track's gain and pan as lines through points in
//! ticks, and their compiled form in samples, which the engine follows.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::mix;
use crate::song::{GAIN_DB_RANGE, PAN_RANGE, SongError};
use crate::tempo::{Tempo, TempoMap};

/// What a track's automation can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    /// The track's gain, in dB.
    Gain,
    Pan,
}

impl Param {
    pub const ALL: [Param; 2] = [Param::Gain, Param::Pan];

    /// Its values' range: the fader's.
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Param::Gain => GAIN_DB_RANGE,
            Param::Pan => PAN_RANGE,
        }
    }
}

/// A point on a line: the line passes through `value` at `tick`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub tick: u32,
    pub value: f32,
}

/// One parameter's automation: points, each later than the one before, joined by
/// straight lines in ticks; before the first and after the last, their values hold.
/// Without points the parameter isn't automated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Line {
    points: Vec<Point>,
}

impl Line {
    /// The points, in order.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The line's value at `tick`; `None` without points.
    pub fn value(&self, tick: f64) -> Option<f32> {
        value_at(&self.points, tick)
    }

    /// The point at `tick` set to `value`: the one there, or a new one.
    pub(crate) fn set(&mut self, tick: u32, value: f32) {
        let i = self.points.partition_point(|p| p.tick < tick);
        match self.points.get_mut(i) {
            Some(point) if point.tick == tick => point.value = value,
            _ => self.points.insert(i, Point { tick, value }),
        }
    }

    /// Removes the point at `tick`; `false` if there is none.
    pub(crate) fn remove(&mut self, tick: u32) -> bool {
        let before = self.points.len();
        self.points.retain(|p| p.tick != tick);
        self.points.len() < before
    }

    /// `len` ticks inserted at `at`: the points at or after it move on. Where the line
    /// crosses `at`, a point stays there at its value, so the new ticks hold it and the
    /// music either side keeps its levels.
    fn insert(&mut self, at: u32, len: u32) {
        let i = self.points.partition_point(|p| p.tick < at);
        if i == self.points.len() {
            return;
        }
        let crossing = self.value(f64::from(at)).filter(|_| i > 0);
        for point in &mut self.points[i..] {
            point.tick += len;
        }
        if let Some(value) = crossing {
            self.points.insert(i, Point { tick: at, value });
        }
    }

    /// Ticks `start..end` deleted: the points inside them go, and those at or after `end`
    /// move back by their length. Where the line had points both before `end` and at or
    /// after `start`, a point at `start` takes the value it had at `end`, so what follows
    /// keeps its levels, and the line before the cut leads to it.
    fn delete(&mut self, start: u32, end: u32) {
        let reaches =
            self.points.iter().any(|p| p.tick < end) && self.points.iter().any(|p| p.tick >= start);
        let value = self.value(f64::from(end)).filter(|_| reaches);
        self.points.retain(|p| !(start..end).contains(&p.tick));
        for point in self.points.iter_mut().filter(|p| p.tick >= end) {
            point.tick -= end - start;
        }
        if let Some(value) = value {
            self.set(start, value);
        }
    }

    /// Each point later than the one before, at or before `last`, and in `param`'s
    /// range.
    fn check(&self, param: Param, last: u32) -> Result<(), SongError> {
        let range = param.range();
        let mut before = None;
        for &point in &self.points {
            if before.is_some_and(|b| point.tick <= b)
                || point.tick > last
                || !range.contains(&point.value)
            {
                return Err(SongError::Automation(param, point));
            }
            before = Some(point.tick);
        }
        Ok(())
    }

    /// The line in samples through `map`, the map of `tempo`: a knot at each point, and
    /// one at each tempo change between two, so it runs straight in ticks: between two
    /// knots in samples under a step, and in ticks under a ramp.
    fn compile(&self, tempo: &Tempo, map: &TempoMap) -> Box<[Knot]> {
        let (Some(first), Some(last)) = (self.points.first(), self.points.last()) else {
            return Box::default();
        };
        let changes = tempo.changes().map(|c| c.tick);
        let between = changes.filter(|&t| first.tick < t && t < last.tick);
        let mut ticks: Vec<u32> = self.points.iter().map(|p| p.tick).chain(between).collect();
        ticks.sort_unstable();
        ticks.dedup();
        let knot = |tick| Knot {
            at: map.sample(tick),
            tick: f64::from(tick),
            ramp: tempo.at(tick).ramp,
            value: self.value(f64::from(tick)).expect("a point"),
        };
        ticks.into_iter().map(knot).collect()
    }
}

/// A track's automation: a line for its gain and one for its pan. Files hold it as
/// `automation` only when a line has points, and each line only when it has any.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    #[serde(default, skip_serializing_if = "mix::is_default")]
    gain_db: Line,
    #[serde(default, skip_serializing_if = "mix::is_default")]
    pan: Line,
}

impl Automation {
    /// `param`'s line.
    pub fn line(&self, param: Param) -> &Line {
        match param {
            Param::Gain => &self.gain_db,
            Param::Pan => &self.pan,
        }
    }

    pub(crate) fn line_mut(&mut self, param: Param) -> &mut Line {
        match param {
            Param::Gain => &mut self.gain_db,
            Param::Pan => &mut self.pan,
        }
    }

    /// Whether `param` follows a line rather than the fader.
    pub fn is_automated(&self, param: Param) -> bool {
        !self.line(param).is_empty()
    }

    /// The last point's tick, 0 without points.
    pub(crate) fn last_tick(&self) -> u32 {
        Param::ALL
            .iter()
            .filter_map(|&param| self.line(param).points.last())
            .map(|p| p.tick)
            .max()
            .unwrap_or(0)
    }

    /// `len` ticks inserted at `at`, in every line ([`Line::insert`]).
    pub(crate) fn insert(&mut self, at: u32, len: u32) {
        for param in Param::ALL {
            self.line_mut(param).insert(at, len);
        }
    }

    /// Ticks `start..end` deleted, from every line ([`Line::delete`]).
    pub(crate) fn delete(&mut self, start: u32, end: u32) {
        for param in Param::ALL {
            self.line_mut(param).delete(start, end);
        }
    }

    /// Every line's points in order, in range and at or before `last`.
    pub(crate) fn check(&self, last: u32) -> Result<(), SongError> {
        Param::ALL
            .iter()
            .try_for_each(|&param| self.line(param).check(param, last))
    }

    /// Both lines in samples, the gain's first.
    pub(crate) fn compile(&self, tempo: &Tempo, map: &TempoMap) -> [Box<[Knot]>; 2] {
        Param::ALL.map(|param| self.line(param).compile(tempo, map))
    }
}

/// A line's point in samples, for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Knot {
    pub at: u64,
    pub tick: f64,
    /// Whether the tempo glides from here to the next knot.
    pub ramp: bool,
    pub value: f32,
}

/// The value at sample `at`, which falls on `tick`, of a line through `knots`: each
/// knot's own on its sample, and between two straight in samples, or under a ramp in
/// ticks; `None` without knots.
pub(crate) fn value_at_sample(knots: &[Knot], at: u64, tick: f64) -> Option<f32> {
    let i = knots.partition_point(|k| k.at <= at);
    match (i.checked_sub(1).map(|i| knots[i]), knots.get(i)) {
        (Some(a), Some(b)) => {
            let along = if a.ramp && at > a.at {
                ((tick - a.tick) / (b.tick - a.tick)).clamp(0.0, 1.0)
            } else {
                (at - a.at) as f64 / (b.at - a.at) as f64
            };
            Some(a.value + (b.value - a.value) * along as f32)
        }
        (Some(k), None) | (None, Some(&k)) => Some(k.value),
        (None, None) => None,
    }
}

/// The value at `at` of a line through `points`: straight between two, exactly a point's
/// own at its tick, held before the first and after the last; `None` without points.
fn value_at(points: &[Point], at: f64) -> Option<f32> {
    let i = points.partition_point(|p| f64::from(p.tick) <= at);
    match (i.checked_sub(1).map(|i| points[i]), points.get(i)) {
        (Some(a), Some(b)) => {
            let along = (at - f64::from(a.tick)) / f64::from(b.tick - a.tick);
            Some(a.value + (b.value - a.value) * along as f32)
        }
        (Some(p), None) | (None, Some(&p)) => Some(p.value),
        (None, None) => None,
    }
}
