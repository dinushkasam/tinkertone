//! Tier 3's Mixing lessons (v0.3 design §4), each driven to its end through the window at
//! the size it opens at, as the other tiers' are (`first_music`): by the mouse and the
//! keyboard in the Mixer, the song played through the offline engine until its loop has
//! gone round, through unmet checks whose lines are checked word for word, the card clear
//! of each spotlit control.

use super::first_music::{
    answer, clear_of_the_spotlight, done, finish, lesson, lesson_after, next, play, says,
};
use super::songwriting::show_tab;
use super::*;

/// One pass of a lesson's loop: two bars at 120 BPM, at 48 kHz.
const PASS: usize = 192_000;

/// Plays on through two whole passes of the loop, gathered as a frame does: the last is
/// a full play of the song as it is now.
fn go_round(h: &mut Harness<'_, App>, engine: &mut Engine) {
    render(engine, 2 * PASS);
    h.state_mut()
        .audio
        .as_mut()
        .expect("an offline output")
        .pump();
    h.run();
}

/// Presses Space, and the engine takes it: the song plays, its instruments' bakes in, as
/// frames of the app take them.
fn play_on(h: &mut Harness<'_, App>, engine: &mut Engine) {
    finish_bakes(h.state_mut());
    h.key_press(Key::Space);
    h.run();
    render(engine, 480);
    h.run();
}

/// What the last full play measured.
fn last_play(h: &Harness<'_, App>) -> synth_core::loudness::FullPlay {
    h.state().last_play().expect("a full play")
}

/// The track `name`.
fn track<'h>(h: &'h Harness<'_, App>, name: &str) -> &'h Track {
    let tracks = h.state().project.tracks();
    tracks.iter().find(|t| t.name == name).expect("the track")
}

/// Drags the fader `name` `by` points down (up, if negative), by the mouse, once scrolled
/// into sight: in a short pane the Mixer can show a strip's top and not its fader.
fn drag_fader(h: &mut Harness<'_, App>, name: &str, by: f32) {
    h.get_by_role_and_label(Role::Slider, name).scroll_to_me();
    h.run();
    let at = h.get_by_role_and_label(Role::Slider, name).rect().center();
    drag(h, at, at + vec2(0.0, by));
}

/// How far the arrow keys move a fader: a hundredth of its 72 dB.
const ARROW_DB: f32 = 0.72;

/// Brings the Master fader to `db` by the arrow keys, to the nearest of their steps.
fn master_to(h: &mut Harness<'_, App>, db: f32) {
    let steps = ((db - h.state().project.master_gain_db()) / ARROW_DB).round();
    let key = if steps > 0.0 {
        Key::ArrowUp
    } else {
        Key::ArrowDown
    };
    press(h, "Master gain", key, steps.abs() as usize);
}

/// Gives the control `name` the keyboard, presses `key` `times`, then Escape, which lets
/// go of it.
fn press(h: &mut Harness<'_, App>, name: &str, key: Key, times: usize) {
    h.get_by_label(name).focus();
    h.run();
    for _ in 0..times {
        h.key_press(key);
    }
    h.run();
    h.key_press(Key::Escape);
    h.run();
}

/// Presses the mouse `at` along the slider `name`'s rail, from 0 at its left end to 1 at
/// its right, and lets go a point on.
fn slide(h: &mut Harness<'_, App>, name: &str, at: f32) {
    let rail = h.get_by_role_and_label(Role::Slider, name).rect();
    let ends = rail.height() / 2.5;
    let x = rail.left() + ends + at * (rail.width() - 2.0 * ends);
    let from = pos2(x, rail.center().y);
    drag(h, from, from + vec2(1.0, 0.0));
}

