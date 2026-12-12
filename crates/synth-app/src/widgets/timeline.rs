//! The time axis the piano roll and Arrange share, the grid columns, loop, song end and
//! playhead they draw across their content, and the ruler above them (MVP design §2.8).
//!
//! - Click the ruler: seek. Drag along it: draw a new loop; drag a loop edge, or the
//!   loop's middle, to resize or move it; drag the end flag to change the song's length,
//!   by whole bars and not before the last note's bar. Right-click it: set the loop's
//!   start or end there.
//! - The time scrolls a little past the song's end, and no further.

use std::ops::RangeInclusive;

use eframe::egui::{
    Align2, CursorIcon, FontId, Id, Painter, PointerButton, Pos2, Rect, Response, Shape, Stroke,
    Ui, Visuals, pos2,
};
use synth_core::meter::Meter;
use synth_core::song::{Project, TimeSignature};

use crate::actions::{self, Action};
use crate::theme;
use crate::transport::Snap;

/// The ruler's height, in points.
pub const RULER_HEIGHT: f32 = 24.0;
/// Horizontal zoom range, in points per tick.
pub const ZOOM_RANGE: RangeInclusive<f32> = 0.005..=1.0;
/// How close to an edge (a loop's, the end flag, a note's right edge), in points, the
/// pointer grabs it.
pub const EDGE_GRAB: f32 = 5.0;
/// How far right of the song's end its flag is drawn, in points.
const FLAG_WIDTH: f32 = 8.0;
/// How to use the ruler, for the status bar while the pointer is over it.
pub const RULER_HINT: &str = "Click to move the playhead · drag to draw the loop, or drag its \
                              edges or middle · drag the end flag to change the length · \
                              right-click for loop start or end";
/// Bars the time scrolls past the song's end.
const PAST_END_BARS: u32 = 2;
/// The loop's strip along the ruler's bottom edge, in points.
const LOOP_STRIP: f32 = 6.0;
/// Grid lines closer together than this, in points, are left out.
const MIN_LINE_GAP: f32 = 5.0;
/// Bar numbers closer together than this, in points, are thinned out.
const MIN_LABEL_GAP: f32 = 32.0;

/// Maps between ticks and x on screen.
#[derive(Clone, Copy, Debug)]
pub struct TimeAxis {
    /// The x of tick `left`: the content's left edge.
    pub origin: f32,
    /// The tick at the content's left edge.
    pub left: f64,
    /// Points per tick.
    pub zoom: f32,
}

impl TimeAxis {
    pub fn new(origin: f32, left: f64, zoom: f32) -> Self {
        Self { origin, left, zoom }
    }

    pub fn x(&self, tick: f64) -> f32 {
        self.origin + ((tick - self.left) * f64::from(self.zoom)) as f32
    }

    pub fn tick(&self, x: f32) -> f64 {
        self.left + f64::from(x - self.origin) / f64::from(self.zoom)
    }
}

/// `tick` rounded down to a multiple of `snap`.
pub fn snap_down(tick: f64, snap: u32) -> u32 {
    let snap = f64::from(snap);
    ((tick.max(0.0) / snap).floor() * snap) as u32
}

/// `tick` rounded to the nearest multiple of `snap`.
pub fn snap_nearest(tick: f64, snap: u32) -> u32 {
    let snap = f64::from(snap);
    ((tick.max(0.0) / snap).round() * snap) as u32
}

/// Zooms time by `factor` within [`ZOOM_RANGE`], keeping the tick `offset` points right
/// of the left edge where it is.
pub fn zoom_around(left: &mut f64, zoom: &mut f32, factor: f32, offset: f32) {
    let offset = f64::from(offset.max(0.0));
    let anchor = *left + offset / f64::from(*zoom);
    *zoom = (*zoom * factor).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
    *left = anchor - offset / f64::from(*zoom);
}

/// Where a view `span` ticks wide puts its left edge: with `follow`, a page on (or back)
/// when the playhead has left it; never before the song's start, and never so far on that
/// more than [`PAST_END_BARS`] bars past the song's end would show.
pub fn place_left(
    left: f64,
    span: f64,
    project: &Project,
    playhead: Option<f64>,
    follow: bool,
) -> f64 {
    let mut left = left.max(0.0);
    if follow
        && let Some(tick) = playhead
        && (tick < left || tick >= left + span)
    {
        left = (tick - span / 20.0).max(0.0);
    }
    let bar = project.meter().at(project.length()).signature.bar();
    let past_end = f64::from(project.length().saturating_add(PAST_END_BARS * bar));
    left.min((past_end - span).max(0.0))
}

