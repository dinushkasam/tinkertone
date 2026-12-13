//! Envelopes: curves over time that shape a note, with an optional sustain point or loop
//! that holds them while the note is held. See design §4.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::curve::{Curve, Domain, HandleSide, InterpKind};

/// Longest envelope, in seconds.
pub const MAX_ENVELOPE_SECONDS: f32 = 30.0;
/// Baked envelopes are sampled at this rate (1 ms steps).
pub const ENVELOPE_RATE: f32 = 1000.0;
/// Below this level at the release point, a level envelope's release fades linearly
/// instead of scaling the curve (design §4).
pub const MIN_SCALED_LEVEL: f32 = 0.001;

impl Domain {
    /// Level over time (amp, noise): 0..1.
    pub const LEVEL: Domain = Domain::envelope(0.0, 1.0);
    /// Pitch offset over time: ±48 semitones.
    pub const PITCH: Domain = Domain::envelope(-48.0, 48.0);
    /// Morph position over time: 0 is the first wave keyframe, 1 the last.
    pub const MORPH: Domain = Domain::envelope(0.0, 1.0);

    /// An envelope domain: time from 0 up to [`MAX_ENVELOPE_SECONDS`], the last point
    /// setting the length.
    pub const fn envelope(y_min: f32, y_max: f32) -> Domain {
        Domain {
            x_min: 0.0,
            x_max: MAX_ENVELOPE_SECONDS,
            y_min,
            y_max,
            fixed_end: false,
        }
    }
}

/// Where an envelope holds while its note is held. Indices are point indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sustain {
    /// Stop at this point until note-off.
    Point(usize),
    /// Repeat from the first point to the second until note-off.
    Loop(usize, usize),
}

impl Sustain {
    /// The same sustain after a point was inserted at index `at`.
    fn after_insert(self, at: usize) -> Sustain {
        let shift = |i: usize| if i >= at { i + 1 } else { i };
        match self {
            Sustain::Point(i) => Sustain::Point(shift(i)),
            Sustain::Loop(a, b) => Sustain::Loop(shift(a), shift(b)),
        }
    }

    /// The same sustain after point `removed` was deleted, or `None` if it used that point.
    fn after_remove(self, removed: usize) -> Option<Sustain> {
        let shift = |i: usize| if i > removed { i - 1 } else { i };
        match self {
            Sustain::Point(i) if i == removed => None,
            Sustain::Loop(a, b) if a == removed || b == removed => None,
            Sustain::Point(i) => Some(Sustain::Point(shift(i))),
            Sustain::Loop(a, b) => Some(Sustain::Loop(shift(a), shift(b))),
        }
    }
}

/// A curve over time with an optional sustain.
///
/// Edits go through the envelope so the sustain stays on the same points: inserting a
/// point shifts it, removing one of its points clears it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawEnvelope")]
pub struct Envelope {
    curve: Curve,
    sustain: Option<Sustain>,
}

#[derive(Deserialize)]
struct RawEnvelope {
    curve: Curve,
    sustain: Option<Sustain>,
}

impl TryFrom<RawEnvelope> for Envelope {
    type Error = EnvelopeError;

    fn try_from(raw: RawEnvelope) -> Result<Self, EnvelopeError> {
        Envelope::new(raw.curve, raw.sustain)
    }
}

/// Why a sustain does not fit its curve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvelopeError {
    SustainOutOfRange { index: usize, points: usize },
    LoopBackwards { start: usize, end: usize },
}

impl fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SustainOutOfRange { index, points } => {
                write!(
                    f,
                    "sustain point {index} does not exist in a curve of {points} points"
                )
            }
            Self::LoopBackwards { start, end } => {
                write!(
                    f,
                    "a sustain loop must start before it ends (got {start} to {end})"
                )
            }
        }
    }
}

impl std::error::Error for EnvelopeError {}

