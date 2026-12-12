//! The Mixer (design §2.10) view's mockup: a strip per track with EQ, compressor,
//! sends, pan, fader, meter, M and S; the Reverb and Delay return strips; and the
//! master strip with its limiter. Meters follow design §2.2.

use std::f32::consts::PI;

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use egui_material_icons::icons::ICON_POWER_SETTINGS_NEW;

use super::kit::{self, Mock, SampleTrack, Tab};
use crate::theme::{
    self, CHIP_RADIUS, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, SMALL_SIZE,
    TEXT_SIZE,
};

/// The Mixer alone, filling the dock.
pub fn screen(ui: &mut Ui) {
    kit::single(ui, Tab::Mixer, draw);
}

/// The fader's range, dB.
const FADER_MIN: f32 = -60.0;
const FADER_MAX: f32 = 12.0;

/// Heights of a strip's sections, top to bottom, px. The fader takes the rest.
const HEADER: f32 = 52.0;
const EQ: f32 = 80.0;
const COMP: f32 = 56.0;
const SENDS: f32 = 80.0;
const PAN: f32 = 80.0;

/// Gaps between strips in a group, and between the groups, px.
const STRIP_GAP: f32 = 8.0;
const GROUP_GAP: f32 = 20.0;
/// How much wider the master strip is than the others, px.
const MASTER_EXTRA: f32 = 24.0;
/// Inner padding of a strip, px.
const INSET: f32 = 8.0;
/// Knob radius, px.
const KNOB: f32 = 16.0;

/// The ticks of the fader's scale, dB.
const SCALE: [f32; 9] = [12.0, 6.0, 0.0, -6.0, -12.0, -24.0, -36.0, -48.0, -60.0];

/// An EQ setting, drawn as its response: bells (centre and width on a 0..1 log
/// frequency axis, gain in dB) and an optional low cut at a point of that axis.
struct Eq {
    bells: &'static [(f32, f32, f32)],
    low_cut: Option<f32>,
    on: bool,
}

