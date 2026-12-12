//! Shared parts of the mockups (MVP design §2): the shell around every view, the dock's
//! tab strips, small controls drawn in the theme, and the sample song every view shows.
//! Static drawings: nothing here responds to input.

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, LayerId, Layout, Margin, Order, Painter, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_ADD, ICON_EXPAND_MORE, ICON_FIBER_MANUAL_RECORD, ICON_GRAPHIC_EQ, ICON_LIBRARY_MUSIC,
    ICON_MORE_HORIZ, ICON_PIANO, ICON_PLAY_ARROW, ICON_REPEAT, ICON_STOP, ICON_TIMER, ICON_TUNE,
    ICON_VIEW_TIMELINE,
};

use crate::theme::{
    self, CHIP_RADIUS, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, Palette,
    SMALL_SIZE, TAB_HEIGHT, TOOLBAR_ICON_SIZE,
};

/// The theme a mockup is drawn in.
#[derive(Clone, Copy)]
pub struct Mock {
    pub p: Palette,
    pub dark: bool,
}

impl Mock {
    pub fn of(ui: &Ui) -> Self {
        Self {
            p: theme::palette(ui.visuals()),
            dark: ui.visuals().dark_mode,
        }
    }

    /// `colour` blended into the panel: `amount` 0 is the panel, 1 the colour.
    pub fn soft(&self, colour: Color32, amount: f32) -> Color32 {
        theme::mix(self.p.panel, colour, amount)
    }

    /// `colour` blended into the background, for content areas.
    pub fn soft_bg(&self, colour: Color32, amount: f32) -> Color32 {
        theme::mix(self.p.background, colour, amount)
    }
}

// ---------------------------------------------------------------------------------------
// The sample song

/// A track of the sample song.
pub struct SampleTrack {
    pub name: &'static str,
    pub instrument: &'static str,
    pub colour: Color32,
    pub mute: bool,
    pub solo: bool,
    pub armed: bool,
    /// What its meter shows, as a fraction of the −60 to 0 dB scale.
    pub level: f32,
}

/// The sample song's tracks: Pachelbel's Canon in D, as in the POC's demo.
pub fn tracks() -> [SampleTrack; 5] {
    let c = theme::TRACK_COLOURS;
    let track = |name, instrument, colour, level| SampleTrack {
        name,
        instrument,
        colour,
        mute: false,
        solo: false,
        armed: false,
        level,
    };
    [
        SampleTrack {
            armed: true,
            ..track("Violin", "Violin", c[0], 0.78)
        },
        track("Flute", "Flute", c[1], 0.7),
        SampleTrack {
            mute: true,
            ..track("Organ", "Organ", c[2], 0.0)
        },
        track("Continuo", "Grand piano", c[3], 0.62),
        track("Ground", "Bass", c[4], 0.68),
    ]
}

/// The track selected in every mockup.
pub const SELECTED: usize = 0;
pub const BEATS_PER_BAR: f32 = 4.0;
/// The song's length, bars.
pub const SONG_BARS: f32 = 24.0;
/// The loop: from the start of bar 5 to the start of bar 9 (5.1–9.1).
pub const LOOP: (f32, f32) = (16.0, 32.0);
/// Where the playhead is, in beats.
pub const PLAYHEAD: f32 = 26.5;

/// A note of the sample song: start and length in beats, MIDI key, velocity 0..1.
#[derive(Clone, Copy, Debug)]
pub struct SampleNote {
    pub start: f32,
    pub len: f32,
    pub key: u8,
    pub vel: f32,
}

/// The ground bass: D A B F♯ G D G A, a quarter note each, every two bars.
const GROUND: [u8; 8] = [50, 45, 47, 42, 43, 38, 43, 45];
/// The chords over it: D A Bm F♯m G D G A.
const CHORDS: [[u8; 3]; 8] = [
    [62, 66, 69],
    [61, 64, 69],
    [59, 62, 66],
    [57, 61, 66],
    [55, 59, 62],
    [54, 57, 62],
    [55, 59, 62],
    [57, 61, 64],
];
/// The canon's line: quarter notes for four bars, then eighths.
const QUARTERS: [u8; 16] = [
    78, 76, 74, 73, 71, 69, 71, 73, 74, 73, 71, 69, 67, 66, 67, 64,
];
const EIGHTHS: [u8; 16] = [
    74, 76, 78, 79, 81, 79, 78, 76, 74, 73, 71, 73, 74, 73, 71, 69,
];