/// Each of Mixing's Listen examples plays through its own mix as its export renders it,
/// one after another, each once the last has died away.
#[test]
fn mixings_examples_play_as_their_exports_render_them() {
    let mut app = offline_app(None);
    let mut engine = last_engine();
    render(&mut engine, 4800);
    let lessons = lessons::lessons();
    let examples = (lessons.iter())
        .filter(|lesson| lesson.chapter == "Mixing")
        .flat_map(|lesson| &lesson.steps)
        .flat_map(|step| match &step.kind {
            lessons::Kind::Explain { examples } | lessons::Kind::Question { examples, .. } => {
                examples.as_slice()
            }
            _ => &[],
        });
    let mut count = 0;
    for example in examples {
        assert!(example.mixed, "{}", example.label);
        listen_as_exported(&mut app, &mut engine, example);
        // Silent for a second: died away.
        render(&mut engine, 48_000);
        count += 1;
    }
    assert_eq!(count, 16);
}

#[test]
fn balance_turns_the_drums_and_bass_down_and_the_lead_up_until_the_limiter_rests() {
    let (mut h, mut engine) = lesson(Assist::Standard, "Balance");
    next(&mut h, 0);
    // 2: played round once.
    assert!(shows(&h, Tab::Mixer));
    clear_of_the_spotlight(&h);
    says(&h, 1, "Play the whole song to measure it.");
    play_on(&mut h, &mut engine);
    says(&h, 1, "Let it play to the end to measure it.");
    go_round(&mut h, &mut engine);
    assert!(last_play(&h).limiter_db > 1.0, "too loud");
    done(&mut h, 1);
    // 3: the Lead up 12 dB by the keyboard comes through, but the Limiter still works.
    // Every strip is in sight in Mix, so the card says nothing of scrolling to them.
    clear_of_the_spotlight(&h);
    h.get_by_label(
        "Drag the Drums and the Bass faders down and the Lead's up, until you hear all three \
         and the Limiter takes off under 1 dB. Keep the song playing: each time it goes round, \
         this card says how much it took off.",
    );
    says(
        &h,
        2,
        "The Lead track is 24.0 dB under the Drums track. Turn the Lead up, or the Drums \
         down.",
    );
    press(&mut h, "Lead gain", Key::ArrowUp, 17);
    assert!(track(&h, "Lead").gain_db > -6.0);
    says(&h, 2, "Let it play to the end to measure it.");
    go_round(&mut h, &mut engine);
    let took = last_play(&h).limiter_db;
    says(
        &h,
        2,
        &format!(
            "The Limiter took off {} dB in the last full play. Turn the faders down, and let \
             the song go round again.",
            crate::mixer::signed(took, 1, false)
        ),
    );
    // The Drums and the Bass down by the mouse: room to spare.
    drag_fader(&mut h, "Drums gain", 30.0);
    drag_fader(&mut h, "Bass gain", 30.0);
    assert!(track(&h, "Drums").gain_db < 0.0 && track(&h, "Bass").gain_db < 0.0);
    go_round(&mut h, &mut engine);
    assert!(last_play(&h).limiter_db < 1.0);
    done(&mut h, 2);
    finish(&mut h, 3);
}

