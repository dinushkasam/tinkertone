//! The Sound view's noise bands (MVP design §2.9): up to eight filtered noises, each drawn
//! as its filter's response times its gain on a log-frequency axis, over their total.
//!
//! - Drag a band's handle: left and right set its frequency, up and down its level.
//! - The wheel over a band, or anywhere over the plot for the selected band, sets its Q.
//! - Double-click to add a band there; right-click a band for its filter, its own level
//!   envelope, or to delete it.
//! - Hovering or dragging shows a live readout of the band's frequency, Q and level.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke,
    Tooltip, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use synth_core::curve::{Curve, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    FilterMode, MAX_NOISE_BANDS, MAX_NOISE_GAIN, NoiseBand, NoiseFilter, NoiseLayer, Q_RANGE,
};

use crate::actions::{self, Action};
use crate::theme::{self, Palette, SMALL_SIZE};
use crate::widgets::canvas;
use crate::widgets::partials_editor::level_text;

/// The level at the bottom of the plot, in dB. A band taken down to it is silent.
pub const FLOOR_DB: f32 = -48.0;
/// The level at the top of the plot, in dB: room for the highest gain, +24 dB, and for
/// resonant peaks over it.
const TOP_DB: f32 = 30.0;
/// The frequencies the plot shows, Hz, and those with a grid line and a label.
const LOW_HZ: f32 = 30.0;
const HIGH_HZ: f32 = 20_000.0;
const GRID_HZ: [(f32, &str); 3] = [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")];
/// Straight pieces a response is drawn with.
const STEPS: usize = 120;
/// The Q a double-click's band starts with.
const NEW_Q: f32 = 1.0;
/// Wheel travel, in points, that doubles Q.
const WHEEL_PER_OCTAVE: f32 = 200.0;
/// Pointer distance, in points, within which a handle can be grabbed.
const GRAB_RADIUS: f32 = 9.0;
const POINT_RADIUS: f32 = 3.5;
/// The filters a band's menu offers: each with its name and help.
const MODES: [(FilterMode, &str, &str); 3] = [
    (
        FilterMode::LowPass,
        "Low-pass",
        "Keeps the noise below the band's frequency.",
    ),
    (
        FilterMode::BandPass,
        "Band-pass",
        "Keeps the noise around the band's frequency; Q sets how narrow.",
    ),
    (
        FilterMode::HighPass,
        "High-pass",
        "Keeps the noise above the band's frequency.",
    ),
];
/// How to use the plot, for the status bar while the pointer is over it.
const HINT: &str = "Drag a band to set its frequency and level · the wheel sets its Q · \
                    double-click to add a band · right-click for its filter";

/// The noise layer switching noise on adds: one band-pass band at 2 kHz, Q 1, at a level
/// held at 0.3 while the key is down and released over 100 ms.
pub fn default_noise() -> NoiseLayer {
    let curve = Curve::new(
        vec![
            Point::new(0.0, 0.3),
            Point::new(0.1, 0.3),
            Point::new(0.2, 0.0),
        ],
        vec![Interp::Linear, Interp::Linear],
    )
    .expect("a valid curve");
    NoiseLayer::single(
        Envelope::new(curve, Some(Sustain::Point(1))).expect("a valid envelope"),
        NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 2_000.0,
            q: 1.0,
        },
    )
}

/// The gain, linear, of a state-variable filter set to `mode`, `cutoff_hz` and `q` at
/// `freq_hz`: the analogue response the engine's filter is built on, its band-pass
/// scaled to 1 at the cutoff as the engine's is. The engine's digital filter differs from
/// it only near half the sample rate.
pub fn filter_gain(mode: FilterMode, cutoff_hz: f32, q: f32, freq_hz: f32) -> f32 {
    let x = freq_hz / cutoff_hz;
    let across = ((1.0 - x * x).powi(2) + (x / q).powi(2)).sqrt();
    let along = match mode {
        FilterMode::LowPass => 1.0,
        FilterMode::BandPass => x / q,
        FilterMode::HighPass => x * x,
    };
    along / across
}

/// What the noise plot did in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoisePlotOutput {
    /// Whether the noise changed.
    pub changed: bool,
    /// Whether the wheel changed a band's Q. Smooth scrolling spreads one turn of the
    /// wheel over many frames, so while it does the turn is a gesture under way, one undo
    /// step.
    pub wheeling: bool,
}