/// The finest grid step, in ticks, whose lines stay [`MIN_LINE_GAP`] apart: the snap, the
/// snap doubled while it still divides the beat (so a 1/16T snap falls back to 1/8T lines),
/// a beat, a bar, or a power of two bars. Without a snap, the grid starts at beats.
pub fn line_step(snap: u32, sig: TimeSignature, zoom: f32) -> u32 {
    let wide_enough = |step: u32| step as f32 * zoom >= MIN_LINE_GAP;
    let (beat, bar) = (sig.beat(), sig.bar());
    let within_beat =
        std::iter::successors((snap > 1).then_some(snap), |&step| step.checked_mul(2))
            .take_while(|&step| step < beat && beat.is_multiple_of(step));
    within_beat
        .chain([beat, bar])
        .find(|&step| step >= snap && wide_enough(step))
        .unwrap_or_else(|| {
            let mut step = bar;
            while !wide_enough(step) {
                step *= 2;
            }
            step
        })
}

/// Lines down `rect` on `snap`'s grid, as far apart as [`line_step`] lets them in each time
/// signature, counted from where it starts: bars strongest, then beats, then the rest.
pub fn paint_columns(
    painter: &Painter,
    rect: Rect,
    axis: &TimeAxis,
    snap: Snap,
    meter: &Meter,
    visuals: &Visuals,
) {
    let line = visuals.weak_text_color();
    let right = axis.tick(rect.right());
    let mut changes = meter.changes().peekable();
    while let Some(change) = changes.next() {
        let end = changes
            .peek()
            .map_or(f64::INFINITY, |next| f64::from(next.tick));
        if end <= axis.left {
            continue;
        }
        let sig = change.signature;
        let step = line_step(snap.step(sig), sig, axis.zoom);
        let from = f64::from(change.tick);
        let mut into = snap_down(axis.left - from, step);
        loop {
            let tick = from + f64::from(into);
            if tick >= end || tick > right {
                break;
            }
            let alpha = if into.is_multiple_of(sig.bar()) {
                0.5
            } else if into.is_multiple_of(sig.beat()) {
                0.25
            } else {
                0.1
            };
            painter.vline(
                axis.x(tick),
                rect.y_range(),
                Stroke::new(1.0, line.gamma_multiply(alpha)),
            );
            let Some(next) = into.checked_add(step) else {
                break;
            };
            into = next;
        }
    }
}

/// The loop, faintly down `rect`.
pub fn paint_loop(
    painter: &Painter,
    rect: Rect,
    axis: &TimeAxis,
    loop_range: Option<(u32, u32)>,
    visuals: &Visuals,
) {
    if let Some((start, end)) = loop_range {
        let band = Rect::from_x_y_ranges(
            axis.x(f64::from(start))..=axis.x(f64::from(end)),
            rect.y_range(),
        );
        painter.rect_filled(band, 0.0, visuals.selection.bg_fill.gamma_multiply(0.12));
    }
}

/// The playhead's line down `rect`, if there is one.
pub fn paint_playhead(
    painter: &Painter,
    rect: Rect,
    axis: &TimeAxis,
    playhead: Option<f64>,
    visuals: &Visuals,
) {
    if let Some(tick) = playhead {
        painter.vline(
            axis.x(tick),
            rect.y_range(),
            Stroke::new(1.5, visuals.warn_fg_color),
        );
    }
}

/// The stretch of `rect` past the song's end at `x`, hatched, after a line at the end.
pub fn paint_past_end(painter: &Painter, rect: Rect, x: f32, visuals: &Visuals) {
    if x >= rect.right() {
        return;
    }
    let past = Rect::from_min_max(pos2(x.max(rect.left()), rect.top()), rect.max);
    let hatching = painter.with_clip_rect(past.intersect(painter.clip_rect()));
    let hatch = Stroke::new(1.0, visuals.weak_text_color().gamma_multiply(0.3));
    let mut from = past.left() - past.height();
    while from < past.right() {
        let rising = [
            pos2(from, past.bottom()),
            pos2(from + past.height(), past.top()),
        ];
        hatching.line_segment(rising, hatch);
        from += 10.0;
    }
    painter.vline(x, rect.y_range(), Stroke::new(1.0, visuals.text_color()));
}

