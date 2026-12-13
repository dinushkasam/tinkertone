//! The Sound view's partials (MVP design §2.9): overtones at their own ratios to the
//! note's frequency, drawn as bars over the harmonic grid, and the fields of the one
//! selected.
//!
//! - Click a bar to select it. Drag it: left and right set its ratio, up and down its
//!   level (Shift snaps the ratio to whole harmonics).
//! - Double-click an empty spot to add a partial there.
//! - Right-click a bar to delete it.
//! - Hovering or dragging shows a live readout of the ratio and level.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, DragValue, FontId, Layout, Painter, Pos2, Rect,
    RichText, Sense, Stroke, TextStyle, Tooltip, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use synth_core::curve::{Curve, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::partials::{Beat, MAX_BEAT_HZ, MAX_PARTIALS, Partial, Partials};

use crate::actions::{self, Action, Availability};
use crate::theme::{self, CONTROL_HEIGHT, Palette, SMALL_SIZE};
use crate::widgets::canvas;

/// The level at the bottom of the plot, in dB. A partial taken down to it is silent.
pub const FLOOR_DB: f32 = -40.0;
/// The ratios the plot shows at least.
const START: f32 = 0.5;
const END: f32 = 8.5;
/// The lowest ratio a drag or a double-click gives.
const LOWEST_RATIO: f32 = 0.01;
/// The decay of a partial added by a double-click, seconds.
const NEW_DECAY: f32 = 1.0;
/// Pointer distance, in points, within which a bar's top can be grabbed.
const GRAB_RADIUS: f32 = 9.0;
/// How far either side of a bar's centre the bar can be grabbed.
const BAR_GRAB: f32 = 6.0;
const BAR_HALF_WIDTH: f32 = 3.0;
const POINT_RADIUS: f32 = 3.5;
/// The narrowest a harmonic's label may be given, so labels don't run together.
const LABEL_SPACING: f32 = 18.0;
const GAP: f32 = 8.0;
/// How many fields a partial has.
const FIELD_COUNT: usize = 10;
/// The narrowest a partial's field gets: room for "−40.0 dB", and its label for itself.
const FIELD_MIN: f32 = 72.0;
/// How to use the plot, for the status bar while the pointer is over it.
const HINT: &str = "Click a partial to select it · drag it to set its ratio and level, Shift \
                    for whole harmonics · double-click to add one · right-click to delete";
/// Why the fields wait.
const NO_PARTIALS: &str = "No partials: double-click the plot to add one";
/// Why Decay 2 waits.
const NO_KNEE: &str = "No second stage: set a knee first";
/// Why the beat's level, decay and phase wait.
const NO_BEAT: &str = "No beat: set Beat first";

/// A partial's Ratio or Decay as its field shows it, without its unit: two to three
/// decimals, "2.00", "2.756".
pub fn field_text(value: f64) -> String {
    egui::emath::format_with_decimals_in_range(value, 2..=3)
}

/// What switching partials on adds: one partial an octave up at −12 dB, with no attack
/// and a decay of 1 s, at a level held at 1 while the key is down and released over
/// 100 ms.
pub fn default_partials() -> Partials {
    let curve = Curve::new(
        vec![
            Point::new(0.0, 1.0),
            Point::new(0.1, 1.0),
            Point::new(0.2, 0.0),
        ],
        vec![Interp::Linear, Interp::Linear],
    )
    .expect("a valid curve");
    let level = Envelope::new(curve, Some(Sustain::Point(1))).expect("a valid envelope");
    let partial = Partial {
        ratio: 2.0,
        gain: gain_of(-12.0),
        attack: 0.0,
        decay: 1.0,
        knee: None,
        decay2: None,
        beat: None,
    };
    Partials::new(level, vec![partial]).expect("valid partials")
}

/// The partials plot at `rect`: the harmonic grid, each partial a bar up to its level,
/// the `selected` one in the accent and the others in `colour`. Returns whether the
/// partials changed; `selected` stays a partial's place (0 without partials).
pub fn partials_plot(
    ui: &mut Ui,
    rect: Rect,
    partials: &mut Option<Partials>,
    selected: &mut usize,
    colour: Color32,
) -> bool {
    let id = ui.scope_id().with("partials plot");
    super::unpressable(ui, id);
    let response = ui.interact(rect, id, Sense::click_and_drag());
    actions::status_hint(&response, HINT);
    keep_valid(partials, selected);
    super::arrows_select(ui, &response, selected, list(partials).len());
    let mut changed = false;
    let drag_id = id.with("drag");
    let mut drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
    // While a drag lasts, the view keeps its span, so the bar doesn't run from the pointer.
    let view = drag.map_or_else(|| View::new(rect, partials.as_ref()), |d| d.view);
    let snap = ui.input(|i| i.modifiers.shift);
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());

    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        && let Some(i) = hit(list(partials), &view, origin)
    {
        *selected = i;
        let started = Drag {
            index: i,
            offset: view.top(&list(partials)[i]) - origin,
            view,
        };
        ui.data_mut(|d| d.insert_temp(drag_id, started));
        drag = Some(started);
    }
    if let Some(d) = drag
        && response.dragged()
        && response.drag_delta() != Vec2::ZERO
        && let Some(pos) = pointer
        && let Some(parts) = partials
        && let Some(&old) = parts.partials().get(d.index)
    {
        let at = pos + d.offset;
        let moved = Partial {
            ratio: d.view.ratio_at(at.x, snap),
            gain: d.view.gain_at(at.y),
            ..old
        };
        changed |= moved != old && parts.set(d.index, moved).is_ok();
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Drag>(drag_id));
    }
    let dragging = drag.filter(|_| response.dragged()).map(|d| d.index);

    if response.clicked()
        && let Some(pos) = pointer
        && let Some(i) = hit(list(partials), &view, pos)
    {
        *selected = i;
    }
    // A double-click adds a partial only on the plot, not on its labels.
    if response.double_clicked()
        && let Some(pos) = pointer
        && view.plot.contains(pos)
        && hit(list(partials), &view, pos).is_none()
    {
        changed |= add(partials, selected, &view, pos, snap);
    }

    // Right-click: the bar's menu.
    let menu_id = id.with("menu");
    if response.secondary_clicked()
        && let Some(pos) = pointer
    {
        let target = hit(list(partials), &view, pos);
        if let Some(i) = target {
            *selected = i;
        }
        ui.data_mut(|d| d.insert_temp(menu_id, target));
    }
    response.context_menu(|ui| {
        let target: Option<usize> = ui.data(|d| d.get_temp(menu_id)).flatten();
        match target.filter(|&i| i < list(partials).len()) {
            Some(i) => {
                if actions::menu_item(ui, Action::DeletePartial, Ok(())) {
                    ui.close();
                    changed |= delete(partials, selected, i);
                }
            }
            None => ui.close(),
        }
    });
    keep_valid(partials, selected);

    let shown = list(partials);
    let hot = dragging.or_else(|| response.hover_pos().and_then(|pos| hit(shown, &view, pos)));
    if hot.is_some() {
        let icon = if dragging.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        ui.ctx().set_cursor_icon(icon);
    }
    let p = theme::palette(ui.visuals());
    paint(
        &ui.painter_at(rect),
        &p,
        rect,
        &view,
        shown,
        *selected,
        hot,
        colour,
    );

    // The live readout: the partial dragged or hovered, else where the pointer is over
    // the plot.
    let readout = match hot.and_then(|i| shown.get(i)) {
        Some(partial) => Some((partial.ratio, partial.gain)),
        None => response
            .hover_pos()
            .filter(|&pos| view.plot.contains(pos))
            .map(|pos| (view.ratio_at(pos.x, snap), view.gain_at(pos.y))),
    };
    if let Some((ratio, gain)) = readout
        && !egui::Popup::is_any_open(ui.ctx())
    {
        let text = format!("{} × · {}", ratio_text(ratio), level_text(gain, FLOOR_DB));
        let text = RichText::new(text).font(theme::number_font());
        Tooltip::for_widget(&response)
            .at_pointer()
            .gap(12.0)
            .show(|ui| ui.label(text));
    }

    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Partials"));
    changed
}

