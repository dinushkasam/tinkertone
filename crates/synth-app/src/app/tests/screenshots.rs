//! Screenshots of the app for the stores' listings (v0.3 design §6.1, §6.2): the real
//! window at 1280×800 points, rendered without one at 2 pixels a point (2560×1600, past the
//! Microsoft Store's 1366×768) into `docs/screenshots/`, once per theme:
//!
//! ```sh
//! cargo test -p synth-app screenshots -- --ignored
//! ```
//!
//! Flathub's MetaInfo (`tools/linux/*.metainfo.xml`) names them at the commit that last
//! changed them: push new renders, then point it at that commit (README, Flathub).

use eframe::egui::Theme;

use super::*;
use crate::mockups::HARNESS_MARGIN;

/// What one screenshot shows, set up in the window.
type Shot = fn(&mut Harness<'_, App>);

/// The window the screenshots show, in points: Flathub's and the Microsoft Store's 16:10.
const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);
/// Pixels a point, as on a high-density screen.
const SCALE: f32 = 2.0;

/// The window at [`SIZE`] in `theme`, on an offline output, the start screen open.
fn window_in(theme: Theme) -> Harness<'static, App> {
    let mut app = offline_app(None);
    app.files.answer_dialogs_in_tests();
    let mut h = Harness::builder()
        .with_size(SIZE + egui::Vec2::splat(2.0 * HARNESS_MARGIN))
        .with_theme(theme)
        .with_pixels_per_point(SCALE)
        .with_max_steps(12)
        .wgpu()
        .build_ui_state(
            theme::themed(|ui, app: &mut App| {
                app.read_keyboard(&ui.ctx().clone());
                app.draw(ui);
            }),
            app,
        );
    h.run();
    h
}

/// Opens demo song `name` from the start screen, with `dock`.
fn demo(h: &mut Harness<'_, App>, name: &str, dock: DockState<Tab>) {
    h.get_by_label(name).click();
    h.run();
    h.state_mut().dock = dock;
    h.run();
}

/// Compose with the band demo, its song explained in Arrange.
fn compose(h: &mut Harness<'_, App>) {
    demo(h, "Band demo", Layout::Compose.dock());
}

/// Sound alone, with the Canon's ground bass, a synthesized instrument.
fn sound(h: &mut Harness<'_, App>) {
    demo(h, "Canon in D", DockState::new(vec![Tab::Sound]));
    let track = (h.query_all_by_role_and_label(Role::Button, "Ground bass"))
        .map(|n| n.rect())
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the track's button");
    click_at(h, track.center());
}

/// The Mixer alone, with the band demo playing a moment of its chorus (bar 17), so the
/// meters show it: each shows the peak of the engine's last buffer.
fn mixer(h: &mut Harness<'_, App>) {
    demo(h, "Band demo", DockState::new(vec![Tab::Mixer]));
    let mut engine = last_engine();
    finish_bakes(h.state_mut());
    let chorus = h.state().project.tempo().map(48_000.0).sample(16 * BAR);
    let audio = h.state_mut().audio.as_mut().expect("an offline output");
    audio.seek(chorus);
    audio.play();
    for _ in 0..24 {
        render(&mut engine, 1024);
    }
    h.run_ok();
}

/// A first drum beat, its question answered and the first kick in.
fn lesson(h: &mut Harness<'_, App>) {
    h.get_by_label("Welcome to TinkerTone");
    h.state_mut().start.close();
    h.run();
    h.get_by_role_and_label(Role::Button, "Learn").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "A first drum beat")
        .scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::Button, "A first drum beat")
        .click();
    h.run();
    card_button(h, "Next");
    card_button(h, "The second");
    card_button(h, "Next");
    h.get_by_label("Kick, bar 1, step 1").click();
    h.run();
}

#[test]
#[ignore = "writes docs/screenshots: cargo test -p synth-app screenshots -- --ignored"]
fn screenshots_render_into_docs() {
    let shots: [(&str, Shot); 4] = [
        ("compose", compose),
        ("sound", sound),
        ("mixer", mixer),
        ("lesson", lesson),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, shoot) in shots {
        for (theme, suffix) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let mut h = window_in(theme);
            shoot(&mut h);
            // Nothing hovered, and no pointer drawn. A playing song keeps asking for frames,
            // so this stops after the harness's most.
            h.remove_cursor();
            h.run_ok();
            let full = h.render().expect("a wgpu adapter to render with");
            let px = |points: f32| (points * SCALE) as u32;
            let (m, size) = (px(HARNESS_MARGIN), SIZE * SCALE);
            let shot = image::imageops::crop_imm(&full, m, m, size.x as u32, size.y as u32);
            shot.to_image()
                .save(dir.join(format!("{name}-{suffix}.png")))
                .unwrap();
        }
    }
}