#[test]
fn left_and_right_spreads_the_keys_and_the_lead_and_centres_the_bass() {
    let (mut h, _engine) = lesson(Assist::Standard, "Left and right");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "In the middle",
        "Listen again: one ear hears it louder than the other. Which one?",
        "On the left",
    );
    // 3: the Keys left by the mouse, the Lead right by the keyboard.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Nothing sits on the left yet. Turn the Keys or the Lead left, to L30 or further.",
    );
    let keys = h.get_by_role_and_label(Role::Slider, "Keys pan").rect();
    drag(&mut h, keys.center(), keys.center() + vec2(0.0, 60.0));
    assert!(track(&h, "Keys").pan <= -0.3, "{}", track(&h, "Keys").pan);
    says(
        &h,
        2,
        "Nothing sits on the right yet. Turn the Keys or the Lead right, to R30 or further.",
    );
    press(&mut h, "Lead pan", Key::ArrowUp, 16);
    done(&mut h, 2);
    // 4: the Bass part of the way back by the keyboard, then to C by a double-click.
    clear_of_the_spotlight(&h);
    says(&h, 3, "The Bass's pan is at R40. Turn it to C.");
    press(&mut h, "Bass pan", Key::ArrowDown, 10);
    says(&h, 3, "The Bass's pan is at R20. Turn it to C.");
    let bass = h.get_by_role_and_label(Role::Slider, "Bass pan").rect();
    double_click_at(&mut h, bass.center());
    assert_eq!(track(&h, "Bass").pan, 0.0);
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn eq_cuts_the_pad_and_leads_lows_and_dips_the_pad_where_the_lead_plays() {
    let (mut h, _engine) = lesson(Assist::Standard, "EQ: room for each sound");
    next(&mut h, 0);
    // 2: the Pad's Low cut ticked, then raised; then the Lead's, by the keyboard.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "The Pad EQ's Low cut is off. Click its EQ and tick Low cut.",
    );
    h.get_by_role_and_label(Role::Button, "Pad EQ settings")
        .click();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "Low cut").click();
    h.run();
    says(
        &h,
        1,
        "The Pad's Low cut is at 80 Hz. Turn it up over 150 Hz.",
    );
    // Two thirds along, on its log scale from 20 Hz to 2 kHz: over 400 Hz.
    slide(&mut h, "Low cut frequency", 0.66);
    assert!(track(&h, "Pad").eq.low_cut.freq_hz > 150.0);
    h.key_press(Key::Escape);
    h.run();
    says(
        &h,
        1,
        "The Lead EQ's Low cut is off. Click its EQ and tick Low cut.",
    );
    h.get_by_role_and_label(Role::Button, "Lead EQ settings")
        .click();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "Low cut").focus();
    h.run();
    h.key_press(Key::Space);
    h.run();
    slide(&mut h, "Low cut frequency", 0.5);
    h.key_press(Key::Escape);
    h.run();
    done(&mut h, 1);
    // 3: the Pad's Peak down, first too low in pitch, then where the Lead plays.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Pad's Peak gain is at 0.0 dB. Turn it down under −3.0 dB.",
    );
    h.get_by_role_and_label(Role::Button, "Pad EQ settings")
        .click();
    h.run();
    // A quarter along, from −24 to +24 dB: −12 dB.
    slide(&mut h, "Peak gain", 0.25);
    // A tenth along, on its log scale from 20 Hz to 20 kHz: about 40 Hz.
    slide(&mut h, "Peak frequency", 0.1);
    let hz = track(&h, "Pad").eq.peak.freq_hz;
    says(
        &h,
        2,
        &format!(
            "The Pad's Peak frequency is at {}. Turn it up over 300 Hz.",
            crate::mixer::hz_text(hz)
        ),
    );
    slide(&mut h, "Peak frequency", 0.6);
    h.key_press(Key::Escape);
    h.run();
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn compression_switches_the_drums_compressor_on_and_sets_it_until_gr_moves() {
    let (mut h, mut engine) = lesson(Assist::Standard, "Compression");
    next(&mut h, 0);
    // 2: on, by the mouse.
    clear_of_the_spotlight(&h);
    says(&h, 1, "The Drums compressor is off. Switch it on.");
    h.get_by_role_and_label(Role::Button, "Drums compressor")
        .click();
    h.run();
    done(&mut h, 1);
    // 3: the Threshold down, then the Ratio up, from its settings.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Drums' Threshold is at −6.0 dB. Turn it down under −15.0 dB.",
    );
    h.get_by_role_and_label(Role::Button, "Drums compressor settings")
        .click();
    h.run();
    // 60 % along, from −60 to 0 dB: −24 dB.
    slide(&mut h, "Threshold", 0.6);
    says(
        &h,
        2,
        "The Drums' Ratio is at 2.0:1. Turn it up over 4.0:1.",
    );
    // 60 % along, on its log scale from 1:1 to 20:1: 6:1.
    slide(&mut h, "Ratio", 0.6);
    h.key_press(Key::Escape);
    h.run();
    done(&mut h, 2);
    // 4: played, GR moves.
    play(&mut h, 3);
    render(&mut engine, 24_000);
    let gr = (h.state().audio.as_ref().unwrap().shared).track_gain_reduction_db(0);
    assert!(gr > 0.0, "{gr}");
    finish(&mut h, 4);
}

