//! Tier 1's lessons (beta design §6.8), each driven to its end through the window at the
//! size it opens at, through one wrong answer or unmet check at least, so the card's line
//! saying what to try is seen. Each do step with a control checks that the card leaves it
//! in sight.

use super::*;

/// The window at the size it opens at, at assist level `level`, with lesson `name`
/// started from the Learn tab on its own song; and the engine playing it.
pub(super) fn lesson(level: Assist, name: &str) -> (Harness<'static, App>, Engine) {
    lesson_after(level, name, |_| {})
}

/// [`lesson`], once `before` has set up the app.
pub(super) fn lesson_after(
    level: Assist,
    name: &str,
    before: impl FnOnce(&mut App),
) -> (Harness<'static, App>, Engine) {
    let mut app = offline_app(None);
    let engine = last_engine();
    before(&mut app);
    (lesson_in(app, level, name), engine)
}

/// The window at the size it opens at, for `app` at assist level `level`, with lesson
/// `name` started from the Learn tab on its own song.
pub(super) fn lesson_in(mut app: App, level: Assist, name: &str) -> Harness<'static, App> {
    app.settings.assist = Some(level);
    app.apply_assist();
    app.start.close();
    let mut h = sized(app, DEFAULT_WINDOW);
    h.get_by_role_and_label(Role::Button, "Learn").click();
    h.run();
    // Lower in the list, a lesson is scrolled to first.
    h.get_by_role_and_label(Role::Button, name).scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::Button, name).click();
    h.run();
    assert_eq!(step(&h), 0, "{name} starts");
    h
}

/// The step under way.
pub(super) fn step(h: &Harness<'_, App>) -> usize {
    lesson_at(h).expect("a lesson is under way").1
}

/// Moves on from an explanation, from step `at`.
pub(super) fn next(h: &mut Harness<'_, App>, at: usize) {
    assert_eq!(step(h), at);
    card_button(h, "Next");
    assert_eq!(step(h), at + 1);
}

/// Answers the question at step `at` with `wrong`, which says `why` and stays, then
/// `right`, which says it's right and why, and waits for Next.
pub(super) fn answer(h: &mut Harness<'_, App>, at: usize, wrong: &str, why: &str, right: &str) {
    assert_eq!(step(h), at);
    card_button(h, wrong);
    h.get_by_label(why);
    assert_eq!(step(h), at, "a wrong answer stays");
    assert_eq!(h.state().tours.step_done(), None);
    card_button(h, right);
    let said = h.state().tours.step_done().expect("a right answer says so");
    assert!(said.starts_with("Right. "), "{said}");
    h.get_by_label(said);
    done(h, at);
}

/// The step at `at` is done: the card says so beside a tick, and it waits for Next, which
/// moves on.
pub(super) fn done(h: &mut Harness<'_, App>, at: usize) {
    assert_eq!(step(h), at, "it waits for Next");
    let said = h.state().tours.step_done().expect("the step is done");
    h.get_by_label(said);
    card_button(h, "Next");
    assert_eq!(step(h), at + 1);
}

/// The card says `try_this`, and the step under way is `at`.
pub(super) fn says(h: &Harness<'_, App>, at: usize, try_this: &str) {
    if h.query_by_label(try_this).is_none() {
        let notes: Vec<_> = (h.state().project.tracks().iter())
            .map(|t| {
                t.notes()
                    .iter()
                    .map(|n| (n.start, n.key))
                    .collect::<Vec<_>>()
            })
            .collect();
        panic!(
            "no {try_this:?} at step {:?}, notes {notes:?}",
            lesson_at(h)
        );
    }
    assert_eq!(step(h), at, "not done yet");
}

/// The card leaves the control the step spotlights in sight.
pub(super) fn clear_of_the_spotlight(h: &Harness<'_, App>) {
    let (card, hole) = Tours::shown(&h.ctx);
    let (card, hole) = (card.expect("a card"), hole.expect("a spotlit control"));
    assert!(
        !card.intersects(hole),
        "the card at {card:?} covers the control at {hole:?}"
    );
}

/// Plays the song, which does step `at`.
pub(super) fn play(h: &mut Harness<'_, App>, at: usize) {
    assert_eq!(step(h), at);
    clear_of_the_spotlight(h);
    h.key_press(Key::Space);
    h.run();
    done(h, at);
}