/// The sample song's notes on `track`.
pub fn notes(track: usize) -> Vec<SampleNote> {
    let end = SONG_BARS * BEATS_PER_BAR;
    let vel = |i: usize| 0.62 + 0.3 * ((i * 7 % 11) as f32 / 10.0);
    let mut out = Vec::new();
    match track {
        // The canon: the violin from bar 3, the flute two bars later, the organ four.
        0..=2 => {
            let delay = 8.0 + 8.0 * track as f32;
            let mut t = delay;
            let mut i = 0;
            while t < end {
                let line_beat = t - delay;
                let (key, len) = if line_beat < 16.0 {
                    (QUARTERS[i % 16], 1.0)
                } else {
                    (EIGHTHS[i % 16], 0.5)
                };
                out.push(SampleNote {
                    start: t,
                    len,
                    key,
                    vel: vel(i),
                });
                t += len;
                i += 1;
            }
        }
        3 => {
            for i in 0..(end as usize) {
                for (n, &key) in CHORDS[i % 8].iter().enumerate() {
                    out.push(SampleNote {
                        start: i as f32,
                        len: 1.0,
                        key,
                        vel: vel(i + n),
                    });
                }
            }
        }
        _ => {
            for i in 0..(end as usize) {
                out.push(SampleNote {
                    start: i as f32,
                    len: 1.0,
                    key: GROUND[i % 8],
                    vel: vel(i),
                });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// The shell: transport bar, track list, status bar and the dock area

/// Window height of the transport bar, the track list's width, and the status bar's
/// height.
pub const TRANSPORT_HEIGHT: f32 = 48.0;
pub const TRACKS_WIDTH: f32 = 248.0;
pub const STATUS_HEIGHT: f32 = 28.0;
/// Gap between dock panes, and around them.
pub const GAP: f32 = 6.0;

/// The whole window: transport bar, track list and status bar around the dock area,
/// whose rectangle `dock` fills.
pub fn shell(ui: &mut Ui, dock: impl FnOnce(&mut Ui, &Mock, Rect)) {
    let m = Mock::of(ui);
    let bar = Frame::new()
        .fill(m.p.panel)
        .inner_margin(Margin::symmetric(12, 12));
    egui::Panel::top("mock transport")
        .exact_size(TRANSPORT_HEIGHT)
        .frame(bar)
        .show(ui, |ui| transport(ui, &m));
    egui::Panel::bottom("mock status")
        .exact_size(STATUS_HEIGHT)
        .frame(
            Frame::new()
                .fill(m.p.panel)
                .inner_margin(Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| status(ui, &m));
    egui::Panel::left("mock tracks")
        .exact_size(TRACKS_WIDTH)
        .frame(Frame::new().fill(m.p.panel).inner_margin(Margin::same(8)))
        .show(ui, |ui| track_list(ui, &m));
    egui::CentralPanel::default()
        .frame(Frame::new().fill(m.p.background))
        .show(ui, |ui| {
            let area = ui.max_rect().shrink(GAP);
            dock(ui, &m, area);
        });
}

fn transport(ui: &mut Ui, m: &Mock) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for menu in ["File", "Edit", "View", "Help"] {
            text_button(ui, m, menu);
        }
        divider(ui, m);
        ui.label(
            RichText::new("Canon in D")
                .font(theme::heading_font())
                .color(m.p.text),
        );
        ui.label(RichText::new("*").color(m.p.muted));
        divider(ui, m);
        let play = icon_button(ui, m, ICON_PLAY_ARROW, Look::Accent);
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::unique(PLAY_BUTTON), play));
        icon_button(ui, m, ICON_STOP, Look::Plain);
        icon_button_coloured(ui, m, ICON_FIBER_MANUAL_RECORD, theme::ERROR);
        icon_button(ui, m, ICON_TIMER, Look::On);
        divider(ui, m);
        field(ui, m, "64", 40.0);
        caption(ui, m, "BPM");
        combo(ui, m, "4/4", 64.0);
        divider(ui, m);
        icon_button(ui, m, ICON_REPEAT, Look::On);
        field(ui, m, "5.1", 48.0);
        caption(ui, m, "to");
        field(ui, m, "9.1", 48.0);
        divider(ui, m);
        caption(ui, m, "Length");
        field(ui, m, "24 bars", 72.0);
        caption(ui, m, "Snap");
        combo(ui, m, "1/16", 72.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            numbers(ui, m, "−3.0 dB");
            meter_h(ui, m, vec2(140.0, 10.0), 0.74, Some(0.05));
            caption(ui, m, "Master");
        });
    });
}

