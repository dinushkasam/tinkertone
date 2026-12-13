//! Static mockups of the MVP's interface (design §2, T4.2), drawn in the real theme with
//! sample data and rendered without a window into `docs/mockups/`, once per theme:
//!
//! ```sh
//! cargo test -p synth-app mockups -- --ignored
//! MOCKUP=sound cargo test -p synth-app mockups -- --ignored   # one screen
//! ```
//!
//! Nothing in them works: they show the look for approval before the views are built.

mod arrange;
mod compose;
mod kit;
mod library;
mod mixer;
mod piano_roll;
mod sound;
mod start;
mod tour;

use std::path::Path;

use eframe::egui::{Theme, Ui, Vec2};
use egui_kittest::Harness;

/// A function that draws one whole mockup into the window's `Ui`.
type Screen = fn(&mut Ui);

/// Every mockup, by file name.
const SCREENS: [(&str, Screen); 8] = [
    ("compose", compose::screen),
    ("arrange", arrange::screen),
    ("piano-roll", piano_roll::screen),
    ("sound", sound::screen),
    ("mixer", mixer::screen),
    ("library", library::screen),
    ("start", start::screen),
    ("tour", tour::screen),
];

/// The window the mockups show.
const SIZE: Vec2 = Vec2::new(1440.0, 900.0);
/// The harness keeps this margin around the `Ui` it hands out; the render is that much
/// larger and cropped back.
pub(crate) const HARNESS_MARGIN: f32 = 8.0;

fn render(screen: fn(&mut Ui), theme: Theme) -> image::RgbaImage {
    // The harness draws its first frame as it is built, so the fonts go in at the start
    // of that frame, before any text is laid out.
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size(SIZE + Vec2::splat(2.0 * HARNESS_MARGIN))
        .with_theme(theme)
        .wgpu()
        .build_ui(move |ui| {
            if !installed {
                crate::theme::install(ui.ctx());
                installed = true;
            }
            screen(ui);
        });
    harness.run();
    let full = harness.render().expect("a wgpu adapter to render with");
    let m = HARNESS_MARGIN as u32;
    image::imageops::crop_imm(&full, m, m, SIZE.x as u32, SIZE.y as u32).to_image()
}

#[test]
#[ignore = "writes docs/mockups: cargo test -p synth-app mockups -- --ignored"]
fn mockups_render_into_docs() {
    let only = std::env::var("MOCKUP").ok();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/mockups");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, screen) in SCREENS {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        for (theme, suffix) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let path = dir.join(format!("{name}-{suffix}.png"));
            render(screen, theme).save(&path).unwrap();
        }
    }
}