#[test]
fn space_sends_the_lead_and_times_the_delay_to_a_dotted_eighth() {
    let (mut h, _engine) = lesson(Assist::Standard, "Space");
    next(&mut h, 0);
    // 2: the Reverb send up by the mouse; the Delay send by the keyboard.
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "The Lead's Reverb send is at −∞ dB. Turn it up over −20 dB.",
    );
    let reverb = (h.get_by_role_and_label(Role::Slider, "Lead reverb send"))
        .rect()
        .center();
    drag(&mut h, reverb, reverb - vec2(0.0, 130.0));
    assert!(track(&h, "Lead").sends_db[0] >= -20.5);
    says(
        &h,
        1,
        "The Lead's Delay send is at −∞ dB. Turn it up over −20 dB.",
    );
    press(&mut h, "Lead delay send", Key::ArrowUp, 60);
    done(&mut h, 1);
    // 3: a plain 1/8 first, then the dotted one; Feedback down by the keyboard.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Delay's Time is 1/4. Pick a dotted 1/8 from its menu.",
    );
    let pick = |h: &mut Harness<'_, App>, item: &str| {
        // Its left part: the Delay strip's right edge is past the Mixer's.
        let combo = h.get_by_role_and_label(Role::ComboBox, "Delay time").rect();
        click_at(h, combo.left_center() + vec2(20.0, 0.0));
        h.get_by_label(item).click();
        h.run();
    };
    pick(&mut h, "1/8");
    says(
        &h,
        2,
        "The Delay's Time is 1/8. Pick a dotted 1/8 from its menu.",
    );
    pick(&mut h, "1/8.  dotted");
    says(
        &h,
        2,
        "The Delay's Feedback is at 70 %. Turn it down under 50 %.",
    );
    press(&mut h, "Delay feedback", Key::ArrowDown, 25);
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn loudness_sets_the_ceiling_then_brings_the_song_to_about_minus_14_lufs() {
    let (mut h, mut engine) = lesson(Assist::Standard, "Loudness");
    next(&mut h, 0);
    // 2: measured.
    clear_of_the_spotlight(&h);
    says(&h, 1, "Play the whole song to measure it.");
    play_on(&mut h, &mut engine);
    go_round(&mut h, &mut engine);
    done(&mut h, 1);
    // 3: the Ceiling down by the keyboard, not far enough, then on.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The Limiter's Ceiling is at 0.0 dB. Turn it down under −1.0 dB.",
    );
    press(&mut h, "Limiter ceiling", Key::ArrowDown, 5);
    says(
        &h,
        2,
        "The Limiter's Ceiling is at −0.6 dB. Turn it down under −1.0 dB.",
    );
    press(&mut h, "Limiter ceiling", Key::ArrowDown, 4);
    done(&mut h, 2);
    // 4: changed, the song needs another full play; then the Master fader up by the
    // mouse, by as much as it's under −14 LUFS.
    clear_of_the_spotlight(&h);
    says(&h, 3, "Let it play to the end to measure it.");
    go_round(&mut h, &mut engine);
    let lufs = last_play(&h).lufs;
    says(
        &h,
        3,
        &format!(
            "The song's loudness is at {}. Bring it to −14.0 LUFS.",
            crate::mixer::lufs_text(lufs)
        ),
    );
    // Up a little by the mouse: louder, not loud enough.
    drag_fader(&mut h, "Master gain", -10.0);
    says(&h, 3, "Let it play to the end to measure it.");
    go_round(&mut h, &mut engine);
    let louder = last_play(&h).lufs;
    assert!(louder > lufs && louder < -15.0, "{louder}");
    says(
        &h,
        3,
        &format!(
            "The song's loudness is at {}. Bring it to −14.0 LUFS.",
            crate::mixer::lufs_text(louder)
        ),
    );
    // The rest of the way by the keyboard.
    let master = h.state().project.master_gain_db();
    master_to(&mut h, master - 14.0 - louder as f32);
    go_round(&mut h, &mut engine);
    let lufs = last_play(&h).lufs;
    assert!((-15.0..-13.0).contains(&lufs), "{lufs}");
    done(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn finish_and_share_mixes_the_band_then_exports_it_at_about_minus_14_lufs() {
    let (mut h, mut engine) = lesson_after(Assist::Standard, "Finish and share", |app| {
        app.files.answer_dialogs_in_tests();
    });
    next(&mut h, 0);
    // A checklist, every control working: the Mixer, brought forward.
    show_tab(&mut h, "Mixer");
    // 1: the Lead up by the keyboard, not far enough, then on.
    says(
        &h,
        1,
        "The Lead track is 18.0 dB under the Drums track. Turn the Lead up, or the Drums \
         down.",
    );
    press(&mut h, "Lead gain", Key::ArrowUp, 5);
    let under = -track(&h, "Lead").gain_db;
    says(
        &h,
        1,
        &format!(
            "The Lead track is {under:.1} dB under the Drums track. Turn the Lead up, or the \
             Drums down."
        ),
    );
    press(&mut h, "Lead gain", Key::ArrowUp, 10);
    done(&mut h, 1);
    // 2: both Low cuts, by the mouse.
    says(
        &h,
        2,
        "The Pad EQ's Low cut is off. Click its EQ and tick Low cut.",
    );
    for name in ["Pad", "Lead"] {
        // The Lead's fader, out of sight below, came into sight as it took the keyboard.
        let eq = format!("{name} EQ settings");
        h.get_by_role_and_label(Role::Button, &eq).scroll_to_me();
        h.run();
        h.get_by_role_and_label(Role::Button, &eq).click();
        h.run();
        h.get_by_role_and_label(Role::CheckBox, "Low cut").click();
        h.run();
        slide(&mut h, "Low cut frequency", 0.6);
        h.key_press(Key::Escape);
        h.run();
    }
    done(&mut h, 2);
    // 3: the Delay send up, by the mouse.
    says(
        &h,
        3,
        "Turn the Lead's Reverb or Delay send up over −20 dB.",
    );
    let delay = (h.get_by_role_and_label(Role::Slider, "Lead delay send"))
        .rect()
        .center();
    drag(&mut h, delay, delay - vec2(0.0, 130.0));
    done(&mut h, 3);
    // 4: played round, then the Master fader up to about −14 LUFS.
    says(&h, 4, "Play the whole song to measure it.");
    play_on(&mut h, &mut engine);
    go_round(&mut h, &mut engine);
    let lufs = last_play(&h).lufs;
    says(
        &h,
        4,
        &format!(
            "The song's loudness is at {}. Bring it to −14.0 LUFS.",
            crate::mixer::lufs_text(lufs)
        ),
    );
    let master = h.state().project.master_gain_db();
    master_to(&mut h, master - 14.0 - lufs as f32);
    // The output restarts, as after a device change, the song playing on: the new one
    // measures afresh, and its first whole pass counts.
    h.state_mut().restart_audio();
    engine = last_engine();
    render(&mut engine, 480);
    h.run();
    says(&h, 4, "Let it play to the end to measure it.");
    go_round(&mut h, &mut engine);
    // Each export ends as the File menu counts it, without its worker (`export`'s tests
    // render them). One of the mix at about −14 LUFS, before the export step begins,
    // doesn't count for it.
    let file = std::path::Path::new("song.wav");
    let export = |h: &mut Harness<'_, App>, command: &str, stems, lufs| {
        h.get_by_label("File").click();
        h.run();
        h.get_by_label(command).click();
        h.run();
        crate::file_menu::tests::pick_in_dialog(None);
        h.run();
        crate::file_menu::tests::export_ended(&mut h.state_mut().files, file, stems, lufs);
        h.run();
    };
    export(&mut h, "Export audio…", None, Some(-14.2));
    done(&mut h, 4);
    // 5: stopped, and exported: stems first, which aren't the song's mix, though the mix
    // exported last is at about −14 LUFS; then the mix, too quiet; then at about −14.
    h.key_press(Key::Space);
    h.run();
    let unexported = "Click File, then Export audio…, to save your song as a sound file.";
    says(&h, 5, unexported);
    export(&mut h, "Export stems…", Some(4), None);
    says(&h, 5, unexported);
    export(&mut h, "Export audio…", None, Some(-19.2));
    says(
        &h,
        5,
        "The export is at −19.2 LUFS. Bring it to −14.0 LUFS. Then export it again.",
    );
    export(&mut h, "Export audio…", None, Some(-14.2));
    let shown = file.display();
    h.get_by_label(&format!("Exported {shown}. −14.2 LUFS"));
    done(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn mixing_lessons_arrange_the_mix_layout_and_put_the_dock_back() {
    // From Compose, the layout a new window has, a Mixing lesson arranges Mix: the Mixer
    // across the top, every track's strip side by side in it, none scrolled off sideways.
    let (mut h, _engine) = lesson(Assist::Standard, "Left and right");
    assert_eq!(panes(h.state()), panes_of(Layout::Mix));
    let mixer = (h.state().dock.iter_leaves())
        .find(|(_, leaf)| leaf.tabs.contains(&Tab::Mixer))
        .unwrap()
        .1
        .viewport;
    for name in ["Drums", "Bass", "Keys", "Lead"] {
        let fader = h
            .get_by_role_and_label(Role::Slider, &format!("{name} gain"))
            .rect();
        let across = mixer.x_range();
        assert!(
            across.contains(fader.left()) && across.contains(fader.right()),
            "{name}'s strip in sight"
        );
    }
    // Exiting puts the dock back as it was.
    card_button(&mut h, "Exit");
    assert_eq!(lesson_at(&h), None);
    assert_eq!(panes(h.state()), panes_of(dock::DEFAULT));
}

#[test]
fn a_strips_control_cut_off_at_the_mixers_edge_is_passed_over_for_a_whole_one() {
    use egui_kittest::kittest::NodeT;
    let (mut h, _engine) = lesson(Assist::Standard, "Left and right");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "In the middle",
        "Listen again: one ear hears it louder than the other. Which one?",
        "On the left",
    );
    // 3, the pans: the Mixer scrolled right a little by the wheel cuts off the Drums' pan
    // at its left edge and leaves the Bass's whole.
    let mixer = (h.state().dock.iter_leaves())
        .find(|(_, leaf)| leaf.tabs.contains(&Tab::Mixer))
        .unwrap()
        .1
        .viewport;
    let keys = h.get_by_role_and_label(Role::Slider, "Keys pan").rect();
    h.hover_at(keys.center());
    h.run();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(-60.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(12);
    h.run();
    let pan = |h: &Harness<'_, App>, name: &str| {
        h.get_by_role_and_label(Role::Slider, &format!("{name} pan"))
            .rect()
    };
    let (drums, bass) = (pan(&h, "Drums"), pan(&h, "Bass"));
    assert!(
        drums.left() < mixer.left() && drums.right() > mixer.left(),
        "{drums:?} cut off"
    );
    assert!(mixer.contains_rect(bass), "{bass:?} whole");
    // The spotlight is on the Bass's strip, and the Drums' cut-off pan doesn't work.
    let hole = Tours::shown(&h.ctx).1.expect("a spotlight");
    assert!(
        hole.contains(bass.center()) && !hole.contains(drums.center()),
        "{hole:?}"
    );
    let shut = |h: &Harness<'_, App>, name: &str| {
        (h.get_by_role_and_label(Role::Slider, &format!("{name} pan")))
            .accesskit_node()
            .is_disabled()
    };
    assert!(shut(&h, "Drums") && !shut(&h, "Bass"));
}
