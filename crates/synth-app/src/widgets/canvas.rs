//! What the Sound view's canvases and controls share (MVP design §2.2, as in its
//! mockup): the inset content area, its grid, soft fills in the track's colour, editable
//! points, key names, and the switches, buttons and segmented choices of its bars.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Align2, Color32, FontId, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::actions::{self, Action, Availability};
use crate::theme::{self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, Palette, SMALL_SIZE};

/// A key's name, such as `G#4`, with middle C as C4 (Inter has no ♯).
pub fn note_name(key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(key % 12)],
        i32::from(key / 12) - 1
    )
}

/// The key a name such as `G#4`, `g#4` or `C-1` stands for, if any.
pub fn parse_note(text: &str) -> Option<u8> {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let text = text.trim().to_uppercase();
    let split = text.find(|c: char| c == '-' || c.is_ascii_digit())?;
    let (name, octave) = text.split_at(split);
    let class = NAMES.iter().position(|&n| n == name)?;
    let octave: i32 = octave.parse().ok()?;
    let key = (octave + 1) * 12 + class as i32;
    u8::try_from(key).ok().filter(|&k| k <= 127)
}

pub fn is_black(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}

/// `colour` blended into the content background, for fills inside areas.
pub fn soft_bg(p: &Palette, colour: Color32, amount: f32) -> Color32 {
    theme::mix(p.background, colour, amount)
}

/// `colour` blended into the panel, for fills on cards.
pub fn soft(p: &Palette, colour: Color32, amount: f32) -> Color32 {
    theme::mix(p.panel, colour, amount)
}

/// Grid lines inside content areas.
pub fn grid(p: &Palette) -> Color32 {
    theme::mix(p.background, p.border, 0.75)
}

/// A content area, such as a curve editor's: the background, inset into the panel.
pub fn area(painter: &Painter, p: &Palette, rect: Rect) {
    painter.rect(
        rect,
        CONTROL_RADIUS,
        p.background,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
}

/// A small muted label inside an area's top-left corner.
pub fn corner_label(painter: &Painter, p: &Palette, area: Rect, text: &str) {
    painter.text(
        area.left_top() + vec2(8.0, 6.0),
        Align2::LEFT_TOP,
        text,
        FontId::proportional(SMALL_SIZE),
        p.muted,
    );
}

/// A line through `points` in `colour`, with the area between it and `base` (a y on
/// screen) filled with `fill`, if given.
pub fn curve(
    painter: &Painter,
    points: &[Pos2],
    base: Option<f32>,
    colour: Color32,
    fill: Color32,
) {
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
        painter.add(Shape::mesh(mesh));
    }
    painter.add(Shape::line(points.to_vec(), Stroke::new(1.5, colour)));
}

/// An editable point: a dot ringed with the content background.
pub fn point(painter: &Painter, p: &Palette, centre: Pos2, radius: f32, colour: Color32) {
    painter.circle_filled(centre, radius + 1.5, p.background);
    painter.circle_filled(centre, radius, colour);
}

/// The point under the pointer or being dragged: the accent, ringed.
pub fn hot_point(painter: &Painter, p: &Palette, centre: Pos2) {
    painter.circle_filled(centre, 6.0, p.background);
    painter.circle_stroke(centre, 5.0, Stroke::new(2.0, p.accent));
    painter.circle_filled(centre, 2.5, p.accent);
}

/// An on/off switch, 28 × 16, centred at `centre`: the accent while on. `name` names it
/// for screen readers and heads its tooltip, over `help`. True when clicked, which
/// switches `on`.
pub fn switch(ui: &mut Ui, centre: Pos2, id: Id, on: &mut bool, name: &str, help: &str) -> bool {
    let rect = Rect::from_center_size(centre, vec2(28.0, 16.0));
    let response = ui.interact(rect.expand(4.0), id, Sense::click());
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, true, state, name));
    let clicked = actions::describe(response, name, help, Ok(())).clicked();
    if clicked {
        *on = !*on;
    }
    let p = theme::palette(ui.visuals());
    let (fill, knob, x) = if *on {
        (p.accent, Color32::WHITE, rect.right() - 8.0)
    } else {
        (p.border, p.panel, rect.left() + 8.0)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    painter.circle_filled(pos2(x, centre.y), 5.5, knob);
    clicked
}

/// The width of an [`action_button`] for `action`.
pub fn button_width(ui: &Ui, action: Action) -> f32 {
    let icon = if action.info().icon.is_some() {
        INLINE_ICON_SIZE + 6.0
    } else {
        0.0
    };
    text_width(ui, action.label(), &FontId::proportional(theme::TEXT_SIZE)) + 24.0 + icon
}