fn status(ui: &mut Ui, m: &Mock) {
    ui.horizontal_centered(|ui| {
        let small = |text: &str, colour| RichText::new(text).size(SMALL_SIZE).color(colour);
        ui.label(small(
            "Default Audio Device · 48 kHz · 512 samples · load 3 % · voices 12 · A–K play C4–C5",
            m.p.muted,
        ));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(small(
                "Double-click a lane to open it in Piano roll",
                m.p.muted,
            ));
        });
    });
}

fn track_list(ui: &mut Ui, m: &Mock) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Tracks")
                .font(theme::heading_font())
                .color(m.p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            icon_button(ui, m, ICON_ADD, Look::Plain);
        });
    });
    ui.add_space(4.0);
    for (i, track) in tracks().iter().enumerate() {
        track_row(ui, m, track, i == SELECTED);
    }
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let dashed = Stroke::new(1.0, m.p.border);
    painter.extend(Shape::dashed_line(
        &[
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ],
        dashed,
        4.0,
        3.0,
    ));
    let font = FontId::proportional(theme::TEXT_SIZE);
    let width = INLINE_ICON_SIZE + 6.0 + text_width(ui, "Track", &font);
    let left = rect.center().x - width / 2.0;
    icon_at(
        &painter,
        pos2(left + INLINE_ICON_SIZE / 2.0, rect.center().y),
        ICON_ADD,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    painter.text(
        pos2(left + INLINE_ICON_SIZE + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Track",
        font,
        m.p.muted,
    );
}

fn track_row(ui: &mut Ui, m: &Mock, track: &SampleTrack, selected: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, CONTROL_RADIUS, m.p.raised);
    }
    let chip = Rect::from_min_size(rect.left_top() + vec2(10.0, 12.0), vec2(4.0, 28.0));
    painter.rect_filled(chip, CHIP_RADIUS, track.colour);
    let text_left = chip.right() + 10.0;
    let dim = if track.mute { m.p.muted } else { m.p.text };
    painter.text(
        pos2(text_left, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        track.name,
        FontId::proportional(theme::TEXT_SIZE),
        dim,
    );
    painter.text(
        pos2(text_left, rect.top() + 35.0),
        Align2::LEFT_CENTER,
        track.instrument,
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    // M, S and the record arm, right-aligned.
    let mut x = rect.right() - 10.0;
    let centre_y = rect.top() + 22.0;
    let arm_colour = if track.armed {
        theme::ERROR
    } else {
        m.p.border
    };
    painter.circle_filled(pos2(x - 8.0, centre_y), 6.0, arm_colour);
    x -= 24.0;
    for (letter, on, colour) in [
        ("S", track.solo, m.p.accent),
        ("M", track.mute, theme::WARNING),
    ] {
        let r = Rect::from_center_size(pos2(x - 10.0, centre_y), vec2(20.0, 20.0));
        chip_toggle(&painter, m, r, letter, on, colour);
        x -= 24.0;
    }
    let meter = Rect::from_min_max(
        pos2(text_left, rect.bottom() - 8.0),
        pos2(rect.right() - 10.0, rect.bottom() - 5.0),
    );
    paint_meter_h(&painter, m, meter, track.level, None);
}

// ---------------------------------------------------------------------------------------
// The dock

/// The dock's tabs, in their usual order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Arrange,
    PianoRoll,
    Sound,
    Mixer,
    Library,
}

