//! An editor for one curve: points joined by linear, hold or bezier segments. It edits
//! wave keyframes and, with sustain markers, envelopes, in a content area as the Sound
//! view's mockup draws them.
//!
//! - Double-click: add a point (past the end of a free-length curve: extend it).
//! - Drag a point or a bezier handle: move it (Shift snaps to the grid).
//! - Right-click a point: delete it; on an envelope, also set its sustain point or loop.
//!   Right-click a segment: choose Linear, Bezier or Hold.
//! - Hovering or dragging shows a live readout of the point or position (MVP design §2.3).
//! - Zoomed editors (MVP design §2.9): Ctrl+wheel zooms along x around the pointer; while
//!   zoomed in, the wheel and Shift+wheel scroll along; [`zoom_controls`] zoom in and out
//!   and Fit shows the whole curve again.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, AsIdSalt, Color32, Context, CursorIcon, FontId, Id, IdSalt, Margin, Painter,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Tooltip, Ui, UiBuilder, Vec2, WidgetInfo,
    emath, pos2, vec2,
};
use egui_material_icons::icons::ICON_REPEAT;
use synth_core::curve::{Curve, Domain, HandleSide, InterpKind, Point};
use synth_core::envelope::{Envelope, Sustain};

use crate::actions::{self, Action, Availability, WaveShape};
use crate::theme::{self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, SMALL_SIZE};
use crate::widgets::{POINTER_ONLY, canvas};

/// Pointer distance, in points, within which a point or handle can be grabbed.
const GRAB_RADIUS: f32 = 9.0;
const POINT_RADIUS: f32 = 3.0;
/// The vertices of a dense curve, such as an analysed cycle, show as small dots.
const DOT_RADIUS: f32 = 1.6;
/// Neighbouring points closer than this on screen, on average, make a curve dense.
const DENSE_SPACING: f32 = 8.0;
const HANDLE_RADIUS: f32 = 3.5;
const HOT_HANDLE_RADIUS: f32 = 6.5;
/// How far past the plot's sides points and lines still show, so points at its edges
/// show whole while the rest of a zoomed curve is hidden.
const OVERHANG: f32 = 6.0;
/// Straight pieces per bezier segment when drawing.
const BEZIER_STEPS: usize = 48;
/// Shift snaps y to multiples of this fraction of the y range, unless set otherwise.
const SNAP_Y_FRACTION: f32 = 0.025;
/// Visible lengths for a free-length curve, in its x units (seconds for envelopes).
const VIEW_LENGTHS: [f32; 9] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0];
/// The furthest a curve editor zooms in: 64 times wider than at Fit.
pub const MAX_ZOOM: f32 = 64.0;
/// How much a zoom button zooms.
const ZOOM_STEP: f32 = 2.0;
/// How to use the editor, for the status bar while the pointer is over it.
const HINT: &str =
    "Double-click to add a point · drag a point to move it · right-click for more · Shift snaps";
const ZOOM_HINT: &str = "Double-click to add a point · drag a point to move it · right-click \
                         for more · Shift snaps · Ctrl+wheel zooms · the wheel scrolls · Fit \
                         shows all";

/// The curve a wave shape stands for.
pub fn shape_curve(shape: WaveShape) -> Curve {
    match shape {
        WaveShape::Sine => Curve::sine(),
        WaveShape::Triangle => Curve::triangle(),
        WaveShape::Saw => Curve::saw(),
        WaveShape::Square => Curve::square(),
    }
}

/// The labels along the bottom of the area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XLabels {
    None,
    /// A wave's 0, 0.25, 0.5, 0.75 and 1, with a vertical grid line at each (finer
    /// while zoomed in).
    Quarters,
    /// The start, middle and end of the view, with the unit, such as "0 · 0.6 s · 1.2 s".
    Ends,
}

/// A horizontal grid line, labelled at the area's left, such as a morph keyframe's number.
#[derive(Clone, Debug, PartialEq)]
pub struct YLine {
    pub y: f32,
    pub label: String,
    /// Drawn in a tint of the accent, its label in the text colour, as the selected
    /// keyframe's.
    pub highlight: bool,
}

/// A zoomed view along x, kept in egui's temporary data under the id an editor's `zoom`
/// builder gives, where [`zoom_controls`] finds it with the editor's limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zoom {
    /// How much wider than at Fit: 1 is Fit.
    factor: f32,
    /// Where the view starts, as a fraction of the whole width.
    start: f32,
    /// The factor's limits.
    min: f32,
    max: f32,
    /// The view's width at Fit, as a fraction of the whole width.
    fit: f32,
}

impl Zoom {
    /// A curve editor's: Fit shows the whole curve, and zoom goes in to [`MAX_ZOOM`].
    const CURVE: Zoom = Zoom::new(1.0, MAX_ZOOM, 1.0);

    /// Fit, with the factor from `min` to `max`, and the view at Fit `fit` of the whole
    /// width.
    pub(crate) const fn new(min: f32, max: f32, fit: f32) -> Self {
        Self {
            factor: 1.0,
            start: 0.0,
            min,
            max,
            fit,
        }
    }

    /// The zoom kept under `id`, or else Fit, with the limits of `limits`.
    pub(crate) fn load(ctx: &Context, id: Id, limits: Zoom) -> Self {
        let kept: Option<Zoom> = ctx.data(|d| d.get_temp(id));
        let mut zoom = Zoom {
            factor: kept.map_or(1.0, |z| z.factor),
            start: kept.map_or(0.0, |z| z.start),
            ..limits
        };
        zoom.clamp();
        zoom
    }

    pub(crate) fn store(self, ctx: &Context, id: Id) {
        ctx.data_mut(|d| d.insert_temp(id, self));
    }

    /// The part of the whole width in view, from and to, as fractions of it.
    pub(crate) fn window(&self) -> (f32, f32) {
        (self.start, self.start + self.width())
    }

    fn width(&self) -> f32 {
        (self.fit / self.factor).min(1.0)
    }

    fn is_fit(&self) -> bool {
        self.factor == 1.0 && self.start == 0.0
    }

    /// Zooms by `by`, keeping the place at `at` (0 the view's left, 1 its right) where it is.
    fn zoom_by(&mut self, by: f32, at: f32) {
        let pinned = self.start + at * self.width();
        self.factor = (self.factor * by).clamp(self.min, self.max);
        self.start = pinned - at * self.width();
        self.clamp();
    }

    fn clamp(&mut self) {
        self.factor = self.factor.clamp(self.min, self.max);
        self.start = self.start.clamp(0.0, (1.0 - self.width()).max(0.0));
    }