impl Envelope {
    pub fn new(curve: Curve, sustain: Option<Sustain>) -> Result<Self, EnvelopeError> {
        let mut envelope = Envelope {
            curve,
            sustain: None,
        };
        envelope.set_sustain(sustain)?;
        Ok(envelope)
    }

    pub fn curve(&self) -> &Curve {
        &self.curve
    }

    pub fn sustain(&self) -> Option<Sustain> {
        self.sustain
    }

    /// Sets or clears the sustain; refuses indices outside the curve and backward loops.
    pub fn set_sustain(&mut self, sustain: Option<Sustain>) -> Result<(), EnvelopeError> {
        let points = self.curve.points().len();
        let check = |index: usize| {
            if index < points {
                Ok(())
            } else {
                Err(EnvelopeError::SustainOutOfRange { index, points })
            }
        };
        match sustain {
            Some(Sustain::Point(i)) => check(i)?,
            Some(Sustain::Loop(start, end)) => {
                check(start)?;
                check(end)?;
                if start >= end {
                    return Err(EnvelopeError::LoopBackwards { start, end });
                }
            }
            None => {}
        }
        self.sustain = sustain;
        Ok(())
    }

    /// [`Curve::insert_point`], keeping the sustain on its points.
    pub fn insert_point(&mut self, domain: &Domain, x: f32, y: f32) -> Option<usize> {
        let at = self.curve.insert_point(domain, x, y)?;
        self.sustain = self.sustain.map(|s| s.after_insert(at));
        Some(at)
    }

    /// [`Curve::remove_point`]; removing a point of the sustain clears the sustain.
    pub fn remove_point(&mut self, i: usize) -> bool {
        let removed = self.curve.remove_point(i);
        if removed {
            self.sustain = self.sustain.and_then(|s| s.after_remove(i));
        }
        removed
    }

    pub fn move_point(&mut self, domain: &Domain, i: usize, x: f32, y: f32) {
        self.curve.move_point(domain, i, x, y);
    }

    pub fn set_interp_kind(&mut self, seg: usize, kind: InterpKind) {
        self.curve.set_interp_kind(seg, kind);
    }

    pub fn move_handle(&mut self, domain: &Domain, seg: usize, side: HandleSide, x: f32, y: f32) {
        self.curve.move_handle(domain, seg, side, x, y);
    }
}

/// A sustain in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BakedSustain {
    /// The sustain point's time, and its own value, which a held note holds: at that time
    /// the curve may jump to a neighbour's value, or fall between two samples.
    Point {
        time: f32,
        value: f32,
    },
    Loop(f32, f32),
}

impl BakedSustain {
    /// Where the curve continues after note-off: the sustain point, or the loop's end.
    pub fn release_time(self) -> f32 {
        match self {
            BakedSustain::Point { time, .. } | BakedSustain::Loop(_, time) => time,
        }
    }
}

/// Where a held note stops or wraps (a sustain point, or a loop's end) on a jump in the
/// curve: the last sample before it, its value, the stop's time, and the curve's value
/// arriving there from the left. The sample at the stop holds the value after the jump,
/// so reading toward it would ramp into a value a held note never reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LeadIn {
    from: f32,
    value: f32,
    stop: f32,
    arriving: f32,
}

/// An envelope sampled at [`ENVELOPE_RATE`], read with linear interpolation.
#[derive(Clone, Debug, PartialEq)]
pub struct BakedEnvelope {
    values: Box<[f32]>,
    end: f32,
    sustain: Option<BakedSustain>,
    /// Into a stop on a jump, which a held note reads instead of the samples.
    lead_in: Option<LeadIn>,
    /// Seconds to where a held note settles, and to where the curve first comes within
    /// 3 dB of the level there: see [`BakedEnvelope::settle`] and [`BakedEnvelope::onset`].
    settle: f32,
    onset: f32,
}

