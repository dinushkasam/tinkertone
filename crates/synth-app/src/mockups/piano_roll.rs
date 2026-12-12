//! The Piano roll view's mockup (design §2.7, with the ruler of §2.8): the tools, the
//! scale helper, ghost notes and zoom in a toolbar; the ruler; a key strip; the grid in
//! sixteenths with the rows outside D major shaded; the Violin's notes with four
//! selected and the other tracks' notes as ghosts; and the velocity lane, with a ramp
//! being drawn across several bars.

use eframe::egui::{
    Align, Align2, Layout, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2,
    vec2,
};
use egui_material_icons::icons::{
    ICON_ARROW_SELECTOR_TOOL, ICON_EDIT, ICON_INK_ERASER, ICON_ZOOM_IN, ICON_ZOOM_OUT,
};

use super::arrange::{self, RULER_HEIGHT, Timeline};
use super::kit::{self, Look, Mock, SELECTED, SampleNote, Tab};
use crate::theme::{self, CHIP_RADIUS, INLINE_ICON_SIZE, SMALL_SIZE};

/// The Piano roll screen: the shell, with Piano roll as the only view.
pub fn screen(ui: &mut Ui) {
    kit::single(ui, Tab::PianoRoll, draw);
}

/// Width of the key strip, height of a key's row, and the least height of the velocity
/// lane (it also takes what is left below the last whole row).
const KEYS_WIDTH: f32 = 56.0;
const ROW_HEIGHT: f32 = 14.0;
const VELOCITY_HEIGHT: f32 = 90.0;
/// The view shows bars 4 to 10, and keys around this one (C♯5, the middle of the
/// Violin's line).
const FIRST_BEAT: f32 = 12.0;
const VISIBLE_BEATS: f32 = 28.0;
const CENTRE_KEY: f32 = 73.5;
/// The snap: sixteenths.
const SNAP: f32 = 0.25;
/// Pitch classes in D major, from C.
const D_MAJOR: [bool; 12] = [
    false, true, true, false, true, false, true, true, false, true, false, true,
];
/// The selected notes, by start: the four eighths that open bar 7.
const SELECTED_NOTES: [f32; 4] = [24.0, 24.5, 25.0, 25.5];
/// The velocity ramp being drawn: from (beat, velocity) to (beat, velocity).
const RAMP: [(f32, f32); 2] = [(23.8, 0.38), (27.7, 0.95)];

/// The view's content, drawn in the pane body `ui` covers.
pub fn draw(ui: &mut Ui, m: &Mock) {
    let body = ui.max_rect();
    let painter = ui.painter().clone();
    let toolbar = Rect::from_min_size(body.min, vec2(body.width(), kit::VIEW_TOOLBAR_HEIGHT));
    self::toolbar(ui, m, toolbar);
    painter.hline(
        body.x_range(),
        toolbar.bottom(),
        Stroke::new(1.0, m.p.border),
    );

    let left = body.left() + KEYS_WIDTH;
    let ruler = Rect::from_min_max(
        pos2(left, toolbar.bottom() + 1.0),
        pos2(body.right(), toolbar.bottom() + 1.0 + RULER_HEIGHT),
    );
    // Whole rows only; the velocity lane takes what is left over.
    let rows = ((body.bottom() - VELOCITY_HEIGHT - ruler.bottom() - 1.0) / ROW_HEIGHT).floor();
    let grid = Rect::from_min_size(
        pos2(left, ruler.bottom() + 1.0),
        vec2(body.right() - left, rows * ROW_HEIGHT),
    );
    let velocity = Rect::from_min_max(pos2(left, grid.bottom()), body.max);
    let tl = Timeline {
        left,
        right: body.right(),
        first: FIRST_BEAT,
        beat_width: grid.width() / VISIBLE_BEATS,
    };

    let top_key = (CENTRE_KEY + rows / 2.0).floor() as i32;
    let row_top = |key: i32| grid.top() + (top_key - key) as f32 * ROW_HEIGHT;

    paint_rows(&painter, m, &tl, grid, top_key);
    paint_notes(&painter, m, &tl, grid, &row_top);
    arrange::paint_past_end(&painter.with_clip_rect(grid), m, &tl, grid);
    arrange::paint_playhead(&painter.with_clip_rect(grid), m, &tl, grid);

    let keys = Rect::from_min_max(pos2(body.left(), grid.top()), pos2(left, grid.bottom()));
    paint_keys(&painter, m, keys, top_key, &row_top);

    paint_velocity(&painter, m, &tl, velocity);
    let corner = Rect::from_min_max(
        pos2(body.left(), toolbar.bottom() + 1.0),
        ruler.left_bottom(),
    );
    painter.rect_filled(corner, 0.0, m.p.panel);
    painter.hline(
        corner.x_range(),
        corner.bottom(),
        Stroke::new(1.0, m.p.border),
    );
    let label = Rect::from_min_max(pos2(body.left(), velocity.top()), velocity.left_bottom());
    painter.rect_filled(label, 0.0, m.p.panel);
    arrange::small_label(&painter, m, label.left_top() + vec2(8.0, 14.0), "Velocity");
    painter.hline(body.x_range(), velocity.top(), Stroke::new(1.0, m.p.border));
    painter.vline(
        left,
        toolbar.bottom()..=body.bottom(),
        Stroke::new(1.0, m.p.border),
    );

    arrange::paint_ruler(ui, &painter, m, &tl, ruler);
}

