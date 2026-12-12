//! The start screen (design §2.12) mockup: a large sheet over the dimmed shell, shown on
//! launch and from File → Start screen. It starts a new song from a template, opens the
//! demo songs and recent projects, lists the guided tours with their progress, and
//! offers the copy autosave kept after a crash (design §2.13).

use eframe::egui::{
    Align, Align2, Color32, FontFamily, FontId, Id, LayerId, Layout, Order, Painter, Rect, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_ADD, ICON_CHECK_CIRCLE, ICON_CLOSE, ICON_DESCRIPTION, ICON_FOLDER_OPEN, ICON_GRAPHIC_EQ,
    ICON_KEYBOARD, ICON_MUSIC_NOTE, ICON_PIANO, ICON_RESTORE, ICON_TUNE, ICON_VIEW_TIMELINE,
};

use super::compose;
use super::kit::{self, Look, Mock};
use crate::theme::{
    self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, SMALL_SIZE, TEXT_SIZE,
    TOOLBAR_ICON_SIZE,
};

/// The sheet's size, and the padding inside it.
const SHEET: Vec2 = Vec2::new(1120.0, 692.0);
const PAD: f32 = 32.0;
/// The left column's width, and the gap between the columns.
const LEFT_WIDTH: f32 = 632.0;
const COLUMN_GAP: f32 = 40.0;
/// Height of a section's heading row, and the space under it.
const HEADING_ROW: f32 = 24.0;
const HEADING_GAP: f32 = 12.0;
/// Height of a row in the recent and tour lists.
const LIST_ROW: f32 = 40.0;
/// The demo previews show the first eight bars.
const PREVIEW_BEATS: f32 = 8.0 * kit::BEATS_PER_BAR;

/// The templates, each with its instruments in track order.
const TEMPLATES: [(&str, &[&str]); 5] = [
    ("Empty", &[]),
    ("Piano solo", &["Piano"]),
    ("Classical trio", &["Piano", "Violin", "Flute"]),
    ("Folk band", &["Flute", "Guitar", "Bass", "Drums"]),
    ("Band", &["Piano", "Guitar", "Bass", "Drums"]),
];
/// The template picked for the new song.
const CHOSEN_TEMPLATE: usize = 2;

/// A demo song: its name, what it is, its tempo, and its tracks as preview lanes
/// (`None` for the Canon, which shows the sample song's real notes).
struct Demo {
    name: &'static str,
    about: &'static str,
    tempo: &'static str,
    lanes: Option<&'static [Lane]>,
}

/// How a made-up preview lane moves.
#[derive(Clone, Copy)]
enum Lane {
    /// A tune: a note every `step` beats from beat `from`, with a breath every two bars.
    Line { step: f32, from: f32 },
    /// A held note, two bars at a time.
    Hold,
    /// Three-note chords, one every two beats.
    Chords,
    /// Drum hits every `step` beats, low on the beat and high off it.
    Beat { step: f32 },
}

const DEMOS: [Demo; 3] = [
    Demo {
        name: "Canon in D",
        about: "Pachelbel · 5 tracks",
        tempo: "64 BPM",
        lanes: None,
    },
    Demo {
        name: "The Lantern Road",
        about: "A jig in D Dorian · 7 tracks",
        tempo: "76 BPM",
        // Flute, fiddle, drone, bass, frame drum, tambourine, tabor.
        lanes: Some(&[
            Lane::Line {
                step: 0.5,
                from: 8.0,
            },
            Lane::Line {
                step: 0.5,
                from: 16.0,
            },
            Lane::Hold,
            Lane::Line {
                step: 1.0,
                from: 0.0,
            },
            Lane::Beat { step: 1.0 },
            Lane::Beat { step: 0.5 },
            Lane::Beat { step: 2.0 },
        ]),
    },
    Demo {
        name: "Band demo",
        about: "Piano, guitar, bass, drums",
        tempo: "100 BPM",
        lanes: Some(&[
            Lane::Chords,
            Lane::Line {
                step: 0.5,
                from: 16.0,
            },
            Lane::Line {
                step: 1.0,
                from: 0.0,
            },
            Lane::Beat { step: 0.5 },
        ]),
    },
];