/// How many rows the partial fields take at `width`: one of ten, or two of five, or more
/// where fewer would crowd their labels.
pub fn field_rows(width: f32) -> usize {
    (1..FIELD_COUNT)
        .find(|&rows| {
            let per_row = FIELD_COUNT.div_ceil(rows);
            (width - (per_row - 1) as f32 * GAP) / per_row as f32 >= FIELD_MIN
        })
        .unwrap_or(FIELD_COUNT)
}

/// The selected partial's fields at `rect`, under the plot in [`field_rows`] rows: its
/// ratio, level, attack, decay, knee, second decay, and its beat's speed, level, decay
/// and phase, each under a small label. Without partials they are disabled, the second
/// decay without a knee, and the beat's level, decay and phase without a beat. Returns
/// whether the partials changed; an edit that breaks a partial's rules is refused.
pub fn partial_fields(
    ui: &mut Ui,
    rect: Rect,
    partials: &mut Option<Partials>,
    selected: usize,
) -> bool {
    let p = theme::palette(ui.visuals());
    let place = partials
        .as_ref()
        .map(|parts| selected.min(parts.partials().len() - 1));
    let current = partials
        .as_ref()
        .zip(place)
        .map(|(parts, i)| parts.partials()[i]);
    let available: Availability = if current.is_some() {
        Ok(())
    } else {
        Err(NO_PARTIALS)
    };
    let rows = field_rows(rect.width());
    let per_row = FIELD_COUNT.div_ceil(rows);
    let col = (rect.width() - (per_row - 1) as f32 * GAP) / per_row as f32;
    let row_height = rect.height() / rows as f32;
    let cell = |i: usize, label: &str| {
        let x = rect.left() + (i % per_row) as f32 * (col + GAP);
        let top = rect.top() + (i / per_row) as f32 * row_height;
        ui.painter().text(
            pos2(x, top),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        Rect::from_min_size(
            pos2(x, top + row_height - CONTROL_HEIGHT),
            vec2(col, CONTROL_HEIGHT),
        )
    };
    let cells = [
        cell(0, "Ratio"),
        cell(1, "Level"),
        cell(2, "Attack"),
        cell(3, "Decay"),
        cell(4, "Knee"),
        cell(5, "Decay 2"),
        cell(6, "Beat"),
        cell(7, "Beat level"),
        cell(8, "Beat decay"),
        cell(9, "Beat phase"),
    ];

    let ratio = number_field(
        ui,
        &p,
        cells[0],
        current.map(|c| f64::from(c.ratio)),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .custom_formatter(|v, _| field_text(v))
        },
        "Partial ratio",
        "The partial's frequency over the note's: 2 is an octave up. Drag, or click to type.",
        available,
    );
    let level = number_field(
        ui,
        &p,
        cells[1],
        current.map(|c| f64::from(db(c.gain).max(FLOOR_DB))),
        |d| {
            d.range(f64::from(FLOOR_DB)..=0.0)
                .speed(0.2)
                .suffix(" dB")
                .custom_formatter(|v, _| db_number(v as f32, FLOOR_DB))
                .custom_parser(|text| parse_db(text, FLOOR_DB))
        },
        "Partial level",
        "The partial's loudest level, after its attack, in dB; −∞ is silent.",
        available,
    );
    let attack = number_field(
        ui,
        &p,
        cells[2],
        current.map(|c| f64::from(c.attack)),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .suffix(" s")
        },
        "Partial attack",
        "Seconds the partial takes to rise from silence to its level.",
        available,
    );
    let decay = number_field(
        ui,
        &p,
        cells[3],
        current.map(|c| f64::from(c.decay)),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .custom_formatter(|v, _| field_text(v))
                .suffix(" s")
        },
        "Partial decay",
        "Seconds the partial takes to fall by 60 dB after its attack; above 0.",
        available,
    );
    let knee = number_field(
        ui,
        &p,
        cells[4],
        current.map(|c| f64::from(c.knee.unwrap_or(0.0))),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.2)
                .max_decimals(1)
                .suffix(" dB")
        },
        "Partial knee",
        "How far, in dB below its peak, the partial falls at its decay before falling at \
         Decay 2 instead, as a piano string's quick first sound gives way to its long \
         aftersound; 0 is off, one decay throughout.",
        available,
    );
    let decay2 = number_field(
        ui,
        &p,
        cells[5],
        current.and_then(|c| c.decay2).map(f64::from),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .suffix(" s")
        },
        "Partial decay 2",
        "Seconds the partial takes to fall by 60 dB after its knee; above 0.",
        available.and(if current.is_some_and(|c| c.knee.is_none()) {
            Err(NO_KNEE)
        } else {
            Ok(())
        }),
    );
    let has_beat = available.and(if current.is_some_and(|c| c.beat.is_none()) {
        Err(NO_BEAT)
    } else {
        Ok(())
    });
    let beat_hz = number_field(
        ui,
        &p,
        cells[6],
        current.map(|c| f64::from(c.beat.map_or(0.0, |b| b.hz))),
        |d| {
            d.range(0.0..=f64::from(MAX_BEAT_HZ))
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .suffix(" Hz")
        },
        "Partial beat",
        "How many times a second the partial beats with a second sine this many Hz above \
         it, as a piano's unison strings do; 0 is off, no beat.",
        available,
    );
    let beat_level = number_field(
        ui,
        &p,
        cells[7],
        current
            .and_then(|c| c.beat)
            .map(|b| f64::from(db(b.depth).max(FLOOR_DB))),
        |d| {
            d.range(f64::from(FLOOR_DB)..=0.0)
                .speed(0.2)
                .suffix(" dB")
                .custom_formatter(|v, _| db_number(v as f32, FLOOR_DB))
                .custom_parser(|text| parse_db(text, FLOOR_DB))
        },
        "Partial beat level",
        "The second sine's level against the partial's, in dB: the louder it is, the \
         deeper the beat.",
        has_beat,
    );
    let beat_decay = number_field(
        ui,
        &p,
        cells[8],
        current.and_then(|c| c.beat).map(|b| f64::from(b.decay)),
        |d| {
            d.range(0.0..=f64::INFINITY)
                .speed(0.01)
                .min_decimals(2)
                .max_decimals(3)
                .suffix(" s")
        },
        "Partial beat decay",
        "Seconds the second sine takes to fall by 60 dB after its attack; above 0.",
        has_beat,
    );
    let beat_phase = number_field(
        ui,
        &p,
        cells[9],
        current.and_then(|c| c.beat).map(|b| f64::from(b.phase)),
        |d| d.range(0.0..=360.0).speed(1.0).max_decimals(1).suffix("°"),
        "Partial beat phase",
        "Degrees the second sine starts ahead of the partial: 180 starts the beat at a \
         dip.",
        has_beat,
    );

    let (Some(parts), Some(i), Some(old)) = (partials.as_mut(), place, current) else {
        return false;
    };
    let mut new = old;
    if let Some(v) = ratio {
        new.ratio = v as f32;
    }
    if let Some(v) = level {
        new.gain = gain_of(v as f32);
    }
    if let Some(v) = attack {
        new.attack = v as f32;
    }
    if let Some(v) = decay {
        new.decay = v as f32;
    }
    // A new knee starts its second stage at the first's decay, so it sounds the same until
    // Decay 2 is set; a knee of 0 takes the second stage away.
    if let Some(v) = knee {
        new.knee = (v > 0.0).then_some(v as f32);
        new.decay2 = new.knee.and(old.decay2.or(Some(new.decay)));
    }
    if let Some(v) = decay2 {
        new.decay2 = Some(v as f32);
    }
    // A new beat starts at half the partial's level, falling at its decay; a beat of 0
    // takes it away.
    if let Some(v) = beat_hz {
        let start = Beat {
            hz: 0.0,
            depth: 0.5,
            decay: new.decay,
            phase: 0.0,
        };
        new.beat = (v > 0.0).then(|| Beat {
            hz: v as f32,
            ..old.beat.unwrap_or(start)
        });
    }
    if let Some(b) = &mut new.beat {
        if let Some(v) = beat_level {
            b.depth = gain_of(v as f32);
        }
        if let Some(v) = beat_decay {
            b.decay = v as f32;
        }
        // 360° is 0°.
        if let Some(v) = beat_phase {
            b.phase = (v as f32).rem_euclid(360.0);
        }
    }
    new != old && parts.set(i, new).is_ok()
}