impl BakedEnvelope {
    pub fn bake(envelope: &Envelope) -> Self {
        let points = envelope.curve.points();
        let end = points[points.len() - 1].x;
        let samples = (end * ENVELOPE_RATE).ceil() as usize + 1;
        let values: Box<[f32]> = (0..samples)
            .map(|k| envelope.curve.eval(k as f32 / ENVELOPE_RATE))
            .collect();
        let sustain = envelope.sustain.map(|s| match s {
            Sustain::Point(i) => BakedSustain::Point {
                time: points[i].x,
                value: points[i].y,
            },
            Sustain::Loop(a, b) => BakedSustain::Loop(points[a].x, points[b].x),
        });
        let lead_in = match sustain {
            Some(BakedSustain::Point { time, .. }) => Some(time),
            // A loop of no length holds at its point, reading what is there.
            Some(BakedSustain::Loop(a, b)) if b > a => Some(b),
            _ => None,
        }
        .and_then(|stop| {
            let curve = &envelope.curve;
            let arriving = curve.arriving(stop);
            if stop <= 0.0 || arriving == curve.eval(stop) {
                return None;
            }
            // The last sample strictly before the stop.
            let mut i = ((stop * ENVELOPE_RATE).ceil() as usize).min(samples) - 1;
            while i > 0 && i as f32 / ENVELOPE_RATE >= stop {
                i -= 1;
            }
            Some(LeadIn {
                from: i as f32 / ENVELOPE_RATE,
                value: values[i],
                stop,
                arriving,
            })
        });
        let index = |t: f32| ((t * ENVELOPE_RATE).round() as usize).min(samples - 1);
        // A held note's level: the sustain point's, the loop's mean, or the peak's.
        let (settle, level) = match sustain {
            Some(BakedSustain::Point { time, value }) => (time, value),
            Some(BakedSustain::Loop(a, b)) => {
                let held = &values[index(a)..=index(b)];
                (a, held.iter().sum::<f32>() / held.len() as f32)
            }
            None => (values.iter().enumerate()).fold((0.0, f32::MIN), |(t, peak), (i, &v)| {
                if v > peak {
                    (i as f32 / ENVELOPE_RATE, v)
                } else {
                    (t, peak)
                }
            }),
        };
        let near = level * 10.0_f32.powf(-3.0 / 20.0);
        let onset = match values.iter().position(|&v| v >= near) {
            Some(0) | None => 0.0,
            // Where the straight line between the samples either side crosses it.
            Some(i) => {
                let (a, b) = (values[i - 1], values[i]);
                (i as f32 - (b - near) / (b - a)) / ENVELOPE_RATE
            }
        };
        Self {
            values,
            end,
            sustain,
            lead_in,
            settle,
            onset,
        }
    }

    /// Length in seconds: the last point's time.
    pub fn end(&self) -> f32 {
        self.end
    }

    pub fn sustain(&self) -> Option<BakedSustain> {
        self.sustain
    }

    /// Seconds to where a held note settles: its sustain point, its loop's start, or
    /// without a sustain its peak.
    pub fn settle(&self) -> f32 {
        self.settle
    }

    /// Seconds to the curve's onset: where it first comes within 3 dB of a held note's
    /// level, which is the sustain point's, the loop's mean, or without a sustain the peak.
    pub fn onset(&self) -> f32 {
        self.onset
    }

    /// The lowest value a clock can read before a level release scales it: the lowest
    /// sample, or a held sustain point's own value or the value arriving at a held
    /// note's stop if that is lower.
    pub fn lowest(&self) -> f32 {
        let held = match self.sustain {
            Some(BakedSustain::Point { value, .. }) => value,
            _ => f32::INFINITY,
        };
        let arriving = self.lead_in.map_or(f32::INFINITY, |l| l.arriving);
        self.values
            .iter()
            .fold(held.min(arriving), |m, &v| m.min(v))
    }