impl Tab {
    fn label(self) -> (&'static str, MaterialIcon) {
        match self {
            Tab::Arrange => ("Arrange", ICON_VIEW_TIMELINE),
            Tab::PianoRoll => ("Piano roll", ICON_PIANO),
            Tab::Sound => ("Sound", ICON_GRAPHIC_EQ),
            Tab::Mixer => ("Mixer", ICON_TUNE),
            Tab::Library => ("Library", ICON_LIBRARY_MUSIC),
        }
    }
}

/// `rect` split into a top part `top` high and the rest, `GAP` apart.
pub fn split_v(rect: Rect, top: f32) -> (Rect, Rect) {
    let a = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + top));
    let b = Rect::from_min_max(pos2(rect.left(), a.bottom() + GAP), rect.max);
    (a, b)
}

/// `rect` split into a left part `left` wide and the rest, `GAP` apart.
pub fn split_h(rect: Rect, left: f32) -> (Rect, Rect) {
    let a = Rect::from_min_max(rect.min, pos2(rect.left() + left, rect.bottom()));
    let b = Rect::from_min_max(pos2(a.right() + GAP, rect.top()), rect.max);
    (a, b)
}

/// A dock pane at `rect`: its tab strip, with `active` shown, and `content` drawn
/// below it in a child `Ui` clipped to the pane.
pub fn pane(
    ui: &mut Ui,
    m: &Mock,
    rect: Rect,
    tabs: &[Tab],
    active: Tab,
    content: impl FnOnce(&mut Ui, &Mock),
) {
    ui.painter().rect(
        rect,
        PANEL_RADIUS,
        m.p.panel,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    let strip = Rect::from_min_size(rect.min, vec2(rect.width(), TAB_HEIGHT));
    let painter = ui.painter_at(rect);
    let mut x = strip.left() + 8.0;
    for &tab in tabs {
        let (label, icon) = tab.label();
        let font = FontId::proportional(theme::TEXT_SIZE);
        let width = text_width(ui, label, &font) + INLINE_ICON_SIZE + 6.0 + 20.0;
        let r = Rect::from_min_size(pos2(x, strip.top()), vec2(width, TAB_HEIGHT));
        let colour = if tab == active { m.p.text } else { m.p.muted };
        icon_at(
            &painter,
            pos2(r.left() + 10.0 + INLINE_ICON_SIZE / 2.0, r.center().y),
            icon,
            INLINE_ICON_SIZE,
            if tab == active { m.p.accent } else { m.p.muted },
        );
        painter.text(
            pos2(r.left() + 10.0 + INLINE_ICON_SIZE + 6.0, r.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            colour,
        );
        if tab == active {
            let line = Rect::from_min_max(
                pos2(r.left() + 6.0, r.bottom() - 2.0),
                pos2(r.right() - 6.0, r.bottom()),
            );
            painter.rect_filled(line, 1.0, m.p.accent);
        }
        x = r.right() + 2.0;
    }
    icon_at(
        &painter,
        pos2(strip.right() - 18.0, strip.center().y),
        ICON_MORE_HORIZ,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    painter.hline(
        strip.x_range(),
        strip.bottom(),
        Stroke::new(1.0, m.p.border),
    );
    let body = Rect::from_min_max(
        pos2(rect.left() + 1.0, strip.bottom() + 1.0),
        rect.max - vec2(1.0, 1.0),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(body)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(body);
            content(ui, m);
        },
    );
}

/// Views with tools show them in a toolbar row this high at the top of their pane's
/// body, starting `TOOLBAR_INSET` from its left and top edges. Each tool is an
/// [`icon_button`] (30 × 28 px), 4 px apart; the tour points at the piano roll's.
pub const VIEW_TOOLBAR_HEIGHT: f32 = 36.0;
pub const TOOLBAR_INSET: f32 = 8.0;

/// The rectangle of the first `count` tools in a view's toolbar, for a pane at `pane`
/// (the whole pane, tab strip included).
pub fn toolbar_tools(pane: Rect, count: usize) -> Rect {
    let body_top = pane.top() + TAB_HEIGHT + 1.0;
    let width = count as f32 * 30.0 + count.saturating_sub(1) as f32 * 4.0;
    Rect::from_min_size(
        pos2(pane.left() + 1.0 + TOOLBAR_INSET, body_top + 4.0),
        vec2(width, CONTROL_HEIGHT + 4.0),
    )
}

/// A screen showing one view: the shell, and one pane holding every tab, with `tab`
/// shown.
pub fn single(ui: &mut Ui, tab: Tab, draw: fn(&mut Ui, &Mock)) {
    shell(ui, |ui, m, area| {
        let tabs = [
            Tab::Arrange,
            Tab::PianoRoll,
            Tab::Sound,
            Tab::Mixer,
            Tab::Library,
        ];
        pane(ui, m, area, &tabs, tab, draw);
    });
}

// ---------------------------------------------------------------------------------------
// Controls

/// How a toggle or button looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A plain raised button.
    Plain,
    /// Turned on: the accent, softly.
    On,
    /// The main action: filled with the accent.
    Accent,
}

/// Width of a text's layout in `font`.
pub fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

/// An icon centred at `centre`.
pub fn icon_at(
    painter: &Painter,
    centre: egui::Pos2,
    icon: MaterialIcon,
    size: f32,
    colour: Color32,
) {
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        icon.codepoint,
        FontId::new(size, icon.font_family()),
        colour,
    );
}

