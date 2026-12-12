//! An editor for a harmonics keyframe (MVP design §3.2): a bar per harmonic, harmonic 1 at
//! the left, its level in dB against the keyframe's strongest harmonic, down to a floor
//! of −60 dB, where a bar is silent.
//!
//! - Drag across the bars: every bar the pointer passes takes the level under it. A click
//!   sets one bar. Phases stay as they are.
//! - Fit shows harmonics 1 to 64. Ctrl+wheel zooms, from 8 harmonics to all 512, around
//!   the pointer; the wheel and Shift+wheel scroll along them; [`zoom_controls`] zoom in
//!   and out, and Fit.
//! - Hovering or dragging shows a readout of the harmonic and its level.
//!
//! [`zoom_controls`]: crate::widgets::curve_editor::zoom_controls

use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, AsIdSalt, Color32, FontId, Id, IdSalt, Margin, Painter, Pos2, Rect, Response,
    RichText, Tooltip, Ui, WidgetInfo, pos2, vec2,
};
use synth_core::wave::{Harmonics, MAX_HARMONICS};

use crate::actions;
use crate::theme::{self, Palette, SMALL_SIZE};
use crate::widgets::curve_editor::Zoom;
use crate::widgets::{POINTER_ONLY, canvas};

/// Harmonics shown at Fit.
pub const SHOWN: usize = 64;
/// The fewest harmonics shown, zoomed in as far as it goes.
const FEWEST: usize = 8;
/// The level at the bottom of the bars, in dB against the strongest harmonic. A bar taken
/// down to it is silent.
pub const FLOOR_DB: f32 = -60.0;
/// The zoom's limits: from all the harmonics to [`FEWEST`], Fit showing [`SHOWN`].
const LIMITS: Zoom = Zoom::new(
    SHOWN as f32 / MAX_HARMONICS as f32,
    (SHOWN / FEWEST) as f32,
    SHOWN as f32 / MAX_HARMONICS as f32,
);
/// Where the bars sit inside the area: room for the level labels at the left and the
/// harmonic numbers below.
const INSET: Margin = Margin {
    left: 36,
    right: 12,
    top: 12,
    bottom: 24,
};
/// Levels with a grid line and a label.
const GRID_DB: [f32; 4] = [0.0, -20.0, -40.0, -60.0];
/// The narrowest room a harmonic number has.
const LABEL_ROOM: f32 = 28.0;
/// How to use the editor, for the status bar while the pointer is over it.
const HINT: &str = "Drag across the bars to set their levels, to the bottom to silence them \
                    · the wheel scrolls · Ctrl+wheel zooms · Fit shows harmonics 1 to 64";

pub struct HarmonicBars<'a> {
    id_salt: IdSalt,
    harmonics: &'a mut Harmonics,
    label: String,
    height: f32,
    colour: Option<Color32>,
    zoom: Option<Id>,
}

/// A drag across the bars: the amplitude 0 dB stands for while it lasts, so the bars hold
/// still when the strongest harmonic changes, and the bar and level the pointer was at in
/// the last frame.
#[derive(Clone, Copy, Debug)]
struct Drag {
    reference: f32,
    last: (usize, f32),
}

impl<'a> HarmonicBars<'a> {
    pub fn new(id_salt: impl AsIdSalt, harmonics: &'a mut Harmonics) -> Self {
        Self {
            id_salt: IdSalt::new(id_salt),
            harmonics,
            label: "Harmonics".to_owned(),
            height: 220.0,
            colour: None,
            zoom: None,
        }
    }

    /// The whole area's height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The editor's name for screen readers (and tests).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The bars' colour: the track's. The accent if not given.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    /// Keeps the zoom under `id`, where [`zoom_controls`] find it; else the editor keeps
    /// it itself.
    ///
    /// [`zoom_controls`]: crate::widgets::curve_editor::zoom_controls
    pub fn zoom(mut self, id: Id) -> Self {
        self.zoom = Some(id);
        self
    }

