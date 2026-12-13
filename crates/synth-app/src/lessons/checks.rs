//! Helpers for the checks of tier 3's lessons (v0.3 design §2), which read sounds and
//! mixes: the selected track's instrument, and each track's strip, the returns and the
//! master, through the model's own fields. A plain field (a Cutoff, a send, the Limiter's
//! Ceiling) is read as it is and compared with [`over`], [`under`] or [`near`]; the
//! helpers here find what may be missing (a section switched off, a keyframe of the other
//! kind, a track renamed) and read what takes working out (an envelope at a time, a
//! harmonic's level, a wave's shape). Each that compares numbers takes a tolerance, and
//! each `Err` says what to change, in the lessons' words: "The Cutoff is at 3.2 kHz. Turn
//! it down under 1.0 kHz."
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "tier 3's Mixing lessons (T17) use the rest")
)]

use std::borrow::Cow;
use std::sync::Arc;

use synth_core::bake::Baker;
use synth_core::curve::{Curve, InterpKind, Point};
use synth_core::effects::{CompressorParams, DelayTime, EqParams};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{FilterMode, Instrument, NoiseBand, NoiseLayer, Sound, ToneFilter};
use synth_core::partials::Partial;
use synth_core::song::Track;
use synth_core::wave::{Harmonics, MAX_HARMONICS, Wave};

use crate::mixer::{db_text, hz_text, nearest_note, signed};
use crate::sound::{mode_name, octaves, two_decimals};
use crate::tours::Seen;
use crate::widgets::noise_bands::FLOOR_DB as NOISE_FLOOR_DB;
use crate::widgets::partials_editor::field_text;

/// What a check says: done, or what to change.
pub type Said = Result<(), Cow<'static, str>>;

/// How a check writes a setting's value, as its control shows it, and what it says to
/// move it up, down, or to a value.
#[derive(Clone, Copy)]
pub struct Unit {
    show: fn(f32) -> String,
    up: &'static str,
    down: &'static str,
    set: &'static str,
}

impl Unit {
    /// `value` as its control shows it.
    pub fn text(self, value: f32) -> String {
        (self.show)(value)
    }
}

const TURN: [&str; 3] = ["Turn it up over", "Turn it down under", "Set it to"];
const DRAW: [&str; 3] = ["Draw it up over", "Draw it down under", "Draw it to"];

const fn unit(show: fn(f32) -> String, [up, down, set]: [&'static str; 3]) -> Unit {
    Unit {
        show,
        up,
        down,
        set,
    }
}

/// Hz, as the Cutoff knob and the EQ show them: "800 Hz", "2.0 kHz".
pub const HZ: Unit = unit(hz_text, TURN);
/// Hz along the Noise plot, as its readout shows a band's: "6.0 kHz".
pub const BAND_HZ: Unit = unit(
    hz_text,
    ["Drag it right past", "Drag it left under", "Drag it to"],
);
/// dB, as the Mixer's faders, Master gain and Ceiling show them: "−15.0 dB", "+2.5 dB",
/// "0.0 dB". Their tolerance is half a tenth, 0.05 dB, so a value shown as the one asked
/// for passes.
pub const DB: Unit = unit(db_text, TURN);
/// A share from 0 to 1, as "40 %".
pub const PERCENT: Unit = unit(|v| format!("{:.0} %", v * 100.0), TURN);
/// A level envelope's value, from 0 to 1, as "40 %".
pub const LEVEL: Unit = unit(|v| format!("{:.0} %", v * 100.0), DRAW);
/// Cents, as "10 ct".
pub const CENTS: Unit = unit(|ct| format!("{ct:.0} ct"), TURN);
/// Seconds shown in ms, as Glide shows them: "120 ms".
pub const MS: Unit = unit(|s| format!("{:.0} ms", s * 1_000.0), TURN);
/// Seconds along an envelope, as "0.25 s".
pub const SECONDS: Unit = unit(
    |s| format!("{} s", number(s, 2)),
    ["Move it later than", "Move it earlier than", "Move it to"],
);
/// Semitones along the Pitch envelope, as "−12 st".
pub const SEMITONES: Unit = unit(|st| format!("{} st", trim(signed(st, 1, true))), DRAW);
/// Octaves, as Env depth shows them: "2.0 oct", "−1.5 oct".
pub const OCTAVES: Unit = unit(octaves, TURN);
/// Hundredths, as Resonance shows them: "0.20".
pub const HUNDREDTHS: Unit = unit(two_decimals, TURN);
/// A compressor's ratio, as "4:1".
pub const RATIO: Unit = unit(|r| format!("{}:1", number(r, 1)), TURN);
/// A plain number, to at most two places: "2.76", "3".
pub const PLAIN: Unit = unit(|v| number(v, 2), TURN);
/// A partial's Ratio, as its field shows it: "2.756", "2.00".
pub const PARTIAL_RATIO: Unit = unit(|r| field_text(f64::from(r)), TURN);
/// A partial's Decay, as its field shows it: "1.00 s".
pub const PARTIAL_SECONDS: Unit = unit(|s| format!("{} s", field_text(f64::from(s))), TURN);
/// A whole count, as Unison's buttons show it: "3".
pub const COUNT: Unit = unit(|n| (n.round() as u32).to_string(), TURN);

/// `value` to at most `decimals` places, with no trailing zeros, the minus sign and no
/// minus zero.
fn number(value: f32, decimals: usize) -> String {
    trim(signed(value, decimals, false))
}

/// `text`'s number without trailing zeros after its point: "1.50" is "1.5", "2.0" "2".
fn trim(text: String) -> String {
    if !text.contains('.') {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The `what`, at `value`, is `want` or over, give or take `tolerance`.
pub fn over(what: &str, value: f32, want: f32, tolerance: f32, unit: Unit) -> Said {
    compare(what, value, want, value >= want - tolerance, unit.up, unit)
}

/// The `what`, at `value`, is `want` or under, give or take `tolerance`.
pub fn under(what: &str, value: f32, want: f32, tolerance: f32, unit: Unit) -> Said {
    compare(
        what,
        value,
        want,
        value <= want + tolerance,
        unit.down,
        unit,
    )
}

/// The `what`, at `value`, is `want`, give or take `tolerance`.
pub fn near(what: &str, value: f32, want: f32, tolerance: f32, unit: Unit) -> Said {
    compare(
        what,
        value,
        want,
        (value - want).abs() <= tolerance,
        unit.set,
        unit,
    )
}

fn compare(what: &str, value: f32, want: f32, met: bool, how: &str, unit: Unit) -> Said {
    if met {
        return Ok(());
    }
    let show = unit.show;
    Err(format!("The {what} is at {}. {how} {}.", show(value), show(want)).into())
}

/// `what`, a switch, is on.
pub fn on(what: &str, on: bool) -> Said {
    if on {
        Ok(())
    } else {
        Err(format!("{what} is off. Switch it on.").into())
    }
}

// ---------------------------------------------------------------------------------------
// Sounds

/// The sound of the selected track's instrument: its first zone's, the one a lesson's
/// plain sound has.
pub fn sound<'s>(seen: &'s Seen) -> &'s Sound {
    let inst = seen.instrument().expect("a track is selected");
    &inst.zones()[0].sound
}

/// Keyframe `k` (from 0), or how to add it.
pub fn keyframe<'s>(seen: &'s Seen, k: usize) -> Result<&'s Wave, Cow<'static, str>> {
    sound(seen).waves().get(k).ok_or_else(|| {
        format!(
            "There's no keyframe {}. Click + beside the keyframes to add one.",
            k + 1
        )
        .into()
    })
}

