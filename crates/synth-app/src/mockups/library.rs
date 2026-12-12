//! The Library (design §2.11) view's mockup: the categories, search, favourite stars,
//! one instrument being tried, and how to use one. Narrow, as in the Compose layout,
//! it is a list grouped by category; wide, a category sidebar beside cards.

use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_AIR, ICON_ALBUM, ICON_APPS, ICON_EXPAND_MORE, ICON_LINE_WEIGHT, ICON_MUSIC_NOTE,
    ICON_PERSON, ICON_PIANO, ICON_SEARCH, ICON_SSID_CHART, ICON_STAR, ICON_STOP, ICON_TOUCH_APP,
};

use super::kit::{self, Mock, Tab};
use crate::theme::{
    self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, SMALL_SIZE, TEXT_SIZE,
    TOOLBAR_ICON_SIZE,
};

/// The Library alone, filling the dock.
pub fn screen(ui: &mut Ui) {
    kit::single(ui, Tab::Library, draw);
}

/// The categories, in order (design §2.11), with their icons.
const CATEGORIES: [(&str, MaterialIcon); 7] = [
    ("Keys", ICON_PIANO),
    ("Strings", ICON_LINE_WEIGHT),
    ("Woodwinds", ICON_AIR),
    ("Guitars", ICON_MUSIC_NOTE),
    ("Drums", ICON_ALBUM),
    ("Classic synth", ICON_SSID_CHART),
    ("My instruments", ICON_PERSON),
];

/// An instrument in the Library: its name, its category (an index into
/// [`CATEGORIES`]), a line about it, and whether it is a favourite.
struct Entry {
    name: &'static str,
    category: usize,
    detail: &'static str,
    star: bool,
}

const fn entry(name: &'static str, category: usize, detail: &'static str, star: bool) -> Entry {
    Entry {
        name,
        category,
        detail,
        star,
    }
}

/// The Library's instruments: the five recorded sets (design §5.4), the nine POC
/// presets as Classic synth, and two the user saved.
const INSTRUMENTS: [Entry; 16] = [
    entry("Grand piano", 0, "Recorded · Steinway B", true),
    entry("Violin", 1, "Recorded · Iowa", true),
    entry("Flute", 2, "Recorded · Iowa", false),
    entry("Acoustic guitar", 3, "Recorded · Iowa", false),
    entry("Drum kit", 4, "Recorded · VCSL", false),
    entry("Organ", 5, "Classic synth", false),
    entry("Chip square", 5, "Classic synth", false),
    entry("Piano-ish", 5, "Classic synth", false),
    entry("Bowed string", 5, "Classic synth", false),
    entry("Flute", 5, "Classic synth", false),
    entry("Bass", 5, "Classic synth", true),
    entry("Kick", 5, "Classic synth", false),
    entry("Snare", 5, "Classic synth", false),
    entry("Hi-hat", 5, "Classic synth", false),
    entry("Warm violin", 6, "Saved 12 Nov", true),
    entry("Glass bells", 6, "Saved 3 Oct", false),
];

/// The instrument being tried: an index into [`INSTRUMENTS`].
const TRYING: usize = 3;

/// How to use an instrument (design §2.11).
const USING_HINT: &str =
    "Double-click an instrument, or drag it onto a track, to use it. The track gets its own copy.";

/// Below this width the Library is a compact list.
const WIDE: f32 = 560.0;
/// Padding inside the pane, px.
const PAD: f32 = 12.0;

/// The view's content, drawn in the pane `ui` covers: a list when narrow, a sidebar and
/// cards when wide.
pub fn draw(ui: &mut Ui, m: &Mock) {
    let body = ui.max_rect();
    let painter = ui.painter();
    if body.width() < WIDE {
        narrow(painter, m, body);
    } else {
        wide(painter, m, body);
    }
}

/// The instruments in category `c`, with their indices.
fn in_category(c: usize) -> impl Iterator<Item = (usize, &'static Entry)> {
    INSTRUMENTS
        .iter()
        .enumerate()
        .filter(move |(_, e)| e.category == c)
}