/// A send or a knob's setting: its position 0..1 and its readout.
type Knob = (f32, &'static str);

/// What a track's strip shows beyond the sample track itself.
struct TrackMix {
    eq: Eq,
    /// The compressor's gain reduction, dB, and whether it is on.
    gr: f32,
    comp_on: bool,
    reverb: Knob,
    delay: Knob,
    /// Pan −1 (left) to 1 (right), and its readout.
    pan: (f32, &'static str),
    fader: f32,
    /// The clip light, latched until clicked.
    clip: bool,
}

/// The mix of the sample song, one per track of [`kit::tracks`].
fn mixes() -> [TrackMix; 5] {
    [
        TrackMix {
            eq: Eq {
                bells: &[(0.36, -2.5, 0.09), (0.72, 3.0, 0.12)],
                low_cut: Some(0.14),
                on: true,
            },
            gr: -2.5,
            comp_on: true,
            reverb: (0.62, "−9 dB"),
            delay: (0.32, "−20 dB"),
            pan: (-0.2, "L20"),
            fader: -2.0,
            clip: false,
        },
        TrackMix {
            eq: Eq {
                bells: &[(0.55, -1.5, 0.1), (0.86, 3.5, 0.14)],
                low_cut: Some(0.22),
                on: true,
            },
            gr: -1.5,
            comp_on: true,
            reverb: (0.66, "−8 dB"),
            delay: (0.48, "−14 dB"),
            pan: (0.3, "R30"),
            fader: -4.5,
            clip: false,
        },
        TrackMix {
            eq: Eq {
                bells: &[(0.48, -3.0, 0.16)],
                low_cut: Some(0.1),
                on: true,
            },
            gr: 0.0,
            comp_on: true,
            reverb: (0.45, "−12 dB"),
            delay: (0.0, "−∞ dB"),
            pan: (0.0, "C"),
            fader: 0.0,
            clip: false,
        },
        TrackMix {
            eq: Eq {
                bells: &[(0.24, 2.0, 0.14), (0.6, -1.5, 0.1)],
                low_cut: None,
                on: false,
            },
            gr: -3.0,
            comp_on: true,
            reverb: (0.55, "−10 dB"),
            delay: (0.15, "−30 dB"),
            pan: (0.1, "R10"),
            fader: -6.0,
            clip: false,
        },
        TrackMix {
            eq: Eq {
                bells: &[(0.16, 3.5, 0.08), (0.42, -3.0, 0.1)],
                low_cut: Some(0.04),
                on: true,
            },
            gr: 0.0,
            comp_on: false,
            reverb: (0.25, "−24 dB"),
            delay: (0.0, "−∞ dB"),
            pan: (0.0, "C"),
            fader: -3.0,
            clip: true,
        },
    ]
}

/// The view's content, drawn in the pane `ui` covers: the track strips from the left,
/// then the two returns, and the master strip at the right edge.
pub fn draw(ui: &mut Ui, m: &Mock) {
    let body = ui.max_rect().shrink(12.0);
    let painter = ui.painter();
    let tracks = kit::tracks();
    let strips = tracks.len() + 2;
    let gaps = (tracks.len() - 1) as f32 * STRIP_GAP + STRIP_GAP + 2.0 * GROUP_GAP;
    let width = ((body.width() - gaps - MASTER_EXTRA) / (strips + 1) as f32)
        .clamp(96.0, 148.0)
        .floor();
    let strip_at =
        |x: f32, w: f32| Rect::from_min_max(pos2(x, body.top()), pos2(x + w, body.bottom()));

    let mut x = body.left();
    for (i, (track, mix)) in tracks.iter().zip(mixes()).enumerate() {
        track_strip(
            painter,
            m,
            strip_at(x, width),
            track,
            &mix,
            i == kit::SELECTED,
        );
        x += width + STRIP_GAP;
    }
    x += GROUP_GAP - STRIP_GAP;
    reverb_strip(painter, m, strip_at(x, width));
    x += width + STRIP_GAP;
    delay_strip(painter, m, strip_at(x, width));
    let master_width = width + MASTER_EXTRA;
    master_strip(
        painter,
        m,
        strip_at(body.right() - master_width, master_width),
    );
}

/// Cuts a strip into its sections, top to bottom.
struct Sections {
    rect: Rect,
    y: f32,
}

impl Sections {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            y: rect.top(),
        }
    }

    /// The next section, `height` high.
    fn next(&mut self, height: f32) -> Rect {
        let r = Rect::from_min_max(
            pos2(self.rect.left(), self.y),
            pos2(self.rect.right(), self.y + height),
        );
        self.y += height;
        r
    }

    /// The rest of the strip.
    fn rest(&self) -> Rect {
        Rect::from_min_max(pos2(self.rect.left(), self.y), self.rect.max)
    }
}

/// A track's strip (design §2.10): name and colour, EQ, compressor, sends, pan, M and
/// S, and the fader beside its meter.
fn track_strip(
    painter: &Painter,
    m: &Mock,
    rect: Rect,
    track: &SampleTrack,
    mix: &TrackMix,
    selected: bool,
) {
    card(painter, m, rect, track.colour, selected);
    let mut s = Sections::new(rect);
    header(
        painter,
        m,
        s.next(HEADER),
        track.name,
        track.instrument,
        track.mute,
    );
    eq_section(painter, m, s.next(EQ), &mix.eq, track.colour);
    comp_section(painter, m, s.next(COMP), mix.gr, mix.comp_on);

    let sends = s.next(SENDS);
    separator(painter, m, sends);
    let (left, right) = knob_columns(sends);
    let y = sends.top() + 10.0 + KNOB;
    let (value, readout) = mix.reverb;
    kit::paint_knob(painter, m, pos2(left, y), KNOB, value, "Reverb", readout);
    let (value, readout) = mix.delay;
    kit::paint_knob(painter, m, pos2(right, y), KNOB, value, "Delay", readout);

    let pan = s.next(PAN);
    separator(painter, m, pan);
    let y = pan.top() + 10.0 + KNOB;
    pan_knob(painter, m, pos2(left, y), mix.pan.0, mix.pan.1);
    let chip = vec2(22.0, 22.0);
    let m_chip = Rect::from_center_size(pos2(right - 13.0, y), chip);
    let s_chip = Rect::from_center_size(pos2(right + 13.0, y), chip);
    kit::chip_toggle(painter, m, m_chip, "M", track.mute, theme::WARNING);
    kit::chip_toggle(painter, m, s_chip, "S", track.solo, m.p.accent);

    let level = track.level;
    fader_section(
        painter,
        m,
        s.rest(),
        &Fader {
            db: mix.fader,
            levels: [level, (level - 0.03).max(0.0)],
            peak: (level > 0.0).then_some(0.05),
            clip: mix.clip,
            gr: None,
        },
    );
}

