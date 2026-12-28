//! Tier 2's lessons (beta design §6.8), each driven to its end through the window at the
//! size it opens at, through a wrong answer to each question and unmet checks, whose lines
//! saying what to try are checked word for word, as tier 1's are (`first_music`).

use super::first_music::{
    answer, clear_of_the_spotlight, done, finish, keys_of, lesson, next, play, roll_at, says, step,
    write,
};
use super::*;

const B2: u8 = 47;
const D3: u8 = 50;
const G3: u8 = 55;
const B3: u8 = 59;
const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const FS4: u8 = 66;
const G4: u8 = 67;
const GS4: u8 = 68;
const A4: u8 = 69;
const B4: u8 = 71;
const C5: u8 = 72;
const CS5: u8 = 73;
const D5: u8 = 74;
const E5: u8 = 76;

/// Picks `item` in the Piano roll's Scale menu.
fn scale(h: &mut Harness<'_, App>, item: &str) {
    h.get_by_label("Scale").click();
    h.run();
    h.get_by_label(item).click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
}

/// Clicks the note at `tick` on `key`'s row with Shift held: it joins the selection.
fn shift_click(h: &mut Harness<'_, App>, tick: u32, key: u8) {
    let pos = roll_at(h, tick, key);
    h.hover_at(pos);
    h.run();
    // Queued, the events get a frame each: Shift down, the press, the release, Shift up.
    h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::SHIFT,
        });
    }
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

/// Selects the chord of bar `bar` (from 0) on `keys`' rows: a click, then Shift-clicks.
fn select_chord(h: &mut Harness<'_, App>, bar: u32, keys: [u8; 3]) {
    let tick = bar * BAR + PPQ;
    let pos = roll_at(h, tick, keys[0]);
    click_at(h, pos);
    for key in &keys[1..] {
        shift_click(h, tick, *key);
    }
    assert_eq!(h.state().roll.selected.len(), 3, "bar {}'s chord", bar + 1);
}

/// Picks `chord` in the chord strip, then clicks in the grid at `tick` on `key`'s row.
fn place(h: &mut Harness<'_, App>, chord: &str, tick: u32, key: u8) {
    h.get_by_role_and_label(Role::Button, chord).click();
    h.run();
    let pos = roll_at(h, tick + 60, key);
    click_at(h, pos);
}

/// Selects the track named `name` from the track list, left of the lesson's card, then
/// presses the Piano roll's key strip, so the Edit commands go to its notes.
pub(super) fn pick_track(h: &mut Harness<'_, App>, name: &str) {
    let left = (h.query_all_by_role_and_label(Role::Button, name))
        .map(|n| n.rect())
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the track's button");
    click_at(h, left.center());
    let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
    click_at(h, pos2(roll.left() - 20.0, roll.top() + 40.0));
}

