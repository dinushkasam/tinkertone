//! The shortcut overview (MVP design §2.3, §2.4): a sheet over the dimmed window, opened
//! with Ctrl+/ or Help → Shortcut overview. It lists every command in the registry that
//! has a shortcut, by group, with its keys as its tooltip shows them, then the keys of the
//! computer-keyboard piano. Escape, a click beside it, or its close button closes it.

use eframe::egui::{
    Context, FontId, Id, Modal, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};
use egui_material_icons::icons::ICON_KEYBOARD;

use crate::actions::{self, Action, Group};
use crate::start::{self, MARGIN, PAD};
use crate::theme::{self, CHIP_RADIUS, PANEL_RADIUS, Palette, TEXT_SIZE};

/// The sheet's widest, inside its padding.
const WIDTH: f32 = 880.0;
/// The groups go in this many columns, this far apart.
const COLUMNS: usize = 3;
const GAP: f32 = 32.0;
/// A shortcut's row, at least, and the space under a group's heading and after its list.
const ROW: f32 = 32.0;
const HEADING_GAP: f32 = 8.0;
const GROUP_GAP: f32 = 24.0;

/// A group's title and its rows: each a name and its keys.
type Block = (&'static str, Vec<(String, Vec<String>)>);

/// Shows the overview while `open`, and clears `open` when it closes. `octave` is the one
/// the computer keyboard plays, as the status bar says.
pub fn show(ctx: &Context, open: &mut bool, octave: u8) {
    if !*open {
        return;
    }
    let visuals = ctx.global_style().visuals.clone();
    let p = theme::palette(&visuals);
    let window = ctx.content_rect();
    let width = (window.width() - 2.0 * (MARGIN + PAD)).min(WIDTH);
    let height = window.height() - 2.0 * (MARGIN + PAD);
    let blocks = blocks(ctx, octave);
    let modal = Modal::new(Id::unique("shortcut overview"))
        .backdrop_color(start::scrim(&p, visuals.dark_mode))
        .frame(start::sheet_frame(&p, &visuals))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_height(height);
            let line = "Menus and tooltips show these keys too. While you type in a field, keys \
                        without Ctrl go to the field.";
            let action = Action::ShortcutOverview;
            let keys = actions::keys_text(ctx, &action.keys()[0]);
            let help = format!(
                "Closes the overview. {keys} or Help → {} brings it back.",
                action.label()
            );
            let closed = start::header(ui, &p, ICON_KEYBOARD, action.label(), line, &help);
            ui.add_space(24.0);
            ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| columns(ui, &p, &blocks));
            closed
        });
    if modal.inner || modal.should_close() {
        *open = false;
    }
}

/// Every group of the registry's shortcuts, then the computer-keyboard piano's keys.
fn blocks(ctx: &Context, octave: u8) -> Vec<Block> {
    let mut blocks: Vec<Block> = (Group::ALL.iter())
        .map(|&group| {
            let rows = (Action::ALL.iter())
                .map(|action| action.info())
                .filter(|info| info.group == Some(group))
                .map(|info| {
                    let keys = info
                        .keys
                        .iter()
                        .map(|k| actions::keys_text(ctx, k))
                        .collect();
                    (info.label.to_owned(), keys)
                })
                .collect();
            (group.title(), rows)
        })
        .collect();
    let play = format!("Play C{octave}–C{}", octave + 1);
    blocks.push((
        "Computer-keyboard piano",
        vec![
            (play, vec!["A–K".to_owned()]),
            (
                "Octave down, up".to_owned(),
                vec!["Z".to_owned(), "X".to_owned()],
            ),
        ],
    ));
    blocks
}

/// The groups in columns, each group in the column with the fewest rows so far.
fn columns(ui: &mut Ui, p: &Palette, blocks: &[Block]) {
    let mut columns: [Vec<&Block>; COLUMNS] = Default::default();
    let mut rows = [0; COLUMNS];
    for block in blocks {
        let i = (0..COLUMNS).min_by_key(|&i| rows[i]).expect("a column");
        // A heading takes about two rows' room.
        rows[i] += block.1.len() + 2;
        columns[i].push(block);
    }
    let width = (ui.available_width() - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for column in &columns {
            ui.vertical(|ui| {
                ui.set_width(width);
                for (title, rows) in column {
                    group(ui, p, title, rows);
                }
            });
        }
    });
}

/// A group's heading over its rows, in a list like the start screen's.
fn group(ui: &mut Ui, p: &Palette, title: &str, rows: &[(String, Vec<String>)]) {
    ui.label(
        RichText::new(title)
            .font(theme::heading_font())
            .color(p.text),
    );
    ui.add_space(HEADING_GAP);
    let width = ui.available_width();
    // The keys' chips first, then the name wrapped in the room they leave: a name too long
    // for one line takes two, and its row grows to hold them.
    let laid: Vec<_> = (rows.iter())
        .map(|(label, keys)| {
            let painter = ui.painter();
            let chips: Vec<_> = (keys.iter())
                .map(|key| painter.layout_no_wrap(key.clone(), theme::number_font(), p.muted))
                .collect();
            let keys_width: f32 = chips.iter().map(|g| g.size().x + 12.0 + 4.0).sum();
            let room = width - 12.0 - 12.0 - keys_width - 4.0;
            let font = FontId::proportional(TEXT_SIZE);
            let name = painter.layout(label.clone(), font, p.text, room);
            let height = ROW.max(name.size().y + 12.0);
            (chips, name, height)
        })
        .collect();
    let total: f32 = laid.iter().map(|(.., height)| height).sum();
    let list = Rect::from_min_size(ui.cursor().min, vec2(width, total));
    ui.painter().rect(
        list,
        PANEL_RADIUS,
        p.panel,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, ((label, keys), (chips, name_galley, height))) in rows.iter().zip(laid).enumerate() {
        let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let name = format!("{label}: {}", keys.join(", "));
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
        let painter = ui.painter_at(row);
        if i > 0 {
            painter.hline(
                (row.left() + 12.0)..=(row.right() - 12.0),
                row.top(),
                Stroke::new(1.0, p.border),
            );
        }
        // The keys from the right, each in a chip as in a tooltip.
        let mut right = row.right() - 12.0;
        for galley in chips.into_iter().rev() {
            let chip = Rect::from_min_max(
                pos2(right - galley.size().x - 12.0, row.center().y - 10.0),
                pos2(right, row.center().y + 10.0),
            );
            painter.rect_filled(chip, CHIP_RADIUS, p.raised);
            let at = pos2(chip.left() + 6.0, chip.center().y - galley.size().y / 2.0);
            painter.galley(at, galley, p.muted);
            right = chip.left() - 4.0;
        }
        let at = pos2(
            row.left() + 12.0,
            row.center().y - name_galley.size().y / 2.0,
        );
        painter
            .with_clip_rect(row.with_max_x(right - 4.0))
            .galley(at, name_galley, p.text);
    }
    ui.add_space(GROUP_GAP);
}