/// What the ruler asked for this frame.
#[derive(Debug, Default)]
pub struct RulerOutput {
    /// The project's loop range changed.
    pub loop_changed: bool,
    /// The song's length changed.
    pub length_changed: bool,
    /// The ruler's menu asked to set the loop's start here, or its end, in ticks.
    pub set_loop_start: Option<u32>,
    pub set_loop_end: Option<u32>,
    /// The ruler was clicked: move the playhead to this tick.
    pub seek: Option<u32>,
}

/// What a press on the ruler took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RulerGrab {
    /// The end flag: the song's length.
    End,
    LoopStart,
    LoopEnd,
    /// The loop, held this many ticks after its start.
    MoveLoop(f64),
    /// The ruler itself, for a new loop from this tick.
    NewLoop(u32),
}

/// What a press at `pos` on the ruler `rect` takes hold of. The end flag sits in the
/// ruler's top half, the loop's strip along its bottom, so where they meet, the half
/// that was pressed decides.
fn ruler_grab(pos: Pos2, rect: Rect, axis: &TimeAxis, project: &Project, snap: Snap) -> RulerGrab {
    let near = |tick: u32| (axis.x(f64::from(tick)) - pos.x).abs() <= EDGE_GRAB;
    let at_end = near(project.length());
    // The flag reaches right of the end as far as it is drawn.
    let end = axis.x(f64::from(project.length()));
    let on_flag = (end - EDGE_GRAB..=end + FLAG_WIDTH).contains(&pos.x);
    if on_flag && pos.y < rect.center().y {
        return RulerGrab::End;
    }
    if let Some((start, end)) = project.loop_range() {
        if near(start) {
            return RulerGrab::LoopStart;
        }
        if near(end) {
            return RulerGrab::LoopEnd;
        }
        let tick = axis.tick(pos.x);
        if (f64::from(start)..f64::from(end)).contains(&tick) {
            return RulerGrab::MoveLoop(tick - f64::from(start));
        }
    }
    if at_end {
        return RulerGrab::End;
    }
    RulerGrab::NewLoop(snap.nearest(project.meter(), axis.tick(pos.x)))
}

