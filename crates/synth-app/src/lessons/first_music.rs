//! Tier 1, First music (beta design §6.8): ten lessons that take a complete beginner from
//! the beat to a first loop of drums, a bass line and a tune. Each starts on a small song
//! of its own, built here as the start screen's templates are, and its Listen examples
//! are songs of one track: drums on the recorded kit, tunes on the Grand piano.

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use synth_core::instrument::Instrument;
use synth_core::song::{BAR, Note, PPQ, Project, Scale, ScaleKind};
use synth_core::theory;

use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::start::{self, Part};
use crate::tours::{Seen, Spot, Target, keys};
use crate::widgets::canvas::note_name;
use crate::widgets::drum_grid::{self, ACCENT, NORMAL};

const CHAPTER: &str = "First music";

pub(super) static PIANO: LazyLock<Arc<Instrument>> =
    LazyLock::new(|| Arc::new(start::PIANO.instrument()));
pub(super) static KIT: LazyLock<Arc<Instrument>> =
    LazyLock::new(|| Arc::new(start::DRUMS.instrument()));
pub(super) static BASS: LazyLock<Arc<Instrument>> =
    LazyLock::new(|| Arc::new(start::BASS.instrument()));

/// The recorded kit's kick, snare and closed hi-hat.
pub(super) const KICK: u8 = 36;
pub(super) const SNARE: u8 = 38;
pub(super) const HAT: u8 = 42;
/// A 16th note: the drum grid's step, and what tunes' lengths count in.
pub(super) const STEP: u32 = PPQ / 4;
pub(super) const E: u32 = 2;
pub(super) const Q: u32 = 4;
pub(super) const H: u32 = 8;
pub(super) const W: u32 = 16;
/// A tune's rest.
pub(super) const REST: u8 = 0;
const F2: u8 = 41;
const C3: u8 = 48;
const G2: u8 = 43;
const C2: u8 = 36;
const B3: u8 = 59;
const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const G4: u8 = 67;
const A4: u8 = 69;
const B4: u8 = 71;
const C5: u8 = 72;
/// The tempo the songs and examples play at, unless a lesson is about tempo.
pub(super) const BPM: f64 = 100.0;
pub(super) const C_MAJOR: Scale = Scale {
    root: 0,
    kind: ScaleKind::Major,
};
/// C major's eight notes up from C, in semitones.
const UP_C_MAJOR: [u8; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
/// Lesson 10's roots, bar by bar: C, then F.
const ROOTS: [u8; 2] = [0, 5];

pub(super) type Said = Result<(), Cow<'static, str>>;

/// The tier's lessons, in order.
pub fn lessons() -> Vec<Lesson> {
    vec![
        beat_and_tempo(),
        bars_and_counting(),
        a_first_drum_beat(),
        hi_hats_and_groove(),
        long_and_short(),
        high_and_low(),
        steps_and_the_major_scale(),
        a_melody_from_the_scale(),
        repeat_and_change(),
        your_first_loop(),
    ]
}

// ---------------------------------------------------------------------------------------
// Songs

/// A song `bars` long at `bpm`, a track for each part with its notes.
pub(super) fn song(bpm: f64, bars: u32, parts: &[(&Part, &Arc<Instrument>, Vec<Note>)]) -> Project {
    let mut song = Project::default();
    for (i, (part, inst, notes)) in parts.iter().enumerate() {
        let mut track = part.track(Arc::clone(inst));
        for &note in notes {
            track.add_note(note).expect("the lessons' notes are valid");
        }
        if i == 0 {
            *song.track_mut(0).expect("a song has a track") = track;
        } else {
            song.add_track(track).expect("room for the lesson's tracks");
        }
    }
    assert!(song.set_tempo(0, bpm) && song.set_length(bars * BAR));
    song
}

/// A song of drums on the recorded kit.
pub(super) fn drums(bpm: f64, bars: u32, notes: Vec<Note>) -> Project {
    song(bpm, bars, &[(&start::DRUMS, &KIT, notes)])
}

/// A song of the Grand piano at [`BPM`].
pub(super) fn piano(bars: u32, notes: Vec<Note>) -> Project {
    song(BPM, bars, &[(&start::PIANO, &PIANO, notes)])
}

/// `song`, looping over its whole length.
pub(super) fn looped(mut song: Project) -> Project {
    assert!(song.set_loop_range(Some((0, song.length()))));
    song
}

/// Hits from rows of steps, a character a 16th: `x` a hit, `X` an accented one, anything
/// else none. Each hit is a step long, as the drum grid writes them.
pub(super) fn beat(rows: &[(u8, &str)]) -> Vec<Note> {
    let mut notes = Vec::new();
    for &(key, steps) in rows {
        for (i, c) in steps.chars().enumerate() {
            let vel = match c {
                'x' => NORMAL,
                'X' => ACCENT,
                _ => continue,
            };
            let start = i as u32 * STEP;
            notes.push(Note {
                start,
                len: STEP,
                key,
                vel,
            });
        }
    }
    notes
}

/// Kick, snare on 2 and 4, and eighth-note hi-hats, for `bars` bars.
pub(super) fn groove(bars: usize) -> Vec<Note> {
    beat(&[
        (KICK, &"x.......x.......".repeat(bars)),
        (SNARE, &"....x.......x...".repeat(bars)),
        (HAT, &"x.x.x.x.x.x.x.x.".repeat(bars)),
    ])
}

/// `bars` bars of `beats` beats: a kick on each bar's first beat and `other` on the rest.
fn counted(beats: usize, bars: usize, other: u8) -> Vec<Note> {
    let bar = |first: &str, rest: &str| (first.to_owned() + &rest.repeat(beats - 1)).repeat(bars);
    beat(&[(KICK, &bar("x...", "....")), (other, &bar("....", "x..."))])
}

/// Notes one after another from the start: each a key and a length in 16ths, [`REST`] a
/// gap.
pub(super) fn tune(notes: &[(u8, u32)]) -> Vec<Note> {
    let mut at = 0;
    let mut out = Vec::new();
    for &(key, steps) in notes {
        if key != REST {
            out.push(Note::new(at, steps * STEP, key));
        }
        at += steps * STEP;
    }
    out
}

// ---------------------------------------------------------------------------------------
// What the checks share

/// The song played during the step: Play pressed, or still playing.
pub(super) fn played(now: &Seen, base: &Seen) -> bool {
    now.playing || now.plays > base.plays
}

/// Done once the song plays.
pub(super) fn play(now: &Seen, base: &Seen) -> Said {
    if played(now, base) {
        return Ok(());
    }
    Err(format!("Press {} to play the song.", keys(Action::PlayStop)).into())
}

/// A lesson's goal, rechecked in its last Play step. Only Play, Loop, Undo and Redo work
/// there, so a goal that no longer holds was changed by Undo or Redo, and the other brings
/// it back: the goal's own line would point at a control the step refuses.
pub(super) fn redone(goal: Said) -> Said {
    goal.map_err(|_| {
        let (undo, redo) = (keys(Action::Undo), keys(Action::Redo));
        format!("Your work changed since the last step. Press {undo} or {redo} to bring it back.")
            .into()
    })
}

/// A do step that ends once `check` passes, saying `text`: [`play`], or for a lesson's
/// last step, its goal still holding, then [`play`], as in
/// `|now, base| redone(goal(now)).and(play(now, base))`, so work undone since is caught.
pub(super) fn play_step(
    heading: &'static str,
    text: String,
    check: fn(&Seen, &Seen) -> Said,
) -> Step {
    Step {
        heading,
        text,
        kind: Kind::Do {
            target: Some(Target::Action(Action::PlayStop)),
            tab: None,
            check,
            done: None,
            open: &[],
        },
    }
}

/// The selected track's notes.
pub(super) fn shown<'a>(seen: &'a Seen) -> &'a [Note] {
    let tracks = seen.project.tracks();
    tracks.get(seen.selected).unwrap_or(&tracks[0]).notes()
}