/// Keyframe `k` (from 0) as a curve.
pub fn curve<'s>(seen: &'s Seen, k: usize) -> Result<&'s Curve, Cow<'static, str>> {
    match keyframe(seen, k)? {
        Wave::Curve(curve) => Ok(curve),
        Wave::Harmonics(_) => Err(format!(
            "Keyframe {} is made of harmonics. Choose Curve over the wave.",
            k + 1
        )
        .into()),
    }
}

/// Keyframe `k` (from 0) as harmonics.
pub fn harmonics<'s>(seen: &'s Seen, k: usize) -> Result<&'s Harmonics, Cow<'static, str>> {
    match keyframe(seen, k)? {
        Wave::Harmonics(harmonics) => Ok(harmonics),
        Wave::Curve(_) => Err(format!(
            "Keyframe {} is a curve. Choose Harmonics over the wave.",
            k + 1
        )
        .into()),
    }
}

/// `curve` has `want` points or more.
pub fn points(curve: &Curve, want: usize) -> Said {
    let count = curve.points().len();
    if count >= want {
        return Ok(());
    }
    Err(format!(
        "The wave has {count} points. Double-click it to add {} more.",
        want - count
    )
    .into())
}

/// How many of `curve`'s segments are of `kind`.
pub fn segments(curve: &Curve, kind: InterpKind) -> usize {
    curve.segs().iter().filter(|seg| seg.kind() == kind).count()
}

/// How many points [`differ`] compares a cycle at: an odd count over twice the most
/// harmonics, so every harmonic, at any phase, shows at some of them.
const SHAPE_POINTS: usize = 2 * MAX_HARMONICS + 1;

/// Whether waves `a` and `b` differ in shape anywhere in their cycle by more than
/// `tolerance`, each scaled to a peak of 1 as a bake scales it, so one only louder doesn't
/// count.
pub fn differ(a: &Wave, b: &Wave, tolerance: f32) -> bool {
    let (a, b) = (shape(a), shape(b));
    a.iter().zip(&b).any(|(a, b)| (a - b).abs() > tolerance)
}

/// `wave`'s cycle at [`SHAPE_POINTS`] even phases, scaled to a peak of 1.
fn shape(wave: &Wave) -> Vec<f32> {
    let values = match wave {
        Wave::Curve(curve) => curve.sample(SHAPE_POINTS),
        Wave::Harmonics(harmonics) => (0..SHAPE_POINTS)
            .map(|i| {
                let x = i as f32 / SHAPE_POINTS as f32;
                (harmonics.amps().iter().zip(harmonics.phases()))
                    .enumerate()
                    .map(|(k, (a, ph))| a * (std::f32::consts::TAU * (k + 1) as f32 * x + ph).sin())
                    .sum()
            })
            .collect(),
    };
    let peak = values.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let scale = if peak > 0.0 { 1.0 / peak } else { 0.0 };
    values.into_iter().map(|v| v * scale).collect()
}

/// How bright `wave` is: where its energy centres among its harmonics, as a harmonic
/// number. A sine's is 1, and the more energy its higher harmonics hold, the higher it is:
/// a square's is near 3, a saw's near 4. A curve is read as Harmonics over the wave would
/// make it; a silent wave's is 0.
pub fn brightness(wave: &Wave) -> f32 {
    let converted;
    let amps = match wave {
        Wave::Harmonics(harmonics) => harmonics.amps(),
        Wave::Curve(curve) => {
            converted = Baker::new().curve_to_harmonics(curve);
            converted.amps()
        }
    };
    let (mut weighted, mut energy) = (0.0, 0.0);
    for (n, a) in (1..).zip(amps) {
        weighted += n as f32 * a * a;
        energy += a * a;
    }
    if energy > 0.0 { weighted / energy } else { 0.0 }
}

/// Harmonic `n`'s level (1 first) in dB against the strongest, as its bar shows it:
/// minus infinity for a silent one.
pub fn harmonic_db(harmonics: &Harmonics, n: usize) -> f32 {
    let top = harmonics.amps().iter().fold(0.0_f32, |m, &a| m.max(a));
    let amp = harmonics.amps().get(n - 1).copied().unwrap_or(0.0);
    if top > 0.0 && amp > 0.0 {
        20.0 * (amp / top).log10()
    } else {
        f32::NEG_INFINITY
    }
}

/// Harmonics `on` (1 first) sound, over `floor` dB, and harmonics `off` don't.
pub fn sounding(harmonics: &Harmonics, on: &[usize], off: &[usize], floor: f32) -> Said {
    if let Some(n) = on.iter().find(|&&n| harmonic_db(harmonics, n) <= floor) {
        return Err(format!("Harmonic {n} is off. Drag its bar up.").into());
    }
    if let Some(n) = off.iter().find(|&&n| harmonic_db(harmonics, n) > floor) {
        return Err(format!("Harmonic {n} still sounds. Drag its bar down to the bottom.").into());
    }
    Ok(())
}

/// `envelope`'s value `t` seconds into a note held down, as `EnvelopeClock` reads it: at a
/// sustain point it waits, holding that point's own value, and round a loop it goes
/// again.
pub fn value_at(envelope: &Envelope, t: f32) -> f32 {
    let curve = envelope.curve();
    let x = |i: usize| curve.points()[i].x;
    let t = match envelope.sustain() {
        // Not a later point's at the same time, which the curve jumps to.
        Some(Sustain::Point(i)) if t >= x(i) => return curve.points()[i].y,
        // As playback does: at the loop's end it is back at its start, and a loop of no
        // length holds there.
        Some(Sustain::Loop(a, b)) if t >= x(b) => {
            let (a, b) = (x(a), x(b));
            if b > a { a + (t - b) % (b - a) } else { a }
        }
        _ => t,
    };
    curve.eval(t)
}