    /// Shows the editor. The response's `changed()` is true when a level changed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            id_salt,
            harmonics,
            label,
            height,
            colour,
            zoom,
        } = self;
        let id = ui.make_persistent_id(id_salt);
        let zoom_id = zoom.unwrap_or_else(|| id.with("zoom"));
        let drag_id = id.with("drag");

        let (mut response, painter) =
            ui.allocate_painter(vec2(ui.available_width(), height), POINTER_ONLY);
        actions::status_hint(&response, HINT);
        let area = response.rect;
        let plot = area - INSET;
        // The view holds still during a drag.
        let mut zoom = Zoom::load(ui.ctx(), zoom_id, LIMITS);
        if !response.dragged() {
            zoom.wheel(ui, area, plot);
        }
        zoom.store(ui.ctx(), zoom_id);
        let (a, b) = zoom.window();
        let all = MAX_HARMONICS as f32;
        let bars = Bars {
            plot,
            first: a * all,
            slot: plot.width() / ((b - a) * all),
        };
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(bars_id(&label), bars));

        let mut changed = false;
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());
        // Edits start only on the bars, not on their labels; a drag may then leave them.
        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && plot.contains(origin)
        {
            let at = bars.at(origin);
            let drag = Drag {
                reference: strongest(harmonics),
                last: at,
            };
            changed |= set_levels(harmonics, drag.reference, at, at);
            ui.data_mut(|d| d.insert_temp(drag_id, drag));
        }
        let drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
        if let Some(mut drag) = drag
            && response.dragged()
            && let Some(pos) = pointer
        {
            let at = bars.at(pos);
            changed |= set_levels(harmonics, drag.reference, drag.last, at);
            drag.last = at;
            ui.data_mut(|d| d.insert_temp(drag_id, drag));
        }
        if response.drag_stopped() {
            ui.data_mut(|d| d.remove::<Drag>(drag_id));
        }
        if response.clicked()
            && let Some(pos) = pointer
            && plot.contains(pos)
        {
            let at = bars.at(pos);
            changed |= set_levels(harmonics, strongest(harmonics), at, at);
        }

        // While a drag lasts, 0 dB stays where it began.
        let dragging = drag.filter(|_| response.dragged());
        let reference = dragging.map_or_else(|| strongest(harmonics), |d| d.reference);
        let hot = pointer
            .filter(|&pos| dragging.is_some() || plot.contains(pos))
            .map(|pos| bars.at(pos).0);
        let p = theme::palette(ui.visuals());
        let colour = colour.unwrap_or(p.accent);
        paint(
            &painter,
            &p,
            area,
            &bars,
            harmonics.amps(),
            reference,
            hot,
            colour,
        );
        if let Some(i) = hot
            && !egui::Popup::is_any_open(ui.ctx())
        {
            let amp = harmonics.amps().get(i).copied().unwrap_or(0.0);
            let level = if amp > 0.0 {
                format!("{:.1} dB", 20.0 * (amp / reference).log10())
            } else {
                "silent".to_owned()
            };
            let readout =
                RichText::new(format!("harmonic {} · {level}", i + 1)).font(theme::number_font());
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

/// The amplitude 0 dB stands for: the strongest harmonic's, or 1 while all are silent.
fn strongest(harmonics: &Harmonics) -> f32 {
    let strongest = harmonics.amps().iter().copied().fold(0.0_f32, f32::max);
    if strongest > 0.0 { strongest } else { 1.0 }
}

/// Sets the bars from `from` to `to`, each a bar's place and a level in dB, to the levels
/// on the line between them, `to`'s bar to `to`'s level; a level at the floor silences
/// its bar. Returns whether any amplitude changed.
fn set_levels(
    harmonics: &mut Harmonics,
    reference: f32,
    from: (usize, f32),
    to: (usize, f32),
) -> bool {
    let mut changed = false;
    for i in from.0.min(to.0)..=from.0.max(to.0) {
        let along = if from.0 == to.0 {
            1.0
        } else {
            (i as f32 - from.0 as f32) / (to.0 as f32 - from.0 as f32)
        };
        let db = from.1 + (to.1 - from.1) * along;
        let amp = if db <= FLOOR_DB {
            0.0
        } else {
            reference * 10.0_f32.powf(db / 20.0)
        };
        if harmonics.amps().get(i).copied().unwrap_or(0.0) != amp {
            harmonics
                .set_amp(i, amp)
                .expect("a shown harmonic with a finite level");
            changed = true;
        }
    }
    changed
}

/// Maps between bars and levels and the plot on screen: `first` is the place, from 0,
/// at the plot's left edge, fractional while scrolled part of the way, and `slot` the
/// width of a bar's place.
#[derive(Clone, Copy, Debug)]
struct Bars {
    plot: Rect,
    first: f32,
    slot: f32,
}

impl Bars {
    /// The left edge of the bar of the harmonic at place `i`.
    fn left(&self, i: usize) -> f32 {
        self.plot.left() + self.slot * (i as f32 - self.first)
    }

    fn y(&self, db: f32) -> f32 {
        self.plot.top() + db / FLOOR_DB * self.plot.height()
    }

    /// The places of the bars in view, even in part.
    fn shown(&self) -> std::ops::RangeInclusive<usize> {
        let last = (self.first + self.plot.width() / self.slot).ceil() - 1.0;
        let first = self.first.floor() as usize;
        first..=(last.max(self.first.floor()) as usize).min(MAX_HARMONICS - 1)
    }

    /// The shown bar under `pos`, the nearest one beside the plot, and the level there,
    /// from 0 dB down to the floor.
    fn at(&self, pos: Pos2) -> (usize, f32) {
        let shown = self.shown();
        let place = (self.first + (pos.x - self.plot.left()) / self.slot).floor();
        let i = place.clamp(*shown.start() as f32, *shown.end() as f32) as usize;
        let db = ((pos.y - self.plot.top()) / self.plot.height() * FLOOR_DB).clamp(FLOOR_DB, 0.0);
        (i, db)
    }
}

/// Where the editor labelled `label` keeps its last view, for tests.
#[cfg(test)]
fn bars_id(label: &str) -> Id {
    Id::unique(("harmonic bars view", label))
}

/// Where the top of the bar of harmonic `harmonic` (1 first) at `db` is drawn now in the
/// editor labelled `label`, zoom included; lets tests aim at a bar.
#[cfg(test)]
pub(crate) fn bar_pos(ctx: &egui::Context, label: &str, harmonic: usize, db: f32) -> Pos2 {
    let bars: Bars = ctx
        .data(|d| d.get_temp(bars_id(label)))
        .unwrap_or_else(|| panic!("no harmonic bars labelled {label} were shown"));
    pos2(bars.left(harmonic - 1) + 0.5 * bars.slot, bars.y(db))
}

/// The area, its grid and labels, then a bar per shown harmonic from the floor to its
/// level, the one under the pointer in full colour.
#[expect(clippy::too_many_arguments)]
fn paint(
    painter: &Painter,
    p: &Palette,
    area: Rect,
    bars: &Bars,
    amps: &[f32],
    reference: f32,
    hot: Option<usize>,
    colour: Color32,
) {
    let plot = bars.plot;
    let small = FontId::proportional(SMALL_SIZE);
    canvas::area(painter, p, area);
    for db in GRID_DB {
        let y = bars.y(db);
        painter.hline(plot.x_range(), y, (1.0, canvas::grid(p)));
        painter.text(
            pos2(area.left() + 8.0, y),
            Align2::LEFT_CENTER,
            format!("{db:.0}"),
            small.clone(),
            p.muted,
        );
    }
    let inside = area.shrink(1.0);
    let clipped = painter
        .with_clip_rect(Rect::from_x_y_ranges(plot.x_range(), inside.y_range()).intersect(inside));
    let slot = bars.slot;
    // Every so many harmonics numbered, so the numbers have room.
    let every = [1, 2, 4, 8, 16, 32, 64, 128]
        .into_iter()
        .find(|&n| n as f32 * slot >= LABEL_ROOM)
        .unwrap_or(256);
    let (body, cap) = (canvas::soft_bg(p, colour, 0.35), colour);
    for i in bars.shown() {
        let left = bars.left(i) + slot * 0.15;
        let centre = bars.left(i) + slot * 0.5;
        let harmonic = i + 1;
        if harmonic == 1 || harmonic % every == 0 {
            clipped.text(
                pos2(centre, area.bottom() - 12.0),
                Align2::CENTER_CENTER,
                harmonic.to_string(),
                small.clone(),
                p.muted,
            );
        }
        let amp = amps.get(i).copied().unwrap_or(0.0);
        if amp <= 0.0 {
            continue;
        }
        // A bar below the floor still shows as a sliver, unlike a silent one.
        let db = 20.0 * (amp / reference).log10();
        let top = bars.y(db.max(FLOOR_DB)).min(plot.bottom() - 1.5);
        let right = left + (slot * 0.7).max(1.0);
        let bar = Rect::from_min_max(pos2(left, top), pos2(right, plot.bottom()));
        let fill = if hot == Some(i) { cap } else { body };
        clipped.rect_filled(bar, 1.0, fill);
        clipped.rect_filled(
            Rect::from_min_max(bar.min, pos2(right, (top + 2.0).min(plot.bottom()))),
            0.0,
            cap,
        );
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::actions::rest_on;
    use crate::widgets::curve_editor::zoom_controls;

    struct State {
        harmonics: Harmonics,
    }

    fn zoom_id() -> Id {
        Id::unique("bars zoom")
    }

    /// A harness showing the bars of `amps`, at phases 0.5 apart, under their zoom
    /// controls.
    fn harness(amps: &[f32]) -> Harness<'static, State> {
        let phases = (0..amps.len()).map(|i| 0.5 * i as f32).collect();
        let mut harness = Harness::builder()
            .with_size(vec2(900.0, 320.0))
            .with_step_dt(1.0 / 60.0)
            // The theme's tooltips fade in over 150 ms, about ten frames.
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    zoom_controls(ui, ui.max_rect().right_top(), zoom_id());
                    ui.add_space(36.0);
                    HarmonicBars::new("bars", &mut state.harmonics)
                        .label("Bars")
                        .zoom(zoom_id())
                        .show(ui);
                }),
                State {
                    harmonics: Harmonics::new(amps.to_vec(), phases).unwrap(),
                },
            );
        harness.run();
        harness
    }

    /// Where the top of harmonic `harmonic`'s bar at `db` is.
    fn at(h: &Harness<'_, State>, harmonic: usize, db: f32) -> Pos2 {
        bar_pos(&h.ctx, "Bars", harmonic, db)
    }

    /// Whether harmonic `harmonic`'s bar is in view.
    fn in_view(h: &Harness<'_, State>, harmonic: usize) -> bool {
        let bars: Bars = h.ctx.data(|d| d.get_temp(bars_id("Bars"))).unwrap();
        bars.plot.x_range().contains(at(h, harmonic, 0.0).x)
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

    /// Turns the wheel `notches` times by `delta` with the pointer at `pos`, and lets the
    /// smooth scrolling settle.
    fn wheel(
        h: &mut Harness<'_, State>,
        pos: Pos2,
        delta: Vec2,
        modifiers: Modifiers,
        notches: usize,
    ) {
        h.hover_at(pos);
        h.run();
        for _ in 0..notches {
            h.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers,
            });
        }
        // Smooth scrolling eases in over about 20 frames.
        h.run_steps(30);
    }

    /// Harmonic `harmonic`'s level in dB against `reference`.
    fn level(h: &Harness<'_, State>, harmonic: usize, reference: f32) -> f32 {
        20.0 * (h.state().harmonics.amps()[harmonic - 1] / reference).log10()
    }

    #[test]
    fn dragging_a_bar_sets_its_level_and_keeps_every_phase() {
        let mut h = harness(&[1.0, 0.5, 0.25, 0.125]);
        let phases = h.state().harmonics.phases().to_vec();
        let (from, to) = (at(&h, 3, -12.0), at(&h, 3, -30.0));
        drag(&mut h, from, to);
        assert!(
            (level(&h, 3, 1.0) + 30.0).abs() < 0.5,
            "{:?}",
            h.state().harmonics
        );
        assert_eq!(h.state().harmonics.amps()[..2], [1.0, 0.5]);
        assert_eq!(h.state().harmonics.amps()[3], 0.125);
        assert_eq!(h.state().harmonics.phases(), phases);
        // A readout by the pointer names the harmonic and its level.
        h.hover_at(at(&h, 2, -20.0));
        h.run();
        h.get_by_label("harmonic 2 · -6.0 dB");
        // Down to the floor, it falls silent.
        let (from, to) = (at(&h, 3, -30.0), at(&h, 3, FLOOR_DB) + vec2(0.0, 4.0));
        drag(&mut h, from, to);
        assert_eq!(h.state().harmonics.amps()[2], 0.0);
    }

    #[test]
    fn a_sweep_across_the_bars_sets_each_one_it_passes() {
        let mut h = harness(&[1.0; 8]);
        // From harmonic 2 at -10 dB to harmonic 6 at -30 dB: a line down 5 dB a bar.
        let (from, to) = (at(&h, 2, -10.0), at(&h, 6, -30.0));
        drag(&mut h, from, to);
        for (harmonic, want) in [(2, -10.0), (3, -15.0), (4, -20.0), (5, -25.0), (6, -30.0)] {
            let got = level(&h, harmonic, 1.0);
            assert!((got - want).abs() < 0.5, "harmonic {harmonic}: {got} dB");
        }
        for harmonic in [1, 7, 8] {
            assert_eq!(level(&h, harmonic, 1.0), 0.0, "harmonic {harmonic}");
        }
    }

    #[test]
    fn the_wheel_reaches_the_last_harmonics_which_can_then_be_set() {
        let mut h = harness(&[1.0, 0.5]);
        assert!(in_view(&h, 1) && in_view(&h, SHOWN) && !in_view(&h, SHOWN + 1));
        let pos = at(&h, 30, -20.0);
        wheel(&mut h, pos, vec2(0.0, -200.0), Modifiers::NONE, 40);
        assert!(
            in_view(&h, MAX_HARMONICS) && !in_view(&h, MAX_HARMONICS - SHOWN),
            "the wheel stops at the end"
        );
        // Harmonic 512, past the keyframe's two: the harmonics between join it, silent.
        let (from, to) = (at(&h, 512, -10.0), at(&h, 512, -20.0));
        drag(&mut h, from, to);
        let harmonics = &h.state().harmonics;
        assert_eq!(harmonics.amps().len(), MAX_HARMONICS);
        assert!((level(&h, 512, 1.0) + 20.0).abs() < 0.5);
        assert!(harmonics.amps()[2..511].iter().all(|&a| a == 0.0));
        assert_eq!(harmonics.phases()[..2], [0.0, 0.5]);
    }

    #[test]
    fn ctrl_wheel_zooms_out_to_all_512_and_in_to_8() {
        let mut h = harness(&[1.0, 0.5]);
        h.get_by_label("100 %");
        let pos = at(&h, 10, -20.0);
        wheel(&mut h, pos, vec2(0.0, -200.0), Modifiers::CTRL, 10);
        h.get_by_label("12.5 %");
        assert!(in_view(&h, 1) && in_view(&h, MAX_HARMONICS));
        rest_on(&mut h, "Zoom out on the curve");
        h.get_by_label("Zoomed out as far as it goes");

        let pos = at(&h, 10, -20.0);
        wheel(&mut h, pos, vec2(0.0, 200.0), Modifiers::CTRL, 10);
        h.get_by_label("800 %");
        assert!(
            in_view(&h, 10),
            "the harmonic under the pointer stays in view"
        );
        let shown = (1..=MAX_HARMONICS).filter(|&n| in_view(&h, n)).count();
        assert!((FEWEST..=FEWEST + 1).contains(&shown), "{shown} shown");

        // Fit shows harmonics 1 to 64 again.
        h.get_by_role_and_label(Role::Button, "Fit").click();
        h.run();
        h.get_by_label("100 %");
        assert!(in_view(&h, 1) && in_view(&h, SHOWN) && !in_view(&h, SHOWN + 1));
        assert!(
            h.get_by_role_and_label(Role::Button, "Fit")
                .accesskit_node()
                .is_disabled()
        );
    }

    #[test]
    fn a_bar_can_be_set_after_zooming_in_and_scrolling() {
        let mut h = harness(&[1.0; 40]);
        let pos = at(&h, 20, -20.0);
        wheel(&mut h, pos, vec2(0.0, 150.0), Modifiers::CTRL, 2);
        wheel(&mut h, pos, vec2(0.0, -200.0), Modifiers::NONE, 1);
        assert!(!in_view(&h, 1), "scrolled away from the start");
        let (from, to) = (at(&h, 25, -10.0), at(&h, 25, -30.0));
        drag(&mut h, from, to);
        assert!((level(&h, 25, 1.0) + 30.0).abs() < 0.5);
        for harmonic in (1..=40).filter(|&n| n != 25) {
            assert_eq!(level(&h, harmonic, 1.0), 0.0, "harmonic {harmonic}");
        }
    }

    #[test]
    fn clicks_and_drags_in_the_label_margins_change_nothing() {
        let amps = [1.0, 0.5, 0.25, 0.125];
        let mut h = harness(&amps);
        let bars: Bars = h.ctx.data(|d| d.get_temp(bars_id("Bars"))).unwrap();
        // On harmonic 3's number under the bars, and on the level labels left of them,
        // each dragged along its margin.
        let number = pos2(at(&h, 3, 0.0).x, bars.plot.bottom() + 12.0);
        let label = pos2(bars.plot.left() - 18.0, bars.plot.center().y);
        for (pos, along) in [(number, vec2(40.0, 0.0)), (label, vec2(0.0, 40.0))] {
            h.hover_at(pos);
            h.run();
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            h.run();
            assert_eq!(h.state().harmonics.amps(), amps, "a click at {pos:?}");
            drag(&mut h, pos, pos + along);
            assert_eq!(h.state().harmonics.amps(), amps, "a drag from {pos:?}");
        }
        // A drag begun on the bars may still leave them.
        let (from, to) = (at(&h, 3, -20.0), number);
        drag(&mut h, from, to);
        assert_eq!(h.state().harmonics.amps()[2], 0.0, "taken to the floor");
    }
}
