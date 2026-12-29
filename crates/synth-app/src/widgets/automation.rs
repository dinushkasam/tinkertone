//! An automation lane (beta design §3.3, v0.5 design §4): under a track's lane in
//! Arrange, the line its volume, pan, a send, its brightness or an effect's setting
//! follows, through its points; or under the Master row, the master's volume's, one of its
//! effects' settings', or one of a return's.
//!
//! - Click the lane: a point there, on the snap, at the value its height stands for (the
//!   point already on that tick takes the value).
//! - Drag a point: it moves along the snap, between its neighbours, and up or down; it
//!   lands once, on release.
//! - Click a point (or Tab to it and press Enter): its value's field and Delete point.
//!   With the focus, ← → move it a snap step and ↑ ↓ change its value; the app's Delete
//!   deletes it ([`FocusedPoint`]).

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Align2, Button, DragValue, FontId, Id, Key, Popup, PopupCloseBehavior, Rect, Sense, Shape,
    Stroke, Ui, WidgetInfo, pos2, vec2,
};
use synth_core::automation::{BusParam, EffectParam, Line, LineScale, Param, Point};
use synth_core::lfo::{self, Lfo, LfoRate, LfoTarget};
use synth_core::mix::Returns;
use synth_core::song::Project;

use super::ARROWS;
use super::knob::Travel;
use super::timeline::{self, TimeAxis};
use crate::actions;
use crate::mixer::{
    db_text, hz_text, ms_text, nearest_note, percent, return_name, seconds, send_text, signed,
};
use crate::sound::{cents, lfo_db, lfo_hz, octaves};
use crate::theme;
use crate::tracks::{name_stand_in, pan_label};
use crate::transport::{Snap, position_text};

/// A point's radius, and the room it needs inside the lane's top and bottom where the lane
/// is tall enough: never more than a quarter of its height, so a low lane keeps half its
/// height for the values, the right way up.
const POINT_RADIUS: f32 = 4.0;
/// How much ↑ or ↓ changes a focused point's value.
const GAIN_STEP_DB: f32 = 1.0;
const PAN_STEP: f32 = 0.05;
const OCTAVE_STEP: f32 = 0.1;
/// An LFO lane's step, along its travel.
const LFO_STEP: f32 = 0.05;
pub const HINT: &str = "Click to add a point · drag one to move it · click one to set its value \
                        or delete it";

/// The automation point with the keyboard's focus, for the app's Delete.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusedPoint {
    /// Its widget, which must still have the focus.
    pub id: Id,
    pub target: Target,
    pub tick: u32,
}

/// Whose lanes a row of Arrange shows: a track's, or the master's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Track(usize),
    Master,
}

/// What a lane automates: a track's setting, or a bus's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Track(usize, Param),
    Bus(BusParam),
}

impl Target {
    /// Its line in `project`.
    pub fn line(self, project: &Project) -> &Line {
        match self {
            Target::Track(track, param) => project.tracks()[track].automation().line(param),
            Target::Bus(param) => project.bus_automation().line(param),
        }
    }

    /// Sets its point at `tick` ([`Project::set_point`]).
    pub fn set(self, project: &mut Project, tick: u32, value: f32) -> bool {
        match self {
            Target::Track(track, param) => project.set_point(track, param, tick, value),
            Target::Bus(param) => project.set_bus_point(param, tick, value),
        }
    }

    /// Moves its point at `from` to `to` ([`Project::move_point`]).
    pub fn move_point(self, project: &mut Project, from: u32, to: Point) -> bool {
        match self {
            Target::Track(track, param) => project.move_point(track, param, from, to),
            Target::Bus(param) => project.move_bus_point(param, from, to),
        }
    }

    /// Removes its point at `tick` ([`Project::remove_point`]).
    pub fn remove(self, project: &mut Project, tick: u32) -> bool {
        match self {
            Target::Track(track, param) => project.remove_point(track, param, tick),
            Target::Bus(param) => project.remove_bus_point(param, tick),
        }
    }

    /// Its values' range.
    pub fn range(self) -> std::ops::RangeInclusive<f32> {
        match self {
            Target::Track(_, param) => param.range(),
            Target::Bus(param) => param.range(),
        }
    }

