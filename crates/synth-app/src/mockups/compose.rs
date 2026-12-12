//! The Compose layout (design §2.1): Arrange above Piano roll, with Library on the right.

use eframe::egui::{Rect, Ui};

use super::kit::{self, Mock, Tab};
use super::{arrange, library, piano_roll};

/// Library's width in the Compose layout.
const LIBRARY_WIDTH: f32 = 300.0;

/// The Compose layout, with the tooltip of the Play button showing (design §2.3).
pub fn screen(ui: &mut Ui) {
    kit::shell(ui, |ui, m, area| {
        layout(ui, m, area);
    });
    if let Some(play) = kit::play_button(ui) {
        let m = Mock::of(ui);
        kit::tooltip(
            ui,
            &m,
            play,
            "Play / Stop",
            "Space",
            "Plays from the playhead; press again to stop.",
        );
    }
}

/// Draws the Compose layout's panes in `area`, the dock area, and returns the Piano
/// roll's pane, which the tour points into.
pub fn layout(ui: &mut Ui, m: &Mock, area: Rect) -> Rect {
    let (main, library) = kit::split_h(area, area.width() - LIBRARY_WIDTH - kit::GAP);
    let (top, bottom) = kit::split_v(main, (main.height() * 0.44).round());
    kit::pane(
        ui,
        m,
        top,
        &[Tab::Arrange, Tab::Mixer],
        Tab::Arrange,
        arrange::draw,
    );
    kit::pane(
        ui,
        m,
        bottom,
        &[Tab::PianoRoll, Tab::Sound],
        Tab::PianoRoll,
        piano_roll::draw,
    );
    kit::pane(ui, m, library, &[Tab::Library], Tab::Library, library::draw);
    bottom
}
