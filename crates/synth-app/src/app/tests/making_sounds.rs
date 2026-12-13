//! Tier 3's Making sounds lessons (v0.3 design §4), each driven to its end through the
//! window at the size it opens at, as tiers 1 and 2's are (`first_music`): by the mouse in
//! the Library and the Sound tab, and the computer keyboard playing the sound, through a
//! wrong answer and unmet checks whose lines are checked word for word, the card clear of
//! each spotlit control.

use super::first_music::{
    answer, clear_of_the_spotlight, done, finish, lesson, lesson_in, next, play, says, write,
};
use super::songwriting::{pick_track, show_tab};
use super::*;

/// Step `at` waits for a key played, and A on the computer keyboard does it.
fn hear(h: &mut Harness<'_, App>, at: usize) {
    clear_of_the_spotlight(h);
    says(
        h,
        at,
        "Play a few keys: A, S and D on your computer keyboard, or the keys along Sound's \
         bottom edge.",
    );
    h.key_press(Key::A);
    h.run();
    done(h, at);
}

/// Clicks Classic synth's `name` in the Library, scrolled to, then Use.
fn use_from_library(h: &mut Harness<'_, App>, name: &str) {
    use_on(h, name, "Synth");
}

/// Clicks the Library's `name`, scrolled to, then Use on the track `track`.
fn use_on(h: &mut Harness<'_, App>, name: &str, track: &str) {
    let row = entry_at(h, name);
    click_at(h, row);
    h.get_by_role_and_label(Role::Button, &format!("Use on {track}"))
        .click();
    h.run();
}

/// Right-clicks at `at` and picks `item` from the menu that opens.
fn right_click_pick(h: &mut Harness<'_, App>, at: Pos2, item: &str) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run();
    h.get_by_label(item).click();
    h.run();
}

/// Drags point `from` of the curve editor labelled `label` to `to`, both in its units.
fn drag_point(h: &mut Harness<'_, App>, label: &str, from: (f32, f32), to: (f32, f32)) {
    let (a, b) = (
        screen_pos(&h.ctx, label, from),
        screen_pos(&h.ctx, label, to),
    );
    drag(h, a, b);
}

/// Drags harmonic `n`'s bar from `from` dB to `to` dB.
fn drag_bar(h: &mut Harness<'_, App>, n: usize, from: f32, to: f32) {
    let bars = "Harmonics keyframe 1";
    let (a, b) = (bar_pos(&h.ctx, bars, n, from), bar_pos(&h.ctx, bars, n, to));
    drag(h, a, b);
}

/// Right-clicks keyframe `k`'s tile (from 1) and picks `shape` from its menu.
fn shape_tile(h: &mut Harness<'_, App>, k: usize, shape: &str) {
    let tile = (h.get_by_role_and_label(Role::RadioButton, &format!("Keyframe {k}")))
        .rect()
        .center();
    right_click_pick(h, tile, shape);
}

/// Scrolls Sound to the Partials plot, whole in sight under Sound's tab bar.
fn plot_in_sight(h: &mut Harness<'_, App>) {
    h.get_by_role_and_label(Role::Canvas, "Partials")
        .scroll_to_me();
    h.run();
}

/// The Synth track's voice.
fn voice(h: &Harness<'_, App>) -> synth_core::instrument::VoiceSettings {
    h.state().project.tracks()[0].instrument.voice
}

/// Drags the knob or slider labelled `name` up by `by` points.
fn turn(h: &mut Harness<'_, App>, name: &str, by: f32) {
    let at = h.get_by_role_and_label(Role::Slider, name).rect().center();
    drag(h, at, at - vec2(0.0, by));
}

#[test]
fn what_makes_a_sound_compares_three_classic_synth_waves() {
    let (mut h, _engine) = lesson(Assist::Standard, "What makes a sound");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The second",
        "Listen again: the second sounds soft and pure, a round wave. The first is brighter \
         and buzzier.",
        "The first",
    );
    // 3: the Organ, after another sound used.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Synth track plays Sine. Click Organ under Classic synth in the Library, then \
         click Use.",
    );
    use_from_library(&mut h, "Chip square");
    says(
        &h,
        2,
        "The Synth track plays Chip square. Click Organ under Classic synth in the Library, \
         then click Use.",
    );
    use_from_library(&mut h, "Organ");
    done(&mut h, 2);
    // 4: its wave, heard.
    assert_eq!(shown_sound(&h).waves().len(), 1);
    hear(&mut h, 3);
    // 5 to 8: the Bowed string, then the Chip square.
    for (at, name) in [(4, "Bowed string"), (6, "Chip square")] {
        clear_of_the_spotlight(&h);
        says(
            &h,
            at,
            &format!(
                "The Synth track plays {}. Click {name} under Classic synth in the Library, \
                 then click Use.",
                h.state().project.tracks()[0].instrument.name
            ),
        );
        use_from_library(&mut h, name);
        done(&mut h, at);
        hear(&mut h, at + 1);
    }
    finish(&mut h, 8);
}