/// The noise plot at `rect`: each band's response, the `selected` one in the accent and
/// the others in `colour`, over the bands' total. Says whether the noise changed, and
/// whether by the wheel; `selected` stays a band's place (0 without noise).
pub fn noise_plot(
    ui: &mut Ui,
    rect: Rect,
    noise: &mut Option<NoiseLayer>,
    selected: &mut usize,
    colour: Color32,
) -> NoisePlotOutput {
    let id = ui.scope_id().with("noise plot");
    super::unpressable(ui, id);
    let response = ui.interact(rect, id, Sense::click_and_drag());
    actions::status_hint(&response, HINT);
    keep_valid(noise, selected);
    super::arrows_select(ui, &response, selected, bands(noise).len());
    let view = View::new(rect);
    let mut changed = false;
    let mut wheeling = false;
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());

    // Dragging a band; the pointer keeps its place on the handle.
    let drag_id = id.with("drag");
    let mut drag: Option<(usize, Vec2)> = ui.data(|d| d.get_temp(drag_id));
    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        && let Some(i) = hit(bands(noise), &view, origin)
    {
        *selected = i;
        let started = (i, view.handle(&bands(noise)[i]) - origin);
        ui.data_mut(|d| d.insert_temp(drag_id, started));
        drag = Some(started);
    }
    if let Some((i, offset)) = drag
        && response.dragged()
        && response.drag_delta() != Vec2::ZERO
        && let Some(pos) = pointer
        && let Some(layer) = noise
        && let Some(band) = layer.bands_mut().get_mut(i)
    {
        let at = pos + offset;
        let old = (band.filter, band.gain);
        band.filter.cutoff_hz = view.hz_at(at.x);
        band.gain = view.gain_at(at.y);
        changed |= (band.filter, band.gain) != old;
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<(usize, Vec2)>(drag_id));
    }
    let dragging = drag.filter(|_| response.dragged()).map(|(i, _)| i);

    if response.clicked()
        && let Some(pos) = pointer
        && let Some(i) = hit(bands(noise), &view, pos)
    {
        *selected = i;
    }
    // A double-click adds a band only on the plot, not on its labels.
    if response.double_clicked()
        && let Some(pos) = pointer
        && view.plot.contains(pos)
        && handle_at(bands(noise), &view, pos).is_none()
    {
        changed |= add(noise, selected, &view, pos);
    }

    // The wheel sets the Q of the band under the pointer, or else the selected band's,
    // and takes the scroll for itself, so the view stays put.
    if response.contains_pointer()
        && let Some(layer) = noise
    {
        let scroll = ui.input(|i| i.smooth_scroll_delta);
        if scroll != Vec2::ZERO {
            let i = response
                .hover_pos()
                .and_then(|pos| hit(layer.bands(), &view, pos))
                .unwrap_or(*selected);
            if let Some(band) = layer.bands_mut().get_mut(i) {
                let turn = (scroll.x + scroll.y) / WHEEL_PER_OCTAVE;
                let q = (band.filter.q * turn.exp2()).clamp(*Q_RANGE.start(), *Q_RANGE.end());
                wheeling |= q != band.filter.q;
                changed |= wheeling;
                band.filter.q = q;
                *selected = i;
            }
            ui.ctx()
                .input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        }
    }

    // Right-click: the band's menu.
    let menu_id = id.with("menu");
    if response.secondary_clicked()
        && let Some(pos) = pointer
    {
        let target = hit(bands(noise), &view, pos);
        if let Some(i) = target {
            *selected = i;
        }
        ui.data_mut(|d| d.insert_temp(menu_id, target));
    }
    response.context_menu(|ui| {
        let target: Option<usize> = ui.data(|d| d.get_temp(menu_id)).flatten();
        match target.filter(|&i| i < bands(noise).len()) {
            Some(i) => changed |= band_menu(ui, noise, selected, i),
            None => ui.close(),
        }
    });
    keep_valid(noise, selected);

    let shown = bands(noise);
    let hot = dragging.or_else(|| {
        response
            .hover_pos()
            .and_then(|pos| handle_at(shown, &view, pos))
    });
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

    // The live readout: the band dragged or under the pointer, else where the pointer is
    // over the plot.
    let readout =
        match dragging.or_else(|| response.hover_pos().and_then(|pos| hit(shown, &view, pos))) {
            Some(i) => {
                let band = &shown[i];
                Some(format!(
                    "{} · Q {:.1} · {}",
                    hz_text(band.filter.cutoff_hz),
                    band.filter.q,
                    level_text(band.gain, FLOOR_DB)
                ))
            }
            None => response
                .hover_pos()
                .filter(|&pos| view.plot.contains(pos))
                .map(|pos| {
                    format!(
                        "{} · {}",
                        hz_text(view.hz_at(pos.x)),
                        level_text(view.gain_at(pos.y), FLOOR_DB)
                    )
                }),
        };
    if let Some(text) = readout
        && !egui::Popup::is_any_open(ui.ctx())
    {
        let text = RichText::new(text).font(theme::number_font());
        Tooltip::for_widget(&response)
            .at_pointer()
            .gap(12.0)
            .show(|ui| ui.label(text));
    }

    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Noise bands"));
    NoisePlotOutput { changed, wheeling }
}