/// Track `i`'s notes, or none.
pub(super) fn notes_of<'a>(seen: &'a Seen, i: usize) -> &'a [Note] {
    seen.project.tracks().get(i).map_or(&[], |t| t.notes())
}

/// The tempo at the song's start.
fn bpm(seen: &Seen) -> f64 {
    seen.project.tempo().at(0).bpm
}

/// `rows` rows up or down, in words.
pub(super) fn rows(rows: i16) -> String {
    const WORDS: [&str; 12] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    let n = rows.unsigned_abs();
    let count =
        (WORDS.get(usize::from(n).wrapping_sub(1))).map_or(n.to_string(), |&w| w.to_owned());
    let unit = if n == 1 { "row" } else { "rows" };
    let way = if rows > 0 { "up" } else { "down" };
    format!("{count} {unit} {way}")
}

/// A pitch class's name in C major: "C", "F#".
fn pitch(key: u8) -> &'static str {
    theory::spell(theory::pitch_class(key), Some(C_MAJOR))
}

/// Where in bar 1 a hit at `tick` falls, in words.
fn place(tick: u32) -> String {
    let beat = tick / PPQ + 1;
    match tick % PPQ {
        0 => format!("on beat {beat}"),
        t if t == PPQ / 2 => format!("halfway through beat {beat}"),
        _ => format!("inside beat {beat}"),
    }
}

/// The step of the drum grid a hit at `tick` goes on, in words.
fn grid_step(tick: u32) -> String {
    let nth = ["first", "second", "third", "fourth"][(tick % PPQ / STEP) as usize];
    format!("the {nth} step of beat {}", tick / PPQ + 1)
}

/// Whether the hits of `notes` on `key` in bar 1 are on `want` and nowhere else; or what
/// to try, naming the drum `drum` and its row `row`.
fn hits_on(notes: &[Note], key: u8, (drum, row): (&str, &str), want: &[u32]) -> Said {
    let have: Vec<u32> = (notes.iter())
        .filter(|n| n.key == key && n.start < BAR)
        .map(|n| n.start)
        .collect();
    if let Some(&tick) = want.iter().find(|t| !have.contains(t)) {
        let (at, step) = (place(tick), grid_step(tick));
        return Err(format!("Add a {drum} {at}: click {step} in the {row} row.").into());
    }
    if let Some(&tick) = have.iter().find(|t| !want.contains(t)) {
        let at = place(tick);
        return Err(format!(
            "There's a {drum} {at} that this beat doesn't need. Click it to take it away."
        )
        .into());
    }
    Ok(())
}

fn kick_on_1_and_3(notes: &[Note]) -> Said {
    hits_on(notes, KICK, ("kick", "Kick"), &[0, 2 * PPQ])
}

fn snare_on_2_and_4(notes: &[Note]) -> Said {
    hits_on(notes, SNARE, ("snare", "Snare"), &[PPQ, 3 * PPQ])
}

fn eight_hats(notes: &[Note]) -> Said {
    let eighths: Vec<u32> = (0..8).map(|i| i * PPQ / 2).collect();
    hits_on(notes, HAT, ("hi-hat", "Closed hi-hat"), &eighths)
}

/// A note length in words.
fn length(ticks: u32) -> String {
    match ticks {
        t if t == PPQ / 4 => "a quarter of a beat".to_owned(),
        t if t == PPQ / 2 => "half a beat".to_owned(),
        t if t == PPQ => "one beat".to_owned(),
        t => {
            let beats = (f64::from(t) / f64::from(PPQ) * 100.0).round() / 100.0;
            format!("{beats} beats")
        }
    }
}

/// Notes of at least three lengths, or what to try.
fn three_lengths(seen: &Seen) -> Said {
    let mut lengths: Vec<u32> = shown(seen).iter().map(|n| n.len).collect();
    lengths.sort_unstable();
    lengths.dedup();
    match lengths[..] {
        [] => Err(
            "Drag from left to right in the Piano roll to draw a note as long as your \
                   drag."
                .into(),
        ),
        [one] => Err(format!(
            "Your notes are all {} long. Draw one longer or shorter.",
            length(one)
        )
        .into()),
        [a, b] => Err(format!(
            "Your notes are {} and {} long. Draw one of a third length.",
            length(a),
            length(b)
        )
        .into()),
        _ => Ok(()),
    }
}

/// Whether, after the first note, a note starts a step or more after every note before it
/// has ended: a rest.
fn has_rest(notes: &[Note]) -> bool {
    let mut reach: Option<u32> = None;
    for note in notes {
        if let Some(end) = reach
            && note.start >= end + STEP
        {
            return true;
        }
        reach = Some(reach.map_or(note.end(), |end| end.max(note.end())));
    }
    false
}