// ---------------------------------------------------------------------------------------
// Narrow: the Compose layout's right pane

/// Height of a category's header row and of an instrument's row, px.
const ROW: f32 = 28.0;

/// The compact list: search and the favourites filter, the instruments grouped by
/// category, and the hint on using one at the bottom.
fn narrow(painter: &Painter, m: &Mock, body: Rect) {
    let inner = body.shrink(PAD);
    let filter = Rect::from_min_size(
        pos2(inner.right() - 30.0, inner.top()),
        vec2(30.0, CONTROL_HEIGHT + 4.0),
    );
    let search = Rect::from_min_max(inner.min, pos2(filter.left() - 4.0, filter.bottom()));
    search_field(painter, m, search);
    painter.rect_filled(filter, CONTROL_RADIUS, m.p.raised);
    kit::icon_at(
        painter,
        filter.center(),
        ICON_STAR,
        TOOLBAR_ICON_SIZE - 2.0,
        m.p.muted,
    );

    let footer = hint_footer(painter, m, body, inner.width() - INLINE_ICON_SIZE - 8.0);
    let mut y = search.bottom() + 8.0;
    for (c, &(name, icon)) in CATEGORIES.iter().enumerate() {
        if y + ROW > footer.top() {
            break;
        }
        let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), ROW));
        category_header(painter, m, row, name, icon, in_category(c).count());
        y += ROW;
        for (i, e) in in_category(c) {
            if y + ROW > footer.top() {
                break;
            }
            let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), ROW));
            instrument_row(painter, m, row, e, i == TRYING);
            y += ROW;
        }
    }
}