/// Where the transport bar's Play button was drawn this frame, under this key in the
/// context's temporary data, so a mockup can point at it.
pub const PLAY_BUTTON: &str = "mockup play button";

/// The Play button's rectangle, once the shell has drawn it this frame.
pub fn play_button(ui: &Ui) -> Option<Rect> {
    ui.ctx().data(|d| d.get_temp(Id::unique(PLAY_BUTTON)))
}

/// A tooltip below `anchor` (design §2.3): the label and its shortcut on the first line,
/// one line of help below.
pub fn tooltip(ui: &Ui, m: &Mock, anchor: Rect, label: &str, keys: &str, help: &str) {
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Tooltip, Id::unique("mockup tooltip")));
    let body = FontId::proportional(theme::TEXT_SIZE);
    let small = FontId::proportional(SMALL_SIZE);
    let line_width =
        text_width(ui, label, &body) + 12.0 + text_width(ui, keys, &theme::number_font()) + 12.0;
    let width = line_width.max(text_width(ui, help, &small)) + 24.0;
    let rect = Rect::from_min_size(anchor.left_bottom() + vec2(0.0, 8.0), vec2(width, 52.0));
    let shadow = ui.visuals().popup_shadow;
    painter.add(shadow.as_shape(rect, PANEL_RADIUS));
    painter.rect(
        rect,
        CONTROL_RADIUS,
        m.p.panel,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    let first = rect.top() + 17.0;
    painter.text(
        pos2(rect.left() + 12.0, first),
        Align2::LEFT_CENTER,
        label,
        body.clone(),
        m.p.text,
    );
    let key_left = rect.left() + 12.0 + text_width(ui, label, &body) + 12.0;
    let key = Rect::from_min_size(
        pos2(key_left, first - 9.0),
        vec2(text_width(ui, keys, &theme::number_font()) + 12.0, 18.0),
    );
    painter.rect_filled(key, CHIP_RADIUS, m.p.raised);
    painter.text(
        key.center(),
        Align2::CENTER_CENTER,
        keys,
        theme::number_font(),
        m.p.muted,
    );
    painter.text(
        pos2(rect.left() + 12.0, rect.top() + 37.0),
        Align2::LEFT_CENTER,
        help,
        small,
        m.p.muted,
    );
}

/// A toolbar button holding an icon; returns where it is.
pub fn icon_button(ui: &mut Ui, m: &Mock, icon: MaterialIcon, look: Look) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(30.0, CONTROL_HEIGHT + 4.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let (fill, colour) = match look {
        Look::Plain => (m.p.raised, m.p.text),
        Look::On => (m.soft(m.p.accent, 0.28), m.p.accent),
        Look::Accent => (m.p.accent, Color32::WHITE),
    };
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    icon_at(&painter, rect.center(), icon, TOOLBAR_ICON_SIZE, colour);
    rect
}

