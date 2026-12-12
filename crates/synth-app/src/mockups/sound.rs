//! The Sound view's mockup (design §2.9, with the instrument model of §3.2): the
//! selected track's instrument, the analysed Violin. A header with the instrument's
//! name and files; the zone map; the selected zone's Waves, Partials, Noise and
//! Envelopes sections; the whole instrument's tone filter, voice and gain; and the
//! audition key strip along the bottom.

use std::f32::consts::TAU;

use eframe::egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_BAR_CHART, ICON_CELL_MERGE, ICON_EXPAND_MORE, ICON_FIT_SCREEN, ICON_FOLDER_OPEN,
    ICON_HORIZONTAL_SPLIT, ICON_LIBRARY_MUSIC, ICON_PLAY_ARROW, ICON_REPEAT, ICON_SAVE_AS,
    ICON_SHOW_CHART, ICON_VERTICAL_SPLIT, ICON_ZOOM_IN, ICON_ZOOM_OUT,
};

use super::kit::{self, Look, Mock, Tab};
use crate::theme::{
    self, CHIP_RADIUS, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, SMALL_SIZE,
};

/// Padding inside the pane and inside the section cards.
const PAD: f32 = 12.0;
/// Height of a section card's header row.
const CARD_HEADER: f32 = 36.0;
/// Width of the labels left of the zone map and the audition strip; the keys to its
/// right line up in both.
const GUTTER: f32 = 88.0;
/// Height of the zone map's area.
const MAP_HEIGHT: f32 = 132.0;
/// Height of the audition key strip.
const AUDITION_HEIGHT: f32 = 52.0;
/// Width of the right column, the whole instrument's settings.
const INSTRUMENT_WIDTH: f32 = 348.0;
/// The least height the selected zone's sections and the instrument column need. A
/// shorter pane scrolls everything above the audition strip, which stays put.
const MIDDLE_MIN: f32 = 450.0;

/// The keys the zone map and the audition strip show: C3 to C8.
const LOW_KEY: u8 = 48;
const HIGH_KEY: u8 = 108;
/// The violin's range: G3 to E7.
const RANGE: (u8, u8) = (55, 100);
/// The selected zone: G4 to A4 at root G#4, in the mf layer.
const SELECTED_ZONE: usize = 4;
const SELECTED_LAYER: usize = 1;
/// The velocity layers: name and velocity range, 0..1. Neighbours overlap to
/// crossfade.
const LAYERS: [(&str, f32, f32); 3] = [("pp", 0.0, 0.45), ("mf", 0.35, 0.75), ("ff", 0.65, 1.0)];
/// The selected keyframe, of [`KEYFRAMES`].
const KEYFRAMES: usize = 6;
const SELECTED_KEYFRAME: usize = 2;
/// Vertices of the selected keyframe's analysed cycle.
const VERTICES: usize = 152;

/// The view's whole screen: the shell, with Sound the active tab of the one pane.
pub fn screen(ui: &mut Ui) {
    kit::single(ui, Tab::Sound, draw);
}

/// The view's content, drawn in the pane body `ui` covers.
pub fn draw(ui: &mut Ui, m: &Mock) {
    let body = ui.max_rect();
    let inner = body.shrink(PAD);
    let w = inner.width();
    let tc = kit::tracks()[kit::SELECTED].colour;
    let keys = Keys {
        left: inner.left() + GUTTER,
        step: (w - GUTTER) / f32::from(HIGH_KEY - LOW_KEY + 1),
    };

    // The audition strip stays at the bottom of the pane.
    let audition = Rect::from_min_max(
        pos2(inner.left(), inner.bottom() - AUDITION_HEIGHT),
        inner.max,
    );
    let fixed = Draw {
        ui,
        m,
        p: ui.painter().clone(),
        tc,
    };
    fixed.audition(audition, &keys);

    // Everything above it scrolls when the pane is too short to show it all.
    let view = Rect::from_min_max(body.min, pos2(body.right(), audition.top() - PAD));
    let d = Draw {
        ui,
        m,
        p: ui.painter().with_clip_rect(view.intersect(ui.clip_rect())),
        tc,
    };
    let header = Rect::from_min_size(inner.min, vec2(w, 28.0));
    d.header(header);

    let zone_bar = Rect::from_min_size(pos2(inner.left(), header.bottom() + 12.0), vec2(w, 28.0));
    d.zone_bar(zone_bar);
    let map = Rect::from_min_size(
        pos2(inner.left(), zone_bar.bottom() + 8.0),
        vec2(w, MAP_HEIGHT + 18.0),
    );
    d.zone_map(map, &keys);

    let top = map.bottom() + 12.0;
    let bottom = (audition.top() - PAD).max(top + MIDDLE_MIN);
    let middle = Rect::from_min_max(pos2(inner.left(), top), pos2(inner.right(), bottom));
    let main = Rect::from_min_max(
        middle.min,
        pos2(middle.right() - INSTRUMENT_WIDTH - PAD, middle.bottom()),
    );
    let side = Rect::from_min_max(pos2(main.right() + PAD, middle.top()), middle.max);
    d.instrument(side);

    let row_height = 192.0;
    let waves = Rect::from_min_max(
        main.min,
        pos2(main.right(), main.bottom() - row_height - 8.0),
    );
    let row = Rect::from_min_max(pos2(main.left(), main.bottom() - row_height), main.max);
    d.waves(waves);
    let third = (row.width() - 16.0) / 3.0;
    let cell = |i: f32| {
        Rect::from_min_size(
            pos2(row.left() + i * (third + 8.0), row.top()),
            vec2(third, row.height()),
        )
    };
    d.partials(cell(0.0));
    d.noise(cell(1.0));
    d.envelopes(cell(2.0));
    if bottom > view.bottom() {
        d.scrollbar(view, bottom + PAD - body.top());
    }
}

// ---------------------------------------------------------------------------------------
// Sample data

/// A key's name, such as `G#4` (Inter has no ♯).
fn note_name(key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(key % 12)],
        i32::from(key / 12) - 1
    )
}

fn is_black(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}

/// The violin's zones across the keys: every 3 semitones from G3, the last one taking
/// E7 too. Each is (lowest key, highest key, root).
fn zones() -> Vec<(u8, u8, u8)> {
    (0..15u8)
        .map(|z| {
            let low = RANGE.0 + 3 * z;
            let high = if z == 14 { RANGE.1 } else { low + 2 };
            (low, high, low + 1)
        })
        .collect()
}

/// One cycle of a violin-like wave at `t` (0..1 of the cycle): a bright, buzzy
/// sawtooth with a body resonance around the fourth harmonic. `bright` (0..1) tilts the
/// spectrum, so the keyframes differ.
fn violin(t: f32, bright: f32) -> f32 {
    const PHASES: [f32; 16] = [
        0.0, 0.6, 2.1, 1.2, 4.0, 2.7, 5.1, 0.9, 3.3, 1.8, 4.6, 0.3, 2.4, 5.6, 1.1, 3.9,
    ];
    PHASES
        .iter()
        .enumerate()
        .map(|(i, phase)| {
            let n = (i + 1) as f32;
            let body = 1.0 + 1.1 * (-((n - 4.0) / 1.6).powi(2)).exp();
            let amp = body / n.powf(0.75 + 0.9 * (1.0 - bright));
            amp * (TAU * n * t + phase).sin()
        })
        .sum()
}