/// Clicks and drags on the ruler `response`: a click seeks; a drag draws, resizes or
/// moves the loop, or moves the end flag; the menu sets the loop's start or end where it
/// was opened. `id` keeps the drag and the menu's tick between frames.
pub fn ruler_input(
    ui: &Ui,
    response: &Response,
    axis: &TimeAxis,
    snap: Snap,
    project: &mut Project,
    id: Id,
) -> RulerOutput {
    let mut out = RulerOutput::default();
    let grab_id = id.with("ruler grab");
    // The left button drags; the right one opens the menu.
    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let grab = ruler_grab(origin, response.rect, axis, project, snap);
        ui.data_mut(|d| d.insert_temp(grab_id, grab));
    }
    let grabbed = ui.data(|d| d.get_temp::<RulerGrab>(grab_id));
    if response.dragged_by(PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(grab) = grabbed
    {
        drag_ruler(grab, axis.tick(pos.x), snap, project, &mut out);
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<RulerGrab>(grab_id));
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        out.seek = Some(snap.down(project.meter(), axis.tick(pos.x)));
    }

    let menu_id = id.with("ruler menu");
    if response.secondary_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let tick = snap.nearest(project.meter(), axis.tick(pos.x));
        ui.data_mut(|d| d.insert_temp(menu_id, tick));
    }
    response.context_menu(|ui| {
        let tick = ui.data(|d| d.get_temp::<u32>(menu_id)).unwrap_or(0);
        if actions::menu_item(ui, Action::LoopStart, Ok(())) {
            out.set_loop_start = Some(tick);
        }
        if actions::menu_item(ui, Action::LoopEnd, Ok(())) {
            out.set_loop_end = Some(tick);
        }
    });

    let pointing = grabbed.or_else(|| {
        let pos = response.hover_pos()?;
        Some(ruler_grab(pos, response.rect, axis, project, snap))
    });
    match pointing {
        Some(RulerGrab::End | RulerGrab::LoopStart | RulerGrab::LoopEnd) => {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        Some(RulerGrab::MoveLoop(_)) if grabbed.is_some() => {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        Some(RulerGrab::MoveLoop(_)) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
        Some(RulerGrab::NewLoop(_)) | None => {}
    }
    out
}

/// Applies a drag on the ruler to the pointer at `tick`: the end flag snaps to whole
/// bars and stays after the last note; the loop snaps to `snap` and keeps its start
/// before its end.
fn drag_ruler(
    grab: RulerGrab,
    tick: f64,
    snap: Snap,
    project: &mut Project,
    out: &mut RulerOutput,
) {
    let meter = project.meter();
    let here = snap.nearest(meter, tick);
    let range = match (grab, project.loop_range()) {
        (RulerGrab::End, _) => {
            let length = Snap::Bar.nearest(meter, tick).max(project.min_length());
            if length != project.length() {
                out.length_changed |= project.set_length(length);
            }
            return;
        }
        (RulerGrab::NewLoop(anchor), _) => (anchor.min(here), anchor.max(here)),
        (RulerGrab::LoopStart, Some((_, end))) => (here, end),
        (RulerGrab::LoopEnd, Some((start, _))) => (start, here),
        (RulerGrab::MoveLoop(offset), Some((start, end))) => {
            let start_now = snap.nearest(meter, tick - offset);
            (start_now, start_now.saturating_add(end - start))
        }
        // The loop went away during the drag (undone, or switched off).
        (RulerGrab::LoopStart | RulerGrab::LoopEnd | RulerGrab::MoveLoop(_), None) => return,
    };
    if range.0 < range.1 && project.loop_range() != Some(range) {
        out.loop_changed |= project.set_loop_range(Some(range));
    }
}

/// The ruler at `rect`: bar numbers, the loop as a band with a strip to grab, the stretch
/// past the song's end with its flag, and the playhead.
#[expect(clippy::too_many_arguments)]
pub fn paint_ruler(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    axis: &TimeAxis,
    meter: &Meter,
    loop_range: Option<(u32, u32)>,
    length: u32,
    playhead: Option<f64>,
) {
    let visuals = ui.visuals();
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, visuals.faint_bg_color);
    let end = axis.x(f64::from(length));
    paint_past_end(&painter, rect, end, visuals);
    if let Some((start, stop)) = loop_range {
        let accent = theme::palette(visuals).accent;
        let (from, to) = (axis.x(f64::from(start)), axis.x(f64::from(stop)));
        let column = Rect::from_x_y_ranges(from..=to, rect.y_range());
        painter.rect_filled(column, 0.0, accent.gamma_multiply(0.15));
        let strip = Rect::from_x_y_ranges(from..=to, rect.bottom() - LOOP_STRIP..=rect.bottom());
        painter.rect_filled(strip, 0.0, accent);
        // An edge at each end, to grab.
        for x in [from, to] {
            painter.vline(x, rect.y_range(), Stroke::new(2.0, accent));
        }
    }
    for (tick, number) in numbered_bars(meter, axis, axis.tick(rect.right())) {
        let x = axis.x(f64::from(tick));
        painter.vline(
            x,
            rect.y_range(),
            Stroke::new(1.0, visuals.weak_text_color()),
        );
        painter.text(
            pos2(x + 3.0, rect.center().y),
            Align2::LEFT_CENTER,
            number.to_string(),
            FontId::proportional(11.0),
            visuals.text_color(),
        );
    }
    // The end flag.
    let flag = vec![
        pos2(end, rect.top() + 2.0),
        pos2(end + FLAG_WIDTH, rect.top() + 6.0),
        pos2(end, rect.top() + 10.0),
    ];
    painter.add(Shape::convex_polygon(
        flag,
        visuals.text_color(),
        Stroke::NONE,
    ));
    paint_playhead(&painter, rect, axis, playhead, visuals);
}

/// The bars the ruler numbers from `axis`'s left edge to tick `right`: each bar line's
/// tick and the bar's number, from 1. In each time signature, every power-of-two bars
/// that leaves room for the numbers, counted from bar 1.
pub fn numbered_bars(meter: &Meter, axis: &TimeAxis, right: f64) -> Vec<(u32, u64)> {
    let mut numbered = Vec::new();
    let mut changes = meter.changes().peekable();
    while let Some(change) = changes.next() {
        let end = changes
            .peek()
            .map_or(f64::INFINITY, |next| f64::from(next.tick));
        if end <= axis.left {
            continue;
        }
        let bar = change.signature.bar();
        let mut every = 1;
        while (every * bar) as f32 * axis.zoom < MIN_LABEL_GAP {
            every *= 2;
        }
        let first = meter.bar(axis.left.max(f64::from(change.tick)) as u32);
        let mut at = first / every * every;
        if at < change.bar {
            at = change.bar.div_ceil(every) * every;
        }
        while let Some(tick) = meter.bar_tick(at)
            && f64::from(tick) < end
            && f64::from(tick) <= right
        {
            numbered.push((tick, u64::from(at) + 1));
            let Some(next) = at.checked_add(every) else {
                break;
            };
            at = next;
        }
    }
    numbered
}
