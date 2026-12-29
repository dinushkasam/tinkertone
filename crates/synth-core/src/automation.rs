//! Automation (beta design §3.3, v0.5 design §4): a track's gain, pan, sends, brightness
//! and effects as lines through points in ticks, and their compiled form in samples, which
//! the engine follows.

mod effects;

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::engine::RETURNS;
use crate::lfo::{self, MAX_LFOS};
use crate::mix::{self, SEND_DB_RANGE};
use crate::song::{GAIN_DB_RANGE, PAN_RANGE, SongError};
use crate::tempo::{Tempo, TempoMap};

pub use effects::{EffectLines, EffectParam, LineScale};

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
    /// Its instrument's LFO `n`'s rate (from 0, below [`MAX_LFOS`]), as a place from 0
    /// (slowest) to 1 along the rate's travel ([`lfo::rate_at`]).
    LfoRate(u8),
    /// LFO `n`'s depth, as a share from 0 (none) to 1 of its target's most
    /// ([`lfo::depth_at`]).
    LfoDepth(u8),
    /// One of its effects' settings: its EQ's, its compressor's or its rotary speaker's,
    /// the first [`EffectParam::TRACK`] of [`EffectParam::ALL`].
    Effect(EffectParam),
}

impl Param {
    /// How many there are: the length of [`Param::ALL`].
    pub const COUNT: usize = 3 + RETURNS + 2 * MAX_LFOS + EffectParam::TRACK;

    pub const ALL: [Param; Param::COUNT] = {
        let mut all = [Param::Gain; Param::COUNT];
        all[1] = Param::Pan;
        let mut n = 0;
        while n < RETURNS {
            all[2 + n] = Param::Send(n as u8);
            n += 1;
        }
        all[2 + RETURNS] = Param::Brightness;
        let mut n = 0;
        while n < MAX_LFOS {
            all[3 + RETURNS + 2 * n] = Param::LfoRate(n as u8);
            all[4 + RETURNS + 2 * n] = Param::LfoDepth(n as u8);
            n += 1;
        }
        let mut e = 0;
        while e < EffectParam::TRACK {
            all[3 + RETURNS + 2 * MAX_LFOS + e] = Param::Effect(EffectParam::ALL[e]);
            e += 1;
        }
        all
    };

    /// Its place in [`Param::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Param::Gain => 0,
            Param::Pan => 1,
            Param::Send(n) => 2 + n as usize,
            Param::Brightness => 2 + RETURNS,
            Param::LfoRate(n) => 3 + RETURNS + 2 * n as usize,
            Param::LfoDepth(n) => 4 + RETURNS + 2 * n as usize,
            Param::Effect(e) => 3 + RETURNS + 2 * MAX_LFOS + e.index(),
        }
    }

    /// Its line's range: the fader's, the send knob's, [`BRIGHTNESS_RANGE`], or the
    /// effect setting's ([`EffectParam::range`]).
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Param::Gain => GAIN_DB_RANGE,
            Param::Pan => PAN_RANGE,
            Param::Send(_) => SEND_DB_RANGE,
            Param::Brightness => BRIGHTNESS_RANGE,
            Param::LfoRate(_) | Param::LfoDepth(_) => 0.0..=1.0,
            Param::Effect(e) => e.range(),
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

/// A track's automation: a line for its gain, its pan, each send, its brightness and each
/// of its effects' settings. Files hold it as `automation` only when a line has points,
/// each line only when it has any, and the sends and the effects only when one has.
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
    /// Each LFO's rate and depth, in [`Param::LfoRate`]'s and [`Param::LfoDepth`]'s places;
    /// written whole, only when one has points.
    #[serde(default, skip_serializing_if = "mix::is_default")]
    lfo_rates: [Line; MAX_LFOS],
    #[serde(default, skip_serializing_if = "mix::is_default")]
    lfo_depths: [Line; MAX_LFOS],
    #[serde(default, skip_serializing_if = "EffectLines::is_empty")]
    effects: EffectLines,
}

impl Automation {
    /// `param`'s line.
    pub fn line(&self, param: Param) -> &Line {
        match param {
            Param::Gain => &self.gain_db,
            Param::Pan => &self.pan,
            Param::Send(n) => &self.sends_db[usize::from(n)],
            Param::Brightness => &self.brightness,
            Param::LfoRate(n) => &self.lfo_rates[usize::from(n)],
            Param::LfoDepth(n) => &self.lfo_depths[usize::from(n)],
            Param::Effect(e) => self.effects.line(e),
        }
    }

    pub(crate) fn line_mut(&mut self, param: Param) -> &mut Line {
        match param {
            Param::Gain => &mut self.gain_db,
            Param::Pan => &mut self.pan,
            Param::Send(n) => &mut self.sends_db[usize::from(n)],
            Param::Brightness => &mut self.brightness,
            Param::LfoRate(n) => &mut self.lfo_rates[usize::from(n)],
            Param::LfoDepth(n) => &mut self.lfo_depths[usize::from(n)],
            Param::Effect(e) => self.effects.line_mut(e),
        }
    }

