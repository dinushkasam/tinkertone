//! An automation lane (beta design §3.3, v0.5 design §4): under a track's lane in
//! Arrange, the line its volume, pan, a send or its brightness follows, through its points;
//! or under the Master row, the master's volume's.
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
use synth_core::automation::{BusParam, Line, Param, Point};
use synth_core::mix::Returns;
use synth_core::song::Project;

use super::ARROWS;
use super::knob::Travel;
use super::timeline::{self, TimeAxis};
use crate::actions;
use crate::mixer::{db_text, return_name, send_text, signed};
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

    /// Its setting where no line moves it: the fader's or the knob's.
    pub fn held(self, project: &Project) -> f32 {
        match self {
            Target::Track(track, param) => project.tracks()[track].setting(param),
            Target::Bus(BusParam::MasterGain) => project.master_gain_db(),
        }
    }

    /// What its lane is called, and what its points are named after.
    pub fn name(self, project: &Project) -> String {
        match self {
            Target::Track(_, param) => param_name(param, project.returns()),
            Target::Bus(param) => bus_param_name(param).to_owned(),
        }
    }

    /// Whose it is, as its lane's and points' names begin: "Track 1", "Master".
    pub fn owner_name(self, project: &Project) -> String {
        match self {
            Target::Track(track, _) => {
                let t = &project.tracks()[track];
                name_stand_in(&t.name, track).unwrap_or_else(|| t.name.clone())
            }
            Target::Bus(_) => "Master".to_owned(),
        }
    }

    /// A value as a point's tooltip and field show it.
    fn value_text(self, value: f32) -> String {
        match self {
            Target::Track(_, param) => value_text(param, value),
            Target::Bus(BusParam::MasterGain) => db_text(value),
        }
    }

    /// How much ↑ or ↓ changes a focused point's value.
    fn step(self) -> f32 {
        match self {
            Target::Track(_, Param::Gain | Param::Send(_)) => GAIN_STEP_DB,
            Target::Track(_, Param::Pan) => PAN_STEP,
            Target::Track(_, Param::Brightness) => OCTAVE_STEP,
            Target::Bus(BusParam::MasterGain) => GAIN_STEP_DB,
        }
    }

    /// Its point's field: how fast a drag moves it, its decimals and its unit.
    fn field(self) -> (f64, usize, &'static str) {
        match self {
            Target::Track(_, Param::Gain | Param::Send(_)) => (0.1, 1, " dB"),
            Target::Track(_, Param::Pan) => (0.01, 2, ""),
            Target::Track(_, Param::Brightness) => (0.01, 2, " octaves"),
            Target::Bus(BusParam::MasterGain) => (0.1, 1, " dB"),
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
            Target::Bus(BusParam::MasterGain) => {
                "The master's volume here, −60 to +12 dB: drag, or click to type."
            }
        }
    }
}

/// What the master's lane of `param` is called.
pub fn bus_param_name(param: BusParam) -> &'static str {
    match param {
        BusParam::MasterGain => "Volume",
    }
}

/// What the lane of `param` is called, and what its points are named after: a send by
/// its return in `returns`, as "Reverb 2 send".
pub fn param_name(param: Param, returns: &Returns) -> String {
    match param {
        Param::Gain => "Volume".to_owned(),
        Param::Pan => "Pan".to_owned(),
        Param::Send(n) => format!("{} send", return_name(returns, usize::from(n))),
        Param::Brightness => "Brightness".to_owned(),
    }
}

/// A value as a point's tooltip and field show it.
fn value_text(param: Param, value: f32) -> String {
    match param {
        Param::Gain => db_text(value),
        Param::Pan => pan_label(value),
        Param::Send(_) => send_text(value),
        Param::Brightness => format!("{} oct", signed(value, 1, true)),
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
        let name = target.owner_name(project);
        let what = target.name(project).to_lowercase();
        let label = format!("{name} {what} lane");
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
        // The fader's middle: 0 dB, or the centre.
        painter.hline(rect.x_range(), y_of(0.0), Stroke::new(1.0, palette.border));
        let font = FontId::proportional(theme::SMALL_SIZE);
        let (top, bottom) = (travel.value(1.0), travel.value(0.0));
        // A lane too low for both labels, as in the Mix layout's short Arrange, shows neither.
        if rect.height() >= 3.0 * theme::SMALL_SIZE {
            for (value, y, align) in [
                (top, rect.top() + 2.0, Align2::LEFT_TOP),
                (bottom, rect.bottom() - 2.0, Align2::LEFT_BOTTOM),
            ] {
                let text = target.value_text(value);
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
            let point_name = format!(
                "{name} {what} point at {}",
                position_text(point.tick, &meter)
            );
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &point_name));
            let help = format!(
                "{}. Drag to move it; click to set its value or delete it.",
                target.value_text(point.value)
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
                            let (speed, decimals, suffix) = target.field();
                            let field = DragValue::new(&mut value)
                                .range(target.range())
                                .speed(speed)
                                .fixed_decimals(decimals)
                                .suffix(suffix);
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