/// Band `i`'s menu: its filter, its own level envelope, and Delete band. Returns whether
/// the noise changed.
fn band_menu(ui: &mut Ui, noise: &mut Option<NoiseLayer>, selected: &mut usize, i: usize) -> bool {
    let Some(layer) = noise else {
        return false;
    };
    let current = layer.bands()[i].filter.mode;
    for (mode, name, help) in MODES {
        let radio = ui.radio(current == mode, name);
        if actions::describe(radio, name, help, Ok(())).clicked() {
            ui.close();
            layer.bands_mut()[i].filter.mode = mode;
            return mode != current;
        }
    }
    ui.separator();
    let mut own = layer.bands()[i].level.is_some();
    let name = "Own level";
    let help = "Gives the band a level envelope of its own, scaling its gain over the note, \
                so the noise's colour can change as the note goes on; off, the band plays \
                at its gain throughout.";
    let checkbox = ui.checkbox(&mut own, name);
    if actions::describe(checkbox, name, help, Ok(())).clicked() {
        ui.close();
        let end = layer.level.curve().points().last().map_or(1.0, |p| p.x);
        layer.bands_mut()[i].level = own.then(|| held_at_one(end));
        return true;
    }
    ui.separator();
    if actions::menu_item(ui, Action::DeleteNoiseBand, Ok(())) {
        ui.close();
        return delete(noise, selected, i);
    }
    false
}

/// A level envelope at 1 from 0 to `end` seconds: a band's own level as it starts.
fn held_at_one(end: f32) -> Envelope {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(end.max(0.01), 1.0)],
        vec![Interp::Linear],
    )
    .expect("a valid curve");
    Envelope::new(curve, None).expect("no sustain")
}

/// Maps between frequencies and levels and the plot on screen.
struct View {
    plot: Rect,
}

impl View {
    fn new(area: Rect) -> Self {
        Self {
            plot: Rect::from_min_max(area.min + vec2(8.0, 18.0), area.max - vec2(8.0, 22.0)),
        }
    }

    fn x(&self, hz: f32) -> f32 {
        let t = (hz / LOW_HZ).log10() / (HIGH_HZ / LOW_HZ).log10();
        self.plot.left() + t * self.plot.width()
    }

    /// The frequency at `x`, within the plot.
    fn hz_at(&self, x: f32) -> f32 {
        let t = ((x - self.plot.left()) / self.plot.width()).clamp(0.0, 1.0);
        (LOW_HZ * (HIGH_HZ / LOW_HZ).powf(t)).clamp(LOW_HZ, HIGH_HZ)
    }

    fn y(&self, gain: f32) -> f32 {
        let db = (20.0 * gain.log10()).clamp(FLOOR_DB, TOP_DB);
        self.plot.bottom() - (db - FLOOR_DB) / (TOP_DB - FLOOR_DB) * self.plot.height()
    }

    /// The gain at `y`: silent at the floor or below it, at most [`MAX_NOISE_GAIN`].
    fn gain_at(&self, y: f32) -> f32 {
        let db = FLOOR_DB + (self.plot.bottom() - y) / self.plot.height() * (TOP_DB - FLOOR_DB);
        if db <= FLOOR_DB {
            0.0
        } else {
            10.0_f32.powf(db / 20.0).min(MAX_NOISE_GAIN)
        }
    }