    /// Ctrl+wheel over `area` zooms around the pointer. While there is more than the view
    /// shows, the wheel and Shift+wheel scroll along and are taken, so the page stays put;
    /// otherwise the page gets them. `plot` is where the view is drawn.
    pub(crate) fn wheel(&mut self, ui: &Ui, area: Rect, plot: Rect) {
        if !ui.rect_contains_pointer(area) {
            return;
        }
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if zoom != 1.0 {
            let at = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
            self.zoom_by(zoom, at);
        }
        if scroll != Vec2::ZERO && self.width() < 1.0 {
            self.start -= (scroll.x + scroll.y) * self.width() / plot.width();
            self.clamp();
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
}

/// The zoom as the readout shows it, such as "100 %" or "12.5 %".
fn percent(factor: f32) -> String {
    let percent = factor * 100.0;
    if percent < 20.0 {
        format!("{percent:.1} %")
    } else {
        format!("{percent:.0} %")
    }
}

/// The width of [`zoom_controls`].
pub fn zoom_controls_width(ui: &Ui) -> f32 {
    canvas::button_width(ui, Action::CurveFit) + 8.0 + 28.0 + 4.0 + 60.0 + 4.0 + 28.0
}

/// The zoom controls of the editor zoomed under `id`, as in the Sound view's wave bar:
/// zoom out, the zoom in per cent, zoom in, and Fit, right-aligned to end at
/// `right_top`, 28 px high, [`zoom_controls_width`] wide. The buttons zoom around the
/// view's middle and stop at the editor's limits. Returns where the controls are.
pub fn zoom_controls(ui: &mut Ui, right_top: Pos2, id: Id) -> Rect {
    let mut zoom: Zoom = ui.data(|d| d.get_temp(id)).unwrap_or(Zoom::CURVE);
    let size = vec2(28.0, 28.0);
    let fit_left = right_top.x - canvas::button_width(ui, Action::CurveFit);
    let zoom_in = Rect::from_min_size(pos2(fit_left - 8.0 - size.x, right_top.y), size);
    let field = Rect::from_min_size(
        pos2(zoom_in.left() - 4.0 - 60.0, right_top.y + 2.0),
        vec2(60.0, CONTROL_HEIGHT),
    );
    let zoom_out = Rect::from_min_size(pos2(field.left() - 4.0 - size.x, right_top.y), size);

    let before = zoom;
    let can_zoom_out = if zoom.factor > zoom.min {
        Ok(())
    } else {
        Err("Zoomed out as far as it goes")
    };
    if icon_button(
        ui,
        zoom_out,
        id.with("zoom out"),
        Action::CurveZoomOut,
        can_zoom_out,
    ) {
        zoom.zoom_by(1.0 / ZOOM_STEP, 0.5);
    }
    readout(ui, field, id.with("readout"), &percent(zoom.factor));
    let can_zoom_in = if zoom.factor < zoom.max {
        Ok(())
    } else {
        Err("Zoomed in as far as it goes")
    };
    if icon_button(
        ui,
        zoom_in,
        id.with("zoom in"),
        Action::CurveZoomIn,
        can_zoom_in,
    ) {
        zoom.zoom_by(ZOOM_STEP, 0.5);
    }
    let can_fit = if zoom.is_fit() {
        Err("Already at Fit")
    } else {
        Ok(())
    };
    if canvas::action_button(ui, pos2(fit_left, right_top.y), Action::CurveFit, can_fit) {
        zoom.factor = 1.0;
        zoom.start = 0.0;
    }
    if zoom != before {
        zoom.store(ui.ctx(), id);
        ui.ctx().request_repaint();
    }
    Rect::from_min_max(zoom_out.min, pos2(right_top.x, right_top.y + size.y))
}

/// A square raised button at `rect` showing `action`'s icon, disabled while it can't
/// run; the registry gives its tooltip and name. True when clicked.
fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    action: Action,
    availability: Availability,
) -> bool {
    let enabled = availability.is_ok();
    // A child that can be disabled, so a disabled button says why on hover.
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    if !enabled {
        child.disable();
    }
    let response = child.interact(rect, id, Sense::click());
    let label = action.label();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let p = theme::palette(ui.visuals());
    let fill = if enabled && response.hovered() {
        theme::mix(p.raised, p.text, 0.08)
    } else {
        p.raised
    };
    let colour = if enabled {
        p.text
    } else {
        theme::mix(p.raised, p.muted, 0.5)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    if let Some(icon) = action.info().icon {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon.codepoint,
            FontId::new(INLINE_ICON_SIZE, icon.font_family()),
            colour,
        );
    }
    actions::tooltip(response, action, availability).clicked()
}

/// The zoom readout: an inset field holding `text`, in the number font.
fn readout(ui: &mut Ui, rect: Rect, id: Id, text: &str) {
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let help = "How far the view is zoomed in; 100 % is Fit.";
    actions::describe(response, "Zoom", help, Ok(()));
    let p = theme::palette(ui.visuals());
    let painter = ui.painter();
    painter.rect(
        rect,
        CONTROL_RADIUS,
        p.background,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        theme::number_font(),
        p.text,
    );
}

/// The part of a curve under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Point(usize),
    Handle(usize, HandleSide),
    Segment(usize),
}

/// What the editor changes: a bare curve, or an envelope, whose edits keep its sustain on
/// the right points.
enum Edited<'a> {
    Curve(&'a mut Curve),
    Envelope(&'a mut Envelope),
}

impl Edited<'_> {
    fn curve(&self) -> &Curve {
        match self {
            Edited::Curve(curve) => curve,
            Edited::Envelope(envelope) => envelope.curve(),
        }
    }

    fn sustain(&self) -> Option<Sustain> {
        match self {
            Edited::Curve(_) => None,
            Edited::Envelope(envelope) => envelope.sustain(),
        }
    }

    fn insert_point(&mut self, domain: &Domain, x: f32, y: f32) -> Option<usize> {
        match self {
            Edited::Curve(curve) => curve.insert_point(domain, x, y),
            Edited::Envelope(envelope) => envelope.insert_point(domain, x, y),
        }
    }

    fn remove_point(&mut self, i: usize) -> bool {
        match self {
            Edited::Curve(curve) => curve.remove_point(i),
            Edited::Envelope(envelope) => envelope.remove_point(i),
        }
    }

    fn move_point(&mut self, domain: &Domain, i: usize, x: f32, y: f32) {
        match self {
            Edited::Curve(curve) => curve.move_point(domain, i, x, y),
            Edited::Envelope(envelope) => envelope.move_point(domain, i, x, y),
        }
    }

    fn set_interp_kind(&mut self, seg: usize, kind: InterpKind) {
        match self {
            Edited::Curve(curve) => curve.set_interp_kind(seg, kind),
            Edited::Envelope(envelope) => envelope.set_interp_kind(seg, kind),
        }
    }

    fn move_handle(&mut self, domain: &Domain, seg: usize, side: HandleSide, x: f32, y: f32) {
        match self {
            Edited::Curve(curve) => curve.move_handle(domain, seg, side, x, y),
            Edited::Envelope(envelope) => envelope.move_handle(domain, seg, side, x, y),
        }
    }
}

/// How the editor looks, as its builders set it.
struct Look {
    /// The curve's colour; the accent if not given.
    colour: Option<Color32>,
    fill: bool,
    corner_label: Option<String>,
    corner_hint: Option<&'static str>,
    /// The labels along the bottom; a wave's quarters unless given.
    x_labels: Option<XLabels>,
    y_lines: Vec<YLine>,
    zero_line: bool,
    zero_label: Option<String>,
    /// A wave's grid: lines at the y range's ends and a solid zero line.
    wave: bool,
    /// Appended to x labels.
    unit: &'static str,
}

impl Look {
    fn x_labels(&self) -> XLabels {
        self.x_labels.unwrap_or(if self.wave {
            XLabels::Quarters
        } else {
            XLabels::None
        })
    }

    /// The plot's inset when none is given: room for the corner texts at the top, the x
    /// labels at the bottom and the y lines' labels at the left.
    fn default_inset(&self, corner: bool) -> Margin {
        Margin {
            left: if self.y_lines.is_empty() { 12 } else { 22 },
            right: 12,
            top: if corner || self.corner_hint.is_some() {
                28
            } else {
                12
            },
            bottom: if self.x_labels() == XLabels::None {
                12
            } else {
                24
            },
        }
    }
}

/// What a drag holds still while it lasts: the view's end, and the fitted y range's half.
#[derive(Clone, Copy, Debug)]
struct Held {
    end: f32,
    half_y: Option<f32>,
}

pub struct CurveEditor<'a> {
    id_salt: IdSalt,
    edited: Edited<'a>,
    domain: Domain,
    label: String,
    /// Shift snaps to multiples of these.
    snap: (f32, f32),
    height: f32,
    zoom: Option<Id>,
    inset: Option<Margin>,
    fit_y: Option<(&'static [f32], &'static str)>,
    look: Look,
}

