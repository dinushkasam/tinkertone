//! Tier 4's lessons (v0.5 design §5), each driven to its end through the window at the
//! size it opens at, through a wrong answer to each question and unmet checks, whose lines
//! saying what to try are checked word for word, as tiers 1 and 2's are.

use super::first_music::{
    answer, clear_of_the_spotlight, done, finish, keys_of, lesson, lesson_after, next, play,
    roll_at, says, step, write,
};
use super::*;

const C3: u8 = 48;
const D3: u8 = 50;
const E3: u8 = 52;
const F3: u8 = 53;
const A2: u8 = 45;
const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const G4: u8 = 67;
const A4: u8 = 69;
const BB4: u8 = 70;
const B4: u8 = 71;
const C5: u8 = 72;

/// Picks `chord` in the chord strip, then clicks in the grid a little past `tick` on
/// `key`'s row: the chord's root lands there, or on the nearest row above with its note.
fn place(h: &mut Harness<'_, App>, chord: &str, tick: u32, key: u8) {
    h.get_by_role_and_label(Role::Button, chord).click();
    h.run();
    let pos = roll_at(h, tick + 60, key);
    click_at(h, pos);
}

/// Clicks the chord helper's Sevenths switch.
fn sevenths(h: &mut Harness<'_, App>) {
    h.get_by_role_and_label(Role::CheckBox, "Sevenths").click();
    h.run();
}

fn undo(h: &mut Harness<'_, App>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
}

/// Holds `keys` down together on the computer keyboard, then lets them go.
fn hold(h: &mut Harness<'_, App>, keys: &[Key]) {
    for &key in keys {
        h.key_down(key);
        h.run();
    }
    for &key in keys {
        h.key_up(key);
    }
    h.run();
}

#[test]
fn seventh_chords_shows_the_sevenths_then_places_cmaj7_dm7_and_g7() {
    let (mut h, _engine) = lesson(Assist::Standard, "Seventh chords");
    assert!(h.query_by_label("I C").is_some(), "the strip shows triads");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first's top note is Bb, 10 semitones above C, which makes C7, a \
         dominant seventh, restless. The second's B, 11 up, makes Cmaj7, softer.",
        "The second",
    );
    // 4: the switch.
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Click Sevenths, beside the key in the chord helper's row.",
    );
    sevenths(&mut h);
    assert!(h.state().roll.sevenths);
    done(&mut h, 3);
    // 5: Cmaj7; Fmaj7 isn't one of the three; the switch off says to show sevenths again.
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "Still to place: Cmaj7 (C, E, G and B), Dm7 (D, F, A and C) and G7 (G, B, D and F).",
    );
    place(&mut h, "Imaj7 Cmaj7", 0, C4);
    place(&mut h, "IVmaj7 Fmaj7", 3 * BAR, C4);
    says(
        &h,
        4,
        "The notes at bar 4 make Fmaj7, F major seventh: not one of the chords to place.",
    );
    undo(&mut h);
    sevenths(&mut h);
    says(
        &h,
        4,
        "The chord strip shows triads now. Click Sevenths, beside the key, to show its \
         seventh chords again.",
    );
    sevenths(&mut h);
    place(&mut h, "ii7 Dm7", BAR, C4);
    says(
        &h,
        4,
        "So far: Cmaj7 and Dm7. Still to place: G7 (G, B, D and F).",
    );
    place(&mut h, "V7 G7", 2 * BAR, C4);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn the_dominant_seventh_lets_the_tritone_go_then_places_v7_and_i_at_pro() {
    let (mut h, _engine) = lesson(Assist::Pro, "The dominant seventh");
    assert_eq!(keys_of(&h, 0), [60, 64, 67, 60, 65, 69], "I and IV");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first goes from G7 to Am, vi, a surprise that leaves you waiting. \
         The second goes to C, I, home.",
        "The second",
    );
    // 4: F and B one after the other aren't held together; then E and C must be.
    clear_of_the_spotlight(&h);
    let hold_fb = "Hold F and B down together: F and J on your computer keyboard.";
    says(&h, 3, hold_fb);
    for key in [Key::F, Key::J] {
        h.key_press(key);
        h.run();
    }
    says(&h, 3, hold_fb);
    hold(&mut h, &[Key::F, Key::J]);
    let let_go = "Now let them go, then hold E4 and C5 together: D and K.";
    says(&h, 3, let_go);
    for key in [Key::D, Key::K] {
        h.key_press(key);
        h.run();
    }
    says(&h, 3, let_go);
    hold(&mut h, &[Key::D, Key::K]);
    done(&mut h, 3);
    // 5: G where G7 belongs; Cmaj7 where C does.
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "Bar 3 has no chord yet. It needs V7, G7 (G, B, D and F).",
    );
    place(&mut h, "V G", 2 * BAR, C4);
    says(&h, 4, "Bar 3 holds G (V). It needs V7, G7 (G, B, D and F).");
    undo(&mut h);
    sevenths(&mut h);
    place(&mut h, "V7 G7", 2 * BAR, C4);
    says(&h, 4, "Bar 4 has no chord yet. It needs I, C (C, E and G).");
    place(&mut h, "Imaj7 Cmaj7", 3 * BAR, C4);
    says(
        &h,
        4,
        "Bar 4 holds Cmaj7 (Imaj7). It needs I, C (C, E and G).",
    );
    undo(&mut h);
    sevenths(&mut h);
    place(&mut h, "I C", 3 * BAR, C4);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn the_dominant_seventh_starts_with_sevenths_on_as_seventh_chords_leaves_them() {
    let (mut h, _engine) = lesson_after(Assist::Standard, "The dominant seventh", |app| {
        app.roll.sevenths = true;
    });
    for press in ["Next", "Next", "The second", "Next", "Skip"] {
        card_button(&mut h, press);
    }
    assert_eq!(step(&h), 4);
    // As the card says: V7 G7 with Sevenths on, then off for I C.
    place(&mut h, "V7 G7", 2 * BAR, C4);
    says(&h, 4, "Bar 4 has no chord yet. It needs I, C (C, E and G).");
    sevenths(&mut h);
    place(&mut h, "I C", 3 * BAR, C4);
    done(&mut h, 4);
}