/// A toolbar button whose icon has a colour of its own.
pub fn icon_button_coloured(ui: &mut Ui, m: &Mock, icon: MaterialIcon, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(30.0, CONTROL_HEIGHT + 4.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CONTROL_RADIUS, m.p.raised);
    icon_at(
        &painter,
        rect.center(),
        icon,
        TOOLBAR_ICON_SIZE - 4.0,
        colour,
    );
}

/// A button that is only text, as in a menu bar.
pub fn text_button(ui: &mut Ui, m: &Mock, text: &str) {
    let font = FontId::proportional(theme::TEXT_SIZE);
    let width = text_width(ui, text, &font) + 16.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, m.p.text);
}

/// A rounded button with a label: raised, or filled with the accent as the main one.
pub fn button(ui: &mut Ui, m: &Mock, text: &str, look: Look) -> Rect {
    let font = FontId::proportional(theme::TEXT_SIZE);
    let width = text_width(ui, text, &font) + 24.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT + 4.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let (fill, colour) = match look {
        Look::Plain => (m.p.raised, m.p.text),
        Look::On => (m.soft(m.p.accent, 0.28), m.p.text),
        Look::Accent => (m.p.accent, Color32::WHITE),
    };
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, colour);
    rect
}

/// A value field: an inset box holding a number.
pub fn field(ui: &mut Ui, m: &Mock, text: &str, width: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    paint_field(ui.painter(), m, rect, text);
    rect
}

/// [`field`] painted at `rect`.
pub fn paint_field(painter: &Painter, m: &Mock, rect: Rect, text: &str) {
    painter.rect(
        rect,
        CONTROL_RADIUS,
        m.p.background,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        theme::number_font(),
        m.p.text,
    );
}

/// A drop-down: a field with a chevron.
pub fn combo(ui: &mut Ui, m: &Mock, text: &str, width: f32) -> Rect {
    let rect = field(ui, m, text, width);
    icon_at(
        ui.painter(),
        pos2(rect.right() - 12.0, rect.center().y),
        ICON_EXPAND_MORE,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    rect
}

/// A muted label beside a control.
pub fn caption(ui: &mut Ui, m: &Mock, text: &str) {
    ui.label(RichText::new(text).color(m.p.muted));
}

/// A readout in the number font.
pub fn numbers(ui: &mut Ui, m: &Mock, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::number_font())
            .color(m.p.text),
    );
}

/// A thin vertical line between groups of controls.
pub fn divider(ui: &mut Ui, m: &Mock) {
    let (rect, _) = ui.allocate_exact_size(vec2(17.0, 20.0), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0, m.p.border),
    );
}

/// A small square toggle with a letter, such as M or S.
pub fn chip_toggle(
    painter: &Painter,
    m: &Mock,
    rect: Rect,
    letter: &str,
    on: bool,
    colour: Color32,
) {
    let (fill, text) = if on {
        (colour, Color32::from_gray(20))
    } else {
        (m.p.raised, m.p.muted)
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
        letter,
        FontId::proportional(SMALL_SIZE),
        text,
    );
}

/// The meter colours at `fraction` of the −60 to 0 dB scale: green, then yellow from
/// −12 dB and red from −3 dB (design §2.2).
pub fn meter_colour(fraction: f32) -> Color32 {
    if fraction >= 57.0 / 60.0 {
        theme::ERROR
    } else if fraction >= 48.0 / 60.0 {
        theme::WARNING
    } else {
        theme::SUCCESS
    }
}

/// A horizontal meter filled to `level` (a fraction of the scale), with a peak line at
/// `level` plus `peak` when given.
pub fn meter_h(ui: &mut Ui, m: &Mock, size: Vec2, level: f32, peak: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_meter_h(ui.painter(), m, rect, level, peak);
}