impl<'a> CurveEditor<'a> {
    pub fn new(id_salt: impl AsIdSalt, curve: &'a mut Curve, domain: Domain) -> Self {
        Self::with(id_salt, Edited::Curve(curve), domain)
    }

    /// An editor for an envelope: x is time in seconds, a free-length envelope is shown
    /// with room to extend it, and its points' menus set the sustain point or loop.
    pub fn envelope(id_salt: impl AsIdSalt, envelope: &'a mut Envelope, domain: Domain) -> Self {
        let mut editor = Self::with(id_salt, Edited::Envelope(envelope), domain);
        editor.snap.0 = 0.01;
        editor.look.unit = " s";
        editor
    }

    fn with(id_salt: impl AsIdSalt, edited: Edited<'a>, domain: Domain) -> Self {
        Self {
            id_salt: IdSalt::new(id_salt),
            edited,
            domain,
            label: "Curve".to_owned(),
            snap: (
                (domain.x_max - domain.x_min) / 100.0,
                SNAP_Y_FRACTION * (domain.y_max - domain.y_min),
            ),
            height: 240.0,
            zoom: None,
            inset: None,
            fit_y: None,
            look: Look {
                colour: None,
                fill: false,
                corner_label: None,
                corner_hint: None,
                x_labels: None,
                y_lines: Vec::new(),
                zero_line: false,
                zero_label: None,
                wave: false,
                unit: "",
            },
        }
    }

    /// Wave mode: one cycle, with a wave's grid and, unless [`Self::x_labels`] says
    /// otherwise, its quarters labelled; Shift snaps x to 1/32 of the cycle.
    pub fn wave(mut self) -> Self {
        self.look.wave = true;
        self.snap.0 = (self.domain.x_max - self.domain.x_min) / 32.0;
        self
    }

    /// The whole area's height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The step Shift snaps y to.
    pub fn snap_y(mut self, step: f32) -> Self {
        self.snap.1 = step;
        self
    }

    /// The editor's name for screen readers (and tests).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Zooms and scrolls along x, the zoom kept under `id`, where [`zoom_controls`] find
    /// it.
    pub fn zoom(mut self, id: Id) -> Self {
        self.zoom = Some(id);
        self
    }

    /// The colour of the line, its points and fill: the track's. The accent if not given.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.look.colour = Some(colour);
        self
    }

    /// Fills between the curve and y = 0 (or the nearest edge of the y range).
    pub fn fill(mut self) -> Self {
        self.look.fill = true;
        self
    }

    /// A small muted label in the area's top-left corner.
    pub fn corner_label(mut self, label: impl Into<String>) -> Self {
        self.look.corner_label = Some(label.into());
        self
    }

    /// A small muted hint in the area's top-right corner.
    pub fn corner_hint(mut self, hint: &'static str) -> Self {
        self.look.corner_hint = Some(hint);
        self
    }

    /// Where the plot sits inside the area.
    pub fn inset(mut self, inset: Margin) -> Self {
        self.inset = Some(inset);
        self
    }

    /// The labels along the bottom of the area.
    pub fn x_labels(mut self, labels: XLabels) -> Self {
        self.look.x_labels = Some(labels);
        self
    }

    /// Horizontal grid lines, labelled at the area's left.
    pub fn y_lines(mut self, lines: Vec<YLine>) -> Self {
        self.look.y_lines = lines;
        self
    }

    /// A dashed line at y = 0, with `label` at the area's bottom-left if given.
    pub fn zero_line(mut self, label: Option<String>) -> Self {
        self.look.zero_line = true;
        self.look.zero_label = label;
        self
    }

    /// Shows y from -r to r for the smallest r of `ranges` (in increasing order, not
    /// empty) that holds the curve, the range held during a drag and said in the corner
    /// label's place with `unit`, such as "±12 st".
    pub fn fit_y(mut self, ranges: &'static [f32], unit: &'static str) -> Self {
        self.fit_y = Some((ranges, unit));
        self
    }

    /// Shows the editor. The response's `changed()` is true when the curve changed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            id_salt,
            mut edited,
            domain,
            label,
            snap,
            height,
            zoom: zoom_id,
            inset,
            fit_y,
            mut look,
        } = self;
        let id = ui.make_persistent_id(id_salt);
        let mut changed = false;

        let (mut response, painter) =
            ui.allocate_painter(vec2(ui.available_width(), height), POINTER_ONLY);
        let hint = if zoom_id.is_some() { ZOOM_HINT } else { HINT };
        actions::status_hint(&response, hint);
        let area = response.rect;
        let plot = area - inset.unwrap_or_else(|| look.default_inset(fit_y.is_some()));

        // The view: the shown span, zoomed, and the y range. A drag holds them still.
        let held_id = id.with("held");
        let held: Option<Held> = ui.data(|d| d.get_temp(held_id));
        let end = shown_end(&domain, edited.curve(), held.map(|h| h.end));
        let half_y = fit_y.map(|(ranges, _)| {
            held.and_then(|h| h.half_y)
                .unwrap_or_else(|| fit_range(ranges, edited.curve()))
        });
        let (a, b) = match zoom_id {
            Some(zoom_id) => {
                let mut zoom = Zoom::load(ui.ctx(), zoom_id, Zoom::CURVE);
                if !response.dragged() {
                    zoom.wheel(ui, area, plot);
                }
                zoom.store(ui.ctx(), zoom_id);
                zoom.window()
            }
            None => (0.0, 1.0),
        };
        let whole = (domain.x_min, end);
        let width = end - domain.x_min;
        let (y0, y1) = half_y.map_or((domain.y_min, domain.y_max), |r| (-r, r));
        let view = View {
            plot,
            whole,
            x0: domain.x_min + a * width,
            x1: domain.x_min + b * width,
            y0,
            y1,
        };
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(view_id(&label), view.clone()));

        let snap = ui.input(|i| i.modifiers.shift).then_some(snap);
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());

        // Dragging a point or handle. The target is picked where the drag started, and
        // the view holds still until the drag ends.
        let drag_id = id.with("drag");
        if response.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin());
            let target = origin
                .and_then(|pos| hit(edited.curve(), &view, pos))
                .filter(|t| !matches!(t, Target::Segment(_)));
            ui.data_mut(|d| {
                d.insert_temp(drag_id, target);
                d.insert_temp(held_id, Held { end, half_y });
            });
        }
        let dragging: Option<Target> = ui.data(|d| d.get_temp(drag_id)).flatten();
        if let (Some(target), Some(pos)) = (dragging, pointer)
            && response.dragged()
            && response.drag_delta() != egui::Vec2::ZERO
        {
            let (x, y) = view.to_curve(pos, snap);
            match target {
                Target::Point(i) => edited.move_point(&domain, i, x, y),
                Target::Handle(seg, side) => edited.move_handle(&domain, seg, side, x, y),
                Target::Segment(_) => {}
            }
            changed = true;
        }
        if response.drag_stopped() {
            ui.data_mut(|d| {
                d.remove::<Option<Target>>(drag_id);
                d.remove::<Held>(held_id);
            });
        }

        // Double-click on the curve's span adds a point; on a free-length curve, so does
        // a double-click past its end (up to the domain's end), extending it.
        if response.double_clicked()
            && let Some(pos) = pointer
        {
            let (x, y) = view.to_curve(pos, snap);
            let points = edited.curve().points();
            let past_end = !domain.fixed_end
                && view.plot.contains(pos)
                && x > points[points.len() - 1].x
                && x <= domain.x_max;
            let target = hit(edited.curve(), &view, pos);
            if matches!(target, Some(Target::Segment(_))) || (target.is_none() && past_end) {
                changed |= edited.insert_point(&domain, x, y).is_some();
            }
        }

        // Right-click: a point's or a segment's menu.
        let menu_id = id.with("menu");
        if response.secondary_clicked()
            && let Some(pos) = pointer
        {
            let target = hit(edited.curve(), &view, pos);
            ui.data_mut(|d| d.insert_temp(menu_id, target));
        }
        response.context_menu(|ui| {
            let target: Option<Target> = ui.data(|d| d.get_temp(menu_id)).flatten();
            changed |= context_menu(ui, &mut edited, target);
        });

        let hot = dragging.or_else(|| {
            response
                .hover_pos()
                .and_then(|pos| hit(edited.curve(), &view, pos))
        });
        if matches!(hot, Some(Target::Point(_) | Target::Handle(..))) {
            let icon = if dragging.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(icon);
        }
        if let (Some((_, unit)), Some(r)) = (fit_y, half_y) {
            let range = format!("±{r} {unit}");
            look.corner_label = Some(match look.corner_label.take() {
                Some(label) => format!("{label} · {range}"),
                None => range,
            });
        }
        paint(ui, &painter, area, &view, &edited, &look, hot);
        // The live readout: the point being dragged or hovered, else where the pointer is
        // over the plot.
        let readout_at = if dragging.is_some() && response.dragged() {
            pointer
        } else {
            response.hover_pos().filter(|&pos| view.plot.contains(pos))
        };
        if let Some(pos) = readout_at
            && !egui::Popup::is_any_open(ui.ctx())
        {
            let (x, y) = match hot {
                Some(Target::Point(i)) => {
                    let p = edited.curve().points()[i];
                    (p.x, p.y)
                }
                _ => view.to_curve(pos, snap),
            };
            let unit = look.unit;
            let readout =
                RichText::new(format!("{x:.3}{unit} · {y:.2}")).font(theme::number_font());
            Tooltip::for_widget(&response)
                .at_pointer()
                .gap(12.0)
                .show(|ui| ui.label(readout));
        }

        if changed {
            response.mark_changed();
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, &label));
        response
    }
}