/// The toolbar (kit contract): the three tools, then the scale helper, ghost notes, the
/// track being edited and zoom.
fn toolbar(ui: &mut Ui, m: &Mock, rect: Rect) {
    let row = Rect::from_min_max(
        pos2(rect.left() + kit::TOOLBAR_INSET, rect.top() + 4.0),
        pos2(rect.right() - kit::TOOLBAR_INSET, rect.top() + 32.0),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            kit::icon_button(ui, m, ICON_ARROW_SELECTOR_TOOL, Look::Plain);
            kit::icon_button(ui, m, ICON_EDIT, Look::On);
            kit::icon_button(ui, m, ICON_INK_ERASER, Look::Plain);
            kit::divider(ui, m);
            kit::caption(ui, m, "Scale");
            kit::combo(ui, m, "D major", 112.0);
            kit::button(ui, m, "Snap to scale", Look::Plain);
            kit::divider(ui, m);
            kit::button(ui, m, "Ghost notes", Look::On);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                kit::icon_button(ui, m, ICON_ZOOM_IN, Look::Plain);
                kit::icon_button(ui, m, ICON_ZOOM_OUT, Look::Plain);
                kit::divider(ui, m);
                track_label(ui, m);
            });
        },
    );
}

/// The track being edited: its colour and name.
fn track_label(ui: &mut Ui, m: &Mock) {
    let track = &kit::tracks()[SELECTED];
    let font = eframe::egui::FontId::proportional(theme::TEXT_SIZE);
    let width = 8.0 + 8.0 + kit::text_width(ui, track.name, &font) + 4.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, theme::CONTROL_HEIGHT),
        eframe::egui::Sense::hover(),
    );
    let painter = ui.painter();
    painter.circle_filled(pos2(rect.left() + 4.0, rect.center().y), 4.0, track.colour);
    painter.text(
        pos2(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        track.name,
        font,
        m.p.text,
    );
}

/// The rows, shaded outside D major, with the loop and the grid lines over them.
fn paint_rows(painter: &Painter, m: &Mock, tl: &Timeline, grid: Rect, top_key: i32) {
    let painter = painter.with_clip_rect(grid.intersect(painter.clip_rect()));
    let shaded = theme::off_scale_row(&m.p, m.dark);
    let row_line = theme::mix(m.p.background, m.p.border, 0.3);
    let rows = (grid.height() / ROW_HEIGHT).ceil() as i32;
    painter.rect_filled(grid, 0.0, m.p.background);
    for i in 0..rows {
        let key = top_key - i;
        if !D_MAJOR[key.rem_euclid(12) as usize] {
            let y = grid.top() + i as f32 * ROW_HEIGHT;
            painter.rect_filled(
                Rect::from_x_y_ranges(grid.x_range(), y..=y + ROW_HEIGHT),
                0.0,
                shaded,
            );
        }
    }
    arrange::paint_loop(&painter, m, tl, grid);
    arrange::paint_grid(&painter, m, tl, grid, SNAP);
    for i in 1..=rows {
        let key = top_key - i + 1;
        let y = grid.top() + i as f32 * ROW_HEIGHT;
        // Between B and C, the octave, a little stronger.
        let colour = if key.rem_euclid(12) == 0 {
            theme::mix(m.p.background, m.p.border, 0.8)
        } else {
            row_line
        };
        painter.hline(grid.x_range(), y, Stroke::new(1.0, colour));
    }
}