    /// The curve at `t` seconds (clamped to the envelope's span).
    pub fn value_at(&self, t: f32) -> f32 {
        let last = self.values.len() - 1;
        // The last sample holds the last point's value, also when the curve ends between
        // two samples; interpolating towards it would land short at `end`.
        if last == 0 || t >= self.end {
            return self.values[last];
        }
        let pos = (t.max(0.0) * ENVELOPE_RATE).min(last as f32);
        let i = (pos as usize).min(last - 1);
        let frac = pos - i as f32;
        self.values[i] + frac * (self.values[i + 1] - self.values[i])
    }
}

/// How an envelope reads its curve after note-off.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Release {
    /// The key is still down.
    Held,
    /// After note-off, unchanged: pitch and morph, and every one-shot (no sustain).
    Following,
    /// After note-off, scaled so the release starts at the level reached (amp, noise).
    Scaled(f32),
    /// After note-off from a release point below [`MIN_SCALED_LEVEL`]: a straight fade
    /// from the level reached to 0 over the release section.
    Fading { from: f32, start: f32, len: f32 },
}

/// One envelope's clock for one note (design §4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeClock {
    /// Seconds into the curve. f64, so tens of thousands of small steps add up exactly
    /// enough to land on the curve's points.
    t: f64,
    release: Release,
}

impl EnvelopeClock {
    pub const START: EnvelopeClock = EnvelopeClock {
        t: 0.0,
        release: Release::Held,
    };

    /// Seconds into the curve.
    pub fn time(&self) -> f32 {
        self.t as f32
    }

    pub fn value(&self, envelope: &BakedEnvelope) -> f32 {
        let mut t = self.t as f32;
        // Round a loop ending where the curve ends, between two samples, a time a hair
        // under its end can round onto it, where the bake reads the last sample, past the
        // end: the line nearing it instead. On a sample, that sample is the line's end. A
        // stop elsewhere can't: the clock lands on one within a microsecond of it, more
        // than an f32 rounds away below 30 s, and round a loop ending before the curve's
        // end the samples are continuous. A loop of no length holds at its point, reading
        // what is there.
        if let (Release::Held, Some(BakedSustain::Loop(a, b))) = (self.release, envelope.sustain)
            && b > a
            && t >= envelope.end
            && envelope.end * ENVELOPE_RATE < (envelope.values.len() - 1) as f32
        {
            t = envelope.end.next_down();
        }
        let held = self.release == Release::Held;
        // Into a stop on a jump: toward the value arriving there, not past the jump.
        let lead_in =
            (envelope.lead_in).filter(|l| held && t >= l.from && self.t < f64::from(l.stop));
        let curve = match (self.release, envelope.sustain) {
            // Stopped on the sustain point: exactly that point's value.
            (Release::Held, Some(BakedSustain::Point { time, value }))
                if self.t == f64::from(time) =>
            {
                value
            }
            _ => match lead_in {
                Some(l) => l.value + (t - l.from) / (l.stop - l.from) * (l.arriving - l.value),
                None => envelope.value_at(t),
            },
        };
        match self.release {
            Release::Held | Release::Following => curve,
            Release::Scaled(scale) => (scale * curve).clamp(0.0, 1.0),
            Release::Fading { from, start, len } if len > 0.0 => {
                from * (1.0 - (t - start) / len).clamp(0.0, 1.0)
            }
            Release::Fading { .. } => 0.0,
        }
    }

    /// Moves the clock `dt` seconds on. While the key is held it stops at a sustain point
    /// and wraps inside a sustain loop; otherwise it runs to the end and stays there.
    /// Arriving within a microsecond of a stop counts as arriving, so time steps that
    /// should land on it do despite rounding.
    pub fn advance(&mut self, envelope: &BakedEnvelope, dt: f32) {
        const ARRIVED: f64 = 1e-6;
        let t = self.t + f64::from(dt);
        let stop_at = |stop: f32| {
            let stop = f64::from(stop);
            if t >= stop - ARRIVED { stop } else { t }
        };
        self.t = match (self.release, envelope.sustain) {
            (Release::Held, Some(BakedSustain::Point { time: x, .. })) => {
                if self.t < f64::from(x) {
                    stop_at(x)
                } else {
                    self.t
                }
            }
            (Release::Held, Some(BakedSustain::Loop(a, b))) => {
                let (a, b) = (f64::from(a), f64::from(b));
                if t < b {
                    t
                } else if b > a {
                    a + (t - b) % (b - a)
                } else {
                    // A zero-length loop holds at its point.
                    a
                }
            }
            _ => stop_at(envelope.end),
        };
    }