    /// `band`'s handle: at its cutoff (kept inside the plot) and its gain.
    fn handle(&self, band: &NoiseBand) -> Pos2 {
        let x = self
            .x(band.filter.cutoff_hz)
            .clamp(self.plot.left(), self.plot.right());
        pos2(x, self.y(band.gain))
    }

    /// `band`'s gain at `hz`, filtered.
    fn response(band: &NoiseBand, hz: f32) -> f32 {
        let f = band.filter;
        band.gain * filter_gain(f.mode, f.cutoff_hz, f.q, hz)
    }

    /// The points of a line across the plot, `gain` giving each frequency's gain.
    fn line(&self, gain: impl Fn(f32) -> f32) -> Vec<Pos2> {
        (0..=STEPS)
            .map(|s| {
                let x = self.plot.left() + self.plot.width() * s as f32 / STEPS as f32;
                pos2(x, self.y(gain(self.hz_at(x))))
            })
            .collect()
    }
}

/// Where `hz` at gain `gain` is drawn in a plot at `area`; lets tests aim at a band's
/// handle or at a free place.
#[cfg(test)]
pub(crate) fn plot_pos(area: Rect, hz: f32, gain: f32) -> Pos2 {
    let view = View::new(area);
    pos2(view.x(hz), view.y(gain))
}

/// The bands, or none.
fn bands(noise: &Option<NoiseLayer>) -> &[NoiseBand] {
    noise.as_ref().map_or(&[][..], |n| n.bands())
}

/// Keeps `selected` a band's place, or 0 without noise.
fn keep_valid(noise: &Option<NoiseLayer>, selected: &mut usize) {
    *selected = (*selected).min(bands(noise).len().saturating_sub(1));
}