/// Whether `keys`, played in order, went up C major from a C to the C above, one after
/// another; or what to try.
fn played_c_major(keys: &[u8]) -> Said {
    // The C a run started on and how many of its notes came; and the last key that broke
    // one, with the note that was due.
    let mut run: Option<(u8, usize)> = None;
    let mut slip: Option<(u8, Option<u8>)> = None;
    for &key in keys {
        run = match run {
            Some((c, n)) if c.checked_add(UP_C_MAJOR[n]) == Some(key) => Some((c, n + 1)),
            _ if key % 12 == 0 => Some((key, 1)),
            Some((c, n)) => {
                slip = Some((key, c.checked_add(UP_C_MAJOR[n])));
                None
            }
            None => {
                slip = Some((key, None));
                None
            }
        };
        match run {
            Some((_, 8)) => return Ok(()),
            Some(_) => slip = None,
            None => {}
        }
    }
    let said = match (run, slip) {
        (Some((c, n)), _) => {
            let far: Vec<&str> = (UP_C_MAJOR[..n].iter()).map(|&s| pitch(c + s)).collect();
            let next = pitch(c + UP_C_MAJOR[n]);
            format!("So far: {}. Next comes {next}.", far.join(" "))
        }
        (None, Some((key, Some(due)))) => format!(
            "{} isn't next: C major goes on to {}. Start again from C: press A.",
            pitch(key),
            pitch(due)
        ),
        (None, Some((key, None))) => {
            format!("That's {}. C major starts on C: press A.", pitch(key))
        }
        (None, None) => "Press A, S, D, F, G, H, J and K, one after another.".to_owned(),
    };
    Err(said.into())
}

/// Whether every one of `notes` is in C major; or the first outside it, and where to move
/// it.
fn in_c_major(notes: &[Note]) -> Said {
    match notes.iter().find(|n| !C_MAJOR.contains(n.key)) {
        Some(note) => Err(format!(
            "{} isn't in C major. Move it a row down, to {}, or up, to {}.",
            note_name(note.key),
            note_name(note.key - 1),
            note_name(note.key + 1)
        )
        .into()),
        None => Ok(()),
    }
}

/// Whether `notes` are C major's eight notes, rising one after another from a C; or what
/// to try.
fn written_c_major(notes: &[Note]) -> Said {
    let Some(first) = notes.first() else {
        return Err(
            "Click in C4's row, at the left of the Piano roll, to write the first \
                    note."
                .into(),
        );
    };
    if notes.windows(2).any(|w| w[0].start == w[1].start) {
        return Err(
            "Two of your notes start together. Write the scale one note after \
                    another, each a little later."
                .into(),
        );
    }
    let c = first.key;
    if c % 12 != 0 {
        return Err(format!(
            "Your first note is {}. Start on a C: move it {}, to {}.",
            note_name(c),
            rows(i16::from(C4) - i16::from(c)),
            note_name(C4)
        )
        .into());
    }
    for (i, (note, step)) in notes.iter().zip(UP_C_MAJOR).enumerate().skip(1) {
        let due = c + step;
        if note.key != due {
            return Err(format!(
                "Your note {} is {}, but after {} C major goes to {}: move it {}.",
                i + 1,
                note_name(note.key),
                note_name(notes[i - 1].key),
                note_name(due),
                rows(i16::from(due) - i16::from(note.key))
            )
            .into());
        }
    }
    match notes.len() {
        8 => Ok(()),
        n if n < 8 => Err(format!(
            "{n} of 8 notes so far. Next comes {}.",
            note_name(c + UP_C_MAJOR[n])
        )
        .into()),
        n => Err(format!(
            "C major is all there, with {} more after it. Right-click the notes after the top \
             C to take them away.",
            n - 8
        )
        .into()),
    }
}

/// The notes starting in bar `bar`, counted from 0: each its start in the bar, its length
/// and its key.
fn bar_of(notes: &[Note], bar: u32) -> Vec<(u32, u32, u8)> {
    (notes.iter())
        .filter(|n| n.start / BAR == bar)
        .map(|n| (n.start % BAR, n.len, n.key))
        .collect()
}

/// How many notes differ between bars 1 and 2: of the notes either has that the other
/// lacks, the more.
fn changed(notes: &[Note]) -> usize {
    let mut second = bar_of(notes, 1);
    let mut only_first = 0;
    for note in bar_of(notes, 0) {
        match second.iter().position(|&n| n == note) {
            Some(i) => {
                second.remove(i);
            }
            None => only_first += 1,
        }
    }
    only_first.max(second.len())
}

/// What to do while bar 2 isn't a copy of bar 1.
fn copy_bar_1(notes: &[Note]) -> String {
    let (all, copy) = (keys(Action::SelectAll), keys(Action::Duplicate));
    if bar_of(notes, 1).is_empty() {
        return format!(
            "Bar 2 is empty. Press {all} to select bar 1's notes, then {copy} to copy them \
             into bar 2."
        );
    }
    format!(
        "Bar 2 isn't a copy of bar 1 yet. Press {} to undo, then try {all} and {copy} again.",
        keys(Action::Undo)
    )
}

/// Lesson 3's goal: the kick on beats 1 and 3, the snare on 2 and 4.
fn backbeat(now: &Seen) -> Said {
    snare_on_2_and_4(shown(now))?;
    kick_on_1_and_3(shown(now))
}

/// Lesson 4's goal: eight hi-hats, from one to seven of them accented.
fn accented_hats(now: &Seen) -> Said {
    eight_hats(shown(now))?;
    let accented = (shown(now).iter())
        .filter(|n| n.key == HAT && n.start < BAR && drum_grid::is_accent(n.vel))
        .count();
    match accented {
        0 => Err("Hold Shift and click a hi-hat: the dot shows it's accented.".into()),
        8 => Err(
            "All eight are accented now, so none stands out. Shift-click a few again to take \
             their accents off."
                .into(),
        ),
        _ => Ok(()),
    }
}

/// Lesson 5's goal: three lengths, and a rest between two notes.
fn lengths_and_a_rest(now: &Seen) -> Said {
    three_lengths(now)?;
    if has_rest(shown(now)) {
        return Ok(());
    }
    Err(
        "Your notes run into each other with no gap between them. Drag a later note to the \
         right, so a gap opens before it."
            .into(),
    )
}

/// Lesson 8's goal: eight notes or more one after another, in C major, ending on a C.
fn melody(now: &Seen) -> Said {
    let notes = shown(now);
    in_c_major(notes)?;
    if notes.windows(2).any(|w| w[0].start == w[1].start) {
        return Err(
            "Two of your notes start together. Write the melody one note after another, each \
             a little later."
                .into(),
        );
    }
    match notes.last() {
        None => Err("Click in the Piano roll to write your first note.".into()),
        Some(_) if notes.len() < 8 => Err(format!("{} of 8 notes so far.", notes.len()).into()),
        Some(last) if last.key % 12 != 0 => Err(format!(
            "Your tune ends on {}. End it on a C to bring it home.",
            note_name(last.key)
        )
        .into()),
        Some(_) => Ok(()),
    }
}

/// Lesson 9's goal: bar 2 is bar 1 with one or two notes changed.
fn changed_a_note(now: &Seen) -> Said {
    let notes = shown(now);
    if bar_of(notes, 1).is_empty() {
        return Err(copy_bar_1(notes).into());
    }
    match changed(notes) {
        1 | 2 => Ok(()),
        0 => Err(
            "Bar 2 is still the same as bar 1. Click one of its notes, then drag it up or down \
             a row or two."
                .into(),
        ),
        n => Err(format!(
            "{n} notes differ from bar 1 now. Change just one or two, so the idea still \
             shows: {} undoes a step.",
            keys(Action::Undo)
        )
        .into()),
    }
}

