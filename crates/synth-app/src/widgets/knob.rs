//! Rotary knobs (MVP design §2.10): an arc that fills in the accent as the value grows,
//! with a label and a readout under it. Drag up or right to turn one up, Shift for fine
//! steps, and double-click for its default; with the focus, the arrows turn it. Screen
//! readers see a slider they can set.
//!
//! [`Travel`] is shared with other controls that move along a range, such as faders.

use std::f32::consts::PI;
use std::ops::RangeInclusive;

use eframe::egui::{
    Align2, FontId, Id, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, vec2,
};

use crate::actions;
use crate::theme;

/// A knob's radius, px.
pub const RADIUS: f32 = 16.0;
/// The arc's start, at the lower left, and its sweep to the lower right, in radians.
const START: f32 = 0.75 * PI;
const SWEEP: f32 = 1.5 * PI;
/// How far a drag goes to cover a knob's whole travel, px.
const KNOB_DRAG: f32 = 200.0;
/// How much of its travel a screen reader's step moves a control.
const STEP: f32 = 0.01;

/// How a control's travel maps to its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    Linear,
    /// Even steps in ratio, for frequencies and times; the range is above 0.
    Log,
}

/// What a control moving along a range sets: the range, how the travel maps to it, and
/// where a double-click puts it.
#[derive(Clone, Debug)]
pub struct Travel {
    pub range: RangeInclusive<f32>,
    pub taper: Taper,
    pub default: f32,
}

impl Travel {
    pub fn linear(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            taper: Taper::Linear,
            default,
        }
    }

    pub fn log(range: RangeInclusive<f32>, default: f32) -> Self {
        debug_assert!(*range.start() > 0.0, "a log travel can't reach 0");
        Self {
            range,
            taper: Taper::Log,
            default,
        }
    }

    /// How far along its travel `value` is, 0 to 1.
    pub fn position(&self, value: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = match self.taper {
            Taper::Linear => (value - lo) / (hi - lo),
            Taper::Log => (value / lo).ln() / (hi / lo).ln(),
        };
        t.clamp(0.0, 1.0)
    }

    /// The value `position` (0 to 1) along the travel stands for.
    pub fn value(&self, position: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = position.clamp(0.0, 1.0);
        let value = match self.taper {
            Taper::Linear => lo + t * (hi - lo),
            Taper::Log => lo * (hi / lo).powf(t),
        };
        value.clamp(lo, hi)
    }

    /// Moves `value` as `response` asks: a drag of `drag` (the pixels a drag must go along
    /// `axes` to cover the whole travel; Shift for a tenth as far), a double-click to the
    /// default, the arrows while it has the focus, or a screen reader's step or value. True
    /// if it changed.
    pub fn adjust(
        &self,
        ui: &Ui,
        response: &Response,
        value: &mut f32,
        axes: Vec2,
        drag: f32,
    ) -> bool {
        let before = *value;
        let mut t = self.position(*value);
        if response.double_clicked() {
            *value = self.default;
            return *value != before;
        }
        if response.dragged() {
            let fine = if ui.input(|i| i.modifiers.shift) {
                0.1
            } else {
                1.0
            };
            t += response.drag_delta().dot(axes) / drag * fine;
        }
        let (steps, set) = ui.input(|i| {
            use eframe::egui::accesskit::{Action, ActionData};
            let steps = i.num_accesskit_action_requests(response.id, Action::Increment) as f32
                - i.num_accesskit_action_requests(response.id, Action::Decrement) as f32;
            let set = (i.accesskit_action_requests(response.id, Action::SetValue))
                .filter_map(|request| match request.data {
                    Some(ActionData::NumericValue(value)) => Some(value as f32),
                    _ => None,
                })
                .last();
            (steps, set)
        });
        t += STEP * (steps + super::arrow_steps(ui, response) as f32);
        if t != self.position(*value) {
            *value = self.value(t);
        }
        if let Some(set) = set {
            *value = set.clamp(*self.range.start(), *self.range.end());
        }
        *value != before
    }

    /// Tells screen readers the control `id` is a slider named `name`, at `value` within
    /// the range, that they can set and step.
    pub fn declare(&self, ui: &Ui, response: &Response, value: f32, name: &str) {
        response.widget_info(|| WidgetInfo::slider(true, f64::from(value), name));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            use eframe::egui::accesskit::Action;
            node.set_min_numeric_value(f64::from(*self.range.start()));
            node.set_max_numeric_value(f64::from(*self.range.end()));
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        });
    }
}