    /// Whether it has a line beyond the gain's and the pan's, which 0.4 would lose.
    pub(crate) fn needs_version_3(&self) -> bool {
        let lines = self
            .sends_db
            .iter()
            .chain(&self.lfo_rates)
            .chain(&self.lfo_depths);
        lines.chain([&self.brightness]).any(|l| !l.is_empty()) || !self.effects.is_empty()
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
        // Only a track's own effects: no reverb or delay setting.
        if let Some(e) = (self.effects.automated()).find(|e| e.index() >= EffectParam::TRACK) {
            let point = self.effects.line(e).points[0];
            return Err(SongError::Automation(Param::Effect(e), point));
        }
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
/// lane of its own, the master's effects' settings, and each return's. Each is saved under
/// a key of its own ([`BusParam::key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusParam {
    /// The master's gain, in dB.
    MasterGain,
    /// One of the master's effects' settings: its EQ's or its compressor's, the first
    /// [`EffectParam::MASTER`] of [`EffectParam::ALL`].
    Master(EffectParam),
    /// Return `n`'s (from 0, below [`RETURNS`]) effect setting: its reverb's decay, damping
    /// or width ([`EffectParam::REVERB`]), or its delay's feedback or high cut
    /// ([`EffectParam::DELAY`]), as the return is.
    Return(u8, EffectParam),
}

impl BusParam {
    /// The effect settings a return can have lanes for: the reverb's, then the delay's.
    const RETURN_EFFECTS: usize = EffectParam::COUNT - EffectParam::TRACK;

    /// How many there are: the length of [`BusParam::ALL`].
    pub const COUNT: usize = 1 + EffectParam::MASTER + RETURNS * BusParam::RETURN_EFFECTS;

    pub const ALL: [BusParam; BusParam::COUNT] = {
        let mut all = [BusParam::MasterGain; BusParam::COUNT];
        let mut e = 0;
        while e < EffectParam::MASTER {
            all[1 + e] = BusParam::Master(EffectParam::ALL[e]);
            e += 1;
        }
        let mut n = 0;
        while n < RETURNS {
            let mut e = 0;
            while e < BusParam::RETURN_EFFECTS {
                let effect = EffectParam::ALL[EffectParam::TRACK + e];
                all[1 + EffectParam::MASTER + n * BusParam::RETURN_EFFECTS + e] =
                    BusParam::Return(n as u8, effect);
                e += 1;
            }
            n += 1;
        }
        all
    };

    /// Its place in [`BusParam::ALL`].
    pub const fn index(self) -> usize {
        match self {
            BusParam::MasterGain => 0,
            BusParam::Master(e) => 1 + e.index(),
            BusParam::Return(n, e) => {
                1 + EffectParam::MASTER
                    + n as usize * BusParam::RETURN_EFFECTS
                    + (e.index() - EffectParam::TRACK)
            }
        }
    }