/// The x where the whole span ends: a wave's cycle; for a free-length curve, the length
/// held during a drag, or else the shortest of [`VIEW_LENGTHS`] that leaves room after
/// the curve's end.
fn shown_end(domain: &Domain, curve: &Curve, during_drag: Option<f32>) -> f32 {
    if domain.fixed_end {
        return domain.x_max;
    }
    during_drag.unwrap_or_else(|| {
        let points = curve.points();
        let wanted = domain.x_min + 1.25 * (points[points.len() - 1].x - domain.x_min);
        VIEW_LENGTHS
            .into_iter()
            .map(|l| domain.x_min + l)
            .find(|&end| end >= wanted)
            .unwrap_or(domain.x_max)
            .min(domain.x_max)
    })
}

/// The smallest of `ranges` holding every point and handle of `curve` between minus it
/// and it; the largest if none does.
fn fit_range(ranges: &[f32], curve: &Curve) -> f32 {
    let handles = (0..curve.segs().len())
        .filter_map(|seg| curve.handle_points(seg))
        .flatten();
    let reach = curve
        .points()
        .iter()
        .copied()
        .chain(handles)
        .fold(0.0_f32, |reach, p| reach.max(p.y.abs()));
    ranges
        .iter()
        .copied()
        .find(|&r| r >= reach - 1e-4)
        .unwrap_or_else(|| ranges[ranges.len() - 1])
}

/// The context menu's contents for `target`, built from the registry; returns whether the
/// curve changed.
fn context_menu(ui: &mut Ui, edited: &mut Edited<'_>, target: Option<Target>) -> bool {
    match target {
        Some(Target::Point(i)) => {
            let count = edited.curve().points().len();
            let removable = if i > 0 && i + 1 < count {
                Ok(())
            } else {
                Err("The first and last points stay")
            };
            if actions::menu_item(ui, Action::DeletePoint, removable) {
                ui.close();
                return edited.remove_point(i);
            }
            if let Edited::Envelope(envelope) = edited {
                ui.separator();
                let current = envelope.sustain();
                let loop_end = match current {
                    Some(Sustain::Loop(_, end)) if end > i => end,
                    _ => count - 1,
                };
                let loop_start = match current {
                    Some(Sustain::Loop(start, _)) if start < i => start,
                    _ => 0,
                };
                let possible = |ok: bool, why: &'static str| -> Availability {
                    if ok { Ok(()) } else { Err(why) }
                };
                let choices = [
                    (Action::SustainHere, Some(Sustain::Point(i)), Ok(())),
                    (
                        Action::LoopFromHere,
                        Some(Sustain::Loop(i, loop_end)),
                        possible(i < loop_end, "A loop can't start at the last point"),
                    ),
                    (
                        Action::LoopToHere,
                        Some(Sustain::Loop(loop_start, i)),
                        possible(loop_start < i, "A loop can't end at the first point"),
                    ),
                    (
                        Action::NoSustain,
                        None,
                        possible(current.is_some(), "The envelope has no sustain"),
                    ),
                ];
                for (action, sustain, availability) in choices {
                    if actions::menu_item(ui, action, availability) {
                        ui.close();
                        return envelope.set_sustain(sustain).is_ok() && sustain != current;
                    }
                }
            }
        }
        Some(Target::Segment(seg) | Target::Handle(seg, _)) => {
            let Some(current) = edited.curve().segs().get(seg).map(|s| s.kind()) else {
                ui.close();
                return false;
            };
            for kind in [InterpKind::Linear, InterpKind::Bezier, InterpKind::Hold] {
                if actions::radio_item(ui, Action::Segment(kind), current == kind) {
                    ui.close();
                    edited.set_interp_kind(seg, kind);
                    return current != kind;
                }
            }
        }
        None => ui.close(),
    }
    false
}

/// Where the editor labelled `label` keeps its last view, for tests.
#[cfg(test)]
fn view_id(label: &str) -> Id {
    Id::unique(("curve editor view", label))
}

/// Where curve point (x, y) is drawn now in the editor labelled `label`, zoom and inset
/// included; lets tests aim at a curve.
#[cfg(test)]
pub(crate) fn screen_pos(ctx: &Context, label: &str, (x, y): (f32, f32)) -> Pos2 {
    let view: View = ctx
        .data(|d| d.get_temp(view_id(label)))
        .unwrap_or_else(|| panic!("no curve editor labelled {label} was shown"));
    view.to_screen(Point::new(x, y))
}

/// Maps between curve coordinates and the plot on screen.
#[derive(Clone, Debug, PartialEq)]
struct View {
    plot: Rect,
    /// The whole span along x, which zooming shows part of.
    whole: (f32, f32),
    /// The span shown across the plot.
    x0: f32,
    x1: f32,
    /// The range shown from the plot's bottom to its top.
    y0: f32,
    y1: f32,
}

impl View {
    fn x_screen(&self, x: f32) -> f32 {
        emath::remap(x, self.x0..=self.x1, self.plot.x_range())
    }

    fn y_screen(&self, y: f32) -> f32 {
        emath::remap(y, self.y0..=self.y1, self.plot.bottom()..=self.plot.top())
    }

    fn to_screen(&self, p: Point) -> Pos2 {
        pos2(self.x_screen(p.x), self.y_screen(p.y))
    }

