//! Helpers for the checks of tier 3's lessons (v0.3 design §2), which read sounds and
//! mixes: the selected track's instrument, and each track's strip, the returns and the
//! master, through the model's own fields. A plain field (a Cutoff, a send, the Limiter's
//! Ceiling) is read as it is and compared with [`over`], [`under`] or [`near`]; the
//! helpers here find what may be missing (a section switched off, a keyframe of the other
//! kind, a track renamed) and read what takes working out (an envelope at a time as
//! playback reads it, a harmonic's level, a wave's shape as it bakes). Each that compares
//! numbers takes a tolerance and says values as their controls show them, through the
//! controls' own formatters, and each `Err` says what to change, in the lessons' words:
//! "The Cutoff is at 3.2 kHz. Turn it down under 1.0 kHz."
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "tier 3's Mixing lessons (T17) use the rest")
)]

use std::borrow::Cow;

use synth_core::bake::Baker;
use synth_core::curve::{Curve, InterpKind, Point};
use synth_core::effects::{CompressorParams, DelayTime, EqParams};
use synth_core::envelope::{
    BakedEnvelope, BakedSustain, ENVELOPE_RATE, Envelope, EnvelopeClock, Sustain,
};
use synth_core::instrument::{FilterMode, Instrument, NoiseBand, NoiseLayer, Sound, ToneFilter};
use synth_core::loudness::FullPlay;
use synth_core::partials::Partial;
use synth_core::song::{Project, Track};
use synth_core::wave::{Harmonics, MAX_HARMONICS, Wave};

use crate::mixer::{db_text, hz_text, lufs_text, nearest_note, send_text, signed};
use crate::sound::{mode_name, octaves, two_decimals};
use crate::tours::Seen;
use crate::tracks::pan_label;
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
/// A compressor's ratio, as its Ratio slider shows it: "4.0:1".
pub const RATIO: Unit = unit(|r| format!("{r:.1}:1"), TURN);
/// A pan, from −1 left to 1 right, as the pan knobs show it: "C", "L30", "R30". Its
/// tolerance is half a percent, 0.005, so a pan shown as the one asked for passes.
pub const PAN: Unit = unit(
    pan_label,
    ["Turn it right to", "Turn it left to", "Turn it to"],
);
/// A send's level in dB, as its knob shows it: whole dB, "−∞ dB" when off. Its tolerance
/// is half a dB, so a send shown as the one asked for passes.
pub const SEND: Unit = unit(send_text, TURN);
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

/// The `what`, a pan at `pan`, is `by` or more off the centre, left or right, give or take
/// `tolerance`.
pub fn panned(what: &str, pan: f32, by: f32, tolerance: f32) -> Said {
    if pan.abs() >= by - tolerance {
        return Ok(());
    }
    let (left, right) = (pan_label(-by), pan_label(by));
    Err(format!(
        "The {what} is at {}. Turn it left to {left} or right to {right}.",
        pan_label(pan)
    )
    .into())
}

/// The `what`, a loudness at `lufs` as the Loudness readout and exports measure it, is
/// `want`, give or take `tolerance`, all in LUFS, as they show it: "−14.2 LUFS",
/// "−∞ LUFS" for silence.
pub fn near_lufs(what: &str, lufs: f64, want: f64, tolerance: f64) -> Said {
    if (lufs - want).abs() <= tolerance {
        return Ok(());
    }
    let (now, want) = (lufs_text(lufs), lufs_text(want));
    Err(format!("The {what} is at {now}. Bring it to {want}.").into())
}

/// The last full play of the song as it is now, or how to measure one: a change since
/// the last needs another (v0.3 design §8).
pub fn full_play(seen: &Seen) -> Result<FullPlay, Cow<'static, str>> {
    seen.last_play.ok_or_else(|| {
        if seen.playing {
            "Let it play to the end to measure it.".into()
        } else {
            "Play the whole song to measure it.".into()
        }
    })
}

/// The Limiter took `db` or less off in `play`, give or take `tolerance`, as Largest
/// shows it, to a tenth of a dB; else it says how much, and `fix`.
pub fn limited(play: FullPlay, db: f32, tolerance: f32, fix: &str) -> Said {
    if play.limiter_db <= db + tolerance {
        return Ok(());
    }
    let took = signed(play.limiter_db, 1, false);
    Err(format!("The Limiter took off {took} dB in the last full play. {fix}").into())
}