    /// Its line's range: the master fader's, or the effect setting's
    /// ([`EffectParam::range`]).
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            BusParam::MasterGain => GAIN_DB_RANGE,
            BusParam::Master(e) | BusParam::Return(_, e) => e.range(),
        }
    }

    /// Its key in a file: "master_gain", "master_peak_db", "return3_decay_s".
    pub fn key(self) -> String {
        match self {
            BusParam::MasterGain => "master_gain".to_owned(),
            BusParam::Master(e) => format!("master_{}", e.key()),
            BusParam::Return(n, e) => format!("return{}_{}", n + 1, e.key()),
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

    /// Return `bus`'s lines gone, the later returns' moved up a return, as
    /// [`crate::song::Project::remove_return`] moves the returns.
    pub(crate) fn remove_return(&mut self, bus: usize) {
        let lines = std::mem::take(&mut self.lines);
        self.lines = (lines.into_iter())
            .filter_map(|(param, line)| match param {
                BusParam::Return(n, e) if usize::from(n) > bus => {
                    Some((BusParam::Return(n - 1, e), line))
                }
                BusParam::Return(n, _) if usize::from(n) == bus => None,
                _ => Some((param, line)),
            })
            .collect();
    }

    /// The params with lines, in order.
    pub fn automated(&self) -> impl Iterator<Item = BusParam> + '_ {
        self.lines.keys().copied()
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

/// Cycles a second of an LFO in Hz whose rate line is at `place`.
fn rate_hz(place: f32) -> f64 {
    lfo::rate_at(place, lfo::LfoRate::Hz(1.0)).hz(0.0)
}

/// Cycles a quarter note of an LFO in Tempo whose rate line is at `place`.
fn rate_per_quarter(place: f32) -> f64 {
    let rate = lfo::rate_at(place, lfo::LfoRate::Note(1.0));
    rate.per_quarter().expect("a note value")
}

/// Cycles a second, or a quarter note, of an LFO in Hz, or in Tempo, whose rate line is at
/// `place`: [`LfoRate::hz`](lfo::LfoRate) and its quarter notes' kin.
pub(crate) fn rate_of(place: f32, hz: bool) -> f64 {
    if hz {
        rate_hz(place)
    } else {
        rate_per_quarter(place)
    }
}

/// A rate line's cycles from the song's start to each of its knots, for an LFO following
/// the beat (T25.6): the integral of its rate over the song's seconds, as an LFO in Hz
/// counts them, and over its quarter notes, as one in Tempo does. So the LFO's position
/// anywhere in the song, and after a seek, is the one it reaches playing from the start.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RateCycles {
    hz: Box<[f64]>,
    quarters: Box<[f64]>,
}

/// Simpson's steps between two knots for [`RateCycles::new`], and from a knot to a sample
/// after a jump.
const KNOT_STEPS: u32 = 256;
const JUMP_STEPS: u32 = 32;

impl RateCycles {
    /// The cycles at each of `knots`, a rate line's, timed by `map`.
    pub(crate) fn new(knots: &[Knot], map: &TempoMap) -> Self {
        let Some(first) = knots.first() else {
            return Self::default();
        };
        let rate = f64::from(map.sample_rate());
        let (mut hz, mut quarters) = (Vec::with_capacity(knots.len()), Vec::new());
        hz.push(rate_hz(first.value) * first.at as f64 / rate);
        quarters.push(rate_per_quarter(first.value) * first.tick / f64::from(crate::song::PPQ));
        for pair in knots.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            hz.push(hz[hz.len() - 1] + hz_between(knots, map, a, b.at, KNOT_STEPS));
            quarters.push(quarters[quarters.len() - 1] + quarters_between(a, b, b.tick));
        }
        Self {
            hz: hz.into_boxed_slice(),
            quarters: quarters.into_boxed_slice(),
        }
    }

    /// The cycles at `sample`, on `tick`, of the line through `knots`, for an LFO in Hz, or
    /// in Tempo; `None` without knots.
    pub(crate) fn at(
        &self,
        knots: &[Knot],
        map: &TempoMap,
        hz: bool,
        sample: u64,
        tick: f64,
    ) -> Option<f64> {
        let first = knots.first()?;
        let rate = f64::from(map.sample_rate());
        let ppq = f64::from(crate::song::PPQ);
        let i = knots.partition_point(|k| k.at <= sample);
        let Some(a) = i.checked_sub(1).map(|i| knots[i]) else {
            // Before the first knot, its rate holds from the start.
            return Some(if hz {
                rate_hz(first.value) * sample as f64 / rate
            } else {
                rate_per_quarter(first.value) * tick / ppq
            });
        };
        let base = if hz {
            self.hz[i - 1]
        } else {
            self.quarters[i - 1]
        };
        Some(
            base + match knots.get(i) {
                // After the last, its rate holds.
                None if hz => rate_hz(a.value) * (sample - a.at) as f64 / rate,
                None => rate_per_quarter(a.value) * (tick - a.tick) / ppq,
                Some(_) if hz => hz_between(knots, map, a, sample, JUMP_STEPS),
                Some(&b) => quarters_between(a, b, tick),
            },
        )
    }
}

/// An LFO in Hz's cycles from knot `a` to `to`, a sample before the next knot, of a rate
/// line through `knots`: Simpson's rule over `steps` steps, the line read at each step's
/// nearest sample as the engine reads it.
fn hz_between(knots: &[Knot], map: &TempoMap, a: Knot, to: u64, steps: u32) -> f64 {
    if to <= a.at {
        return 0.0;
    }
    let h = (to - a.at) as f64 / f64::from(steps);
    let f = |j: u32| {
        let sample = (a.at as f64 + h * f64::from(j)).round() as u64;
        let place = value_at_sample(knots, sample, map.tick(sample)).unwrap_or(a.value);
        rate_hz(place)
    };
    let inner: f64 = (1..steps)
        .map(|j| if j % 2 == 1 { 4.0 } else { 2.0 } * f(j))
        .sum();
    (f(0) + inner + f(steps)) * h / 3.0 / f64::from(map.sample_rate())
}

/// An LFO in Tempo's cycles from knot `a` to `tick`, before knot `b`: the line runs
/// straight in ticks between two knots, and its rate, `64^place / 4` cycles a quarter note,
/// integrates exactly.
fn quarters_between(a: Knot, b: Knot, tick: f64) -> f64 {
    let ppq = f64::from(crate::song::PPQ);
    let span = b.tick - a.tick;
    let slope = f64::from(b.value - a.value) / span;
    let ln = (1.0 / f64::from(*lfo::LFO_NOTE_RANGE.start())).ln();
    let ticks = (tick - a.tick).max(0.0);
    let start = rate_per_quarter(a.value);
    if (slope * ln * ticks).abs() < 1e-9 {
        return start * ticks / ppq;
    }
    let end = start * (slope * ln * ticks).exp();
    (end - start) / (slope * ln) / ppq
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