/// A category's header in the list: a chevron (expanded), its icon, its name and how
/// many instruments it has.
fn category_header(
    painter: &Painter,
    m: &Mock,
    row: Rect,
    name: &str,
    icon: MaterialIcon,
    count: usize,
) {
    let y = row.center().y + 1.0;
    kit::icon_at(
        painter,
        pos2(row.left() + 8.0, y),
        ICON_EXPAND_MORE,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    kit::icon_at(
        painter,
        pos2(row.left() + 28.0, y),
        icon,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    painter.text(
        pos2(row.left() + 42.0, y),
        Align2::LEFT_CENTER,
        name,
        FontId::new(TEXT_SIZE, theme::heading_font().family),
        m.p.text,
    );
    painter.text(
        pos2(row.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        count.to_string(),
        theme::number_font(),
        m.p.muted,
    );
}

/// An instrument's row in the list: its name and star; the one being tried is
/// highlighted, with a playing indicator and a stop button.
fn instrument_row(painter: &Painter, m: &Mock, row: Rect, e: &Entry, trying: bool) {
    let y = row.center().y;
    if trying {
        painter.rect_filled(row, CONTROL_RADIUS, m.soft(m.p.accent, 0.16));
        playing_bars(painter, m, pos2(row.left() + 28.0, y), 12.0);
    }
    painter.text(
        pos2(row.left() + 42.0, y),
        Align2::LEFT_CENTER,
        e.name,
        FontId::proportional(TEXT_SIZE),
        m.p.text,
    );
    let star = pos2(row.right() - 16.0, y);
    star_at(painter, m, star, e.star);
    if trying {
        kit::icon_at(
            painter,
            pos2(star.x - 24.0, y),
            ICON_STOP,
            INLINE_ICON_SIZE + 2.0,
            m.p.accent,
        );
        painter.text(
            pos2(star.x - 36.0, y),
            Align2::RIGHT_CENTER,
            "Playing",
            FontId::proportional(SMALL_SIZE),
            m.p.accent,
        );
    }
}

// ---------------------------------------------------------------------------------------
// Wide: the Library on its own

/// The sidebar's width, px.
const SIDEBAR: f32 = 224.0;
/// A sidebar row's height, px.
const SIDE_ROW: f32 = 32.0;
/// A card's height and its narrowest width, and the gap between cards, px.
const CARD_HEIGHT: f32 = 96.0;
const CARD_MIN: f32 = 164.0;
const CARD_GAP: f32 = 12.0;
/// A section heading's height, and the gap between bands of sections, px.
const SECTION_HEAD: f32 = 28.0;
const BAND_GAP: f32 = 20.0;
/// The footer's height, px.
const FOOTER: f32 = 48.0;

/// The sidebar of categories beside the cards, grouped by category, with the
/// instrument being tried and the hint on using one in a footer.
fn wide(painter: &Painter, m: &Mock, body: Rect) {
    let sidebar = Rect::from_min_size(body.min, vec2(SIDEBAR, body.height()));
    painter.vline(
        sidebar.right(),
        body.y_range(),
        Stroke::new(1.0, m.p.border),
    );
    side_bar(painter, m, sidebar);

    let main = Rect::from_min_max(pos2(sidebar.right() + 1.0, body.top()), body.max);
    let footer = Rect::from_min_max(pos2(main.left(), main.bottom() - FOOTER), main.max);
    wide_footer(painter, m, footer);

    let inner = Rect::from_min_max(
        main.min + vec2(16.0, 16.0),
        pos2(main.right() - 16.0, footer.top()),
    );
    let title = painter.text(
        pos2(inner.left(), inner.top() + 12.0),
        Align2::LEFT_CENTER,
        "All instruments",
        theme::heading_font(),
        m.p.text,
    );
    painter.text(
        pos2(title.right() + 12.0, title.center().y + 1.0),
        Align2::LEFT_CENTER,
        format!(
            "{} instruments · {} favourites",
            INSTRUMENTS.len(),
            INSTRUMENTS.iter().filter(|e| e.star).count()
        ),
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );

    // Sections flow in bands: side by side while they fit on one row of cards.
    let cols = (((inner.width() + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor() as usize).max(1);
    let card_w = (inner.width() - (cols - 1) as f32 * CARD_GAP) / cols as f32;
    let col_x = |col: usize| inner.left() + col as f32 * (card_w + CARD_GAP);
    let mut top = inner.top() + 40.0;
    let mut col = 0;
    let mut band_rows = 0;
    for (c, &(name, _)) in CATEGORIES.iter().enumerate() {
        let count = in_category(c).count();
        let rows = count.div_ceil(cols);
        if col > 0 && (col + count > cols || rows > 1) {
            top += band_height(band_rows) + BAND_GAP;
            col = 0;
            band_rows = 0;
        }
        painter.text(
            pos2(col_x(col), top + 10.0),
            Align2::LEFT_CENTER,
            name,
            FontId::new(TEXT_SIZE, theme::heading_font().family),
            m.p.muted,
        );
        for (n, (i, e)) in in_category(c).enumerate() {
            let card = Rect::from_min_size(
                pos2(
                    col_x(col + n % cols),
                    top + SECTION_HEAD + (n / cols) as f32 * (CARD_HEIGHT + CARD_GAP),
                ),
                vec2(card_w, CARD_HEIGHT),
            );
            instrument_card(painter, m, card, e, i == TRYING);
        }
        col += count.min(cols);
        band_rows = band_rows.max(rows);
    }
}

/// The height of a band of sections whose tallest has `rows` rows of cards.
fn band_height(rows: usize) -> f32 {
    SECTION_HEAD + rows as f32 * (CARD_HEIGHT + CARD_GAP) - CARD_GAP
}

/// The sidebar: search, All instruments (shown) and Favourites, then each category
/// with its count.
fn side_bar(painter: &Painter, m: &Mock, rect: Rect) {
    let inner = rect.shrink(PAD);
    let search = Rect::from_min_size(inner.min, vec2(inner.width(), CONTROL_HEIGHT + 4.0));
    search_field(painter, m, search);
    let mut y = search.bottom() + 12.0;
    let favourites = INSTRUMENTS.iter().filter(|e| e.star).count();
    for (name, icon, count, shown) in [
        ("All instruments", ICON_APPS, INSTRUMENTS.len(), true),
        ("Favourites", ICON_STAR, favourites, false),
    ] {
        let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), SIDE_ROW));
        side_row(painter, m, row, name, icon, count, shown);
        y += SIDE_ROW + 2.0;
    }
    y += 6.0;
    painter.hline(inner.x_range(), y, Stroke::new(1.0, m.p.border));
    y += 8.0;
    painter.text(
        pos2(inner.left() + 8.0, y + 10.0),
        Align2::LEFT_CENTER,
        "Categories",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    y += 24.0;
    for (c, &(name, icon)) in CATEGORIES.iter().enumerate() {
        let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), SIDE_ROW));
        side_row(painter, m, row, name, icon, in_category(c).count(), false);
        y += SIDE_ROW + 2.0;
    }
}