    /// Its setting where no line moves it, as its line holds it: the fader's or the
    /// knob's.
    pub fn held(self, project: &Project) -> f32 {
        match self {
            Target::Track(track, param) => project.tracks()[track].setting(param),
            Target::Bus(param) => project.bus_setting(param),
        }
    }

    /// What its lane is called in its owner's menu, and what its points are named after.
    pub fn name(self, project: &Project) -> String {
        match self {
            Target::Track(_, param) => param_name(param, project.returns()),
            Target::Bus(param) => bus_param_name(param, project.returns()),
        }
    }

    /// Its whole name, as its lane's and points' names begin: "Track 1 volume", "Master
    /// EQ peak gain", "Reverb 2 decay" (a return's lanes are under the Master row, but
    /// named for the return).
    pub fn full_name(self, project: &Project) -> String {
        let what = in_sentence(&self.name(project));
        match self {
            Target::Track(track, _) => {
                let t = &project.tracks()[track];
                let owner = name_stand_in(&t.name, track).unwrap_or_else(|| t.name.clone());
                format!("{owner} {what}")
            }
            Target::Bus(BusParam::Return(..)) => self.name(project),
            Target::Bus(_) => format!("Master {what}"),
        }
    }

    /// The effect setting it moves, if it moves one.
    fn effect(self) -> Option<EffectParam> {
        match self {
            Target::Track(_, Param::Effect(e))
            | Target::Bus(BusParam::Master(e) | BusParam::Return(_, e)) => Some(e),
            _ => None,
        }
    }

    /// A value as a point's tooltip and field show it: an LFO's in its rate's or depth's
    /// unit, as the LFO in `project` is now set.
    fn value_text(self, project: &Project, value: f32) -> String {
        match self {
            Target::Track(track, param @ (Param::LfoRate(n) | Param::LfoDepth(n))) => {
                match project.tracks()[track].lfo(n) {
                    Some(lfo) => lfo_text(param, lfo, value),
                    None => percent(value),
                }
            }
            Target::Track(_, param) => value_text(param, value),
            Target::Bus(BusParam::MasterGain) => db_text(value),
            Target::Bus(BusParam::Master(e) | BusParam::Return(_, e)) => {
                effect_text(e, e.from_line(value))
            }
        }
    }

    /// How much ↑ or ↓ changes a focused point's value.
    fn step(self) -> f32 {
        match self {
            Target::Track(_, Param::Gain | Param::Send(_)) => GAIN_STEP_DB,
            Target::Track(_, Param::Pan) => PAN_STEP,
            Target::Track(_, Param::Brightness) => OCTAVE_STEP,
            Target::Track(_, Param::LfoRate(_) | Param::LfoDepth(_)) => LFO_STEP,
            Target::Bus(BusParam::MasterGain) => GAIN_STEP_DB,
            // A fiftieth of an effect setting's travel.
            _ => {
                let range = self.range();
                (range.end() - range.start()) / 50.0
            }
        }
    }

    /// Its point's field: how fast a drag moves it, its decimals and its unit. An effect
    /// setting's field is in its own units instead ([`effect_field`]).
    fn field(self) -> (f64, usize, &'static str) {
        match self {
            Target::Track(_, Param::Gain | Param::Send(_)) => (0.1, 1, " dB"),
            Target::Track(_, Param::Pan) => (0.01, 2, ""),
            Target::Track(_, Param::Brightness) => (0.01, 2, " octaves"),
            Target::Track(_, Param::LfoRate(_) | Param::LfoDepth(_)) => (0.002, 3, ""),
            _ => (0.1, 1, " dB"),
        }
    }

