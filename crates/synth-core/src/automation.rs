//! Automation (beta design §3.3, v0.5 design §4): a track's gain, pan, sends and
//! brightness as lines through points in ticks, and their compiled form in samples, which
//! the engine follows.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::engine::RETURNS;
use crate::mix::{self, SEND_DB_RANGE};
use crate::song::{GAIN_DB_RANGE, PAN_RANGE, SongError};
use crate::tempo::{Tempo, TempoMap};

/// The range of a track's brightness, in octaves: its tone filter's cutoff, moved on every
/// voice of the track.
pub const BRIGHTNESS_RANGE: RangeInclusive<f32> = -4.0..=4.0;

/// What a track's automation can move. A setting with several of its kind (the sends)
/// carries its index, so more kinds join as variants of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Param {
    /// The track's gain, in dB.
    Gain,
    Pan,
    /// Its send to return `n` (from 0, below [`RETURNS`]), in dB.
    Send(u8),
    /// An offset in octaves on its tone filter's cutoff, on every voice.
    Brightness,
}

impl Param {
    /// How many there are: the length of [`Param::ALL`].
    pub const COUNT: usize = 3 + RETURNS;

    pub const ALL: [Param; Param::COUNT] = [
        Param::Gain,
        Param::Pan,
        Param::Send(0),
        Param::Send(1),
        Param::Send(2),
        Param::Send(3),
        Param::Brightness,
    ];

    /// Its place in [`Param::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Param::Gain => 0,
            Param::Pan => 1,
            Param::Send(n) => 2 + n as usize,
            Param::Brightness => 2 + RETURNS,
        }
    }

    /// Its values' range: the fader's, the send knob's, or [`BRIGHTNESS_RANGE`].
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Param::Gain => GAIN_DB_RANGE,
            Param::Pan => PAN_RANGE,
            Param::Send(_) => SEND_DB_RANGE,
            Param::Brightness => BRIGHTNESS_RANGE,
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
        self.bad_point(param.range(), last)
            .map_or(Ok(()), |point| Err(SongError::Automation(param, point)))
    }

    /// The first point not later than the one before, past `last` or outside `range`.
    fn bad_point(&self, range: RangeInclusive<f32>, last: u32) -> Option<Point> {
        let mut before = None;
        for &point in &self.points {
            if before.is_some_and(|b| point.tick <= b)
                || point.tick > last
                || !range.contains(&point.value)
            {
                return Some(point);
            }
            before = Some(point.tick);
        }
        None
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

/// A track's automation: a line for its gain, its pan, each send and its brightness.
/// Files hold it as `automation` only when a line has points, each line only when it has
/// any, and the sends only when one has.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    #[serde(default, skip_serializing_if = "mix::is_default")]
    gain_db: Line,
    #[serde(default, skip_serializing_if = "mix::is_default")]
    pan: Line,
    #[serde(default, skip_serializing_if = "mix::is_default")]
    sends_db: [Line; RETURNS],
    #[serde(default, skip_serializing_if = "mix::is_default")]
    brightness: Line,
}

impl Automation {
    /// `param`'s line.
    pub fn line(&self, param: Param) -> &Line {
        match param {
            Param::Gain => &self.gain_db,
            Param::Pan => &self.pan,
            Param::Send(n) => &self.sends_db[usize::from(n)],
            Param::Brightness => &self.brightness,
        }
    }

    pub(crate) fn line_mut(&mut self, param: Param) -> &mut Line {
        match param {
            Param::Gain => &mut self.gain_db,
            Param::Pan => &mut self.pan,
            Param::Send(n) => &mut self.sends_db[usize::from(n)],
            Param::Brightness => &mut self.brightness,
        }
    }

    /// Whether it has a line beyond the gain's and the pan's, which 0.4 would lose.
    pub(crate) fn needs_version_3(&self) -> bool {
        self.sends_db.iter().any(|l| !l.is_empty()) || !self.brightness.is_empty()
    }