/// The Arrange lane to click to select track `i` of lesson 10's song.
fn select(i: usize) -> Cow<'static, str> {
    let (name, row) = [("Drums", "first"), ("Piano", "second"), ("Bass", "third")][i];
    format!("Select the {name} track: click its lane in Arrange, the {row} row.").into()
}

/// Lesson 10's beat: the kick on beats 1 and 3 and the snare on 2 and 4, on the Drums
/// track. Hi-hats are up to the user.
fn loop_drums(now: &Seen) -> Said {
    let drums = notes_of(now, 0);
    match kick_on_1_and_3(drums).and_then(|()| snare_on_2_and_4(drums)) {
        Err(_) if now.selected != 0 => Err(select(0)),
        said => said,
    }
}

/// Lesson 10's tune: four notes or more on the Piano track, all in C major.
fn loop_tune(now: &Seen) -> Said {
    let tune = notes_of(now, 1);
    let said = in_c_major(tune).and_then(|()| match tune.len() {
        4.. => Ok(()),
        n => Err(format!("{n} of 4 notes so far.").into()),
    });
    match said {
        Err(_) if now.selected != 1 => Err(select(1)),
        said => said,
    }
}

/// Lesson 10's bass: on the Bass track, each bar's root at the very start of its bar, a
/// bar long.
fn loop_bass(now: &Seen) -> Said {
    let bass = notes_of(now, 2);
    if bass.is_empty() && now.selected != 2 {
        return Err(select(2));
    }
    for (bar, &root) in ROOTS.iter().enumerate() {
        let start = bar as u32 * BAR;
        let at: Vec<&Note> = bass.iter().filter(|n| n.start == start).collect();
        let (number, name) = (bar + 1, pitch(root));
        if let Some(note) = at.iter().find(|n| theory::pitch_class(n.key) == root) {
            if note.len == BAR {
                continue;
            }
            return Err(format!(
                "Bar {number}'s bass note lasts {}. Drag its right edge to the next bar line, \
                 so it lasts the whole bar.",
                length(note.len)
            )
            .into());
        }
        let Some(note) = at.first() else {
            return Err(format!(
                "Bar {number} needs a bass note on {name}, at the very start of the bar."
            )
            .into());
        };
        // The nearer way to the root, up or down.
        let up = (12 + i16::from(root) - i16::from(note.key % 12)) % 12;
        let way = if up > 6 { up - 12 } else { up };
        return Err(format!(
            "Bar {number}'s bass note is {}, but its root is {name}: move it {}.",
            note_name(note.key),
            rows(way)
        )
        .into());
    }
    Ok(())
}

/// Lesson 10's last step: every track holds notes, and Loop is on.
fn looping(now: &Seen) -> Said {
    for track in now.project.tracks().iter().take(3) {
        if track.notes().is_empty() {
            return Err(format!("The {} track has no notes yet.", track.name).into());
        }
    }
    if now.project.loop_range().is_some() {
        return Ok(());
    }
    Err(format!(
        "Press {} or click {} beside Play.",
        keys(Action::Loop),
        Action::Loop.label()
    )
    .into())
}

/// Lesson 10's parts: its drums, tune and bass. With [`looping`], its goal; Loop works in
/// its Play step, so that part keeps its own line there.
fn loop_parts(now: &Seen) -> Said {
    loop_drums(now)?;
    loop_tune(now)?;
    loop_bass(now)
}

// ---------------------------------------------------------------------------------------
// The lessons

