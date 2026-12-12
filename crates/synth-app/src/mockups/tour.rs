//! A guided tour's step (design §2.12) mockup: over the Compose layout, the window is
//! dimmed except the piano roll's draw tool, which a spotlight rings, and a card beside
//! it says what to do. The step completes when the app sees a note drawn, so the card
//! has Back, Skip and Exit but no Next.

use eframe::egui::{
    Align, Align2, Color32, FontId, Id, LayerId, Layout, Order, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use egui_material_icons::icons::ICON_SCHOOL;

use super::compose;
use super::kit::{self, Look, Mock};
use crate::theme::{self, CONTROL_HEIGHT, INLINE_ICON_SIZE, PANEL_RADIUS, SMALL_SIZE, TEXT_SIZE};

/// The spotlight's margin around the control it shows.
const SPOT_MARGIN: f32 = 4.0;
/// The card's width, padding, and its gap below the spotlight.
const CARD_WIDTH: f32 = 360.0;
const CARD_PAD: f32 = 16.0;
const CARD_GAP: f32 = 16.0;
/// The step shown, and how many the tour has.
const STEP: usize = 2;
const STEPS: usize = 5;

/// The tour step: the Compose layout under the dim layer, the spotlight on the draw
/// tool, and the step's card.
pub fn screen(ui: &mut Ui) {
    let window = ui.ctx().content_rect();
    let mut target = Rect::NOTHING;
    kit::shell(ui, |ui, m, area| {
        let piano_roll = compose::layout(ui, m, area);
        // The piano roll's tools: select, draw, erase; the tour points at the second.
        let tools = kit::toolbar_tools(piano_roll, 3);
        target = Rect::from_min_size(
            pos2(tools.left() + 34.0, tools.top()),
            vec2(30.0, tools.height()),
        );
    });
    let m = Mock::of(ui);
    let layer = LayerId::new(Order::Foreground, Id::unique("tour spotlight"));
    ui.scope_builder(UiBuilder::new().layer_id(layer).max_rect(window), |ui| {
        ui.set_clip_rect(window);
        let hole = target.expand(SPOT_MARGIN);
        crate::tours::spotlight(ui.painter(), m.p.accent, scrim(&m), window, Some(hole), &[]);
        card(ui, &m, hole);
    });
}

/// What dims the window: the background in the dark theme, the text colour in the
/// light one, partly transparent.
fn scrim(m: &Mock) -> Color32 {
    let (c, alpha) = if m.dark {
        (m.p.background, 200)
    } else {
        (m.p.text, 110)
    };
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// The step's card under the spotlight, with a caret pointing up at it: the tour's
/// name and step, what to do, how the step ends, the progress dots, and Back, Skip and
/// Exit.
fn card(ui: &mut Ui, m: &Mock, hole: Rect) {
    let p = ui.painter().clone();
    let wrap = CARD_WIDTH - 2.0 * CARD_PAD;
    let text = p.layout(
        "Press 2 or click the pencil, then click in the piano roll to add a note.".to_owned(),
        FontId::proportional(TEXT_SIZE),
        m.p.text,
        wrap,
    );
    // Top to bottom: name row, title, text, hint, rule, buttons.
    let height = CARD_PAD
        + 20.0
        + 12.0
        + 20.0
        + 8.0
        + text.size().y
        + 12.0
        + 16.0
        + 16.0
        + 1.0
        + 12.0
        + CONTROL_HEIGHT
        + 4.0
        + 12.0;
    let left = (hole.left() - 12.0).max(ui.max_rect().left() + 8.0);
    let rect = Rect::from_min_size(
        pos2(left, hole.bottom() + CARD_GAP),
        vec2(CARD_WIDTH, height),
    );
    p.add(ui.visuals().window_shadow.as_shape(rect, PANEL_RADIUS));
    p.rect(
        rect,
        PANEL_RADIUS,
        m.p.panel,
        Stroke::new(1.0, m.p.border),
        StrokeKind::Inside,
    );
    caret(&p, m, pos2(hole.center().x, rect.top()));

    let x = rect.left() + CARD_PAD;
    let mut y = rect.top() + CARD_PAD;
    // The tour, and where in it this step is.
    kit::icon_at(
        &p,
        pos2(x + INLINE_ICON_SIZE / 2.0, y + 10.0),
        ICON_SCHOOL,
        INLINE_ICON_SIZE,
        m.p.accent,
    );
    p.text(
        pos2(x + INLINE_ICON_SIZE + 6.0, y + 10.0),
        Align2::LEFT_CENTER,
        "First notes",
        FontId::proportional(TEXT_SIZE),
        m.p.accent,
    );
    p.text(
        pos2(rect.right() - CARD_PAD, y + 10.0),
        Align2::RIGHT_CENTER,
        format!("Step {STEP} of {STEPS}"),
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    y += 20.0 + 12.0;
    p.text(
        pos2(x, y + 10.0),
        Align2::LEFT_CENTER,
        "Pick the draw tool",
        theme::heading_font(),
        m.p.text,
    );
    y += 20.0 + 8.0;
    let text_height = text.size().y;
    p.galley(pos2(x, y), text, m.p.text);
    y += text_height + 12.0;
    // The step ends by itself once the app sees a note.
    p.circle_filled(pos2(x + 4.0, y + 8.0), 3.0, m.p.accent);
    p.text(
        pos2(x + 14.0, y + 8.0),
        Align2::LEFT_CENTER,
        "Moves on by itself once your note appears",
        FontId::proportional(SMALL_SIZE),
        m.p.muted,
    );
    y += 16.0 + 16.0;
    p.hline(rect.x_range(), y, Stroke::new(1.0, m.p.border));
    y += 1.0 + 12.0;

    let row = Rect::from_min_max(
        pos2(x, y),
        pos2(rect.right() - CARD_PAD, y + CONTROL_HEIGHT + 4.0),
    );
    progress_dots(&p, m, pos2(x, row.center().y));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            kit::button(ui, m, "Skip", Look::Plain);
            kit::button(ui, m, "Back", Look::Plain);
            exit_button(ui, m);
        },
    );
}

/// The small triangle on the card's top edge, pointing up at the spotlight.
fn caret(p: &Painter, m: &Mock, tip_base: Pos2) {
    let half = 8.0;
    let left = tip_base + vec2(-half, 0.5);
    let right = tip_base + vec2(half, 0.5);
    let tip = tip_base - vec2(0.0, half);
    p.add(Shape::convex_polygon(
        vec![left, tip, right],
        m.p.panel,
        Stroke::NONE,
    ));
    let edge = Stroke::new(1.0, m.p.border);
    p.line_segment([left, tip], edge);
    p.line_segment([tip, right], edge);
}

/// The tour's progress: done steps soft, the current one a longer accent pill, the rest
/// in the border colour. `start` is the left end, vertically centred.
fn progress_dots(p: &Painter, m: &Mock, start: Pos2) {
    let mut x = start.x;
    for step in 1..=STEPS {
        let (width, colour) = match step.cmp(&STEP) {
            std::cmp::Ordering::Less => (6.0, m.soft(m.p.accent, 0.5)),
            std::cmp::Ordering::Equal => (16.0, m.p.accent),
            std::cmp::Ordering::Greater => (6.0, m.p.border),
        };
        let dot = Rect::from_min_size(pos2(x, start.y - 3.0), vec2(width, 6.0));
        p.rect_filled(dot, 3.0, colour);
        x = dot.right() + 6.0;
    }
}

/// Exit: a quiet text-only button, so it reads as leaving rather than a step.
fn exit_button(ui: &mut Ui, m: &Mock) {
    let font = FontId::proportional(TEXT_SIZE);
    let width = kit::text_width(ui, "Exit", &font) + 16.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, CONTROL_HEIGHT + 4.0),
        eframe::egui::Sense::hover(),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Exit",
        font,
        m.p.muted,
    );
}