/// The Reverb return (design §2.10): size, decay, damping, pre-delay and width, and its
/// level.
fn reverb_strip(painter: &Painter, m: &Mock, rect: Rect) {
    card(painter, m, rect, m.p.muted, false);
    let mut s = Sections::new(rect);
    header(painter, m, s.next(HEADER), "Reverb", "Return", false);
    let rows = return_rows(&mut s);
    separator(painter, m, rows[0]);
    let (left, right) = knob_columns(rows[0]);
    let knob_y = |row: Rect| row.top() + 14.0 + KNOB;
    kit::paint_knob(
        painter,
        m,
        pos2(left, knob_y(rows[0])),
        KNOB,
        0.72,
        "Size",
        "72 %",
    );
    kit::paint_knob(
        painter,
        m,
        pos2(right, knob_y(rows[0])),
        KNOB,
        0.38,
        "Decay",
        "2.4 s",
    );
    kit::paint_knob(
        painter,
        m,
        pos2(left, knob_y(rows[1])),
        KNOB,
        0.4,
        "Damping",
        "40 %",
    );
    kit::paint_knob(
        painter,
        m,
        pos2(right, knob_y(rows[1])),
        KNOB,
        0.2,
        "Pre-delay",
        "20 ms",
    );
    kit::paint_knob(
        painter,
        m,
        pos2(rows[2].center().x, knob_y(rows[2])),
        KNOB,
        1.0,
        "Width",
        "100 %",
    );
    fader_section(
        painter,
        m,
        s.rest(),
        &Fader {
            db: -4.0,
            levels: [0.52, 0.5],
            peak: Some(0.05),
            clip: false,
            gr: None,
        },
    );
}