/// Finishes the lesson at its recap, step `at`, all its steps passed.
pub(super) fn finish(h: &mut Harness<'_, App>, at: usize) {
    assert_eq!(step(h), at);
    h.get_by_label("What you learnt");
    // The recap's link opens the lesson's Learn page, once it has one.
    let lesson = lesson_at(h).unwrap().0;
    let link = "Read more on the Learn page";
    match h.state().tours.lessons[lesson].page.clone() {
        Some(page) => {
            h.get_by_role_and_label(Role::Link, link).click();
            h.step();
            let opened = (h.output().platform_output.commands.iter())
                .any(|c| matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == page));
            assert!(opened, "the recap opens {page}");
            h.run();
        }
        None => assert!(h.query_by_label(link).is_none(), "no page to link to yet"),
    }
    card_button(h, "Finish");
    assert_eq!(lesson_at(h), None);
    assert_eq!(h.state().tours.lesson_done(lesson), at + 1);
}

/// Where `tick` and `key` fall in the Piano roll, 14 points a row from its top key: in the
/// middle of the row, or of the part of it in sight.
pub(super) fn roll_at(h: &Harness<'_, App>, tick: u32, key: u8) -> Pos2 {
    let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
    let view = &h.state().roll;
    let y = roll.top() + (view.top - f32::from(key) - 0.5) * 14.0;
    pos2(
        roll.left() + (f64::from(tick) - view.left) as f32 * view.zoom,
        y.clamp(roll.top() + 3.5, roll.bottom() - 3.5),
    )
}

/// The Piano roll shows both of the song's bars from bar 1, to the end of bar 2.
fn two_bars_in_sight(h: &Harness<'_, App>) {
    let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
    let end = roll_at(h, 2 * BAR, C4).x;
    assert!(
        h.state().roll.left == 0.0 && end <= roll.right(),
        "bar 2 ends at {end}, past the grid's {}",
        roll.right()
    );
}

/// The Piano roll shows C4 to C5, half a row of each at least.
fn c4_to_c5_in_sight(h: &Harness<'_, App>) {
    let rows = h
        .get_by_role_and_label(Role::Canvas, "Piano roll")
        .rect()
        .height()
        / 14.0;
    let top = h.state().roll.top;
    assert!(
        top >= 72.5 && top - rows <= 60.5,
        "{rows} rows down from {top}"
    );
}

/// Clicks a 16th in from `tick` on `key`'s row: a new note there, with Draw.
pub(super) fn write(h: &mut Harness<'_, App>, tick: u32, key: u8) {
    click_at(h, roll_at(h, tick + 60, key));
}

/// Clicks step `step` of bar 1 in the Drum grid's row `drum`, with `modifiers`.
fn hit(h: &mut Harness<'_, App>, drum: &str, step: u32, modifiers: Modifiers) {
    h.get_by_label(&format!("{drum}, bar 1, step {step}"))
        .click_modifiers(modifiers);
    h.run();
}

pub(super) fn keys_of(h: &Harness<'_, App>, track: usize) -> Vec<u8> {
    track_notes(h, track).iter().map(|n| n.key).collect()
}

const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const FS4: u8 = 66;
const G4: u8 = 67;
const A4: u8 = 69;
const B4: u8 = 71;
const C5: u8 = 72;

