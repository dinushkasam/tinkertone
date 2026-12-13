//! Tier 3's Making sounds lessons (v0.3 design §4), each driven to its end through the
//! window at the size it opens at, as tiers 1 and 2's are (`first_music`): by the mouse in
//! the Library and the Sound tab, and the computer keyboard playing the sound, through a
//! wrong answer and unmet checks whose lines are checked word for word, the card clear of
//! each spotlit control.

use super::first_music::{answer, clear_of_the_spotlight, done, finish, lesson, next, says};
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
    let row = entry_at(h, name);
    click_at(h, row);
    h.get_by_role_and_label(Role::Button, "Use on Synth")
        .click();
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
    h.hover_at(tile);
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: tile,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run();
    h.get_by_label(shape).click();
    h.run();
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
    // Ctrl+wheel over harmonic 1 zooms in on the first eight.
    let bars = "Harmonics keyframe 1";
    h.hover_at(bar_pos(&h.ctx, bars, 1, -30.0));
    h.run();
    for _ in 0..10 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::CTRL,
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