    /// Curve coordinates at `pos`, optionally snapped to multiples of (x, y) steps.
    fn to_curve(&self, pos: Pos2, snap: Option<(f32, f32)>) -> (f32, f32) {
        let x = emath::remap(pos.x, self.plot.x_range(), self.x0..=self.x1);
        let y = emath::remap(
            pos.y,
            self.plot.bottom()..=self.plot.top(),
            self.y0..=self.y1,
        );
        match snap {
            Some((sx, sy)) => ((x / sx).round() * sx, (y / sy).round() * sy),
            None => (x, y),
        }
    }
}

/// What is under `pos`: a point first (points can sit on their own handles), then a
/// bezier handle, then the segment spanning `pos.x`.
fn hit(curve: &Curve, view: &View, pos: Pos2) -> Option<Target> {
    let distance = |p: Point| view.to_screen(p).distance(pos);
    let nearest_point = curve
        .points()
        .iter()
        .enumerate()
        .map(|(i, &p)| (distance(p), i))
        .filter(|&(d, _)| d <= GRAB_RADIUS)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, i)) = nearest_point {
        return Some(Target::Point(i));
    }
    for seg in 0..curve.segs().len() {
        if let Some([start, end]) = curve.handle_points(seg) {
            if distance(start) <= GRAB_RADIUS {
                return Some(Target::Handle(seg, HandleSide::Start));
            }
            if distance(end) <= GRAB_RADIUS {
                return Some(Target::Handle(seg, HandleSide::End));
            }
        }
    }
    let (x, _) = view.to_curve(pos, None);
    let points = curve.points();
    if !view.plot.contains(pos) || x < points[0].x || x > points[points.len() - 1].x {
        return None;
    }
    let seg = points.partition_point(|p| p.x <= x).saturating_sub(1);
    Some(Target::Segment(seg.min(curve.segs().len() - 1)))
}

/// An axis label: up to 3 decimals, no trailing zeros.
fn axis_label(value: f32, unit: &str) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 {
        "0".to_owned()
    } else {
        format!("{rounded}{unit}")
    }
}