/// The Delay return (design §2.10): time in note values (or ms), feedback, high cut and
/// ping-pong, and its level.
fn delay_strip(painter: &Painter, m: &Mock, rect: Rect) {
    card(painter, m, rect, m.p.muted, false);
    let mut s = Sections::new(rect);
    header(painter, m, s.next(HEADER), "Delay", "Return", false);
    let rows = return_rows(&mut s);
    separator(painter, m, rows[0]);
    let inner = rows[0].shrink2(vec2(INSET, 0.0));

    // Time: in note values, or in ms.
    let label_y = inner.top() + 22.0;
    painter.text(
        pos2(inner.left(), label_y),
        Align2::LEFT_CENTER,
        "Time",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    let ms = Rect::from_min_size(pos2(inner.right() - 28.0, label_y - 9.0), vec2(28.0, 18.0));
    let note = Rect::from_min_size(pos2(ms.left() - 40.0, ms.top()), vec2(38.0, 18.0));
    segment(painter, m, note, "Note", true);
    segment(painter, m, ms, "ms", false);
    let time = Rect::from_min_size(
        pos2(inner.left(), label_y + 16.0),
        vec2(inner.width(), CONTROL_HEIGHT),
    );
    kit::paint_field(painter, m, time, "1/8.");
    painter.text(
        pos2(time.left() + 8.0 + 32.0 + 6.0, time.center().y),
        Align2::LEFT_CENTER,
        "dotted",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    kit::icon_at(
        painter,
        pos2(time.right() - 12.0, time.center().y),
        egui_material_icons::icons::ICON_EXPAND_MORE,
        INLINE_ICON_SIZE,
        m.p.muted,
    );

    let (left, right) = knob_columns(rows[1]);
    let y = rows[1].top() + 14.0 + KNOB;
    kit::paint_knob(painter, m, pos2(left, y), KNOB, 0.35, "Feedback", "35 %");
    kit::paint_knob(painter, m, pos2(right, y), KNOB, 0.6, "High cut", "6.0 kHz");

    // Ping-pong: a switch, on.
    let row = rows[2].shrink2(vec2(INSET, 0.0));
    let switch = Rect::from_min_size(pos2(row.left(), row.top() + 22.0), vec2(30.0, 16.0));
    painter.rect_filled(switch, 8.0, m.p.accent);
    painter.circle_filled(
        pos2(switch.right() - 8.0, switch.center().y),
        5.5,
        Color32::WHITE,
    );
    painter.text(
        pos2(switch.right() + 8.0, switch.center().y),
        Align2::LEFT_CENTER,
        "Ping-pong",
        FontId::proportional(TEXT_SIZE),
        m.p.text,
    );

    fader_section(
        painter,
        m,
        s.rest(),
        &Fader {
            db: -8.0,
            levels: [0.4, 0.44],
            peak: Some(0.06),
            clip: false,
            gr: None,
        },
    );
}

/// The master strip (design §2.10): EQ, compressor, the limiter's ceiling, and the
/// fader beside a meter that also shows the limiter's gain reduction.
fn master_strip(painter: &Painter, m: &Mock, rect: Rect) {
    card(painter, m, rect, m.p.muted, false);
    let mut s = Sections::new(rect);
    header(painter, m, s.next(HEADER), "Master", "Output", false);
    let eq = Eq {
        bells: &[(0.2, 1.0, 0.12), (0.9, 1.5, 0.16)],
        low_cut: Some(0.03),
        on: true,
    };
    eq_section(painter, m, s.next(EQ), &eq, m.p.text);
    comp_section(painter, m, s.next(COMP), -1.0, true);

    let limiter = s.next(SENDS + PAN);
    separator(painter, m, limiter);
    section_label(painter, m, limiter, "Limiter", None);
    let centre = pos2(limiter.center().x, limiter.top() + 34.0 + KNOB);
    kit::paint_knob(painter, m, centre, KNOB + 2.0, 0.85, "Ceiling", "−1.0 dB");
    // The limiter's gain reduction as a number; the meter shows it as a bar.
    let y = limiter.bottom() - 18.0;
    painter.text(
        pos2(limiter.left() + INSET + 2.0, y),
        Align2::LEFT_CENTER,
        "Reduction",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    painter.text(
        pos2(limiter.right() - INSET - 2.0, y),
        Align2::RIGHT_CENTER,
        format!("{MASTER_GR:.1} dB").replace('-', "−"),
        theme::number_font(),
        m.p.text,
    );

    fader_section(
        painter,
        m,
        s.rest(),
        &Fader {
            db: 0.0,
            levels: [0.74, 0.71],
            peak: Some(0.05),
            clip: false,
            gr: Some(MASTER_GR),
        },
    );
}

/// The limiter's gain reduction on the master, dB.
const MASTER_GR: f32 = -3.5;

/// The three rows of knobs a return strip shows where a track strip has its EQ,
/// compressor, sends and pan.
fn return_rows(s: &mut Sections) -> [Rect; 3] {
    let total = EQ + COMP + SENDS + PAN;
    let row = (total / 3.0).floor();
    [s.next(row), s.next(row), s.next(total - 2.0 * row)]
}

/// The x of the left and right knob columns in `rect`.
fn knob_columns(rect: Rect) -> (f32, f32) {
    let inner = rect.shrink2(vec2(INSET, 0.0));
    let quarter = inner.width() / 4.0;
    (inner.left() + quarter, inner.right() - quarter)
}

/// A strip's card, with a band of `colour` along its top. The selected track's is
/// raised.
fn card(painter: &Painter, m: &Mock, rect: Rect, colour: Color32, selected: bool) {
    let fill = if selected { m.p.raised } else { m.p.panel };
    painter.rect(
        rect,
        PANEL_RADIUS,
        fill,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    let band = Rect::from_min_size(rect.min, vec2(rect.width(), 4.0));
    let radius = CornerRadius {
        nw: PANEL_RADIUS,
        ne: PANEL_RADIUS,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(band, radius, colour);
}

/// The strip's name and, under it, what it holds.
fn header(painter: &Painter, m: &Mock, rect: Rect, name: &str, sub: &str, dim: bool) {
    let left = rect.left() + INSET + 2.0;
    painter.text(
        pos2(left, rect.top() + 22.0),
        Align2::LEFT_CENTER,
        name,
        theme::heading_font(),
        if dim { m.p.muted } else { m.p.text },
    );
    painter.text(
        pos2(left, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
}

/// A thin line across the top of a section.
fn separator(painter: &Painter, m: &Mock, section: Rect) {
    painter.hline(
        section.x_range().shrink(1.0),
        section.top(),
        Stroke::new(1.0, m.p.border),
    );
}

/// A section's label and, when it can be bypassed, its on/off button at the right:
/// the accent while on, muted while bypassed.
fn section_label(painter: &Painter, m: &Mock, section: Rect, label: &str, on: Option<bool>) {
    let y = section.top() + 18.0;
    let active = on.unwrap_or(true);
    painter.text(
        pos2(section.left() + INSET + 2.0, y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(SMALL_SIZE),
        if active { m.p.text } else { m.p.muted },
    );
    if let Some(on) = on {
        let button =
            Rect::from_center_size(pos2(section.right() - INSET - 10.0, y), vec2(20.0, 20.0));
        let (fill, colour) = if on {
            (m.soft(m.p.accent, 0.2), m.p.accent)
        } else {
            (m.p.background, m.p.muted)
        };
        painter.rect_filled(button, CHIP_RADIUS, fill);
        kit::icon_at(
            painter,
            button.center(),
            ICON_POWER_SETTINGS_NEW,
            14.0,
            colour,
        );
    }
}

/// The EQ: its label and bypass, and a small response curve in `colour`.
fn eq_section(painter: &Painter, m: &Mock, rect: Rect, eq: &Eq, colour: Color32) {
    separator(painter, m, rect);
    section_label(painter, m, rect, "EQ", Some(eq.on));
    let plot = Rect::from_min_max(
        pos2(rect.left() + INSET, rect.top() + 32.0),
        pos2(rect.right() - INSET, rect.bottom() - 8.0),
    );
    painter.rect_filled(plot, CONTROL_RADIUS, m.p.background);
    let grid = Stroke::new(1.0, m.soft_bg(m.p.border, 0.6));
    for f in [0.25, 0.5, 0.75] {
        painter.vline(plot.left() + plot.width() * f, plot.y_range(), grid);
    }
    let zero = plot.center().y;
    painter.hline(plot.x_range(), zero, Stroke::new(1.0, m.p.border));

    let range = 15.0;
    let half = plot.height() / 2.0 - 3.0;
    let gain = |x: f32| -> f32 {
        let bells: f32 = eq
            .bells
            .iter()
            .map(|&(c, g, w)| g * (-((x - c) / w).powi(2)).exp())
            .sum();
        let cut = eq
            .low_cut
            .map_or(0.0, |fc| -range * 1.4 / (1.0 + ((x - fc) * 40.0).exp()));
        (bells + cut).clamp(-range, range)
    };
    let points: Vec<Pos2> = (0..=64)
        .map(|i| {
            let t = i as f32 / 64.0;
            pos2(
                plot.left() + 2.0 + (plot.width() - 4.0) * t,
                zero - gain(t) / range * half,
            )
        })
        .collect();
    let line = if eq.on { colour } else { m.p.muted };
    if eq.on {
        let mut mesh = Mesh::default();
        let fill = m.soft_bg(colour, 0.22);
        for (i, p) in points.iter().enumerate() {
            mesh.colored_vertex(*p, fill);
            mesh.colored_vertex(pos2(p.x, zero), fill);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(points, Stroke::new(1.5, line)));
    } else {
        painter.add(Shape::dashed_line(
            &points,
            Stroke::new(1.0, line),
            3.0,
            3.0,
        ));
    }
}

/// The compressor: its label and bypass, and a gain-reduction meter with its readout.
fn comp_section(painter: &Painter, m: &Mock, rect: Rect, gr: f32, on: bool) {
    separator(painter, m, rect);
    section_label(painter, m, rect, "Compressor", Some(on));
    let y = rect.top() + 40.0;
    let left = rect.left() + INSET + 2.0;
    painter.text(
        pos2(left, y),
        Align2::LEFT_CENTER,
        "GR",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    let readout = if on {
        format!("{gr:.1}").replace('-', "−")
    } else {
        "off".to_owned()
    };
    painter.text(
        pos2(rect.right() - INSET - 2.0, y),
        Align2::RIGHT_CENTER,
        readout,
        theme::number_font(),
        if on { m.p.text } else { m.p.muted },
    );
    // Gain reduction grows from the left over 0 to −12 dB.
    let bar = Rect::from_min_max(
        pos2(left + 22.0, y - 3.0),
        pos2(rect.right() - INSET - 40.0, y + 3.0),
    );
    painter.rect_filled(bar, 2.0, m.p.background);
    if on && gr < 0.0 {
        let filled = Rect::from_min_size(
            bar.min,
            vec2(bar.width() * (-gr / 12.0).min(1.0), bar.height()),
        );
        painter.rect_filled(filled, 2.0, m.p.accent);
    }
}

/// A bipolar pan knob: its arc grows from the centre towards the side it pans to.
fn pan_knob(painter: &Painter, m: &Mock, centre: Pos2, pan: f32, readout: &str) {
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| {
                let a = from + (to - from) * i as f32 / 32.0;
                centre + KNOB * vec2(a.cos(), a.sin())
            })
            .collect()
    };
    let top = 1.5 * PI;
    let value = top + 0.75 * PI * pan;
    painter.add(Shape::line(
        arc(0.75 * PI, 2.25 * PI),
        Stroke::new(3.0, m.p.border),
    ));
    if pan != 0.0 {
        painter.add(Shape::line(arc(top, value), Stroke::new(3.0, m.p.accent)));
    }
    painter.circle_filled(centre, KNOB - 6.0, m.p.raised);
    let dir = vec2(value.cos(), value.sin());
    painter.line_segment(
        [centre + (KNOB - 12.0) * dir, centre + (KNOB - 6.0) * dir],
        Stroke::new(2.0, m.p.text),
    );
    painter.text(
        centre + vec2(0.0, KNOB + 10.0),
        Align2::CENTER_CENTER,
        "Pan",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    painter.text(
        centre + vec2(0.0, KNOB + 24.0),
        Align2::CENTER_CENTER,
        readout,
        theme::number_font(),
        m.p.text,
    );
}

/// One half of a two-way choice, such as Note or ms.
fn segment(painter: &Painter, m: &Mock, rect: Rect, text: &str, on: bool) {
    let (fill, colour) = if on {
        (m.soft(m.p.accent, 0.28), m.p.text)
    } else {
        (m.p.background, m.p.muted)
    };
    painter.rect(
        rect,
        CHIP_RADIUS,
        fill,
        if on {
            Stroke::NONE
        } else {
            Stroke::new(1.0, m.p.border)
        },
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(SMALL_SIZE),
        colour,
    );
}

/// What a strip's fader section shows.
struct Fader {
    /// The fader's setting, dB.
    db: f32,
    /// The left and right meters, as fractions of the −60 to 0 dB scale.
    levels: [f32; 2],
    /// How far above the level the peak line holds.
    peak: Option<f32>,
    /// Whether the clip light is on.
    clip: bool,
    /// The limiter's gain reduction, dB, on the master strip.
    gr: Option<f32>,
}

/// The fader section: its readout, then the fader (−60 to +12 dB) with its scale,
/// beside the meter with its peak line and clip light; on the master, also the
/// limiter's gain reduction.
fn fader_section(painter: &Painter, m: &Mock, rect: Rect, f: &Fader) {
    separator(painter, m, rect);
    let inner = rect.shrink(INSET);

    // Column widths: fader, scale, the two meters and, on the master, gain reduction.
    let fader_w = 26.0;
    let scale_w = 30.0;
    let bar_w = 6.0;
    let meters_w = 2.0 * bar_w + 3.0 + if f.gr.is_some() { bar_w + 6.0 } else { 0.0 };
    let group = fader_w + 6.0 + scale_w + 6.0 + meters_w;
    let left = (inner.center().x - group / 2.0).round();

    let readout = Rect::from_center_size(
        pos2(inner.center().x, inner.top() + 4.0 + CONTROL_HEIGHT / 2.0),
        vec2(group.max(72.0), CONTROL_HEIGHT),
    );
    painter.rect(
        readout,
        CONTROL_RADIUS,
        m.p.background,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    let db = if f.db == 0.0 {
        "0.0 dB".to_owned()
    } else {
        format!("{:.1} dB", f.db).replace('-', "−")
    };
    painter.text(
        readout.center(),
        Align2::CENTER_CENTER,
        db,
        theme::number_font(),
        m.p.text,
    );

    let labels = if f.gr.is_some() { 18.0 } else { 0.0 };
    let top = readout.bottom() + 24.0;
    let bottom = inner.bottom() - 8.0 - labels;
    let y_of = |db: f32| bottom - (db - FADER_MIN) / (FADER_MAX - FADER_MIN) * (bottom - top);

    // The scale, with 0 dB picked out.
    let scale_x = left + fader_w + 6.0 + scale_w / 2.0;
    for db in SCALE {
        let text = if db > 0.0 {
            format!("+{db:.0}")
        } else if db == 0.0 {
            "0".to_owned()
        } else {
            format!("−{:.0}", -db)
        };
        let colour = if db == 0.0 { m.p.text } else { m.p.muted };
        painter.text(
            pos2(scale_x, y_of(db)),
            Align2::CENTER_CENTER,
            text,
            theme::number_font(),
            colour,
        );
    }

    let fader = Rect::from_min_max(pos2(left, top), pos2(left + fader_w, bottom));
    kit::paint_fader(
        painter,
        m,
        fader,
        (f.db - FADER_MIN) / (FADER_MAX - FADER_MIN),
    );

    // The meters span −60 to 0 dB, level with the scale; the clip light sits above.
    let mut x = left + fader_w + 6.0 + scale_w + 6.0;
    let meter_top = y_of(0.0);
    let meter_bottom = y_of(FADER_MIN);
    let first = x;
    for (i, &level) in f.levels.iter().enumerate() {
        let bar = Rect::from_min_max(pos2(x, meter_top), pos2(x + bar_w, meter_bottom));
        kit::paint_meter_v(painter, m, bar, level, f.peak.map(|p| p + 0.01 * i as f32));
        x += bar_w + 3.0;
    }
    let clip = Rect::from_min_max(
        pos2(first, meter_top - 12.0),
        pos2(x - 3.0, meter_top - 5.0),
    );
    if f.clip {
        painter.rect_filled(clip, 2.0, theme::ERROR);
    } else {
        painter.rect(
            clip,
            2.0,
            m.p.background,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
    }

    if let Some(gr) = f.gr {
        // The limiter's gain reduction hangs down from 0 dB, in the accent.
        let gx = x + 3.0;
        let track = Rect::from_min_max(pos2(gx, meter_top), pos2(gx + bar_w, meter_bottom));
        painter.rect_filled(track, 2.0, m.p.background);
        let reduced = Rect::from_min_max(track.min, pos2(track.right(), y_of(gr)));
        painter.rect_filled(reduced, 2.0, m.p.accent);
        let label_y = meter_bottom + 16.0;
        painter.text(
            pos2(track.center().x, label_y),
            Align2::CENTER_CENTER,
            "GR",
            FontId::proportional(SMALL_SIZE),
            m.p.muted,
        );
    }
}