/// [`meter_h`] painted at `rect`.
pub fn paint_meter_h(painter: &Painter, m: &Mock, rect: Rect, level: f32, peak: Option<f32>) {
    painter.rect_filled(rect, 2.0, m.p.background);
    let stops: [(f32, f32); 3] = [
        (0.0, 48.0 / 60.0),
        (48.0 / 60.0, 57.0 / 60.0),
        (57.0 / 60.0, 1.0),
    ];
    for (from, to) in stops {
        let end = to.min(level);
        if end > from {
            let r = Rect::from_min_max(
                pos2(rect.left() + rect.width() * from, rect.top()),
                pos2(rect.left() + rect.width() * end, rect.bottom()),
            );
            painter.rect_filled(r, 2.0, meter_colour(from));
        }
    }
    if let Some(extra) = peak {
        let at = (level + extra).min(1.0);
        let x = rect.left() + rect.width() * at;
        painter.vline(x, rect.y_range(), Stroke::new(2.0, meter_colour(at)));
    }
}

/// A vertical meter at `rect`, filled from the bottom to `level`.
pub fn paint_meter_v(painter: &Painter, m: &Mock, rect: Rect, level: f32, peak: Option<f32>) {
    painter.rect_filled(rect, 2.0, m.p.background);
    let stops: [(f32, f32); 3] = [
        (0.0, 48.0 / 60.0),
        (48.0 / 60.0, 57.0 / 60.0),
        (57.0 / 60.0, 1.0),
    ];
    for (from, to) in stops {
        let end = to.min(level);
        if end > from {
            let r = Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - rect.height() * end),
                pos2(rect.right(), rect.bottom() - rect.height() * from),
            );
            painter.rect_filled(r, 2.0, meter_colour(from));
        }
    }
    if let Some(extra) = peak {
        let at = (level + extra).min(1.0);
        let y = rect.bottom() - rect.height() * at;
        painter.hline(rect.x_range(), y, Stroke::new(2.0, meter_colour(at)));
    }
}

/// A rotary knob at `centre`: its track, the value's arc in the accent, and a label
/// and readout under it.
pub fn paint_knob(
    painter: &Painter,
    m: &Mock,
    centre: egui::Pos2,
    radius: f32,
    value: f32,
    label: &str,
    readout: &str,
) {
    use std::f32::consts::PI;
    let start = 0.75 * PI;
    let sweep = 1.5 * PI;
    let arc = |from: f32, to: f32| -> Vec<egui::Pos2> {
        let steps = 32;
        (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                centre + radius * vec2(a.cos(), a.sin())
            })
            .collect()
    };
    painter.add(Shape::line(
        arc(start, start + sweep),
        Stroke::new(3.0, m.p.border),
    ));
    painter.add(Shape::line(
        arc(start, start + sweep * value),
        Stroke::new(3.0, m.p.accent),
    ));
    painter.circle_filled(centre, radius - 6.0, m.p.raised);
    let a = start + sweep * value;
    painter.line_segment(
        [
            centre + (radius - 12.0) * vec2(a.cos(), a.sin()),
            centre + (radius - 6.0) * vec2(a.cos(), a.sin()),
        ],
        Stroke::new(2.0, m.p.text),
    );
    painter.text(
        centre + vec2(0.0, radius + 10.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    painter.text(
        centre + vec2(0.0, radius + 24.0),
        Align2::CENTER_CENTER,
        readout,
        theme::number_font(),
        m.p.text,
    );
}

/// A vertical fader in `rect`: its slot, and a cap at `value` (0 bottom, 1 top).
pub fn paint_fader(painter: &Painter, m: &Mock, rect: Rect, value: f32) {
    let slot = Rect::from_center_size(rect.center(), vec2(4.0, rect.height()));
    painter.rect_filled(slot, 2.0, m.p.background);
    let y = rect.bottom() - rect.height() * value;
    let filled = Rect::from_min_max(pos2(slot.left(), y), slot.max);
    painter.rect_filled(filled, 2.0, m.soft(m.p.accent, 0.6));
    let cap = Rect::from_center_size(pos2(rect.center().x, y), vec2(rect.width(), 14.0));
    painter.rect(
        cap,
        4,
        m.p.raised,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    painter.hline(cap.x_range().shrink(5.0), y, Stroke::new(2.0, m.p.text));
}