/// Writes a knob's value for the readout under it.
pub type Readout = fn(f32) -> String;

/// A knob setting `value` along `travel`.
pub struct Knob<'a> {
    value: &'a mut f32,
    travel: Travel,
    /// The arc grows from the top towards either side, as for pan.
    bipolar: bool,
    label: &'a str,
    /// Writes the value under the label.
    readout: Readout,
    name: &'a str,
    help: &'a str,
    /// Why it can't be used, for its tooltip while it is disabled.
    why_disabled: Option<&'static str>,
}

impl<'a> Knob<'a> {
    /// A knob with `label` under it and the value as `readout` writes it under that,
    /// explained by `help` in its tooltip. Its label names it for screen readers.
    pub fn new(
        value: &'a mut f32,
        travel: Travel,
        label: &'a str,
        readout: Readout,
        help: &'a str,
    ) -> Self {
        Self {
            value,
            travel,
            bipolar: false,
            label,
            readout,
            name: label,
            help,
            why_disabled: None,
        }
    }

    /// The arc grows from the top towards the side the value is on.
    pub fn bipolar(self) -> Self {
        Self {
            bipolar: true,
            ..self
        }
    }

    /// Names it for screen readers, where its label alone wouldn't say which it is.
    pub fn name(self, name: &'a str) -> Self {
        Self { name, ..self }
    }

    /// Says `why` in its tooltip while its `Ui` disables it.
    pub fn why_disabled(self, why: &'static str) -> Self {
        Self {
            why_disabled: Some(why),
            ..self
        }
    }

    /// The knob centred at `centre`, with its label and readout below. Changed when the
    /// value changed.
    pub fn show(self, ui: &mut Ui, centre: Pos2, id: Id) -> Response {
        // As wide as a readout such as "-10 dB", so two knobs a narrow strip apart don't
        // overlap.
        let size = vec2(2.0 * RADIUS + 20.0, 2.0 * RADIUS + 34.0);
        let rect = Rect::from_min_size(centre - vec2(size.x / 2.0, RADIUS + 2.0), size);
        let mut response = ui.interact(rect, id, Sense::click_and_drag());
        if self
            .travel
            .adjust(ui, &response, self.value, vec2(1.0, -1.0), KNOB_DRAG)
        {
            response.mark_changed();
        }
        self.travel.declare(ui, &response, *self.value, self.name);
        let p = theme::palette(ui.visuals());
        let painter = ui.painter();
        let arc = |from: f32, to: f32| -> Vec<Pos2> {
            (0..=32)
                .map(|i| {
                    let a = from + (to - from) * i as f32 / 32.0;
                    centre + RADIUS * vec2(a.cos(), a.sin())
                })
                .collect()
        };
        let t = self.travel.position(*self.value);
        let angle = START + SWEEP * t;
        painter.add(Shape::line(
            arc(START, START + SWEEP),
            Stroke::new(3.0, p.border),
        ));
        let from = if self.bipolar {
            START + SWEEP / 2.0
        } else {
            START
        };
        if angle != from {
            painter.add(Shape::line(arc(from, angle), Stroke::new(3.0, p.accent)));
        }
        let active = response.hovered() || response.dragged();
        let cap = if active {
            theme::mix(p.raised, p.text, 0.12)
        } else {
            p.raised
        };
        painter.circle_filled(centre, RADIUS - 6.0, cap);
        let dir = vec2(angle.cos(), angle.sin());
        painter.line_segment(
            [
                centre + (RADIUS - 12.0) * dir,
                centre + (RADIUS - 6.0) * dir,
            ],
            Stroke::new(2.0, p.text),
        );
        painter.text(
            centre + vec2(0.0, RADIUS + 10.0),
            Align2::CENTER_CENTER,
            self.label,
            FontId::proportional(theme::SMALL_SIZE),
            p.muted,
        );
        painter.text(
            centre + vec2(0.0, RADIUS + 24.0),
            Align2::CENTER_CENTER,
            (self.readout)(*self.value),
            theme::number_font(),
            p.text,
        );
        let help = format!("{} Drag up or down; double-click to reset.", self.help);
        let availability = match self.why_disabled {
            Some(why) if !response.enabled() => Err(why),
            _ => Ok(()),
        };
        actions::describe(response, self.label, &help, availability)
    }
}
