//! The Arrange view's mockup (design §2.6, with the loop and end marker of §2.8): a
//! toolbar, a ruler, and a lane per track with its notes drawn small in its colour. The
//! loop shows on the ruler and faintly through the lanes, the end marker closes the song
//! with a few dimmed bars after it, and a time range is selected across three tracks,
//! ready to duplicate.
//!
//! It also holds the timeline drawing the piano roll shares: the ruler, the grid, the
//! loop, the stretch past the end and the playhead.

use eframe::egui::{
    Align, Align2, Color32, FontId, Layout, Painter, Rect, Shape, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};
use egui_material_icons::icons::{ICON_CHEVRON_RIGHT, ICON_ZOOM_IN, ICON_ZOOM_OUT};

use super::kit::{self, BEATS_PER_BAR, LOOP, Look, Mock, PLAYHEAD, SELECTED, SONG_BARS, Tab};
use crate::theme::{self, CHIP_RADIUS, CONTROL_RADIUS, INLINE_ICON_SIZE, SMALL_SIZE};

/// The Arrange screen: the shell, with Arrange as the only view.
pub fn screen(ui: &mut Ui) {
    kit::single(ui, Tab::Arrange, draw);
}

/// Height of the timeline rulers, Arrange's and the piano roll's.
pub(super) const RULER_HEIGHT: f32 = 28.0;
/// Width of the lane headers, left of the lanes.
const HEADER_WIDTH: f32 = 104.0;
/// Lanes share the height they have, up to this.
const MAX_LANE_HEIGHT: f32 = 72.0;
/// How far the timeline scrolls past the end marker, in bars.
const BARS_PAST_END: f32 = 2.5;
/// The selected section: bars 9 to 13 (beats 32 to 48) on the first three tracks.
const SELECTION: (f32, f32) = (32.0, 48.0);
const SELECTION_TRACKS: usize = 3;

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

    let ruler = Rect::from_min_max(
        pos2(body.left() + HEADER_WIDTH, toolbar.bottom() + 1.0),
        pos2(body.right(), toolbar.bottom() + 1.0 + RULER_HEIGHT),
    );
    let lanes = Rect::from_min_max(pos2(ruler.left(), ruler.bottom()), body.max);
    let headers = Rect::from_min_max(pos2(body.left(), ruler.bottom()), lanes.left_bottom());
    let end = SONG_BARS * BEATS_PER_BAR;
    let tl = Timeline {
        left: lanes.left(),
        right: lanes.right(),
        first: 0.0,
        beat_width: lanes.width() / (end + BARS_PAST_END * BEATS_PER_BAR),
    };
    let tracks = kit::tracks();
    let lane_height = (lanes.height() / tracks.len() as f32)
        .min(MAX_LANE_HEIGHT)
        .floor();
    let lane = |i: usize| {
        Rect::from_min_size(
            pos2(lanes.left(), lanes.top() + i as f32 * lane_height),
            vec2(lanes.width(), lane_height),
        )
    };

    // The lanes, under everything else.
    let content = painter.with_clip_rect(lanes.intersect(painter.clip_rect()));
    content.rect_filled(lanes, 0.0, m.p.background);
    content.rect_filled(lane(SELECTED), 0.0, selected_lane(m));
    paint_loop(&content, m, &tl, lanes);
    let selection = Rect::from_min_max(
        pos2(tl.x(SELECTION.0), lanes.top()),
        pos2(tl.x(SELECTION.1), lane(SELECTION_TRACKS - 1).bottom()),
    );
    content.rect_filled(selection, 0.0, m.p.accent.gamma_multiply(0.14));
    paint_grid(&content, m, &tl, lanes, 1.0);
    for i in 0..tracks.len() {
        content.hline(
            lanes.x_range(),
            lane(i).bottom(),
            Stroke::new(1.0, m.p.border),
        );
    }
    for (i, track) in tracks.iter().enumerate() {
        let colour = if track.mute {
            m.soft_bg(track.colour, 0.3)
        } else {
            track.colour
        };
        paint_lane_notes(&content, &tl, lane(i), i, colour);
    }
    content.rect_stroke(
        selection.shrink(1.0),
        CHIP_RADIUS,
        Stroke::new(1.5, m.p.accent),
        StrokeKind::Inside,
    );
    paint_past_end(&content, m, &tl, lanes);
    paint_playhead(&content, m, &tl, lanes);

    // The lane headers.
    painter.rect_filled(
        Rect::from_min_max(pos2(body.left(), toolbar.bottom() + 1.0), headers.max),
        0.0,
        m.p.panel,
    );
    for (i, track) in tracks.iter().enumerate() {
        let r = Rect::from_min_max(
            pos2(headers.left(), lane(i).top()),
            pos2(headers.right(), lane(i).bottom()),
        );
        if i == SELECTED {
            painter.rect_filled(r.shrink2(vec2(4.0, 4.0)), CONTROL_RADIUS, m.p.raised);
        }
        let chip_height = (r.height() - 24.0).clamp(12.0, 28.0);
        let chip =
            Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(4.0, chip_height));
        let (chip_colour, name_colour) = if track.mute {
            (m.soft(track.colour, 0.4), m.p.muted)
        } else {
            (track.colour, m.p.text)
        };
        painter.rect_filled(chip, CHIP_RADIUS, chip_colour);
        painter.text(
            pos2(chip.right() + 10.0, r.center().y),
            Align2::LEFT_CENTER,
            track.name,
            FontId::proportional(theme::TEXT_SIZE),
            name_colour,
        );
        painter.hline(headers.x_range(), r.bottom(), Stroke::new(1.0, m.p.border));
    }
    painter.vline(
        headers.right(),
        toolbar.bottom()..=body.bottom(),
        Stroke::new(1.0, m.p.border),
    );

    paint_ruler(ui, &painter, m, &tl, ruler);
}