/// The area, its grid and labels, the sustain, then the curve, its handles and points.
fn paint(
    ui: &Ui,
    painter: &Painter,
    area: Rect,
    view: &View,
    edited: &Edited<'_>,
    look: &Look,
    hot: Option<Target>,
) {
    let curve = edited.curve();
    let p = theme::palette(ui.visuals());
    let colour = look.colour.unwrap_or(p.accent);
    let plot = view.plot;
    let small = FontId::proportional(SMALL_SIZE);
    let grid = Stroke::new(1.0, canvas::grid(&p));
    canvas::area(painter, &p, area);
    let inside = area.shrink(1.0);
    let clipped = painter.with_clip_rect(
        Rect::from_x_y_ranges(plot.x_range().expand(OVERHANG), inside.y_range()).intersect(inside),
    );
    let in_y_range = |y: f32| (view.y0.min(view.y1)..=view.y0.max(view.y1)).contains(&y);

    if look.wave {
        for y in [view.y0, view.y1] {
            painter.hline(plot.x_range(), view.y_screen(y), grid);
        }
    }
    match look.x_labels() {
        XLabels::None => {}
        XLabels::Quarters => {
            // Quarters of the whole span, halved while fewer than three are in view.
            let (start, end) = view.whole;
            let mut step = (end - start) / 4.0;
            while (view.x1 - view.x0) / step < 3.0 {
                step /= 2.0;
            }
            let first = ((view.x0 - start) / step - 1e-3).ceil() as i32;
            let last = ((view.x1 - start) / step + 1e-3).floor() as i32;
            for k in first..=last {
                let x = start + k as f32 * step;
                let px = view.x_screen(x);
                painter.vline(px, plot.y_range(), grid);
                let align = if (px - plot.left()).abs() < 1.0 {
                    Align2::LEFT_CENTER
                } else if (px - plot.right()).abs() < 1.0 {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::CENTER_CENTER
                };
                painter.text(
                    pos2(px, area.bottom() - 12.0),
                    align,
                    axis_label(x, look.unit),
                    small.clone(),
                    p.muted,
                );
            }
        }
        XLabels::Ends => {
            let middle = (view.x0 + view.x1) / 2.0;
            for (x, align) in [
                (view.x0, Align2::LEFT_CENTER),
                (middle, Align2::CENTER_CENTER),
                (view.x1, Align2::RIGHT_CENTER),
            ] {
                painter.text(
                    pos2(view.x_screen(x), area.bottom() - 11.0),
                    align,
                    axis_label(x, look.unit),
                    small.clone(),
                    p.muted,
                );
            }
        }
    }
    // Where lines are closer than a label is tall, only some are labelled: the
    // highlighted ones, then the rest in order, each clear of those labelled already.
    let lines: Vec<(&YLine, f32)> = (look.y_lines.iter())
        .filter(|l| in_y_range(l.y))
        .map(|l| (l, view.y_screen(l.y)))
        .collect();
    let mut labelled: Vec<f32> = (lines.iter())
        .filter(|(l, _)| l.highlight)
        .map(|&(_, y)| y)
        .collect();
    for &(line, y) in &lines {
        if !line.highlight && labelled.iter().all(|&at| (at - y).abs() >= SMALL_SIZE) {
            labelled.push(y);
        }
    }
    for &(line, y) in &lines {
        let (stroke, text) = if line.highlight {
            (canvas::soft_bg(&p, p.accent, 0.35), p.text)
        } else {
            (canvas::grid(&p), p.muted)
        };
        painter.hline(plot.x_range(), y, Stroke::new(1.0, stroke));
        if labelled.contains(&y) {
            painter.text(
                pos2(area.left() + 8.0, y),
                Align2::LEFT_CENTER,
                &line.label,
                small.clone(),
                text,
            );
        }
    }
    if in_y_range(0.0) {
        let zero = view.y_screen(0.0);
        let border = Stroke::new(1.0, p.border);
        if look.zero_line {
            painter.extend(Shape::dashed_line(
                &[pos2(plot.left(), zero), pos2(plot.right(), zero)],
                border,
                3.0,
                3.0,
            ));
        } else if look.wave {
            painter.hline(plot.x_range(), zero, border);
        }
    }
    if let Some(label) = &look.zero_label {
        painter.text(
            area.left_bottom() + vec2(8.0, -6.0),
            Align2::LEFT_BOTTOM,
            label,
            theme::number_font(),
            p.muted,
        );
    }

    if let Some(sustain) = edited.sustain() {
        let x_of = |i: usize| view.x_screen(curve.points()[i].x);
        let marker = Stroke::new(1.0, canvas::soft_bg(&p, colour, 0.6));
        let dashed = |x: f32| {
            Shape::dashed_line(
                &[pos2(x, area.top() + 2.0), pos2(x, area.bottom() - 2.0)],
                marker,
                3.0,
                3.0,
            )
        };
        let label_y = area.top() + 12.0;
        // The corner label shares the row: a label starts clear of it.
        let clear = look
            .corner_label
            .as_ref()
            .map_or(f32::NEG_INFINITY, |label| {
                area.left() + 8.0 + canvas::text_width(ui, label, &small) + 6.0
            });
        match sustain {
            Sustain::Point(i) => {
                let x = x_of(i);
                clipped.extend(dashed(x));
                clipped.text(
                    pos2((x + 4.0).max(clear), label_y),
                    Align2::LEFT_CENTER,
                    "Sustain",
                    small.clone(),
                    p.muted,
                );
            }
            Sustain::Loop(a, b) => {
                let (left, right) = (x_of(a), x_of(b));
                clipped.rect_filled(
                    Rect::from_x_y_ranges(left..=right, inside.y_range()),
                    0.0,
                    canvas::soft_bg(&p, colour, 0.08),
                );
                clipped.extend(dashed(left));
                clipped.extend(dashed(right));
                let icon_size = INLINE_ICON_SIZE - 2.0;
                let width = icon_size + 4.0 + canvas::text_width(ui, "Loop", &small);
                let start = ((left + right - width) / 2.0).max(clear);
                clipped.text(
                    pos2(start + 7.0, label_y),
                    Align2::CENTER_CENTER,
                    ICON_REPEAT.codepoint,
                    FontId::new(icon_size, ICON_REPEAT.font_family()),
                    p.muted,
                );
                clipped.text(
                    pos2(start + width, label_y),
                    Align2::RIGHT_CENTER,
                    "Loop",
                    small.clone(),
                    p.muted,
                );
            }
        }
    }

    let line: Vec<Pos2> = curve
        .polyline(BEZIER_STEPS)
        .into_iter()
        .map(|p| view.to_screen(p))
        .collect();
    let base = view.y_screen(0.0_f32.clamp(view.y0.min(view.y1), view.y0.max(view.y1)));
    canvas::curve(
        &clipped,
        &line,
        look.fill.then_some(base),
        colour,
        canvas::soft_bg(&p, colour, 0.14),
    );

    let visuals = ui.visuals();
    let handle_line = Stroke::new(1.0, visuals.weak_text_color());
    let handle_ring = Stroke::new(1.5, visuals.strong_text_color());
    for seg in 0..curve.segs().len() {
        let Some(handles) = curve.handle_points(seg) else {
            continue;
        };
        let owners = [curve.points()[seg], curve.points()[seg + 1]];
        let sides = [HandleSide::Start, HandleSide::End];
        for ((handle, owner), side) in handles.into_iter().zip(owners).zip(sides) {
            let at = view.to_screen(handle);
            clipped.line_segment([view.to_screen(owner), at], handle_line);
            let radius = if hot == Some(Target::Handle(seg, side)) {
                HOT_HANDLE_RADIUS
            } else {
                HANDLE_RADIUS
            };
            clipped.circle_stroke(at, radius, handle_ring);
        }
    }

    let points = curve.points();
    let spread = view.x_screen(points[points.len() - 1].x) - view.x_screen(points[0].x);
    let dense = spread / ((points.len() - 1) as f32) < DENSE_SPACING;
    let dot = if visuals.dark_mode {
        theme::mix(colour, p.text, 0.35)
    } else {
        colour
    };
    for (i, &point) in points.iter().enumerate() {
        let at = view.to_screen(point);
        if hot == Some(Target::Point(i)) {
            canvas::hot_point(&clipped, &p, at);
        } else if dense {
            clipped.circle_filled(at, DOT_RADIUS, dot);
        } else {
            canvas::point(&clipped, &p, at, POINT_RADIUS, colour);
        }
    }

    if let Some(label) = &look.corner_label {
        canvas::corner_label(painter, &p, area, label);
    }
    if let Some(hint) = look.corner_hint {
        painter.text(
            pos2(area.right() - 8.0, area.top() + 6.0),
            Align2::RIGHT_TOP,
            hint,
            small,
            p.muted,
        );
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase,
    };
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use synth_core::curve::Interp;

    use super::*;
    use crate::actions::rest_on;

    enum Shown {
        Curve(Curve),
        Envelope(Envelope),
    }

    impl Shown {
        fn curve(&self) -> &Curve {
            match self {
                Shown::Curve(curve) => curve,
                Shown::Envelope(envelope) => envelope.curve(),
            }
        }
    }

    struct State {
        shown: Shown,
        domain: Domain,
        wave: bool,
        /// Zoomable, with the zoom controls above it.
        zoom: bool,
        /// A pitch lane's fitted y range.
        fit_y: bool,
        /// The scroll left after the editor: what the page around it would get.
        passed: Vec2,
    }

    fn zoom_id() -> Id {
        Id::unique("curve zoom")
    }

    /// A harness showing a wave editor for `curve`.
    fn harness(curve: Curve) -> Harness<'static, State> {
        harness_with(State::new(Shown::Curve(curve), Domain::WAVE, true), 600.0)
    }

    /// A harness showing a zoomable wave editor for `curve`, with its zoom controls.
    fn zoomed(curve: Curve, width: f32) -> Harness<'static, State> {
        let state = State {
            zoom: true,
            ..State::new(Shown::Curve(curve), Domain::WAVE, true)
        };
        harness_with(state, width)
    }

    impl State {
        fn new(shown: Shown, domain: Domain, wave: bool) -> Self {
            Self {
                shown,
                domain,
                wave,
                zoom: false,
                fit_y: false,
                passed: Vec2::ZERO,
            }
        }
    }

    /// A harness `width` wide showing the editor `state` describes.
    fn harness_with(state: State, width: f32) -> Harness<'static, State> {
        let mut harness = Harness::builder()
            .with_size(vec2(width, 320.0))
            .with_step_dt(1.0 / 60.0)
            // The theme's tooltips and menus fade in over 150 ms, about ten frames.
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    if state.zoom {
                        zoom_controls(ui, ui.max_rect().right_top(), zoom_id());
                        ui.add_space(36.0);
                    }
                    let editor = match &mut state.shown {
                        Shown::Curve(curve) => CurveEditor::new("curve", curve, state.domain),
                        Shown::Envelope(envelope) => {
                            CurveEditor::envelope("curve", envelope, state.domain)
                        }
                    };
                    let mut editor = if state.wave { editor.wave() } else { editor };
                    if state.zoom {
                        editor = editor.zoom(zoom_id());
                    }
                    if state.fit_y {
                        editor = editor
                            .fit_y(&[6.0, 12.0, 24.0, 48.0], "st")
                            .corner_label("Pitch");
                    }
                    editor.show(ui);
                    state.passed += ui.input(|i| i.smooth_scroll_delta);
                }),
                state,
            );
        harness.run();
        harness
    }

    fn curve<'h>(harness: &'h Harness<'_, State>) -> &'h Curve {
        harness.state().shown.curve()
    }

    fn sustain(harness: &Harness<'_, State>) -> Option<Sustain> {
        match &harness.state().shown {
            Shown::Curve(_) => None,
            Shown::Envelope(envelope) => envelope.sustain(),
        }
    }

    /// Where curve coordinates (x, y) are on screen now.
    fn at(harness: &Harness<'_, State>, xy: (f32, f32)) -> Pos2 {
        screen_pos(&harness.ctx, "Curve", xy)
    }

    /// The editor's view now.
    fn view(harness: &Harness<'_, State>) -> View {
        harness.ctx.data(|d| d.get_temp(view_id("Curve"))).unwrap()
    }

    fn press(harness: &Harness<'_, State>, pos: Pos2, button: PointerButton, pressed: bool) {
        harness.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    fn click(harness: &mut Harness<'_, State>, pos: Pos2, button: PointerButton) {
        harness.hover_at(pos);
        harness.run();
        press(harness, pos, button, true);
        press(harness, pos, button, false);
        harness.run();
    }

    fn click_at(harness: &mut Harness<'_, State>, xy: (f32, f32), button: PointerButton) {
        let pos = at(harness, xy);
        click(harness, pos, button);
    }

    fn double_click(harness: &mut Harness<'_, State>, pos: Pos2) {
        click(harness, pos, PointerButton::Primary);
        click(harness, pos, PointerButton::Primary);
    }

    fn drag(harness: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
        harness.hover_at(from);
        harness.run();
        harness.drag_at(from);
        harness.run();
        for k in 1..=4 {
            harness.hover_at(from + (to - from) * (k as f32 / 4.0));
            harness.run();
        }
        harness.drop_at(to);
        harness.run();
    }

    fn drag_xy(harness: &mut Harness<'_, State>, from: (f32, f32), to: (f32, f32)) {
        let (from, to) = (at(harness, from), at(harness, to));
        drag(harness, from, to);
    }

    /// Turns the wheel `notches` times by `delta` with the pointer at `pos`, and lets the
    /// smooth scrolling settle.
    fn wheel(
        harness: &mut Harness<'_, State>,
        pos: Pos2,
        delta: Vec2,
        modifiers: Modifiers,
        notches: usize,
    ) {
        harness.hover_at(pos);
        harness.run();
        for _ in 0..notches {
            harness.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers,
            });
        }
        harness.run_steps(30);
    }

    fn click_button(harness: &mut Harness<'_, State>, label: &str) {
        harness.get_by_role_and_label(Role::Button, label).click();
        harness.run();
    }

    fn assert_close(p: Point, x: f32, y: f32) {
        assert!(
            (p.x - x).abs() < 0.01 && (p.y - y).abs() < 0.01,
            "{p:?} is not ({x}, {y})"
        );
    }

    fn linear(points: &[(f32, f32)]) -> Curve {
        Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear; points.len() - 1],
        )
        .unwrap()
    }

    #[test]
    fn double_clicking_the_curve_adds_a_point_there() {
        let mut h = harness(Curve::saw());
        let pos = at(&h, (0.5, 0.8));
        double_click(&mut h, pos);
        assert_eq!(curve(&h).points().len(), 3);
        assert_close(curve(&h).points()[1], 0.5, 0.8);
    }

    #[test]
    fn dragging_a_point_moves_it_and_end_points_keep_their_x() {
        let mut h = harness(Curve::triangle());
        drag_xy(&mut h, (0.25, 1.0), (0.4, 0.5));
        assert_close(curve(&h).points()[1], 0.4, 0.5);
        drag_xy(&mut h, (0.0, 0.0), (0.2, -0.5));
        assert_close(curve(&h).points()[0], 0.0, -0.5);
    }

    #[test]
    fn right_clicking_a_point_deletes_it_but_not_an_end_point() {
        let mut h = harness(Curve::triangle());
        click_at(&mut h, (0.25, 1.0), PointerButton::Secondary);
        h.get_by_label("Delete point").click();
        h.run();
        assert_eq!(curve(&h).points().len(), 3);

        click_at(&mut h, (0.0, 0.0), PointerButton::Secondary);
        rest_on(&mut h, "Delete point");
        h.get_by_label("The first and last points stay");
        h.get_by_role_and_label(Role::Button, "Delete point")
            .click();
        h.run();
        assert_eq!(curve(&h).points().len(), 3);
    }

    #[test]
    fn hovering_reads_out_the_point_or_the_place_under_the_pointer() {
        let mut h = harness(Curve::triangle());
        h.hover_at(at(&h, (0.25, 1.0)));
        h.run();
        h.get_by_label("0.250 · 1.00");
        h.hover_at(at(&h, (0.5, -0.5)));
        h.run();
        h.get_by_label("0.500 · -0.50");
    }

    #[test]
    fn a_square_can_be_drawn_by_hand() {
        // From a saw (-1 → 1): add a middle point, move the points to the square's
        // levels (past the edges, which clamps), and make both segments hold.
        let mut h = harness(Curve::saw());
        let middle = at(&h, (0.5, 0.0));
        double_click(&mut h, middle);
        drag_xy(&mut h, (0.0, -1.0), (0.0, 1.2));
        drag_xy(&mut h, (0.5, 0.0), (0.5, -1.2));
        for x in [0.25, 0.75] {
            let y = curve(&h).eval(x);
            click_at(&mut h, (x, y), PointerButton::Secondary);
            h.get_by_label("Hold").click();
            h.run();
        }
        let square = Curve::square();
        assert_eq!(curve(&h).segs(), square.segs());
        for (drawn, target) in curve(&h).points().iter().zip(square.points()) {
            assert_close(*drawn, target.x, target.y);
        }
    }

    #[test]
    fn dragging_a_bezier_handle_bends_the_segment() {
        let mut saw = Curve::saw();
        saw.set_interp_kind(0, InterpKind::Bezier);
        let mut h = harness(saw);
        let [start, _] = curve(&h).handle_points(0).unwrap();
        drag_xy(&mut h, (start.x, start.y), (0.1, 1.0));
        let [moved, _] = curve(&h).handle_points(0).unwrap();
        assert_close(moved, 0.1, 1.0);
        assert!(
            curve(&h).eval(0.25) > 0.0,
            "the curve bends up towards the handle"
        );
        assert!(matches!(curve(&h).segs()[0], Interp::Bezier { .. }));
    }

    #[test]
    fn double_clicking_past_a_free_end_extends_the_curve() {
        let envelope = Envelope::new(linear(&[(0.0, 0.0), (0.4, 1.0)]), None).unwrap();
        let state = State::new(Shown::Envelope(envelope), Domain::LEVEL, false);
        let mut h = harness_with(state, 600.0);
        // The view shows 0.5 s: room past the end at 0.4 s.
        let pos = at(&h, (0.45, 0.4));
        double_click(&mut h, pos);
        assert_eq!(curve(&h).points().len(), 3);
        assert_close(curve(&h).points()[2], 0.45, 0.4);

        // A wave's length is fixed: double-clicking just past its end adds nothing.
        let mut h = harness(Curve::saw());
        let pos = at(&h, (1.0, 0.4)) + vec2(6.0, 0.0);
        double_click(&mut h, pos);
        assert_eq!(curve(&h).points().len(), 2);
    }

    #[test]
    fn an_envelopes_point_menu_sets_and_clears_its_sustain() {
        let envelope = Envelope::new(
            linear(&[(0.0, 0.0), (0.1, 1.0), (0.2, 0.5), (0.4, 0.0)]),
            None,
        )
        .unwrap();
        let state = State::new(Shown::Envelope(envelope), Domain::LEVEL, false);
        let mut h = harness_with(state, 600.0);
        click_at(&mut h, (0.2, 0.5), PointerButton::Secondary);
        h.get_by_label("Sustain here").click();
        h.run();
        assert_eq!(sustain(&h), Some(Sustain::Point(2)));

        click_at(&mut h, (0.1, 1.0), PointerButton::Secondary);
        h.get_by_label("Loop from here").click();
        h.run();
        assert_eq!(sustain(&h), Some(Sustain::Loop(1, 3)));
        click_at(&mut h, (0.2, 0.5), PointerButton::Secondary);
        h.get_by_label("Loop to here").click();
        h.run();
        assert_eq!(sustain(&h), Some(Sustain::Loop(1, 2)));

        // Deleting a loop point clears the sustain with it.
        click_at(&mut h, (0.2, 0.5), PointerButton::Secondary);
        h.get_by_label("Delete point").click();
        h.run();
        assert_eq!(sustain(&h), None);
    }

    #[test]
    fn a_free_length_curve_is_shown_with_room_after_its_end() {
        let at_end = |end: f32| shown_end(&Domain::LEVEL, &linear(&[(0.0, 0.0), (end, 0.0)]), None);
        assert_eq!(at_end(0.4), 0.5);
        assert_eq!(at_end(0.45), 1.0);
        assert_eq!(at_end(3.0), 5.0);
        assert_eq!(at_end(30.0), 30.0);
        // During a drag the view keeps the span it had when the drag started.
        let long = linear(&[(0.0, 0.0), (3.0, 0.0)]);
        assert_eq!(shown_end(&Domain::LEVEL, &long, Some(0.5)), 0.5);
    }

    #[test]
    fn ctrl_wheel_zooms_around_the_pointer() {
        let mut h = zoomed(Curve::triangle(), 600.0);
        let pointer = at(&h, (0.3, 0.0));
        wheel(&mut h, pointer, vec2(0.0, 100.0), Modifiers::CTRL, 2);
        let zoomed_in = view(&h);
        assert!(zoomed_in.x1 - zoomed_in.x0 < 0.5, "{zoomed_in:?}");
        assert!(
            (at(&h, (0.3, 0.0)).x - pointer.x).abs() < 0.5,
            "the x under the pointer stays put"
        );
        assert!(h.query_by_label("100 %").is_none());
        // Zooming out stops at Fit.
        wheel(&mut h, pointer, vec2(0.0, -100.0), Modifiers::CTRL, 10);
        assert_eq!((view(&h).x0, view(&h).x1), (0.0, 1.0));
        h.get_by_label("100 %");
    }

    #[test]
    fn the_wheel_scrolls_only_while_zoomed_in_and_the_page_gets_it_at_fit() {
        let mut h = zoomed(Curve::triangle(), 600.0);
        let middle = at(&h, (0.5, 0.0));
        wheel(&mut h, middle, vec2(0.0, -50.0), Modifiers::NONE, 1);
        assert_eq!((view(&h).x0, view(&h).x1), (0.0, 1.0));
        assert!(h.state().passed.y < -40.0, "the page scrolls");

        click_button(&mut h, "Zoom in on the curve");
        h.state_mut().passed = Vec2::ZERO;
        let before = view(&h).x0;
        wheel(&mut h, middle, vec2(0.0, -50.0), Modifiers::NONE, 1);
        let scrolled = view(&h).x0;
        assert!(scrolled > before + 0.02, "{before} → {scrolled}");
        // Shift+wheel scrolls too, back.
        wheel(&mut h, middle, vec2(0.0, 50.0), Modifiers::SHIFT, 1);
        assert!(view(&h).x0 < scrolled - 0.02);
        assert_eq!(h.state().passed, Vec2::ZERO, "the page stays put");
        // Scrolling stops at the cycle's ends.
        wheel(&mut h, middle, vec2(0.0, -400.0), Modifiers::NONE, 10);
        assert_eq!(view(&h).x1, 1.0);
    }

    #[test]
    fn the_zoom_buttons_zoom_around_the_middle_and_fit_shows_all() {
        let mut h = zoomed(Curve::triangle(), 600.0);
        h.get_by_label("100 %");
        rest_on(&mut h, "Zoom out on the curve");
        h.get_by_label("Zoomed out as far as it goes");
        rest_on(&mut h, "Fit");
        h.get_by_label("Already at Fit");

        let middle = at(&h, (0.5, 0.0)).x;
        click_button(&mut h, "Zoom in on the curve");
        h.get_by_label("200 %");
        assert_eq!((view(&h).x0, view(&h).x1), (0.25, 0.75));
        assert!((at(&h, (0.5, 0.0)).x - middle).abs() < 0.5);
        for _ in 0..5 {
            click_button(&mut h, "Zoom in on the curve");
        }
        h.get_by_label("6400 %");
        rest_on(&mut h, "Zoom in on the curve");
        h.get_by_label("Zoomed in as far as it goes");
        click_button(&mut h, "Zoom out on the curve");
        h.get_by_label("3200 %");

        click_button(&mut h, "Fit");
        h.get_by_label("100 %");
        assert_eq!((view(&h).x0, view(&h).x1), (0.0, 1.0));
        assert!(
            h.get_by_role_and_label(Role::Button, "Fit")
                .accesskit_node()
                .is_disabled()
        );
    }

    #[test]
    fn a_zoomed_editor_says_how_to_zoom() {
        let mut h = zoomed(Curve::triangle(), 600.0);
        h.hover_at(at(&h, (0.5, 0.5)));
        h.run();
        let hint = actions::status_hint_now(&h.ctx).unwrap();
        assert!(hint.ends_with("Ctrl+wheel zooms · the wheel scrolls · Fit shows all"));
    }

    #[test]
    fn one_point_of_a_dense_analysed_cycle_can_be_dragged_after_zooming_and_scrolling() {
        // 230 vertices a cycle, a little unevenly spaced, as analysis leaves them.
        let count = 230;
        let points: Vec<(f32, f32)> = (0..count)
            .map(|i| {
                let i = i as f32;
                let last = (count - 1) as f32;
                let wobble = if i == 0.0 || i == last {
                    0.0
                } else {
                    0.3 * (i * 1.7).sin()
                };
                let x = (i + wobble) / last;
                let y = 0.5 * (std::f32::consts::TAU * x).sin()
                    + 0.15 * (5.0 * std::f32::consts::TAU * x).sin();
                (x, y)
            })
            .collect();
        let mut h = zoomed(linear(&points), 450.0);
        let before = curve(&h).clone();
        let screen = |h: &Harness<'_, State>, i: usize| {
            let p = curve(h).points()[i];
            at(h, (p.x, p.y))
        };
        let spacing = |h: &Harness<'_, State>, i: usize| screen(h, i + 1).x - screen(h, i).x;
        assert!(
            (400.0..=460.0).contains(&h.get_by_label("Curve").rect().width()),
            "an editor about 450 px wide"
        );
        assert!(
            spacing(&h, 60) < GRAB_RADIUS,
            "at Fit, neighbours are closer than the grab radius"
        );

        // Zoom in around point 60, then scroll on.
        let pointer = screen(&h, 60);
        wheel(&mut h, pointer, vec2(0.0, 150.0), Modifiers::CTRL, 4);
        assert!((screen(&h, 60).x - pointer.x).abs() < 0.5);
        let zoomed_at = screen(&h, 60).x;
        wheel(&mut h, pointer, vec2(0.0, -60.0), Modifiers::NONE, 1);
        assert!(screen(&h, 60).x < zoomed_at - 30.0, "the wheel scrolled");

        // The point nearest the plot's middle, now well apart from its neighbours.
        let plot = view(&h).plot;
        let chosen = (0..count)
            .min_by(|&a, &b| {
                let off = |i| (screen(&h, i).x - plot.center().x).abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap();
        assert!(spacing(&h, chosen - 1) > 2.0 * GRAB_RADIUS);
        assert!(spacing(&h, chosen) > 2.0 * GRAB_RADIUS);

        let p = before.points()[chosen];
        let from = at(&h, (p.x, p.y));
        let to = at(&h, (p.x, p.y + 0.3));
        drag(&mut h, from, to);
        let after = curve(&h);
        assert_close(after.points()[chosen], p.x, p.y + 0.3);
        for (i, (a, b)) in after.points().iter().zip(before.points()).enumerate() {
            if i != chosen {
                assert_eq!(a, b, "point {i} stays");
            }
        }
        assert_eq!(after.segs(), before.segs());
    }

    #[test]
    fn a_fitted_y_range_holds_the_curve_and_holds_still_during_a_drag() {
        let pitch = Domain::PITCH;
        let envelope = Envelope::new(linear(&[(0.0, 5.0), (0.1, 0.0), (0.3, 0.0)]), None).unwrap();
        let state = State {
            fit_y: true,
            ..State::new(Shown::Envelope(envelope), pitch, false)
        };
        let mut h = harness_with(state, 600.0);
        assert_eq!((view(&h).y0, view(&h).y1), (-6.0, 6.0));

        // Up past the top: the range holds while the drag lasts, then grows to fit.
        let from = at(&h, (0.0, 5.0));
        let to = from - vec2(0.0, 0.3 * view(&h).plot.height());
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        h.hover_at(to);
        h.run();
        assert_eq!(view(&h).y1, 6.0);
        h.drop_at(to);
        h.run();
        h.run();
        let top = curve(&h).points()[0].y;
        assert!(top > 6.0 && top <= 12.0, "{top}");
        assert_eq!((view(&h).y0, view(&h).y1), (-12.0, 12.0));
    }
}