#[test]
fn ii_v_i_places_dm7_g7_and_cmaj7_a_bar_each() {
    let (mut h, _engine) = lesson(Assist::Standard, "ii–V–I");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first's chords are triads, Dm, G and C, plainer. The second's \
         each have a seventh on top, which makes them richer.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Bar 1 has no chord yet. It needs ii7, Dm7 (D, F, A and C).",
    );
    place(&mut h, "ii Dm", 0, C4);
    says(
        &h,
        3,
        "Bar 1 holds Dm (ii). It needs ii7, Dm7 (D, F, A and C).",
    );
    undo(&mut h);
    sevenths(&mut h);
    place(&mut h, "ii7 Dm7", 0, C4);
    place(&mut h, "V7 G7", BAR, C4);
    place(&mut h, "vi7 Am7", 2 * BAR, C4);
    says(
        &h,
        3,
        "Bar 3 holds Am7 (vi7). It needs Imaj7, Cmaj7 (C, E, G and B).",
    );
    undo(&mut h);
    place(&mut h, "Imaj7 Cmaj7", 2 * BAR, C4);
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn inversions_and_the_bass_walks_the_bass_then_holds_a_pedal() {
    let (mut h, _engine) = lesson(Assist::Standard, "Inversions and the bass");
    assert!(keys_of(&h, 0).is_empty(), "the Bass track is empty");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first's bass leaps from root to root, C down to G, up to A and \
         down to F. The second's climbs a step a bar.",
        "The second",
    );
    // 4: C under C; C again isn't in G; A2 after D3 leaps.
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Bar 1 needs a bass note at its very start: one of C's notes, C, E and G.",
    );
    write(&mut h, 0, C3);
    write(&mut h, BAR, C3);
    says(
        &h,
        3,
        "Bar 2's bass note, C3, isn't in G. Try one of its notes: G, B and D.",
    );
    undo(&mut h);
    write(&mut h, BAR, D3);
    write(&mut h, 2 * BAR, A2);
    write(&mut h, 3 * BAR, F3);
    says(
        &h,
        3,
        "From bar 2 to bar 3, the bass moves from D3 to A2: 5 semitones. Walk it a step: one \
         or two semitones.",
    );
    let (from, to) = (
        roll_at(&h, 2 * BAR + 300, A2),
        roll_at(&h, 2 * BAR + 300, E3),
    );
    drag(&mut h, from, to);
    assert_eq!(keys_of(&h, 0), [C3, D3, E3, F3]);
    done(&mut h, 3);
    // 5: each bar's note dragged down to C3; one deleted leaves a bar with none.
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "The bass moves from C3 in bar 1 to D3 in bar 2. A pedal keeps one note: move it to \
         C3.",
    );
    for (bar, key) in [(1, D3), (2, E3)] {
        let (from, to) = (
            roll_at(&h, bar * BAR + 300, key),
            roll_at(&h, bar * BAR + 300, C3),
        );
        drag(&mut h, from, to);
    }
    says(
        &h,
        4,
        "The bass moves from C3 in bar 1 to F3 in bar 4. A pedal keeps one note: move it to \
         C3.",
    );
    let last = roll_at(&h, 3 * BAR + 300, F3);
    click_at(&mut h, last);
    h.key_press(Key::Delete);
    h.run();
    says(
        &h,
        4,
        "Nothing in the bass sounds as bar 4 starts. A pedal sounds under every bar: hold one \
         note on, or play it again in each bar.",
    );
    write(&mut h, 3 * BAR, C3);
    assert_eq!(keys_of(&h, 0), [C3; 4]);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