/// Recent projects: name, folder, and when they were last saved.
const RECENT: [(&str, &str, &str); 4] = [
    ("Canon in D", "~/Music/TinkerTone", "Today"),
    ("Harbour Lights", "~/Music/TinkerTone/Sketches", "Yesterday"),
    ("Jig for Mara", "~/Documents/Songs", "3 days ago"),
    ("Theme for a short film", "~/Projects/film-score", "12 Nov"),
];

/// The guided tours: icon, name, what it covers, steps done and steps in all.
const TOURS: [(MaterialIcon, &str, &str, u8, u8); 5] = [
    (
        ICON_PIANO,
        "First notes",
        "Play keys, write three notes, play them",
        1,
        5,
    ),
    (
        ICON_GRAPHIC_EQ,
        "Shape a sound",
        "Change an instrument's tone and envelope",
        0,
        6,
    ),
    (
        ICON_VIEW_TIMELINE,
        "Build a song",
        "Tracks, instruments and a repeated section",
        0,
        7,
    ),
    (
        ICON_TUNE,
        "Mix and export",
        "Balance the tracks, then export the song",
        0,
        5,
    ),
    (
        ICON_KEYBOARD,
        "Play in from a MIDI keyboard",
        "Connect a keyboard and record a take",
        0,
        4,
    ),
];

/// The start screen: the Compose layout, dimmed, under the start sheet.
pub fn screen(ui: &mut Ui) {
    let window = ui.ctx().content_rect();
    kit::shell(ui, |ui, m, area| {
        compose::layout(ui, m, area);
    });
    let m = Mock::of(ui);
    let layer = LayerId::new(Order::Foreground, Id::unique("start sheet"));
    ui.scope_builder(UiBuilder::new().layer_id(layer).max_rect(window), |ui| {
        ui.set_clip_rect(window);
        sheet(ui, &m, window);
    });
}

/// The dim layer over the window, and the sheet centred on it.
fn sheet(ui: &mut Ui, m: &Mock, window: Rect) {
    let painter = ui.painter().clone();
    painter.rect_filled(window, 0.0, scrim(m));
    let rect = Rect::from_center_size(window.center(), SHEET);
    painter.add(ui.visuals().window_shadow.as_shape(rect, PANEL_RADIUS));
    painter.rect(
        rect,
        PANEL_RADIUS,
        m.p.panel,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(PAD);
    let mut y = inner.top();
    header(
        ui,
        m,
        Rect::from_min_size(inner.min, vec2(inner.width(), 40.0)),
    );
    y += 40.0 + 24.0;
    recovered(
        ui,
        m,
        Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 56.0)),
    );
    y += 56.0 + 28.0;

    let left = Rect::from_min_max(
        pos2(inner.left(), y),
        pos2(inner.left() + LEFT_WIDTH, inner.bottom()),
    );
    let right = Rect::from_min_max(pos2(left.right() + COLUMN_GAP, y), inner.right_bottom());
    let first_row = new_song(ui, m, left).max(recent(ui, m, right));
    let second = first_row + 32.0;
    demo_songs(
        ui,
        m,
        Rect::from_min_max(pos2(left.left(), second), left.right_bottom()),
    );
    tours(
        ui,
        m,
        Rect::from_min_max(pos2(right.left(), second), right.right_bottom()),
    );
}