/// The toolbar: Insert bars and Delete bars, the selection with Duplicate, and zoom.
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
            kit::button(ui, m, "Insert bars", Look::Plain);
            kit::button(ui, m, "Delete bars", Look::Plain);
            kit::divider(ui, m);
            kit::caption(ui, m, "Selection");
            kit::numbers(ui, m, "9.1–13.1");
            kit::caption(ui, m, "on 3 tracks");
            ui.add_space(4.0);
            kit::button(ui, m, "Duplicate", Look::Plain);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                kit::icon_button(ui, m, ICON_ZOOM_IN, Look::Plain);
                kit::icon_button(ui, m, ICON_ZOOM_OUT, Look::Plain);
            });
        },
    );
}

/// The fill that marks the selected track's lane.
fn selected_lane(m: &Mock) -> Color32 {
    theme::mix(m.p.background, m.p.raised, 0.7)
}

/// Track `track`'s notes drawn small in `lane`, their pitch mapped into its height.
fn paint_lane_notes(painter: &Painter, tl: &Timeline, lane: Rect, track: usize, colour: Color32) {
    let notes = kit::notes(track);
    let (low, high) = notes
        .iter()
        .fold((u8::MAX, 0), |(lo, hi), n| (lo.min(n.key), hi.max(n.key)));
    let inner = lane.shrink2(vec2(0.0, 8.0));
    let span = f32::from(high - low).max(1.0);
    let height = (inner.height() / (span + 1.0)).clamp(2.0, 4.0);
    for note in &notes {
        let y =
            inner.bottom() - height - f32::from(note.key - low) / span * (inner.height() - height);
        let r = Rect::from_min_max(
            pos2(tl.x(note.start), y),
            pos2(
                (tl.x(note.start + note.len) - 1.0).max(tl.x(note.start) + 1.5),
                y + height,
            ),
        );
        painter.rect_filled(r, 1.0, colour);
    }
}

// ---------------------------------------------------------------------------------------
// The timeline, shared with the piano roll

/// Where beats fall along a timeline: `first` is the beat at `left`.
#[derive(Clone, Copy)]
pub(super) struct Timeline {
    pub left: f32,
    pub right: f32,
    pub first: f32,
    pub beat_width: f32,
}

impl Timeline {
    /// The x of `beat`.
    pub fn x(&self, beat: f32) -> f32 {
        self.left + (beat - self.first) * self.beat_width
    }

    /// The beat at the right edge.
    fn last(&self) -> f32 {
        self.first + (self.right - self.left) / self.beat_width
    }

    /// The first and one past the last bar the timeline shows, counted from 0.
    fn bars(&self) -> std::ops::Range<i32> {
        let first = (self.first / BEATS_PER_BAR).floor() as i32;
        let last = (self.last() / BEATS_PER_BAR).ceil() as i32;
        first..last
    }
}