/// Picks `item` in the Piano roll's Scale menu.
fn scale_menu(h: &mut Harness<'_, App>, item: &str) {
    h.get_by_label("Scale").click();
    h.run();
    h.get_by_label(item).click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
}

/// Clicks the note at `tick` on `key`'s row, then moves it `rows` rows with the arrows.
fn nudge(h: &mut Harness<'_, App>, tick: u32, key: u8, rows: i32) {
    let pos = roll_at(h, tick + 300, key);
    click_at(h, pos);
    let arrow = if rows > 0 {
        Key::ArrowUp
    } else {
        Key::ArrowDown
    };
    for _ in 0..rows.abs() {
        h.key_press(arrow);
        h.run();
    }
}

/// A point on Arrange's Scale row a little past bar `bar`'s line (from 0).
fn scale_row(h: &Harness<'_, App>, bar: u32) -> Pos2 {
    let lane = h.get_by_role_and_label(Role::Canvas, "Scale lane").rect();
    let view = &h.state().arrange;
    let x = (f64::from(bar * BAR) - view.left) as f32 * view.zoom;
    pos2(lane.left() + x + 20.0, lane.center().y)
}

/// Picks `key` in the menu of the scale change at bar `bar` (from 0).
fn set_change(h: &mut Harness<'_, App>, bar: u32, key: &str) {
    h.get_by_label(&format!("Scale change at bar {}", bar + 1))
        .click();
    h.run();
    h.get_by_label(key).click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
}

#[test]
fn dorian_picks_d_dorian_then_raises_the_sixths() {
    let (mut h, _engine) = lesson(Assist::Standard, "Dorian");
    assert_eq!(keys_of(&h, 0), [D4, F4, A4, BB4, C5, BB4, A4, D4]);
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: the first's fourth and sixth notes are Bb, D minor's darker sixth. The \
         second's are B, a semitone higher: that's Dorian.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(&h, 3, "The scale is D minor. Open Scale and pick D Dorian.");
    scale_menu(&mut h, "D Phrygian");
    says(
        &h,
        3,
        "The scale is D Phrygian. Open Scale and pick D Dorian.",
    );
    scale_menu(&mut h, "D Dorian");
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    let raise = "Bb4 isn't in D Dorian. Move it one row up, to B4.";
    says(&h, 4, raise);
    nudge(&mut h, 3 * PPQ, BB4, 1);
    says(&h, 4, raise);
    nudge(&mut h, 5 * PPQ, BB4, 1);
    assert_eq!(keys_of(&h, 0), [D4, F4, A4, B4, C5, B4, A4, D4]);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn mixolydian_and_lydian_lowers_the_seventh_then_raises_the_fourth() {
    let (mut h, _engine) = lesson(Assist::Standard, "Mixolydian and Lydian");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The second",
        "Listen again: the second's Bb, a semitone under B, is Mixolydian's lowered seventh. \
         The first's F#, a raised fourth, is Lydian's.",
        "The first",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "The scale is C major. Open Scale and pick C Mixolydian.",
    );
    scale_menu(&mut h, "C Lydian");
    says(
        &h,
        3,
        "The scale is C Lydian. Open Scale and pick C Mixolydian.",
    );
    scale_menu(&mut h, "C Mixolydian");
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "B4 isn't in C Mixolydian. Move it one row down, to Bb4.",
    );
    nudge(&mut h, 3 * PPQ, B4, -1);
    done(&mut h, 4);
    // 6: Lydian, from the Scale menu and the grid in one step.
    clear_of_the_spotlight(&h);
    says(
        &h,
        5,
        "The scale is C Mixolydian. Open Scale and pick C Lydian.",
    );
    scale_menu(&mut h, "C Lydian");
    says(&h, 5, "Bb4 isn't in C Lydian. Move it one row up, to B4.");
    nudge(&mut h, 3 * PPQ, BB4, 1);
    says(&h, 5, "F4 isn't in C Lydian. Move it one row up, to F#4.");
    nudge(&mut h, 5 * PPQ, F4, 1);
    assert_eq!(keys_of(&h, 0), [C4, E4, G4, B4, A4, F4 + 1, E4, C4]);
    done(&mut h, 5);
    play(&mut h, 6);
    finish(&mut h, 7);
}