#[test]
fn beat_and_tempo_plays_the_beat_then_faster_and_slower() {
    let (mut h, mut engine) = lesson(Assist::Standard, "Beat and tempo");
    assert_eq!(h.state().project.tempo().at(0).bpm, 100.0);
    assert!(h.state().project.loop_range().is_some(), "it goes round");
    h.get_by_role_and_label(Role::Button, "Listen: a steady beat");
    next(&mut h, 0);
    // 2: played, and playing on.
    says(&h, 1, "Press Space to play the song.");
    play(&mut h, 1);
    render(&mut engine, 4_800);
    next(&mut h, 2);
    answer(
        &mut h,
        3,
        "The second",
        "Listen again and tap along: the second one's beats come further apart, so it's \
         the slower one.",
        "The first",
    );
    // 5: slower isn't faster; faster is heard at once, the song still playing.
    clear_of_the_spotlight(&h);
    type_into(Role::SpinButton, "Tempo", "90")(&mut h);
    says(
        &h,
        4,
        "It's at 90 BPM. Drag the Tempo field up, or type a bigger number, such as 140.",
    );
    type_into(Role::SpinButton, "Tempo", "140")(&mut h);
    done(&mut h, 4);
    // 6: slower than it began, and with the song stopped, played to be heard.
    h.key_press(Key::Space);
    h.run();
    render(&mut engine, 4_800);
    h.run();
    clear_of_the_spotlight(&h);
    type_into(Role::SpinButton, "Tempo", "120")(&mut h);
    says(
        &h,
        5,
        "It's at 120 BPM. Go below 100: drag the Tempo field down, or type 70.",
    );
    type_into(Role::SpinButton, "Tempo", "70")(&mut h);
    says(&h, 5, "70 BPM: slower. Press Space to hear it.");
    h.key_press(Key::Space);
    h.run();
    done(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn bars_and_counting_hears_threes_and_switches_the_waltz_to_three_four() {
    let (mut h, _engine) = lesson(Assist::Standard, "Bars and counting");
    next(&mut h, 0);
    next(&mut h, 1);
    answer(
        &mut h,
        2,
        "Four",
        "Count again from a low drum: ONE two three, and the next ONE comes. That's three \
         beats a bar.",
        "Three",
    );
    assert!(shows(&h, Tab::Arrange));
    // In 4/4 the waltz's twelve beats fill three bars, with no silent beats after them.
    assert_eq!(h.state().project.length(), 3 * BAR);
    play(&mut h, 3);
    // 5: 3/4, not another signature.
    clear_of_the_spotlight(&h);
    says(&h, 4, "Click 4/4 at the top of the window, then pick 3/4.");
    choose(&mut h, "Time signature", "6/8");
    says(&h, 4, "That's 6/8: 6 beats a bar. Pick 3/4.");
    choose(&mut h, "Time signature", "3/4");
    // The waltz's low notes now start its bars, and its four bars of 3/4 hold every note.
    let meter = h.state().project.meter().clone();
    for note in track_notes(&h, 0).iter().filter(|n| n.key <= 48) {
        assert!(meter.is_bar_line(note.start), "{note:?}");
    }
    let length = h.state().project.length();
    assert_eq!(length, 4 * 3 * PPQ);
    assert!(track_notes(&h, 0).iter().all(|n| n.end() <= length));
    done(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn a_first_drum_beat_puts_the_kick_and_snare_on_their_beats() {
    // Whatever the snap was, a lesson's Drum grid steps in 16ths, as its words count them.
    let (mut h, _engine) = lesson_after(Assist::Standard, "A first drum beat", |app| {
        app.transport.snap = Snap::Eighth;
    });
    assert_eq!(h.state().transport.snap, Snap::Sixteenth);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "That's the snare's sharp crack. The kick is the low boom: listen to the second.",
        "The second",
    );
    // 3: kicks on 1 and 3 alone; one on beat 2 has to go.
    assert!(shows(&h, Tab::DrumGrid));
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Add a kick on beat 1: click the first step of beat 1 in the Kick row.",
    );
    for step in [1, 5, 9] {
        hit(&mut h, "Kick", step, Modifiers::NONE);
    }
    says(
        &h,
        2,
        "There's a kick on beat 2 that this beat doesn't need. Click it to take it away.",
    );
    hit(&mut h, "Kick", 5, Modifiers::NONE);
    // 4: snares on 2 and 4.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    hit(&mut h, "Snare", 5, Modifiers::NONE);
    says(
        &h,
        3,
        "Add a snare on beat 4: click the first step of beat 4 in the Snare row.",
    );
    hit(&mut h, "Snare", 13, Modifiers::NONE);
    // An extra kick, undone, leaves a Redo that would bring it back.
    hit(&mut h, "Kick", 5, Modifiers::NONE);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    done(&mut h, 3);
    // 5: the beat changed since, by Undo or Redo, Play doesn't end the lesson until it's
    // back.
    let changed = "Your work changed since the last step. Press Ctrl+Z or Ctrl+Shift+Z to \
                   bring it back.";
    let redo = |h: &mut Harness<'_, App>| {
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        h.run();
    };
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    h.key_press(Key::Space);
    h.run();
    says(&h, 4, changed);
    h.key_press(Key::Space);
    h.run();
    redo(&mut h);
    // Redo once more: the extra kick comes back, and Undo takes it away.
    redo(&mut h);
    says(&h, 4, changed);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    play(&mut h, 4);
    assert_eq!(keys_of(&h, 0), [36, 38, 36, 38], "boom, tak, boom, tak");
    finish(&mut h, 5);
}

#[test]
fn hi_hats_and_groove_adds_eight_hats_and_accents_some() {
    let (mut h, _engine) = lesson(Assist::Standard, "Hi-hats and groove");
    next(&mut h, 0);
    // 2: a hat on every eighth.
    clear_of_the_spotlight(&h);
    for step in (1..15).step_by(2) {
        hit(&mut h, "Closed hi-hat", step, Modifiers::NONE);
    }
    says(
        &h,
        1,
        "Add a hi-hat halfway through beat 4: click the third step of beat 4 in the Closed \
         hi-hat row.",
    );
    hit(&mut h, "Closed hi-hat", 15, Modifiers::NONE);
    done(&mut h, 1);
    next(&mut h, 2);
    answer(
        &mut h,
        3,
        "The second",
        "Listen again: in the second every hi-hat is as loud as the next. The first leans \
         on the start of each bar.",
        "The first",
    );
    // 5: some accented, not all.
    clear_of_the_spotlight(&h);
    says(
        &h,
        4,
        "Hold Shift and click a hi-hat: the dot shows it's accented.",
    );
    hit(&mut h, "Closed hi-hat", 1, Modifiers::SHIFT);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn long_and_short_draws_three_lengths_then_opens_a_rest() {
    let (mut h, _engine) = lesson(Assist::Standard, "Long and short");
    next(&mut h, 0);
    // 2: a 16th, then a note two beats long, then one a beat long, each joining the last.
    clear_of_the_spotlight(&h);
    write(&mut h, 0, C4);
    says(
        &h,
        1,
        "Your notes are all a quarter of a beat long. Draw one longer or shorter.",
    );
    let draw = |h: &mut Harness<'_, App>, start: u32, len: u32, key: u8| {
        let (from, to) = (
            roll_at(h, start + 10, key),
            roll_at(h, start + len - 10, key),
        );
        drag(h, from, to);
    };
    draw(&mut h, PPQ / 4, 2 * PPQ, D4);
    says(
        &h,
        1,
        "Your notes are a quarter of a beat and 2 beats long. Draw one of a third length.",
    );
    draw(&mut h, PPQ / 4 + 2 * PPQ, PPQ, E4);
    let lens: Vec<u32> = track_notes(&h, 0).iter().map(|n| n.len).collect();
    assert_eq!(lens, [PPQ / 4, 2 * PPQ, PPQ]);
    done(&mut h, 1);
    next(&mut h, 2);
    answer(
        &mut h,
        3,
        "The second",
        "Listen again: in the second every note runs into the next. The first stops for a \
         beat before its last note.",
        "The first",
    );
    // 5: the first note dragged a beat on leaves silence before the notes, not between
    // them; the last note dragged a beat on opens a gap.
    clear_of_the_spotlight(&h);
    let unmet = "Your notes run into each other with no gap between them. Drag a later note \
                 to the right, so a gap opens before it.";
    says(&h, 4, unmet);
    let (from, to) = (roll_at(&h, 120, C4), roll_at(&h, 120 + PPQ, C4));
    drag(&mut h, from, to);
    assert_eq!(track_notes(&h, 0)[0].start, PPQ / 4, "D4 comes first");
    says(&h, 4, unmet);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    let start = PPQ / 4 + 2 * PPQ;
    let (from, to) = (
        roll_at(&h, start + 300, E4),
        roll_at(&h, start + 300 + PPQ, E4),
    );
    drag(&mut h, from, to);
    assert_eq!(track_notes(&h, 0)[2].start, start + PPQ);
    done(&mut h, 4);
    play(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn high_and_low_hears_up_and_down_then_plays_and_writes_an_octave() {
    let (mut h, _engine) = lesson(Assist::Standard, "High and low");
    assert_eq!(keys_of(&h, 0), [C4]);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "Higher",
        "Listen again: the second note drops below the first, like a step down a stair.",
        "Lower",
    );
    answer(
        &mut h,
        2,
        "Lower",
        "Listen again: the second note climbs above the first.",
        "Higher",
    );
    next(&mut h, 3);
    // 5: C4 and B4 are no octave; C4 and C5 are.
    clear_of_the_spotlight(&h);
    says(&h, 4, "Press A, then K, on your computer keyboard.");
    h.key_press(Key::A);
    h.run();
    says(&h, 4, "That's C4. Now play C5, twelve keys up.");
    h.key_press(Key::J);
    h.run();
    says(
        &h,
        4,
        "C4 and B4 are 11 semitones apart. An octave is 12: try A, then K.",
    );
    for key in [Key::A, Key::K] {
        h.key_press(key);
        h.run();
    }
    // 6: B4 written is a row short of C5.
    done(&mut h, 4);
    clear_of_the_spotlight(&h);
    write(&mut h, BAR / 2, B4);
    says(
        &h,
        5,
        "B4 is 11 semitones above C4. Move it one row up, to C5.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    write(&mut h, BAR / 2, C5);
    done(&mut h, 5);
    finish(&mut h, 6);
}

#[test]
fn steps_and_the_major_scale_plays_then_writes_c_major() {
    let (mut h, _engine) = lesson(Assist::Standard, "Steps and the major scale");
    c4_to_c5_in_sight(&h);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "A whole step",
        "Listen again: the two notes are as close as notes get. E to F has no black key \
         between them, so it's a half step.",
        "A half step",
    );
    next(&mut h, 2);
    // 4: C D E, then F# breaks the run; from C again, all eight.
    clear_of_the_spotlight(&h);
    for key in [Key::A, Key::S, Key::D] {
        h.key_press(key);
        h.run();
    }
    says(&h, 3, "So far: C D E. Next comes F.");
    h.key_press(Key::T);
    h.run();
    says(
        &h,
        3,
        "F# isn't next: C major goes on to F. Start again from C: press A.",
    );
    for key in [
        Key::A,
        Key::S,
        Key::D,
        Key::F,
        Key::G,
        Key::H,
        Key::J,
        Key::K,
    ] {
        h.key_press(key);
        h.run();
    }
    // 5: written, a note at a time; F#4 in F4's place is a row too high.
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    for (i, key) in [C4, D4, E4, FS4].into_iter().enumerate() {
        write(&mut h, i as u32 * PPQ / 2, key);
    }
    says(
        &h,
        4,
        "Your note 4 is F#4, but after E4 C major goes to F4: move it one row down.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    for (i, key) in [F4, G4, A4, B4].into_iter().enumerate() {
        write(&mut h, (i as u32 + 3) * PPQ / 2, key);
    }
    says(&h, 4, "7 of 8 notes so far. Next comes C5.");
    write(&mut h, 7 * PPQ / 2, C5);
    done(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn a_melody_from_the_scale_ends_home_at_the_beginner_level() {
    // A beginner's Piano roll is shorter, under the chord helper, and snaps to the scale.
    let (mut h, _engine) = lesson(Assist::Beginner, "A melody from the scale");
    assert_eq!(
        h.state().project.scale_at(0).map(|s| s.root),
        Some(0),
        "C major"
    );
    assert!(h.state().roll.snap_to_scale && h.state().roll.chord_helper);
    c4_to_c5_in_sight(&h);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The first",
        "Listen to the last notes: the first stops on B, and seems to wait for more. The \
         second comes home to C.",
        "The second",
    );
    // 3: seven notes, then an eighth drawn on F#'s row lands on F; a C ends it.
    clear_of_the_spotlight(&h);
    for (i, key) in [E4, G4, F4, D4, E4, D4, B4].into_iter().enumerate() {
        write(&mut h, i as u32 * PPQ / 2, key);
    }
    says(&h, 2, "7 of 8 notes so far.");
    write(&mut h, 7 * PPQ / 2, FS4);
    assert_eq!(keys_of(&h, 0)[7], F4, "snapped to C major");
    says(
        &h,
        2,
        "Your tune ends on F4. End it on a C to bring it home.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    write(&mut h, 7 * PPQ / 2, C5);
    done(&mut h, 2);
    play(&mut h, 3);
    finish(&mut h, 4);
}

#[test]
fn a_melody_from_the_scale_says_which_note_is_outside_c_major() {
    // At Standard nothing snaps: a note off the scale is named, and moved.
    let (mut h, _engine) = lesson(Assist::Standard, "A melody from the scale");
    next(&mut h, 0);
    card_button(&mut h, "The second");
    card_button(&mut h, "Next");
    write(&mut h, 0, FS4);
    says(
        &h,
        2,
        "F#4 isn't in C major. Move it a row down, to F4, or up, to G4.",
    );
    // The card leaves the step's controls in sight: the tools and Snap to scale.
    let (card, _) = Tours::shown(&h.ctx);
    let card = card.expect("a card");
    for control in ["Draw", "Select", "Erase", "Snap to scale"] {
        let rect = h.get_by_role_and_label(Role::Button, control).rect();
        assert!(
            !card.intersects(rect),
            "the card at {card:?} covers {control} at {rect:?}"
        );
    }
    // Snap to scale, off at Standard, can be switched on, as the step says.
    assert!(!h.state().roll.snap_to_scale);
    let snap = h
        .get_by_role_and_label(Role::Button, "Snap to scale")
        .rect();
    click_at(&mut h, snap.center());
    assert!(h.state().roll.snap_to_scale);
    says(
        &h,
        2,
        "F#4 isn't in C major. Move it a row down, to F4, or up, to G4.",
    );
}

#[test]
fn a_melody_from_the_scale_wants_its_notes_one_after_another() {
    let (mut h, _engine) = lesson(Assist::Standard, "A melody from the scale");
    next(&mut h, 0);
    card_button(&mut h, "The second");
    card_button(&mut h, "Next");
    // Nine notes in C major, ending on C, but the last written is under the first.
    for (i, key) in [E4, G4, F4, D4, E4, D4, B4, C5].into_iter().enumerate() {
        write(&mut h, i as u32 * PPQ / 2, key);
    }
    write(&mut h, 0, C4);
    says(
        &h,
        2,
        "Two of your notes start together. Write the melody one note after another, each a \
         little later.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    done(&mut h, 2);
}

#[test]
fn repeat_and_change_copies_bar_1_then_changes_one_note() {
    let (mut h, _engine) = lesson(Assist::Standard, "Repeat and change");
    two_bars_in_sight(&h);
    next(&mut h, 0);
    answer(
        &mut h,
        1,
        "The same",
        "Listen to the third note of each bar: the second time it's higher.",
        "Changed",
    );
    // 3: copied by Select all and Duplicate.
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Bar 2 is empty. Press Ctrl+A to select bar 1's notes, then Ctrl+D to copy them \
         into bar 2.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run();
    // 4: the four copies dragged together change too much; one alone is right.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    says(
        &h,
        3,
        "Bar 2 is still the same as bar 1. Click one of its notes, then drag it up or down a \
         row or two.",
    );
    let second = BAR + PPQ + 300;
    let (from, to) = (roll_at(&h, second, E4), roll_at(&h, second, F4));
    drag(&mut h, from, to);
    says(
        &h,
        3,
        "4 notes differ from bar 1 now. Change just one or two, so the idea still shows: \
         Ctrl+Z undoes a step.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    click_at(&mut h, from);
    drag(&mut h, from, to);
    assert_eq!(keys_of(&h, 0), [C4, E4, G4, E4, C4, F4, G4, E4]);
    done(&mut h, 3);
    play(&mut h, 4);
    finish(&mut h, 5);
}

#[test]
fn your_first_loop_writes_three_tracks_on_their_roots_and_loops_them() {
    // At Standard, nothing snaps to the scale: a note outside C major is named.
    let (mut h, _engine) = lesson(Assist::Standard, "Your first loop");
    two_bars_in_sight(&h);
    let names: Vec<_> = (h.state().project.tracks().iter())
        .map(|t| (t.name.clone(), t.instrument.name.clone()))
        .collect();
    assert_eq!(
        names,
        [
            ("Drums".to_owned(), "Drums".to_owned()),
            ("Piano".to_owned(), "Grand piano".to_owned()),
            ("Bass".to_owned(), "Electric bass".to_owned()),
        ]
    );
    next(&mut h, 0);
    // 2: drums: the kick on 1 and 3 and the snare on 2 and 4, a hi-hat besides.
    assert!(shows(&h, Tab::DrumGrid));
    clear_of_the_spotlight(&h);
    says(
        &h,
        1,
        "Add a kick on beat 1: click the first step of beat 1 in the Kick row.",
    );
    hit(&mut h, "Kick", 1, Modifiers::NONE);
    hit(&mut h, "Closed hi-hat", 3, Modifiers::NONE);
    says(
        &h,
        1,
        "Add a kick on beat 3: click the first step of beat 3 in the Kick row.",
    );
    hit(&mut h, "Kick", 9, Modifiers::NONE);
    says(
        &h,
        1,
        "Add a snare on beat 2: click the first step of beat 2 in the Snare row.",
    );
    hit(&mut h, "Snare", 5, Modifiers::NONE);
    hit(&mut h, "Snare", 13, Modifiers::NONE);
    // 3: the Piano track selected in Arrange.
    done(&mut h, 1);
    clear_of_the_spotlight(&h);
    says(
        &h,
        2,
        "Select the Piano track: click its lane in Arrange, the second row.",
    );
    let lane = in_lane(&h, 1, BAR / 2);
    click_at(&mut h, lane);
    // 4: a tune of four notes, all in C major.
    done(&mut h, 2);
    clear_of_the_spotlight(&h);
    for (i, key) in [E4, G4, E4].into_iter().enumerate() {
        write(&mut h, i as u32 * PPQ / 2, key);
    }
    says(&h, 3, "3 of 4 notes so far.");
    write(&mut h, 3 * PPQ / 2, FS4);
    says(
        &h,
        3,
        "F#4 isn't in C major. Move it a row down, to F4, or up, to G4.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    write(&mut h, 3 * PPQ / 2, C4);
    // 5: the Bass track.
    done(&mut h, 3);
    clear_of_the_spotlight(&h);
    let lane = in_lane(&h, 2, BAR / 2);
    click_at(&mut h, lane);
    // 6: C on bar 1, a bar long; G on bar 2 is two rows above its root, F, and an F a beat
    // long is too short.
    done(&mut h, 4);
    clear_of_the_spotlight(&h);
    let draw = |h: &mut Harness<'_, App>, start: u32, len: u32, key: u8| {
        let (from, to) = (
            roll_at(h, start + 10, key),
            roll_at(h, start + len - 10, key),
        );
        drag(h, from, to);
    };
    draw(&mut h, 0, BAR, C4);
    says(
        &h,
        5,
        "Bar 2 needs a bass note on F, at the very start of the bar.",
    );
    write(&mut h, BAR, G4);
    says(
        &h,
        5,
        "Bar 2's bass note is G4, but its root is F: move it two rows down.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    draw(&mut h, BAR, PPQ, F4);
    says(
        &h,
        5,
        "Bar 2's bass note lasts one beat. Drag its right edge to the next bar line, so it \
         lasts the whole bar.",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    draw(&mut h, BAR, BAR, F4);
    assert_eq!(
        track_notes(&h, 2).iter().map(|n| n.len).collect::<Vec<_>>(),
        [BAR; 2]
    );
    // 7: looped over its two bars.
    done(&mut h, 5);
    clear_of_the_spotlight(&h);
    says(&h, 6, "Press Ctrl+L or click Loop beside Play.");
    h.key_press_modifiers(Modifiers::COMMAND, Key::L);
    h.run();
    assert_eq!(h.state().project.loop_range(), Some((0, 2 * BAR)));
    done(&mut h, 6);
    play(&mut h, 7);
    finish(&mut h, 8);
}

#[test]
fn new_and_open_are_refused_during_a_lesson_and_exit_ends_it_hushing_its_example() {
    let (mut h, mut engine) = lesson(Assist::Standard, "Beat and tempo");
    h.get_by_role_and_label(Role::Button, "Listen: a steady beat")
        .click();
    h.run();
    render(&mut engine, 4_800);
    assert!(previewing(&h), "the example plays");
    let song = h.state().project.clone();
    // New and Open: refused, saying why, and the lesson and its example go on.
    for key in [Key::N, Key::O] {
        h.key_press_modifiers(Modifiers::COMMAND, key);
        h.run();
    }
    assert_eq!(step(&h), 0);
    assert!(h.state().project == song, "the song stays");
    h.get_by_label(tours::REFUSED_LESSON);
    assert!(previewing(&h), "the example plays on");
    // Exit, always there: the card goes, and the example with it.
    card_button(&mut h, "Exit");
    assert_eq!(lesson_at(&h), None);
    assert!(h.query_by_label("The beat").is_none(), "no card");
    // Released, a kick plays on to its end, under 3 s; the example itself runs 4.8 s.
    render(&mut engine, 192_000);
    assert!(!previewing(&h), "its example is hushed");
    // With no lesson, New works again.
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.run();
    assert!(h.state().project != song, "a new song");
}