#[test]
fn draw_a_wave_adds_a_point_then_drags_it_far_from_the_sine() {
    let (mut h, _engine) = lesson(Assist::Standard, "Draw a wave");
    next(&mut h, 0);
    // 2: a point added by a double-click on the sine, between its peak and its middle.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "The wave has 5 points. Double-click it to add 1 more.",
    );
    let wave = "Wave keyframe 1";
    let on = (0.375, (std::f32::consts::TAU * 0.375).sin());
    let at = screen_pos(&h.ctx, wave, on);
    double_click_at(&mut h, at);
    done(&mut h, 1);
    // 3: dragged a little, still a sine; then far down.
    clear_of_the_spotlight(&h);
    let near = (0.375, 0.6);
    drag_point(&mut h, wave, on, near);
    says(
        &h,
        2,
        "Your wave is still close to the sine. Drag a point further up or down.",
    );
    drag_point(&mut h, wave, near, (0.375, -0.6));
    done(&mut h, 2);
    hear(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn harmonics_keeps_the_odd_harmonics_up_and_the_even_ones_down() {
    let (mut h, _engine) = lesson(Assist::Standard, "Harmonics");
    next(&mut h, 0);
    // 2: Harmonics over the wave.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "Keyframe 1 is a curve. Choose Harmonics over the wave.",
    );
    h.get_by_role_and_label(Role::RadioButton, "Harmonics")
        .click();
    h.run();
    done(&mut h, 1);
    // 3: a drag across bars 2 and 3 raises both; 5 and 7 up; 2 back down.
    clear_of_the_spotlight(&h);
    says(&h, 2, "Harmonic 3 is off. Drag its bar up.");
    // The card names the key egui zooms with on this platform: Ctrl, or Cmd on a Mac.
    let zoom = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    h.get_by_label(&format!(
        "Drag the bars of harmonics 3, 5 and 7 up, leaving 2, 4 and 6 at the bottom. Each \
         bar's number is under it. To make the bars wider, hold {zoom} and turn the mouse \
         wheel up over the first bar. Play a few keys as you go: the sound turns hollow, \
         like a clarinet."
    ));
    // That key and the wheel over harmonic 1 zoom in on the first eight.
    let bars = "Harmonics keyframe 1";
    h.hover_at(bar_pos(&h.ctx, bars, 1, -30.0));
    h.run();
    for _ in 0..10 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::COMMAND,
        });
    }
    h.run_steps(30);
    assert!(bar_pos(&h.ctx, bars, 2, 0.0).x - bar_pos(&h.ctx, bars, 1, 0.0).x > 30.0);
    let (from, to) = (
        bar_pos(&h.ctx, bars, 2, -20.0),
        bar_pos(&h.ctx, bars, 3, -20.0),
    );
    drag(&mut h, from, to);
    says(&h, 2, "Harmonic 5 is off. Drag its bar up.");
    drag_bar(&mut h, 5, -30.0, -14.0);
    drag_bar(&mut h, 7, -30.0, -17.0);
    says(
        &h,
        2,
        "Harmonic 2 still sounds. Drag its bar down to the bottom.",
    );
    drag_bar(&mut h, 2, -20.0, -60.0);
    done(&mut h, 2);
    hear(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn loud_and_soft_over_time_draws_a_pad_then_a_pluck() {
    let (mut h, _engine) = lesson(Assist::Standard, "Loud and soft over time");
    next(&mut h, 0);
    // 2: the attack's top point dragged to 0.5 s.
    clear_of_the_spotlight(&h);
    says(&h, 1, "The Amp's peak is at 0 s. Move it later than 0.3 s.");
    let amp = "Amp envelope";
    drag_point(&mut h, amp, (0.005, 1.0), (0.5, 1.0));
    done(&mut h, 1);
    // 3: back to the start, then the held point at 1 s down.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Amp's peak is at 0.5 s. Move it earlier than 0.05 s.",
    );
    drag_point(&mut h, amp, (0.5, 1.0), (0.01, 1.0));
    says(
        &h,
        2,
        "The Amp after 1 s is at 100 %. Draw it down under 1 %.",
    );
    drag_point(&mut h, amp, (1.0, 1.0), (1.0, 0.0));
    done(&mut h, 2);
    hear(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn a_sound_that_changes_morphs_from_the_sine_to_a_saw() {
    let (mut h, _engine) = lesson(Assist::Standard, "A sound that changes");
    next(&mut h, 0);
    // 2: + adds keyframe 2.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "There's no keyframe 2. Click + beside the keyframes to add one.",
    );
    h.get_by_label("Add keyframe").click();
    h.run();
    done(&mut h, 1);
    // 3: keyframe 1 made the saw by its tile's menu runs bright to dark; back to the sine,
    // and keyframe 2 the saw, it runs dark to bright.
    clear_of_the_spotlight(&h);
    let same = "Keyframe 2 is the same as keyframe 1. Right-click its tile and pick Saw.";
    says(&h, 2, same);
    shape_tile(&mut h, 1, "Saw");
    says(
        &h,
        2,
        "Keyframe 2 isn't brighter than keyframe 1. Right-click keyframe 1's tile and pick \
         Sine, then keyframe 2's and pick Saw.",
    );
    shape_tile(&mut h, 1, "Sine");
    says(&h, 2, same);
    shape_tile(&mut h, 2, "Saw");
    assert_eq!(shown_sound(&h).waves()[1], Wave::Curve(Curve::saw()));
    done(&mut h, 2);
    // 4: the Morph's last point up to keyframe 2.
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "The Morph envelope doesn't reach keyframe 2. Drag its last point up to the line \
         marked 2.",
    );
    drag_point(&mut h, "Morph envelope", (1.0, 0.0), (1.0, 1.0));
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn brightness_the_tone_filter_darkens_a_saw_then_makes_it_pluck() {
    let (mut h, _engine) = lesson(Assist::Standard, "Brightness: the tone filter");
    next(&mut h, 0);
    // 2: on, High-pass then Low-pass, the Cutoff down.
    clear_of_the_spotlight(&h);
    says(&h, 1, "The Tone filter is off. Switch it on.");
    h.get_by_role_and_label(Role::Switch, "Tone filter").click();
    h.run();
    says(
        &h,
        1,
        "The Cutoff is at 2.0 kHz. Turn it down under 1.0 kHz.",
    );
    choose(&mut h, "Tone filter type", "High-pass");
    says(
        &h,
        1,
        "The Tone filter is High-pass. Pick Low-pass for its Type.",
    );
    choose(&mut h, "Tone filter type", "Low-pass");
    turn(&mut h, "Cutoff", -60.0);
    done(&mut h, 1);
    // 3: Resonance up.
    clear_of_the_spotlight(&h);
    says(&h, 2, "The Resonance is at 0.20. Turn it up over 0.50.");
    turn(&mut h, "Resonance", 120.0);
    done(&mut h, 2);
    // 4: the filter's Envelope on.
    clear_of_the_spotlight(&h);
    says(&h, 3, "The Tone filter's Envelope is off. Switch it on.");
    h.get_by_role_and_label(Role::Switch, "Tone filter envelope")
        .click();
    h.run();
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn pitch_on_the_move_falls_an_octave_then_glides() {
    let (mut h, _engine) = lesson(Assist::Standard, "Pitch on the move");
    next(&mut h, 0);
    // 2: the Pitch's last point dragged to 0.2 s, a semitone down, then on past the lane's
    // bottom edge to an octave down.
    clear_of_the_spotlight(&h);
    let fall =
        |at| format!("In its first 0.2 s, the Pitch falls {at} st. Draw it down 12 st or more.");
    says(&h, 1, &fall("0"));
    let pitch = "Pitch envelope";
    drag_point(&mut h, pitch, (1.0, 0.0), (0.2, -1.0));
    says(&h, 1, &fall("1"));
    drag_point(&mut h, pitch, (0.2, -1.0), (0.2, -12.0));
    done(&mut h, 1);
    let end = *shown_sound(&h).pitch.curve().points().last().unwrap();
    assert!((end.x - 0.2).abs() < 0.01 && end.y <= -11.99, "{end:?}");
    next(&mut h, 2);
    // 4: Legato on, then Glide up from its 50 ms.
    clear_of_the_spotlight(&h);
    says(&h, 3, "Legato is off. Switch it on.");
    h.get_by_role_and_label(Role::Switch, "Legato").click();
    h.run();
    says(&h, 3, "The Glide is at 50 ms. Turn it up over 200 ms.");
    turn(&mut h, "Glide", 120.0);
    assert!(
        voice(&h).legato && voice(&h).glide >= 0.2,
        "{:?}",
        voice(&h)
    );
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn noise_air_and_hats_makes_a_hi_hat_from_high_noise_made_short() {
    let (mut h, _engine) = lesson(Assist::Standard, "Noise: air and hats");
    next(&mut h, 0);
    // 2: Low-pass from the band's menu first, then High-pass.
    clear_of_the_spotlight(&h);
    let no_high = "No noise band is High-pass. Right-click a band and pick High-pass.";
    says(&h, 1, no_high);
    let band = band_handle(&h, 0);
    right_click_pick(&mut h, band, "Low-pass");
    says(&h, 1, no_high);
    right_click_pick(&mut h, band, "High-pass");
    done(&mut h, 1);
    // 3: the band dragged right to 9 kHz; a second band, double-clicked in at 1 kHz, lets
    // the lows through until deleted.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The High-pass band is at 2.0 kHz. Drag it right past 6.0 kHz.",
    );
    let (from, to) = (band_handle(&h, 0), on_noise(&h, 9_000.0, 1.0));
    drag(&mut h, from, to);
    let at = on_noise(&h, 1_000.0, 0.5);
    double_click_at(&mut h, at);
    says(
        &h,
        2,
        "Band 2 lets through the noise under 6 kHz. Drag it right, past 6.0 kHz, or \
         right-click it and pick Delete band.",
    );
    // Follows amp off, by the keyboard: the next step's Amp wouldn't shape the noise.
    let follows = |h: &mut Harness<'_, App>| {
        h.get_by_role_and_label(Role::Switch, "Follows amp").focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
    };
    follows(&mut h);
    assert!(!shown_sound(&h).noise.as_ref().unwrap().follows_amp);
    let band = band_handle(&h, 1);
    right_click_pick(&mut h, band, "Delete band");
    let bands = shown_sound(&h).noise.as_ref().unwrap().bands().to_vec();
    assert_eq!(bands.len(), 1);
    assert!(bands[0].filter.cutoff_hz > 8_000.0, "{bands:?}");
    says(
        &h,
        2,
        "Follows amp is off, so the Amp won't shape the noise. Switch it on, under the noise \
         bands.",
    );
    follows(&mut h);
    done(&mut h, 2);
    // 4: the Amp's sustain point down to the bottom at 0.1 s.
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "The Amp after 0.3 s is at 100 %. Draw it down under 1 %.",
    );
    drag_point(&mut h, "Amp envelope", (1.0, 1.0), (0.1, 0.0));
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn bells_and_metal_rings_partials_off_the_whole_numbers_the_high_one_shorter() {
    let (mut h, _engine) = lesson(Assist::Standard, "Bells and metal");
    next(&mut h, 0);
    // 2: Partials on.
    clear_of_the_spotlight(&h);
    says(&h, 1, "Partials are off. Switch Partials on.");
    h.get_by_role_and_label(Role::Switch, "Partials").click();
    h.run();
    done(&mut h, 1);
    // 3: the ratio typed as 3, still whole; then 2.76, and a second partial double-clicked
    // in and typed as 5.4.
    clear_of_the_spotlight(&h);
    let whole = "No partial is off the whole numbers. Click the Ratio field, under the plot, \
                 and type 2.76.";
    says(&h, 2, whole);
    let ratio = |text| type_into(Role::SpinButton, "Partial ratio", text);
    ratio("3")(&mut h);
    says(&h, 2, whole);
    ratio("2.76")(&mut h);
    says(
        &h,
        2,
        "Only one partial is off the whole numbers. Double-click the plot between 5 and 6 to \
         add another, then type 5.4 as its Ratio.",
    );
    // The plot, scrolled back into view after the field below it.
    plot_in_sight(&mut h);
    let at = on_partials(&h, 5.4, 0.3);
    double_click_at(&mut h, at);
    ratio("5.4")(&mut h);
    done(&mut h, 2);
    // 4: the high one given the longer Decay first; then 1 s, and the low one 3 s.
    clear_of_the_spotlight(&h);
    let decay = |text| type_into(Role::SpinButton, "Partial decay", text);
    says(
        &h,
        3,
        "The partial at 5.40 decays over 1.00 s, no faster than the one at 2.76, over 1.00 s. Click \
         its bar and type a shorter Decay.",
    );
    decay("3")(&mut h);
    says(
        &h,
        3,
        "The partial at 5.40 decays over 3.00 s, no faster than the one at 2.76, over 1.00 s. Click \
         its bar and type a shorter Decay.",
    );
    decay("1")(&mut h);
    plot_in_sight(&mut h);
    let low = partial_top(&h, 0);
    click_at(&mut h, low);
    decay("3")(&mut h);
    let partials = shown_sound(&h).partials.clone().unwrap();
    let got: Vec<_> = (partials.partials().iter())
        .map(|p| (p.ratio, p.decay))
        .collect();
    assert_eq!(got, [(2.76, 3.0), (5.4, 1.0)]);
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn thick_and_wide_sets_unison_3_then_detune_and_spread() {
    let (mut h, _engine) = lesson(Assist::Standard, "Thick and wide");
    next(&mut h, 0);
    // 2: Unison 2, then 3.
    clear_of_the_spotlight(&h);
    says(&h, 1, "The Unison is at 1. Set it to 3.");
    h.get_by_label("Unison 2").click();
    h.run();
    says(&h, 1, "The Unison is at 2. Set it to 3.");
    h.get_by_label("Unison 3").click();
    h.run();
    done(&mut h, 1);
    // 3: Detune a little, then past 10 ct.
    clear_of_the_spotlight(&h);
    says(&h, 2, "The Detune is at 0 ct. Turn it up over 10 ct.");
    turn(&mut h, "Detune", 4.0);
    let little = voice(&h).detune_cents;
    assert!(little > 0.5 && little < 9.5, "{little}");
    says(
        &h,
        2,
        &format!("The Detune is at {little:.0} ct. Turn it up over 10 ct."),
    );
    turn(&mut h, "Detune", 30.0);
    done(&mut h, 2);
    // 4: Spread up.
    clear_of_the_spotlight(&h);
    says(&h, 3, "The Spread is at 0 %. Turn it up over 50 %.");
    turn(&mut h, "Spread", 100.0);
    let voice = voice(&h);
    assert!(voice.unison == 3 && voice.detune_cents >= 10.0 && voice.spread >= 0.5);
    done(&mut h, 3);
    hear(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn keep_your_sound_saves_it_into_my_instruments_for_the_chords_track() {
    let data = std::env::temp_dir().join(format!("synth-keep-{}", std::process::id()));
    let mut app = App::new(offline_output, NO_PORTS, None, Some(data.clone()));
    let _engine = last_engine();
    app.settings_window = SettingsWindow::answered_by(test_devices, test_offers);
    finish_bakes(&mut app);
    app.editor.answer_dialogs_in_tests();
    let mut h = lesson_in(app, Assist::Standard, "Keep your sound");
    next(&mut h, 0);
    // 2: a name of its own, typed on.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "Your sound is still called Wide pad. Click its name, at the top of Sound, and type a \
         name of your own.",
    );
    h.get_by_label("Instrument name").click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label("Instrument name").type_text("Glow pad");
    h.key_press(Key::Enter);
    h.run();
    done(&mut h, 1);
    // 3: Classic synth from the Category's menu.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Its Category is My instruments. Click it, right of the name, and pick the kind of \
         sound it is, such as Classic synth.",
    );
    h.get_by_role_and_label(Role::ComboBox, "Category").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Classic synth")
        .click();
    h.run();
    done(&mut h, 2);
    // 4: Save as…, into My instruments.
    clear_of_the_spotlight(&h);
    says(&h, 3, "Save your sound into My instruments with Save as….");
    h.get_by_role_and_label(Role::Button, "Save as…").click();
    h.run();
    let mine = data.join(library::MY_INSTRUMENTS);
    // Typed without .json, which Save as… adds, so My instruments lists it.
    crate::file_menu::tests::pick_in_dialog(Some(mine.join("Glow pad")));
    h.run();
    assert_eq!(h.state().saves, 1);
    assert_eq!(h.state().saved.as_ref().unwrap().name, "Glow pad");
    // Saved again, over it: the count goes up, and only the last save is kept.
    let first = Arc::clone(h.state().saved.as_ref().unwrap());
    h.get_by_role_and_label(Role::Button, "Save as…").click();
    h.run();
    crate::file_menu::tests::pick_in_dialog(Some(mine.join("Glow pad.json")));
    h.run();
    assert_eq!(h.state().saves, 2);
    let last = h.state().saved.as_ref().unwrap();
    assert!(
        !Arc::ptr_eq(last, &first),
        "the Library's copy read back again"
    );
    assert_eq!(Arc::strong_count(&first), 1, "the first save isn't kept");
    done(&mut h, 3);
    // 5: the Chords track selected in Arrange.
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "Select the Chords track: click its lane in Arrange, the second row.",
    );
    let lane = in_lane(&h, 1, BAR / 2);
    click_at(&mut h, lane);
    done(&mut h, 4);
    // 6: Classic synth's Organ used first, then the pad from My instruments.
    clear_of_the_spotlight(&h);
    let plays = |name: &str| {
        format!(
            "The Chords track plays {name}. Click your sound under My instruments in the \
             Library, then click Use."
        )
    };
    says(&h, 5, &plays("Grand piano"));
    use_on(&mut h, "Organ", "Chords");
    says(&h, 5, &plays("Organ"));
    use_on(&mut h, "Glow pad", "Chords");
    let tracks = h.state().project.tracks();
    assert_eq!(tracks[1].instrument.zones(), tracks[0].instrument.zones());
    done(&mut h, 5);
    play(&mut h, 6);
    finish(&mut h, 7);
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn a_sound_for_your_song_ticks_a_sound_of_your_own_four_bars_drums_and_the_loop() {
    let (mut h, _engine) = lesson(Assist::Standard, "A sound for your song");
    next(&mut h, 0);
    // 2: the Tone filter alone is one change; a saw for a wave makes two.
    says(
        &h,
        1,
        "It's the plain sine. Change two of its wave, Amp envelope, Tone filter and Voice.",
    );
    // The Tone filter and Legato, each scrolled to in Sound, clear of the card in the
    // window's corner.
    show_tab(&mut h, "Sound");
    let in_sight = |h: &mut Harness<'_, App>, role: Role, name: &str| {
        h.get_by_role_and_label(role, name).scroll_to_me();
        h.run();
        let (card, _) = Tours::shown(&h.ctx);
        let rect = h.get_by_role_and_label(role, name).rect();
        assert!(!card.unwrap().intersects(rect), "the card clears {name}");
    };
    in_sight(&mut h, Role::Switch, "Tone filter");
    h.get_by_role_and_label(Role::Switch, "Tone filter").click();
    h.run();
    says(
        &h,
        1,
        "Only its Tone filter differs from the plain sine. Change one more: its wave, Amp \
         envelope or Voice.",
    );
    in_sight(&mut h, Role::Switch, "Legato");
    h.get_by_role_and_label(Role::Switch, "Legato").click();
    h.run();
    done(&mut h, 1);
    // 3: a note in each of the four bars, bar 4's last.
    show_tab(&mut h, "Piano roll");
    for bar in 0..3 {
        write(&mut h, bar * BAR, 60 + 2 * bar as u8);
    }
    says(
        &h,
        2,
        "Nothing plays on the Synth track in bar 4 yet. Write notes there in the Piano roll.",
    );
    write(&mut h, 3 * BAR, 67);
    done(&mut h, 2);
    // 4: four kicks on the Drums track.
    says(
        &h,
        3,
        "The Drums track has 0 of 4 hits. Select it, and add hits in the Drum grid.",
    );
    pick_track(&mut h, "Drums");
    show_tab(&mut h, "Drum grid");
    for step in [1, 5, 9, 13] {
        h.get_by_label(&format!("Kick, bar 1, step {step}")).click();
        h.run();
    }
    done(&mut h, 3);
    // 5: Loop on, by its shortcut.
    clear_of_the_spotlight(&h);
    says(&h, 4, "Press Ctrl+L or click Loop beside Play.");
    h.key_press_modifiers(Modifiers::COMMAND, Key::L);
    h.run();
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn making_sounds_lessons_arrange_sound_design_and_put_the_dock_back() {
    // From Compose, the layout a new window has, a lesson arranges Sound design.
    let (mut h, _engine) = lesson(Assist::Standard, "Thick and wide");
    assert_eq!(panes(h.state()), panes_of(Layout::SoundDesign));
    // Exiting puts the dock back as it was.
    card_button(&mut h, "Exit");
    assert_eq!(lesson_at(&h), None);
    assert_eq!(panes(h.state()), panes_of(dock::DEFAULT));
    // From Mix, rearranged by closing the Mixer during the lesson, in lesson 34's
    // checklist, where every control works: yours stays.
    let mut h = lesson_in(
        {
            let mut app = offline_app(None);
            let _engine = last_engine();
            app.dock = Layout::Mix.dock();
            app
        },
        Assist::Standard,
        "A sound for your song",
    );
    assert_eq!(panes(h.state()), panes_of(Layout::SoundDesign));
    next(&mut h, 0);
    view_menu(&mut h, Role::CheckBox, "Mixer");
    let rearranged = panes(h.state());
    assert!(!rearranged.iter().flatten().any(|&tab| tab == Tab::Mixer));
    card_button(&mut h, "Exit");
    assert_eq!(panes(h.state()), rearranged);
}

#[test]
fn quitting_mid_lesson_keeps_the_dock_it_would_put_back() {
    let mut app = offline_app(None);
    let _engine = last_engine();
    app.dock = Layout::Mix.dock();
    let mut h = lesson_in(app, Assist::Standard, "A sound for your song");
    next(&mut h, 0);
    let restarted = |h: &mut Harness<'_, App>| {
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        panes(&App::new(no_output, NO_PORTS, Some(&storage), None))
    };
    // In Sound design, as the lesson arranged it: Mix, the dock from before it.
    assert_eq!(panes(h.state()), panes_of(Layout::SoundDesign));
    assert_eq!(restarted(&mut h), panes_of(Layout::Mix));
    // Rearranged by closing the Mixer: yours.
    view_menu(&mut h, Role::CheckBox, "Mixer");
    let rearranged = panes(h.state());
    assert_ne!(rearranged, panes_of(Layout::SoundDesign));
    assert_eq!(restarted(&mut h), rearranged);
}

#[test]
fn sounds_name_cut_off_in_a_narrow_window_still_works_in_keep_your_sound() {
    use egui_kittest::kittest::NodeT;
    let (mut h, _engine) = lesson(Assist::Standard, "Keep your sound");
    next(&mut h, 0);
    // 444 points wide, the name and Category fit Sound's width, but their inset puts
    // Category's right edge past it, where Sound can't scroll.
    h.set_size(vec2(444.0, DEFAULT_WINDOW.y));
    h.run();
    let sound = (h.state().dock.iter_leaves())
        .find(|(_, leaf)| leaf.tabs.contains(&Tab::Sound))
        .unwrap()
        .1
        .viewport;
    let name = h.get_by_label("Instrument name").rect();
    let category = h.get_by_role_and_label(Role::ComboBox, "Category").rect();
    assert!(
        category.right() > sound.right() && category.right() - name.left() < sound.width(),
        "{name:?} and {category:?} fit {sound:?} but are cut off"
    );
    // What shows of them is spotlit and works.
    let hole = Tours::shown(&h.ctx).1.expect("a spotlight");
    assert!(hole.contains(category.left_center()), "{hole:?}");
    for (role, label) in [
        (Role::TextInput, "Instrument name"),
        (Role::ComboBox, "Category"),
    ] {
        let node = h.get_by_role_and_label(role, label);
        assert!(!node.accesskit_node().is_disabled(), "{label} works");
    }
    // Sound's buttons cover the name this narrow, so Tab reaches it.
    let focused = |h: &Harness<'_, App>| h.get_by_label("Instrument name").is_focused();
    for _ in 0..40 {
        if focused(&h) {
            break;
        }
        h.key_press(Key::Tab);
        h.run();
    }
    assert!(focused(&h), "Tab reaches the name");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label("Instrument name").type_text("Glow pad");
    h.key_press(Key::Enter);
    h.run();
    done(&mut h, 1);
}

#[test]
fn a_sound_card_taller_than_sound_shows_from_its_top_as_its_step_begins() {
    let (mut h, _engine) = lesson(Assist::Standard, "Bells and metal");
    next(&mut h, 0);
    h.get_by_role_and_label(Role::Switch, "Partials").click();
    h.run();
    done(&mut h, 1);
    // 3, done in the fields under the plot, scrolled down to past the card's switch.
    let ratio = |text| type_into(Role::SpinButton, "Partial ratio", text);
    ratio("2.76")(&mut h);
    plot_in_sight(&mut h);
    let at = on_partials(&h, 5.4, 0.3);
    double_click_at(&mut h, at);
    ratio("5.4")(&mut h);
    let sound = (h.state().dock.iter_leaves())
        .find(|(_, leaf)| leaf.tabs.contains(&Tab::Sound))
        .unwrap()
        .1
        .viewport;
    let switch = |h: &Harness<'_, App>| h.get_by_role_and_label(Role::Switch, "Partials").rect();
    assert!(
        switch(&h).top() < sound.top(),
        "{:?} scrolled past",
        switch(&h)
    );
    // 4, on the same card, begins with it scrolled back to its top, its switch in sight;
    // the Decay field under it is scrolled to, and stays.
    done(&mut h, 2);
    assert!(sound.contains_rect(switch(&h)), "{:?} in sight", switch(&h));
    let decay = h.get_by_role_and_label(Role::SpinButton, "Partial decay");
    decay.scroll_to_me();
    h.run();
    let decay = h
        .get_by_role_and_label(Role::SpinButton, "Partial decay")
        .rect();
    assert!(sound.contains_rect(decay), "{decay:?} stays");
}

#[test]
fn sound_dragged_beside_the_other_pane_during_a_lesson_stays_there_after_it() {
    // In lesson 34's checklist, Sound's tab dragged from its pane above the others to
    // their left edge: the same two panes, side by side now.
    let mut app = offline_app(None);
    let _engine = last_engine();
    app.dock = Layout::Mix.dock();
    let mut h = lesson_in(app, Assist::Standard, "A sound for your song");
    next(&mut h, 0);
    let tab = (h.get_all_by_label("Sound"))
        .map(|n| n.rect())
        .min_by(|a, b| a.height().total_cmp(&b.height()))
        .unwrap();
    let below = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
    drag(
        &mut h,
        tab.center(),
        pos2(below.left() + 8.0, below.center().y),
    );
    assert_eq!(
        panes(h.state()),
        panes_of(Layout::SoundDesign),
        "the same panes"
    );
    let moved = dock::arrangement(&h.state().dock);
    assert_ne!(
        moved,
        dock::arrangement(&Layout::SoundDesign.dock()),
        "split another way"
    );
    card_button(&mut h, "Exit");
    assert_eq!(lesson_at(&h), None);
    assert_eq!(dock::arrangement(&h.state().dock), moved);
}

#[test]
fn a_finished_making_sounds_lesson_puts_the_dock_back_and_other_chapters_leave_it() {
    let mut app = offline_app(None);
    let _engine = last_engine();
    app.dock = Layout::Mix.dock();
    let mut h = lesson_in(app, Assist::Standard, "Pitch on the move");
    for step in 0..5 {
        let forward = if h.query_by_role_and_label(Role::Button, "Skip").is_some() {
            "Skip"
        } else {
            "Next"
        };
        card_button(&mut h, forward);
        assert_eq!(lesson_at(&h).map(|(_, s)| s), Some(step + 1));
    }
    finish(&mut h, 5);
    assert_eq!(panes(h.state()), panes_of(Layout::Mix));
    // A tier 1 lesson, and a tier 2 one, keep the dock as it is.
    for name in ["Beat and tempo", "A whole song"] {
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, name).scroll_to_me();
        h.run();
        h.get_by_role_and_label(Role::Button, name).click();
        h.run();
        assert!(lesson_at(&h).is_some(), "{name} runs");
        assert_eq!(panes(h.state()), panes_of(Layout::Mix), "{name}");
        card_button(&mut h, "Exit");
        assert_eq!(panes(h.state()), panes_of(Layout::Mix), "{name}");
    }
}