/// Where `envelope`, its key held down, first reaches the highest value it reaches: its
/// time in seconds, and that value. Only what `EnvelopeClock` reads while the key is held
/// counts (see [`held`]).
pub fn peak(envelope: &Envelope) -> Point {
    let read = held(envelope, 0.0);
    let top = (read.iter()).fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
    (read.into_iter())
        .find(|p| p.y == top)
        .expect("a held key reads something")
}

/// The highest value `envelope` takes from `t` seconds on, its key held down (see
/// [`held`]).
pub fn highest_from(envelope: &Envelope, t: f32) -> f32 {
    (held(envelope, t).into_iter()).fold(f32::NEG_INFINITY, |m, p| m.max(p.y))
}

/// The lowest value `envelope` takes in its first `t` seconds, its key held down (see
/// [`held`]).
pub fn lowest_until(envelope: &Envelope, t: f32) -> f32 {
    // Between the places `held` lists the curve runs one way, so they and `t` hold it.
    (held(envelope, 0.0).into_iter())
        .filter(|p| p.x <= t)
        .fold(value_at(envelope, t), |m, p| m.min(p.y))
}

/// Each place where what a key held down reads of `envelope`, from `t` seconds on, can top
/// out or bottom out, at its time, in time order, as `EnvelopeClock` reads it:
/// - up to a sustain point, then that point's own value, never a later point's at the
///   same time, which the curve jumps to;
/// - round a loop, wrapping to its start as it reaches its end, so its end point is only
///   arrived at, as the segment into it runs (a Hold segment arrives at its own value);
///   from the loop's end on, the whole loop again;
/// - without a sustain, to the end and there on.
///
/// At a point the curve jumps at, both the value arriving and the value from there on
/// count; at a Bézier bend, its top or bottom.
fn held(envelope: &Envelope, t: f32) -> Vec<Point> {
    let curve = envelope.curve();
    let points = curve.points();
    let x = |i: usize| points[i].x;
    // From `lo` up to `hi` the curve is read, `hi` only as it is arrived at; then the
    // clock stops at `stop`, if anywhere.
    let (lo, hi, stop) = match envelope.sustain() {
        Some(Sustain::Point(i)) => (t.min(x(i)), x(i), Some(points[i])),
        Some(Sustain::Loop(a, b)) if x(b) > x(a) => (t.min(x(a)), x(b), None),
        // A loop of no length holds at its start.
        Some(Sustain::Loop(a, _)) => {
            let at = Point::new(x(a), curve.eval(x(a)));
            (t.min(x(a)), x(a), Some(at))
        }
        None => {
            let end = x(points.len() - 1);
            (t.min(end), end, Some(Point::new(end, curve.eval(end))))
        }
    };
    let mut read = Vec::new();
    if lo < hi {
        read.push(Point::new(lo, curve.eval(lo)));
    }
    for (place, point) in places(curve) {
        if !(lo < place.x && place.x <= hi) {
            continue;
        }
        if point {
            read.push(Point::new(place.x, arriving(curve, place.x)));
        }
        if place.x < hi {
            read.push(if point {
                Point::new(place.x, curve.eval(place.x))
            } else {
                place
            });
        }
    }
    read.extend(stop);
    read
}

/// The value `curve` arrives at `x` with, from the left: at a jump, the earlier side's; at
/// the end of a Hold segment, its start's.
fn arriving(curve: &Curve, x: f32) -> f32 {
    let points = curve.points();
    let j = points.partition_point(|p| p.x < x);
    if j == 0 || j == points.len() {
        return curve.eval(x);
    }
    // The segment from the last point left of x runs on to x or past it.
    let i = j - 1;
    match curve.segs()[i].kind() {
        InterpKind::Hold => points[i].y,
        _ if points[j].x == x => points[j].y,
        _ => curve.eval(x),
    }
}

/// Every place along `curve` its highest or lowest value can be, in time order: each
/// point (`true`), and the top or bottom of each Bézier segment's bend.
fn places(curve: &Curve) -> Vec<(Point, bool)> {
    let points = curve.points();
    let mut places = vec![(points[0], true)];
    for (seg, end) in points[1..].iter().enumerate() {
        if let Some([h1, h2]) = curve.handle_points(seg) {
            let p0 = points[seg];
            let at = |s: f32| {
                Point::new(
                    cubic(p0.x, h1.x, h2.x, end.x, s),
                    cubic(p0.y, h1.y, h2.y, end.y, s),
                )
            };
            let mut turns = turns(p0.y, h1.y, h2.y, end.y);
            turns.sort_by(f32::total_cmp);
            places.extend(turns.into_iter().map(|s| (at(s), false)));
        }
        places.push((*end, true));
    }
    places
}

/// A cubic Bézier through `p0` to `p3`, with handles `p1` and `p2`, at `s` from 0 to 1.
fn cubic(p0: f32, p1: f32, p2: f32, p3: f32, s: f32) -> f32 {
    let m = 1.0 - s;
    m * m * m * p0 + 3.0 * m * m * s * p1 + 3.0 * m * s * s * p2 + s * s * s * p3
}

/// Where, between 0 and 1, the cubic Bézier of `p0` to `p3` turns: where its slope is 0.
fn turns(p0: f32, p1: f32, p2: f32, p3: f32) -> Vec<f32> {
    // The slope is 3 (a s² + b s + c).
    let (d0, d1, d2) = (p1 - p0, p2 - p1, p3 - p2);
    let (a, b, c) = (d0 - 2.0 * d1 + d2, 2.0 * (d1 - d0), d0);
    let roots = if a.abs() < 1e-9 {
        if b.abs() < 1e-9 { vec![] } else { vec![-c / b] }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            vec![]
        } else {
            let root = disc.sqrt();
            vec![(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)]
        }
    };
    roots
        .into_iter()
        .filter(|s| (0.0..=1.0).contains(s))
        .collect()
}

/// The partials, or what to switch on.
pub fn partials<'s>(seen: &'s Seen) -> Result<&'s [Partial], Cow<'static, str>> {
    (sound(seen).partials.as_ref())
        .map(|partials| partials.partials())
        .ok_or_else(|| "Partials are off. Switch Partials on.".into())
}

/// Whether `ratio` is off every whole number by more than `tolerance`, as a bell's
/// partials are.
pub fn off_whole(ratio: f32, tolerance: f32) -> bool {
    (ratio - ratio.round()).abs() > tolerance
}

/// The noise, or what to switch on.
pub fn noise<'s>(seen: &'s Seen) -> Result<&'s NoiseLayer, Cow<'static, str>> {
    (sound(seen).noise.as_ref()).ok_or_else(|| "Noise is off. Switch Noise on.".into())
}