/// `track` of `project` is heard: neither muted nor silenced by another track's solo.
pub fn audible(project: &Project, track: &Track) -> Said {
    let name = &track.name;
    if track.mute {
        Err(format!("The {name} track is muted. Click its M to hear it.").into())
    } else if project.any_solo() && !track.solo {
        Err(format!(
            "The {name} track is silent while another is soloed. Click that track's S to hear \
             them all."
        )
        .into())
    } else {
        Ok(())
    }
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
/// `tolerance`, as each bakes: without a DC offset or harmonics past [`MAX_HARMONICS`],
/// scaled to a peak of 1, so one only louder or shifted up or down doesn't count.
pub fn differ(a: &Wave, b: &Wave, tolerance: f32) -> bool {
    let (a, b) = (shape(a), shape(b));
    a.iter().zip(&b).any(|(a, b)| (a - b).abs() > tolerance)
}

/// `wave` as the harmonics its bake keeps: a curve's first [`MAX_HARMONICS`], its DC
/// offset dropped.
fn baked_harmonics(wave: &Wave) -> Cow<'_, Harmonics> {
    match wave {
        Wave::Harmonics(harmonics) => Cow::Borrowed(harmonics),
        Wave::Curve(curve) => Cow::Owned(Baker::new().curve_to_harmonics(curve)),
    }
}

/// The peak under which the bake counts a curve's cycle flat, and plays it silent (its
/// `SILENT_PEAK`).
const SILENT_PEAK: f32 = 1e-6;

/// `wave`'s baked cycle at [`SHAPE_POINTS`] even phases, scaled to a peak of 1 as the bake
/// scales it: all 0 for a wave it plays silent. As the bake does, Harmonics are taken
/// against their strongest first, so any harmonic above 0, however small, sounds; a
/// curve's cycle is silent under [`SILENT_PEAK`].
fn shape(wave: &Wave) -> Vec<f32> {
    let harmonics = baked_harmonics(wave);
    let strongest = harmonics.amps().iter().fold(0.0_f32, |m, &a| m.max(a));
    if strongest == 0.0 {
        return vec![0.0; SHAPE_POINTS];
    }
    let values: Vec<f32> = (0..SHAPE_POINTS)
        .map(|i| {
            let x = i as f32 / SHAPE_POINTS as f32;
            (harmonics.amps().iter().zip(harmonics.phases()))
                .enumerate()
                .map(|(k, (a, ph))| {
                    a / strongest * (std::f32::consts::TAU * (k + 1) as f32 * x + ph).sin()
                })
                .sum()
        })
        .collect();
    let peak = values.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let silent = match wave {
        Wave::Harmonics(_) => peak == 0.0,
        Wave::Curve(_) => peak * strongest <= SILENT_PEAK,
    };
    let scale = if silent { 0.0 } else { 1.0 / peak };
    values.into_iter().map(|v| v * scale).collect()
}

/// The stretches of values a held key reads of `envelope` without a jump, each its lowest
/// and highest: up to its sustain point and then that point's own value, or up to its
/// loop's end and then round the loop, or to its end and then its last value. Along a
/// stretch the values are the curve's at the bake's samples, and at its ends the value
/// after the jump it starts with and before the one it ends with. A jump (a Hold's step,
/// points at one time, the clock's to a sustain point or round a loop) reads no value
/// between its two: the bake leaves it a ramp of one sample, which plays it for a block at
/// most.
fn held_stretches(envelope: &Envelope) -> Vec<(f32, f32)> {
    let curve = envelope.curve();
    let x = |i: usize| curve.points()[i].x;
    let end = x(curve.points().len() - 1);
    let (spans, landing) = match envelope.sustain() {
        Some(Sustain::Point(i)) => (vec![(0.0, x(i))], curve.points()[i].y),
        Some(Sustain::Loop(a, b)) if x(b) > x(a) => {
            (vec![(0.0, x(b)), (x(a), x(b))], curve.eval(x(a)))
        }
        Some(Sustain::Loop(a, _)) => (vec![(0.0, x(a))], curve.eval(x(a))),
        None => (vec![(0.0, end)], curve.eval(end)),
    };
    // Each time once, though points at one time each find its jump.
    let mut jumps: Vec<f32> = (curve.points().iter())
        .map(|p| p.x)
        .filter(|&t| curve.arriving(t) != curve.eval(t))
        .collect();
    jumps.dedup();
    let mut stretches = vec![(landing, landing)];
    for (from, to) in spans {
        let cuts = jumps.iter().copied().filter(|&t| t > from && t < to);
        let starts = std::iter::once(from).chain(cuts.clone());
        let ends = cuts.chain(std::iter::once(to));
        for (s, e) in starts.zip(ends) {
            let first = (s * ENVELOPE_RATE).floor() as usize + 1;
            let inside = (first..)
                .map(|k| k as f32 / ENVELOPE_RATE)
                .take_while(|&t| t < e)
                .map(|t| curve.eval(t));
            let values = [curve.eval(s), curve.arriving(e)].into_iter().chain(inside);
            stretches.push(
                values.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                }),
            );
        }
    }
    stretches
}