#[test]
fn sound_design_gives_the_harmonic_bars_and_the_partials_room_at_the_default_window() {
    // Harmonics' bars, in lesson 25's third step.
    let (mut h, _engine) = lesson(Assist::Standard, "Harmonics");
    next(&mut h, 0);
    h.get_by_role_and_label(Role::RadioButton, "Harmonics")
        .click();
    h.run();
    done(&mut h, 1);
    // Compose gave them about 76 points; Sound design 142.
    let bars = h
        .get_by_role_and_label(Role::Canvas, "Harmonics keyframe 1")
        .rect();
    assert!(bars.height() > 120.0, "{bars:?}");
    // The Partials plot, in lesson 31's second step, below Sound's tab bar.
    let (mut h, _engine) = lesson(Assist::Standard, "Bells and metal");
    next(&mut h, 0);
    h.get_by_role_and_label(Role::Switch, "Partials").click();
    h.run();
    let plot = h.get_by_role_and_label(Role::Canvas, "Partials").rect();
    let tab = (h.get_all_by_label("Sound"))
        .map(|n| n.rect())
        .min_by(|a, b| a.height().total_cmp(&b.height()))
        .unwrap();
    // Its top was 26 points under the tab bar in Compose.
    assert!(plot.top() >= tab.bottom(), "{plot:?} under {tab:?}");
}