    /// Its point's field's help.
    fn help(self) -> &'static str {
        match self {
            Target::Track(_, Param::Gain) => {
                "The volume here, −60 to +12 dB: drag, or click to type."
            }
            Target::Track(_, Param::Pan) => {
                "Where the track sits here, −1 (left) to 1 (right): drag, or click to type."
            }
            Target::Track(_, Param::Send(_)) => {
                "How much goes to the return here, −60 (none) to +12 dB: drag, or click to \
                 type."
            }
            Target::Track(_, Param::Brightness) => {
                "How far the tone filter's cutoff moves here, −4 to +4 octaves: drag, or click \
                 to type."
            }
            Target::Track(_, Param::LfoRate(_)) => {
                "How fast the LFO cycles here, from its slowest at the bottom to its fastest at \
                 the top: drag, or click to type it in Hz or as a note value."
            }
            Target::Track(_, Param::LfoDepth(_)) => {
                "How far the LFO moves its target here, from none at the bottom to its most at \
                 the top: drag, or click to type it in the target's unit."
            }
            Target::Bus(BusParam::MasterGain) => {
                "The master's volume here, −60 to +12 dB: drag, or click to type."
            }
            _ => "The setting here: drag, or click to type.",
        }
    }

    /// The LFO an LFO lane moves, if it is one and the LFO is on.
    fn lfo(self, project: &Project) -> Option<(Param, Lfo)> {
        match self {
            Target::Track(track, param @ (Param::LfoRate(n) | Param::LfoDepth(n))) => {
                project.tracks()[track].lfo(n).map(|lfo| (param, *lfo))
            }
            _ => None,
        }
    }
}

/// An LFO lane's `place` as its LFO, `lfo`, reads it: a rate in Hz, or the note value
/// nearest it ("≈ 1/8" between them); a depth in its target's unit.
fn lfo_text(param: Param, lfo: &Lfo, place: f32) -> String {
    match param {
        Param::LfoRate(_) => match lfo::rate_at(place, lfo.rate) {
            LfoRate::Hz(hz) => lfo_hz(hz),
            LfoRate::Note(value) => {
                let (nearest, name, _) = nearest_note(value);
                if (nearest / value - 1.0).abs() < 1e-3 {
                    name.to_owned()
                } else {
                    format!("≈ {name}")
                }
            }
        },
        _ => {
            let depth = lfo::depth_at(place, lfo.target);
            match lfo.target {
                LfoTarget::Pitch => cents(depth),
                LfoTarget::Volume => lfo_db(depth),
                LfoTarget::Filter => octaves(depth),
                LfoTarget::Pan => percent(depth),
            }
        }
    }
}

/// A typed LFO value, in `lfo`'s unit (Hz or a note value such as "1/8" for a rate, the
/// target's unit for a depth), as a place along its lane.
fn lfo_place(param: Param, lfo: &Lfo, text: &str) -> Option<f64> {
    let number = |text: &str| {
        let text = text
            .trim()
            .trim_end_matches(|c: char| c.is_alphabetic() || c == '%');
        text.trim().replace('−', "-").parse::<f32>().ok()
    };
    let place = match (param, lfo.rate) {
        (Param::LfoRate(_), LfoRate::Hz(_)) => lfo::rate_place(LfoRate::Hz(number(text)?)),
        (Param::LfoRate(_), LfoRate::Note(_)) => {
            let name = text.trim().trim_start_matches('≈').trim();
            let value = crate::mixer::NOTE_VALUES.iter().find(|n| n.1 == name)?.0;
            lfo::rate_place(LfoRate::Note(value))
        }
        _ => {
            let depth = number(text)?;
            let depth = if lfo.target == LfoTarget::Pan {
                depth / 100.0
            } else {
                depth
            };
            lfo::depth_place(depth, lfo.target)
        }
    };
    Some(f64::from(place))
}

/// A lane's name as it reads inside a sentence: "reverb 2 send", but "LFO 1 rate".
pub fn in_sentence(name: &str) -> String {
    let first = name.split(' ').next().unwrap_or_default();
    if first.len() > 1 && first.chars().all(|c| c.is_ascii_uppercase()) {
        name.to_owned()
    } else {
        name.to_lowercase()
    }
}

/// What the lane of `param`, under the Master row, is called in its menu: "Volume", "EQ
/// peak gain", or a return's setting by the return in `returns`, as "Reverb 2 decay".
pub fn bus_param_name(param: BusParam, returns: &Returns) -> String {
    match param {
        BusParam::MasterGain => "Volume".to_owned(),
        BusParam::Master(e) => effect_name(e).to_owned(),
        BusParam::Return(n, e) => {
            format!(
                "{} {}",
                return_name(returns, usize::from(n)),
                effect_name(e)
            )
        }
    }
}