/// Whether `band` of `noise` sounds while a key is held, as the engine scales it: its gain
/// times the noise's level and its own level, if it has one, each read as [`value_at`]
/// reads it, rises over the Noise plot's floor at some millisecond.
pub fn band_sounds(noise: &NoiseLayer, band: &NoiseBand) -> bool {
    let floor = 10.0_f32.powf(NOISE_FLOOR_DB / 20.0);
    let end = |envelope: &Envelope| envelope.curve().points().last().map_or(0.0, |p| p.x);
    let own = band.level.as_ref();
    // Twice the longer level's length: past both curves' ends, and round each loop at
    // least once, so a held level or loop is read at every value it takes.
    let span = 2.0 * own.map_or(0.0, end).max(end(&noise.level));
    (0..=(span * 1_000.0).ceil() as usize).any(|ms| {
        let t = ms as f32 / 1_000.0;
        let own = own.map_or(1.0, |level| value_at(level, t));
        band.gain * value_at(&noise.level, t) * own > floor
    })
}

/// Of the noise's bands of `mode` sounding ([`band_sounds`]), the one highest in
/// frequency.
pub fn band<'s>(seen: &'s Seen, mode: FilterMode) -> Result<&'s NoiseBand, Cow<'static, str>> {
    let noise = noise(seen)?;
    let of_mode = || (noise.bands().iter()).filter(|band| band.filter.mode == mode);
    let name = mode_name(mode);
    if of_mode().next().is_none() {
        return Err(format!("No noise band is {name}. Right-click a band and pick {name}.").into());
    }
    (of_mode().filter(|band| band_sounds(noise, band)))
        .max_by(|a, b| a.filter.cutoff_hz.total_cmp(&b.filter.cutoff_hz))
        .ok_or_else(|| {
            format!(
                "The {name} band is silent. Drag it up off the floor, and the levels under \
                 the bands up."
            )
            .into()
        })
}

/// The selected track's tone filter, or what to switch on.
pub fn filter<'s>(seen: &'s Seen) -> Result<&'s ToneFilter, Cow<'static, str>> {
    let inst = seen.instrument().expect("a track is selected");
    (inst.filter.as_ref()).ok_or_else(|| "The Tone filter is off. Switch it on.".into())
}

/// `filter` is of type `mode`.
pub fn filter_mode(filter: &ToneFilter, mode: FilterMode) -> Said {
    if filter.mode == mode {
        return Ok(());
    }
    Err(format!(
        "The Tone filter is {}. Pick {} for its Type.",
        mode_name(filter.mode),
        mode_name(mode)
    )
    .into())
}

/// `filter`'s envelope and its depth in octaves, or what to switch on.
pub fn filter_envelope(filter: &ToneFilter) -> Result<(&Envelope, f32), Cow<'static, str>> {
    (filter.envelope.as_ref())
        .map(|(envelope, depth)| (envelope, *depth))
        .ok_or_else(|| "The Tone filter's Envelope is off. Switch it on.".into())
}

// ---------------------------------------------------------------------------------------
// Mixes

/// The track named `name`, as the lesson's song names it.
pub fn track<'s>(seen: &'s Seen, name: &str) -> Result<&'s Track, Cow<'static, str>> {
    (seen.project.tracks().iter())
        .find(|track| track.name == name)
        .ok_or_else(|| format!("There's no track named {name} now. Undo to bring it back.").into())
}

/// `track`'s EQ, or what to switch on.
pub fn eq(track: &Track) -> Result<&EqParams, Cow<'static, str>> {
    on(&format!("The {} EQ", track.name), track.eq.on)?;
    Ok(&track.eq)
}

/// `track`'s Low cut frequency, its EQ and Low cut on, or what to switch on.
pub fn low_cut(track: &Track) -> Result<f32, Cow<'static, str>> {
    let eq = eq(track)?;
    if !eq.low_cut.on {
        let name = &track.name;
        return Err(
            format!("The {name} EQ's Low cut is off. Click its EQ and tick Low cut.").into(),
        );
    }
    Ok(eq.low_cut.freq_hz)
}

/// `track`'s compressor's settings, or what to switch on.
pub fn compressor(track: &Track) -> Result<&CompressorParams, Cow<'static, str>> {
    on(
        &format!("The {} compressor", track.name),
        track.compressor.on,
    )?;
    Ok(&track.compressor.params)
}

/// The Delay's Time is the note value `value` (a fraction of a whole note: 3/16 is a
/// dotted 1/8), give or take `tolerance`.
pub fn delay_note(seen: &Seen, value: f32, tolerance: f32) -> Said {
    // "1/8." and "1/8T" read as "a dotted 1/8" and "a triplet 1/8".
    let named = |value: f32| match nearest_note(value) {
        (_, name, "") => name.to_owned(),
        (_, name, kind) => format!("a {kind} {}", &name[..name.len() - 1]),
    };
    match seen.project.returns().delay.params.time {
        DelayTime::Note(now) if (now - value).abs() <= tolerance => Ok(()),
        DelayTime::Note(now) => Err(format!(
            "The Delay's Time is {}. Pick {} from its menu.",
            named(now),
            named(value)
        )
        .into()),
        DelayTime::Ms(_) => Err(format!(
            "The Delay's Time is in ms. Click Note, then pick {}.",
            named(value)
        )
        .into()),
    }
}

/// The last instrument saved into My instruments since `base`.
pub fn saved<'s>(now: &'s Seen, base: &Seen) -> Result<&'s Instrument, Cow<'static, str>> {
    (now.saved.get(base.saved.len()..))
        .and_then(<[Arc<Instrument>]>::last)
        .map(|saved| &**saved)
        .ok_or_else(|| "Save your sound into My instruments with Save as….".into())
}

#[cfg(test)]
mod tests {
    use synth_core::curve::{Interp, Point};
    use synth_core::instrument::NoiseFilter;
    use synth_core::partials::Partials;
    use synth_core::song::Project;

    use super::*;
    use crate::tours::Heard;

