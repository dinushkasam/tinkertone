//! TinkerTone, the desktop app.
// A release build on Windows opens no console window beside the app's own.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod assist;
mod audio;
mod autosave;
mod bake_worker;
mod crash;
mod dock;
mod explain;
mod export;
mod feedback;
mod file_menu;
mod hints;
mod history;
mod keyboard;
mod lessons;
mod library;
mod midi;
mod midi_file;
mod mixer;
#[cfg(test)]
mod mockups;
mod net;
mod presets;
mod project_file;
mod replace_file;
mod report;
mod settings;
mod shortcuts;
mod sound;
mod start;
mod theme;
mod tours;
mod tracks;
mod transport;
mod update;
mod widgets;

use std::path::{Path, PathBuf};

use eframe::egui;

/// In debug builds, allocating or freeing memory inside `assert_no_alloc` (the audio
/// callback) aborts the app.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The app's name, as people see it: the window's title.
pub const APP_NAME: &str = "TinkerTone";
/// The name eframe's storage folder is made from (`eframe::storage_dir`): the app's name
/// before it was TinkerTone, kept so settings, favourites, autosaves and reports stay where
/// they are (design §10).
const DATA_FOLDER_ID: &str = "Audio Synth POC";
/// The window's app ID on Linux (Wayland's app ID, X11's class): the Flatpaks', so the
/// desktop matches the window to its entry (design §8, Linux packages).
const WINDOW_APP_ID: &str = "io.github.dinushkasam.TinkerTone";
/// The app's icon at 256 px (`assets/icon/`, design §10): the window's, and on macOS the
/// Dock's. `tools/render-icon.py` renders it from `tinkertone.svg`.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon/tinkertone-256.png");

/// [`ICON_PNG`], decoded.
fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(ICON_PNG).expect("the icon is a PNG")
}

/// Opens the output the settings chose, and says what plays in the terminal.
fn start_audio(output: &audio::Output) -> Result<audio::Audio, String> {
    let audio = audio::Audio::start(output);
    match &audio {
        Ok(audio) => {
            let notice = audio.notice.as_deref().unwrap_or_default();
            eprintln!(
                "audio: {} on {} at {} Hz {notice}",
                audio.device, audio.host, audio.sample_rate
            );
        }
        Err(e) => eprintln!("no audio: {e}"),
    }
    audio
}

fn main() -> eframe::Result {
    // Settings, autosaves and reports go to eframe's storage folder (MVP design §3.4). A
    // panic from here on writes a crash report there (beta design §5.2).
    let data = data_folder();
    crash::install(data.as_deref());
    // A crash on purpose, so a shipped package's crash report can be checked (design §8).
    if std::env::args().skip(1).any(|arg| arg == crash::TEST_ARG) {
        crash::test_crash();
    }
    eframe::run_native(
        APP_NAME,
        native_options(data.as_deref()),
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            // The registry's Zoom in, Zoom out and Actual size take egui's zoom keys.
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            let app = app::App::new(start_audio, midi::Ports::SYSTEM, cc.storage, data);
            Ok(Box::new(app))
        }),
    )
}

/// The app's data folder: eframe's storage folder for [`DATA_FOLDER_ID`], such as
/// `~/.local/share/audiosynthpoc` on Linux. None where the system has none.
fn data_folder() -> Option<PathBuf> {
    eframe::storage_dir(DATA_FOLDER_ID)
}

/// The window's options: titled [`APP_NAME`], with the app's icon, and keeping eframe's
/// storage in `data`, the data folder, rather than in a folder eframe would name for the title.
fn native_options(data: Option<&Path>) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id(WINDOW_APP_ID)
            .with_icon(icon())
            .with_inner_size(app::DEFAULT_WINDOW),
        persistence_path: data.map(|data| data.join("app.ron")),
        // Ctrl+X, Ctrl+C and Ctrl+V come in as key presses, for the window's Cut, Copy and
        // Paste; text that takes them gets them back (`actions::give_clipboard_keys_to_text`).
        clipboard_shortcuts: false,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_folder_and_its_storage_file_are_where_they_were_before_the_rename() {
        let data = data_folder().expect("a data folder");
        assert_eq!(Some(&data), eframe::storage_dir("Audio Synth POC").as_ref());
        #[cfg(target_os = "linux")]
        assert_eq!(data.file_name().unwrap(), "audiosynthpoc");
        // Where eframe kept its storage before: `app.ron` in the folder of the old name.
        let options = native_options(Some(&data));
        assert_eq!(options.persistence_path, Some(data.join("app.ron")));
    }

    #[test]
    fn the_window_is_titled_tinkertone() {
        let options = native_options(None);
        assert_eq!(options.viewport.title.as_deref(), Some("TinkerTone"));
        assert_eq!(
            options.viewport.app_id.as_deref(),
            Some("io.github.dinushkasam.TinkerTone")
        );
        assert_eq!(options.persistence_path, None);
    }

    #[test]
    fn both_flatpaks_and_their_desktop_entry_have_the_windows_app_id() {
        // Otherwise the desktop shows the window without the entry's name and icon.
        let id = format!("\napp-id: {WINDOW_APP_ID}\n");
        assert!(
            include_str!("../../../tools/linux/io.github.dinushkasam.TinkerTone.yml").contains(&id)
        );
        assert!(
            include_str!("../../../tools/flathub/io.github.dinushkasam.TinkerTone.yml")
                .contains(&id)
        );
        let icon = format!("\nIcon={WINDOW_APP_ID}\n");
        assert!(
            include_str!("../../../tools/linux/io.github.dinushkasam.TinkerTone.desktop")
                .contains(&icon)
        );
    }

    #[test]
    fn the_window_has_the_apps_icon() {
        let options = native_options(None);
        assert_eq!(options.viewport.icon.as_deref(), Some(&icon()));
    }

    #[test]
    fn the_icon_decodes_at_256_px() {
        let icon = icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // Drawn, not blank: the background's blue at the centre's left.
        let at = |x: usize, y: usize| &icon.rgba[(y * 256 + x) * 4..][..4];
        assert_eq!(at(20, 128), [0x2F, 0x6F, 0xEB, 0xFF]);
    }
}
