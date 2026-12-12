//! Assist levels (beta design §6.6, D15): how much the helpers do at first. The first launch
//! asks, on a sheet like the start screen's and before it; Settings changes the level, which
//! switches the helpers at once. Each helper keeps its own switch.

use eframe::egui::{Button, Context, Id, Modal, RichText, vec2};
use egui_material_icons::icons::ICON_SCHOOL;
use serde::{Deserialize, Serialize};

use crate::{actions, start, theme};

/// The sheet's widest.
const SHEET_WIDTH: f32 = 560.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Assist {
    /// Hints, Snap to scale, the chord helper and the demo songs' explanations on.
    Beginner,
    /// Hints and the demo songs' explanations on; Snap to scale and the chord helper off.
    #[default]
    Standard,
    /// Every helper off until switched on.
    Pro,
}

impl Assist {
    pub const ALL: [Assist; 3] = [Assist::Beginner, Assist::Standard, Assist::Pro];

    pub fn name(self) -> &'static str {
        match self {
            Assist::Beginner => "Beginner",
            Assist::Standard => "Standard",
            Assist::Pro => "Pro",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Assist::Beginner => {
                "For your first music. Hints ring notes that may sound wrong, Snap to scale keeps \
                 new notes in the song's key (its set of notes), the chord helper offers the \
                 key's chords, and the demo songs explain themselves."
            }
            Assist::Standard => {
                "Hints ring notes that may sound wrong, and the demo songs explain themselves; \
                 notes go where you put them, and the chord helper waits until you switch it \
                 on, leaving the Piano roll more room."
            }
            Assist::Pro => {
                "Every helper off until you switch it on: Snap to scale above the Piano roll; \
                 Chord helper, Hints and Song explanation in the View menu."
            }
        }
    }
}

/// The first launch's question: which level to start at. Returns the level chosen this
/// frame; closing the sheet chooses Standard.
pub fn ask(ctx: &Context) -> Option<Assist> {
    let visuals = ctx.global_style().visuals.clone();
    let p = theme::palette(&visuals);
    let width = (ctx.content_rect().width() - 2.0 * (start::MARGIN + start::PAD)).min(SHEET_WIDTH);
    let mut chosen = None;
    let modal = Modal::new(Id::unique("assist sheet"))
        .backdrop_color(start::scrim(&p, visuals.dark_mode))
        .frame(start::sheet_frame(&p, &visuals))
        .show(ctx, |ui| {
            ui.set_width(width);
            let line = "How much should the app point out as you write? File → Settings… \
                        changes it any time.";
            let close = "Starts at Standard. File → Settings… changes it.";
            if start::header(ui, &p, ICON_SCHOOL, "How much help?", line, close) {
                chosen = Some(Assist::Standard);
            }
            for level in Assist::ALL {
                ui.add_space(16.0);
                let button =
                    Button::new(level.name()).min_size(vec2(112.0, theme::CONTROL_HEIGHT + 4.0));
                let button = actions::describe(ui.add(button), level.name(), level.help(), Ok(()));
                if button.clicked() {
                    chosen = Some(level);
                }
                ui.label(RichText::new(level.help()).color(p.muted));
            }
        });
    if modal.should_close() {
        chosen.get_or_insert(Assist::Standard);
    }
    chosen
}