/// Undoes `times` steps.
fn undo(h: &mut Harness<'_, App>, times: usize) {
    for _ in 0..times {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
}

#[test]
fn minor_keys_and_mood_sets_a_minor_then_lowers_the_sharps() {
    let (mut h, _engine) = lesson(Assist::Standard, "Minor keys and mood");
    assert_eq!(keys_of(&h, 0), [A4, CS5, E5, CS5, B4, FS4, GS4, A4]);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The second",
        "Listen again: the second sounds bright, so it's major. The first's second note is \
         a semitone lower, which makes it minor and darker.",
        "The first",
    );
    next(&mut h, 2);
    // 4: A minor, not another A scale.
    clear_of_the_spotlight(&h);
    says(&h, 3, "That's A major. Open Scale again and pick A minor.");
    scale(&mut h, "A Dorian");
    says(&h, 3, "That's A Dorian. Open Scale again and pick A minor.");
    scale(&mut h, "A minor");
    // 5: each sharp a row down, by ↓; the last A moved off says to end on A. Undone, the
    // key is A major again, until Redo.
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    undo(&mut h, 1);
    says(
        &h,
        4,
        "The key went back to A major. Press Ctrl+Shift+Z to set A minor again.",
    );
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run();
    says(&h, 4, "C#5 isn't in A minor. Move it one row down, to C5.");
    let down = |h: &mut Harness<'_, App>, tick: u32, key: u8, times: usize| {
        let pos = roll_at(h, tick + 300, key);
        click_at(h, pos);
        for _ in 0..times {
            h.key_press(Key::ArrowDown);
            h.run();
        }
    };
    down(&mut h, PPQ, CS5, 1);
    says(&h, 4, "C#5 isn't in A minor. Move it one row down, to C5.");
    down(&mut h, 3 * PPQ, CS5, 1);
    says(&h, 4, "F#4 isn't in A minor. Move it one row down, to F4.");
    down(&mut h, BAR + PPQ, FS4, 1);
    down(&mut h, BAR + 3 * PPQ, A4, 2);
    says(&h, 4, "G#4 isn't in A minor. Move it one row down, to G4.");
    down(&mut h, BAR + 2 * PPQ, GS4, 1);
    says(&h, 4, "Your melody ends on G4. End it on an A, its home.");
    let last = roll_at(&h, BAR + 3 * PPQ + 300, G4);
    click_at(&mut h, last);
    for _ in 0..2 {
        h.key_press(Key::ArrowUp);
        h.run();
    }
    assert_eq!(keys_of(&h, 0), [A4, C5, E5, C5, B4, F4, G4, A4]);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn major_and_minor_chords_builds_c_f_g_and_am_at_the_beginner_level() {
    let (mut h, _engine) = lesson(Assist::Beginner, "Major and minor chords");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "Major",
        "Listen again: it sounds darker. Its third, C, is 3 semitones above its root, A, so \
         it's A minor.",
        "Minor",
    );
    next(&mut h, 2);
    // 4: C major, a note at a time.
    clear_of_the_spotlight(&h);
    says(&h, 3, "Still to build: C (C, E and G).");
    write(&mut h, 0, C4);
    says(
        &h,
        3,
        "The notes at bar 1, C4, make no chord yet: a chord needs three different notes.",
    );
    // C, F and G make Csus4: a C chord, but not C major.
    write(&mut h, 0, F4);
    write(&mut h, 0, G4);
    says(
        &h,
        3,
        "The notes at bar 1 make Csus4, C suspended fourth: not one of the chords to build.",
    );
    undo(&mut h, 2);
    write(&mut h, 0, E4);
    write(&mut h, 0, G4);
    // 5: F and G; Dm isn't one of them; then Am.
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    for key in [C4, F4, A4] {
        write(&mut h, BAR, key);
    }
    for key in [D4, G4, B4] {
        write(&mut h, 2 * BAR, key);
    }
    says(
        &h,
        4,
        "So far: C, F and G. Still to build: Am (A, C and E).",
    );
    for key in [D4, F4, A4] {
        write(&mut h, 3 * BAR, key);
    }
    says(
        &h,
        4,
        "The notes at bar 4 make Dm, D minor: not one of the chords to build.",
    );
    undo(&mut h, 3);
    for key in [C4, E4, A4] {
        write(&mut h, 3 * BAR, key);
    }
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn the_chords_of_a_key_places_i_iv_v_and_vi_from_the_strip_even_at_pro() {
    let (mut h, _engine) = lesson(Assist::Pro, "The chords of a key");
    assert!(
        h.query_by_label("I C").is_some(),
        "the lesson shows the strip"
    );
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The second",
        "Listen again: the second ends on Am, vi, which still sounds unsettled. The first \
         comes home to C, I.",
        "The first",
    );
    // 3: I.
    clear_of_the_spotlight(&h);
    says(&h, 2, "Still to place: C (C, E and G).");
    place(&mut h, "I C", 0, C4);
    // 4: IV and V; ii isn't one of them; then vi.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "So far: C. Still to place: F (F, A and C), G (G, B and D) and Am (A, C and E).",
    );
    place(&mut h, "IV F", BAR, C4);
    place(&mut h, "V G", 2 * BAR, C4);
    place(&mut h, "ii Dm", 3 * BAR, C4);
    says(
        &h,
        3,
        "The notes at bar 4 make Dm, D minor: not one of the chords to place.",
    );
    undo(&mut h, 1);
    place(&mut h, "vi Am", 3 * BAR, C4);
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn progressions_writes_i_v_vi_iv_a_bar_each() {
    let (mut h, _engine) = lesson(Assist::Standard, "Progressions");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen again: the first goes C, F, G and back to C, all major: that's I–IV–V–I. The \
         second's third chord is minor, vi.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(&h, 2, "Bar 1 has no chord yet. It needs I, C (C, E and G).");
    for key in [C4, E4, G4] {
        write(&mut h, 0, key);
    }
    for key in [C4, F4, A4] {
        write(&mut h, BAR, key);
    }
    says(&h, 2, "Bar 2 holds F/C (IV). It needs V, G (G, B and D).");
    undo(&mut h, 3);
    for key in [D4, G4, B4] {
        write(&mut h, BAR, key);
    }
    for key in [C4, E4] {
        write(&mut h, 2 * BAR, key);
    }
    says(
        &h,
        2,
        "Bar 3's notes, C4 and E4, make no chord yet. It needs vi, Am (A, C and E).",
    );
    write(&mut h, 2 * BAR, A4);
    for key in [C4, F4, A4] {
        write(&mut h, 3 * BAR, key);
    }
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn smooth_chords_turns_v_vi_and_iv_down_even_at_pro() {
    let (mut h, _engine) = lesson(Assist::Pro, "Smooth chords");
    assert!(
        h.query_by_label("Previous inversion").is_some(),
        "the lesson shows the inversions"
    );
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The second",
        "Listen again: in the second every chord leaps up to a new place, then falls back. \
         In the first, the notes barely move.",
        "The first",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "From bar 1 to bar 2, a voice moves from G4 to D5: 7 semitones. Select bar 2's chord \
         and press Previous inversion.",
    );
    // Bar 2's G, by the shortcut: once isn't enough, twice is.
    select_chord(&mut h, 1, [G4, B4, D5]);
    let previous = Modifiers::COMMAND | Modifiers::SHIFT;
    h.key_press_modifiers(previous, Key::ArrowDown);
    h.run();
    says(
        &h,
        3,
        "From bar 1 to bar 2, a voice moves from G4 to B4: 4 semitones. Select bar 2's chord \
         and press Previous inversion.",
    );
    h.key_press_modifiers(previous, Key::ArrowDown);
    h.run();
    let mut bar_2 = keys_of(&h, 0)[3..6].to_vec();
    bar_2.sort_unstable();
    assert_eq!(bar_2, [B3, D4, G4]);
    // Bar 3's Am and bar 4's F, by the chord helper's button.
    says(
        &h,
        3,
        "From bar 2 to bar 3, a voice moves from D4 to C5: 10 semitones. Select bar 3's chord \
         and press Previous inversion.",
    );
    select_chord(&mut h, 2, [A4, C5, E5]);
    for _ in 0..2 {
        h.get_by_role_and_label(Role::Button, "Previous inversion")
            .click();
        h.run();
    }
    select_chord(&mut h, 3, [F4, A4, C5]);
    h.get_by_role_and_label(Role::Button, "Previous inversion")
        .click();
    h.run();
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn melody_over_chords_puts_chord_notes_on_most_strong_beats_at_the_beginner_level() {
    let (mut h, _engine) = lesson(Assist::Beginner, "Melody over chords");
    assert_eq!(
        keys_of(&h, 1)[..3],
        [48, 52, 55],
        "the Chords track plays C"
    );
    assert_eq!(keys_of(&h, 1)[3..6], [B2, D3, G3]);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen again: in the first, the notes on the strong beats rub against the chords. \
         In the second they're the chords' own notes, so the melody sits on them.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Nothing sounds on bar 1, beat 1 yet. Put a note on beats 1 and 3 of each bar.",
    );
    // E4 held from beat 1 through beat 3 sounds on both.
    write(&mut h, 0, E4);
    let (end, longer) = (roll_at(&h, PPQ - 40, E4), roll_at(&h, 3 * PPQ - 40, E4));
    drag(&mut h, end, longer);
    assert_eq!(track_notes(&h, 0)[0].len, 3 * PPQ);
    says(
        &h,
        2,
        "Nothing sounds on bar 2, beat 1 yet. Put a note on beats 1 and 3 of each bar.",
    );
    // Two of eight strong-beat notes are chord notes.
    for (i, key) in (2..).zip([F4, A4, B4, D5, E4, G4]) {
        write(&mut h, i * 2 * PPQ, key);
    }
    says(
        &h,
        2,
        "2 of 8 strong-beat notes are chord notes; make at least 5. Bar 2, beat 1: F4 isn't \
         in G. Try G, B or D there.",
    );
    // Without the Chords track's notes there's nothing to fit. The track list is outside
    // the step's controls, so they go as an edit from elsewhere would take them.
    let chords = h.state_mut().project.track_mut(1).unwrap();
    let all: Vec<usize> = (0..chords.notes().len()).collect();
    chords.remove_notes(&all);
    h.run();
    says(
        &h,
        2,
        "There's no chord under bar 1, beat 1: the Chords track should play one there. Press \
         Ctrl+Z to bring its notes back.",
    );
    undo(&mut h, 1);
    assert_eq!(keys_of(&h, 1)[..3], [48, 52, 55], "the chords are back");
    // Three moved onto their chords make five.
    for (tick, from, to) in [(BAR, F4, G4), (BAR + 2 * PPQ, A4, B4), (2 * BAR, B4, C5)] {
        let (a, b) = (roll_at(&h, tick + 300, from), roll_at(&h, tick + 300, to));
        drag(&mut h, a, b);
    }
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

/// Starts lesson `name` from the Help menu, by its chapter (a lesson's card may sit over
/// the Learn tab's lower rows).
fn begin(h: &mut Harness<'_, App>, name: &str) {
    let lessons = &h.state().tours.lessons;
    let chapter = lessons.iter().find(|l| l.name == name).unwrap().chapter;
    h.get_by_label("Help").click();
    h.run();
    h.get_by_label(chapter).click();
    h.run();
    h.get_by_role_and_label(Role::Button, name).click();
    h.run();
    if h.query_by_label("Don't save").is_some() {
        h.get_by_role_and_label(Role::Button, "Don't save").click();
        h.run();
    }
    let running = h.state().tours.lesson().map(|l| l.name);
    assert_eq!(running, Some(name), "{name} starts");
}

/// A way out of a lesson.
type End = fn(&mut Harness<'_, App>);

/// The Piano roll's view, its new notes' length, its tool and the snap.
fn view_of(h: &Harness<'_, App>) -> (f64, f32, f32, u32, Tool, Snap) {
    let app = h.state();
    let r = &app.roll;
    (
        r.left,
        r.top,
        r.zoom,
        r.note_len,
        r.tool,
        app.transport.snap,
    )
}

#[test]
fn a_lesson_puts_back_the_view_and_snap_it_found_however_it_ends() {
    let mut app = offline_app(None);
    app.start.close();
    (app.roll.left, app.roll.top, app.roll.zoom) = (960.0, 50.0, 0.2);
    app.roll.note_len = 2 * PPQ;
    app.transport.snap = Snap::Beat;
    app.roll.tool = Tool::Select;
    let mut h = sized(app, DEFAULT_WINDOW);
    let mine = view_of(&h);
    // A tier 2 lesson leaves the tool alone.
    let lesson = (0.0, 72.5, 0.14 / 4.0, BAR, Tool::Select, Snap::Sixteenth);
    // New, Open, the start screen and the tours are out of reach during a lesson, so it
    // ends by Exit or Finish.
    let ends: [(&str, End); 2] = [
        ("Exit", |h| card_button(h, "Exit")),
        ("Finish", |h| {
            let presses = [
                "Next", "Minor", "Next", "Next", "Skip", "Skip", "Skip", "Finish",
            ];
            for press in presses {
                card_button(h, press);
            }
        }),
    ];
    for (way, end) in ends {
        begin(&mut h, "Major and minor chords");
        assert_eq!(view_of(&h), lesson, "the lesson's own view");
        end(&mut h);
        assert!(h.state().tours.lesson().is_none(), "{way} ends it");
        assert_eq!(view_of(&h), mine, "{way} puts the view back");
    }
    // A Further lesson takes up the Draw tool, and gives yours back.
    begin(&mut h, "Seventh chords");
    assert_eq!(h.state().roll.tool, Tool::Draw);
    card_button(&mut h, "Exit");
    assert_eq!(view_of(&h), mine, "Exit gives the Select tool back");
}

#[test]
fn a_lesson_shows_the_chord_helper_it_needs_over_the_users_own_switch() {
    let mut app = offline_app(None);
    app.start.close();
    let mut h = sized(app, DEFAULT_WINDOW);
    let shown = |h: &Harness<'_, App>| {
        (
            h.query_by_label("Previous inversion").is_some(),
            h.state().roll.chord_helper,
        )
    };
    assert_eq!(shown(&h), (false, false), "off at Standard");
    begin(&mut h, "The chords of a key");
    assert_eq!(shown(&h), (true, false), "shown, the switch untouched");
    card_button(&mut h, "Exit");
    // At Pro, then Beginner, then Standard, chosen before the lesson: shown in it.
    for level in ["Pro", "Beginner", "Standard"] {
        open_settings(&mut h);
        h.get_by_role_and_label(Role::RadioButton, level).click();
        h.run();
        h.key_press(Key::Escape);
        h.run();
        begin(&mut h, "The chords of a key");
        assert!(shown(&h).0, "{level}");
        card_button(&mut h, "Exit");
    }
    assert_eq!(shown(&h), (false, false), "the user's switch, off");
    // On by the user's own switch, it stays on after the lesson.
    view_menu(&mut h, Role::CheckBox, "Chord helper");
    begin(&mut h, "Smooth chords");
    card_button(&mut h, "Exit");
    assert_eq!(shown(&h), (true, true));
}

const F2: u8 = 41;
const G2: u8 = 43;
const A2: u8 = 45;
const C3: u8 = 48;
const E3: u8 = 52;

/// Clicks the dock's tab named `name`: of the nodes so named, the shortest, as the Piano
/// roll's canvas shares its tab's name.
pub(super) fn show_tab(h: &mut Harness<'_, App>, name: &str) {
    let tab = (h.get_all_by_label(name))
        .map(|n| n.rect())
        .min_by(|a, b| a.height().total_cmp(&b.height()))
        .expect("the tab")
        .center();
    // A press and a release a frame apart, as egui_dock takes a tab's click.
    h.hover_at(tab);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: tab,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    assert!(
        (crate::dock::active_tabs(&h.state().dock).iter()).any(|t| t.title() == name),
        "{name} in front"
    );
}

/// Scrolls the Piano roll by the wheel, `rows` rows up (or down, negative), over a few
/// frames for its smooth scrolling to land.
fn scroll_rows(h: &mut Harness<'_, App>, rows: f32) {
    let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
    h.hover_at(roll.center());
    h.run();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, rows * 14.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
}

/// Toggles step `step` of bar `bar` (from 1) in the Drum grid's row `drum` by the
/// keyboard: from a step of the row in sight, the arrows walk to it, scrolling the grid,
/// and Space toggles it. The song's bars are 4/4, sixteen steps each.
fn toggle(h: &mut Harness<'_, App>, drum: &str, bar: u32, step: u32) {
    let prefix = format!("{drum}, bar ");
    let (label, at) = {
        use egui_kittest::kittest::NodeT;
        // Within the spotlight: a step scrolled out of sight takes no focus during it.
        let hole = Tours::shown(&h.ctx).1.expect("the grid spotlit");
        let node = h
            .query_all_by_label_contains(&prefix)
            .find(|n| hole.contains(n.rect().center()))
            .expect("a step in sight");
        let label = node.accesskit_node().label().expect("named").to_string();
        let rest = label.strip_prefix(&prefix).expect("the row's");
        let (b, s) = rest.split_once(", step ").expect("bar and step");
        let at = (b.parse::<u32>().unwrap() - 1) * 16 + s.parse::<u32>().unwrap();
        (label, at)
    };
    h.get_by_label(&label).focus();
    h.run();
    let to = (bar - 1) * 16 + step;
    let key = if to > at {
        Key::ArrowRight
    } else {
        Key::ArrowLeft
    };
    for _ in 0..to.abs_diff(at) {
        h.key_press(key);
        h.run();
    }
    h.key_press(Key::Space);
    h.run();
}

/// Plays the song from the Play / Stop button (the focus may be on a control that takes
/// Space), which passes step `at`.
fn play_button(h: &mut Harness<'_, App>, at: usize) {
    assert_eq!(step(h), at);
    clear_of_the_spotlight(h);
    h.get_by_role_and_label(Role::Button, "Play / Stop").click();
    h.run();
    done(h, at);
}

#[test]
fn bass_lines_plays_each_root_then_moves_between_them() {
    let (mut h, _engine) = lesson(Assist::Standard, "Bass lines");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen again: in the first the bass stays on C while the chords change, so it \
         doesn't follow them, and under G it clashes. In the second it moves to each chord's \
         root.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Bar 1 needs a bass note at its very start: C, the root of C.",
    );
    write(&mut h, 0, C3);
    write(&mut h, BAR, A2);
    says(
        &h,
        2,
        "Bar 2's bass note is A2, but G's root is G: move it two rows down.",
    );
    undo(&mut h, 1);
    for (bar, key) in [(1, G2), (2, A2)] {
        write(&mut h, bar * BAR, key);
    }
    // With the Chords track emptied there are no roots to play: the card says so. The
    // track list is outside the step's controls, so its notes go as an edit from elsewhere
    // would take them.
    let chords = h.state_mut().project.track_mut(1).unwrap();
    let all: Vec<usize> = (0..chords.notes().len()).collect();
    chords.remove_notes(&all);
    h.run();
    says(
        &h,
        2,
        "There's no chord under bar 1: the Chords track should play one there. Press Ctrl+Z \
         to bring its notes back.",
    );
    undo(&mut h, 1);
    write(&mut h, 3 * BAR, F2);
    done(&mut h, 2);
    next(&mut h, 3);
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "0 of 4 notes between the roots so far: add a fifth, or a note a step from the next \
         root.",
    );
    for (tick, key) in [(PPQ, G2), (2 * PPQ, C3), (3 * PPQ, A2)] {
        write(&mut h, tick, key);
    }
    says(
        &h,
        4,
        "3 of 4 notes between the roots so far: add a fifth, or a note a step from the next \
         root.",
    );
    write(&mut h, BAR + PPQ, D3);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn drums_that_fit_puts_a_fill_at_the_end_of_each_section() {
    let (mut h, _engine) = lesson(Assist::Standard, "Drums that fit");
    // Arrange names the sections, from the lesson song's explanation.
    for section in ["Verse, bars 1–2", "Chorus, bars 3–4"] {
        assert!(
            h.query_all_by_label_contains(section).next().is_some(),
            "{section}"
        );
    }
    // During a step, the View menu offers the song's explanation, which the step's words
    // point to, and nothing else.
    h.get_by_label("View").click();
    h.run();
    let enabled = |h: &Harness<'_, App>, name: &str| {
        use egui_kittest::kittest::NodeT;
        !h.get_by_role_and_label(Role::CheckBox, name)
            .accesskit_node()
            .is_disabled()
    };
    assert!(enabled(&h, "Song explanation"));
    assert!(!enabled(&h, "Mixer"));
    h.key_press(Key::Escape);
    h.run();
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first keeps the same beat right up to the crash. The second breaks \
         into snare and toms in its last beats, leading into it.",
        "The second",
    );
    assert!(shows(&h, Tab::DrumGrid));
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Bar 2, the verse's last bar, has 1 snare or tom hit in beats 3 and 4. A fill needs \
         three or more: click steps 9 to 16 in the Snare, Low tom or High-mid tom rows.",
    );
    toggle(&mut h, "Low tom", 2, 9);
    says(
        &h,
        3,
        "Bar 2, the verse's last bar, has 2 snare or tom hits in beats 3 and 4. A fill needs \
         three or more: click steps 9 to 16 in the Snare, Low tom or High-mid tom rows.",
    );
    toggle(&mut h, "High-mid tom", 2, 11);
    done(&mut h, 3);
    says(
        &h,
        4,
        "Bar 4, the chorus's last bar, has 1 snare or tom hit in beats 3 and 4. A fill needs \
         three or more: click steps 9 to 16 in the Snare, Low tom or High-mid tom rows.",
    );
    toggle(&mut h, "Low tom", 4, 9);
    toggle(&mut h, "High-mid tom", 4, 11);
    done(&mut h, 4);
    play_button(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn verse_and_chorus_lifts_the_chorus_melody() {
    let (mut h, _engine) = lesson(Assist::Standard, "Verse and chorus");
    assert!(
        h.query_all_by_label_contains("Chorus, bars 3–4")
            .next()
            .is_some()
    );
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen again: the first plays its verse twice, so nothing changes. The second's \
         chorus climbs higher, over new chords.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The chorus, bars 3 and 4, is still a copy of the verse. Move two or more of its \
         melody notes higher, or change one of its chords.",
    );
    let lift = |h: &mut Harness<'_, App>, tick: u32, from: u8, to: u8| {
        let (a, b) = (roll_at(h, tick + 300, from), roll_at(h, tick + 300, to));
        drag(h, a, b);
    };
    // The chorus's first chord turned to an inversion is the same chord, and deleted it is
    // no other chord: neither makes the chorus differ.
    let still = "The chorus, bars 3 and 4, is still a copy of the verse. Move two or more of \
                 its melody notes higher, or change one of its chords.";
    pick_track(&mut h, "Chords");
    scroll_rows(&mut h, -20.0);
    let top = h.state().roll.top;
    assert!((55.5..=60.0).contains(&top), "C3 to G3 in sight from {top}");
    select_chord(&mut h, 2, [C3, E3, G3]);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowUp);
    h.run();
    says(&h, 2, still);
    h.key_press(Key::Delete);
    h.run();
    says(&h, 2, still);
    undo(&mut h, 2);
    scroll_rows(&mut h, 20.0);
    pick_track(&mut h, "Melody");
    lift(&mut h, 2 * BAR, E4, A4);
    says(
        &h,
        2,
        "One melody note differs from the verse. Change at least one more, or a chord, so \
         the chorus stands out.",
    );
    lift(&mut h, 2 * BAR + PPQ, G4, C5);
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn who_plays_what_writes_a_bass_line_and_a_melody_for_four_roles() {
    let (mut h, _engine) = lesson(Assist::Beginner, "Who plays what");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen again: the first plays low notes one at a time, a bass line. The second \
         plays chords, several notes together: the harmony.",
        "The second",
    );
    // 3: the Bass track.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Select the Bass track: click its lane in Arrange, the third row.",
    );
    let lane = in_lane(&h, 2, BAR / 2);
    click_at(&mut h, lane);
    // 4: low notes, scrolled down to.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "No track plays a bass line yet: on the Bass track, write low notes one at a time, \
         below G3, such as C3 and F2.",
    );
    scroll_rows(&mut h, -24.0);
    let top = h.state().roll.top;
    assert!(top <= 54.0, "scrolled down to {top}");
    let low = (top - 4.0) as u8;
    write(&mut h, 0, low);
    write(&mut h, BAR, low - 2);
    // 5: the Melody track.
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    let lane = in_lane(&h, 3, BAR / 2);
    click_at(&mut h, lane);
    // 6: four notes, scrolled back up to.
    done(&mut h, 4);
    clear_of_the_spotlight(&h);
    scroll_rows(&mut h, 16.0);
    let top = h.state().roll.top;
    assert!((66.0..=71.0).contains(&top), "E4 to G4 in sight from {top}");
    // Three notes aren't a melody yet; a fourth makes one.
    let none = "No track plays a melody yet: on the Melody track, write four or more notes one \
                at a time, from C4 up.";
    for (i, key) in (0..).zip([G4, E4, G4]) {
        write(&mut h, i * PPQ, key);
    }
    says(&h, 5, none);
    write(&mut h, 3 * PPQ, F4);
    done(&mut h, 5);
    play(&mut h, 6);
    finish(&mut h, 7);
}