#[test]
fn the_lift_changes_the_scale_at_bar_3_then_lifts_the_melody_a_tone() {
    let (mut h, _engine) = lesson(Assist::Standard, "The lift: up a key");
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The second",
        "Listen again: the second plays the chorus the same both times. In the first, the \
         second time is a semitone higher.",
        "The first",
    );
    // 3: a change at bar 4 is in the wrong place; at bar 3, Eb is the wrong key.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "From bar 3 the song is still in C major. In Arrange, double-click the Scale row, \
         under 4/4, at bar 3 to add a scale change there.",
    );
    let bar_4 = scale_row(&h, 3);
    double_click_at(&mut h, bar_4);
    says(
        &h,
        2,
        "The scale changes at bar 4. Drag its marker to bar 3.",
    );
    undo(&mut h);
    let bar_3 = scale_row(&h, 2);
    double_click_at(&mut h, bar_3);
    let pick = "Click its marker and pick D major: the Chords track plays D major there.";
    says(&h, 2, &format!("The scale from bar 3 is C major. {pick}"));
    set_change(&mut h, 2, "Eb");
    says(&h, 2, &format!("The scale from bar 3 is Eb major. {pick}"));
    set_change(&mut h, 2, "D");
    done(&mut h, 2);
    // 4: bars 3 and 4 boxed with the Select tool, then up a semitone, then another.
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "The note at bar 3 is E4; a tone above bar 1's E4 is F#4: move it two rows up.",
    );
    h.key_press(Key::Num1);
    h.run();
    let (from, to) = (
        roll_at(&h, 2 * BAR + 60, B4),
        roll_at(&h, 4 * BAR - 60, D4 - 1),
    );
    drag(&mut h, from, to);
    assert_eq!(h.state().roll.selected.len(), 7, "bars 3 and 4's notes");
    h.key_press(Key::ArrowUp);
    h.run();
    says(
        &h,
        3,
        "The note at bar 3 is F4; a tone above bar 1's E4 is F#4: move it one row up.",
    );
    h.key_press(Key::ArrowUp);
    h.run();
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn pivot_chords_places_am_in_bar_2_and_changes_to_g_major_there() {
    let (mut h, _engine) = lesson(Assist::Standard, "Pivot chords");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "The first",
        "Listen again: in the first, F goes straight to D, whose F# rubs against the F just \
         heard. The second goes through Am, which both keys share.",
        "The second",
    );
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Bar 2 has no chord yet. Place one both keys share, such as vi Am from the chord \
         strip.",
    );
    place(&mut h, "IV F", BAR, C4);
    says(
        &h,
        3,
        "Bar 2 holds F, whose F isn't in G major. Place a chord both keys share: C, Em, G or \
         Am.",
    );
    undo(&mut h);
    place(&mut h, "vi Am", BAR, C4);
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "From bar 2 the song is still in C major. In Arrange, double-click the Scale row, \
         under 4/4, at bar 2 to add a scale change there.",
    );
    let bar_2 = scale_row(&h, 1);
    double_click_at(&mut h, bar_2);
    set_change(&mut h, 1, "G");
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}