    /// Return `bus`'s send line gone, the later ones moved up a return, as
    /// [`crate::song::Project::remove_return`] moves the sends.
    pub(crate) fn remove_send(&mut self, bus: usize) {
        self.sends_db[bus..].rotate_left(1);
        self.sends_db[RETURNS - 1] = Line::default();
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

    /// Every line in samples, in [`Param::ALL`]'s order.
    pub(crate) fn compile(&self, tempo: &Tempo, map: &TempoMap) -> [Box<[Knot]>; Param::COUNT] {
        Param::ALL.map(|param| self.line(param).compile(tempo, map))
    }
}

/// What the song's buses' automation can move (v0.5 design §4): the master's volume, on a
/// lane of its own. Each is saved under a key of its own ([`BusParam::key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusParam {
    /// The master's gain, in dB.
    MasterGain,
}

impl BusParam {
    /// How many there are: the length of [`BusParam::ALL`].
    pub const COUNT: usize = 1;

    pub const ALL: [BusParam; BusParam::COUNT] = [BusParam::MasterGain];

    /// Its place in [`BusParam::ALL`].
    pub const fn index(self) -> usize {
        match self {
            BusParam::MasterGain => 0,
        }
    }

    /// Its values' range: the master fader's.
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            BusParam::MasterGain => GAIN_DB_RANGE,
        }
    }

    /// Its key in a file.
    pub fn key(self) -> String {
        match self {
            BusParam::MasterGain => "master_gain".to_owned(),
        }
    }

    /// The one saved under `key`, if any.
    pub fn from_key(key: &str) -> Option<BusParam> {
        BusParam::ALL.into_iter().find(|p| p.key() == key)
    }
}

impl Serialize for BusParam {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.key())
    }
}

impl<'de> Deserialize<'de> for BusParam {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        BusParam::from_key(&key)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown bus automation {key:?}")))
    }
}

/// The song's buses' automation: a line for each [`BusParam`] with points. Files hold it as
/// `bus_automation`, a map from each line's key to its points, only when a line has any.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BusAutomation {
    lines: BTreeMap<BusParam, Line>,
}

impl BusAutomation {
    /// `param`'s line: empty where it has no points.
    pub fn line(&self, param: BusParam) -> &Line {
        static EMPTY: Line = Line { points: Vec::new() };
        self.lines.get(&param).unwrap_or(&EMPTY)
    }

    /// Whether `param` follows a line rather than its control.
    pub fn is_automated(&self, param: BusParam) -> bool {
        !self.line(param).is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Edits `param`'s line, dropping it once it has no points, so equal automation is
    /// equal and an empty one saves nothing.
    pub(crate) fn edit<T>(&mut self, param: BusParam, edit: impl FnOnce(&mut Line) -> T) -> T {
        let line = self.lines.entry(param).or_default();
        let out = edit(line);
        if line.is_empty() {
            self.lines.remove(&param);
        }
        out
    }

    /// The last point's tick, 0 without points.
    pub(crate) fn last_tick(&self) -> u32 {
        (self.lines.values())
            .filter_map(|line| line.points.last())
            .map(|p| p.tick)
            .max()
            .unwrap_or(0)
    }

    /// `len` ticks inserted at `at`, in every line ([`Line::insert`]).
    pub(crate) fn insert(&mut self, at: u32, len: u32) {
        self.lines
            .values_mut()
            .for_each(|line| line.insert(at, len));
    }

    /// Ticks `start..end` deleted, from every line ([`Line::delete`]).
    pub(crate) fn delete(&mut self, start: u32, end: u32) {
        self.lines
            .values_mut()
            .for_each(|line| line.delete(start, end));
        self.lines.retain(|_, line| !line.is_empty());
    }

    /// Every line's points in order, in range and at or before `last`; no line saved empty.
    pub(crate) fn check(&self, last: u32) -> Result<(), SongError> {
        for (&param, line) in &self.lines {
            let bad = if line.is_empty() {
                Some(Point {
                    tick: 0,
                    value: f32::NAN,
                })
            } else {
                line.bad_point(param.range(), last)
            };
            if let Some(point) = bad {
                return Err(SongError::BusAutomation(param, point));
            }
        }
        Ok(())
    }

    /// Every line in samples, in [`BusParam::ALL`]'s order.
    pub(crate) fn compile(&self, tempo: &Tempo, map: &TempoMap) -> [Box<[Knot]>; BusParam::COUNT] {
        BusParam::ALL.map(|param| self.line(param).compile(tempo, map))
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