/// The velocity lane, from the step that spotlights it.
fn velocity_lane(h: &Harness<'_, App>) -> egui::Rect {
    Tours::shown(&h.ctx)
        .1
        .expect("the lane spotlit")
        .shrink(4.0)
}

#[test]
fn building_energy_plays_the_chorus_harder_then_turns_it_up_at_pro() {
    let (mut h, _engine) = lesson(Assist::Pro, "Building energy");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The second",
        "Listen again: the second stays as soft as it began. The first's chords get louder \
         from bar 3.",
        "The first",
    );
    // 3: the chorus's chords selected, a click and Shift-clicks, then a velocity bar
    // dragged up.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "The chorus's chords are as soft as the verse's. Select them, then drag one of their \
         bars up in the velocity lane.",
    );
    let (bar_3, bar_4) = (2 * BAR + 3 * PPQ, 3 * BAR + 2 * PPQ);
    let first = roll_at(&h, bar_3, C4);
    click_at(&mut h, first);
    for (tick, key) in [
        (bar_3, E4),
        (bar_3, A4),
        (bar_4, C4),
        (bar_4, F4),
        (bar_4, A4),
    ] {
        shift_click(&mut h, tick, key);
    }
    assert_eq!(h.state().roll.selected.len(), 6, "the chorus's chords");
    let lane = velocity_lane(&h);
    let x = roll_at(&h, 2 * BAR, C4).x + 1.0;
    let y = |vel: f32| lane.bottom() - 8.0 - (lane.height() - 20.0) * vel;
    drag(&mut h, pos2(x, y(0.5)), pos2(x, y(0.9)));
    let chorus: Vec<f32> = (track_notes(&h, 0).iter())
        .filter(|n| n.start >= 2 * BAR)
        .map(|n| n.vel)
        .collect();
    assert!(chorus.iter().all(|&v| v > 0.8), "{chorus:?}");
    // 4: volume automation, a point at bar 1, then a higher one at bar 3. The chorus
    // played harder still counts: undone, the card asks for it back.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    undo(&mut h, 1);
    says(
        &h,
        3,
        "The chorus's chords are as soft as the verse's. Select them, then drag one of their \
         bars up in the velocity lane.",
    );
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run();
    says(
        &h,
        3,
        "Open the Piano track's automation menu, right of its name in Arrange, and pick \
         Volume lane. Then click in the lane low at bar 1 and higher at bar 3.",
    );
    h.get_by_label("Piano automation").click();
    h.run();
    h.get_by_label("Volume lane").click();
    h.run();
    let at = |h: &Harness<'_, App>, tick: u32, db: f32| {
        let lane = h.get_by_role_and_label(Role::Canvas, "Piano volume lane");
        let inner = lane.rect().shrink2(vec2(0.0, 6.0));
        let y = inner.bottom() - (db + 60.0) / 72.0 * inner.height();
        pos2(inner.left() + tick as f32 * 0.02, y)
    };
    let quiet = at(&h, 30, -12.0);
    click_at(&mut h, quiet);
    says(
        &h,
        3,
        "The volume isn't higher at bar 3 than at bar 1 yet. Click a point lower at bar 1, or \
         higher at bar 3: 3 dB or more.",
    );
    let loud = at(&h, 2 * BAR + 30, 0.0);
    click_at(&mut h, loud);
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn a_whole_song_ticks_four_roles_two_sections_and_sixteen_bars() {
    let (mut h, _engine) = lesson(Assist::Standard, "A whole song");
    next(&mut h, 0);
    // 2: four roles. Drums from the Drum grid.
    says(
        &h,
        1,
        "No track keeps the beat yet: select the Drums track and add four or more hits in \
         the Drum grid.",
    );
    show_tab(&mut h, "Drum grid");
    for step in [1, 5, 9, 13] {
        h.get_by_label(&format!("Kick, bar 1, step {step}")).click();
        h.run();
    }
    says(
        &h,
        1,
        "No track plays chords yet: on the Chords track, write three notes that start \
         together, such as C4, E4 and G4.",
    );
    show_tab(&mut h, "Piano roll");
    pick_track(&mut h, "Chords");
    for key in [C4, E4, G4] {
        write(&mut h, 0, key);
    }
    for bar in 1..4 {
        for key in [C4, F4, A4] {
            write(&mut h, bar * BAR, key);
        }
    }
    pick_track(&mut h, "Bass");
    scroll_rows(&mut h, -24.0);
    let low = (h.state().roll.top - 4.0) as u8;
    write(&mut h, 0, low);
    write(&mut h, BAR, low - 2);
    scroll_rows(&mut h, 24.0);
    pick_track(&mut h, "Melody");
    for (i, key) in (0..).zip([E4, G4, A4, G4]) {
        write(&mut h, i * PPQ, key);
    }
    // 3: two sections: bars 1 to 4 copied on are alike until the copy changes.
    done(&mut h, 1);
    says(
        &h,
        2,
        "Only one four-bar block holds notes so far. Copy your bars on: in Arrange, drag \
         across them on every track, then press Ctrl+D.",
    );
    let range = |h: &mut Harness<'_, App>, bars: std::ops::Range<u32>| {
        let from = in_lane(h, 0, bars.start * BAR + PPQ / 4);
        let to = in_lane(h, 3, bars.end * BAR - PPQ / 4);
        drag(h, from, to);
    };
    range(&mut h, 0..4);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run();
    says(
        &h,
        2,
        "Your four-bar blocks are all alike, so the song has one section. Change the chords \
         or the melody in one of them, such as bars 5 to 8.",
    );
    // Bar 5's melody, opened in the Piano roll from its lane, two notes higher.
    let bar_5 = in_lane(&h, 3, 4 * BAR + PPQ / 2);
    double_click_at(&mut h, bar_5);
    for (beat, from, to) in [(0, E4, A4), (1, G4, C5)] {
        let tick = 4 * BAR + beat * PPQ + 300;
        let (a, b) = (roll_at(&h, tick, from), roll_at(&h, tick, to));
        drag(&mut h, a, b);
    }
    // 4: sixteen bars: a song cut to 8 bars is too short, and its bars 9 to 16 are empty.
    done(&mut h, 2);
    says(
        &h,
        3,
        "Nothing plays in bars 9 to 16 yet. Copy bars on in Arrange, or write more, until \
         every bar up to 16 holds music.",
    );
    type_into(Role::SpinButton, "Length", "8")(&mut h);
    assert_eq!(h.state().project.length(), 8 * BAR);
    says(
        &h,
        3,
        "The song is 8 bars long. Set Length, at the top of the window, to 16 bars or more.",
    );
    // Copied on twice, bars 5 to 8 fill bars 9 to 16, and the song grows to hold them.
    range(&mut h, 4..8);
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::D);
        h.run();
    }
    done(&mut h, 3);
    // 5: the last copy undone, Play doesn't end the lesson; redone, it does.
    undo(&mut h, 1);
    h.key_press(Key::Space);
    h.run();
    says(
        &h,
        4,
        "Your work changed since the last step. Press Ctrl+Z or Ctrl+Shift+Z to bring it back.",
    );
    h.key_press(Key::Space);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run();
    play(&mut h, 4);
    finish(&mut h, 5);
}