    /// What a check sees of `project`, its first track selected, `saved` saved so far.
    fn seen(project: Project, saved: &[&str]) -> Seen<'static> {
        Seen {
            project: Cow::Owned(project),
            selected: 0,
            heard: Cow::Owned(Heard::default()),
            plays: 0,
            playing: false,
            range: None,
            exports: 0,
            export_loudness: None,
            last_play: None,
            unsaved: false,
            keyboards: 0,
            saved: (saved.iter())
                .map(|&name| Arc::new(Instrument::new(name, Sound::init())))
                .collect(),
        }
    }

    /// A song whose first track plays `inst`.
    fn playing(inst: Instrument) -> Project {
        let mut song = Project::default();
        song.track_mut(0).unwrap().instrument = Arc::new(inst);
        song
    }

    /// A sound of `waves`, as an instrument.
    fn of_waves(waves: Vec<Wave>) -> Instrument {
        let mut sound = Sound::init();
        *sound.wave_mut(0).unwrap() = waves[0].clone();
        for wave in &waves[1..] {
            sound.push_wave(wave.clone()).unwrap();
        }
        Instrument::new("Test", sound)
    }

    fn said(result: Said) -> String {
        result.expect_err("it fails").into_owned()
    }

    #[test]
    fn each_unit_writes_a_value_as_its_control_shows_it() {
        let cases: [(Unit, f32, &str); 27] = [
            (HZ, 800.0, "800 Hz"),
            (BAND_HZ, 6_000.0, "6.0 kHz"),
            (HZ, 1_000.0, "1.0 kHz"),
            (HZ, 3_240.0, "3.2 kHz"),
            (DB, -15.0, "−15.0 dB"),
            (DB, 2.5, "+2.5 dB"),
            (DB, -0.01, "0.0 dB"),
            (PERCENT, 0.4, "40 %"),
            (LEVEL, 1.0, "100 %"),
            (CENTS, 10.0, "10 ct"),
            (MS, 0.12, "120 ms"),
            (SECONDS, 0.25, "0.25 s"),
            (SECONDS, 1.0, "1 s"),
            (SEMITONES, -12.0, "−12 st"),
            (OCTAVES, 2.0, "2.0 oct"),
            (OCTAVES, -1.5, "−1.5 oct"),
            (HUNDREDTHS, 0.2, "0.20"),
            (RATIO, 4.0, "4:1"),
            (RATIO, 2.5, "2.5:1"),
            (PLAIN, 2.756, "2.76"),
            (PLAIN, 3.0, "3"),
            (PARTIAL_RATIO, 2.756, "2.756"),
            (PARTIAL_RATIO, 2.76, "2.76"),
            (PARTIAL_RATIO, 2.0, "2.00"),
            (PARTIAL_SECONDS, 1.0, "1.00 s"),
            (PARTIAL_SECONDS, 0.125, "0.125 s"),
            (COUNT, 3.0, "3"),
        ];
        for (unit, value, text) in cases {
            assert_eq!(unit.text(value), text);
        }
    }

    #[test]
    fn comparisons_pass_within_their_tolerance_and_say_which_way_to_go() {
        assert_eq!(over("Detune", 9.6, 10.0, 0.5, CENTS), Ok(()));
        assert_eq!(
            said(over("Detune", 9.0, 10.0, 0.5, CENTS)),
            "The Detune is at 9 ct. Turn it up over 10 ct."
        );
        assert_eq!(under("Cutoff", 1_004.0, 1_000.0, 5.0, HZ), Ok(()));
        assert_eq!(
            said(under("Cutoff", 3_200.0, 1_000.0, 5.0, HZ)),
            "The Cutoff is at 3.2 kHz. Turn it down under 1.0 kHz."
        );
        assert_eq!(near("Ceiling", -1.04, -1.0, 0.05, DB), Ok(()));
        assert_eq!(
            said(near("Ceiling", 0.0, -1.0, 0.05, DB)),
            "The Ceiling is at 0.0 dB. Set it to −1.0 dB."
        );
        // At dB's tolerance, a fader shown at −3.0 dB passes, one shown at −2.9 doesn't.
        assert_eq!(under("Bass gain", -2.95, -3.0, 0.05, DB), Ok(()));
        assert_eq!(
            said(under("Bass gain", -2.94, -3.0, 0.05, DB)),
            "The Bass gain is at −2.9 dB. Turn it down under −3.0 dB."
        );
        assert_eq!(
            said(over("Amp's peak", 0.05, 0.3, 0.0, SECONDS)),
            "The Amp's peak is at 0.05 s. Move it later than 0.3 s."
        );
        assert_eq!(
            said(under("Pitch at 0.2 s", -3.0, -12.0, 0.0, SEMITONES)),
            "The Pitch at 0.2 s is at −3 st. Draw it down under −12 st."
        );
        assert_eq!(on("Legato", true), Ok(()));
        assert_eq!(said(on("Legato", false)), "Legato is off. Switch it on.");
    }

    #[test]
    fn a_keyframe_is_read_as_its_kind_and_says_how_to_change_it() {
        let odd = Harmonics::new(vec![1.0, 0.0, 0.5], vec![0.0; 3]).unwrap();
        let inst = of_waves(vec![
            Wave::Curve(Curve::sine()),
            Wave::Harmonics(odd.clone()),
        ]);
        let now = seen(playing(inst), &[]);
        assert_eq!(curve(&now, 0), Ok(&Curve::sine()));
        assert_eq!(keyframe(&now, 1), Ok(&Wave::Harmonics(odd.clone())));
        assert_eq!(
            said(keyframe(&now, 2).map(|_| ())),
            "There's no keyframe 3. Click + beside the keyframes to add one."
        );
        assert_eq!(harmonics(&now, 1), Ok(&odd));
        assert_eq!(
            said(curve(&now, 1).map(|_| ())),
            "Keyframe 2 is made of harmonics. Choose Curve over the wave."
        );
        assert_eq!(
            said(harmonics(&now, 0).map(|_| ())),
            "Keyframe 1 is a curve. Choose Harmonics over the wave."
        );
        assert_eq!(
            said(curve(&now, 2).map(|_| ())),
            "There's no keyframe 3. Click + beside the keyframes to add one."
        );
    }

    #[test]
    fn a_waves_points_segments_and_shape_are_read() {
        let sine = Curve::sine();
        let count = sine.points().len();
        assert_eq!(points(&sine, count), Ok(()));
        assert_eq!(
            said(points(&sine, count + 2)),
            format!("The wave has {count} points. Double-click it to add 2 more.")
        );
        let steps = Curve::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(0.5, 1.0),
                Point::new(1.0, 0.0),
            ],
            vec![Interp::Hold, Interp::Linear],
        )
        .unwrap();
        assert_eq!(segments(&steps, InterpKind::Hold), 1);
        assert_eq!(segments(&steps, InterpKind::Bezier), 0);
        // The sine as a curve and as its one harmonic are the same shape, at any level.
        let one = Harmonics::new(vec![0.3], vec![0.0]).unwrap();
        let (curve, harmonic) = (Wave::Curve(sine), Wave::Harmonics(one));
        assert!(!differ(&curve, &harmonic, 0.05));
        let square = Wave::Curve(Curve::square());
        assert!(differ(&curve, &square, 0.05));
        // A high harmonic added, at zero phase, changes the shape too, up to the last.
        for n in [64, MAX_HARMONICS] {
            let mut amps = vec![0.0; n];
            amps[0] = 1.0;
            let plain = Harmonics::new(amps.clone(), vec![0.0; n]).unwrap();
            amps[n - 1] = 0.5;
            let bright = Harmonics::new(amps, vec![0.0; n]).unwrap();
            let (plain, bright) = (Wave::Harmonics(plain), Wave::Harmonics(bright));
            assert!(differ(&plain, &bright, 0.05), "harmonic {n}");
        }
    }

    #[test]
    fn harmonics_sound_over_the_floor_and_say_which_bar_to_drag() {
        let h = Harmonics::new(vec![1.0, 0.0005, 0.1, 0.0], vec![0.0; 4]).unwrap();
        assert_eq!(harmonic_db(&h, 1), 0.0);
        assert!((harmonic_db(&h, 3) + 20.0).abs() < 1e-4);
        assert_eq!(harmonic_db(&h, 4), f32::NEG_INFINITY);
        assert_eq!(harmonic_db(&h, 9), f32::NEG_INFINITY, "past the last");
        // Harmonic 2, at −66 dB, is off at a floor of −60 dB, not at −80.
        assert_eq!(sounding(&h, &[1, 3], &[2, 4], -60.0), Ok(()));
        assert_eq!(
            said(sounding(&h, &[1, 3], &[2, 4], -80.0)),
            "Harmonic 2 still sounds. Drag its bar down to the bottom."
        );
        assert_eq!(
            said(sounding(&h, &[1, 4], &[], -60.0)),
            "Harmonic 4 is off. Drag its bar up."
        );
    }

    #[test]
    fn an_envelope_is_read_at_a_time_held_and_at_its_peak() {
        let points = |at: &[(f32, f32)]| at.iter().map(|&(x, y)| Point::new(x, y)).collect();
        let line = |at: &[(f32, f32)]| Curve::new(points(at), vec![Interp::Linear; at.len() - 1]);
        let swell = line(&[(0.0, 0.0), (0.4, 1.0), (1.0, 0.5), (2.0, 0.0)]).unwrap();
        let free = Envelope::new(swell.clone(), None).unwrap();
        assert!((value_at(&free, 0.2) - 0.5).abs() < 1e-6);
        assert_eq!(value_at(&free, 3.0), 0.0, "past its end");
        assert_eq!(peak(&free), Point::new(0.4, 1.0));
        // Held at its third point, it waits there.
        let held = Envelope::new(swell.clone(), Some(Sustain::Point(2))).unwrap();
        assert_eq!(value_at(&held, 1.8), 0.5);
        // Looping from its second point (0.4 s) to its third (1 s), 1.3 s in is 0.7 s.
        let looped = Envelope::new(swell, Some(Sustain::Loop(1, 2))).unwrap();
        assert!((value_at(&looped, 1.3) - value_at(&free, 0.7)).abs() < 1e-5);
        // At the loop's end it is back at its start, as playback is: 1, not 0.5.
        assert_eq!(value_at(&looped, 1.0), 1.0);
        // The first of two equal tops.
        let plateau = line(&[(0.0, 0.0), (0.1, 1.0), (0.6, 1.0), (1.0, 0.0)]).unwrap();
        assert_eq!(peak(&Envelope::new(plateau, None).unwrap()).x, 0.1);
        // A Bézier bend peaking inside its segment, at s = 1/3: 4/9 high, 0.3148 s in,
        // past 0.3 s, where a drawing's straight pieces would put it at 0.29 s.
        let handle = |t, dy| synth_core::curve::Handle { t, dy };
        let bend = Interp::Bezier {
            c1: handle(0.25, 1.0),
            c2: handle(0.25, 0.0),
        };
        let swell = Curve::new(points(&[(0.0, 0.0), (1.0, 0.0)]), vec![bend]).unwrap();
        let swell = Envelope::new(swell, None).unwrap();
        let top = peak(&swell);
        assert!((top.x - 17.0 / 54.0).abs() < 1e-5, "peaks at {top:?}");
        assert!((top.y - 4.0 / 9.0).abs() < 1e-4);
        assert!((value_at(&swell, top.x) - 4.0 / 9.0).abs() < 1e-4);
        assert_eq!(over("Amp's peak", top.x, 0.3, 0.0, SECONDS), Ok(()));
    }

    /// An envelope through `points`, every segment linear but those `holds` names (by the
    /// point each starts at), which are Hold.
    fn drawn(points: &[(f32, f32)], holds: &[usize], sustain: Option<Sustain>) -> Envelope {
        let segs = (0..points.len() - 1)
            .map(|i| match holds.contains(&i) {
                true => Interp::Hold,
                false => Interp::Linear,
            })
            .collect();
        let points = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        Envelope::new(Curve::new(points, segs).unwrap(), sustain).unwrap()
    }

    /// What playback's own clock reads of `envelope` with its key held, every 1 ms for
    /// `seconds`: each read's time since the key went down, and its value.
    fn clocked(envelope: &Envelope, seconds: f32) -> Vec<Point> {
        use synth_core::envelope::{BakedEnvelope, EnvelopeClock};
        let baked = BakedEnvelope::bake(envelope);
        let mut clock = EnvelopeClock::START;
        (0..=(seconds * 1_000.0).round() as usize)
            .map(|ms| {
                let read = Point::new(ms as f32 / 1_000.0, clock.value(&baked));
                clock.advance(&baked, 0.001);
                read
            })
            .collect()
    }

    #[test]
    fn a_held_key_peaks_and_stays_only_along_the_envelope_it_plays() {
        let at = |points: &[(f32, f32)], sustain| drawn(points, &[], sustain);
        // The top after the sustain point plays only once the key is let go.
        let points = [(0.0, 0.0), (0.1, 0.8), (0.5, 0.8), (0.6, 1.0), (0.8, 0.0)];
        assert_eq!(peak(&at(&points, None)).x, 0.6);
        assert_eq!(peak(&at(&points, Some(Sustain::Point(2)))).x, 0.1);
        // So does a top past a loop's end; one inside it counts.
        assert_eq!(peak(&at(&points, Some(Sustain::Loop(1, 2)))).x, 0.1);
        assert_eq!(peak(&at(&points, Some(Sustain::Loop(1, 3)))).x, 0.6);

        // From 0.3 s on: held at 0.8 at its sustain point, or round the loop's top at 1.
        let held = at(&points, Some(Sustain::Point(2)));
        assert_eq!(highest_from(&held, 0.3), 0.8);
        assert_eq!(
            highest_from(&at(&points, Some(Sustain::Loop(1, 3))), 0.7),
            1.0
        );
        // A loop back at its silent start at 1 s rises again on each pass.
        let rising = [(0.0, 0.0), (0.5, 0.0), (0.75, 0.6), (1.0, 0.0), (1.1, 0.0)];
        let rising = at(&rising, Some(Sustain::Loop(1, 3)));
        assert_eq!(value_at(&rising, 1.0), 0.0);
        assert_eq!(highest_from(&rising, 1.0), 0.6);
        // With no sustain, from where it is on to its end.
        let free = at(&[(0.0, 0.0), (0.5, 1.0), (2.0, 0.0)], None);
        assert!((highest_from(&free, 1.0) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(highest_from(&free, 3.0), 0.0);
        // A Bézier's bend within the stretch counts: the swell above tops at 4/9.
        let handle = |t, dy| synth_core::curve::Handle { t, dy };
        let bend = Interp::Bezier {
            c1: handle(0.25, 1.0),
            c2: handle(0.25, 0.0),
        };
        let points = vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0)];
        let swell = Envelope::new(Curve::new(points, vec![bend]).unwrap(), None).unwrap();
        assert!((highest_from(&swell, 0.1) - 4.0 / 9.0).abs() < 1e-4);
    }

    #[test]
    fn the_lowest_a_held_key_reads_counts_dips_on_the_way_but_nothing_after() {
        let at = |points: &[(f32, f32)], sustain| drawn(points, &[], sustain);
        // A dip to −12 at 0.1 s, back to 0 by 0.2 s: the lowest by 0.2 s, though it's at 0
        // there; by 0.05 s it is halfway down.
        let dip = at(&[(0.0, 0.0), (0.1, -12.0), (0.2, 0.0), (1.0, 0.0)], None);
        assert_eq!(value_at(&dip, 0.2), 0.0);
        assert_eq!(lowest_until(&dip, 0.2), -12.0);
        assert!((lowest_until(&dip, 0.05) + 6.0).abs() < 1e-5);
        // A fall past a sustain point plays only once the key is let go.
        let held = at(
            &[(0.0, 0.0), (0.1, -2.0), (0.15, -24.0)],
            Some(Sustain::Point(1)),
        );
        assert_eq!(lowest_until(&held, 0.2), -2.0);
        // Round a loop, each pass counts, its end only as arrived at.
        let looped = at(
            &[(0.0, 0.0), (0.05, -3.0), (0.1, -1.0), (0.15, -24.0)],
            Some(Sustain::Loop(1, 2)),
        );
        assert_eq!(lowest_until(&looped, 0.2), -3.0);
    }

    #[test]
    fn a_held_key_reads_the_sustain_points_own_value_and_wraps_before_a_loops_end() {
        // A release point at the sustain point's own time, higher: the curve jumps to it,
        // but the clock holds the sustain point's value.
        let jump = drawn(
            &[(0.0, 0.0), (0.005, 0.4), (1.0, 0.4), (1.0, 1.0), (1.1, 0.0)],
            &[],
            Some(Sustain::Point(2)),
        );
        assert_eq!(jump.curve().eval(1.0), 1.0, "the curve itself jumps");
        assert_eq!(value_at(&jump, 1.0), 0.4);
        assert_eq!(peak(&jump), Point::new(0.005, 0.4));
        assert_eq!(highest_from(&jump, 1.0), 0.4);
        // A silent loop ending in a Hold segment up to 1: it jumps only at its end, which
        // the clock wraps from before reading. Silent all along.
        let silent = drawn(
            &[(0.0, 0.0), (0.5, 0.0), (1.0, 1.0), (1.2, 0.0)],
            &[1],
            Some(Sustain::Loop(1, 2)),
        );
        assert_eq!(peak(&silent).y, 0.0);
        assert_eq!(highest_from(&silent, 0.2), 0.0);
        // The same with a pluck's start: silent from 1 s on.
        let pluck = drawn(
            &[
                (0.0, 0.0),
                (0.005, 1.0),
                (0.5, 0.0),
                (0.9, 0.0),
                (1.0, 1.0),
                (1.1, 0.0),
            ],
            &[3],
            Some(Sustain::Loop(2, 4)),
        );
        assert_eq!(highest_from(&pluck, 1.0), 0.0);
        // A linear segment into the loop's end is arrived at: it rises to 1.
        let ramp = drawn(
            &[(0.0, 0.0), (0.5, 0.0), (1.0, 1.0), (1.2, 0.0)],
            &[],
            Some(Sustain::Loop(1, 2)),
        );
        assert_eq!(highest_from(&ramp, 0.2), 1.0);

        // Each, and the envelopes above, as playback's clock reads them: the same highest
        // value from 1 s on, and the same peak, first read within 0.01 of its top within
        // 10 ms of the time said (the clock reads a ramp to a loop's end only up to 1 ms
        // before it).
        let others = [
            (
                &[(0.0, 0.0), (0.1, 0.8), (0.5, 0.8), (0.6, 1.0), (0.8, 0.0)][..],
                Some(Sustain::Point(2)),
            ),
            (
                &[(0.0, 0.0), (0.5, 0.0), (0.75, 0.6), (1.0, 0.0), (1.1, 0.0)],
                Some(Sustain::Loop(1, 3)),
            ),
            (&[(0.0, 0.0), (0.5, 1.0), (2.0, 0.0)], None),
        ];
        let others = others.map(|(points, sustain)| drawn(points, &[], sustain));
        for envelope in [jump, silent, pluck, ramp].iter().chain(&others) {
            let read = clocked(envelope, 3.0);
            let after = (read.iter())
                .filter(|p| p.x >= 1.0)
                .fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
            let want = highest_from(envelope, 1.0);
            assert!(
                (after - want).abs() < 0.01,
                "{after} read, {want} said: {envelope:?}"
            );
            let top = (read.iter()).fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
            let first = read.iter().find(|p| p.y >= top - 0.01).unwrap();
            let said = peak(envelope);
            assert!((top - said.y).abs() < 0.01, "{top} read, {said:?} said");
            assert!(
                (first.x - said.x).abs() <= 0.01,
                "{first:?} read, {said:?} said"
            );
        }
    }

    #[test]
    fn brightness_rises_with_the_energy_in_higher_harmonics() {
        let curve = |curve: Curve| brightness(&Wave::Curve(curve));
        let harmonics = |amps: &[f32]| {
            brightness(&Wave::Harmonics(
                Harmonics::new(amps.to_vec(), vec![0.0; amps.len()]).unwrap(),
            ))
        };
        let sine = curve(Curve::sine());
        assert!((sine - 1.0).abs() < 0.01, "{sine}");
        assert_eq!(harmonics(&[0.5]), 1.0);
        // Harmonics 1 and 3 at equal energy centre on 2.
        assert_eq!(harmonics(&[1.0, 0.0, 1.0]), 2.0);
        assert_eq!(harmonics(&[0.0]), 0.0, "silent");
        let (triangle, square, saw) = (
            curve(Curve::triangle()),
            curve(Curve::square()),
            curve(Curve::saw()),
        );
        assert!(sine < triangle && triangle < square && square < saw);
        assert!(
            (2.5..3.5).contains(&square) && (3.5..4.5).contains(&saw),
            "{square}, {saw}"
        );
    }

    #[test]
    fn partials_noise_and_the_filter_are_read_or_say_what_to_switch_on() {
        let mut inst = Instrument::init();
        let plain = seen(playing(inst.clone()), &[]);
        assert_eq!(
            said(partials(&plain).map(|_| ())),
            "Partials are off. Switch Partials on."
        );
        assert_eq!(
            said(noise(&plain).map(|_| ())),
            "Noise is off. Switch Noise on."
        );
        assert_eq!(
            said(filter(&plain).map(|_| ())),
            "The Tone filter is off. Switch it on."
        );

        let partial = |ratio| Partial {
            ratio,
            gain: 0.5,
            attack: 0.0,
            decay: 2.0,
            knee: None,
            decay2: None,
            beat: None,
        };
        let sound = &mut inst.zone_mut(0).unwrap().sound;
        sound.partials =
            Some(Partials::new(sound.amp.clone(), vec![partial(2.76), partial(3.0)]).unwrap());
        let noise_band = |mode, cutoff_hz| {
            NoiseBand::new(
                NoiseFilter {
                    mode,
                    cutoff_hz,
                    q: 0.7,
                },
                1.0,
            )
        };
        let silent = |band: NoiseBand| NoiseBand { gain: 0.0, ..band };
        let bands = vec![
            noise_band(FilterMode::HighPass, 4_000.0),
            noise_band(FilterMode::HighPass, 7_000.0),
            silent(noise_band(FilterMode::HighPass, 12_000.0)),
            noise_band(FilterMode::LowPass, 9_000.0),
            silent(noise_band(FilterMode::BandPass, 2_000.0)),
        ];
        sound.noise = Some(NoiseLayer::new(sound.amp.clone(), bands).unwrap());
        inst.filter = Some(ToneFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 800.0,
            resonance: 0.3,
            key_track: 0.5,
            velocity_octaves: 0.0,
            envelope: None,
        });
        let now = seen(playing(inst), &[]);

        let ratios: Vec<bool> = (partials(&now).unwrap().iter())
            .map(|p| off_whole(p.ratio, 0.05))
            .collect();
        assert_eq!(ratios, [true, false]);
        assert!(!off_whole(2.03, 0.05), "within the tolerance");
        // The highest High-pass band sounding: one silent at the floor doesn't count.
        assert_eq!(
            band(&now, FilterMode::HighPass).map(|b| b.filter.cutoff_hz),
            Ok(7_000.0)
        );
        assert_eq!(
            said(band(&now, FilterMode::BandPass).map(|_| ())),
            "The Band-pass band is silent. Drag it up off the floor, and the levels under the \
             bands up."
        );
        let mut low = Sound::init();
        let level = low.amp.clone();
        low.noise =
            Some(NoiseLayer::new(level, vec![noise_band(FilterMode::LowPass, 500.0)]).unwrap());
        let low = seen(playing(Instrument::new("Low", low)), &[]);
        assert_eq!(
            said(band(&low, FilterMode::BandPass).map(|_| ())),
            "No noise band is Band-pass. Right-click a band and pick Band-pass."
        );
        let f = filter(&now).unwrap();
        assert_eq!(filter_mode(f, FilterMode::BandPass), Ok(()));
        assert_eq!(
            said(filter_mode(f, FilterMode::LowPass)),
            "The Tone filter is Band-pass. Pick Low-pass for its Type."
        );
        assert_eq!(
            said(filter_envelope(f).map(|_| ())),
            "The Tone filter's Envelope is off. Switch it on."
        );
    }

    #[test]
    fn a_strips_eq_compressor_and_the_delay_are_read_or_say_what_to_change() {
        let mut song = Project::default();
        let strip = song.track_mut(0).unwrap();
        strip.name = "Lead".to_owned();
        strip.eq.on = false;
        let mut returns = *song.returns();
        returns.delay.params.time = DelayTime::Note(0.25);
        assert!(song.set_returns(returns));
        let now = seen(song.clone(), &[]);
        let lead = track(&now, "Lead").unwrap();
        assert_eq!(
            said(track(&now, "Pad").map(|_| ())),
            "There's no track named Pad now. Undo to bring it back."
        );
        assert_eq!(
            said(low_cut(lead).map(|_| ())),
            "The Lead EQ is off. Switch it on."
        );
        assert_eq!(
            said(compressor(lead).map(|_| ())),
            "The Lead compressor is off. Switch it on."
        );
        assert_eq!(
            said(delay_note(&now, 3.0 / 16.0, 0.001)),
            "The Delay's Time is 1/4. Pick a dotted 1/8 from its menu."
        );

        let strip = song.track_mut(0).unwrap();
        strip.eq.on = true;
        strip.compressor.on = true;
        let now = seen(song.clone(), &[]);
        let lead = track(&now, "Lead").unwrap();
        assert_eq!(
            said(low_cut(lead).map(|_| ())),
            "The Lead EQ's Low cut is off. Click its EQ and tick Low cut."
        );
        assert_eq!(compressor(lead), Ok(&lead.compressor.params));

        let strip = song.track_mut(0).unwrap();
        strip.eq.low_cut.on = true;
        strip.eq.low_cut.freq_hz = 180.0;
        returns.delay.params.time = DelayTime::Note(3.0 / 16.0);
        assert!(song.set_returns(returns));
        let now = seen(song.clone(), &[]);
        assert_eq!(low_cut(track(&now, "Lead").unwrap()), Ok(180.0));
        assert_eq!(delay_note(&now, 3.0 / 16.0, 0.001), Ok(()));
        returns.delay.params.time = DelayTime::Ms(300.0);
        assert!(song.set_returns(returns));
        assert_eq!(
            said(delay_note(&seen(song, &[]), 3.0 / 16.0, 0.001)),
            "The Delay's Time is in ms. Click Note, then pick a dotted 1/8."
        );
    }

    #[test]
    fn a_sound_saved_counts_only_since_the_step_began() {
        let base = seen(Project::default(), &["Old"]);
        assert_eq!(
            said(saved(&base, &base).map(|_| ())),
            "Save your sound into My instruments with Save as…."
        );
        let now = seen(Project::default(), &["Old", "Bright", "Brighter"]);
        assert_eq!(saved(&now, &base).map(|i| i.name.as_str()), Ok("Brighter"));
    }
}
