//! Custom egui widgets.

use eframe::egui::{
    Align, Context, EventFilter, FontId, Id, Key, Label, Layout, Modifiers, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, vec2,
};

use crate::actions::{self, Action};
use crate::theme;

pub mod arrange;
pub mod automation;
pub mod canvas;
pub mod curve_editor;
pub mod drum_grid;
pub mod harmonic_bars;
pub mod knob;
pub mod meter;
pub mod noise_bands;
pub mod partials_editor;
pub mod piano_roll;
pub mod spectrum;
pub mod timeline;
pub mod zone_map;

/// What a canvas worked by the pointer alone senses: clicks and drags, but not the focus,
/// so Tab passes it by (MVP design §2.3).
pub const POINTER_ONLY: Sense = Sense::CLICK.union(Sense::DRAG);

/// Readies canvas `id` for the keyboard, before it senses this frame's input: while it has
/// the focus, Enter and Space would click it wherever the pointer is, so they go.
pub fn unpressable(ui: &Ui, id: Id) {
    if ui.memory(|m| m.has_focus(id)) {
        ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter);
            i.consume_key(Modifiers::NONE, Key::Space);
        });
    }
}

/// While `response`'s canvas has the focus, the arrows pick another of its `count` items
/// as `selected`: up and right the next one, down and left the one before.
pub fn arrows_select(ui: &Ui, response: &Response, selected: &mut usize, count: usize) {
    let steps = arrow_steps(ui, response) as isize;
    if steps != 0 && count > 0 {
        *selected = selected.saturating_add_signed(steps).min(count - 1);
    }
}

/// Names the title bar of egui's window `window`, which drags the window and so takes the
/// focus, after the window's `title`: egui leaves it nameless.
pub fn name_title_bar(ctx: &Context, window: Id, title: &str) {
    let id = window.with("__title_click");
    if ctx.has_accesskit_node(id) {
        ctx.accesskit_node_builder(id, |node| {
            node.set_role(eframe::egui::accesskit::Role::TitleBar);
            node.set_label(title);
        });
    }
}

/// The keys a widget keeps while it has the focus, so they don't move the focus away:
/// all four arrows.
pub const ARROWS: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: false,
};

/// While `response` has the keyboard focus, its widget keeps the arrows and gets the steps
/// they ask for: up and right one more each, down and left one fewer.
pub fn arrow_steps(ui: &Ui, response: &Response) -> i32 {
    if !response.has_focus() {
        return 0;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, ARROWS));
    let presses = |keys: [Key; 2]| keys.map(|key| ui.input(|i| i.num_presses(key) as i32));
    let [up, right] = presses([Key::ArrowUp, Key::ArrowRight]);
    let [down, left] = presses([Key::ArrowDown, Key::ArrowLeft]);
    up + right - down - left
}

/// The accent ring around whatever the keyboard has reached (MVP design §2.3), drawn over
/// it in its own layer, so every control shows it the same way.
pub fn focus_ring(ctx: &Context) {
    let Some(widget) = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
    else {
        return;
    };
    let accent = theme::palette(&ctx.global_style().visuals).accent;
    // Kept to the part in sight, and the ring's width around it.
    let painter = ctx
        .layer_painter(widget.layer_id)
        .with_clip_rect(widget.interact_rect.expand(RING));
    let stroke = Stroke::new(RING, accent);
    painter.rect_stroke(
        widget.rect,
        theme::PANEL_RADIUS,
        stroke,
        StrokeKind::Outside,
    );
}

/// The focus ring's width, px.
const RING: f32 = 2.0;

/// Lays out `add` as one block in a wrapping row: when it doesn't fit in what is left of the
/// row, it moves to the next row whole, so a control keeps its label and value beside it.
/// The block asks for the width it had in the last frame; when that changes, the frame is
/// laid out again.
pub fn keep_together<R>(ui: &mut Ui, id_salt: &'static str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.make_persistent_id(id_salt);
    let width = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    let size = vec2(width, ui.spacing().interact_size.y);
    let block = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), add);
    let measured = block.response.rect.width();
    // Half a point of slack: rounding to pixels can change the width by a fraction as the
    // block moves, and it mustn't hop between rows for that.
    if (measured - width).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, measured));
        ui.ctx()
            .request_discard("a block in a wrapping row changed width");
    }
    block.inner
}

/// What a view with nothing in it yet says to do (MVP design §2.12): `text`, centred in
/// `rect` in the muted colour on the background, so grid lines don't run through it, over
/// a button for `action` if given. The text only senses hover, so a click on it reaches
/// the view beneath. True when the button is clicked.
pub fn empty_hint(ui: &mut Ui, rect: Rect, text: &str, action: Option<Action>) -> bool {
    let p = theme::palette(ui.visuals());
    let width = (rect.width() - 32.0).clamp(0.0, 420.0);
    let font = FontId::proportional(theme::TEXT_SIZE);
    let text_size = ui
        .painter()
        .layout(text.to_owned(), font, p.muted, width)
        .size();
    let spacing = ui.spacing();
    let button = action.map_or(0.0, |_| spacing.item_spacing.y + spacing.interact_size.y);
    let block = Rect::from_center_size(rect.center(), vec2(width, text_size.y + button));
    let backdrop = Rect::from_center_size(block.center(), vec2(text_size.x, block.height()));
    ui.painter().rect_filled(
        backdrop.expand2(vec2(16.0, 10.0)),
        theme::PANEL_RADIUS,
        p.background,
    );
    let layout = Layout::top_down(Align::Center);
    let mut child = ui.new_child(UiBuilder::new().max_rect(block).layout(layout));
    child.add(Label::new(RichText::new(text).color(p.muted)).selectable(false));
    action.is_some_and(|action| actions::button(&mut child, action, Ok(())))
}