/// A drag-value field filling `rect`, in the number font on the content background as
/// the mockup's fields are, showing `value` as `look` sets it up, or a dash without one.
/// `name` names it for screen readers and heads its tooltip, over `help`. The value it
/// was changed to, if it was.
#[expect(
    clippy::too_many_arguments,
    reason = "one field's settings, each used once"
)]
fn number_field(
    ui: &mut Ui,
    p: &Palette,
    rect: Rect,
    value: Option<f64>,
    look: impl FnOnce(DragValue<'_>) -> DragValue<'_>,
    name: &str,
    help: &str,
    available: Availability,
) -> Option<f64> {
    let start = value.unwrap_or(0.0);
    let mut edited = start;
    let enabled = available.is_ok();
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::left_to_right(Align::Center));
    let response = ui
        .scope_builder(builder, |ui| {
            if !enabled {
                ui.disable();
            }
            let style = ui.style_mut();
            style.drag_value_text_style = TextStyle::Monospace;
            let widgets = &mut style.visuals.widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.bg_fill = p.background;
                state.weak_bg_fill = p.background;
            }
            widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
            let field = DragValue::new(&mut edited);
            let field = match value {
                Some(_) => look(field),
                None => field.custom_formatter(|_, _| "–".to_owned()),
            };
            ui.add(field.min_size(rect.size()))
        })
        .inner;
    response.widget_info(|| WidgetInfo {
        label: Some(name.to_owned()),
        ..WidgetInfo::drag_value(enabled, edited)
    });
    actions::describe(response, name, help, available);
    (value.is_some() && edited != start).then_some(edited)
}