/// The song's end, in beats.
fn song_end() -> f32 {
    SONG_BARS * BEATS_PER_BAR
}

/// A ruler at `rect` (design §2.8): bar numbers and beat ticks, the loop as a band, the
/// end marker (or, when it is off to the right, a chip saying where it is) and the
/// playhead's head.
pub(super) fn paint_ruler(ui: &Ui, painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, 0.0, m.p.panel);
    let end = song_end();

    // The loop: a faint column, and a band with an edge at each end.
    let (from, to) = (tl.x(LOOP.0), tl.x(LOOP.1));
    painter.rect_filled(
        Rect::from_x_y_ranges(from..=to, rect.y_range()),
        0.0,
        m.p.accent.gamma_multiply(0.06),
    );
    let band = Rect::from_x_y_ranges(from..=to, rect.bottom() - 10.0..=rect.bottom() - 3.0);
    painter.rect_filled(
        band,
        2.0,
        m.soft(m.p.accent, if m.dark { 0.45 } else { 0.3 }),
    );
    for x in [from, to] {
        painter.rect_filled(
            Rect::from_center_size(pos2(x, band.center().y), vec2(3.0, band.height() + 4.0)),
            1.0,
            m.p.accent,
        );
    }

    // Bars and beats.
    let bar_width = tl.beat_width * BEATS_PER_BAR;
    let step = if bar_width >= 26.0 { 1 } else { 2 };
    let tick = |beat: f32| {
        if beat > end {
            m.soft(m.p.border, 0.6)
        } else {
            m.p.border
        }
    };
    for bar in tl.bars() {
        let beat = bar as f32 * BEATS_PER_BAR;
        let x = tl.x(beat);
        painter.vline(
            x,
            rect.top() + 4.0..=rect.bottom(),
            Stroke::new(1.0, tick(beat)),
        );
        if tl.beat_width >= 6.0 {
            for b in 1..BEATS_PER_BAR as i32 {
                let bx = tl.x(beat + b as f32);
                painter.vline(
                    bx,
                    rect.bottom() - 4.0..=rect.bottom(),
                    Stroke::new(1.0, tick(beat + b as f32)),
                );
            }
        }
        let label = (bar + 1).to_string();
        let fits = x + 5.0 + kit::text_width(ui, &label, &theme::number_font()) <= rect.right();
        // The end marker's flag stands where the bar after the song is numbered.
        let at_end = beat == end && tl.x(end) <= rect.right();
        if bar % step == 0 && fits && !at_end {
            let colour = if beat >= end {
                m.soft(m.p.muted, 0.5)
            } else {
                m.p.muted
            };
            painter.text(
                pos2(x + 5.0, rect.top() + 10.0),
                Align2::LEFT_CENTER,
                label,
                theme::number_font(),
                colour,
            );
        }
    }

    // The end marker.
    let x_end = tl.x(end);
    if x_end <= rect.right() {
        painter.vline(
            x_end,
            rect.top() + 2.0..=rect.bottom(),
            Stroke::new(2.0, m.p.text),
        );
        painter.add(Shape::convex_polygon(
            vec![
                pos2(x_end, rect.top() + 2.0),
                pos2(x_end + 10.0, rect.top() + 7.0),
                pos2(x_end, rect.top() + 12.0),
            ],
            m.p.text,
            Stroke::NONE,
        ));
    } else {
        // Off to the right: a chip at the edge saying where it is.
        let number = format!("{}.1", SONG_BARS as i32 + 1);
        let small = FontId::proportional(SMALL_SIZE);
        let word = kit::text_width(ui, "End", &small);
        let width = 8.0
            + word
            + 6.0
            + kit::text_width(ui, &number, &theme::number_font())
            + INLINE_ICON_SIZE;
        let chip = Rect::from_min_max(
            pos2(rect.right() - 4.0 - width, rect.top() + 2.0),
            pos2(rect.right() - 4.0, rect.top() + 18.0),
        );
        painter.rect(
            chip,
            CHIP_RADIUS,
            m.p.raised,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(chip.left() + 8.0, chip.center().y),
            Align2::LEFT_CENTER,
            "End",
            small,
            m.p.muted,
        );
        painter.text(
            pos2(chip.left() + 8.0 + word + 6.0, chip.center().y),
            Align2::LEFT_CENTER,
            number,
            theme::number_font(),
            m.p.text,
        );
        kit::icon_at(
            &painter,
            pos2(chip.right() - INLINE_ICON_SIZE / 2.0 - 1.0, chip.center().y),
            ICON_CHEVRON_RIGHT,
            INLINE_ICON_SIZE,
            m.p.muted,
        );
    }

    // The playhead's head.
    let x = tl.x(PLAYHEAD);
    if (rect.left()..=rect.right()).contains(&x) {
        let (top, bottom) = (rect.bottom() - 13.0, rect.bottom());
        painter.add(Shape::convex_polygon(
            vec![
                pos2(x - 5.0, top),
                pos2(x + 5.0, top),
                pos2(x + 5.0, bottom - 6.0),
                pos2(x, bottom - 1.0),
                pos2(x - 5.0, bottom - 6.0),
            ],
            m.p.accent,
            Stroke::NONE,
        ));
    }
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, m.p.border));
}