/// `count` samples of [`violin`] over one cycle, scaled to −1..1, as (t, value). The
/// spacing wobbles a little, as analysis leaves it.
fn cycle(count: usize, bright: f32) -> Vec<(f32, f32)> {
    let raw: Vec<(f32, f32)> = (0..count)
        .map(|i| {
            let i = i as f32;
            let last = (count - 1) as f32;
            let t = ((i + 0.3 * (i * 1.7).sin()) / last).clamp(0.0, 1.0);
            (t, violin(t, bright))
        })
        .collect();
    let peak = raw.iter().fold(0.0_f32, |a, &(_, v)| a.max(v.abs()));
    raw.into_iter().map(|(t, v)| (t, v / peak)).collect()
}

/// An envelope through `points` (t, value), each segment easing out, sampled for
/// drawing.
fn ease_path(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
        for s in 1..=16 {
            let s = s as f32 / 16.0;
            let eased = 1.0 - (1.0 - s).powi(2);
            out.push((t0 + (t1 - t0) * s, v0 + (v1 - v0) * eased));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// Drawing

/// Where each key sits across the zone map and the audition strip.
struct Keys {
    /// Left edge of [`LOW_KEY`].
    left: f32,
    /// Width of one key.
    step: f32,
}

impl Keys {
    /// Left edge of `key`.
    fn x(&self, key: u8) -> f32 {
        self.left + f32::from(key - LOW_KEY) * self.step
    }

    /// The span from `low`'s left edge to `high`'s right edge.
    fn span(&self, low: u8, high: u8) -> (f32, f32) {
        (self.x(low), self.x(high) + self.step)
    }

    fn centre(&self, key: u8) -> f32 {
        self.x(key) + self.step / 2.0
    }
}

/// What every part of the view draws with.
struct Draw<'a> {
    ui: &'a Ui,
    m: &'a Mock,
    p: Painter,
    /// The track's colour, which the instrument's content takes.
    tc: Color32,
}

fn body_font() -> FontId {
    FontId::proportional(theme::TEXT_SIZE)
}

fn small_font() -> FontId {
    FontId::proportional(SMALL_SIZE)
}

impl Draw<'_> {
    fn width(&self, text: &str, font: &FontId) -> f32 {
        kit::text_width(self.ui, text, font)
    }

    fn text(&self, pos: Pos2, align: Align2, text: &str, font: FontId, colour: Color32) {
        self.p.text(pos, align, text, font, colour);
    }

    /// A muted label left-aligned at `x`, centred on `y`; returns its right edge.
    fn caption(&self, x: f32, y: f32, text: &str) -> f32 {
        self.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            text,
            body_font(),
            self.m.p.muted,
        );
        x + self.width(text, &body_font())
    }

    /// Grid lines inside content areas.
    fn grid(&self) -> Color32 {
        theme::mix(self.m.p.background, self.m.p.border, 0.75)
    }

    /// A content area, such as a curve editor: the background, inset into the panel.
    fn area(&self, rect: Rect) {
        self.p.rect(
            rect,
            CONTROL_RADIUS,
            self.m.p.background,
            Stroke::new(1.0, self.m.p.border),
            StrokeKind::Inside,
        );
    }

    /// The width of a [`Draw::button`].
    fn button_width(&self, icon: Option<MaterialIcon>, text: &str) -> f32 {
        let icon = if icon.is_some() {
            INLINE_ICON_SIZE + 6.0
        } else {
            0.0
        };
        self.width(text, &body_font()) + 24.0 + icon
    }

    /// A raised button with an optional icon, its left edge at `x`.
    fn button(&self, x: f32, y: f32, icon: Option<MaterialIcon>, text: &str, look: Look) -> Rect {
        let rect = Rect::from_min_size(
            pos2(x, y),
            vec2(self.button_width(icon, text), CONTROL_HEIGHT + 4.0),
        );
        let (fill, colour, icon_colour) = match look {
            Look::Plain => (self.m.p.raised, self.m.p.text, self.m.p.muted),
            Look::On => (
                self.m.soft(self.m.p.accent, 0.28),
                self.m.p.text,
                self.m.p.accent,
            ),
            Look::Accent => (self.m.p.accent, Color32::WHITE, Color32::WHITE),
        };
        self.p.rect_filled(rect, CONTROL_RADIUS, fill);
        let mut text_x = rect.left() + 12.0;
        if let Some(icon) = icon {
            kit::icon_at(
                &self.p,
                pos2(text_x + INLINE_ICON_SIZE / 2.0, rect.center().y),
                icon,
                INLINE_ICON_SIZE,
                icon_colour,
            );
            text_x += INLINE_ICON_SIZE + 6.0;
        }
        self.text(
            pos2(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            body_font(),
            colour,
        );
        rect
    }

    /// A square icon button, `size` wide and high.
    fn icon_button(&self, rect: Rect, icon: MaterialIcon) {
        self.p.rect_filled(rect, CONTROL_RADIUS, self.m.p.raised);
        kit::icon_at(
            &self.p,
            rect.center(),
            icon,
            INLINE_ICON_SIZE,
            self.m.p.text,
        );
    }

    /// A drop-down at `rect`.
    fn combo(&self, rect: Rect, text: &str) {
        kit::paint_field(&self.p, self.m, rect, text);
        kit::icon_at(
            &self.p,
            pos2(rect.right() - 12.0, rect.center().y),
            ICON_EXPAND_MORE,
            INLINE_ICON_SIZE,
            self.m.p.muted,
        );
    }

    /// A muted label and a field after it, starting at `x`; returns the field's right
    /// edge.
    fn labelled_field(&self, x: f32, y: f32, label: &str, value: &str, width: f32) -> f32 {
        let after = self.caption(x, y, label) + 8.0;
        let rect = Rect::from_min_size(
            pos2(after, y - CONTROL_HEIGHT / 2.0),
            vec2(width, CONTROL_HEIGHT),
        );
        kit::paint_field(&self.p, self.m, rect, value);
        rect.right()
    }

    /// An on/off switch, 28 × 16, centred at `centre`.
    fn switch(&self, centre: Pos2, on: bool) {
        let rect = Rect::from_center_size(centre, vec2(28.0, 16.0));
        let (fill, knob, x) = if on {
            (self.m.p.accent, Color32::WHITE, rect.right() - 8.0)
        } else {
            (self.m.p.border, self.m.p.panel, rect.left() + 8.0)
        };
        self.p.rect_filled(rect, 8.0, fill);
        self.p.circle_filled(pos2(x, centre.y), 5.5, knob);
    }

    /// A segmented control at `rect`: equal segments, `on` pressed.
    fn segmented(&self, rect: Rect, items: &[(Option<MaterialIcon>, &str)], on: usize) {
        self.p.rect_filled(rect, CONTROL_RADIUS, self.m.p.raised);
        let seg = rect.width() / items.len() as f32;
        for (i, &(icon, label)) in items.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(rect.left() + seg * i as f32, rect.top()),
                vec2(seg, rect.height()),
            );
            let pressed = i == on;
            if pressed {
                self.p
                    .rect_filled(r.shrink(2.0), 4.0, self.m.soft(self.m.p.accent, 0.28));
            } else if i > 0 && i != on + 1 {
                self.p.vline(
                    r.left(),
                    r.y_range().shrink(6.0),
                    Stroke::new(1.0, self.m.p.border),
                );
            }
            let colour = if pressed {
                self.m.p.text
            } else {
                self.m.p.muted
            };
            let font = if icon.is_some() {
                body_font()
            } else {
                theme::number_font()
            };
            let text_w = self.width(label, &font);
            match icon {
                Some(icon) => {
                    let total = INLINE_ICON_SIZE + 6.0 + text_w;
                    let left = r.center().x - total / 2.0;
                    kit::icon_at(
                        &self.p,
                        pos2(left + INLINE_ICON_SIZE / 2.0, r.center().y),
                        icon,
                        INLINE_ICON_SIZE,
                        if pressed {
                            self.m.p.accent
                        } else {
                            self.m.p.muted
                        },
                    );
                    self.text(
                        pos2(left + INLINE_ICON_SIZE + 6.0, r.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        font,
                        colour,
                    );
                }
                None => self.text(r.center(), Align2::CENTER_CENTER, label, font, colour),
            }
        }
    }

    /// A section card at `rect`: its header has a fold chevron when `foldable`, the
    /// title and a muted summary. Returns the content's rectangle below the header.
    fn card(&self, rect: Rect, title: &str, summary: &str, foldable: bool) -> Rect {
        self.p.rect(
            rect,
            PANEL_RADIUS,
            self.m.p.panel,
            Stroke::new(1.0, self.m.p.border),
            StrokeKind::Inside,
        );
        let y = rect.top() + CARD_HEADER / 2.0;
        let x = if foldable {
            kit::icon_at(
                &self.p,
                pos2(rect.left() + 8.0 + INLINE_ICON_SIZE / 2.0, y),
                ICON_EXPAND_MORE,
                INLINE_ICON_SIZE + 2.0,
                self.m.p.muted,
            );
            rect.left() + 8.0 + INLINE_ICON_SIZE + 6.0
        } else {
            rect.left() + PAD
        };
        self.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            title,
            theme::heading_font(),
            self.m.p.text,
        );
        let x = x + self.width(title, &theme::heading_font()) + 10.0;
        self.text(
            pos2(x, y + 1.0),
            Align2::LEFT_CENTER,
            summary,
            small_font(),
            self.m.p.muted,
        );
        Rect::from_min_max(
            pos2(rect.left() + PAD, rect.top() + CARD_HEADER),
            pos2(rect.right() - PAD, rect.bottom() - PAD),
        )
    }

    /// A scroll bar along the right edge of `view`, scrolled to the top of `content`
    /// px of content.
    fn scrollbar(&self, view: Rect, content: f32) {
        let track = Rect::from_min_max(
            pos2(view.right() - 7.0, view.top() + 4.0),
            pos2(view.right() - 3.0, view.bottom() - 4.0),
        );
        let thumb = Rect::from_min_size(
            track.min,
            vec2(
                track.width(),
                track.height() * (view.height() / content).min(1.0),
            ),
        );
        self.p.rect_filled(thumb, 2.0, self.m.p.border);
    }

    /// A line through `points`, with the area down to `base` filled.
    fn curve(&self, points: &[Pos2], base: Option<f32>, colour: Color32, fill: Color32) {
        if let Some(base) = base {
            let mut mesh = Mesh::default();
            for p in points {
                mesh.colored_vertex(*p, fill);
                mesh.colored_vertex(pos2(p.x, base), fill);
            }
            for i in 0..points.len().saturating_sub(1) as u32 {
                let a = 2 * i;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 3, a + 2);
            }
            self.p.add(Shape::mesh(mesh));
        }
        self.p
            .add(Shape::line(points.to_vec(), Stroke::new(1.5, colour)));
    }

    /// An editable point: a dot ringed with the content background.
    fn point(&self, centre: Pos2, radius: f32, colour: Color32) {
        self.p
            .circle_filled(centre, radius + 1.5, self.m.p.background);
        self.p.circle_filled(centre, radius, colour);
    }

    /// A rectangle filled from `bottom` colour to `top` colour: a crossfade.
    fn gradient(&self, rect: Rect, top: Color32, bottom: Color32) {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(rect.left_top(), top);
        mesh.colored_vertex(rect.right_top(), top);
        mesh.colored_vertex(rect.right_bottom(), bottom);
        mesh.colored_vertex(rect.left_bottom(), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.p.add(Shape::mesh(mesh));
    }

    /// A small muted label inside an area's top-left corner.
    fn corner_label(&self, area: Rect, text: &str) {
        self.text(
            area.left_top() + vec2(8.0, 6.0),
            Align2::LEFT_TOP,
            text,
            small_font(),
            self.m.p.muted,
        );
    }

    // -----------------------------------------------------------------------------------
    // Header and zone map

    /// The instrument's name, category and files (design §2.9, Header).
    fn header(&self, rect: Rect) {
        let y = rect.center().y;
        let chip = Rect::from_center_size(pos2(rect.left() + 2.0, y), vec2(4.0, 24.0));
        self.p.rect_filled(chip, CHIP_RADIUS, self.tc);
        let x = chip.right() + 10.0;
        self.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            "Violin",
            theme::heading_font(),
            self.m.p.text,
        );
        let x = x + self.width("Violin", &theme::heading_font()) + 10.0;
        let category = "Strings";
        let chip = Rect::from_min_size(
            pos2(x, y - 10.0),
            vec2(self.width(category, &small_font()) + 16.0, 20.0),
        );
        self.p.rect(
            chip,
            CHIP_RADIUS,
            self.m.p.raised,
            Stroke::new(1.0, self.m.p.border),
            StrokeKind::Inside,
        );
        self.text(
            chip.center(),
            Align2::CENTER_CENTER,
            category,
            small_font(),
            self.m.p.muted,
        );
        self.caption(
            chip.right() + 12.0,
            y,
            "Analysed from recordings · 45 zones · track Violin",
        );

        let top = rect.top();
        let mut x = rect.right();
        for (icon, label) in [
            (ICON_LIBRARY_MUSIC, "Pick from Library"),
            (ICON_SAVE_AS, "Save as…"),
            (ICON_FOLDER_OPEN, "Open…"),
        ] {
            x -= self.button_width(Some(icon), label);
            self.button(x, top, Some(icon), label, Look::Plain);
            x -= 8.0;
        }
    }

    /// The zone map's title, the selected zone's settings, and Split and Merge.
    fn zone_bar(&self, rect: Rect) {
        let y = rect.center().y;
        self.text(
            pos2(rect.left(), y),
            Align2::LEFT_CENTER,
            "Zones",
            theme::heading_font(),
            self.m.p.text,
        );
        let x = rect.left() + GUTTER;
        let selected = zones()[SELECTED_ZONE];
        let x = self.labelled_field(
            x,
            y,
            "Keys",
            &format!("{}–{}", note_name(selected.0), note_name(selected.1)),
            76.0,
        ) + 16.0;
        let x = self.labelled_field(x, y, "Root", &note_name(selected.2), 52.0) + 16.0;
        let x = self.labelled_field(x, y, "Velocity", "45–95", 68.0) + 16.0;
        let x = self.caption(x, y, "Fixed pitch") + 8.0;
        self.switch(pos2(x + 14.0, y), false);
        let x = x + 28.0 + 16.0;
        let x = self.caption(x, y, "Choke") + 8.0;
        self.combo(
            Rect::from_min_size(
                pos2(x, y - CONTROL_HEIGHT / 2.0),
                vec2(84.0, CONTROL_HEIGHT),
            ),
            "None",
        );

        let mut x = rect.right();
        for (icon, label) in [
            (ICON_CELL_MERGE, "Merge"),
            (ICON_HORIZONTAL_SPLIT, "Split velocity"),
            (ICON_VERTICAL_SPLIT, "Split key"),
        ] {
            x -= self.button_width(Some(icon), label);
            self.button(x, rect.top(), Some(icon), label, Look::Plain);
            x -= 4.0;
        }
    }

    /// The zone map (design §2.9, Zone map): keys across, velocity up, a block per
    /// zone; crossfades where layers overlap; root keys; the selected zone.
    fn zone_map(&self, rect: Rect, keys: &Keys) {
        let m = self.m;
        let area = Rect::from_min_max(
            pos2(keys.left, rect.top()),
            pos2(rect.right(), rect.top() + MAP_HEIGHT),
        );
        self.area(area);
        let inner = area.shrink2(vec2(0.0, 8.0));
        let vel_y = |v: f32| inner.bottom() - v * inner.height();

        // Octave lines.
        for key in (LOW_KEY..=HIGH_KEY).filter(|k| k % 12 == 0) {
            if key > LOW_KEY {
                self.p.vline(
                    keys.x(key),
                    area.y_range().shrink(1.0),
                    Stroke::new(1.0, self.grid()),
                );
            }
        }

        let fill = |layer: usize, selected: bool| {
            if selected {
                m.soft_bg(m.p.accent, if m.dark { 0.62 } else { 0.5 })
            } else if m.dark {
                m.soft_bg(self.tc, [0.14, 0.3, 0.5][layer])
            } else {
                m.soft_bg(self.tc, [0.1, 0.22, 0.38][layer])
            }
        };
        let is_selected =
            |zone: usize, layer: usize| zone == SELECTED_ZONE && layer == SELECTED_LAYER;
        // Each column runs: pp alone, the pp–mf crossfade, mf alone, the mf–ff crossfade,
        // ff alone; 2 px apart.
        let band = |z: (u8, u8, u8), low: f32, high: f32| {
            let (left, right) = keys.span(z.0, z.1);
            Rect::from_min_max(
                pos2(left + 1.0, vel_y(high) + 1.0),
                pos2(right - 1.0, vel_y(low) - 1.0),
            )
        };
        let alone = |layer: usize| {
            let low = if layer > 0 {
                LAYERS[layer - 1].2
            } else {
                LAYERS[layer].1
            };
            let high = if layer < 2 {
                LAYERS[layer + 1].1
            } else {
                LAYERS[layer].2
            };
            (low, high)
        };
        let zones = zones();
        for (i, &z) in zones.iter().enumerate() {
            for layer in 0..LAYERS.len() {
                let (low, high) = alone(layer);
                let r = band(z, low, high);
                let colour = fill(layer, is_selected(i, layer));
                self.p.rect_filled(r, 2.0, colour);
                // The zone's root key.
                let dot = if is_selected(i, layer) {
                    m.p.text
                } else {
                    theme::mix(colour, m.p.text, 0.5)
                };
                self.p
                    .circle_filled(pos2(keys.centre(z.2), r.bottom() - 6.0), 2.0, dot);
            }
            // Crossfades: where two layers overlap, one blends into the other.
            for layer in 0..2 {
                let r = band(z, LAYERS[layer + 1].1, LAYERS[layer].2);
                self.gradient(
                    r,
                    fill(layer + 1, is_selected(i, layer + 1)),
                    fill(layer, is_selected(i, layer)),
                );
                // Hatched, so a crossfade reads apart from the layers.
                let hatch = self.p.with_clip_rect(r.intersect(self.p.clip_rect()));
                let stroke = Stroke::new(1.0, theme::mix(fill(layer + 1, false), m.p.text, 0.18));
                let mut x = r.left() - r.height();
                while x < r.right() {
                    hatch
                        .line_segment([pos2(x, r.bottom()), pos2(x + r.height(), r.top())], stroke);
                    x += 5.0;
                }
            }
        }
        // The selected zone, crossfades included: the accent, its root named, grips on
        // its edges.
        let (_, low, high) = LAYERS[SELECTED_LAYER];
        let sel = band(zones[SELECTED_ZONE], low, high).expand(1.0);
        self.p
            .rect_stroke(sel, 3.0, Stroke::new(2.0, m.p.accent), StrokeKind::Inside);
        for x in [sel.left() + 1.0, sel.right() - 1.0] {
            let grip = Rect::from_center_size(pos2(x, sel.center().y), vec2(4.0, 14.0));
            self.p.rect_filled(grip, 2.0, m.p.accent);
        }
        let (_, high) = alone(SELECTED_LAYER);
        self.text(
            pos2(sel.center().x, vel_y(high) + 9.0),
            Align2::CENTER_CENTER,
            &note_name(zones[SELECTED_ZONE].2),
            small_font(),
            m.p.text,
        );

        // Layer names in the gutter, and the crossfades between them.
        for (layer, &(name, _, _)) in LAYERS.iter().enumerate() {
            let (low, high) = alone(layer);
            let colour = if layer == SELECTED_LAYER {
                m.p.text
            } else {
                m.p.muted
            };
            self.text(
                pos2(keys.left - 12.0, vel_y((low + high) / 2.0)),
                Align2::RIGHT_CENTER,
                name,
                body_font(),
                colour,
            );
        }
        for layer in 0..2 {
            let (low, high) = (LAYERS[layer + 1].1, LAYERS[layer].2);
            self.text(
                pos2(keys.left - 12.0, vel_y((low + high) / 2.0)),
                Align2::RIGHT_CENTER,
                "xfade",
                small_font(),
                m.p.muted,
            );
        }
        self.text(
            pos2(rect.left(), area.top() + 4.0),
            Align2::LEFT_TOP,
            "Velocity",
            small_font(),
            m.p.muted,
        );

        // Key names under the map: the Cs and the violin's range.
        let y = area.bottom() + 10.0;
        for key in (LOW_KEY..=HIGH_KEY).filter(|k| k % 12 == 0) {
            self.text(
                pos2(keys.x(key) + 2.0, y),
                Align2::LEFT_CENTER,
                &note_name(key),
                small_font(),
                m.p.muted,
            );
        }
        for key in [RANGE.0, RANGE.1] {
            let x = keys.centre(key);
            self.p.vline(
                x,
                (area.bottom() + 1.0)..=(area.bottom() + 4.0),
                Stroke::new(1.0, m.p.muted),
            );
            self.text(
                pos2(x, y),
                Align2::CENTER_CENTER,
                &note_name(key),
                small_font(),
                m.p.text,
            );
        }
        self.text(
            pos2(rect.left(), y),
            Align2::LEFT_CENTER,
            "Keys",
            small_font(),
            m.p.muted,
        );
    }

    // -----------------------------------------------------------------------------------
    // The selected zone

    /// Waves (design §2.9): the keyframe strip, the morph envelope, and the selected
    /// keyframe's curve editor.
    fn waves(&self, rect: Rect) {
        let m = self.m;
        let content = self.card(rect, "Waves", "6 keyframes · morph over 1.2 s", true);
        let left_w = 296.0;
        let strip = Rect::from_min_size(content.min, vec2(left_w, content.height()));
        let editor_col = Rect::from_min_max(pos2(strip.right() + 16.0, content.top()), content.max);

        // Keyframe thumbnails.
        let thumb_w = (left_w - 6.0 * (KEYFRAMES - 1) as f32) / KEYFRAMES as f32;
        let thumb_h = 40.0;
        self.text(
            strip.left_top(),
            Align2::LEFT_TOP,
            "Keyframes",
            small_font(),
            m.p.muted,
        );
        let thumbs_top = strip.top() + 18.0;
        for k in 0..KEYFRAMES {
            let r = Rect::from_min_size(
                pos2(strip.left() + k as f32 * (thumb_w + 6.0), thumbs_top),
                vec2(thumb_w, thumb_h),
            );
            let selected = k == SELECTED_KEYFRAME;
            self.p.rect(
                r,
                CHIP_RADIUS,
                if selected {
                    m.soft_bg(m.p.accent, 0.14)
                } else {
                    m.p.background
                },
                if selected {
                    Stroke::new(2.0, m.p.accent)
                } else {
                    Stroke::new(1.0, m.p.border)
                },
                StrokeKind::Inside,
            );
            let bright = 0.15 + 0.7 * (k as f32 / (KEYFRAMES - 1) as f32);
            let inner = r.shrink2(vec2(4.0, 7.0));
            let points: Vec<Pos2> = cycle(48, bright)
                .into_iter()
                .map(|(t, v)| {
                    pos2(
                        inner.left() + t * inner.width(),
                        inner.center().y - v * inner.height() / 2.0,
                    )
                })
                .collect();
            self.p.add(Shape::line(
                points,
                Stroke::new(1.2, if selected { m.p.accent } else { self.tc }),
            ));
            self.text(
                pos2(r.center().x, r.bottom() + 9.0),
                Align2::CENTER_CENTER,
                &(k + 1).to_string(),
                theme::number_font(),
                if selected { m.p.text } else { m.p.muted },
            );
        }

        // The morph envelope: which keyframe sounds, over time.
        let morph_top = thumbs_top + thumb_h + 26.0;
        self.text(
            pos2(strip.left(), morph_top),
            Align2::LEFT_TOP,
            "Morph",
            small_font(),
            m.p.muted,
        );
        let area = Rect::from_min_max(pos2(strip.left(), morph_top + 18.0), strip.max);
        self.area(area);
        let plot = Rect::from_min_max(area.min + vec2(22.0, 10.0), area.max - vec2(10.0, 22.0));
        let key_y = |k: f32| plot.bottom() - k / (KEYFRAMES - 1) as f32 * plot.height();
        for k in 0..KEYFRAMES {
            let y = key_y(k as f32);
            let selected = k == SELECTED_KEYFRAME;
            self.p.hline(
                plot.x_range(),
                y,
                Stroke::new(
                    1.0,
                    if selected {
                        m.soft_bg(m.p.accent, 0.35)
                    } else {
                        self.grid()
                    },
                ),
            );
            self.text(
                pos2(area.left() + 8.0, y),
                Align2::LEFT_CENTER,
                &(k + 1).to_string(),
                small_font(),
                if selected { m.p.accent } else { m.p.muted },
            );
        }
        for (t, label) in [(0.0, "0"), (0.5, "0.6 s"), (1.0, "1.2 s")] {
            let x = plot.left() + t * plot.width();
            let align = if t == 0.0 {
                Align2::LEFT_CENTER
            } else if t == 1.0 {
                Align2::RIGHT_CENTER
            } else {
                Align2::CENTER_CENTER
            };
            self.text(
                pos2(x, area.bottom() - 11.0),
                align,
                label,
                small_font(),
                m.p.muted,
            );
        }
        let morph = [
            (0.0, 0.0),
            (0.06, 1.2),
            (0.22, 2.0),
            (0.48, 2.6),
            (0.78, 3.8),
            (1.0, 5.0),
        ];
        let to_pos = |(t, k): (f32, f32)| pos2(plot.left() + t * plot.width(), key_y(k));
        let path: Vec<Pos2> = ease_path(&morph).into_iter().map(to_pos).collect();
        self.curve(
            &path,
            Some(plot.bottom()),
            self.tc,
            m.soft_bg(self.tc, 0.12),
        );
        for &p in &morph {
            self.point(to_pos(p), 3.0, self.tc);
        }

        self.wave_editor(editor_col);
    }

    /// The selected keyframe's editor: Curve or Harmonics, zoom and Fit, and the
    /// analysed cycle's vertices.
    fn wave_editor(&self, rect: Rect) {
        let m = self.m;
        let bar_y = rect.top();
        self.segmented(
            Rect::from_min_size(pos2(rect.left(), bar_y), vec2(220.0, CONTROL_HEIGHT + 4.0)),
            &[
                (Some(ICON_SHOW_CHART), "Curve"),
                (Some(ICON_BAR_CHART), "Harmonics"),
            ],
            0,
        );
        // Zoom: out, the readout, in, and Fit.
        let fit_w = self.button_width(Some(ICON_FIT_SCREEN), "Fit");
        let mut x = rect.right() - fit_w;
        self.button(x, bar_y, Some(ICON_FIT_SCREEN), "Fit", Look::Plain);
        x -= 8.0 + 28.0;
        self.icon_button(
            Rect::from_min_size(pos2(x, bar_y), vec2(28.0, 28.0)),
            ICON_ZOOM_IN,
        );
        x -= 4.0 + 60.0;
        kit::paint_field(
            &self.p,
            m,
            Rect::from_min_size(pos2(x, bar_y + 2.0), vec2(60.0, CONTROL_HEIGHT)),
            "100 %",
        );
        x -= 4.0 + 28.0;
        self.icon_button(
            Rect::from_min_size(pos2(x, bar_y), vec2(28.0, 28.0)),
            ICON_ZOOM_OUT,
        );

        let area = Rect::from_min_max(pos2(rect.left(), bar_y + 36.0), rect.max);
        self.area(area);
        let plot = Rect::from_min_max(area.min + vec2(12.0, 28.0), area.max - vec2(12.0, 24.0));
        // Grid: quarter cycles, and the zero line.
        for q in 0..=4 {
            let t = q as f32 / 4.0;
            let x = plot.left() + t * plot.width();
            self.p
                .vline(x, plot.y_range(), Stroke::new(1.0, self.grid()));
            let label = ["0", "0.25", "0.5", "0.75", "1"][q];
            let align = match q {
                0 => Align2::LEFT_CENTER,
                4 => Align2::RIGHT_CENTER,
                _ => Align2::CENTER_CENTER,
            };
            self.text(
                pos2(x, area.bottom() - 12.0),
                align,
                label,
                small_font(),
                m.p.muted,
            );
        }
        for v in [-1.0, 1.0] {
            self.p.hline(
                plot.x_range(),
                plot.center().y - v * plot.height() / 2.0,
                Stroke::new(1.0, self.grid()),
            );
        }
        self.p.hline(
            plot.x_range(),
            plot.center().y,
            Stroke::new(1.0, m.p.border),
        );
        self.corner_label(area, "Keyframe 3 · 152 points");
        self.text(
            pos2(area.right() - 8.0, area.top() + 6.0),
            Align2::RIGHT_TOP,
            "Ctrl+wheel zooms · Fit shows all",
            small_font(),
            m.p.muted,
        );

        let bright = 0.15 + 0.7 * (SELECTED_KEYFRAME as f32 / (KEYFRAMES - 1) as f32);
        let points: Vec<Pos2> = cycle(VERTICES, bright)
            .into_iter()
            .map(|(t, v)| {
                pos2(
                    plot.left() + t * plot.width(),
                    plot.center().y - v * plot.height() / 2.0,
                )
            })
            .collect();
        self.curve(
            &points,
            Some(plot.center().y),
            self.tc,
            m.soft_bg(self.tc, 0.14),
        );
        let dot = theme::mix(self.tc, m.p.text, if m.dark { 0.35 } else { 0.0 });
        for &p in &points {
            self.p.circle_filled(p, 1.6, dot);
        }
        // The vertex under the pointer, and its live readout (design §2.3).
        let hover = points[41];
        self.p.circle_filled(hover, 6.0, m.p.background);
        self.p
            .circle_stroke(hover, 5.0, Stroke::new(2.0, m.p.accent));
        self.p.circle_filled(hover, 2.5, m.p.accent);
        let t = (41.0 + 0.3 * (41.0_f32 * 1.7).sin()) / (VERTICES - 1) as f32;
        let v = (plot.center().y - hover.y) / (plot.height() / 2.0);
        let readout = format!("{t:.3} · {v:.2}");
        let tip_w = self.width(&readout, &theme::number_font()) + 16.0;
        let tip = Rect::from_min_size(hover + vec2(10.0, -32.0), vec2(tip_w, 22.0));
        self.p.rect(
            tip,
            CONTROL_RADIUS,
            m.p.raised,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
        self.text(
            tip.center(),
            Align2::CENTER_CENTER,
            &readout,
            theme::number_font(),
            m.p.text,
        );
    }

    /// Partials (design §2.9): overtones at their own ratios, as bars over the harmonic
    /// grid, and the selected one's ratio, level and decay.
    fn partials(&self, rect: Rect) {
        let m = self.m;
        let content = self.card(rect, "Partials", "2 overtones", true);
        let fields_h = 40.0;
        let area = Rect::from_min_max(
            content.min,
            pos2(content.right(), content.bottom() - fields_h - 8.0),
        );
        self.area(area);
        let plot = Rect::from_min_max(area.min + vec2(10.0, 10.0), area.max - vec2(10.0, 22.0));
        let ratio_x = |r: f32| plot.left() + (r - 0.5) / 8.0 * plot.width();
        for h in 1..=8 {
            let x = ratio_x(h as f32);
            self.p
                .vline(x, plot.y_range(), Stroke::new(1.0, self.grid()));
            self.text(
                pos2(x, area.bottom() - 11.0),
                Align2::CENTER_CENTER,
                &h.to_string(),
                small_font(),
                m.p.muted,
            );
        }
        self.p
            .hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, m.p.border));
        for (ratio, level, selected) in [(2.76, 0.62, true), (5.4, 0.34, false)] {
            let x = ratio_x(ratio);
            let top = plot.bottom() - level * plot.height();
            let colour = if selected { m.p.accent } else { self.tc };
            let bar = Rect::from_min_max(pos2(x - 3.0, top), pos2(x + 3.0, plot.bottom()));
            self.p.rect_filled(bar, 2.0, m.soft_bg(colour, 0.7));
            self.point(pos2(x, top), 3.5, colour);
        }

        let col = (content.width() - 16.0) / 3.0;
        for (i, (label, value)) in [("Ratio", "2.76"), ("Level", "−14 dB"), ("Decay", "0.40 s")]
            .into_iter()
            .enumerate()
        {
            let x = content.left() + i as f32 * (col + 8.0);
            let top = content.bottom() - fields_h;
            self.text(
                pos2(x, top),
                Align2::LEFT_TOP,
                label,
                small_font(),
                m.p.muted,
            );
            kit::paint_field(
                &self.p,
                m,
                Rect::from_min_size(
                    pos2(x, content.bottom() - CONTROL_HEIGHT),
                    vec2(col, CONTROL_HEIGHT),
                ),
                value,
            );
        }
    }

    /// Noise (design §2.9): three filter bands over the noise's spectrum, and the noise
    /// level envelope.
    fn noise(&self, rect: Rect) {
        let m = self.m;
        let content = self.card(rect, "Noise", "3 bands · bow hiss", true);
        let level_h = 48.0;
        let area = Rect::from_min_max(
            content.min,
            pos2(content.right(), content.bottom() - level_h - 8.0),
        );
        self.area(area);
        let plot = Rect::from_min_max(area.min + vec2(8.0, 18.0), area.max - vec2(8.0, 22.0));
        let fx = |f: f32| plot.left() + f * plot.width();
        let vy = |v: f32| plot.bottom() - v * plot.height();
        // Frequency grid: 100 Hz, 1 kHz, 10 kHz on a log axis from 30 Hz to 20 kHz.
        let decade = |hz: f32| (hz / 30.0).log10() / (20_000.0_f32 / 30.0).log10();
        for (hz, label) in [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")] {
            let x = fx(decade(hz));
            self.p
                .vline(x, plot.y_range(), Stroke::new(1.0, self.grid()));
            self.text(
                pos2(x, area.bottom() - 11.0),
                Align2::CENTER_CENTER,
                label,
                small_font(),
                m.p.muted,
            );
        }
        // The measured noise, faint.
        let spectrum: Vec<Pos2> = (0..=120)
            .map(|i| {
                let f = i as f32 / 120.0;
                let v = 0.36 + 0.22 * (f * 3.1).sin() - 0.18 * f
                    + 0.05 * (f * 61.0).sin()
                    + 0.04 * (f * 137.0).cos()
                    + 0.03 * (f * 251.0).sin();
                pos2(fx(f), vy(v.clamp(0.02, 1.0)))
            })
            .collect();
        let faint = theme::mix(m.p.background, m.p.muted, 0.12);
        self.curve(
            &spectrum,
            Some(plot.bottom()),
            theme::mix(m.p.background, m.p.muted, 0.35),
            faint,
        );
        // The bands: centre, height, width, each a bell on the log axis.
        let bands = [(0.3, 0.42, 0.06), (0.62, 0.82, 0.09), (0.86, 0.5, 0.05)];
        for (i, &(centre, height, width)) in bands.iter().enumerate() {
            let selected = i == 1;
            let colour = if selected { m.p.accent } else { self.tc };
            let bell: Vec<Pos2> = (0..=80)
                .map(|s| {
                    let f = s as f32 / 80.0;
                    pos2(
                        fx(f),
                        vy(height * (-((f - centre) / width).powi(2) / 2.0).exp()),
                    )
                })
                .collect();
            self.curve(&bell, Some(plot.bottom()), colour, m.soft_bg(colour, 0.12));
            let peak = pos2(fx(centre), vy(height));
            self.point(peak, 3.5, colour);
            self.text(
                peak + vec2(0.0, -10.0),
                Align2::CENTER_BOTTOM,
                &(i + 1).to_string(),
                small_font(),
                if selected { m.p.text } else { m.p.muted },
            );
        }

        // The noise level envelope.
        let level = Rect::from_min_max(
            pos2(content.left(), content.bottom() - level_h),
            content.max,
        );
        self.area(level);
        self.corner_label(level, "Level");
        let plot = Rect::from_min_max(level.min + vec2(48.0, 8.0), level.max - vec2(8.0, 6.0));
        let env = [(0.0, 0.0), (0.04, 1.0), (0.2, 0.45), (0.8, 0.4), (1.0, 0.0)];
        let to_pos = |(t, v): (f32, f32)| {
            pos2(
                plot.left() + t * plot.width(),
                plot.bottom() - v * plot.height(),
            )
        };
        let path: Vec<Pos2> = ease_path(&env).into_iter().map(to_pos).collect();
        self.curve(
            &path,
            Some(plot.bottom()),
            self.tc,
            m.soft_bg(self.tc, 0.12),
        );
        for &p in &env {
            self.point(to_pos(p), 2.5, self.tc);
        }
    }

    /// Envelopes (design §2.9): amp and pitch, with the amp's sustain loop.
    fn envelopes(&self, rect: Rect) {
        let m = self.m;
        let content = self.card(rect, "Envelopes", "Amp · pitch", true);
        let pitch_h = 52.0;
        let amp = Rect::from_min_max(
            content.min,
            pos2(content.right(), content.bottom() - pitch_h - 8.0),
        );
        self.area(amp);
        self.corner_label(amp, "Amp");
        let plot = Rect::from_min_max(amp.min + vec2(10.0, 24.0), amp.max - vec2(10.0, 8.0));
        let to_pos = |plot: Rect| {
            move |(t, v): (f32, f32)| {
                pos2(
                    plot.left() + t * plot.width(),
                    plot.bottom() - v * plot.height(),
                )
            }
        };
        // The sustain loop between the third and fourth points.
        let env = [
            (0.0, 0.0),
            (0.08, 1.0),
            (0.24, 0.78),
            (0.42, 0.72),
            (0.72, 0.66),
            (1.0, 0.0),
        ];
        let (loop_a, loop_b) = (to_pos(plot)(env[3]).x, to_pos(plot)(env[4]).x);
        let shade = Rect::from_min_max(
            pos2(loop_a, amp.top() + 1.0),
            pos2(loop_b, amp.bottom() - 1.0),
        );
        self.p.rect_filled(shade, 0.0, m.soft_bg(self.tc, 0.08));
        for x in [loop_a, loop_b] {
            self.p.extend(Shape::dashed_line(
                &[pos2(x, amp.top() + 2.0), pos2(x, amp.bottom() - 2.0)],
                Stroke::new(1.0, m.soft_bg(self.tc, 0.6)),
                3.0,
                3.0,
            ));
        }
        let loop_label = pos2((loop_a + loop_b) / 2.0, amp.top() + 12.0);
        let label_w = INLINE_ICON_SIZE - 2.0 + 4.0 + self.width("Loop", &small_font());
        kit::icon_at(
            &self.p,
            pos2(loop_label.x - label_w / 2.0 + 7.0, loop_label.y),
            ICON_REPEAT,
            INLINE_ICON_SIZE - 2.0,
            m.p.muted,
        );
        self.text(
            pos2(loop_label.x + label_w / 2.0, loop_label.y),
            Align2::RIGHT_CENTER,
            "Loop",
            small_font(),
            m.p.muted,
        );
        let path: Vec<Pos2> = ease_path(&env).into_iter().map(to_pos(plot)).collect();
        self.curve(
            &path,
            Some(plot.bottom()),
            self.tc,
            m.soft_bg(self.tc, 0.14),
        );
        for &p in &env {
            self.point(to_pos(plot)(p), 3.0, self.tc);
        }

        let pitch = Rect::from_min_max(
            pos2(content.left(), content.bottom() - pitch_h),
            content.max,
        );
        self.area(pitch);
        self.corner_label(pitch, "Pitch");
        let plot = Rect::from_min_max(pitch.min + vec2(48.0, 8.0), pitch.max - vec2(10.0, 8.0));
        self.p.extend(Shape::dashed_line(
            &[
                pos2(plot.left(), plot.center().y),
                pos2(plot.right(), plot.center().y),
            ],
            Stroke::new(1.0, m.p.border),
            3.0,
            3.0,
        ));
        self.text(
            pitch.left_bottom() + vec2(8.0, -6.0),
            Align2::LEFT_BOTTOM,
            "0 ct",
            theme::number_font(),
            m.p.muted,
        );
        let env = [(0.0, 0.1), (0.1, 0.56), (0.3, 0.5), (1.0, 0.5)];
        let path: Vec<Pos2> = ease_path(&env).into_iter().map(to_pos(plot)).collect();
        self.curve(&path, None, self.tc, Color32::TRANSPARENT);
        for &p in &env {
            self.point(to_pos(plot)(p), 3.0, self.tc);
        }
    }

    // -----------------------------------------------------------------------------------
    // The whole instrument

    /// The whole instrument (design §2.9): tone filter, voice and gain.
    fn instrument(&self, rect: Rect) {
        let m = self.m;
        let content = self.card(rect, "Instrument", "All zones", false);
        let w = content.width();
        let mut y = content.top();
        let sub = |y: f32, text: &str| {
            self.text(
                pos2(content.left(), y),
                Align2::LEFT_CENTER,
                text,
                body_font(),
                m.p.text,
            );
        };
        let knob_row = |top: f32, knobs: [(&str, &str, f32); 5]| {
            let step = w / 5.0;
            for (i, (label, readout, value)) in knobs.into_iter().enumerate() {
                let centre = pos2(content.left() + step * (i as f32 + 0.5), top + 16.0);
                kit::paint_knob(&self.p, m, centre, 16.0, value, label, readout);
            }
        };
        let rule = |y: f32| {
            self.p
                .hline(content.x_range(), y, Stroke::new(1.0, m.p.border));
        };

        // Tone filter.
        sub(y + 12.0, "Tone filter");
        self.switch(pos2(content.right() - 14.0, y + 12.0), true);
        y += 32.0;
        self.combo(
            Rect::from_min_size(pos2(content.left(), y), vec2(120.0, CONTROL_HEIGHT)),
            "Low-pass",
        );
        let x = self.caption(content.left() + 136.0, y + 12.0, "Envelope") + 8.0;
        self.switch(pos2(x + 14.0, y + 12.0), true);
        y += 32.0;
        let graph = Rect::from_min_size(pos2(content.left(), y), vec2(w, 68.0));
        self.area(graph);
        let plot = graph.shrink2(vec2(8.0, 8.0));
        let cutoff = 0.62;
        let response: Vec<Pos2> = (0..=80)
            .map(|i| {
                let f = i as f32 / 80.0;
                let d = (f - cutoff) / 0.035;
                let bump = 0.22 * (-d * d).exp();
                let v = if f < cutoff {
                    0.66
                } else {
                    0.66 - (f - cutoff) * 2.6
                } + bump;
                pos2(
                    plot.left() + f * plot.width(),
                    plot.bottom() - v.clamp(0.0, 1.0) * plot.height(),
                )
            })
            .collect();
        let cut_x = plot.left() + cutoff * plot.width();
        self.p.extend(Shape::dashed_line(
            &[
                pos2(cut_x, graph.top() + 2.0),
                pos2(cut_x, graph.bottom() - 2.0),
            ],
            Stroke::new(1.0, m.p.border),
            3.0,
            3.0,
        ));
        self.curve(
            &response,
            Some(graph.bottom() - 1.0),
            self.tc,
            m.soft_bg(self.tc, 0.14),
        );
        y += 68.0 + 16.0;
        knob_row(
            y,
            [
                ("Cutoff", "2.4 kHz", 0.62),
                ("Resonance", "0.20", 0.2),
                ("Key track", "50 %", 0.5),
                ("Velocity", "0.8 oct", 0.4),
                ("Env depth", "1.5 oct", 0.55),
            ],
        );
        y += 64.0 + 12.0;
        rule(y);
        y += 12.0;

        // Voice.
        sub(y + 12.0, "Voice");
        let seg = Rect::from_min_size(pos2(content.right() - 96.0, y), vec2(96.0, CONTROL_HEIGHT));
        self.segmented(seg, &[(None, "1"), (None, "2"), (None, "3")], 0);
        self.text(
            pos2(seg.left() - 8.0, y + 12.0),
            Align2::RIGHT_CENTER,
            "Unison",
            body_font(),
            m.p.muted,
        );
        y += 24.0 + 20.0;
        knob_row(
            y,
            [
                ("Detune", "6 ct", 0.15),
                ("Spread", "40 %", 0.4),
                ("Key pan", "25 %", 0.25),
                ("Vel curve", "1.6", 0.45),
                ("Variation", "12 %", 0.12),
            ],
        );
        y += 64.0 + 12.0;
        rule(y);

        // Gain, at the bottom.
        let y = content.bottom() - CONTROL_HEIGHT / 2.0;
        sub(y, "Gain");
        let field = Rect::from_min_size(
            pos2(content.right() - 76.0, y - CONTROL_HEIGHT / 2.0),
            vec2(76.0, CONTROL_HEIGHT),
        );
        kit::paint_field(&self.p, m, field, "−3.0 dB");
        let slider = Rect::from_min_max(
            pos2(content.left() + 56.0, y - 2.0),
            pos2(field.left() - 16.0, y + 2.0),
        );
        self.p.rect_filled(slider, 2.0, m.p.background);
        let at = slider.left() + 0.72 * slider.width();
        self.p.rect_filled(
            Rect::from_min_max(slider.min, pos2(at, slider.bottom())),
            2.0,
            m.soft(m.p.accent, 0.7),
        );
        self.p.circle_filled(pos2(at, y), 7.0, m.p.raised);
        self.p
            .circle_stroke(pos2(at, y), 7.0, Stroke::new(1.0, m.p.border));
        self.p.circle_filled(pos2(at, y), 3.0, m.p.accent);
    }

    // -----------------------------------------------------------------------------------
    // Audition

    /// The audition strip (design §2.9): keys that play the selected zone, its keys
    /// highlighted, lined up with the zone map.
    fn audition(&self, rect: Rect, keys: &Keys) {
        let m = self.m;
        let y = rect.center().y;
        kit::icon_at(
            &self.p,
            pos2(rect.left() + 8.0, y - 9.0),
            ICON_PLAY_ARROW,
            INLINE_ICON_SIZE,
            m.p.accent,
        );
        self.text(
            pos2(rect.left() + 20.0, y - 9.0),
            Align2::LEFT_CENTER,
            "Audition",
            body_font(),
            m.p.text,
        );
        self.text(
            pos2(rect.left(), y + 10.0),
            Align2::LEFT_CENTER,
            "G4–A4 · mf",
            small_font(),
            m.p.muted,
        );

        let strip = Rect::from_min_max(pos2(keys.left, rect.top()), rect.max);
        let zone = zones()[SELECTED_ZONE];
        let (white_base, black_base) = if m.dark {
            (theme::mix(m.p.raised, m.p.text, 0.7), m.p.background)
        } else {
            (m.p.panel, theme::mix(m.p.text, m.p.panel, 0.12))
        };
        let colour = |key: u8| {
            let base = if is_black(key) {
                black_base
            } else {
                white_base
            };
            if (zone.0..=zone.1).contains(&key) {
                theme::mix(base, m.p.accent, if is_black(key) { 0.7 } else { 0.4 })
            } else if key < RANGE.0 || key > RANGE.1 {
                theme::mix(base, m.p.panel, 0.45)
            } else {
                base
            }
        };
        let black_bottom = strip.top() + strip.height() * 0.6;
        let line = Stroke::new(
            1.0,
            if m.dark {
                theme::mix(white_base, m.p.background, 0.4)
            } else {
                m.p.border
            },
        );
        for key in LOW_KEY..=HIGH_KEY {
            let (left, right) = keys.span(key, key);
            let mid = (left + right) / 2.0;
            if is_black(key) {
                self.p.rect_filled(
                    Rect::from_min_max(pos2(left, black_bottom), pos2(mid, strip.bottom())),
                    0.0,
                    colour(key - 1),
                );
                self.p.rect_filled(
                    Rect::from_min_max(pos2(mid, black_bottom), pos2(right, strip.bottom())),
                    0.0,
                    colour(key + 1),
                );
            } else {
                self.p.rect_filled(
                    Rect::from_min_max(pos2(left, strip.top()), pos2(right, strip.bottom())),
                    0.0,
                    colour(key),
                );
            }
        }
        for key in LOW_KEY..=HIGH_KEY {
            let (left, right) = keys.span(key, key);
            let mid = (left + right) / 2.0;
            if is_black(key) {
                self.p.rect_filled(
                    Rect::from_min_max(pos2(left, strip.top()), pos2(right, black_bottom)),
                    0.0,
                    colour(key),
                );
                self.p.vline(mid, black_bottom..=strip.bottom(), line);
            } else if key > LOW_KEY && !is_black(key - 1) {
                self.p.vline(left, strip.y_range(), line);
            }
            if key % 12 == 0 {
                let text = if m.dark { m.p.raised } else { m.p.muted };
                self.text(
                    pos2(mid, strip.bottom() - 9.0),
                    Align2::CENTER_CENTER,
                    &note_name(key),
                    small_font(),
                    text,
                );
            }
        }
        // The zone's root key.
        let root = pos2(keys.centre(zone.2), black_bottom - 8.0);
        self.p.circle_filled(root, 3.0, white_base);
        self.p.rect_stroke(
            strip,
            CHIP_RADIUS,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
    }
}