/// An effect setting's name, as its lane is called: "EQ peak gain", "Compressor ratio",
/// and a return's setting's as it follows the return's name: "decay", "feedback".
pub fn effect_name(e: EffectParam) -> &'static str {
    match e {
        EffectParam::LowCutHz => "EQ low cut frequency",
        EffectParam::LowShelfHz => "EQ low shelf frequency",
        EffectParam::LowShelfDb => "EQ low shelf gain",
        EffectParam::PeakHz => "EQ peak frequency",
        EffectParam::PeakDb => "EQ peak gain",
        EffectParam::PeakQ => "EQ peak Q",
        EffectParam::HighShelfHz => "EQ high shelf frequency",
        EffectParam::HighShelfDb => "EQ high shelf gain",
        EffectParam::ThresholdDb => "Compressor threshold",
        EffectParam::Ratio => "Compressor ratio",
        EffectParam::AttackMs => "Compressor attack",
        EffectParam::ReleaseMs => "Compressor release",
        EffectParam::MakeupDb => "Compressor make-up gain",
        EffectParam::RotarySpeed => "Rotary speed",
        EffectParam::DecayS => "decay",
        EffectParam::Damping => "damping",
        EffectParam::Width => "width",
        EffectParam::Feedback => "feedback",
        EffectParam::HighCutHz => "high cut",
    }
}

/// What an effect setting's lane moves, for its menu item's tooltip.
pub fn effect_help(e: EffectParam) -> &'static str {
    match e {
        EffectParam::LowCutHz => "Where the EQ's low cut is 3 dB down, 20 Hz to 2 kHz.",
        EffectParam::LowShelfHz => "Where the EQ's low shelf has half its gain.",
        EffectParam::LowShelfDb => "Turns the lows up or down, ±24 dB.",
        EffectParam::PeakHz => "The middle of the EQ's peak, 20 Hz to 20 kHz.",
        EffectParam::PeakDb => "Turns the band around the peak up or down, ±24 dB.",
        EffectParam::PeakQ => "How narrow the EQ's peak is: higher is narrower.",
        EffectParam::HighShelfHz => "Where the EQ's high shelf has half its gain.",
        EffectParam::HighShelfDb => "Turns the highs up or down, ±24 dB.",
        EffectParam::ThresholdDb => "The level where the compressor starts turning the sound down.",
        EffectParam::Ratio => "How many dB over the threshold go in for each that comes out.",
        EffectParam::AttackMs => "How fast the compressor turns down a louder sound.",
        EffectParam::ReleaseMs => "How fast the compressor lets go again.",
        EffectParam::MakeupDb => "Turns the compressed sound back up.",
        EffectParam::RotarySpeed => {
            "How fast the rotary speaker turns, from slow at the bottom to fast at the top. \
             The rotors speed up and slow down to it at their own pace, as when it is switched."
        }
        EffectParam::DecayS => "How long the reverb takes to die away.",
        EffectParam::Damping => "How much faster the reverb's highs die away than its lows.",
        EffectParam::Width => "How wide the reverb spreads, from mono to the whole width.",
        EffectParam::Feedback => "How loud each repeat is against the one before.",
        EffectParam::HighCutHz => "Each repeat loses the highs above this.",
    }
}

/// An effect setting's `value`, in its own units, as its knob or slider reads it.
pub fn effect_text(e: EffectParam, value: f32) -> String {
    match e {
        EffectParam::LowCutHz
        | EffectParam::LowShelfHz
        | EffectParam::PeakHz
        | EffectParam::HighShelfHz
        | EffectParam::HighCutHz => hz_text(value),
        EffectParam::LowShelfDb
        | EffectParam::PeakDb
        | EffectParam::HighShelfDb
        | EffectParam::ThresholdDb
        | EffectParam::MakeupDb => db_text(value),
        EffectParam::PeakQ => format!("Q {value:.1}"),
        EffectParam::Ratio => format!("{value:.1}:1"),
        EffectParam::AttackMs | EffectParam::ReleaseMs => ms_text(value),
        EffectParam::RotarySpeed => match value {
            0.0 => "Slow".to_owned(),
            1.0 => "Fast".to_owned(),
            _ => format!("{} of the way to fast", percent(value)),
        },
        EffectParam::DecayS => seconds(value),
        EffectParam::Damping | EffectParam::Width | EffectParam::Feedback => percent(value),
    }
}