/// The other tracks' notes as ghosts, then the Violin's, four of them selected.
fn paint_notes(
    painter: &Painter,
    m: &Mock,
    tl: &Timeline,
    grid: Rect,
    row_top: &dyn Fn(i32) -> f32,
) {
    let painter = painter.with_clip_rect(grid.intersect(painter.clip_rect()));
    let tracks = kit::tracks();
    let rect = |n: &SampleNote| {
        let y = row_top(i32::from(n.key));
        Rect::from_min_max(
            pos2(tl.x(n.start) + 1.0, y + 1.0),
            pos2(tl.x(n.start + n.len) - 1.0, y + ROW_HEIGHT - 1.0),
        )
    };
    for (i, track) in tracks.iter().enumerate() {
        if i == SELECTED {
            continue;
        }
        let fill = m.soft_bg(track.colour, if m.dark { 0.1 } else { 0.12 });
        let edge = Stroke::new(
            1.0,
            m.soft_bg(track.colour, if m.dark { 0.3 } else { 0.35 }),
        );
        for n in kit::notes(i) {
            painter.rect(rect(&n), 3.0, fill, edge, StrokeKind::Inside);
        }
    }
    let colour = tracks[SELECTED].colour;
    let normal = m.soft_bg(colour, 0.5);
    let edge = Stroke::new(1.0, m.soft_bg(colour, 0.9));
    let outline = Stroke::new(1.5, m.p.text);
    for n in kit::notes(SELECTED) {
        if is_selected(&n) {
            painter.rect(rect(&n), 3.0, colour, outline, StrokeKind::Inside);
        } else {
            painter.rect(rect(&n), 3.0, normal, edge, StrokeKind::Inside);
        }
    }
}

fn is_selected(n: &SampleNote) -> bool {
    SELECTED_NOTES.contains(&n.start)
}