/// The highest peak the keyframes play at, as `sound`'s Morph envelope blends them with
/// its key held (see [`held_stretches`]), each at the peak of 1 its bake gives it: 0 if
/// every blend it plays is silent, a keyframe it never reaches or only jumps past left
/// out. As playback does, a Morph position between two keyframes blends their cycles in a
/// line from one to the other.
pub fn morphed_peak(sound: &Sound) -> f32 {
    let shapes: Vec<Vec<f32>> = sound.waves().iter().map(shape).collect();
    let last = shapes.len() - 1;
    let reach = |morph: f32| morph.clamp(0.0, 1.0) * last as f32;
    let blend = |at: f32| {
        let k = (at as usize).min(last.saturating_sub(1));
        let (a, b) = (&shapes[k], &shapes[(k + 1).min(last)]);
        let t = at - k as f32;
        (a.iter().zip(b)).fold(0.0_f32, |m, (a, b)| m.max((a + t * (b - a)).abs()))
    };
    // Between two keyframes a blend's peak is highest at an end of the stretch it covers:
    // where the Morph turns, or at a keyframe.
    let stretch = |(low, high): (f32, f32)| {
        let (low, high) = (reach(low), reach(high));
        let keyframes = (low.floor() as usize + 1..).map(|k| k as f32);
        (std::iter::once(low).chain(keyframes.take_while(move |&k| k < high)))
            .chain(std::iter::once(high))
            .map(blend)
            .fold(0.0, f32::max)
    };
    (held_stretches(&sound.morph).into_iter())
        .map(stretch)
        .fold(0.0, f32::max)
}