/// A value typed for effect setting `e`, read as [`effect_text`] shows it, its unit
/// typed or not: "2.0 kHz" or "500 Hz", "−6.0 dB", "Q 1.5", "4.0:1", "120 ms", "1.5 s",
/// "50 %", or Slow and Fast. A bare number is in the unit shown: a frequency in kHz while
/// `shown` (the value before) is 1 kHz or more, and a share in percent.
fn effect_value(e: EffectParam, text: &str, shown: f32) -> Option<f64> {
    let text = text.trim().replace('−', "-").to_lowercase();
    let number = |text: &str| text.trim().parse::<f64>().ok();
    let without = |unit: &str| text.strip_suffix(unit).unwrap_or(&text).to_owned();
    match e {
        EffectParam::LowCutHz
        | EffectParam::LowShelfHz
        | EffectParam::PeakHz
        | EffectParam::HighShelfHz
        | EffectParam::HighCutHz => match (text.strip_suffix("khz"), text.strip_suffix("hz")) {
            (Some(khz), _) => number(khz).map(|v| v * 1_000.0),
            (None, Some(hz)) => number(hz),
            (None, None) if shown >= 1_000.0 => number(&text).map(|v| v * 1_000.0),
            (None, None) => number(&text),
        },
        EffectParam::LowShelfDb
        | EffectParam::PeakDb
        | EffectParam::HighShelfDb
        | EffectParam::ThresholdDb
        | EffectParam::MakeupDb => number(&without("db")),
        EffectParam::PeakQ => number(text.trim_start_matches('q')),
        EffectParam::Ratio => number(&without(":1")),
        EffectParam::AttackMs | EffectParam::ReleaseMs => number(&without("ms")),
        EffectParam::DecayS => number(&without("s")),
        EffectParam::Damping | EffectParam::Width | EffectParam::Feedback => {
            number(&without("%")).map(|v| v / 100.0)
        }
        EffectParam::RotarySpeed => match text.as_str() {
            "slow" => Some(0.0),
            "fast" => Some(1.0),
            _ => {
                let share = without("of the way to fast");
                number(share.trim().trim_end_matches('%')).map(|v| v / 100.0)
            }
        },
    }
}

/// A point's field for effect setting `e` holding `value` (as its line holds it), in the
/// setting's own units, dragged in proportion on a log scale, so a frequency or a time
/// moves as evenly as its line does.
fn effect_field(ui: &mut Ui, e: EffectParam, value: &mut f32) -> eframe::egui::Response {
    let mut own = e.from_line(*value);
    let range = e.value_range();
    let speed = match e.scale() {
        LineScale::Linear => (range.end() - range.start()) / 200.0,
        LineScale::Log => own * 0.01,
    };
    let shown = own;
    let response = ui.add(
        DragValue::new(&mut own)
            .range(range)
            .speed(speed)
            .custom_formatter(|v, _| effect_text(e, v as f32))
            .custom_parser(move |text| effect_value(e, text, shown)),
    );
    *value = e.to_line(own);
    response
}

/// What the lane of `param` is called, and what its points are named after: a send by
/// its return in `returns`, as "Reverb 2 send".
pub fn param_name(param: Param, returns: &Returns) -> String {
    match param {
        Param::Gain => "Volume".to_owned(),
        Param::Pan => "Pan".to_owned(),
        Param::Send(n) => format!("{} send", return_name(returns, usize::from(n))),
        Param::Brightness => "Brightness".to_owned(),
        Param::LfoRate(n) => format!("LFO {} rate", n + 1),
        Param::LfoDepth(n) => format!("LFO {} depth", n + 1),
        Param::Effect(e) => effect_name(e).to_owned(),
    }
}

/// A value as a point's tooltip and field show it.
fn value_text(param: Param, value: f32) -> String {
    match param {
        Param::Gain => db_text(value),
        Param::Pan => pan_label(value),
        Param::Send(_) => send_text(value),
        Param::Brightness => format!("{} oct", signed(value, 1, true)),
        Param::LfoRate(_) | Param::LfoDepth(_) => percent(value),
        Param::Effect(e) => effect_text(e, e.from_line(value)),
    }
}