/// The key strip: white and black keys, with each C named. In the light theme the white
/// keys are outlined bodies on a raised strip, so they stand apart from the grid.
fn paint_keys(painter: &Painter, m: &Mock, keys: Rect, top_key: i32, row_top: &dyn Fn(i32) -> f32) {
    let painter = painter.with_clip_rect(keys.intersect(painter.clip_rect()));
    let (white, black, label) = if m.dark {
        (
            theme::mix(m.p.panel, m.p.text, 0.64),
            m.p.background,
            m.p.background,
        )
    } else {
        (m.p.panel, theme::mix(m.p.panel, m.p.text, 0.82), m.p.muted)
    };
    let is_black = |key: i32| matches!(key.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
    let rows = (keys.height() / ROW_HEIGHT).ceil() as i32;
    let lowest = top_key - rows;
    if m.dark {
        painter.rect_filled(keys, 0.0, white);
    } else {
        painter.rect_filled(keys, 0.0, m.p.raised);
    }
    // White keys reach into the middle of the black keys beside them.
    let seam = Stroke::new(1.0, theme::mix(white, m.p.border, 0.5));
    for key in (lowest - 1..=top_key + 1).filter(|&k| !is_black(k)) {
        let top = if is_black(key + 1) {
            row_top(key + 1) + ROW_HEIGHT / 2.0
        } else {
            row_top(key)
        };
        let bottom = if is_black(key - 1) {
            row_top(key - 1) + ROW_HEIGHT / 2.0
        } else {
            row_top(key) + ROW_HEIGHT
        };
        if m.dark {
            painter.hline(keys.x_range(), bottom, seam);
        } else {
            let body = Rect::from_min_max(
                pos2(keys.left() - 4.0, top + 0.5),
                pos2(keys.right() - 1.0, bottom - 0.5),
            );
            painter.rect(
                body,
                CHIP_RADIUS,
                white,
                Stroke::new(1.0, m.p.border),
                StrokeKind::Inside,
            );
        }
    }
    let black_width = (keys.width() * 0.58).round();
    for key in lowest..=top_key {
        let y = row_top(key);
        if is_black(key) {
            let r = Rect::from_min_size(
                pos2(keys.left(), y + 1.0),
                vec2(black_width, ROW_HEIGHT - 2.0),
            );
            painter.rect_filled(r, CHIP_RADIUS / 2, black);
        }
        if key.rem_euclid(12) == 0 {
            painter.text(
                pos2(keys.right() - 6.0, y + ROW_HEIGHT / 2.0),
                Align2::RIGHT_CENTER,
                format!("C{}", key / 12 - 1),
                eframe::egui::FontId::proportional(SMALL_SIZE),
                label,
            );
        }
    }
}

/// The velocity lane: a bar per Violin note, the selected ones highlighted, and a ramp
/// being drawn across several.
fn paint_velocity(painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, 0.0, m.p.background);
    arrange::paint_loop(&painter, m, tl, rect);
    let lane = Rect::from_min_max(
        pos2(rect.left(), rect.top() + 12.0),
        pos2(rect.right(), rect.bottom() - 8.0),
    );
    let guide = theme::mix(m.p.background, m.p.border, 0.5);
    for f in [0.5, 1.0] {
        let y = lane.bottom() - lane.height() * f;
        painter.add(Shape::dashed_line(
            &[pos2(lane.left(), y), pos2(lane.right(), y)],
            Stroke::new(1.0, guide),
            4.0,
            4.0,
        ));
    }
    painter.hline(lane.x_range(), lane.bottom(), Stroke::new(1.0, guide));
    let colour = kit::tracks()[SELECTED].colour;
    let normal = m.soft_bg(colour, if m.dark { 0.5 } else { 0.45 });
    for n in kit::notes(SELECTED) {
        let x = tl.x(n.start) + 2.0;
        let top = lane.bottom() - lane.height() * n.vel;
        let (fill, head) = if is_selected(&n) {
            (colour, 3.5)
        } else {
            (normal, 3.0)
        };
        painter.rect_filled(
            Rect::from_min_max(pos2(x - 1.0, top), pos2(x + 1.0, lane.bottom())),
            0.0,
            fill,
        );
        painter.circle_filled(pos2(x, top), head, fill);
        if is_selected(&n) {
            painter.circle_stroke(pos2(x, top), head + 1.5, Stroke::new(1.5, m.p.text));
        }
    }

    // The ramp, from where the drag began to the pointer.
    let point = |(beat, vel): (f32, f32)| pos2(tl.x(beat), lane.bottom() - lane.height() * vel);
    let (a, b) = (point(RAMP[0]), point(RAMP[1]));
    painter.line_segment([a, b], Stroke::new(2.0, m.p.accent));
    painter.circle_filled(a, 3.5, m.p.accent);
    painter.circle(b, 4.0, m.p.background, Stroke::new(2.0, m.p.accent));
    kit::icon_at(
        &painter,
        b + vec2(7.0, -7.0),
        ICON_EDIT,
        INLINE_ICON_SIZE,
        m.p.text,
    );
    readout(&painter, m, b + vec2(22.0, 2.0), "121");
}

/// A live readout in a small chip, left-centred at `pos`.
fn readout(painter: &Painter, m: &Mock, pos: Pos2, text: &str) {
    let chip = Rect::from_min_size(pos - vec2(0.0, 9.0), vec2(32.0, 18.0));
    painter.rect(
        chip,
        CHIP_RADIUS,
        m.p.raised,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    painter.text(
        chip.center(),
        Align2::CENTER_CENTER,
        text,
        theme::number_font(),
        m.p.text,
    );
}