/// Grid lines across `rect`: bars, beats and, when there is room, `step`-beat lines.
pub(super) fn paint_grid(painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect, step: f32) {
    let bg = m.p.background;
    let fine = theme::mix(bg, m.p.border, 0.35);
    let beat_line = theme::mix(bg, m.p.border, 0.6);
    let bar_line = m.p.border;
    let lines_per_beat = (1.0 / step).round() as i32;
    let draw_fine = step < 1.0 && tl.beat_width * step >= 6.0;
    let draw_beats = tl.beat_width >= 16.0;
    for bar in tl.bars() {
        let bar_beat = bar as f32 * BEATS_PER_BAR;
        for beat in 0..BEATS_PER_BAR as i32 {
            for sub in 0..lines_per_beat {
                let at = bar_beat + beat as f32 + sub as f32 * step;
                let colour = match (beat, sub) {
                    (0, 0) => bar_line,
                    (_, 0) if draw_beats => beat_line,
                    (_, s) if s > 0 && draw_fine => fine,
                    _ => continue,
                };
                painter.vline(tl.x(at), rect.y_range(), Stroke::new(1.0, colour));
            }
        }
    }
}

/// The loop, faintly through `rect`, with its edges.
pub(super) fn paint_loop(painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect) {
    let (from, to) = (tl.x(LOOP.0), tl.x(LOOP.1));
    painter.rect_filled(
        Rect::from_x_y_ranges(from..=to, rect.y_range()),
        0.0,
        m.p.accent.gamma_multiply(0.05),
    );
    for x in [from, to] {
        painter.vline(
            x,
            rect.y_range(),
            Stroke::new(1.0, m.p.accent.gamma_multiply(0.45)),
        );
    }
}

/// The stretch after the end marker, dimmed, and the marker's line through `rect`.
pub(super) fn paint_past_end(painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect) {
    let x = tl.x(song_end());
    if x > rect.right() {
        return;
    }
    let past = Rect::from_min_max(pos2(x, rect.top()), rect.max);
    painter.rect_filled(past, 0.0, m.p.panel.gamma_multiply(0.55));
    // Hatching, so the stretch reads as outside the song in both themes.
    let hatch = Stroke::new(1.0, m.p.border.gamma_multiply(0.6));
    let spacing = 10.0;
    let mut start = past.left() - past.height();
    while start < past.right() {
        let a = pos2(start, past.bottom());
        let b = pos2(start + past.height(), past.top());
        painter
            .with_clip_rect(past.intersect(painter.clip_rect()))
            .line_segment([a, b], hatch);
        start += spacing;
    }
    painter.vline(x, rect.y_range(), Stroke::new(2.0, m.soft(m.p.text, 0.7)));
}

/// The playhead's line through `rect`, in the accent.
pub(super) fn paint_playhead(painter: &Painter, m: &Mock, tl: &Timeline, rect: Rect) {
    painter.vline(tl.x(PLAYHEAD), rect.y_range(), Stroke::new(1.5, m.p.accent));
}

/// Small text in the muted colour, left-centred at `pos`.
pub(super) fn small_label(painter: &Painter, m: &Mock, pos: eframe::egui::Pos2, text: &str) {
    painter.text(
        pos,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
}