fn beat_and_tempo() -> Lesson {
    let play = keys(Action::PlayStop);
    Lesson {
        chapter: CHAPTER,
        name: "Beat and tempo",
        about: "Feel the beat, then make a song faster and slower",
        song: || looped(drums(BPM, 2, groove(2))),
        slug: "beat-and-tempo",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "The beat",
                text: "Most music has a steady pulse you could tap your foot to. That pulse \
                       is the beat. Listen, and tap along with each drum."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "a steady beat",
                        song: || drums(BPM, 2, beat(&[(KICK, &"x...".repeat(8))])),
                    }],
                },
            },
            play_step(
                "Play the song",
                format!(
                    "This lesson's song is a short drum beat that plays over and over. Press \
                     {play} or click {} at the top of the window, and tap along. Press it \
                     again whenever you want it to stop.",
                    Action::PlayStop.label()
                ),
                self::play,
            ),
            Step {
                heading: "Tempo",
                text: "How fast the beat goes is the tempo. It's counted in beats per \
                       minute, BPM: at 60 BPM a beat comes every second, like a clock's \
                       tick. This song plays at 100 BPM."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "slow, 70 BPM",
                            song: || drums(70.0, 2, groove(2)),
                        },
                        Example {
                            mixed: false,
                            label: "fast, 140 BPM",
                            song: || drums(140.0, 2, groove(2)),
                        },
                    ],
                },
            },
            Step {
                heading: "Which is faster?",
                text: "Listen to both, tapping along. Which one has the faster beat?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || drums(130.0, 2, groove(2)),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || drums(80.0, 2, groove(2)),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "The first plays at 130 beats a minute and the second at \
                                  80, so the first one's beats come closer together.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again and tap along: the second one's beats come \
                                  further apart, so it's the slower one.",
                        },
                    ],
                },
            },
            Step {
                heading: "Make it faster",
                text: "The Tempo field at the top of the window shows 100 BPM. Drag it up, or \
                       click it, type 140 and press Enter. Then listen."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Tempo)),
                    tab: None,
                    check: |now, base| {
                        let (bpm, was) = (bpm(now), bpm(base));
                        if bpm <= was {
                            return Err(format!(
                                "It's at {bpm} BPM. Drag the Tempo field up, or type a bigger \
                                 number, such as 140."
                            )
                            .into());
                        }
                        if !played(now, base) {
                            let play = keys(Action::PlayStop);
                            return Err(
                                format!("{bpm} BPM: faster. Press {play} to hear it.").into()
                            );
                        }
                        Ok(())
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Now slower",
                text: "Now make the song slower than it began: drag the Tempo field down \
                       below 100, or type 70."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Tempo)),
                    tab: None,
                    check: |now, base| {
                        let bpm = bpm(now);
                        if bpm >= BPM {
                            return Err(format!(
                                "It's at {bpm} BPM. Go below {BPM}: drag the Tempo field \
                                 down, or type 70."
                            )
                            .into());
                        }
                        if !played(now, base) {
                            let play = keys(Action::PlayStop);
                            return Err(
                                format!("{bpm} BPM: slower. Press {play} to hear it.").into()
                            );
                        }
                        Ok(())
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "What you learnt",
                text: "The beat is the steady pulse under the music, and the tempo is how \
                       fast it goes, in beats per minute. A fast tempo feels busy and bright, \
                       a slow one calm. Every song keeps its tempo in the Tempo field."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn bars_and_counting() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Bars and counting",
        about: "Count the beats in bars of four and of three",
        song: || {
            // A waltz, in threes, set to 4/4: three bars of 4/4 hold it exactly, as do four
            // of 3/4 once it switches.
            let mut notes = Vec::new();
            for (i, (bass, chord)) in [
                (C3, [E4, G4]),
                (G2, [B3, F4]),
                (G2, [B3, F4]),
                (C3, [E4, G4]),
            ]
            .into_iter()
            .enumerate()
            {
                let bar = i as u32 * 3 * PPQ;
                notes.push(Note::new(bar, PPQ, bass));
                for beat in 1..3 {
                    for key in chord {
                        notes.push(Note::new(bar + beat * PPQ, PPQ, key));
                    }
                }
            }
            piano(3, notes)
        },
        slug: "bars-and-counting",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Bars",
                text: "Beats come in groups, and the first beat of each group is the \
                       strongest. A group is called a bar. Most music counts four beats a \
                       bar: ONE two three four, ONE two three four. Listen for the low drum \
                       on each ONE."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "four beats a bar",
                        song: || drums(BPM, 4, counted(4, 4, HAT)),
                    }],
                },
            },
            Step {
                heading: "The time signature",
                text: "A song's time signature says how many beats each bar holds. 4/4 means \
                       four. 3/4 means three: ONE two three, ONE two three, the count of a \
                       waltz."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "three beats a bar",
                        song: || drums(BPM, 3, counted(3, 4, HAT)),
                    }],
                },
            },
            Step {
                heading: "Fours or threes?",
                text: "Listen, and count along from each low drum. How many beats are in its \
                       bars?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "the beat",
                        song: || drums(BPM, 3, counted(3, 4, SNARE)),
                    }],
                    answers: vec![
                        Answer {
                            text: "Four",
                            right: false,
                            why: "Count again from a low drum: ONE two three, and the next \
                                  ONE comes. That's three beats a bar.",
                        },
                        Answer {
                            text: "Three",
                            right: true,
                            why: "Each bar goes ONE two three, then the low drum starts the \
                                  next: three beats a bar, as a waltz has.",
                        },
                    ],
                },
            },
            Step {
                heading: "Play the waltz",
                text: format!(
                    "This lesson's song is a waltz, in threes, but it's set to 4/4. Press {} \
                     to play it, and watch Arrange: its bar lines don't fall on the low notes \
                     where each group of three starts.",
                    keys(Action::PlayStop)
                ),
                kind: Kind::Do {
                    target: Some(Target::Action(Action::PlayStop)),
                    tab: Some(Tab::Arrange),
                    check: play,
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Switch to 3/4",
                text: "Click the time signature at the top of the window, where it says 4/4, \
                       and pick 3/4. The bar lines move onto the low notes."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::TimeSignature)),
                    tab: None,
                    check: |now, _| {
                        let sig = now.project.meter().at(0).signature;
                        match (sig.beats, sig.unit) {
                            (3, 4) => Ok(()),
                            (4, 4) => {
                                Err("Click 4/4 at the top of the window, then pick 3/4.".into())
                            }
                            (beats, _) => {
                                Err(format!("That's {sig}: {beats} beats a bar. Pick 3/4.").into())
                            }
                        }
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "What you learnt",
                text: "Beats group into bars, and a bar's first beat is its strongest. The \
                       time signature says how many beats a bar holds: 4/4 for four, the most \
                       common, and 3/4 for three, as in a waltz. Arrange and the Piano roll \
                       number the bars along their tops."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn a_first_drum_beat() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "A first drum beat",
        about: "Put the kick and the snare on the beats in the Drum grid",
        song: || looped(drums(BPM, 1, Vec::new())),
        slug: "a-first-drum-beat",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Kick and snare",
                text: "A drum kit is a set of drums played together. The kick is the big low \
                       drum, played with a foot pedal: boom. The snare is the sharp crack: \
                       tak. Together they carry most beats."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "the kick",
                            song: || drums(BPM, 1, beat(&[(KICK, "x...x...x...x...")])),
                        },
                        Example {
                            mixed: false,
                            label: "the snare",
                            song: || drums(BPM, 1, beat(&[(SNARE, "x...x...x...x...")])),
                        },
                    ],
                },
            },
            Step {
                heading: "Which is the kick?",
                text: "Listen to both. Which one is the kick?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || drums(BPM, 1, beat(&[(SNARE, "x...x...x...x...")])),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || drums(BPM, 1, beat(&[(KICK, "x...x...x...x...")])),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "That's the snare's sharp crack. The kick is the low boom: \
                                  listen to the second.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "The kick is the low boom. The first is the snare, a \
                                  sharper crack.",
                        },
                    ],
                },
            },
            Step {
                heading: "Kick on beats 1 and 3",
                text: "The Drum grid has a row for each drum and a square for each step: \
                       four steps make a beat, and the beats are shaded in turn. Click the \
                       Kick row's first step of beat 1, and the first step of beat 3."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| kick_on_1_and_3(shown(now)),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Snare on beats 2 and 4",
                text: "Now click the Snare row's first step of beat 2, and of beat 4: boom, \
                       tak, boom, tak."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| backbeat(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play your beat",
                format!(
                    "Press {} to hear your beat. It goes round and round until you press it \
                     again.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(backbeat(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "The kick on beats 1 and 3 and the snare on 2 and 4 make the backbeat, \
                       the beat under most pop and rock songs. In the Drum grid each row is a \
                       drum and each square a step: click one to add a hit, and again to take \
                       it away."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn hi_hats_and_groove() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Hi-hats and groove",
        about: "Add eighth-note hi-hats, then accent some",
        song: || {
            looped(drums(
                BPM,
                1,
                beat(&[(KICK, "x.......x......."), (SNARE, "....x.......x...")]),
            ))
        },
        slug: "hi-hats-and-groove",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "The hi-hat",
                text: "The hi-hat is a pair of small cymbals that ticks: tss. Drummers often \
                       play it twice every beat. Half a beat is called an eighth note, so \
                       these are eighth-note hi-hats. Count along: 1 and 2 and 3 and 4 and."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "eighth-note hi-hats",
                            song: || drums(BPM, 2, beat(&[(HAT, &"x.x.".repeat(8))])),
                        },
                        Example {
                            mixed: false,
                            label: "with the kick and snare",
                            song: || drums(BPM, 2, groove(2)),
                        },
                    ],
                },
            },
            Step {
                heading: "Eight hi-hats",
                text: "Click the Closed hi-hat row on the first and the third step of every \
                       beat: eight hits in the bar, one on each count of 1 and 2 and 3 and 4 \
                       and."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| eight_hats(shown(now)),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Accents",
                text: "An accent is a hit played louder than the ones around it. Accents make \
                       a beat lean and move, and that feel is called its groove. Listen to the \
                       same hi-hats flat, then with an accent on every beat."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "flat",
                            song: || drums(BPM, 2, beat(&[(HAT, &"x.x.".repeat(8))])),
                        },
                        Example {
                            mixed: false,
                            label: "accented",
                            song: || drums(BPM, 2, beat(&[(HAT, &"X.x.".repeat(8))])),
                        },
                    ],
                },
            },
            Step {
                heading: "Which has accents?",
                text: "Listen to both. Which one has accents?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || drums(BPM, 2, beat(&[(HAT, &"X.x.x.x.x.x.x.x.".repeat(2))])),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || drums(BPM, 2, beat(&[(HAT, &"x.x.".repeat(8))])),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "The first hi-hat of each of its bars is louder than the \
                                  rest: that's an accent.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: in the second every hi-hat is as loud as the \
                                  next. The first leans on the start of each bar.",
                        },
                    ],
                },
            },
            Step {
                heading: "Accent some hi-hats",
                text: "Hold Shift and click a hi-hat to accent it: a dot shows on it. Try the \
                       four on the beats."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| accented_hats(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play your groove",
                format!(
                    "Press {} to hear your groove, and listen for the accents.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(accented_hats(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "Hi-hats on every eighth note keep time between the kicks and snares, \
                       and accents on some of them give the beat its groove. Shift-click a \
                       step in the Drum grid to accent it, and again to take the accent off."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn long_and_short() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Long and short",
        about: "Write notes of different lengths, with a rest",
        song: || piano(2, Vec::new()),
        slug: "long-and-short",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Note lengths",
                text: "Each note lasts a while: that's its length, counted in beats. A note \
                       can ring for a whole bar of four beats, last one beat, or pass in half \
                       a beat. Mixing lengths gives a tune its rhythm."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "four beats",
                            song: || piano(1, tune(&[(C4, W)])),
                        },
                        Example {
                            mixed: false,
                            label: "one beat each",
                            song: || piano(1, tune(&[(C4, Q), (D4, Q), (E4, Q), (F4, Q)])),
                        },
                        Example {
                            mixed: false,
                            label: "half a beat each",
                            song: || {
                                let notes = [C4, D4, E4, F4, G4, F4, E4, D4].map(|k| (k, E));
                                piano(1, tune(&notes))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Draw three lengths",
                text: "In the Piano roll, drag from left to right to draw a note as long as \
                       your drag. Draw notes of three lengths: say one beat, half a beat and \
                       two beats. The ruler along the top counts the beats."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| three_lengths(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Rests",
                text: "A rest is a gap where no note plays. Silence is part of the music too: \
                       rests let a tune breathe, as a singer takes a breath."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "no rests",
                            song: || piano(1, tune(&[(C4, Q), (E4, Q), (G4, Q), (C5, Q)])),
                        },
                        Example {
                            mixed: false,
                            label: "with a rest",
                            song: || piano(1, tune(&[(C4, Q), (E4, Q), (REST, Q), (C5, Q)])),
                        },
                    ],
                },
            },
            Step {
                heading: "Which has a rest?",
                text: "Listen to both. In which one does the music stop for a moment?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano(1, tune(&[(G4, Q), (E4, Q), (REST, Q), (C4, Q)])),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano(1, tune(&[(G4, Q), (E4, Q), (D4, Q), (C4, Q)])),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "It stops for a beat before its last note, and that \
                                  silence is a rest.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: in the second every note runs into the next. \
                                  The first stops for a beat before its last note.",
                        },
                    ],
                },
            },
            Step {
                heading: "Leave a rest",
                text: "Now make a rest between two of your notes: drag a later note to the \
                       right, so a gap of silence opens between it and the note before."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| lengths_and_a_rest(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your long and short notes, and the rest between them.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(lengths_and_a_rest(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A note's length is how long it lasts, in beats, and a rest is a gap \
                       where nothing plays. Long notes, short notes and rests together make \
                       rhythm. Drag in the Piano roll to draw a note as long as you like, or \
                       drag a note's right edge to change its length."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn high_and_low() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "High and low",
        about: "Hear higher and lower notes, and find an octave",
        song: || piano(2, vec![Note::new(0, PPQ, C4)]),
        slug: "high-and-low",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "High and low",
                text: "Some notes sound high, like a bird; others low, like a big drum. In \
                       the Piano roll, higher rows play higher notes. The keys along its left \
                       edge play each row: click a few, low, then high."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "going up",
                            song: || {
                                let up = [C4, D4, E4, F4, G4, A4, B4, C5].map(|k| (k, Q));
                                piano(2, tune(&up))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "going down",
                            song: || {
                                let down = [C5, B4, A4, G4, F4, E4, D4, C4].map(|k| (k, Q));
                                piano(2, tune(&down))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Higher or lower?",
                text: "Listen: is the second note higher or lower than the first?".to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "two notes",
                        song: || piano(1, tune(&[(G4, H), (C4, H)])),
                    }],
                    answers: vec![
                        Answer {
                            text: "Higher",
                            right: false,
                            why: "Listen again: the second note drops below the first, like a \
                                  step down a stair.",
                        },
                        Answer {
                            text: "Lower",
                            right: true,
                            why: "The second note, C, is below the first, G, like a step \
                                  down a stair.",
                        },
                    ],
                },
            },
            Step {
                heading: "And these two?",
                text: "Is the second note higher or lower this time?".to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "two notes",
                        song: || piano(1, tune(&[(E4, H), (A4, H)])),
                    }],
                    answers: vec![
                        Answer {
                            text: "Higher",
                            right: true,
                            why: "The second note, A, climbs above the first, E.",
                        },
                        Answer {
                            text: "Lower",
                            right: false,
                            why: "Listen again: the second note climbs above the first.",
                        },
                    ],
                },
            },
            Step {
                heading: "Semitones and octaves",
                text: "From any key to the very next one, black keys included, is a \
                       semitone: the smallest step on a piano. A black key is named for a \
                       white key beside it, with # (sharp) for a semitone up or b (flat) for \
                       one down: the black key between C and D is C#, or Db. Twelve semitones \
                       make an octave. A note an octave higher has the same name and sounds \
                       like the same note, only higher: C4, then C5."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C4, then C5",
                        song: || piano(1, tune(&[(C4, H), (C5, H)])),
                    }],
                },
            },
            Step {
                heading: "Play an octave",
                text: "Press A, then K, on your computer keyboard: they play C4 and C5, an \
                       octave apart. Or click them in the Piano roll's keys."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollKeys)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, base| {
                        let keys: Vec<u8> = now.heard.keys(base.played()).collect();
                        if keys.windows(2).any(|w| w[0].abs_diff(w[1]) == 12) {
                            return Ok(());
                        }
                        let said = match keys[..] {
                            [] => "Press A, then K, on your computer keyboard.".to_owned(),
                            [key] if key <= 115 => format!(
                                "That's {}. Now play {}, twelve keys up.",
                                note_name(key),
                                note_name(key + 12)
                            ),
                            [key] => format!(
                                "That's {}. Now play {}, twelve keys down.",
                                note_name(key),
                                note_name(key - 12)
                            ),
                            [.., a, b] => format!(
                                "{} and {} are {} semitones apart. An octave is 12: try A, \
                                 then K.",
                                note_name(a),
                                note_name(b),
                                a.abs_diff(b)
                            ),
                        };
                        Err(said.into())
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Write C5",
                text: "The song has a C4 at its start. Write C5, twelve rows higher, anywhere \
                       in the Piano roll."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| {
                        let notes = shown(now);
                        if notes
                            .iter()
                            .any(|a| notes.iter().any(|b| b.key == a.key + 12))
                        {
                            return Ok(());
                        }
                        let Some(low) = notes.iter().map(|n| n.key).min() else {
                            return Err("Click in C4's row to write C4, then write C5 twelve \
                                        rows above it."
                                .into());
                        };
                        let octave = low + 12;
                        let nearest = (notes.iter())
                            .map(|n| n.key)
                            .filter(|&key| key != low)
                            .min_by_key(|&key| key.abs_diff(octave));
                        let Some(key) = nearest else {
                            return Err(format!(
                                "Click twelve rows above {}, anywhere in the Piano roll, to \
                                 write {}.",
                                note_name(low),
                                note_name(octave)
                            )
                            .into());
                        };
                        Err(format!(
                            "{} is {} semitones above {}. Move it {}, to {}.",
                            note_name(key),
                            key - low,
                            note_name(low),
                            rows(i16::from(octave) - i16::from(key)),
                            note_name(octave)
                        )
                        .into())
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "What you learnt",
                text: "Higher rows are higher notes. From one key to the next is a semitone, \
                       and twelve semitones make an octave: the same note, higher or lower. \
                       Every C is a C, numbered by its octave: C3, C4, C5."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn steps_and_the_major_scale() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Steps and the major scale",
        about: "Build the major scale from whole and half steps",
        song: || piano(2, Vec::new()),
        slug: "steps-and-the-major-scale",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Half and whole steps",
                text: "A step is the distance from one note to the next. A semitone is a \
                       half step, as from E to F. Two semitones make a whole step, as from C \
                       to D, past the black key between them."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "half steps",
                            song: || {
                                piano(1, tune(&(C4..C4 + 8).map(|k| (k, E)).collect::<Vec<_>>()))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "whole steps",
                            song: || {
                                let whole: Vec<_> = (0..7).map(|i| (C4 + 2 * i, E)).collect();
                                piano(1, tune(&whole))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Half or whole?",
                text: "Listen: are these two notes a half step or a whole step apart?".to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "two notes",
                        song: || piano(1, tune(&[(E4, H), (F4, H)])),
                    }],
                    answers: vec![
                        Answer {
                            text: "A half step",
                            right: true,
                            why: "E and F are next to each other, with no black key between \
                                  them: a half step.",
                        },
                        Answer {
                            text: "A whole step",
                            right: false,
                            why: "Listen again: the two notes are as close as notes get. E \
                                  to F has no black key between them, so it's a half step.",
                        },
                    ],
                },
            },
            Step {
                heading: "The major scale",
                text: "A scale is a set of notes in order, low to high, that sound right \
                       together. The major scale climbs whole, whole, half, whole, whole, \
                       whole, half. From C it lands on every white key, C D E F G A B C: \
                       that's C major."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C major, going up",
                        song: || {
                            let up = UP_C_MAJOR.map(|s| (C4 + s, Q));
                            piano(2, tune(&up))
                        },
                    }],
                },
            },
            Step {
                heading: "Play C major",
                text: "Press A, S, D, F, G, H, J and K on your computer keyboard, one after \
                       another. They're the white keys from C4 to C5: C major."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollKeys)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, base| {
                        let keys: Vec<u8> = now.heard.keys(base.played()).collect();
                        played_c_major(&keys)
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Write C major",
                text: "Now write it: eight notes one after another, from C4 up to C5, each \
                       on the next white key's row."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| written_c_major(shown(now)),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "What you learnt",
                text: "A half step is one semitone and a whole step two. The major scale \
                       climbs whole, whole, half, whole, whole, whole, half: from C, the white \
                       keys C D E F G A B C. Tunes are made from scales, as the next lesson \
                       shows."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn a_melody_from_the_scale() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "A melody from the scale",
        about: "Write a tune of eight notes in C major that ends on C",
        song: || {
            let mut song = piano(2, Vec::new());
            assert!(song.set_scale(0, Some(C_MAJOR)));
            song
        },
        slug: "a-melody-from-the-scale",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Melody",
                text: "A melody is a tune: notes one after another that you could sing or \
                       whistle. Most melodies use one scale's notes, and end on its first \
                       note, which sounds like coming home."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "a melody in C major",
                        song: || {
                            let notes = [E4, G4, F4, D4, E4, D4, B3].map(|k| (k, Q));
                            piano(3, tune(&[&notes[..], &[(C4, H)]].concat()))
                        },
                    }],
                },
            },
            Step {
                heading: "Which sounds finished?",
                text: "Both use C major. Listen to how each one ends: which sounds finished?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                let notes = [E4, G4, F4, D4, E4, D4, C4].map(|k| (k, Q));
                                piano(3, tune(&[&notes[..], &[(B3, H)]].concat()))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || {
                                let notes = [E4, G4, F4, D4, E4, D4, B3].map(|k| (k, Q));
                                piano(3, tune(&[&notes[..], &[(C4, H)]].concat()))
                            },
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen to the last notes: the first stops on B, and seems to \
                                  wait for more. The second comes home to C.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "It ends on C, the home note of C major, so it sounds at \
                                  rest. The first stops on B and seems to wait for more.",
                        },
                    ],
                },
            },
            Step {
                heading: "Write your melody",
                text: "Write eight notes one after another, using only C major's notes, the \
                       white keys, and end on a C. Snap to scale, in the Piano roll's \
                       toolbar, puts every note you draw on C major: it's on at the Beginner \
                       level, and you can switch it on at any level."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| melody(now),
                    done: None,
                    open: &[Target::Action(Action::SnapToScale)],
                },
            },
            play_step(
                "Play your melody",
                format!("Press {} to hear your melody.", keys(Action::PlayStop)),
                |now, base| redone(melody(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A melody is a line of notes, one after another. Using one scale's \
                       notes keeps it sounding right together, and ending on the scale's \
                       first note, its home, makes it sound finished."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn repeat_and_change() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Repeat and change",
        about: "Copy a bar, then change a note or two",
        song: || {
            let mut song = piano(2, tune(&[(C4, Q), (E4, Q), (G4, Q), (E4, Q)]));
            assert!(song.set_scale(0, Some(C_MAJOR)));
            song
        },
        slug: "repeat-and-change",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "Repeat, then change",
                text: "Songs repeat their ideas so you remember them, then change them a \
                       little so they stay fresh. An idea a bar long, played again with a \
                       note or two changed, is one of the oldest tricks in music."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "an idea, twice",
                            song: || {
                                let idea = [(C4, Q), (E4, Q), (G4, Q), (E4, Q)];
                                piano(2, tune(&[idea, idea].concat()))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "an idea, then changed",
                            song: || {
                                let idea = [(C4, Q), (E4, Q), (G4, Q), (E4, Q)];
                                let changed = [(C4, Q), (E4, Q), (G4, Q), (C5, Q)];
                                piano(2, tune(&[idea, changed].concat()))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Same or changed?",
                text: "Listen: is the second bar the same as the first, or changed?".to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "two bars",
                        song: || {
                            let first = [(E4, Q), (D4, Q), (C4, Q), (D4, Q)];
                            let second = [(E4, Q), (D4, Q), (E4, Q), (D4, Q)];
                            piano(2, tune(&[first, second].concat()))
                        },
                    }],
                    answers: vec![
                        Answer {
                            text: "The same",
                            right: false,
                            why: "Listen to the third note of each bar: the second time it's \
                                  higher.",
                        },
                        Answer {
                            text: "Changed",
                            right: true,
                            why: "The second bar's third note is E, where the first bar has \
                                  C.",
                        },
                    ],
                },
            },
            Step {
                heading: "Copy bar 1",
                text: format!(
                    "Bar 1 holds an idea of four notes. Press {} to select them all, then {} \
                     to duplicate them: the copy lands in bar 2.",
                    keys(Action::SelectAll),
                    keys(Action::Duplicate)
                ),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| {
                        let notes = shown(now);
                        if !bar_of(notes, 1).is_empty() && changed(notes) == 0 {
                            return Ok(());
                        }
                        Err(copy_bar_1(notes).into())
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Change a note or two",
                text: "Now change one or two of bar 2's notes: click one to pick it alone, \
                       then drag it up or down a row or two."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| changed_a_note(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your idea, then its change.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(changed_a_note(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: format!(
                    "Repeating an idea makes it easy to remember, and changing a note or two \
                     keeps it interesting. {} selects every note in the Piano roll, {} \
                     copies the notes selected to just after them, and dragging a note \
                     changes it.",
                    keys(Action::SelectAll),
                    keys(Action::Duplicate)
                ),
                kind: Kind::Recap,
            },
        ],
    }
}

fn your_first_loop() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Your first loop",
        about: "Write drums, a tune and a bass line, then loop them",
        song: || {
            let mut song = song(
                BPM,
                2,
                &[
                    (&start::DRUMS, &KIT, Vec::new()),
                    (&start::PIANO, &PIANO, Vec::new()),
                    (&start::BASS, &BASS, Vec::new()),
                ],
            );
            assert!(song.set_scale(0, Some(C_MAJOR)));
            // Loop, switched on, goes round these two bars rather than the first four.
            assert!(song.set_loop_range(Some((0, 2 * BAR))) && song.set_loop_range(None));
            song
        },
        slug: "your-first-loop",
        view: View::FIRST_MUSIC,
        page: None,
        steps: vec![
            Step {
                heading: "A loop",
                text: "A loop is a few bars of music that play over and over. Lots of songs \
                       are built on one: a beat, a bass line and a tune, going round. You'll \
                       build one two bars long."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "drums",
                            song: || drums(BPM, 2, groove(2)),
                        },
                        Example {
                            mixed: false,
                            label: "a bass line",
                            song: || {
                                song(BPM, 2, &[(&start::BASS, &BASS, tune(&[(C2, W), (F2, W)]))])
                            },
                        },
                        Example {
                            mixed: false,
                            label: "a tune",
                            song: || {
                                let notes = [
                                    (E4, Q),
                                    (G4, Q),
                                    (E4, Q),
                                    (C4, Q),
                                    (F4, Q),
                                    (A4, Q),
                                    (G4, H),
                                ];
                                piano(2, tune(&notes))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Drums first",
                text: "The Drums track is selected. Write a beat in the Drum grid: the kick \
                       on beats 1 and 3, the snare on 2 and 4, and hi-hats if you like."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| loop_drums(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Pick the Piano track",
                text: "Click the Piano track's lane in Arrange, the second row, to select it. \
                       The Piano roll then shows its notes."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Lanes)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| match now.selected {
                        1 => Ok(()),
                        _ => Err(select(1)),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Write a tune",
                text: "Write a tune of four notes or more on the Piano track, from C major's \
                       white keys."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| loop_tune(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Pick the Bass track",
                text: "Now click the Bass track's lane in Arrange, the third row.".to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Lanes)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| match now.selected {
                        2 => Ok(()),
                        _ => Err(select(2)),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Bass on the roots",
                text: "Every bar rests on a note called its root, and the bass plays it. This \
                       loop's roots are C in bar 1 and F in bar 2. Write a bass note on each, \
                       at the very start of its bar and a bar long. A bass sounds best low: \
                       scroll the Piano roll down to C3 or lower."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| loop_bass(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Loop it",
                text: format!(
                    "Press {} or click {} beside Play: your two bars will play over and \
                     over.",
                    keys(Action::Loop),
                    Action::Loop.label()
                ),
                kind: Kind::Do {
                    target: Some(Target::Action(Action::Loop)),
                    tab: None,
                    check: |now, _| looping(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play your loop",
                format!(
                    "Press {} to hear your loop go round. Press it again to stop.",
                    keys(Action::PlayStop)
                ),
                |now, base| {
                    redone(loop_parts(now))
                        .and(looping(now))
                        .and(play(now, base))
                },
            ),
            Step {
                heading: "What you learnt",
                text: format!(
                    "You've made a loop: drums for the beat, a bass note on each bar's root, \
                     and a tune on top, going round. Many songs grow from a loop like this. \
                     Press {} to save it as a song of your own.",
                    keys(Action::Save)
                ),
                kind: Kind::Recap,
            },
        ],
    }
}