/// A drag of a bar: which, from the pointer to its top, and the view when it began.
#[derive(Clone, Copy, Debug)]
struct Drag {
    index: usize,
    offset: Vec2,
    view: View,
}

/// Maps between ratios and levels and the plot on screen.
#[derive(Clone, Copy, Debug)]
struct View {
    plot: Rect,
    start: f32,
    end: f32,
}

impl View {
    /// The view of `partials` in an area at `area`: ratios from 0.5 (or below the
    /// lowest partial) to 8.5 (or past the highest).
    fn new(area: Rect, partials: Option<&Partials>) -> Self {
        let ratios = partials.map_or(&[][..], |p| p.partials()).iter();
        let (lowest, highest) = ratios.fold((START, 0.0_f32), |(lo, hi), p| {
            (lo.min(p.ratio), hi.max(p.ratio))
        });
        let start = if lowest < START {
            (lowest - 0.25).max(0.0)
        } else {
            START
        };
        let end = if highest > END - 0.5 {
            highest.ceil() + 0.5
        } else {
            END
        };
        Self {
            plot: Rect::from_min_max(area.min + vec2(10.0, 10.0), area.max - vec2(10.0, 22.0)),
            start,
            end,
        }
    }

    fn x(&self, ratio: f32) -> f32 {
        self.plot.left() + (ratio - self.start) / (self.end - self.start) * self.plot.width()
    }

    fn y(&self, gain: f32) -> f32 {
        let db = db(gain).max(FLOOR_DB);
        self.plot.bottom() - (db - FLOOR_DB) / -FLOOR_DB * self.plot.height()
    }

    /// The top of `partial`'s bar.
    fn top(&self, partial: &Partial) -> Pos2 {
        pos2(self.x(partial.ratio), self.y(partial.gain))
    }

    /// The ratio at `x`, within the view; with `snap`, the nearest whole harmonic.
    fn ratio_at(&self, x: f32, snap: bool) -> f32 {
        let t = (x - self.plot.left()) / self.plot.width();
        let ratio = (self.start + t * (self.end - self.start))
            .clamp(self.start.max(LOWEST_RATIO), self.end);
        if snap { ratio.round().max(1.0) } else { ratio }
    }