/// What dims the window behind a sheet: the background in the dark theme, the text
/// colour in the light one, partly transparent.
fn scrim(m: &Mock) -> Color32 {
    let (c, alpha) = if m.dark {
        (m.p.background, 200)
    } else {
        (m.p.text, 120)
    };
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// The sheet's title and greeting, and its close button.
fn header(ui: &mut Ui, m: &Mock, rect: Rect) {
    let p = ui.painter();
    let badge = Rect::from_min_size(rect.min, vec2(40.0, 40.0));
    p.rect_filled(badge, PANEL_RADIUS, m.soft(m.p.accent, 0.18));
    kit::icon_at(
        p,
        badge.center(),
        ICON_MUSIC_NOTE,
        TOOLBAR_ICON_SIZE,
        m.p.accent,
    );
    let x = badge.right() + 16.0;
    p.text(
        pos2(x, rect.top() + 10.0),
        Align2::LEFT_CENTER,
        "Welcome to TinkerTone",
        theme::heading_font(),
        m.p.text,
    );
    p.text(
        pos2(x, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        "Start a new song, pick up where you left off, or take a short tour.",
        body(),
        m.p.muted,
    );
    let close = Rect::from_min_size(
        pos2(rect.right() - 30.0, rect.top()),
        vec2(30.0, CONTROL_HEIGHT + 4.0),
    );
    row_at(ui, close, Layout::right_to_left(Align::Center), |ui| {
        kit::icon_button(ui, m, ICON_CLOSE, Look::Plain);
    });
}

/// The notice for a copy autosave kept after a crash, with Open and Discard
/// (design §2.13).
fn recovered(ui: &mut Ui, m: &Mock, rect: Rect) {
    let p = ui.painter();
    p.rect(
        rect,
        PANEL_RADIUS,
        m.soft(theme::WARNING, if m.dark { 0.10 } else { 0.12 }),
        Stroke::new(1.0, m.soft(theme::WARNING, 0.5)),
        StrokeKind::Inside,
    );
    let icon_colour = if m.dark {
        theme::WARNING
    } else {
        theme::mix(theme::WARNING, m.p.text, 0.35)
    };
    let centre = pos2(rect.left() + 32.0, rect.center().y);
    p.circle_filled(centre, 16.0, m.soft(theme::WARNING, 0.24));
    kit::icon_at(p, centre, ICON_RESTORE, TOOLBAR_ICON_SIZE, icon_colour);

    let x = centre.x + 32.0;
    let strong = FontId::new(TEXT_SIZE, FontFamily::Name(theme::SEMIBOLD.into()));
    let lead = p.text(
        pos2(x, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        "Recovered: Canon in D",
        strong,
        m.p.text,
    );
    p.text(
        pos2(lead.right(), rect.top() + 19.0),
        Align2::LEFT_CENTER,
        ", autosaved 2 min ago",
        body(),
        m.p.text,
    );
    p.text(
        pos2(x, rect.top() + 37.0),
        Align2::LEFT_CENTER,
        "TinkerTone closed unexpectedly. Open the recovered copy, or discard it to keep \
         the last saved version.",
        small(),
        m.p.muted,
    );
    let buttons = Rect::from_min_max(
        pos2(rect.center().x, rect.top()),
        pos2(rect.right() - 14.0, rect.bottom()),
    );
    row_at(ui, buttons, Layout::right_to_left(Align::Center), |ui| {
        kit::button(ui, m, "Open", Look::Accent);
        kit::button(ui, m, "Discard", Look::Plain);
    });
}

/// New song: the templates as cards, then tempo, time signature, length and Create.
/// Returns where the section ends.
fn new_song(ui: &mut Ui, m: &Mock, rect: Rect) -> f32 {
    section_heading(
        ui.painter(),
        m,
        rect,
        "New song",
        Some("Templates set up the tracks and instruments"),
    );
    let top = rect.top() + HEADING_ROW + HEADING_GAP;
    let gap = 8.0;
    let width = (rect.width() - gap * (TEMPLATES.len() - 1) as f32) / TEMPLATES.len() as f32;
    let height = 132.0;
    for (i, (name, instruments)) in TEMPLATES.iter().enumerate() {
        let card = Rect::from_min_size(
            pos2(rect.left() + i as f32 * (width + gap), top),
            vec2(width, height),
        );
        template_card(
            ui.painter(),
            m,
            card,
            name,
            instruments,
            i == CHOSEN_TEMPLATE,
        );
    }

    let row = Rect::from_min_size(
        pos2(rect.left(), top + height + 16.0),
        vec2(rect.width(), CONTROL_HEIGHT + 4.0),
    );
    row_at(ui, row, Layout::left_to_right(Align::Center), |ui| {
        kit::caption(ui, m, "Tempo");
        kit::field(ui, m, "120", 48.0);
        kit::caption(ui, m, "BPM");
        ui.add_space(12.0);
        kit::caption(ui, m, "Time signature");
        kit::combo(ui, m, "4/4", 64.0);
        ui.add_space(12.0);
        kit::caption(ui, m, "Length");
        kit::field(ui, m, "32 bars", 80.0);
    });
    row_at(ui, row, Layout::right_to_left(Align::Center), |ui| {
        kit::button(ui, m, "Create", Look::Accent);
    });
    row.bottom()
}

/// A template's card: its name, and a colour chip and name for each instrument, in the
/// colours its tracks get. The chosen one is outlined in the accent.
fn template_card(
    p: &Painter,
    m: &Mock,
    rect: Rect,
    name: &str,
    instruments: &[&str],
    chosen: bool,
) {
    let (fill, stroke) = if chosen {
        (m.soft(m.p.accent, 0.10), Stroke::new(1.5, m.p.accent))
    } else {
        (m.p.panel, Stroke::new(1.0, m.p.border))
    };
    p.rect(rect, PANEL_RADIUS, fill, stroke, StrokeKind::Inside);
    p.text(
        pos2(rect.left() + 12.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        name,
        body(),
        m.p.text,
    );
    if chosen {
        kit::icon_at(
            p,
            pos2(rect.right() - 18.0, rect.top() + 20.0),
            ICON_CHECK_CIRCLE,
            INLINE_ICON_SIZE,
            m.p.accent,
        );
    }
    let top = rect.top() + 40.0;
    if instruments.is_empty() {
        let blank = Rect::from_min_max(
            pos2(rect.left() + 12.0, top),
            pos2(rect.right() - 12.0, rect.bottom() - 12.0),
        );
        p.rect(
            blank,
            CONTROL_RADIUS,
            m.p.background,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
        kit::icon_at(
            p,
            blank.center() - vec2(0.0, 10.0),
            ICON_ADD,
            TOOLBAR_ICON_SIZE,
            m.p.muted,
        );
        p.text(
            blank.center() + vec2(0.0, 14.0),
            Align2::CENTER_CENTER,
            "No tracks yet",
            small(),
            m.p.muted,
        );
        return;
    }
    for (i, instrument) in instruments.iter().enumerate() {
        let y = top + 10.0 + i as f32 * 20.0;
        let chip = Rect::from_center_size(pos2(rect.left() + 14.0, y), vec2(4.0, 14.0));
        p.rect_filled(chip, 2.0, theme::TRACK_COLOURS[i]);
        p.text(
            pos2(chip.right() + 8.0, y),
            Align2::LEFT_CENTER,
            *instrument,
            body(),
            m.p.muted,
        );
    }
}

/// The demo songs as cards, each with a small picture of its tracks' notes.
fn demo_songs(ui: &mut Ui, m: &Mock, rect: Rect) {
    let p = ui.painter();
    section_heading(p, m, rect, "Demo songs", None);
    let top = rect.top() + HEADING_ROW + HEADING_GAP;
    let gap = 12.0;
    let width = (rect.width() - gap * (DEMOS.len() - 1) as f32) / DEMOS.len() as f32;
    for (i, demo) in DEMOS.iter().enumerate() {
        let card = Rect::from_min_max(
            pos2(rect.left() + i as f32 * (width + gap), top),
            pos2(
                rect.left() + i as f32 * (width + gap) + width,
                rect.bottom(),
            ),
        );
        p.rect(
            card,
            PANEL_RADIUS,
            m.p.panel,
            Stroke::new(1.0, m.p.border),
            StrokeKind::Inside,
        );
        let preview = Rect::from_min_max(
            card.left_top() + vec2(8.0, 8.0),
            pos2(card.right() - 8.0, card.bottom() - 52.0),
        );
        demo_preview(p, m, preview, demo);
        p.text(
            pos2(card.left() + 12.0, preview.bottom() + 18.0),
            Align2::LEFT_CENTER,
            demo.name,
            body(),
            m.p.text,
        );
        p.text(
            pos2(card.left() + 12.0, preview.bottom() + 36.0),
            Align2::LEFT_CENTER,
            demo.about,
            small(),
            m.p.muted,
        );
        p.text(
            pos2(card.right() - 12.0, preview.bottom() + 18.0),
            Align2::RIGHT_CENTER,
            demo.tempo,
            theme::number_font(),
            m.p.muted,
        );
    }
}

/// A demo's first eight bars as lanes of small notes in the track colours, like Arrange
/// in miniature.
fn demo_preview(p: &Painter, m: &Mock, rect: Rect, demo: &Demo) {
    p.rect_filled(rect, CONTROL_RADIUS, m.p.background);
    let lanes: Vec<Vec<(f32, f32, f32)>> = match demo.lanes {
        None => (0..kit::tracks().len()).map(canon_lane).collect(),
        Some(lanes) => lanes
            .iter()
            .enumerate()
            .map(|(i, &lane)| made_up_lane(lane, i as f32))
            .collect(),
    };
    let beats = PREVIEW_BEATS;
    let area = rect.shrink2(vec2(8.0, 6.0));
    let lane_height = area.height() / lanes.len() as f32;
    for (i, notes) in lanes.iter().enumerate() {
        let colour = theme::TRACK_COLOURS[i];
        let lane_top = area.top() + i as f32 * lane_height;
        let span = (lane_height - 6.0).max(0.0);
        for &(start, len, height) in notes.iter().filter(|n| n.0 < beats) {
            let x = area.left() + area.width() * start / beats;
            let w = (area.width() * len / beats - 0.5).max(1.5);
            let y = lane_top + 2.0 + span * (1.0 - height);
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 2.5)), 1.0, colour);
        }
    }
}

/// The sample song's notes on `track`: start, length and height in the lane (0..1).
fn canon_lane(track: usize) -> Vec<(f32, f32, f32)> {
    let notes = kit::notes(track);
    let low = notes.iter().map(|n| n.key).min().unwrap_or(0);
    let high = notes.iter().map(|n| n.key).max().unwrap_or(0);
    let range = f32::from(high.saturating_sub(low).max(1));
    notes
        .iter()
        .map(|n| (n.start, n.len, f32::from(n.key - low) / range))
        .collect()
}

/// Made-up notes for a demo's lane, shaped by its kind; `seed` varies the tune.
fn made_up_lane(lane: Lane, seed: f32) -> Vec<(f32, f32, f32)> {
    let beats = PREVIEW_BEATS;
    // A tune's contour: two slow waves, rounded to the steps of a scale.
    let contour = |t: f32| {
        let wave = 0.5 + 0.3 * (t * 0.4 + seed * 1.7).sin() + 0.15 * (t * 1.3 + seed).sin();
        (wave.clamp(0.0, 1.0) * 7.0).round() / 7.0
    };
    let mut out = Vec::new();
    match lane {
        Lane::Line { step, from } => {
            let mut t = from;
            while t < beats {
                if t % 8.0 < 8.0 - step {
                    out.push((t, step * 0.9, contour(t)));
                }
                t += step;
            }
        }
        Lane::Hold => {
            let mut t = 0.0;
            while t < beats {
                out.push((t, 7.5, 0.4));
                t += 8.0;
            }
        }
        Lane::Chords => {
            let mut t = 0.0;
            while t < beats {
                let root = contour(t) * 0.5;
                for n in 0..3 {
                    out.push((t, 1.8, root + n as f32 * 0.22));
                }
                t += 2.0;
            }
        }
        Lane::Beat { step } => {
            let mut t = 0.0;
            while t < beats {
                let on_beat = t.fract() == 0.0;
                out.push((t, 0.3, if on_beat { 0.15 } else { 0.75 }));
                t += step;
            }
        }
    }
    out
}

/// Recent projects: name, folder and when, with Open… for any other file. Returns
/// where the section ends.
fn recent(ui: &mut Ui, m: &Mock, rect: Rect) -> f32 {
    let p = ui.painter();
    section_heading(p, m, rect, "Recent", None);
    let open = p.text(
        pos2(rect.right(), rect.top() + HEADING_ROW / 2.0),
        Align2::RIGHT_CENTER,
        "Open…",
        body(),
        m.p.text,
    );
    kit::icon_at(
        p,
        pos2(open.left() - 6.0 - INLINE_ICON_SIZE / 2.0, open.center().y),
        ICON_FOLDER_OPEN,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    let list = Rect::from_min_size(
        pos2(rect.left(), rect.top() + HEADING_ROW + HEADING_GAP),
        vec2(rect.width(), LIST_ROW * RECENT.len() as f32),
    );
    list_box(p, m, list, RECENT.len());
    for (i, (name, folder, when)) in RECENT.iter().enumerate() {
        let row = list_row(list, i);
        kit::icon_at(
            p,
            pos2(row.left() + 20.0, row.center().y),
            ICON_DESCRIPTION,
            INLINE_ICON_SIZE,
            m.p.muted,
        );
        two_lines(p, m, row, 40.0, name, folder);
        p.text(
            pos2(row.right() - 12.0, row.center().y),
            Align2::RIGHT_CENTER,
            *when,
            small(),
            m.p.muted,
        );
    }
    list.bottom()
}

/// The guided tours, each with its progress.
fn tours(ui: &mut Ui, m: &Mock, rect: Rect) {
    let p = ui.painter();
    section_heading(p, m, rect, "Guided tours", None);
    let list = Rect::from_min_size(
        pos2(rect.left(), rect.top() + HEADING_ROW + HEADING_GAP),
        vec2(rect.width(), LIST_ROW * TOURS.len() as f32),
    );
    list_box(p, m, list, TOURS.len());
    for (i, &(icon, name, about, done, steps)) in TOURS.iter().enumerate() {
        let row = list_row(list, i);
        let started = done > 0;
        let tile =
            Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), vec2(28.0, 28.0));
        let (tile_fill, icon_colour) = if started {
            (m.soft(m.p.accent, 0.18), m.p.accent)
        } else {
            (m.p.raised, m.p.muted)
        };
        p.rect_filled(tile, CONTROL_RADIUS, tile_fill);
        kit::icon_at(p, tile.center(), icon, INLINE_ICON_SIZE, icon_colour);
        two_lines(p, m, row, 48.0, name, about);

        let bar = Rect::from_min_size(
            pos2(row.right() - 12.0 - 48.0, row.center().y - 2.0),
            vec2(48.0, 4.0),
        );
        p.rect_filled(bar, 2.0, m.p.border);
        if started {
            let filled = Rect::from_min_size(
                bar.min,
                vec2(
                    bar.width() * f32::from(done) / f32::from(steps),
                    bar.height(),
                ),
            );
            p.rect_filled(filled, 2.0, m.p.accent);
        }
        p.text(
            pos2(bar.left() - 8.0, row.center().y),
            Align2::RIGHT_CENTER,
            format!("{done}/{steps}"),
            theme::number_font(),
            if started { m.p.text } else { m.p.muted },
        );
    }
}

/// A section's heading at the top of `rect`, with an optional hint at its right.
fn section_heading(p: &Painter, m: &Mock, rect: Rect, title: &str, hint: Option<&str>) {
    let y = rect.top() + HEADING_ROW / 2.0;
    p.text(
        pos2(rect.left(), y),
        Align2::LEFT_CENTER,
        title,
        theme::heading_font(),
        m.p.text,
    );
    if let Some(hint) = hint {
        p.text(
            pos2(rect.right(), y),
            Align2::RIGHT_CENTER,
            hint,
            small(),
            m.p.muted,
        );
    }
}

/// A bordered list of `rows` rows, with a line between each.
fn list_box(p: &Painter, m: &Mock, rect: Rect, rows: usize) {
    p.rect(
        rect,
        PANEL_RADIUS,
        m.p.panel,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    for i in 1..rows {
        let y = rect.top() + i as f32 * LIST_ROW;
        p.hline(
            (rect.left() + 12.0)..=(rect.right() - 12.0),
            y,
            Stroke::new(1.0, m.p.border),
        );
    }
}

/// Row `i` of a list at `list`.
fn list_row(list: Rect, i: usize) -> Rect {
    Rect::from_min_size(
        pos2(list.left(), list.top() + i as f32 * LIST_ROW),
        vec2(list.width(), LIST_ROW),
    )
}

/// A name over a muted second line, `indent` in from the row's left edge.
fn two_lines(p: &Painter, m: &Mock, row: Rect, indent: f32, name: &str, detail: &str) {
    let x = row.left() + indent;
    p.text(
        pos2(x, row.top() + 13.0),
        Align2::LEFT_CENTER,
        name,
        body(),
        m.p.text,
    );
    p.text(
        pos2(x, row.top() + 28.0),
        Align2::LEFT_CENTER,
        detail,
        small(),
        m.p.muted,
    );
}

/// A child `Ui` over `rect`, laid out by `layout`, for kit controls placed by hand.
fn row_at(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui);
    });
}

fn body() -> FontId {
    FontId::proportional(TEXT_SIZE)
}

fn small() -> FontId {
    FontId::proportional(SMALL_SIZE)
}