/// A raised button for `action` with its top-left at `at`, its icon (if it has one) left
/// of its label, as in the Sound view's bars. Disabled while it can't run; the registry
/// gives its tooltip. True when clicked.
pub fn action_button(ui: &mut Ui, at: Pos2, action: Action, availability: Availability) -> bool {
    let rect = Rect::from_min_size(at, vec2(button_width(ui, action), CONTROL_HEIGHT + 4.0));
    let enabled = availability.is_ok();
    let label = action.label();
    // A child that can be disabled, so a disabled button says why on hover.
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    if !enabled {
        child.disable();
    }
    let id = ui.scope_id().with(("action button", label));
    let response = child.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let p = theme::palette(ui.visuals());
    let hovered = enabled && response.hovered();
    let fill = if hovered {
        theme::mix(p.raised, p.text, 0.08)
    } else {
        p.raised
    };
    let (text, icon) = if enabled {
        (p.text, p.muted)
    } else {
        (p.muted, theme::mix(p.raised, p.muted, 0.5))
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    let mut x = rect.left() + 12.0;
    if let Some(glyph) = action.info().icon {
        painter.text(
            pos2(x + INLINE_ICON_SIZE / 2.0, rect.center().y),
            Align2::CENTER_CENTER,
            glyph.codepoint,
            FontId::new(INLINE_ICON_SIZE, glyph.font_family()),
            icon,
        );
        x += INLINE_ICON_SIZE + 6.0;
    }
    painter.text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::TEXT_SIZE),
        text,
    );
    actions::tooltip(response, action, availability).clicked()
}

/// A row of equal segments across `rect`, one pressed: each with an optional icon, its
/// text (numbers in the number font) and its name. Each is a radio button that screen
/// readers know by its name; the caller adds tooltips and acts on clicks.
pub fn segments(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    items: &[(Option<egui_material_icons::MaterialIcon>, &str, &str)],
    on: usize,
) -> Vec<Response> {
    let p = theme::palette(ui.visuals());
    ui.painter().rect_filled(rect, CONTROL_RADIUS, p.raised);
    let seg = rect.width() / items.len() as f32;
    let mut responses = Vec::with_capacity(items.len());
    for (i, &(icon, label, name)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + seg * i as f32, rect.top()),
            vec2(seg, rect.height()),
        );
        let pressed = i == on;
        let response = ui.interact(r, id.with(i), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, pressed, name));
        let painter = ui.painter();
        if pressed {
            painter.rect_filled(r.shrink(2.0), 4.0, soft(&p, p.accent, theme::ON_ACCENT));
        } else {
            if response.hovered() {
                painter.rect_filled(r.shrink(2.0), 4.0, theme::mix(p.raised, p.text, 0.06));
            }
            if i > 0 && i != on + 1 {
                painter.vline(
                    r.left(),
                    r.y_range().shrink(6.0),
                    Stroke::new(1.0, p.border),
                );
            }
        }
        let colour = if pressed { p.text } else { p.muted };
        // Numbers, as Unison's, in the number font; words in the text font.
        let font = if label.chars().all(|c| c.is_ascii_digit()) {
            theme::number_font()
        } else {
            FontId::proportional(theme::TEXT_SIZE)
        };
        match icon {
            Some(icon) => {
                let total = INLINE_ICON_SIZE + 6.0 + text_width(ui, label, &font);
                let left = r.center().x - total / 2.0;
                painter.text(
                    pos2(left + INLINE_ICON_SIZE / 2.0, r.center().y),
                    Align2::CENTER_CENTER,
                    icon.codepoint,
                    FontId::new(INLINE_ICON_SIZE, icon.font_family()),
                    if pressed { p.accent } else { p.muted },
                );
                painter.text(
                    pos2(left + INLINE_ICON_SIZE + 6.0, r.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    font,
                    colour,
                );
            }
            None => {
                painter.text(r.center(), Align2::CENTER_CENTER, label, font, colour);
            }
        }
        responses.push(response);
    }
    responses
}

/// How wide `text` is in `font`.
pub fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE))
        .size()
        .x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_read_back_as_their_keys() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(68), "G#4");
        assert_eq!(note_name(0), "C-1");
        for key in 0..=127 {
            assert_eq!(parse_note(&note_name(key)), Some(key));
        }
        assert_eq!(parse_note(" g#4 "), Some(68));
        assert_eq!(parse_note("H4"), None);
        assert_eq!(parse_note("G10"), None);
    }
}