    /// The gain at `y`: silent at the floor or below it, 1 at the top or above it.
    fn gain_at(&self, y: f32) -> f32 {
        let db = FLOOR_DB - (self.plot.bottom() - y) / self.plot.height() * FLOOR_DB;
        if db <= FLOOR_DB {
            0.0
        } else {
            gain_of(db).min(1.0)
        }
    }
}

/// Where ratio `ratio` at gain `gain` is drawn in a plot at `area` showing `partials`;
/// lets tests aim at a bar's top or at a free place.
#[cfg(test)]
pub(crate) fn plot_pos(area: Rect, partials: Option<&Partials>, ratio: f32, gain: f32) -> Pos2 {
    let view = View::new(area, partials);
    pos2(view.x(ratio), view.y(gain))
}

/// The partials, or none.
fn list(partials: &Option<Partials>) -> &[Partial] {
    partials.as_ref().map_or(&[][..], |p| p.partials())
}

/// Keeps `selected` a partial's place, or 0 without partials.
fn keep_valid(partials: &Option<Partials>, selected: &mut usize) {
    *selected = (*selected).min(list(partials).len().saturating_sub(1));
}

/// The bar under `pos`: its top within reach, or its bar; the one whose top is nearest.
fn hit(partials: &[Partial], view: &View, pos: Pos2) -> Option<usize> {
    partials
        .iter()
        .enumerate()
        .filter_map(|(i, partial)| {
            let top = view.top(partial);
            let on_bar = (pos.x - top.x).abs() <= BAR_GRAB
                && (top.y..=view.plot.bottom() + 2.0).contains(&pos.y);
            (on_bar || top.distance(pos) <= GRAB_RADIUS).then(|| (i, top.distance(pos)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Adds a partial at `pos`, creating the partials when there are none, and selects it;
/// returns whether it was added (not past [`MAX_PARTIALS`]).
fn add(
    partials: &mut Option<Partials>,
    selected: &mut usize,
    view: &View,
    pos: Pos2,
    snap: bool,
) -> bool {
    let partial = Partial {
        ratio: view.ratio_at(pos.x, snap),
        gain: view.gain_at(pos.y),
        attack: 0.0,
        decay: NEW_DECAY,
        knee: None,
        decay2: None,
        beat: None,
    };
    match partials {
        Some(parts) if parts.partials().len() < MAX_PARTIALS => match parts.push(partial) {
            Ok(i) => {
                *selected = i;
                true
            }
            Err(_) => false,
        },
        Some(_) => false,
        None => match Partials::new(default_partials().level, vec![partial]) {
            Ok(created) => {
                *partials = Some(created);
                *selected = 0;
                true
            }
            Err(_) => false,
        },
    }
}

/// Deletes partial `i`; the only one takes the partials with it.
fn delete(partials: &mut Option<Partials>, selected: &mut usize, i: usize) -> bool {
    let Some(parts) = partials else {
        return false;
    };
    if parts.partials().len() == 1 {
        *partials = None;
        *selected = 0;
        return true;
    }
    let removed = parts.remove(i);
    if removed && *selected > i {
        *selected -= 1;
    }
    keep_valid(partials, selected);
    removed
}

/// The area, the harmonic grid with its numbers, then a bar per partial, the selected
/// one last and in the accent.
#[expect(
    clippy::too_many_arguments,
    reason = "the plot's state, each used once"
)]
fn paint(
    painter: &Painter,
    p: &Palette,
    area: Rect,
    view: &View,
    partials: &[Partial],
    selected: usize,
    hot: Option<usize>,
    colour: Color32,
) {
    canvas::area(painter, p, area);
    let plot = view.plot;
    let per_harmonic = plot.width() / (view.end - view.start);
    let every = (LABEL_SPACING / per_harmonic).ceil().max(1.0) as usize;
    let first = view.start.ceil().max(1.0) as usize;
    for h in first..=view.end.floor() as usize {
        let x = view.x(h as f32);
        painter.vline(x, plot.y_range(), Stroke::new(1.0, canvas::grid(p)));
        if h % every == 0 || every == 1 {
            painter.text(
                pos2(x, area.bottom() - 11.0),
                Align2::CENTER_CENTER,
                h.to_string(),
                FontId::proportional(SMALL_SIZE),
                p.muted,
            );
        }
    }
    painter.hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, p.border));
    let order = (0..partials.len())
        .filter(|&i| i != selected)
        .chain((selected < partials.len()).then_some(selected));
    for i in order {
        let top = view.top(&partials[i]);
        let c = if i == selected { p.accent } else { colour };
        let bar = Rect::from_min_max(
            pos2(top.x - BAR_HALF_WIDTH, top.y),
            pos2(top.x + BAR_HALF_WIDTH, plot.bottom()),
        );
        painter.rect_filled(bar, 2.0, canvas::soft_bg(p, c, 0.7));
        if hot == Some(i) {
            canvas::hot_point(painter, p, top);
        } else {
            canvas::point(painter, p, top, POINT_RADIUS, c);
        }
    }
}

/// `gain` in dB (−∞ for 0).
fn db(gain: f32) -> f32 {
    20.0 * gain.log10()
}

/// The gain `db` dB stands for.
fn gain_of(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// A ratio as the readout and field show it, such as `2.76`.
fn ratio_text(ratio: f32) -> String {
    let text = format!("{ratio:.3}");
    match text.strip_suffix('0') {
        Some(two) => two.to_owned(),
        None => text,
    }
}

/// `gain` as a level, such as `−14 dB`; at or below `floor_db`, silent: `−∞ dB`.
pub fn level_text(gain: f32, floor_db: f32) -> String {
    format!("{} dB", db_number(db(gain), floor_db))
}

/// A level in dB to a tenth, without a trailing `.0`, with a real minus sign; at or below
/// `floor_db`, `−∞`.
fn db_number(db: f32, floor_db: f32) -> String {
    if db <= floor_db {
        return "−∞".to_owned();
    }
    // Adding 0 turns −0 into 0.
    let tenths = (db * 10.0).round() / 10.0 + 0.0;
    let text = if tenths.fract() == 0.0 {
        format!("{tenths:.0}")
    } else {
        format!("{tenths:.1}")
    };
    text.replace('-', "−")
}

/// A typed level, such as `-14`, `−14 dB` or `-inf`; `−∞` and `-inf` give `floor_db`.
fn parse_db(text: &str, floor_db: f32) -> Option<f64> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .replace('−', "-");
    let number = text.trim_end_matches("db");
    match number {
        "-∞" | "-inf" => Some(f64::from(floor_db)),
        _ => number.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Key, Modifiers, PointerButton};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use synth_core::instrument::Sound;

    use super::*;

    struct State {
        sound: Sound,
        selected: usize,
        plot: Rect,
        changes: usize,
    }

    /// A harness showing the plot and the fields of a sound with `partials`.
    fn harness(partials: Option<Partials>) -> Harness<'static, State> {
        let mut sound = Sound::init();
        sound.partials = partials;
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 320.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, state: &mut State| {
                    let full = ui.max_rect();
                    let plot = Rect::from_min_size(full.min, vec2(full.width(), 200.0));
                    let fields = Rect::from_min_size(
                        plot.left_bottom() + vec2(0.0, 8.0),
                        vec2(full.width(), 80.0),
                    );
                    let partials = &mut state.sound.partials;
                    let colour = Color32::from_rgb(80, 160, 120);
                    let mut changed =
                        partials_plot(ui, plot, partials, &mut state.selected, colour);
                    changed |= partial_fields(ui, fields, partials, state.selected);
                    state.changes += usize::from(changed);
                    state.plot = plot;
                },
                State {
                    sound,
                    selected: 0,
                    plot: Rect::NOTHING,
                    changes: 0,
                },
            );
        harness.run();
        harness
    }

    fn with(ratios_and_db: &[(f32, f32)]) -> Option<Partials> {
        let list = ratios_and_db
            .iter()
            .map(|&(ratio, level)| Partial {
                ratio,
                gain: gain_of(level),
                attack: 0.0,
                decay: 0.4,
                knee: None,
                decay2: None,
                beat: None,
            })
            .collect();
        Some(Partials::new(default_partials().level, list).unwrap())
    }

    fn partials(h: &Harness<'_, State>) -> Vec<Partial> {
        h.state()
            .sound
            .partials
            .as_ref()
            .map_or_else(Vec::new, |p| p.partials().to_vec())
    }

    /// Where ratio `ratio` at `level` dB is, in the view of the partials as they are.
    fn at(h: &Harness<'_, State>, ratio: f32, level: f32) -> Pos2 {
        let state = h.state();
        plot_pos(
            state.plot,
            state.sound.partials.as_ref(),
            ratio,
            gain_of(level),
        )
    }

    fn assert_valid(h: &Harness<'_, State>) {
        let state = h.state();
        state.sound.check().unwrap();
        assert!(state.selected < partials(h).len().max(1));
    }

    fn click(h: &mut Harness<'_, State>, pos: Pos2, button: PointerButton) {
        h.hover_at(pos);
        h.run();
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.run();
    }

    /// A double-click, long enough after any earlier click not to count as a third.
    fn double_click(h: &mut Harness<'_, State>, pos: Pos2) {
        h.run_steps(30);
        click(h, pos, PointerButton::Primary);
        click(h, pos, PointerButton::Primary);
    }

    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        h.drop_at(to);
        h.run();
    }

    /// Types `text` into the field named `name`, then presses Enter.
    fn type_into(h: &mut Harness<'_, State>, name: &str, text: &str) {
        h.get_by_label(name).click();
        h.run();
        h.get_by_label(name).type_text(text);
        h.run();
        h.key_press(Key::Enter);
        h.run();
    }

    fn close(a: f32, b: f32, within: f32) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn a_double_click_adds_a_partial_creating_the_partials_when_there_are_none() {
        let mut h = harness(None);
        assert!(
            h.get_by_label("Partial ratio")
                .accesskit_node()
                .is_disabled()
        );
        actions::rest_on(&mut h, "Partial ratio");
        h.get_by_label(NO_PARTIALS);

        let pos = at(&h, 3.0, -20.0);
        double_click(&mut h, pos);
        let added = partials(&h);
        assert_eq!(added.len(), 1);
        assert!(close(added[0].ratio, 3.0, 0.01), "{added:?}");
        assert!(close(db(added[0].gain), -20.0, 0.2), "{added:?}");
        assert_eq!(
            h.state().sound.partials.as_ref().unwrap().level,
            default_partials().level
        );
        assert_valid(&h);
        assert!(
            !h.get_by_label("Partial ratio")
                .accesskit_node()
                .is_disabled()
        );

        // Shift puts the next one on a whole harmonic, and selects it.
        h.event(Event::ModifiersChanged(Modifiers::SHIFT));
        let pos = at(&h, 5.2, -10.0);
        double_click(&mut h, pos);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run();
        let added = partials(&h);
        assert_eq!(added.len(), 2);
        assert_eq!(added[1].ratio, 5.0);
        assert_eq!(h.state().selected, 1);
        assert_valid(&h);
    }

    #[test]
    fn a_double_click_on_the_labels_around_the_plot_adds_nothing() {
        let mut h = harness(None);
        let area = h.state().plot;
        // On the ratio labels under the plot, and in the padding at its left.
        let under = pos2(at(&h, 3.0, -20.0).x, area.bottom() - 6.0);
        let left = pos2(area.left() + 4.0, area.center().y);
        for pos in [under, left] {
            double_click(&mut h, pos);
            assert!(h.state().sound.partials.is_none(), "at {pos:?}");
            assert_eq!(h.state().changes, 0);
        }
    }

    #[test]
    fn a_double_click_adds_nothing_past_the_most_partials() {
        let full: Vec<(f32, f32)> = (0..MAX_PARTIALS)
            .map(|i| (1.0 + i as f32 * 0.2, -6.0))
            .collect();
        let mut h = harness(with(&full));
        let pos = at(&h, 4.1, -30.0);
        double_click(&mut h, pos);
        assert_eq!(partials(&h).len(), MAX_PARTIALS);
        assert_eq!(h.state().changes, 0);
    }

    #[test]
    fn dragging_a_bar_sets_its_ratio_and_level_and_clicking_one_selects_it() {
        let mut h = harness(with(&[(2.76, -14.0), (5.4, -24.0)]));
        // The readout by the pointer names the ratio and level.
        h.hover_at(at(&h, 2.76, -14.0));
        h.run();
        h.get_by_label("2.76 × · −14 dB");

        let (from, to) = (at(&h, 2.76, -14.0), at(&h, 3.5, -20.0));
        drag(&mut h, from, to);
        let moved = partials(&h)[0];
        assert!(close(moved.ratio, 3.5, 0.01), "{moved:?}");
        assert!(close(db(moved.gain), -20.0, 0.2), "{moved:?}");
        assert_eq!(moved.decay, 0.4, "the decay stays");
        assert_valid(&h);

        // The bar below its top can be clicked too.
        let pos = at(&h, 5.4, -35.0);
        click(&mut h, pos, PointerButton::Primary);
        assert_eq!(h.state().selected, 1);

        // Down to the floor, it falls silent; Shift snaps it to a whole harmonic.
        h.event(Event::ModifiersChanged(Modifiers::SHIFT));
        let (from, to) = (at(&h, 5.4, -24.0), at(&h, 6.2, FLOOR_DB) + vec2(0.0, 6.0));
        drag(&mut h, from, to);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run();
        let moved = partials(&h)[1];
        assert_eq!((moved.ratio, moved.gain), (6.0, 0.0));
        assert_eq!(h.state().selected, 1);
        assert_valid(&h);
    }

    #[test]
    fn the_fields_edit_the_selected_partial_and_refuse_a_zero_decay() {
        let mut h = harness(with(&[(2.0, -6.0), (2.76, -14.0)]));
        h.state_mut().selected = 1;
        h.run();
        let field = h.get_by_label("Partial ratio");
        assert_eq!(field.accesskit_node().value().as_deref(), Some("2.76"));
        let field = h.get_by_label("Partial level");
        assert_eq!(field.accesskit_node().value().as_deref(), Some("−14 dB"));

        type_into(&mut h, "Partial attack", "0.05");
        type_into(&mut h, "Partial decay", "2.5");
        type_into(&mut h, "Partial level", "-6");
        let edited = partials(&h)[1];
        assert_eq!((edited.attack, edited.decay), (0.05, 2.5));
        assert!(close(db(edited.gain), -6.0, 0.01), "{edited:?}");
        assert_eq!(partials(&h)[0].decay, 0.4, "the other partial stays");
        assert_valid(&h);

        // A partial must decay: 0 is refused, and nothing changes.
        let changes = h.state().changes;
        type_into(&mut h, "Partial decay", "0");
        assert_eq!(partials(&h)[1].decay, 2.5);
        assert_eq!(h.state().changes, changes);
        assert_valid(&h);

        // A ratio past the grid's end widens the plot to show it, where it can be grabbed.
        type_into(&mut h, "Partial ratio", "12");
        assert_eq!(partials(&h)[1].ratio, 12.0);
        let top = at(&h, 12.0, -6.0);
        assert!(h.state().plot.contains(top));
        let pos = at(&h, 2.0, -6.0);
        click(&mut h, pos, PointerButton::Primary);
        assert_eq!(h.state().selected, 0);
        click(&mut h, top, PointerButton::Primary);
        assert_eq!(h.state().selected, 1);
    }

    #[test]
    fn a_knee_adds_a_second_stage_that_decay_2_sets_and_a_zero_knee_takes_away() {
        let mut h = harness(with(&[(2.0, -6.0), (2.76, -14.0)]));
        h.state_mut().selected = 1;
        h.run();
        let disabled = |h: &Harness<'_, State>| {
            h.get_by_label("Partial decay 2")
                .accesskit_node()
                .is_disabled()
        };
        assert!(disabled(&h), "no knee, no second decay");

        // A knee starts the second stage at the first decay, so it sounds the same.
        type_into(&mut h, "Partial knee", "20");
        let edited = partials(&h)[1];
        assert_eq!((edited.knee, edited.decay2), (Some(20.0), Some(0.4)));
        assert!(!disabled(&h));
        type_into(&mut h, "Partial decay 2", "3");
        assert_eq!(partials(&h)[1].decay2, Some(3.0));
        assert_eq!(h.state().changes, 2, "one change each");
        assert_valid(&h);

        // A knee of 0 is off: the second stage goes, and the other partial never had one.
        type_into(&mut h, "Partial knee", "0");
        let edited = partials(&h)[1];
        assert_eq!((edited.knee, edited.decay2), (None, None));
        assert_eq!(partials(&h)[0].knee, None);
        assert_valid(&h);
    }

    #[test]
    fn a_beat_adds_a_second_sine_its_fields_set_and_a_zero_beat_takes_away() {
        let mut h = harness(with(&[(2.0, -6.0), (2.76, -14.0)]));
        h.state_mut().selected = 1;
        h.run();
        let disabled = |h: &Harness<'_, State>| {
            [
                "Partial beat level",
                "Partial beat decay",
                "Partial beat phase",
            ]
            .map(|name| h.get_by_label(name).accesskit_node().is_disabled())
        };
        assert_eq!(disabled(&h), [true; 3], "no beat, no beat fields");

        // A beat starts at half the partial's level, falling at its decay, in phase.
        type_into(&mut h, "Partial beat", "1.5");
        let mut beat = Beat {
            hz: 1.5,
            depth: 0.5,
            decay: 0.4,
            phase: 0.0,
        };
        assert_eq!(partials(&h)[1].beat, Some(beat));
        assert_eq!(disabled(&h), [false; 3]);

        // Each field sets its own value only, the speed too.
        type_into(&mut h, "Partial beat level", "-12");
        beat.depth = gain_of(-12.0);
        assert_eq!(partials(&h)[1].beat, Some(beat));
        type_into(&mut h, "Partial beat decay", "3");
        beat.decay = 3.0;
        assert_eq!(partials(&h)[1].beat, Some(beat));
        type_into(&mut h, "Partial beat phase", "90");
        beat.phase = 90.0;
        assert_eq!(partials(&h)[1].beat, Some(beat));
        type_into(&mut h, "Partial beat", "2");
        beat.hz = 2.0;
        assert_eq!(partials(&h)[1].beat, Some(beat));
        assert_eq!(h.state().changes, 5, "one change each");

        // A whole turn is no turn.
        type_into(&mut h, "Partial beat phase", "360");
        assert_eq!(partials(&h)[1].beat.map(|b| b.phase), Some(0.0));
        assert_valid(&h);

        // A beat of 0 is off, and the other partial never had one.
        type_into(&mut h, "Partial beat", "0");
        assert_eq!(partials(&h)[1].beat, None);
        assert_eq!(disabled(&h), [true; 3]);
        assert_eq!(partials(&h)[0].beat, None);
        assert_valid(&h);
    }

    #[test]
    fn deleting_partials_down_to_none_switches_them_off() {
        let mut h = harness(with(&[(2.0, -6.0), (3.0, -12.0)]));
        h.state_mut().selected = 1;
        let pos = at(&h, 2.0, -6.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Delete partial").click();
        h.run();
        assert_eq!(partials(&h).len(), 1);
        assert_eq!(partials(&h)[0].ratio, 3.0);
        assert_valid(&h);

        let pos = at(&h, 3.0, -12.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Delete partial").click();
        h.run();
        assert!(h.state().sound.partials.is_none());
        assert_eq!(h.state().selected, 0);
        assert!(
            h.get_by_label("Partial decay")
                .accesskit_node()
                .is_disabled()
        );
        assert_valid(&h);
    }

    #[test]
    fn levels_read_in_db_with_a_silent_floor() {
        assert_eq!(level_text(gain_of(-14.0), FLOOR_DB), "−14 dB");
        assert_eq!(level_text(gain_of(-6.25), FLOOR_DB), "−6.3 dB");
        assert_eq!(level_text(1.0, FLOOR_DB), "0 dB");
        assert_eq!(level_text(0.0, FLOOR_DB), "−∞ dB");
        assert_eq!(parse_db("−14 dB", FLOOR_DB), Some(-14.0));
        assert_eq!(parse_db("-inf", FLOOR_DB), Some(f64::from(FLOOR_DB)));
        assert_eq!(ratio_text(2.76), "2.76");
        assert_eq!(ratio_text(2.003), "2.003");
    }
}