/// How bright `wave` is: where its energy centres among its harmonics, as a harmonic
/// number. A sine's is 1, and the more energy its higher harmonics hold, the higher it is:
/// a square's is near 3, a saw's near 4. A curve is read as Harmonics over the wave would
/// make it; a silent wave's is 0.
pub fn brightness(wave: &Wave) -> f32 {
    let harmonics = baked_harmonics(wave);
    let (mut weighted, mut energy) = (0.0, 0.0);
    for (n, a) in (1..).zip(harmonics.amps()) {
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

/// `envelope`'s value `t` seconds into a note held down, as playback reads it: its bake,
/// read by an `EnvelopeClock`. At a sustain point it waits, holding that point's own
/// value, and round a loop it goes again, back at its start as it reaches its end.
pub fn value_at(envelope: &Envelope, t: f32) -> f32 {
    read(&BakedEnvelope::bake(envelope), t)
}

/// What a clock reads of `baked` `t` seconds after its key went down, the key held.
fn read(baked: &BakedEnvelope, t: f32) -> f32 {
    let mut clock = EnvelopeClock::START;
    clock.advance(baked, t);
    clock.value(baked)
}

/// Where `envelope`, its key held down, first reaches the highest value it reaches, give
/// or take float error: its time in seconds, and that value, as playback reads it (see
/// [`held`]).
pub fn peak(envelope: &Envelope) -> Point {
    let reads = held(envelope, 0.0);
    let top = (reads.iter()).fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
    (reads.into_iter())
        .find(|read| read.y >= top - TIE)
        .expect("a held key reads something")
}

/// How far apart [`peak`] takes two reads of one value to be at most: through the bake,
/// they can differ in their last places.
const TIE: f32 = 1e-6;

/// The highest value `envelope` takes from `t` seconds on, its key held down, as playback
/// reads it (see [`held`]).
pub fn highest_from(envelope: &Envelope, t: f32) -> f32 {
    (held(envelope, t).into_iter()).fold(f32::NEG_INFINITY, |m, p| m.max(p.y))
}

/// The highest value `envelope` takes in its first `t` seconds, its key held down, as
/// playback reads it (see [`held`]).
pub fn highest_until(envelope: &Envelope, t: f32) -> f32 {
    // As in `lowest_until`: the places `held` lists, and `t`, hold its highest.
    (held(envelope, 0.0).into_iter())
        .filter(|p| p.x <= t)
        .fold(value_at(envelope, t), |m, p| m.max(p.y))
}

/// The lowest value `envelope` takes in its first `t` seconds, its key held down, as
/// playback reads it (see [`held`]).
pub fn lowest_until(envelope: &Envelope, t: f32) -> f32 {
    // Between the places `held` lists the clock's line runs one way, so they and `t`
    // hold its lowest.
    (held(envelope, 0.0).into_iter())
        .filter(|p| p.x <= t)
        .fold(value_at(envelope, t), |m, p| m.min(p.y))
}

/// Each place where what a key held down reads of `envelope`, from `t` seconds on, can top
/// out or bottom out, as playback reads it (an `EnvelopeClock` reading its bake), in time
/// order: its time and value. The clock runs along the bake, straight lines between its
/// samples ([`ENVELOPE_RATE`] a second), in runs: from `t` (or the key going down) to
/// where it stops or wraps, then round a loop. Along a run it can top out or bottom out
/// only at the run's start, at a sample, or nearing the run's end, which it never quite
/// reads; where it jumps, at the value it jumps to. So a spike between two samples is
/// never heard. The runs, each read so:
/// - to a sustain point, then that point's own value, at its own time, never a later
///   point's at the same time, which the curve jumps to;
/// - to a loop's end, then from its start to its end again, each time it wraps: one pass,
///   from the end or `t`, if later;
/// - for a loop of no length, to it, then its value;
/// - without a sustain, to the end, then the last sample's value.
fn held(envelope: &Envelope, t: f32) -> Vec<Point> {
    let baked = BakedEnvelope::bake(envelope);
    let read_at = |time: f32, x: f32| Point::new(time, read(&baked, x));
    // A run's start is read already; its samples, then its end, neared at `near`, all
    // `shift` later.
    let run = |reads: &mut Vec<Point>, (from, to): (f32, f32), near: f32, shift: f32| {
        reads.extend(samples(from, to).map(|(time, x)| read_at(shift + time, x)));
        reads.push(Point::new(shift + to, near));
    };
    let stop = |at: f32| nearing(envelope.curve(), &baked, at);
    let mut reads = vec![read_at(t, t)];
    match baked.sustain() {
        Some(BakedSustain::Point { time, value }) => {
            if time > t {
                run(&mut reads, (t, time), stop(time), 0.0);
                reads.push(Point::new(time, value));
            }
        }
        Some(BakedSustain::Loop(a, b)) if b > a => {
            if b > t {
                run(&mut reads, (t, b), stop(b), 0.0);
            }
            let shift = t.max(b) - a;
            reads.push(read_at(shift + a, a));
            run(&mut reads, (a, b), stop(b), shift);
        }
        // A loop of no length: the clock comes to it as to the end, and holds there,
        // reading the bake at its point: at the curve's end, the later point's own value.
        Some(BakedSustain::Loop(a, _)) => {
            if a > t {
                run(&mut reads, (t, a), baked.value_at(a.next_down()), 0.0);
                reads.push(Point::new(a, baked.value_at(a)));
            }
        }
        None => {
            let end = baked.end();
            if end > t {
                run(&mut reads, (t, end), baked.value_at(end.next_down()), 0.0);
                reads.push(read_at(end, end));
            }
        }
    }
    reads
}

/// The value a held key's clock nears as it comes to `stop`, a sustain point or a loop's
/// end, where it stops or wraps, never quite reading it: where the curve jumps there,
/// the value it arrives with, which the clock eases toward over the last sample, so the
/// jump isn't heard; elsewhere the bake's own line, on toward its next sample.
fn nearing(curve: &Curve, baked: &BakedEnvelope, stop: f32) -> f32 {
    let arriving = curve.arriving(stop);
    if arriving == curve.eval(stop) {
        baked.value_at(stop.next_down())
    } else {
        arriving
    }
}

/// The bake's samples after `from` and before `to`: each one's time, and where to read it,
/// at that time or just before it, never just past it, where rounding would lean towards
/// the next sample, which the clock may never reach.
fn samples(from: f32, to: f32) -> impl Iterator<Item = (f32, f32)> {
    let first = (from * ENVELOPE_RATE).floor() as usize + 1;
    (first..)
        .map(|k| {
            let time = k as f32 / ENVELOPE_RATE;
            let mut x = time;
            while x * ENVELOPE_RATE > k as f32 {
                x = x.next_down();
            }
            (time, x)
        })
        .take_while(move |&(time, _)| time < to)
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

/// The last instrument saved into My instruments, if saved since `base`.
pub fn saved<'s>(now: &'s Seen, base: &Seen) -> Result<&'s Instrument, Cow<'static, str>> {
    (now.saved.as_deref())
        .filter(|_| now.saves > base.saves)
        .ok_or_else(|| "Save your sound into My instruments with Save as….".into())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use synth_core::curve::{Handle, Interp, Point};
    use synth_core::instrument::NoiseFilter;
    use synth_core::mix::SEND_OFF_DB;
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
            saves: saved.len() as u64,
            saved: (saved.last()).map(|&name| Arc::new(Instrument::new(name, Sound::init()))),
            sevenths: false,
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
        let cases: [(Unit, f32, &str); 33] = [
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
            (RATIO, 4.0, "4.0:1"),
            (RATIO, 2.5, "2.5:1"),
            (PAN, 0.0, "C"),
            (PAN, -0.3, "L30"),
            (PAN, 0.3, "R30"),
            (SEND, SEND_OFF_DB, "−∞ dB"),
            (SEND, -9.2, "−9 dB"),
            (SEND, 3.0, "+3 dB"),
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
        assert_eq!(
            said(over("Ratio", 2.0, 4.0, 0.05, RATIO)),
            "The Ratio is at 2.0:1. Turn it up over 4.0:1."
        );
        assert_eq!(
            said(over("Lead's Reverb send", SEND_OFF_DB, -20.0, 0.5, SEND)),
            "The Lead's Reverb send is at −∞ dB. Turn it up over −20 dB."
        );
        // Within half a dB, a send shown at −20 dB passes.
        assert_eq!(over("Lead's Delay send", -20.4, -20.0, 0.5, SEND), Ok(()));
        assert_eq!(
            said(near("Bass's pan", 0.4, 0.0, 0.1, PAN)),
            "The Bass's pan is at R40. Turn it to C."
        );
    }

    #[test]
    fn a_pan_off_the_centre_counts_either_way() {
        assert_eq!(panned("Pad's pan", -0.3, 0.3, 0.005), Ok(()));
        assert_eq!(
            panned("Pad's pan", 0.296, 0.3, 0.005),
            Ok(()),
            "shown as R30"
        );
        assert_eq!(
            said(panned("Pad's pan", 0.0, 0.3, 0.005)),
            "The Pad's pan is at C. Turn it left to L30 or right to R30."
        );
        assert_eq!(
            said(panned("Lead's pan", -0.2, 0.3, 0.005)),
            "The Lead's pan is at L20. Turn it left to L30 or right to R30."
        );
    }

    #[test]
    fn a_full_play_is_needed_and_the_limiter_is_read_to_a_tenth() {
        let mut now = seen(Project::default(), &[]);
        assert_eq!(
            said(full_play(&now).map(|_| ())),
            "Play the whole song to measure it."
        );
        now.playing = true;
        assert_eq!(
            said(full_play(&now).map(|_| ())),
            "Let it play to the end to measure it."
        );
        let play = FullPlay {
            lufs: -14.0,
            limiter_db: 4.23,
        };
        now.last_play = Some(play);
        assert_eq!(full_play(&now), Ok(play));
        assert_eq!(
            said(limited(play, 1.0, 0.05, "Turn the faders down.")),
            "The Limiter took off 4.2 dB in the last full play. Turn the faders down."
        );
        let shown_as_one = FullPlay {
            limiter_db: 1.04,
            ..play
        };
        assert_eq!(limited(shown_as_one, 1.0, 0.05, ""), Ok(()));
        let past = FullPlay {
            limiter_db: 1.06,
            ..play
        };
        assert!(limited(past, 1.0, 0.05, "").is_err());
    }

    #[test]
    fn a_track_muted_or_left_out_by_a_solo_is_not_heard() {
        let mut song = Project::default();
        song.track_mut(0).unwrap().name = "Lead".to_owned();
        song.add_track(Track::new("Bass", Instrument::init()))
            .unwrap();
        let heard = |song: &Project, i: usize| audible(song, &song.tracks()[i]);
        assert_eq!(heard(&song, 0), Ok(()));
        song.track_mut(0).unwrap().mute = true;
        assert_eq!(
            said(heard(&song, 0)),
            "The Lead track is muted. Click its M to hear it."
        );
        song.track_mut(0).unwrap().mute = false;
        song.track_mut(1).unwrap().solo = true;
        assert_eq!(
            said(heard(&song, 0)),
            "The Lead track is silent while another is soloed. Click that track's S to hear \
             them all."
        );
        assert_eq!(heard(&song, 1), Ok(()), "the soloed one is heard");
    }

    #[test]
    fn a_loudness_is_read_in_lufs_from_its_f64() {
        assert_eq!(near_lufs("loudness", -14.9, -14.0, 1.0), Ok(()));
        assert_eq!(
            said(near_lufs("loudness", -19.04, -14.0, 1.0)),
            "The loudness is at −19.0 LUFS. Bring it to −14.0 LUFS."
        );
        assert_eq!(
            said(near_lufs("loudness", f64::NEG_INFINITY, -14.0, 1.0)),
            "The loudness is at −∞ LUFS. Bring it to −14.0 LUFS."
        );
        // Kept as an f64: just past the tolerance fails, where an f32 would round it in.
        assert!(near_lufs("loudness", -15.000_000_001, -14.0, 1.0).is_err());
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
        // Shifted up, a curve bakes as it did, its DC offset dropped: no change.
        let Wave::Curve(sine) = &curve else {
            unreachable!()
        };
        let raised = sine.points().iter().map(|p| Point::new(p.x, p.y + 0.3));
        let raised = Curve::new(raised.collect(), sine.segs().to_vec()).unwrap();
        assert!(!differ(&Wave::Curve(raised), &curve, 0.05));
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
        assert!((top.x - 17.0 / 54.0).abs() <= 0.001, "peaks at {top:?}");
        assert!((top.y - 4.0 / 9.0).abs() < 1e-4);
        assert!((value_at(&swell, top.x) - 4.0 / 9.0).abs() < 1e-4);
        assert_eq!(over("Amp's peak", top.x, 0.3, 0.0, SECONDS), Ok(()));
    }

    #[test]
    fn a_spike_shorter_than_the_bakes_step_is_not_heard() {
        // Jumping up at 0.4004 s and back by 0.4008 s, between two of the bake's samples,
        // 1 ms apart: the curve reaches 1, but playback only 0.5.
        let spike = &[
            (0.0, 0.0),
            (0.05, 0.5),
            (0.4004, 0.5),
            (0.4004, 1.0),
            (0.4008, 0.5),
            (1.0, 0.5),
        ];
        let spike = drawn(spike, &[], Some(Sustain::Point(5)));
        assert_eq!(spike.curve().eval(0.4004), 1.0, "the curve itself spikes");
        let top = peak(&spike);
        assert!(
            (top.x - 0.05).abs() < 1e-6 && (top.y - 0.5).abs() < 1e-6,
            "{top:?}"
        );
        assert!((highest_from(&spike, 0.3) - 0.5).abs() < 1e-6);
        assert!((value_at(&spike, 0.4004) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn where_the_clock_starts_stops_or_wraps_between_two_samples_counts() {
        // Falling from 1 at 0.1 s to 0 at 1.1 s: at 0.5005 s it is at 0.5995, over the
        // sample after it, 0.599 at 0.501 s.
        let falling = drawn(&[(0.0, 0.0), (0.1, 1.0), (1.1, 0.0)], &[], None);
        assert!((highest_from(&falling, 0.5005) - 0.5995).abs() < 1e-4);
        // A sustain point at 0.2995 s, its top: the clock stops there and holds it, so the
        // peak is at 0.2995 s, not at the next sample, 0.3 s.
        let early = drawn(
            &[(0.0, 0.0), (0.2995, 1.0), (1.0, 0.0)],
            &[],
            Some(Sustain::Point(1)),
        );
        assert_eq!(peak(&early), Point::new(0.2995, 1.0));
        assert!(over("Amp's peak", peak(&early).x, 0.3, 0.0, SECONDS).is_err());
        // A loop from 0.5005 s, on the way down from 1 at 0.4 s to 0 at 1 s: round it
        // again, the clock wraps to its start, at 0.8325, over its first sample, 0.8317.
        let late = drawn(
            &[(0.0, 0.0), (0.4, 1.0), (0.5005, 0.8325), (1.0, 0.0)],
            &[],
            Some(Sustain::Loop(2, 3)),
        );
        assert!((highest_from(&late, 0.7) - 0.8325).abs() < 1e-4);
    }

    /// A drawn envelope of 2 to 6 points from 0 s: each the last's time or up to 0.4 s
    /// later (often under 2 ms, so jumps, short loops and points between the bake's
    /// samples are common), each segment straight, Hold or Bézier, any sustain.
    fn any_envelope() -> impl proptest::strategy::Strategy<Value = Envelope> {
        use proptest::prelude::*;
        let gap = prop_oneof![Just(0.0_f32), 0.00001_f32..0.002, 0.002_f32..0.4];
        let handle = (0.0_f32..=1.0, -0.5_f32..0.5).prop_map(|(t, dy)| Handle { t, dy });
        let seg = prop_oneof![
            Just(Interp::Linear),
            Just(Interp::Hold),
            (handle.clone(), handle).prop_map(|(c1, c2)| Interp::Bezier { c1, c2 }),
        ];
        (2_usize..=6).prop_flat_map(move |n| {
            let sustain = prop_oneof![
                Just(None),
                (0..n).prop_map(|i| Some(Sustain::Point(i))),
                (0..n - 1).prop_flat_map(
                    move |a| (a + 1..n).prop_map(move |b| { Some(Sustain::Loop(a, b)) })
                ),
            ];
            // Or a loop of no length: a second point at a point's own time, of another
            // value (most often off the grid, often at the end), the loop from one to the
            // other.
            let tie = prop::option::weighted(0.25, (1..n, 0.0_f32..=1.0, seg.clone()));
            (
                0.0_f32..=1.0,
                prop::collection::vec((gap.clone(), 0.0_f32..=1.0), n - 1),
                prop::collection::vec(seg.clone(), n - 1),
                sustain,
                tie,
            )
                .prop_map(|(first, rest, mut segs, mut sustain, tie)| {
                    let mut points = vec![Point::new(0.0, first)];
                    for (gap, y) in rest {
                        points.push(Point::new(points[points.len() - 1].x + gap, y));
                    }
                    if let Some((k, y, seg)) = tie {
                        points.insert(k + 1, Point::new(points[k].x, y));
                        segs.insert(k, seg);
                        sustain = Some(Sustain::Loop(k, k + 1));
                    }
                    Envelope::new(Curve::new(points, segs).unwrap(), sustain).unwrap()
                })
        })
    }

    /// The reads of playback's own clock, per sample at 48 kHz, along `envelope` held down
    /// from `t` seconds for `seconds`: each one's time and value, the first at `t`.
    fn played(envelope: &Envelope, t: f32, seconds: f64) -> Vec<(f64, f32)> {
        use synth_core::envelope::{BakedEnvelope, EnvelopeClock};
        const RATE: f64 = 48_000.0;
        let baked = BakedEnvelope::bake(envelope);
        let mut clock = EnvelopeClock::START;
        clock.advance(&baked, t);
        (0..=(seconds * RATE).ceil() as usize)
            .map(|i| {
                let read = (f64::from(t) + i as f64 / RATE, clock.value(&baked));
                clock.advance(&baked, (1.0 / RATE) as f32);
                read
            })
            .collect()
    }

    /// What the helpers say of `envelope` held down, from 0 s and from `t`, is what
    /// playback's clock reads, sample by sample: the highest it reaches from `t` on, where
    /// it first reaches its top, the lowest it reaches by `t`, and its value at any time.
    /// Playback reads in 48 kHz steps, so it can fall short of a top or a bottom it only
    /// nears (a loop's end, a sustain point) by as much as the clock's line moves in a
    /// step: a 48th of the bake's steepest step, or more on its way into a stop on a jump.
    fn read_as_played(
        envelope: &Envelope,
        t: f32,
    ) -> Result<(), proptest::test_runner::TestCaseError> {
        use proptest::prop_assert;
        use synth_core::envelope::{BakedEnvelope, BakedSustain, ENVELOPE_RATE};
        let baked = BakedEnvelope::bake(envelope);
        let curve = envelope.curve();
        let sample = |k: usize| baked.value_at(k as f32 / ENVELOPE_RATE);
        let steepest = (0..=(baked.end() * ENVELOPE_RATE).ceil() as usize)
            .map(|k| (sample(k + 1) - sample(k)).abs())
            .fold(0.0_f32, f32::max);
        let (lap, stop) = match baked.sustain() {
            Some(BakedSustain::Loop(a, b)) => (b - a, Some(b).filter(|&b| b > a)),
            Some(BakedSustain::Point { time, .. }) => (0.0, Some(time)),
            None => (0.0, None),
        };
        // Into a stop on a jump, the clock eases from the last sample before it.
        let easing = stop
            .filter(|&s| curve.arriving(s) != curve.eval(s))
            .map_or(0.0, |s| {
                let from = ((s * ENVELOPE_RATE).ceil() - 1.0).max(0.0) / ENVELOPE_RATE;
                (curve.arriving(s) - baked.value_at(from)).abs() / (s - from).max(1e-9)
            });
        let short = (steepest * ENVELOPE_RATE + easing) / 48_000.0 + 1e-4;
        let seconds = f64::from((baked.end() - t).max(0.0) + lap) + 0.01;
        let top =
            |reads: &[(f64, f32)]| reads.iter().fold(f32::NEG_INFINITY, |m, &(_, v)| m.max(v));

        let from = played(envelope, t, seconds);
        let (said, heard) = (highest_from(envelope, t), top(&from));
        prop_assert!(
            said >= heard - 1e-4 && said <= heard + short,
            "{said} said, {heard} heard"
        );
        let read = played(envelope, 0.0, seconds + f64::from(t));
        let (said, heard) = (peak(envelope), top(&read));
        prop_assert!(
            said.y >= heard - 1e-4 && said.y <= heard + short,
            "{said:?} said, {heard} heard"
        );
        let near = 1.0 / 48_000.0 + 2e-6;
        let x = f64::from(said.x);
        prop_assert!(
            read.iter()
                .any(|&(at, v)| (at - x).abs() <= near && v >= said.y - short),
            "nothing near the top at {said:?}"
        );
        let top = highest_from(envelope, 0.0);
        let early = (read.iter()).find(|&&(at, v)| at < x - 0.001 - near && v > top - TIE + 1e-6);
        prop_assert!(early.is_none(), "{early:?} heard before {said:?}");
        // The lowest by `t`: what is heard up to it, give or take a step's move, as at a
        // top.
        let bottom = (read.iter())
            .filter(|&&(at, _)| at <= f64::from(t))
            .fold(f32::INFINITY, |m, &(_, v)| m.min(v));
        let said = lowest_until(envelope, t);
        prop_assert!(
            said <= bottom + 1e-4 && said >= bottom - short,
            "{said} said lowest by {t}, {bottom} heard"
        );

        // One step to a time lands where many small ones do, but within a float's
        // last place of a stop or a wrap, where either side may be read.
        let jumps = |at: f64| {
            stop.is_some_and(|s| {
                let (from, lap) = (at - f64::from(s), f64::from(lap));
                from.abs() < 1e-5
                    || (lap > 0.0 && from > 0.0 && (from % lap < 1e-5 || lap - from % lap < 1e-5))
            }) || (at - f64::from(baked.end())).abs() < 1e-5
        };
        for &(at, v) in read.iter().step_by(997).filter(|&&(at, _)| !jumps(at)) {
            let said = value_at(envelope, at as f32);
            prop_assert!(
                (said - v).abs() <= 1e-3 + steepest * 0.01,
                "at {at}: {said} said, {v} heard"
            );
        }
        Ok(())
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig {
            cases: 400,
            rng_seed: proptest::test_runner::RngSeed::Fixed(15),
            ..proptest::prelude::ProptestConfig::default()
        })]

        #[test]
        fn a_held_key_is_read_as_playback_reads_it(
            envelope in any_envelope(),
            t in proptest::prop_oneof![proptest::strategy::Just(0.0_f32), 0.0_f32..3.0],
        ) {
            read_as_played(&envelope, t)?;
        }
    }

    #[test]
    fn a_loop_ending_at_the_envelopes_end_between_two_samples_is_read_as_played() {
        // Found by the test above: a clock a float's last place short of the loop's end
        // read the envelope's last sample, past it.
        let points = vec![
            Point::new(0.0, 0.0),
            Point::new(0.146_212_01, 0.0),
            Point::new(0.146_222_01, 0.831_809),
        ];
        let handle = Handle { t: 0.0, dy: 0.0 };
        let bend = Interp::Bezier {
            c1: handle,
            c2: handle,
        };
        let curve = Curve::new(points, vec![Interp::Linear, bend]).unwrap();
        let envelope = Envelope::new(curve, Some(Sustain::Loop(1, 2))).unwrap();
        read_as_played(&envelope, 0.0).unwrap();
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
        // So does a top past a loop's end; one inside it counts, the end neared as the
        // clock wraps.
        assert_eq!(peak(&at(&points, Some(Sustain::Loop(1, 2)))).x, 0.1);
        assert_eq!(peak(&at(&points, Some(Sustain::Loop(1, 3)))).x, 0.6);

        // From 0.3 s on: held at 0.8 at its sustain point, or round the loop's top at 1.
        let held = at(&points, Some(Sustain::Point(2)));
        assert_eq!(highest_from(&held, 0.3), 0.8);
        let looped = highest_from(&at(&points, Some(Sustain::Loop(1, 3))), 0.7);
        assert!((looped - 1.0).abs() < 1e-6, "{looped}");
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
        // A linear segment into the loop's end is neared as the clock wraps: it rises
        // to 1.
        let ramp = drawn(
            &[(0.0, 0.0), (0.5, 0.0), (1.0, 1.0), (1.2, 0.0)],
            &[],
            Some(Sustain::Loop(1, 2)),
        );
        assert!((highest_from(&ramp, 0.2) - 1.0).abs() < 1e-6);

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