/// The lane of `target`, at `rect`.
pub struct Lane<'a> {
    pub rect: Rect,
    pub axis: &'a TimeAxis,
    pub snap: Snap,
    pub target: Target,
    pub playhead: Option<f64>,
    pub id: Id,
}

impl Lane<'_> {
    /// Shows the lane and applies its edits to `project`; whether the automation changed.
    /// A point with the keyboard's focus goes in `focused`.
    pub fn show(&self, ui: &Ui, project: &mut Project, focused: &mut Option<FocusedPoint>) -> bool {
        let (target, rect) = (self.target, self.rect);
        let travel = Travel::linear(target.range(), 0.0);
        let inset = (POINT_RADIUS + 2.0).min(rect.height() / 4.0);
        let inner = rect.shrink2(vec2(0.0, inset));
        let y_of = |value: f32| inner.bottom() - travel.position(value) * inner.height();
        let value_at = |y: f32| travel.value((inner.bottom() - y) / inner.height());
        let mut changed = false;

        let lane = ui.interact(rect, self.id, Sense::CLICK);
        let full_name = target.full_name(project);
        let lfo = target.lfo(project);
        let label = format!("{full_name} lane");
        lane.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, &label));
        actions::status_hint(&lane, HINT);
        if lane.clicked()
            && let Some(pos) = lane.interact_pointer_pos()
        {
            let tick = self.snap.nearest(project.meter(), self.axis.tick(pos.x));
            changed |= target.set(project, tick, value_at(pos.y));
        }

        let visuals = ui.visuals();
        let palette = theme::palette(visuals);
        let colour = match target {
            Target::Track(track, _) => theme::track_colour(project.tracks()[track].colour),
            Target::Bus(_) => palette.text,
        };
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, palette.panel);
        // The fader's middle: 0 dB, or the centre, where the range holds it.
        if target.range().contains(&0.0) {
            painter.hline(rect.x_range(), y_of(0.0), Stroke::new(1.0, palette.border));
        }
        let font = FontId::proportional(theme::SMALL_SIZE);
        let (top, bottom) = (travel.value(1.0), travel.value(0.0));
        // A lane too low for both labels, as in the Mix layout's short Arrange, shows neither.
        if rect.height() >= 3.0 * theme::SMALL_SIZE {
            for (value, y, align) in [
                (top, rect.top() + 2.0, Align2::LEFT_TOP),
                (bottom, rect.bottom() - 2.0, Align2::LEFT_BOTTOM),
            ] {
                let text = target.value_text(project, value);
                painter.text(
                    pos2(rect.left() + 4.0, y),
                    align,
                    text,
                    font.clone(),
                    palette.muted,
                );
            }
        }

        let points = target.line(project).points().to_vec();
        let grab_id = self.id.with("grab");
        // A dragged point: its place, its tick and value as it was, and where it is going.
        let grab = ui.data(|d| d.get_temp::<(usize, Point, Point)>(grab_id));
        let shown = |i: usize, point: Point| match grab {
            Some((dragged, _, to)) if dragged == i => to,
            _ => point,
        };
        let held = target.held(project);
        let mut line: Vec<_> = (points.iter().enumerate())
            .map(|(i, &p)| {
                let p = shown(i, p);
                pos2(self.axis.x(f64::from(p.tick)), y_of(p.value))
            })
            .collect();
        // Without points the line is the fader's value, faintly; with them it holds the
        // first's before it and the last's after it.
        let first = line.first().map_or(pos2(rect.left(), y_of(held)), |p| *p);
        let last = line.last().map_or(pos2(rect.right(), y_of(held)), |p| *p);
        line.insert(0, pos2(rect.left().min(first.x), first.y));
        line.push(pos2(rect.right().max(last.x), last.y));
        let stroke = if points.is_empty() {
            Stroke::new(1.0, theme::mix(palette.panel, colour, 0.45))
        } else {
            Stroke::new(1.5, colour)
        };
        painter.add(Shape::line(line, stroke));

        let meter = project.meter().clone();
        let mut moved = None;
        for (i, &point) in points.iter().enumerate() {
            let p = shown(i, point);
            let centre = pos2(self.axis.x(f64::from(p.tick)), y_of(p.value));
            let hit = Rect::from_center_size(centre, vec2(12.0, 12.0)).intersect(rect);
            let response = ui.interact(hit, self.id.with(("point", i)), Sense::click_and_drag());
            let point_name = format!("{full_name} point at {}", position_text(point.tick, &meter));
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &point_name));
            let help = format!(
                "{}. Drag to move it; click to set its value or delete it.",
                target.value_text(project, point.value)
            );
            let response = actions::describe(response, &point_name, &help, Ok(()));
            // It stays between its neighbours, and in the song.
            let before = i.checked_sub(1).map(|i| points[i].tick);
            let next = points.get(i + 1).map(|p| p.tick);
            let free = |tick: u32| {
                before.is_none_or(|b| b < tick)
                    && next.map_or(tick <= project.length(), |n| tick < n)
            };

            if response.dragged()
                && let (Some(pos), Some(origin)) = (
                    response.interact_pointer_pos(),
                    ui.input(|i| i.pointer.press_origin()),
                )
            {
                let from = grab.filter(|g| g.0 == i).map_or(point, |g| g.1);
                let moved_by = self.axis.tick(pos.x) - self.axis.tick(origin.x);
                let tick = self.snap.nearest(&meter, f64::from(from.tick) + moved_by);
                let shown_tick = grab.filter(|g| g.0 == i).map_or(from.tick, |g| g.2.tick);
                let to = Point {
                    tick: if free(tick) { tick } else { shown_tick },
                    value: value_at(y_of(from.value) + pos.y - origin.y),
                };
                ui.data_mut(|d| d.insert_temp(grab_id, (i, from, to)));
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<(usize, Point, Point)>(grab_id));
                if let Some((dragged, from, to)) = grab.filter(|g| g.0 == i)
                    && to != from
                {
                    moved = Some((dragged, from.tick, to));
                }
            }

            if response.has_focus() {
                ui.memory_mut(|m| m.set_focus_lock_filter(response.id, ARROWS));
                let presses = |key| ui.input(|i| i.num_presses(key) as i32);
                let along = presses(Key::ArrowRight) - presses(Key::ArrowLeft);
                let up = presses(Key::ArrowUp) - presses(Key::ArrowDown);
                let step = target.step();
                let mut to = Point {
                    tick: point.tick,
                    value: (point.value + up as f32 * step)
                        .clamp(travel.value(0.0), travel.value(1.0)),
                };
                // A snap step from where it is, as notes nudge, even off the grid.
                for _ in 0..along.unsigned_abs() {
                    let step = i64::from(self.snap.step_at(&meter, to.tick));
                    let tick = i64::from(to.tick) + step * i64::from(along.signum());
                    if let Ok(tick) = u32::try_from(tick)
                        && free(tick)
                    {
                        to.tick = tick;
                    }
                }
                if to != point {
                    moved = Some((i, point.tick, to));
                }
                *focused = Some(FocusedPoint {
                    id: response.id,
                    target,
                    tick: to.tick,
                });
            }

            let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
            let active = response.hovered() || response.dragged() || open;
            let fill = if active {
                visuals.selection.bg_fill
            } else {
                colour
            };
            painter.circle(centre, POINT_RADIUS, fill, Stroke::new(1.0, palette.panel));

            let name = target.name(project);
            Popup::from_toggle_button_response(&response)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let mut value = point.value;
                    let field = ui
                        .horizontal(|ui| {
                            let label = ui.label(&name);
                            if let Some(e) = target.effect() {
                                return effect_field(ui, e, &mut value).labelled_by(label.id);
                            }
                            let (speed, decimals, suffix) = target.field();
                            let mut field = DragValue::new(&mut value)
                                .range(target.range())
                                .speed(speed)
                                .fixed_decimals(decimals)
                                .suffix(suffix);
                            // An LFO's field shows and takes its unit.
                            if let Some((param, lfo)) = lfo {
                                field = field
                                    .custom_formatter(move |v, _| lfo_text(param, &lfo, v as f32))
                                    .custom_parser(move |text| lfo_place(param, &lfo, text));
                            }
                            ui.add(field).labelled_by(label.id)
                        })
                        .inner;
                    let help = target.help();
                    actions::describe(field, &name, help, Ok(()));
                    if value != point.value {
                        changed |= target.set(project, point.tick, value);
                    }
                    if ui.add(Button::new("Delete point")).clicked() {
                        changed |= target.remove(project, point.tick);
                        ui.close();
                    }
                });
        }
        if let Some((_, from, to)) = moved {
            changed |= target.move_point(project, from, to);
        }
        let end = self.axis.x(f64::from(project.length()));
        timeline::paint_past_end(&painter, rect, end, visuals);
        timeline::paint_playhead(&painter, rect, self.axis, self.playhead, visuals);
        painter.hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, palette.border),
        );
        changed
    }
}