    /// Note-off. The clock jumps to the release time (the sustain point, or the loop's
    /// end) and runs on from there. A level envelope (amp, noise) releases from the level
    /// it reached. Without a sustain the envelope is a one-shot and runs on unchanged; its
    /// clock still counts as released, so a sustain that a live edit adds later cannot
    /// hold the note.
    pub fn release(&mut self, envelope: &BakedEnvelope, level: bool) {
        if self.release != Release::Held {
            return;
        }
        let Some(sustain) = envelope.sustain else {
            self.release = Release::Following;
            return;
        };
        let x = sustain.release_time();
        self.release = if level {
            let reached = self.value(envelope);
            let at_release = envelope.value_at(x);
            if at_release >= MIN_SCALED_LEVEL {
                Release::Scaled(reached / at_release)
            } else {
                Release::Fading {
                    from: reached,
                    start: x,
                    len: envelope.end - x,
                }
            }
        } else {
            Release::Following
        };
        self.t = self.t.max(f64::from(x));
    }

    /// Whether the envelope has run its course: at its end, and not held there by a
    /// sustain.
    pub fn finished(&self, envelope: &BakedEnvelope) -> bool {
        self.t >= f64::from(envelope.end)
            && (self.release != Release::Held || envelope.sustain.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::{Interp, Point};

    /// 1 ms steps, the clock's resolution in these tests.
    const STEP: f32 = 0.001;

    fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
        let curve = Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear; points.len() - 1],
        )
        .unwrap();
        Envelope::new(curve, sustain).unwrap()
    }

    /// Runs `clock` for `seconds` in 1 ms steps.
    fn run(clock: &mut EnvelopeClock, env: &BakedEnvelope, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as usize {
            clock.advance(env, STEP);
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Attack to 1 in 10 ms, decay to 0.5 at 100 ms, sustain there, release to 0 at 300 ms.
    fn adsr() -> BakedEnvelope {
        BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.01, 1.0), (0.1, 0.5), (0.3, 0.0)],
            Some(Sustain::Point(2)),
        ))
    }

    #[test]
    fn the_bake_samples_every_millisecond_and_interpolates() {
        let env = adsr();
        assert_eq!(env.end(), 0.3);
        assert!(close(env.value_at(0.005), 0.5));
        assert!(close(env.value_at(0.0055), 0.55));
        assert!(close(env.value_at(0.2), 0.25));
        assert_eq!(env.value_at(5.0), 0.0);
        assert_eq!(
            env.sustain(),
            Some(BakedSustain::Point {
                time: 0.1,
                value: 0.5
            })
        );
    }

    /// The highest value `env` reads held for `seconds`, a 48 kHz sample at a time, and
    /// the clock where it is then.
    fn held_at_48k(env: &BakedEnvelope, seconds: f32) -> (f32, EnvelopeClock) {
        let mut clock = EnvelopeClock::START;
        let mut highest = f32::MIN;
        for _ in 0..(seconds * 48_000.0) as usize {
            highest = highest.max(clock.value(env));
            clock.advance(env, 1.0 / 48_000.0);
        }
        (highest, clock)
    }

    #[test]
    fn a_held_note_eases_into_a_sustain_point_on_a_jump_and_its_release_jumps() {
        // A sustain point at 1 s, 0.4, with a release point at the same time, at 1: the
        // bake's sample at 1 s is 1.
        let env = BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.005, 0.4), (1.0, 0.4), (1.0, 1.0), (1.1, 0.0)],
            Some(Sustain::Point(2)),
        ));
        let (highest, held) = held_at_48k(&env, 1.5);
        assert_eq!(highest, 0.4, "never toward the 1 past the jump");
        assert_eq!(held.value(&env), 0.4);
        // Let go, a pitch or morph envelope jumps to 1 as drawn and falls from there.
        let mut following = held;
        following.release(&env, false);
        assert_eq!(following.value(&env), 1.0);
        following.advance(&env, 0.05);
        assert!(close(following.value(&env), 0.5));
        // A level releases from the 0.4 it reached, scaled by the curve as ever.
        let mut level = held;
        level.release(&env, true);
        assert_eq!(level.value(&env), 0.4);
    }

    #[test]
    fn a_held_note_eases_into_a_loops_end_on_a_jump_and_its_release_jumps() {
        // A loop from 0.5 s to 1 s holding 0.2, up to 1 only at its end.
        let points = [(0.0, 0.0), (0.5, 0.2), (1.0, 1.0), (1.2, 0.0)];
        let curve = Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear, Interp::Hold, Interp::Linear],
        )
        .unwrap();
        let env = BakedEnvelope::bake(&Envelope::new(curve, Some(Sustain::Loop(1, 2))).unwrap());
        let (highest, mut held) = held_at_48k(&env, 3.2);
        assert_eq!(
            highest, 0.2,
            "never toward the 1 past the jump, pass after pass"
        );
        held.release(&env, false);
        assert_eq!(held.value(&env), 1.0);
        assert_eq!(env.lowest(), 0.0);
    }

    #[test]
    fn a_held_note_round_a_loop_ending_off_the_grid_at_the_curves_end_never_reads_past_it() {
        // A loop 10 µs long, up a straight line to 0.83 at the curve's end, between two
        // samples: near its end the bake reads about 0.18, its last sample 0.83.
        let points = [(0.0, 0.0), (0.146_212, 0.0), (0.146_222, 0.83)];
        let env = BakedEnvelope::bake(&envelope(&points, Some(Sustain::Loop(1, 2))));
        let near = env.value_at(0.146_222_f32.next_down());
        assert!(near < 0.19, "{near}");
        // Ten seconds at 48 kHz: a pass every sample, some a float step under its end.
        let (highest, _) = held_at_48k(&env, 10.0);
        assert!(highest <= near, "{highest}");
    }

    #[test]
    fn a_held_loop_of_no_length_at_the_curves_end_off_the_grid_holds_its_points_value() {
        // Two loop points at the curve's end, between two samples, the second at 0.9.
        let points = [(0.0, 0.0), (0.1, 0.5), (0.146_222, 0.2), (0.146_222, 0.9)];
        let env = BakedEnvelope::bake(&envelope(&points, Some(Sustain::Loop(2, 3))));
        let mut clock = EnvelopeClock::START;
        for _ in 0..48_000 {
            clock.advance(&env, 1.0 / 48_000.0);
            if clock.time() == 0.146_222 {
                assert_eq!(clock.value(&env), 0.9);
            }
        }
        assert_eq!(clock.time(), 0.146_222, "held at its point");
        assert_eq!(clock.value(&env), 0.9);
    }

    #[test]
    fn a_held_note_reads_a_stop_without_a_jump_as_the_bake_samples_it() {
        // Stops off the millisecond grid, where the curve doesn't jump.
        let points = [(0.0, 0.0), (0.012_3, 1.0), (0.456_7, 0.5), (0.8, 0.0)];
        for sustain in [Sustain::Point(2), Sustain::Loop(1, 2)] {
            let env = BakedEnvelope::bake(&envelope(&points, Some(sustain)));
            let mut clock = EnvelopeClock::START;
            for _ in 0..48_000 {
                let t = clock.time();
                if t < 0.456_7 {
                    assert_eq!(clock.value(&env), env.value_at(t), "{sustain:?} at {t}");
                }
                clock.advance(&env, 1.0 / 48_000.0);
            }
        }
    }

    #[test]
    fn a_held_note_stops_at_the_sustain_point() {
        let env = adsr();
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 2.0);
        assert!(close(clock.time(), 0.1));
        assert!(close(clock.value(&env), 0.5));
        assert!(!clock.finished(&env));
    }

    #[test]
    fn note_off_at_the_sustain_point_follows_the_release() {
        let env = adsr();
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 1.0);
        clock.release(&env, true);
        run(&mut clock, &env, 0.1);
        assert!(close(clock.value(&env), 0.25));
        run(&mut clock, &env, 0.1);
        assert!(clock.finished(&env));
        assert_eq!(clock.value(&env), 0.0);
    }

    #[test]
    fn note_off_during_the_attack_releases_from_the_level_reached() {
        let env = adsr();
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 0.004);
        let reached = clock.value(&env);
        assert!(close(reached, 0.4));
        clock.release(&env, true);
        // Straight to the release section, starting at 0.4 instead of the sustain's 0.5.
        assert!(close(clock.time(), 0.1));
        assert!(close(clock.value(&env), reached));
        run(&mut clock, &env, 0.1);
        assert!(close(clock.value(&env), 0.2));
    }

    #[test]
    fn a_sustain_below_0_001_fades_linearly_from_the_level_reached() {
        // Piano-like: decays to 0 at 3 s while held, then a 150 ms release section.
        let env = BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.002, 1.0), (3.0, 0.0), (3.15, 0.0)],
            Some(Sustain::Point(2)),
        ));
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 1.0);
        let reached = clock.value(&env);
        clock.release(&env, true);
        assert!(close(clock.value(&env), reached));
        run(&mut clock, &env, 0.075);
        assert!(close(clock.value(&env), reached / 2.0));
        run(&mut clock, &env, 0.075);
        assert!(clock.finished(&env));
        assert_eq!(clock.value(&env), 0.0);
    }

    #[test]
    fn a_loop_repeats_while_held_and_note_off_leaves_from_its_end() {
        // Vibrato-like: rises to 1 at 0.1 s, then loops 0.1 → 0.2 (1 → -1).
        let env = BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.1, 1.0), (0.2, -1.0), (0.5, 0.0)],
            Some(Sustain::Loop(1, 2)),
        ));
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 0.15);
        let first = clock.value(&env);
        run(&mut clock, &env, 0.1);
        assert!(
            close(clock.value(&env), first),
            "one loop later, the same value"
        );
        run(&mut clock, &env, 3.0);
        assert!((0.1..0.2).contains(&clock.time()));
        // Pitch-like: note-off just jumps to the loop's end.
        clock.release(&env, false);
        assert!(close(clock.time(), 0.2));
        assert!(close(clock.value(&env), -1.0));
        run(&mut clock, &env, 0.3);
        assert!(clock.finished(&env));
    }

    #[test]
    fn a_held_note_holds_its_sustain_points_own_value() {
        // The sustain point shares its time with the next point, a jump up to 1...
        let jump = envelope(
            &[(0.0, 0.0), (0.1, 0.5), (0.1, 1.0), (0.3, 0.0)],
            Some(Sustain::Point(1)),
        );
        // ...or ends a hold step half-way between two samples.
        let curve = Curve::new(
            vec![
                Point::new(0.0, 1.0),
                Point::new(0.0505, 0.6),
                Point::new(0.2, 0.0),
            ],
            vec![Interp::Hold, Interp::Linear],
        )
        .unwrap();
        let step = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
        for (env, held) in [(jump, 0.5), (step, 0.6)] {
            let env = BakedEnvelope::bake(&env);
            let mut clock = EnvelopeClock::START;
            run(&mut clock, &env, 1.0);
            assert_eq!(clock.value(&env), held);
            // The release starts from there.
            clock.release(&env, true);
            assert!(close(clock.value(&env), held));
        }
    }

    #[test]
    fn a_zero_length_loop_holds_at_its_point() {
        let env = BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.1, 0.5), (0.1, 1.0), (0.3, 0.0)],
            Some(Sustain::Loop(1, 2)),
        ));
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 1.0);
        assert!(close(clock.time(), 0.1));
        assert!(clock.value(&env).is_finite());
    }

    #[test]
    fn without_a_sustain_note_off_changes_nothing() {
        let env = BakedEnvelope::bake(&envelope(&[(0.0, 1.0), (0.2, 0.0)], None));
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 0.05);
        let (time, value) = (clock.time(), clock.value(&env));
        clock.release(&env, true);
        assert_eq!((clock.time(), clock.value(&env)), (time, value));
        run(&mut clock, &env, 0.15);
        assert!(clock.finished(&env));
        run(&mut clock, &env, 1.0);
        assert_eq!(clock.time(), 0.2);
    }

    #[test]
    fn an_envelope_ending_between_samples_ends_on_its_last_value() {
        // A step from +12 down to 0 at 100.5 ms, half-way between two samples.
        let curve = Curve::new(
            vec![Point::new(0.0, 12.0), Point::new(0.1005, 0.0)],
            vec![Interp::Hold],
        )
        .unwrap();
        let env = BakedEnvelope::bake(&Envelope::new(curve, None).unwrap());
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 0.2);
        assert!(clock.finished(&env));
        assert_eq!(clock.value(&env), 0.0);
    }

    #[test]
    fn a_held_sustain_at_the_very_end_is_not_finished_until_released() {
        let env = BakedEnvelope::bake(&envelope(
            &[(0.0, 0.0), (0.1, 1.0)],
            Some(Sustain::Point(1)),
        ));
        let mut clock = EnvelopeClock::START;
        run(&mut clock, &env, 1.0);
        assert!(!clock.finished(&env));
        clock.release(&env, true);
        assert!(clock.finished(&env));
    }

    #[test]
    fn the_sustain_stays_on_its_points_through_edits() {
        let mut env = envelope(
            &[(0.0, 0.0), (0.1, 1.0), (0.2, 0.5), (0.3, 0.5), (0.5, 0.0)],
            Some(Sustain::Loop(2, 3)),
        );
        // Before the loop: both ends shift.
        env.insert_point(&Domain::LEVEL, 0.05, 0.5);
        assert_eq!(env.sustain(), Some(Sustain::Loop(3, 4)));
        // Inside the loop: only its end shifts.
        env.insert_point(&Domain::LEVEL, 0.25, 0.5);
        assert_eq!(env.sustain(), Some(Sustain::Loop(3, 5)));
        assert!(env.remove_point(4));
        assert_eq!(env.sustain(), Some(Sustain::Loop(3, 4)));
        // Removing a loop point clears the sustain.
        assert!(env.remove_point(3));
        assert_eq!(env.sustain(), None);
    }

    #[test]
    fn a_sustain_must_fit_its_curve() {
        let curve = Curve::new(
            vec![Point::new(0.0, 0.0), Point::new(1.0, 1.0)],
            vec![Interp::Linear],
        )
        .unwrap();
        assert_eq!(
            Envelope::new(curve.clone(), Some(Sustain::Point(2))),
            Err(EnvelopeError::SustainOutOfRange {
                index: 2,
                points: 2
            })
        );
        assert_eq!(
            Envelope::new(curve.clone(), Some(Sustain::Loop(1, 1))),
            Err(EnvelopeError::LoopBackwards { start: 1, end: 1 })
        );
        let json = r#"{"curve":{"points":[{"x":0,"y":0},{"x":1,"y":1}],"segs":["Linear"]},"sustain":{"Point":5}}"#;
        assert!(serde_json::from_str::<Envelope>(json).is_err());
        let ok = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
        let back: Envelope = serde_json::from_str(&serde_json::to_string(&ok).unwrap()).unwrap();
        assert_eq!(back, ok);
    }
}