/// A sidebar row: icon, name and count; the one shown is in the accent.
fn side_row(
    painter: &Painter,
    m: &Mock,
    row: Rect,
    name: &str,
    icon: MaterialIcon,
    count: usize,
    shown: bool,
) {
    if shown {
        painter.rect_filled(row, CONTROL_RADIUS, m.soft(m.p.accent, 0.16));
    }
    let y = row.center().y;
    kit::icon_at(
        painter,
        pos2(row.left() + 18.0, y),
        icon,
        INLINE_ICON_SIZE + 2.0,
        if shown { m.p.accent } else { m.p.muted },
    );
    painter.text(
        pos2(row.left() + 36.0, y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(TEXT_SIZE),
        m.p.text,
    );
    painter.text(
        pos2(row.right() - 10.0, y),
        Align2::RIGHT_CENTER,
        count.to_string(),
        theme::number_font(),
        m.p.muted,
    );
}

/// An instrument's card: its category's icon, its star, its name and a line about it.
/// The one being tried has the accent's outline and a playing indicator.
fn instrument_card(painter: &Painter, m: &Mock, card: Rect, e: &Entry, trying: bool) {
    let (fill, stroke) = if trying {
        (m.soft(m.p.accent, 0.1), Stroke::new(1.5, m.p.accent))
    } else {
        (m.p.panel, Stroke::new(1.0, m.p.border))
    };
    painter.rect(card, theme::PANEL_RADIUS, fill, stroke, StrokeKind::Inside);
    let tile = Rect::from_min_size(card.min + vec2(12.0, 12.0), vec2(36.0, 36.0));
    if trying {
        painter.rect_filled(tile, CONTROL_RADIUS, m.soft(m.p.accent, 0.24));
        playing_bars(painter, m, tile.center(), 16.0);
    } else {
        painter.rect_filled(tile, CONTROL_RADIUS, m.p.raised);
        kit::icon_at(
            painter,
            tile.center(),
            CATEGORIES[e.category].1,
            TOOLBAR_ICON_SIZE,
            m.p.muted,
        );
    }
    let star = pos2(card.right() - 20.0, tile.center().y);
    star_at(painter, m, star, e.star);
    if trying {
        let stop = Rect::from_center_size(pos2(star.x - 30.0, star.y), vec2(28.0, 28.0));
        painter.rect_filled(stop, CONTROL_RADIUS, m.p.accent);
        kit::icon_at(
            painter,
            stop.center(),
            ICON_STOP,
            INLINE_ICON_SIZE + 2.0,
            Color32::WHITE,
        );
    }
    let left = card.left() + 12.0;
    painter.text(
        pos2(left, card.top() + 64.0),
        Align2::LEFT_CENTER,
        e.name,
        FontId::proportional(TEXT_SIZE),
        m.p.text,
    );
    let (detail, colour) = if trying {
        ("Playing a short phrase", m.p.accent)
    } else {
        (e.detail, m.p.muted)
    };
    painter.text(
        pos2(left, card.top() + 81.0),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(SMALL_SIZE),
        colour,
    );
}

/// The wide footer: the instrument being tried at the left, the hint on using one at
/// the right.
fn wide_footer(painter: &Painter, m: &Mock, footer: Rect) {
    painter.hline(footer.x_range(), footer.top(), Stroke::new(1.0, m.p.border));
    let y = footer.center().y;
    let left = footer.left() + 16.0;
    playing_bars(painter, m, pos2(left + 8.0, y), 14.0);
    let trying = painter.text(
        pos2(left + 24.0, y),
        Align2::LEFT_CENTER,
        "Trying",
        FontId::proportional(TEXT_SIZE),
        m.p.muted,
    );
    painter.text(
        pos2(trying.right() + 6.0, y),
        Align2::LEFT_CENTER,
        INSTRUMENTS[TRYING].name,
        FontId::proportional(TEXT_SIZE),
        m.p.text,
    );

    let hint = painter.text(
        pos2(footer.right() - 16.0, y),
        Align2::RIGHT_CENTER,
        USING_HINT,
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    kit::icon_at(
        painter,
        pos2(hint.left() - 14.0, y),
        ICON_TOUCH_APP,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
}

// ---------------------------------------------------------------------------------------
// Shared parts

/// The search field, empty, with its icon and placeholder.
fn search_field(painter: &Painter, m: &Mock, rect: Rect) {
    painter.rect(
        rect,
        CONTROL_RADIUS,
        m.p.background,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    kit::icon_at(
        painter,
        pos2(rect.left() + 16.0, rect.center().y),
        ICON_SEARCH,
        INLINE_ICON_SIZE + 2.0,
        m.p.muted,
    );
    painter.text(
        pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Search instruments",
        FontId::proportional(TEXT_SIZE),
        m.p.muted,
    );
}

/// The narrow footer, along the bottom of `body`: the hint on using an instrument,
/// wrapped to `width`. Returns its rectangle.
fn hint_footer(painter: &Painter, m: &Mock, body: Rect, width: f32) -> Rect {
    let galley = painter.layout(
        USING_HINT.to_owned(),
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
        width,
    );
    let height = galley.size().y + 2.0 * PAD;
    let footer = Rect::from_min_max(pos2(body.left(), body.bottom() - height), body.max);
    painter.hline(footer.x_range(), footer.top(), Stroke::new(1.0, m.p.border));
    let left = footer.left() + PAD;
    kit::icon_at(
        painter,
        pos2(left + INLINE_ICON_SIZE / 2.0, footer.top() + PAD + 7.0),
        ICON_TOUCH_APP,
        INLINE_ICON_SIZE,
        m.p.muted,
    );
    painter.galley(
        pos2(left + INLINE_ICON_SIZE + 8.0, footer.top() + PAD),
        galley,
        m.p.muted,
    );
    footer
}

/// A favourite's star in the accent; a faint one where it is not.
fn star_at(painter: &Painter, m: &Mock, centre: Pos2, on: bool) {
    let colour = if on {
        m.p.accent
    } else {
        m.soft(m.p.muted, 0.25)
    };
    kit::icon_at(painter, centre, ICON_STAR, INLINE_ICON_SIZE + 2.0, colour);
}

/// The playing indicator: four bars of an equaliser, `height` tall, centred at
/// `centre`.
fn playing_bars(painter: &Painter, m: &Mock, centre: Pos2, height: f32) {
    let bar = 3.0;
    let gap = 2.0;
    let left = centre.x - (4.0 * bar + 3.0 * gap) / 2.0;
    let bottom = centre.y + height / 2.0;
    for (i, h) in [0.55, 1.0, 0.75, 0.4].into_iter().enumerate() {
        let x = left + i as f32 * (bar + gap);
        let r = Rect::from_min_max(pos2(x, bottom - height * h), pos2(x + bar, bottom));
        painter.rect_filled(r, 1.5, m.p.accent);
    }
}