#[cfg(test)]
mod tests {
    use synth_core::automation::EffectParam;
    use synth_core::lfo::{Lfo, LfoRate, LfoTarget};

    use super::*;

    #[test]
    fn an_effect_points_field_takes_what_it_shows_with_its_unit_or_without() {
        // Each setting at points across its range: its shown text, typed back, shows the
        // same, and so does the number alone.
        for e in EffectParam::ALL {
            let range = e.value_range();
            for share in [0.0, 0.1, 0.5, 0.9, 1.0] {
                let line = (e.to_line(*range.start()), e.to_line(*range.end()));
                let value = e.from_line(line.0 + share * (line.1 - line.0));
                // The value as shown, so a value rounding up to the next place ("9.96 s"
                // shown as "10.0 s", which reads back as "10 s") is taken as shown.
                let value = effect_value(e, &effect_text(e, value), value).unwrap() as f32;
                let shown = effect_text(e, value);
                let typed = effect_value(e, &shown, value).map(|v| v as f32);
                assert_eq!(
                    typed.map(|v| effect_text(e, v)),
                    Some(shown.clone()),
                    "{e:?}"
                );
                let bare: String = (shown.chars())
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '−' | '-'))
                    .collect();
                if e != EffectParam::RotarySpeed {
                    let typed = effect_value(e, &bare, value).map(|v| effect_text(e, v as f32));
                    assert_eq!(typed, Some(shown), "{e:?}, {bare:?} alone");
                }
            }
        }
        // A share typed as shown is a percentage, not a fraction; a bare frequency is in
        // the unit shown.
        assert_eq!(effect_value(EffectParam::Damping, "50", 0.2), Some(0.5));
        assert_eq!(
            effect_value(EffectParam::PeakHz, "2.0", 2_500.0),
            Some(2_000.0)
        );
        assert_eq!(
            effect_value(EffectParam::PeakHz, "2.0 kHz", 400.0),
            Some(2_000.0)
        );
        assert_eq!(
            effect_value(EffectParam::PeakHz, "500 Hz", 2_500.0),
            Some(500.0)
        );
        assert_eq!(
            effect_value(EffectParam::RotarySpeed, "Fast", 0.0),
            Some(1.0)
        );
        let between = effect_value(EffectParam::RotarySpeed, "25 % of the way to fast", 0.0);
        assert_eq!(between, Some(0.25));
    }

    #[test]
    fn an_lfo_points_field_takes_what_it_shows() {
        // A rate in Hz and in Tempo, and a depth on each target, at points along the lane:
        // the shown text, typed back, shows the same.
        let lfos = [
            (
                Param::LfoRate(0),
                Lfo {
                    rate: LfoRate::Hz(1.0),
                    ..Lfo::default()
                },
            ),
            (
                Param::LfoRate(0),
                Lfo {
                    rate: LfoRate::Note(0.25),
                    ..Lfo::default()
                },
            ),
        ]
        .into_iter()
        .chain(
            [
                LfoTarget::Pitch,
                LfoTarget::Volume,
                LfoTarget::Filter,
                LfoTarget::Pan,
            ]
            .map(|target| {
                (
                    Param::LfoDepth(0),
                    Lfo {
                        target,
                        ..Lfo::default()
                    },
                )
            }),
        );
        for (param, lfo) in lfos {
            for place in [0.0, 0.1, 0.25, 0.5, 0.8, 1.0] {
                // A note value between two reads as the nearest ("≈ 1/8"), which is what
                // typing it sets.
                let shown = lfo_text(param, &lfo, place).replace("≈ ", "");
                let typed = lfo_place(param, &lfo, &shown).map(|p| lfo_text(param, &lfo, p as f32));
                assert_eq!(typed, Some(shown), "{param:?}, {lfo:?}");
            }
        }
    }
}