/// The band whose handle is nearest `pos`, within reach.
fn handle_at(bands: &[NoiseBand], view: &View, pos: Pos2) -> Option<usize> {
    bands
        .iter()
        .enumerate()
        .map(|(i, band)| (i, view.handle(band).distance(pos)))
        .filter(|&(_, d)| d <= GRAB_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The band under `pos`: its handle, else the band whose response is nearest above it.
fn hit(bands: &[NoiseBand], view: &View, pos: Pos2) -> Option<usize> {
    handle_at(bands, view, pos).or_else(|| {
        if !view.plot.contains(pos) {
            return None;
        }
        let hz = view.hz_at(pos.x);
        bands
            .iter()
            .enumerate()
            .filter_map(|(i, band)| {
                let top = view.y(View::response(band, hz));
                (top <= pos.y && top < view.plot.bottom() - 1.0).then_some((i, pos.y - top))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    })
}

/// Adds a band-pass band at `pos`, creating the noise when there is none, and selects
/// it; returns whether it was added (not past [`MAX_NOISE_BANDS`]).
fn add(noise: &mut Option<NoiseLayer>, selected: &mut usize, view: &View, pos: Pos2) -> bool {
    let band = NoiseBand {
        filter: NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: view.hz_at(pos.x),
            q: NEW_Q,
        },
        gain: view.gain_at(pos.y),
        level: None,
    };
    match noise {
        Some(layer) if layer.bands().len() < MAX_NOISE_BANDS => match layer.push_band(band) {
            Ok(i) => {
                *selected = i;
                true
            }
            Err(_) => false,
        },
        Some(_) => false,
        None => match NoiseLayer::new(default_noise().level, vec![band]) {
            Ok(created) => {
                *noise = Some(created);
                *selected = 0;
                true
            }
            Err(_) => false,
        },
    }
}

/// Deletes band `i`; the only one takes the noise with it.
fn delete(noise: &mut Option<NoiseLayer>, selected: &mut usize, i: usize) -> bool {
    let Some(layer) = noise else {
        return false;
    };
    if layer.bands().len() == 1 {
        *noise = None;
        *selected = 0;
        return true;
    }
    let removed = layer.remove_band(i);
    if removed && *selected > i {
        *selected -= 1;
    }
    keep_valid(noise, selected);
    removed
}

/// A frequency as the readout shows it: `450 Hz`, `2.0 kHz`.
fn hz_text(hz: f32) -> String {
    if hz < 1_000.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{:.1} kHz", hz / 1_000.0)
    }
}

/// The area, the frequency grid with its labels, the bands' total faintly, then each
/// band's response with its handle and number, the selected one last and in the accent.
#[expect(
    clippy::too_many_arguments,
    reason = "the plot's state, each used once"
)]
fn paint(
    painter: &Painter,
    p: &Palette,
    area: Rect,
    view: &View,
    bands: &[NoiseBand],
    selected: usize,
    hot: Option<usize>,
    colour: Color32,
) {
    canvas::area(painter, p, area);
    let plot = view.plot;
    for (hz, label) in GRID_HZ {
        let x = view.x(hz);
        painter.vline(x, plot.y_range(), Stroke::new(1.0, canvas::grid(p)));
        painter.text(
            pos2(x, area.bottom() - 11.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
    }
    if bands.is_empty() {
        return;
    }
    // Each band has a noise of its own, so their powers add.
    let total = view.line(|hz| {
        bands
            .iter()
            .map(|b| View::response(b, hz).powi(2))
            .sum::<f32>()
            .sqrt()
    });
    canvas::curve(
        painter,
        &total,
        Some(plot.bottom()),
        theme::mix(p.background, p.muted, 0.35),
        theme::mix(p.background, p.muted, 0.12),
    );
    let order = (0..bands.len())
        .filter(|&i| i != selected)
        .chain((selected < bands.len()).then_some(selected));
    for i in order {
        let band = &bands[i];
        let c = if i == selected { p.accent } else { colour };
        let line = view.line(|hz| View::response(band, hz));
        canvas::curve(
            painter,
            &line,
            Some(plot.bottom()),
            c,
            canvas::soft_bg(p, c, 0.12),
        );
        let handle = view.handle(band);
        if hot == Some(i) {
            canvas::hot_point(painter, p, handle);
        } else {
            canvas::point(painter, p, handle, POINT_RADIUS, c);
        }
        painter.text(
            handle + vec2(0.0, -10.0),
            Align2::CENTER_BOTTOM,
            (i + 1).to_string(),
            FontId::proportional(SMALL_SIZE),
            if i == selected { p.text } else { p.muted },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_1_SQRT_2;

    use eframe::egui::{
        Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase,
    };
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use synth_core::instrument::Sound;

    use super::*;

    struct State {
        sound: Sound,
        selected: usize,
        plot: Rect,
        changes: usize,
    }

    /// A harness showing the plot for a sound with `noise`.
    fn harness(noise: Option<NoiseLayer>) -> Harness<'static, State> {
        let mut sound = Sound::init();
        sound.noise = noise;
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 260.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, state: &mut State| {
                    let full = ui.max_rect();
                    let plot = Rect::from_min_size(full.min, vec2(full.width(), 200.0));
                    let colour = Color32::from_rgb(80, 160, 120);
                    let out = noise_plot(
                        ui,
                        plot,
                        &mut state.sound.noise,
                        &mut state.selected,
                        colour,
                    );
                    state.changes += usize::from(out.changed);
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

    fn band(mode: FilterMode, cutoff_hz: f32, gain: f32) -> NoiseBand {
        NoiseBand {
            filter: NoiseFilter {
                mode,
                cutoff_hz,
                q: 1.0,
            },
            gain,
            level: None,
        }
    }

    fn layer(bands: Vec<NoiseBand>) -> Option<NoiseLayer> {
        Some(NoiseLayer::new(default_noise().level, bands).unwrap())
    }

    fn shown(h: &Harness<'_, State>) -> Vec<NoiseBand> {
        bands(&h.state().sound.noise).to_vec()
    }

    /// Where `hz` at `db` dB is on the plot.
    fn at(h: &Harness<'_, State>, hz: f32, db: f32) -> Pos2 {
        plot_pos(h.state().plot, hz, 10.0_f32.powf(db / 20.0))
    }

    fn assert_valid(h: &Harness<'_, State>) {
        let state = h.state();
        state.sound.check().unwrap();
        assert!(state.selected < shown(h).len().max(1));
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

    fn wheel(h: &mut Harness<'_, State>, pos: Pos2, delta: f32, turns: usize) {
        h.hover_at(pos);
        h.run();
        for _ in 0..turns {
            h.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, delta),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            });
        }
        // Smooth scrolling eases in over about 20 frames.
        h.run_steps(30);
    }

    fn close(a: f32, b: f32, within: f32) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn the_filter_gain_follows_the_engines_state_variable_filter() {
        let db = |g: f32| 20.0 * g.log10();
        let q = FRAC_1_SQRT_2;
        // At Q 0.707 the low- and high-pass are 3 dB down at the cutoff.
        for mode in [FilterMode::LowPass, FilterMode::HighPass] {
            let at_cutoff = db(filter_gain(mode, 1_000.0, q, 1_000.0));
            assert!(close(at_cutoff, -3.01, 0.01), "{mode:?}: {at_cutoff}");
        }
        // They fall 12 dB an octave: 40 dB a decade away.
        assert!(close(
            db(filter_gain(FilterMode::LowPass, 1_000.0, q, 10_000.0)),
            -40.0,
            0.1
        ));
        assert!(close(
            db(filter_gain(FilterMode::HighPass, 5_000.0, q, 500.0)),
            -40.0,
            0.1
        ));
        // They pass what they keep.
        assert!(close(
            filter_gain(FilterMode::LowPass, 5_000.0, q, 50.0),
            1.0,
            1e-3
        ));
        assert!(close(
            filter_gain(FilterMode::HighPass, 500.0, q, 15_000.0),
            1.0,
            1e-3
        ));
        // The band-pass peaks at 1 at its cutoff whatever its Q, and Q narrows it.
        for q in [0.1, 0.707, 1.0, 5.0, 20.0] {
            let peak = filter_gain(FilterMode::BandPass, 2_000.0, q, 2_000.0);
            assert!(close(peak, 1.0, 1e-6), "Q {q}: {peak}");
            for hz in [100.0, 1_000.0, 1_900.0, 2_100.0, 8_000.0] {
                assert!(filter_gain(FilterMode::BandPass, 2_000.0, q, hz) < peak);
            }
        }
        let wide = filter_gain(FilterMode::BandPass, 2_000.0, 1.0, 4_000.0);
        let narrow = filter_gain(FilterMode::BandPass, 2_000.0, 5.0, 4_000.0);
        assert!(narrow < wide);
        // A 2 kHz band-pass at Q 0.707 takes 150 Hz down by more than 15 dB.
        assert!(db(filter_gain(FilterMode::BandPass, 2_000.0, q, 150.0)) < -15.0);
        // Resonance: above 0.707, the low-pass peaks at Q at the cutoff.
        assert!(close(
            filter_gain(FilterMode::LowPass, 1_000.0, 10.0, 1_000.0),
            10.0,
            1e-4
        ));
    }

    #[test]
    fn double_clicks_add_bands_creating_the_noise_up_to_eight() {
        let mut h = harness(None);
        let pos = at(&h, 500.0, -12.0);
        double_click(&mut h, pos);
        let added = shown(&h);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].filter.mode, FilterMode::BandPass);
        assert!(close(added[0].filter.cutoff_hz, 500.0, 5.0), "{added:?}");
        assert!(close(added[0].gain, 10.0_f32.powf(-0.6), 0.01), "{added:?}");
        assert_eq!(
            h.state().sound.noise.as_ref().unwrap().level,
            default_noise().level
        );
        assert_valid(&h);

        for hz in [100.0, 200.0, 1_000.0, 2_000.0, 3_000.0, 6_000.0, 10_000.0] {
            let pos = at(&h, hz, -30.0);
            double_click(&mut h, pos);
            assert_valid(&h);
        }
        assert_eq!(shown(&h).len(), MAX_NOISE_BANDS);
        assert_eq!(h.state().selected, MAX_NOISE_BANDS - 1);

        // A ninth is refused.
        let changes = h.state().changes;
        let pos = at(&h, 50.0, -40.0);
        double_click(&mut h, pos);
        assert_eq!(shown(&h).len(), MAX_NOISE_BANDS);
        assert_eq!(h.state().changes, changes);
    }

    #[test]
    fn a_double_click_on_the_labels_around_the_plot_adds_nothing() {
        let mut h = harness(None);
        let area = h.state().plot;
        // On the frequency labels under the plot, and in the padding above it.
        let under = pos2(at(&h, 500.0, -12.0).x, area.bottom() - 6.0);
        let above = pos2(at(&h, 3_000.0, -12.0).x, area.top() + 6.0);
        for pos in [under, above] {
            double_click(&mut h, pos);
            assert!(h.state().sound.noise.is_none(), "at {pos:?}");
            assert_eq!(h.state().changes, 0);
        }
    }

    #[test]
    fn dragging_a_handle_sets_the_bands_frequency_and_level() {
        let mut h = harness(Some(default_noise()));
        let (from, to) = (at(&h, 2_000.0, 0.0), at(&h, 500.0, -12.0));
        drag(&mut h, from, to);
        let moved = shown(&h)[0].clone();
        assert!(close(moved.filter.cutoff_hz, 500.0, 2.0), "{moved:?}");
        assert!(close(20.0 * moved.gain.log10(), -12.0, 0.1), "{moved:?}");
        assert_eq!(moved.filter.q, 1.0);
        assert_valid(&h);
        // The readout by the pointer names it.
        h.hover_at(at(&h, 500.0, -12.0));
        h.run();
        h.get_by_label("500 Hz · Q 1.0 · −12 dB");
    }

    #[test]
    fn the_wheel_sets_the_q_of_the_band_under_the_pointer_within_its_range() {
        let mut h = harness(layer(vec![
            band(FilterMode::BandPass, 300.0, 1.0),
            band(FilterMode::BandPass, 5_000.0, 1.0),
        ]));
        let pos = at(&h, 5_000.0, 0.0);
        wheel(&mut h, pos, 100.0, 1);
        let bands = shown(&h);
        assert!(bands[1].filter.q > 1.2, "{bands:?}");
        assert_eq!(bands[0].filter.q, 1.0);
        assert_eq!(h.state().selected, 1);
        assert_valid(&h);

        // Far enough, it stops at the ends of its range.
        let pos = at(&h, 5_000.0, 0.0);
        wheel(&mut h, pos, 400.0, 20);
        assert_eq!(shown(&h)[1].filter.q, *Q_RANGE.end());
        let pos = at(&h, 5_000.0, -6.0);
        wheel(&mut h, pos, -400.0, 40);
        assert_eq!(shown(&h)[1].filter.q, *Q_RANGE.start());
        assert_valid(&h);
    }

    #[test]
    fn the_menu_changes_a_bands_filter_and_deletes_bands_down_to_none() {
        let mut h = harness(layer(vec![
            band(FilterMode::BandPass, 300.0, 0.5),
            band(FilterMode::BandPass, 5_000.0, 1.0),
        ]));
        let pos = at(&h, 5_000.0, 0.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("High-pass").click();
        h.run();
        assert_eq!(shown(&h)[1].filter.mode, FilterMode::HighPass);
        assert_eq!(h.state().selected, 1);
        assert_valid(&h);

        let pos = at(&h, 300.0, -6.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Delete band").click();
        h.run();
        let left = shown(&h);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].filter.cutoff_hz, 5_000.0);
        assert_eq!(h.state().selected, 0);
        assert_valid(&h);

        let pos = at(&h, 5_000.0, 0.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Delete band").click();
        h.run();
        assert!(h.state().sound.noise.is_none());
        assert_valid(&h);
    }

    #[test]
    fn the_menu_gives_a_band_its_own_level_and_takes_it_away() {
        let mut h = harness(layer(vec![
            band(FilterMode::BandPass, 300.0, 0.5),
            band(FilterMode::BandPass, 5_000.0, 1.0),
        ]));
        let pos = at(&h, 5_000.0, 0.0);
        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Own level").click();
        h.run();
        // Held at 1 as long as the noise's own level runs: the band plays as before.
        let end = default_noise().level.curve().points().last().unwrap().x;
        assert_eq!(shown(&h)[1].level, Some(held_at_one(end)));
        assert_eq!(shown(&h)[0].level, None);
        assert_eq!(h.state().changes, 1);
        assert_valid(&h);

        click(&mut h, pos, PointerButton::Secondary);
        h.get_by_label("Own level").click();
        h.run();
        assert_eq!(shown(&h)[1].level, None);
        assert_eq!(h.state().changes, 2);
    }

    #[test]
    fn a_band_drags_up_to_the_highest_gain() {
        let mut h = harness(Some(default_noise()));
        let (from, to) = (at(&h, 2_000.0, 0.0), at(&h, 2_000.0, 40.0));
        drag(&mut h, from, to);
        assert_eq!(shown(&h)[0].gain, MAX_NOISE_GAIN);
        assert_valid(&h);
    }
}
