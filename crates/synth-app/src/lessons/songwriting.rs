//! Tier 2, Songwriting (beta design §6.8): twelve lessons that take a beginner who has
//! finished First music from keys and chords to a whole song. Their songs and Listen
//! examples are built as First music's are (`first_music`'s builders): tunes and chords on
//! the Grand piano, drums on the recorded kit. Every check reads chords and keys through
//! the theory core (`synth_core::theory`).

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use synth_core::automation::Param;
use synth_core::instrument::Instrument;
use synth_core::song::{BAR, Note, PPQ, Project, Scale, ScaleKind};
use synth_core::theory::{self, Chord, Quality};

use super::first_music::{
    BASS, BPM, C_MAJOR, H, KICK, KIT, PIANO, Q, SNARE, Said, W, beat, drums, groove, looped,
    notes_of, piano, play, play_step, redone, rows, shown, song, tune,
};
use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::start::{self, Part};
use crate::tours::{Seen, Spot, Target, keys};
use crate::widgets::canvas::note_name;
use crate::widgets::drum_grid::NORMAL;
use crate::widgets::piano_roll::chord_words;

const CHAPTER: &str = "Songwriting";

const C3: u8 = 48;
const D3: u8 = 50;
const E3: u8 = 52;
const F3: u8 = 53;
const G3: u8 = 55;
const A3: u8 = 57;
const B2: u8 = 47;
const B3: u8 = 59;
const C4: u8 = 60;
const D4: u8 = 62;
const EB4: u8 = 63;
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
const F2: u8 = 41;
const G2: u8 = 43;
const A2: u8 = 45;
const F5: u8 = 77;

const A_MAJOR: Scale = Scale {
    root: 9,
    kind: ScaleKind::Major,
};
const A_MINOR: Scale = Scale {
    root: 9,
    kind: ScaleKind::Minor,
};

/// Lesson 11's melody in A major; in A minor its C#, F# and G# are a semitone lower.
const MAJOR_TUNE: [(u8, u32); 8] = [
    (A4, Q),
    (CS5, Q),
    (E5, Q),
    (CS5, Q),
    (B4, Q),
    (FS4, Q),
    (GS4, Q),
    (A4, Q),
];

/// C major's I, V, vi and IV, each chord's keys, in root position from C4 up.
const LEAPING: [[u8; 3]; 4] = [[C4, E4, G4], [G4, B4, D5], [A4, C5, E5], [F4, A4, C5]];

/// C major's I, V, vi and IV, moving as little as they can, from C4 down.
pub(super) const SMOOTH: [[u8; 3]; 4] = [[C4, E4, G4], [B3, D4, G4], [C4, E4, A4], [C4, F4, A4]];

/// The chords to build in lesson 12, as they fit C4 to B4.
const BUILT: [[u8; 3]; 4] = [[C4, E4, G4], [C4, F4, A4], [D4, G4, B4], [C4, E4, A4]];

/// I–V–vi–IV, by numeral.
const POP: [&str; 4] = ["I", "V", "vi", "IV"];

/// Chords a bar long each, from bar 1.
pub(super) fn chords(bars: &[[u8; 3]]) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar, keys) in (0..).zip(bars) {
        for &key in keys {
            notes.push(Note::new(bar * BAR, BAR, key));
        }
    }
    notes
}

/// Chords `len` long each, one after another from the start.
fn chords_every(len: u32, keys: &[[u8; 3]]) -> Vec<Note> {
    let mut notes = Vec::new();
    for (i, keys) in (0..).zip(keys) {
        for &key in keys {
            notes.push(Note::new(i * len, len, key));
        }
    }
    notes
}

/// The Grand piano holding each of `keys` together for a bar, one after another.
fn chord_song(keys: &[[u8; 3]]) -> Project {
    piano(keys.len() as u32, chords(keys))
}

/// `song`, in `scale`.
pub(super) fn in_key(mut song: Project, scale: Scale) -> Project {
    assert!(song.set_scale(0, Some(scale)));
    song
}

/// The tier's lessons, in order. None has a Learn page yet.
pub fn lessons() -> Vec<Lesson> {
    vec![
        minor_keys_and_mood(),
        major_and_minor_chords(),
        the_chords_of_a_key(),
        progressions(),
        smooth_chords(),
        melody_over_chords(),
        bass_lines(),
        drums_that_fit(),
        verse_and_chorus(),
        who_plays_what(),
        building_energy(),
        a_whole_song(),
    ]
}

// ---------------------------------------------------------------------------------------
// What the checks share

/// The keys of `notes` sounding at `tick`, lowest first.
pub(super) fn sounding(notes: &[Note], tick: u32) -> Vec<u8> {
    let mut keys: Vec<u8> = (notes.iter())
        .filter(|n| n.start <= tick && tick < n.end())
        .map(|n| n.key)
        .collect();
    keys.sort_unstable();
    keys
}

/// The chord `keys` make, by the theory core's first name for it.
pub(super) fn chord_of(keys: &[u8]) -> Option<Chord> {
    theory::name_chord(keys).first().copied()
}

/// Where `tick` falls, in words: "bar 2", or "bar 2, beat 3".
pub(super) fn at(tick: u32) -> String {
    let (bar, beat) = (tick / BAR + 1, tick % BAR / PPQ + 1);
    match tick % BAR {
        0 => format!("bar {bar}"),
        _ => format!("bar {bar}, beat {beat}"),
    }
}

/// Words joined as a list: "C", "C and E", "C, E and G".
pub(super) fn list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `keys`' names, as a list: "C4, E4 and G4".
fn key_list(keys: &[u8]) -> String {
    list(&keys.iter().map(|&k| note_name(k)).collect::<Vec<_>>())
}

/// A chord's tones, spelt in `key`: "G, B and D".
pub(super) fn tones(chord: Chord, key: Scale) -> String {
    let tones: Vec<String> = (chord.tones())
        .map(|pc| theory::spell(pc, Some(key)).to_owned())
        .collect();
    list(&tones)
}

/// The chord on numeral `numeral` of `key`: one of its seven triads ("V") or seven
/// seventh chords ("V7").
pub(super) fn chord_on(numeral: &str, key: Scale) -> Chord {
    (theory::key_chords(key, false).into_iter())
        .chain(theory::key_chords(key, true))
        .find(|c| c.numeral(key) == numeral)
        .expect("a numeral of the key")
}

/// A chord's symbol and its notes, in `key`: "G (G, B and D)".
fn spelt(chord: Chord, key: Scale) -> String {
    format!("{} ({})", chord.name(Some(key)), tones(chord, key))
}

/// The groups of notes in `notes`: at each tick a note starts, the keys sounding then,
/// and the chord they make, if any.
fn groups(notes: &[Note]) -> Vec<(u32, Vec<u8>, Option<Chord>)> {
    let mut starts: Vec<u32> = notes.iter().map(|n| n.start).collect();
    starts.dedup();
    (starts.into_iter())
        .map(|tick| {
            let keys = sounding(notes, tick);
            let chord = chord_of(&keys);
            (tick, keys, chord)
        })
        .collect()
}

/// The chord at bar `bar` (from 0) of `notes`: the keys sounding as its first note starts,
/// or at its start if none does. `None` for an empty bar.
pub(super) fn bar_chord(notes: &[Note], bar: u32) -> Option<(Vec<u8>, Option<Chord>)> {
    let (start, end) = (bar * BAR, (bar + 1) * BAR);
    let first = (notes.iter())
        .map(|n| n.start)
        .find(|&s| (start..end).contains(&s));
    let tick = first.unwrap_or(start);
    let keys = sounding(notes, tick);
    (!keys.is_empty()).then(|| {
        let chord = chord_of(&keys);
        (keys, chord)
    })
}

/// Whether bars 1, 2 and on of `notes` play the chords `numerals` of `key`, a bar each;
/// or what to try.
pub(super) fn progression(notes: &[Note], key: Scale, numerals: &[&str]) -> Said {
    for (bar, &numeral) in (0..).zip(numerals) {
        let want = chord_on(numeral, key);
        let need = format!("{numeral}, {}", spelt(want, key));
        let n = bar + 1;
        match bar_chord(notes, bar) {
            None => return Err(format!("Bar {n} has no chord yet. It needs {need}.").into()),
            Some((keys, None)) => {
                return Err(format!(
                    "Bar {n}'s notes, {}, make no chord yet. It needs {need}.",
                    key_list(&keys)
                )
                .into());
            }
            Some((_, Some(chord))) if chord.numeral(key) != numeral => {
                return Err(format!(
                    "Bar {n} holds {} ({}). It needs {need}.",
                    chord.name(Some(key)),
                    chord.numeral(key)
                )
                .into());
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Whether the chords `want` are all among the groups of `notes`, in `key`; or what to
/// try: a group that makes no chord yet or another chord, then the chords still to make.
pub(super) fn built(notes: &[Note], want: &[Chord], key: Scale, verb: &str) -> Said {
    let groups = groups(notes);
    let made: Vec<Chord> = groups.iter().filter_map(|g| g.2).collect();
    let has = |c: &Chord| {
        made.iter()
            .any(|m| m.root == c.root && m.quality == c.quality)
    };
    if want.iter().all(has) {
        return Ok(());
    }
    for (tick, keys, chord) in &groups {
        match chord {
            None if keys.len() < 3 => {
                return Err(format!(
                    "The notes at {}, {}, make no chord yet: a chord needs three different \
                     notes.",
                    at(*tick),
                    key_list(keys)
                )
                .into());
            }
            None => {
                return Err(format!(
                    "The notes at {}, {}, make no chord. Check each against the chord's \
                     notes.",
                    at(*tick),
                    key_list(keys)
                )
                .into());
            }
            Some(c)
                if !want
                    .iter()
                    .any(|w| w.root == c.root && w.quality == c.quality) =>
            {
                return Err(format!(
                    "The notes at {} make {}, {}: not one of the chords to {verb}.",
                    at(*tick),
                    c.name(Some(key)),
                    chord_words(*c, Some(key))
                )
                .into());
            }
            Some(_) => {}
        }
    }
    let name = |c: &Chord| c.name(Some(key));
    let done: Vec<String> = want.iter().filter(|c| has(c)).map(name).collect();
    let left: Vec<String> = (want.iter())
        .filter(|c| !has(c))
        .map(|&c| spelt(c, key))
        .collect();
    let said = match done.is_empty() {
        true => format!("Still to {verb}: {}.", list(&left)),
        false => format!("So far: {}. Still to {verb}: {}.", list(&done), list(&left)),
    };
    Err(said.into())
}

/// Lesson 11's goal: the key is A minor, and the melody in it, ending on A.
fn in_a_minor(now: &Seen) -> Said {
    if now.project.scale_at(0) != Some(A_MINOR) {
        let redo = keys(Action::Redo);
        return Err(
            format!("The key went back to A major. Press {redo} to set A minor again.").into(),
        );
    }
    let notes = shown(now);
    let Some(last) = notes.last() else {
        let undo = keys(Action::Undo);
        return Err(format!("The melody is gone: press {undo} to bring it back.").into());
    };
    if let Some(note) = notes.iter().find(|n| !A_MINOR.contains(n.key)) {
        let down = note.key - 1;
        let (way, to) = match A_MINOR.contains(down) {
            true => (-1, down),
            false => (1, note.key + 1),
        };
        return Err(format!(
            "{} isn't in A minor. Move it {}, to {}.",
            note_name(note.key),
            rows(way),
            note_name(to)
        )
        .into());
    }
    if theory::pitch_class(last.key) != A_MINOR.root {
        return Err(format!(
            "Your melody ends on {}. End it on an A, its home.",
            note_name(last.key)
        )
        .into());
    }
    Ok(())
}

/// Lesson 12's goal: C, F, G and Am built.
fn four_chords(now: &Seen) -> Said {
    let want = [
        Chord::new(0, Quality::Major),
        Chord::new(5, Quality::Major),
        Chord::new(7, Quality::Major),
        Chord::new(9, Quality::Minor),
    ];
    built(shown(now), &want, C_MAJOR, "build")
}

/// Lesson 13's goal: I, IV, V and vi placed.
fn four_numerals(now: &Seen) -> Said {
    let want = ["I", "IV", "V", "vi"].map(|n| chord_on(n, C_MAJOR));
    built(shown(now), &want, C_MAJOR, "place")
}

/// Lesson 14's goal: I–V–vi–IV, a bar each.
fn pop_progression(now: &Seen) -> Said {
    progression(shown(now), C_MAJOR, &POP)
}

/// Lesson 15's goal: I–V–vi–IV still, each voice moving 2 semitones or fewer.
fn smoothed(now: &Seen) -> Said {
    let notes = shown(now);
    if let Err(what) = progression(notes, C_MAJOR, &POP) {
        let undo = keys(Action::Undo);
        return Err(format!("{what} Press {undo} to undo.").into());
    }
    let bars: Vec<Vec<u8>> = (0..4)
        .map(|bar| bar_chord(notes, bar).map_or(Vec::new(), |b| b.0))
        .collect();
    for (bar, pair) in (1..).zip(bars.windows(2)) {
        let (from, to) = (&pair[0], &pair[1]);
        if from.len() != 3 || to.len() != 3 {
            let n = if from.len() != 3 { bar } else { bar + 1 };
            return Err(format!("Keep three notes in bar {n}'s chord, one for each voice.").into());
        }
        let leap = (from.iter().zip(to))
            .max_by_key(|(a, b)| a.abs_diff(**b))
            .expect("three voices");
        if leap.0.abs_diff(*leap.1) > 2 {
            let rise: i32 = (from.iter().zip(to))
                .map(|(&a, &b)| i32::from(b) - i32::from(a))
                .sum();
            let turn = match rise > 0 {
                true => Action::PreviousInversion,
                false => Action::NextInversion,
            };
            return Err(format!(
                "From bar {bar} to bar {}, a voice moves from {} to {}: {} semitones. Select \
                 bar {}'s chord and press {}.",
                bar + 1,
                note_name(*leap.0),
                note_name(*leap.1),
                leap.0.abs_diff(*leap.1),
                bar + 1,
                turn.label()
            )
            .into());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------
// The lessons

fn minor_keys_and_mood() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Minor keys and mood",
        about: "Turn a melody from A major to A minor",
        song: || in_key(piano(2, tune(&MAJOR_TUNE)), A_MAJOR),
        slug: "minor-keys-and-mood",
        page: None,
        view: View {
            top: 76.5,
            bars: 2,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Keys",
                text: "A key is a scale and its home note together. A melody in A major uses \
                       A major's notes and comes home to A. A minor scale's steps go whole, \
                       half, whole, whole, half, whole, whole: A minor is A B C D E F G A, the \
                       white keys from A. Those are C major's notes, so A minor and C major \
                       are relative keys: the same notes, another home."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "A major, going up",
                            song: || {
                                let up = [0, 2, 4, 5, 7, 9, 11, 12].map(|s| (A3 + s, Q));
                                piano(2, tune(&up))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "A minor, going up",
                            song: || {
                                let up = [0, 2, 3, 5, 7, 8, 10, 12].map(|s| (A3 + s, Q));
                                piano(2, tune(&up))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Which is minor?",
                text: "Major often sounds bright and minor darker, even sad. Listen to both: \
                       which one is in a minor key?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                let notes = [C4, EB4, G4, EB4, F4, D4].map(|k| (k, Q));
                                piano(2, tune(&[&notes[..], &[(C4, H)]].concat()))
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || {
                                let notes = [C4, E4, G4, E4, F4, D4].map(|k| (k, Q));
                                piano(2, tune(&[&notes[..], &[(C4, H)]].concat()))
                            },
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "Its second note is Eb, a semitone lower than the major \
                                  one's E, which makes it minor and darker.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second sounds bright, so it's major. The \
                                  first's second note is a semitone lower, which makes it \
                                  minor and darker.",
                        },
                    ],
                },
            },
            Step {
                heading: "From major to minor",
                text: "A major and A minor share their home note, A, but not all their notes: \
                       they're parallel keys. A major has three sharps, C#, F# and G#. Lower \
                       each a semitone, to C, F and G, and the melody is in A minor: the same \
                       tune on the same home note, in a darker mood."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "the melody in A major",
                            song: || piano(2, tune(&MAJOR_TUNE)),
                        },
                        Example {
                            mixed: false,
                            label: "the melody in A minor",
                            song: || {
                                let notes = MAJOR_TUNE.map(|(key, len)| match key {
                                    CS5 => (C5, len),
                                    FS4 => (F4, len),
                                    GS4 => (G4, len),
                                    key => (key, len),
                                });
                                piano(2, tune(&notes))
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Set the key to A minor",
                text: "This lesson's song is the melody in A major. Click Scale in the Piano \
                       roll's toolbar and pick A minor from its list."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ScaleMenu)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| match now.project.scale_at(0) {
                        Some(A_MINOR) => Ok(()),
                        Some(scale) => Err(format!(
                            "That's {scale}. Open Scale again and pick A minor."
                        )
                        .into()),
                        None => Err("Click Scale in the Piano roll's toolbar, then pick \
                                     A minor."
                            .into()),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Lower the sharps",
                text: "Now move each C#, F# and G# one row down: drag it, or click it and \
                       press ↓. At the Beginner and Standard help levels, the notes outside A \
                       minor have rings. End the melody on A."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| in_a_minor(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your melody in A minor.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(in_a_minor(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A key is a scale and its home note. A minor key's steps go whole, \
                       half, whole, whole, half, whole, whole, and it often sounds darker \
                       than major. A minor shares its notes with C major, its relative \
                       major, and its home note with A major, its parallel major. Lowering A \
                       major's C#, F# and G# a semitone turns a melody from A major to A \
                       minor. Scale, in the Piano roll's toolbar, sets a song's key."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn major_and_minor_chords() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Major and minor chords",
        about: "Build C, F and G major and A minor",
        song: || in_key(piano(4, Vec::new()), C_MAJOR),
        slug: "major-and-minor-chords",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: BAR,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Chords",
                text: "A chord is three or more notes played together. The most common has \
                       three, built on a root, the note it's named after: the root, a third \
                       above it and a fifth above it. In a major chord the third is 4 \
                       semitones above the root; in a minor chord, 3, which sounds darker. \
                       The fifth is 7 above in both."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "C major: C, E and G",
                            song: || chord_song(&[[C4, E4, G4]]),
                        },
                        Example {
                            mixed: false,
                            label: "C minor: C, Eb and G",
                            song: || chord_song(&[[C4, EB4, G4]]),
                        },
                    ],
                },
            },
            Step {
                heading: "Major or minor?",
                text: "Listen: is this chord major or minor?".to_owned(),
                kind: Kind::Question {
                    examples: vec![Example {
                        mixed: false,
                        label: "a chord",
                        song: || chord_song(&[[A3, C4, E4]]),
                    }],
                    answers: vec![
                        Answer {
                            text: "Major",
                            right: false,
                            why: "Listen again: it sounds darker. Its third, C, is 3 \
                                  semitones above its root, A, so it's A minor.",
                        },
                        Answer {
                            text: "Minor",
                            right: true,
                            why: "Its third, C, is 3 semitones above its root, A, so it's A \
                                  minor.",
                        },
                    ],
                },
            },
            Step {
                heading: "Chord names",
                text: "A chord is named by its root, with m for minor: C is C major, Am is A \
                       minor. Its notes can come in any order and any octave and it's still \
                       the same chord: F, A and C is F major, and so is C, F and A."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, F, G and Am",
                        song: || chord_song(&BUILT),
                    }],
                },
            },
            Step {
                heading: "Build C major",
                text: "In the Piano roll, click C4, E4 and G4 at the start of bar 1. Each new \
                       note is a bar long."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| {
                        let c = Chord::new(0, Quality::Major);
                        built(shown(now), &[c], C_MAJOR, "build")
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Build F, G and Am",
                text: "Now build F major in bar 2, G major in bar 3 and A minor in bar 4. To \
                       keep them in sight, use C4, F4 and A4 for F; D4, G4 and B4 for G; and \
                       C4, E4 and A4 for Am."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| four_chords(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play them",
                format!("Press {} to hear your four chords.", keys(Action::PlayStop)),
                |now, base| redone(four_chords(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A chord's root is the note it's named after. A major chord adds the \
                       notes 4 and 7 semitones above it; a minor chord, 3 and 7. C, F and G \
                       are major and Am is minor, and a chord's notes can come in any order \
                       or octave."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn the_chords_of_a_key() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "The chords of a key",
        about: "Place I, IV, V and vi from the chord strip",
        song: || in_key(piano(4, Vec::new()), C_MAJOR),
        slug: "the-chords-of-a-key",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: BAR,
            chord_helper: true,
        },
        steps: vec![
            Step {
                heading: "A key's chords",
                text: "Build a chord on each note of a scale, from the scale's notes alone, \
                       and you have the key's chords. They're counted from the home note in \
                       Roman numerals (I is 1, IV is 4, V is 5, vi is 6), I to vii°: upper \
                       case for major, lower case for minor, ° for diminished, a tense chord \
                       used less. In C major: I is C, \
                       ii Dm, iii Em, IV F, V G, vi Am and vii° Bdim."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "the chords of C major, I to vii°",
                        song: || {
                            let chords: Vec<[u8; 3]> = (theory::key_chords(C_MAJOR, false))
                                .iter()
                                .map(|c| {
                                    let keys = c.keys(C4).expect("on the keyboard");
                                    [keys[0], keys[1], keys[2]]
                                })
                                .collect();
                            piano(4, chords_every(BAR / 2, &chords))
                        },
                    }],
                },
            },
            Step {
                heading: "Which comes home?",
                text: "I is the home chord, as C is C major's home note. Listen to both: \
                       which one ends on I?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || chord_song(&[[C4, F4, A4], [B3, D4, G4], [C4, E4, G4]]),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || chord_song(&[[C4, F4, A4], [B3, D4, G4], [C4, E4, A4]]),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "It ends on C, I, the home chord. The second ends on Am, \
                                  vi, which still sounds unsettled.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second ends on Am, vi, which still \
                                  sounds unsettled. The first comes home to C, I.",
                        },
                    ],
                },
            },
            Step {
                heading: "Place I",
                text: "The chord strip, under the Piano roll's toolbar, shows C major's \
                       chords; this lesson shows it at every help level. Click I C to hear and \
                       pick it, then click in the grid at the start of bar 1 to place it."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| {
                        let i = chord_on("I", C_MAJOR);
                        built(shown(now), &[i], C_MAJOR, "place")
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Place IV, V and vi",
                text: "Now place IV F in bar 2, V G in bar 3 and vi Am in bar 4. A chord's \
                       root lands on the row you click, or the nearest above with that note, \
                       so a note may sit above what the Piano roll shows: scroll up with the \
                       mouse wheel to see it."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| four_numerals(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play them",
                format!("Press {} to hear I, IV, V and vi.", keys(Action::PlayStop)),
                |now, base| redone(four_numerals(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A key's chords are built on each note of its scale, from its notes \
                       alone, and counted in Roman numerals from the home chord, I. I, IV and \
                       V are major and vi is minor in every major key. The chord strip plays \
                       and places them."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn progressions() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Progressions",
        about: "Write I–V–vi–IV over four bars",
        song: || in_key(piano(4, Vec::new()), C_MAJOR),
        slug: "progressions",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: BAR,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Progressions",
                text: "A progression is a row of chords that a song goes round. One of the \
                       most loved is I–V–vi–IV: in C major, C, G, Am and F. Hundreds of \
                       songs are built on it."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "I–V–vi–IV in C major",
                        song: || chord_song(&SMOOTH),
                    }],
                },
            },
            Step {
                heading: "Which is I–V–vi–IV?",
                text: "Listen to both. Which one is I–V–vi–IV?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                let i_iv_v_i =
                                    [[C4, E4, G4], [C4, F4, A4], [B3, D4, G4], [C4, E4, G4]];
                                chord_song(&i_iv_v_i)
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || chord_song(&SMOOTH),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first goes C, F, G and back to C, all \
                                  major: that's I–IV–V–I. The second's third chord is \
                                  minor, vi.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "It goes C, G, Am and F: I, V, vi and IV. The first goes \
                                  C, F, G and back to C, I–IV–V–I.",
                        },
                    ],
                },
            },
            Step {
                heading: "Write I–V–vi–IV",
                text: "Write it over four bars, a chord at the start of each: C in bar 1, G \
                       in bar 2, Am in bar 3 and F in bar 4. Build each from its notes, or \
                       place it from the chord strip if it's shown."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| pop_progression(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!("Press {} to hear your progression.", keys(Action::PlayStop)),
                |now, base| redone(pop_progression(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A progression is a row of chords a song goes round. Written in Roman \
                       numerals, it works in any key: I–V–vi–IV is C, G, Am and F in C major, \
                       and G, D, Em and C in G major."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn smooth_chords() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Smooth chords",
        about: "Turn chords into inversions so they move little",
        song: || in_key(chord_song(&LEAPING), C_MAJOR),
        slug: "smooth-chords",
        page: None,
        view: View {
            top: 76.5,
            bars: 4,
            note_len: BAR,
            chord_helper: true,
        },
        steps: vec![
            Step {
                heading: "Inversions",
                text: "With its root at the bottom, a chord is in root position. Move its \
                       bottom note up an octave and you have an inversion: C E G becomes E G \
                       C, then G C E. It's still C major, written C/E or C/G for its lowest \
                       note."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, then its two inversions",
                        song: || chord_song(&[[C4, E4, G4], [E4, G4, C5], [G4, C5, E5]]),
                    }],
                },
            },
            Step {
                heading: "Voices",
                text: "Think of each note of a chord as a voice, like a singer in a choir. \
                       From one chord to the next, each voice moves to a note of the new \
                       chord. When they move a semitone or two, the chords flow; when they \
                       all leap, the music jumps."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "leaping, all in root position",
                            song: || chord_song(&LEAPING),
                        },
                        Example {
                            mixed: false,
                            label: "smooth, with inversions",
                            song: || chord_song(&SMOOTH),
                        },
                    ],
                },
            },
            Step {
                heading: "Which is smoother?",
                text: "Both play I–IV–V–I. Which one moves more smoothly?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                chord_song(&[
                                    [C4, E4, G4],
                                    [C4, F4, A4],
                                    [B3, D4, G4],
                                    [C4, E4, G4],
                                ])
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || {
                                chord_song(&[
                                    [C4, E4, G4],
                                    [F4, A4, C5],
                                    [G4, B4, D5],
                                    [C4, E4, G4],
                                ])
                            },
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "From chord to chord its notes barely move, where the \
                                  second's leap up to a new place and fall back.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: in the second every chord leaps up to a new \
                                  place, then falls back. In the first, the notes barely \
                                  move.",
                        },
                    ],
                },
            },
            Step {
                heading: "Smooth the chords",
                text: format!(
                    "This song's I–V–vi–IV leaps. Turn its chords so each voice moves 2 \
                     semitones or fewer: click one of a chord's notes, Shift-click the other \
                     two, then press Previous inversion ({}) in the chord helper's row, shown \
                     at every help level.",
                    keys(Action::PreviousInversion)
                ),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| smoothed(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your smooth chords.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(smoothed(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "An inversion stacks a chord's notes with another one at the bottom. \
                       Choosing inversions so each voice moves a semitone or two makes the \
                       chords flow. Previous and Next inversion, in the chord helper's row, \
                       turn the selected chord."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Lesson 16's chords, an octave below the melody: I–V–vi–IV, moving little.
const LOW_CHORDS: [[u8; 3]; 4] = [[C3, E3, G3], [B2, D3, G3], [C3, E3, A3], [C3, F3, A3]];

/// A melody over [`LOW_CHORDS`], quarter notes, its strong beats chord notes or not.
fn over_chords(fits: bool) -> Project {
    let melody: [u8; 16] = match fits {
        true => [
            E4, F4, G4, A4, B4, A4, G4, F4, E4, F4, A4, G4, F4, G4, A4, A4,
        ],
        false => [
            F4, E4, D4, E4, A4, B4, C5, B4, B4, A4, D4, E4, G4, F4, B4, A4,
        ],
    };
    let mut notes = chords(&LOW_CHORDS);
    notes.extend(tune(&melody.map(|key| (key, Q))));
    piano(4, notes)
}

fn melody_over_chords() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Melody over chords",
        about: "Put chord notes on the strong beats",
        song: || {
            let mut song = song(
                super::first_music::BPM,
                4,
                &[
                    (&start::PIANO, &PIANO, Vec::new()),
                    (&start::PIANO, &PIANO, chords(&LOW_CHORDS)),
                ],
            );
            for (track, name) in ["Melody", "Chords"].into_iter().enumerate() {
                song.track_mut(track).expect("two tracks").name = name.to_owned();
            }
            in_key(song, C_MAJOR)
        },
        slug: "melody-over-chords",
        page: None,
        view: View {
            top: 76.5,
            bars: 4,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Strong beats",
                text: "In 4/4, a bar of four beats, beats 1 and 3 are strong: the music leans \
                       on them, ONE two THREE four. (In 3/4, only beat 1 is.) A melody sounds at home over its chords when its \
                       strong-beat notes are chord notes, notes of the chord playing then. \
                       Between them, any note of the key will do."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "chord notes on the strong beats",
                            song: || over_chords(true),
                        },
                        Example {
                            mixed: false,
                            label: "other notes on the strong beats",
                            song: || over_chords(false),
                        },
                    ],
                },
            },
            Step {
                heading: "Which fits?",
                text: "Listen to both. Which melody fits its chords?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || over_chords(false),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || over_chords(true),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: in the first, the notes on the strong beats \
                                  rub against the chords. In the second they're the chords' \
                                  own notes, so the melody sits on them.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "The notes on its strong beats are its chords' own notes, \
                                  so the melody sits on them.",
                        },
                    ],
                },
            },
            Step {
                heading: "Write a melody",
                text: "The Melody track is selected, and the Chords track plays C, G, Am and \
                       F, a bar each, lower down. Write four bars of melody with a note on \
                       beats 1 and 3 of each bar (started there, or held from before), most of them chord notes: C, E or G in bar \
                       1; G, B or D in bar 2; A, C or E in bar 3; F, A or C in bar 4."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| strong_beats(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your melody over the chords.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(strong_beats(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "In 4/4, beats 1 and 3 are a bar's strong beats. A melody whose strong-beat \
                       notes are chord notes fits its chords; between them, it can move \
                       freely through the key."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Lesson 16's check: the Melody track sounds a note on each strong beat of bars 1 to 4,
/// started there or held from before, and most of them are notes of the Chords track's
/// chord there. Of two melody notes sounding at once, the higher counts: a melody is heard
/// as its top line.
fn strong_beats(now: &Seen) -> Said {
    let (melody, chords) = (notes_of(now, 0), notes_of(now, 1));
    if melody.is_empty() && now.selected != 0 {
        return Err("Select the Melody track: click its lane in Arrange, the first row.".into());
    }
    let beats: Vec<u32> = (0..8).map(|i| i * 2 * PPQ).collect();
    let mut fits = 0;
    let mut misfit: Option<String> = None;
    for &tick in &beats {
        let Some(&key) = sounding(melody, tick).last() else {
            return Err(format!(
                "Nothing sounds on {} yet. Put a note on beats 1 and 3 of each bar.",
                at_beat(tick)
            )
            .into());
        };
        let under = sounding(chords, tick);
        let Some(chord) = chord_of(&under) else {
            return Err(no_chord_under(&under, &at_beat(tick)));
        };
        if chord.tones().any(|pc| pc == theory::pitch_class(key)) {
            fits += 1;
            continue;
        }
        misfit.get_or_insert_with(|| {
            format!(
                "{}: {} isn't in {}. Try {} there.",
                capital(&at_beat(tick)),
                note_name(key),
                Chord {
                    inversion: 0,
                    ..chord
                }
                .name(Some(C_MAJOR)),
                tones(chord, C_MAJOR).replace(" and ", " or ")
            )
        });
    }
    if fits * 2 > beats.len() {
        return Ok(());
    }
    let misfit = misfit.expect("a strong-beat note off its chord");
    Err(format!("{fits} of 8 strong-beat notes are chord notes; make at least 5. {misfit}").into())
}

/// Where `tick` falls, beat and all: "bar 2, beat 1".
fn at_beat(tick: u32) -> String {
    format!("bar {}, beat {}", tick / BAR + 1, tick % BAR / PPQ + 1)
}

/// `text` with its first letter upper case.
fn capital(text: &str) -> Cow<'_, str> {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => {
            Cow::Owned(first.to_uppercase().chain(chars).collect())
        }
        _ => Cow::Borrowed(text),
    }
}

// ---------------------------------------------------------------------------------------
// Lessons 17 to 22: bass, drums, form, roles and energy

pub(super) static FLUTE: LazyLock<Arc<Instrument>> =
    LazyLock::new(|| Arc::new(start::FLUTE.instrument()));

/// Drums that make a fill: the snares and toms of the recorded kit, by the General MIDI
/// drums its rows are named for.
const FILL_DRUMS: [u8; 9] = [37, 38, 40, 41, 43, 45, 47, 48, 50];
const LOW_TOM: u8 = 45;
const MID_TOM: u8 = 48;
const CRASH: u8 = 49;

/// I–V–vi–IV a bar each in root position, an octave below middle C: under a bass line
/// or a melody, and named plainly in a song's explanation.
const ROOTED: [[u8; 3]; 4] = [[C3, E3, G3], [G2, B2, D3], [A2, C3, E3], [F2, A2, C3]];

/// Lesson 17's bass lines under I–V–vi–IV, a beat a note: its roots alone, and its roots
/// with fifths and passing notes stepping to the next root.
const ROOTS: [u8; 4] = [C3, G2, A2, F2];
const WALKING: [u8; 16] = [
    C3, G2, C3, A2, G2, D3, G2, B2, A2, E3, A2, G2, F2, C3, F2, B2,
];

/// The explanations of the lesson songs that use Explain this song: their sections over
/// Arrange's ruler, their chords bar by bar (`""` where the lesson changes them), and each
/// track's role beside its name.
pub const EXPLAINED: &[(&str, &str)] = &[
    (
        "Drums that fit",
        r#"{
  "roles": { "Drums": ["rhythm"], "Chords": ["harmony"] },
  "sections": [
    { "name": "Verse", "bars": ["C", "G"], "about": "The verse: C, then G. Its last bar, bar 2, leads into the chorus. A fill there tells everyone the chorus is coming." },
    { "name": "Chorus", "bars": ["Am", "F"], "about": "The chorus: Am, then F. Its last bar, bar 4, leads back round to the verse, so it gets a fill too." }
  ]
}"#,
    ),
    (
        "Verse and chorus",
        r#"{
  "roles": { "Melody": ["melody"], "Chords": ["harmony"] },
  "sections": [
    { "name": "Verse", "bars": ["", ""], "about": "The verse: the tune and its chords, C, then G." },
    { "name": "Chorus", "bars": ["", ""], "about": "The chorus: a copy of the verse so far. Make it lift: a higher tune, or other chords." }
  ]
}"#,
    ),
    (
        "Who plays what",
        r#"{
  "roles": { "Drums": ["rhythm"], "Chords": ["harmony"], "Bass": ["bass"], "Melody": ["melody"] },
  "sections": [
    { "name": "Loop", "bars": ["C", "F/C"], "about": "Two bars going round. The drums and the chords are here; the bass and the melody are yours to write." }
  ]
}"#,
    ),
    (
        "Building energy",
        r#"{
  "roles": { "Piano": ["harmony"], "Drums": ["rhythm"] },
  "sections": [
    { "name": "Verse", "bars": ["C", "G/B"], "about": "The verse: C, then G, played gently." },
    { "name": "Chorus", "bars": ["Am/C", "F/C"], "about": "The chorus: Am, then F. Make it louder than the verse, so the song lifts here." }
  ]
}"#,
    ),
];

/// A song of `bars` bars at [`BPM`] in C major, a track for each of `tracks` (its name,
/// its part and instrument, its notes).
pub(super) fn band(bars: u32, tracks: &[(&str, &Part, &Arc<Instrument>, Vec<Note>)]) -> Project {
    let parts: Vec<(&Part, &Arc<Instrument>, Vec<Note>)> = (tracks.iter())
        .map(|(_, part, inst, notes)| (*part, *inst, notes.clone()))
        .collect();
    let mut song = song(BPM, bars, &parts);
    for (i, (name, ..)) in tracks.iter().enumerate() {
        song.track_mut(i).expect("a track a part").name = (*name).to_owned();
    }
    in_key(song, C_MAJOR)
}

/// `notes` at velocity `vel`.
fn at_vel(notes: Vec<Note>, vel: f32) -> Vec<Note> {
    notes.into_iter().map(|n| Note { vel, ..n }).collect()
}

/// A bass line of `keys` a beat each, from the start.
fn beats(keys: &[u8]) -> Vec<Note> {
    tune(&keys.iter().map(|&k| (k, Q)).collect::<Vec<_>>())
}

/// What to click to select the track named `name`, the `row`th in Arrange.
pub(super) fn select(name: &str, row: &str) -> Cow<'static, str> {
    format!("Select the {name} track: click its lane in Arrange, the {row} row.").into()
}

/// Lesson 17's first check: track 0, the Bass, starts each bar of 1 to 4 on the root of
/// the chord track 1 plays then, in any octave.
fn bass_roots(now: &Seen) -> Said {
    let (bass, chords) = (notes_of(now, 0), notes_of(now, 1));
    if bass.is_empty() && now.selected != 0 {
        return Err(select("Bass", "first"));
    }
    for bar in 0..4 {
        let tick = bar * BAR;
        let keys = sounding(chords, tick);
        let Some(chord) = chord_of(&keys) else {
            return Err(no_chord_under(&keys, &format!("bar {}", bar + 1)));
        };
        let name = Chord {
            inversion: 0,
            ..chord
        }
        .name(Some(C_MAJOR));
        let root = theory::spell(chord.root, Some(C_MAJOR));
        let at: Vec<u8> = (bass.iter())
            .filter(|n| n.start == tick)
            .map(|n| n.key)
            .collect();
        if at.iter().any(|&k| theory::pitch_class(k) == chord.root) {
            continue;
        }
        let n = bar + 1;
        let Some(&key) = at.first() else {
            return Err(format!(
                "Bar {n} needs a bass note at its very start: {root}, the root of {name}."
            )
            .into());
        };
        let up = (12 + i16::from(chord.root) - i16::from(theory::pitch_class(key))) % 12;
        let way = if up > 6 { up - 12 } else { up };
        return Err(format!(
            "Bar {n}'s bass note is {}, but {name}'s root is {root}: move it {}.",
            note_name(key),
            rows(way)
        )
        .into());
    }
    Ok(())
}

/// Lesson 17's goal: the roots kept, and four or more notes between them.
fn moving_bass(now: &Seen) -> Said {
    bass_roots(now)?;
    let between = (notes_of(now, 0).iter())
        .filter(|n| n.start % BAR != 0 && n.start < 4 * BAR)
        .count();
    match between {
        4.. => Ok(()),
        n => Err(format!(
            "{n} of 4 notes between the roots so far: add a fifth, or a note a step from the \
             next root."
        )
        .into()),
    }
}

/// What to try where the Chords track's `under`, sounding at `place` ("bar 2", "bar 1,
/// beat 3"), make no chord: none sound, or they make none the theory core names.
pub(super) fn no_chord_under(under: &[u8], place: &str) -> Cow<'static, str> {
    let undo = keys(Action::Undo);
    match under {
        [] => format!(
            "There's no chord under {place}: the Chords track should play one there. Press \
             {undo} to bring its notes back."
        ),
        under => format!(
            "The Chords track's notes at {place}, {}, make no chord. Press {undo} to bring its \
             chord back.",
            key_list(under)
        ),
    }
    .into()
}

/// Lesson 18's check: each of `bars` (a bar from 0, the section it ends) holds a fill,
/// three or more snare or tom hits in its beats 3 and 4, on track 0.
fn fills(now: &Seen, bars: &[(u32, &str)]) -> Said {
    let drums = notes_of(now, 0);
    for &(bar, section) in bars {
        let from = bar * BAR + 2 * PPQ;
        let hits = (drums.iter())
            .filter(|n| (from..(bar + 1) * BAR).contains(&n.start))
            .filter(|n| FILL_DRUMS.contains(&n.key))
            .count();
        if hits < 3 {
            let hits = match hits {
                1 => "1 snare or tom hit".to_owned(),
                n => format!("{n} snare or tom hits"),
            };
            return Err(format!(
                "Bar {}, the {section}'s last bar, has {hits} in beats 3 and 4. A fill needs \
                 three or more: click steps 9 to 16 in the Snare, Low tom or High-mid tom \
                 rows.",
                bar + 1
            )
            .into());
        }
    }
    Ok(())
}

/// Lesson 18's goal: a fill in each section's last bar.
fn two_fills(now: &Seen) -> Said {
    fills(now, &[(1, "verse"), (3, "chorus")])
}

/// The notes of `notes` starting in bars `from` to `from + 2` (from 0), each as its start
/// in those bars, its length and its key.
fn two_bars(notes: &[Note], from: u32) -> Vec<(u32, u32, u8)> {
    let (start, end) = (from * BAR, (from + 2) * BAR);
    (notes.iter())
        .filter(|n| (start..end).contains(&n.start))
        .map(|n| (n.start - start, n.len, n.key))
        .collect()
}

/// How many notes differ between two lists: of those either has that the other lacks,
/// the more.
fn differ(a: &[(u32, u32, u8)], b: &[(u32, u32, u8)]) -> usize {
    let mut rest = b.to_vec();
    let mut only_a = 0;
    for note in a {
        match rest.iter().position(|n| n == note) {
            Some(i) => {
                rest.remove(i);
            }
            None => only_a += 1,
        }
    }
    only_a.max(rest.len())
}

/// Lesson 19's check: the chorus (bars 3 and 4) differs from the verse (bars 1 and 2), in
/// two or more of track 0's melody notes, or in a chord of track 1.
fn chorus_differs(now: &Seen) -> Said {
    let (melody, chords) = (notes_of(now, 0), notes_of(now, 1));
    if two_bars(melody, 2).is_empty() {
        let undo = keys(Action::Undo);
        return Err(format!("The chorus has no melody now: press {undo} to bring it back.").into());
    }
    let notes = differ(&two_bars(melody, 0), &two_bars(melody, 2));
    let chords_differ = (0..2).any(|bar| {
        let (verse, chorus) = (bar * BAR, (bar + 2) * BAR);
        match (
            chord_of(&sounding(chords, verse)),
            chord_of(&sounding(chords, chorus)),
        ) {
            (Some(v), Some(c)) => (v.root, v.quality) != (c.root, c.quality),
            _ => false,
        }
    });
    match notes {
        _ if chords_differ => Ok(()),
        2.. => Ok(()),
        1 => Err(
            "One melody note differs from the verse. Change at least one more, or a \
                  chord, so the chorus stands out."
                .into(),
        ),
        _ => Err(
            "The chorus, bars 3 and 4, is still a copy of the verse. Move two or more of \
                  its melody notes higher, or change one of its chords."
                .into(),
        ),
    }
}

/// The roles `project`'s tracks play, read from their notes: rhythm (four or more notes
/// that sound at no pitch), harmony (notes the theory core names a chord), bass (two or
/// more notes one at a time, mostly below G3) and melody (four or more one at a time,
/// mostly from C4 up).
fn roles(project: &Project) -> [bool; 4] {
    let (mut rhythm, mut harmony, mut bass, mut melody) = (false, false, false, false);
    for track in project.tracks() {
        let (pitched, unpitched): (Vec<Note>, Vec<Note>) =
            (track.notes().iter()).partition(|n| theory::is_pitched(&track.instrument, n));
        rhythm |= unpitched.len() >= 4;
        let groups = groups(&pitched);
        harmony |= groups.iter().any(|g| g.2.is_some());
        let alone = groups.iter().all(|g| g.1.len() == 1);
        let mut keys: Vec<u8> = pitched.iter().map(|n| n.key).collect();
        keys.sort_unstable();
        // More than half the notes on the role's side.
        let low = keys.iter().filter(|&&k| k < G3).count();
        let high = keys.iter().filter(|&&k| k >= C4).count();
        bass |= alone && keys.len() >= 2 && low * 2 > keys.len();
        melody |= alone && keys.len() >= 4 && high * 2 > keys.len();
    }
    [rhythm, harmony, bass, melody]
}

/// Whether the band plays all four roles; or what to write for the first missing.
fn four_roles(project: &Project) -> Said {
    let [rhythm, harmony, bass, melody] = roles(project);
    let said = match () {
        _ if !rhythm => {
            "No track keeps the beat yet: select the Drums track and add four or \
                         more hits in the Drum grid."
        }
        _ if !harmony => {
            "No track plays chords yet: on the Chords track, write three notes \
                          that start together, such as C4, E4 and G4."
        }
        _ if !bass => {
            "No track plays a bass line yet: on the Bass track, write low notes one \
                       at a time, below G3, such as C3 and F2."
        }
        _ if !melody => {
            "No track plays a melody yet: on the Melody track, write four or more \
                         notes one at a time, from C4 up."
        }
        _ => return Ok(()),
    };
    Err(said.into())
}

/// Lesson 20's goal: all four roles, the Melody track selected to write the last.
fn all_roles(now: &Seen) -> Said {
    match four_roles(&now.project) {
        Err(_) if now.selected != 3 && notes_of(now, 3).is_empty() => {
            Err(select("Melody", "fourth"))
        }
        said => said,
    }
}

/// Lesson 21's first check: on some track the chorus's notes (bars 3 and 4) are 0.1 or
/// more higher in velocity on average than the verse's (bars 1 and 2).
fn played_harder(now: &Seen) -> Said {
    let average = |notes: &[Note], from: u32| {
        let vels: Vec<f32> = (notes.iter())
            .filter(|n| (from * BAR..(from + 2) * BAR).contains(&n.start))
            .map(|n| n.vel)
            .collect();
        (!vels.is_empty()).then(|| vels.iter().sum::<f32>() / vels.len() as f32)
    };
    let louder = (now.project.tracks().iter()).any(|track| {
        let notes = track.notes();
        matches!((average(notes, 0), average(notes, 2)), (Some(v), Some(c)) if c >= v + 0.1)
    });
    if louder {
        return Ok(());
    }
    Err(
        "The chorus's chords are as soft as the verse's. Select them, then drag one of their \
         bars up in the velocity lane."
            .into(),
    )
}

/// Lesson 21's second check: on some track the volume automation is 3 dB or more higher
/// where the chorus starts (bar 3) than where the verse does (bar 1).
fn turned_up(now: &Seen) -> Said {
    let mut points = 0;
    for track in now.project.tracks() {
        let line = track.automation().line(Param::Gain);
        points += line.points().len();
        if let (Some(verse), Some(chorus)) = (line.value(0.0), line.value(f64::from(2 * BAR)))
            && chorus >= verse + 3.0
        {
            return Ok(());
        }
    }
    let said = match points {
        0 => {
            "Open the Piano track's automation menu, right of its name in Arrange, and pick \
              Volume lane. Then click in the lane low at bar 1 and higher at bar 3."
        }
        _ => {
            "The volume isn't higher at bar 3 than at bar 1 yet. Click a point lower at bar \
              1, or higher at bar 3: 3 dB or more."
        }
    };
    Err(said.into())
}

/// Lesson 21's goal: the chorus played harder, then turned up.
fn built_up(now: &Seen) -> Said {
    played_harder(now)?;
    turned_up(now)
}

/// Lesson 22's sections: among the song's four-bar blocks that hold pitched notes, two
/// that differ in two or more notes. The blocks are of the song's own bars, in its time
/// signatures.
fn two_sections(project: &Project) -> Said {
    let meter = project.meter();
    let bars = meter.bar(project.length());
    let tick = |bar| meter.bar_tick(bar).unwrap_or(u32::MAX);
    let blocks: Vec<Vec<(usize, u32, u32, u8)>> = (0..bars.div_ceil(4))
        .map(|block| {
            let (start, end) = (tick(block * 4), tick((block + 1) * 4));
            let mut notes = Vec::new();
            for (t, track) in project.tracks().iter().enumerate() {
                for n in track.notes() {
                    if (start..end).contains(&n.start) && theory::is_pitched(&track.instrument, n) {
                        notes.push((t, n.start - start, n.len, n.key));
                    }
                }
            }
            notes
        })
        .filter(|notes| !notes.is_empty())
        .collect();
    if blocks.len() < 2 {
        return Err(
            "Only one four-bar block holds notes so far. Copy your bars on: in \
                    Arrange, drag across them on every track, then press Ctrl+D."
                .into(),
        );
    }
    let differ = |a: &[(usize, u32, u32, u8)], b: &[(usize, u32, u32, u8)]| {
        let mut rest = b.to_vec();
        let only_a = (a.iter())
            .filter(|note| match rest.iter().position(|n| n == *note) {
                Some(i) => {
                    rest.remove(i);
                    false
                }
                None => true,
            })
            .count();
        only_a.max(rest.len())
    };
    let any = (0..blocks.len())
        .any(|i| (i + 1..blocks.len()).any(|j| differ(&blocks[i], &blocks[j]) >= 2));
    if any {
        return Ok(());
    }
    Err(
        "Your four-bar blocks are all alike, so the song has one section. Change the chords \
         or the melody in one of them, such as bars 5 to 8."
            .into(),
    )
}

/// Lesson 22's length: the song is 16 bars long or more, and in every bar from 1 to 16
/// some track sounds, a note started there or held into it.
fn sixteen_bars(project: &Project) -> Said {
    let meter = project.meter();
    let bars = meter.bar(project.length());
    if bars < 16 {
        return Err(format!(
            "The song is {bars} bars long. Set Length, at the top of the window, to 16 bars or \
             more."
        )
        .into());
    }
    let empty: Vec<u32> = (0..16)
        .filter(|&bar| {
            let (start, end) = (meter.bar_tick(bar), meter.bar_tick(bar + 1));
            let (Some(start), Some(end)) = (start, end) else {
                return true;
            };
            !(project.tracks().iter())
                .flat_map(|t| t.notes())
                .any(|n| n.start < end && n.end() > start)
        })
        .collect();
    if empty.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Nothing plays in {} yet. Copy bars on in Arrange, or write more, until every bar up to \
         16 holds music.",
        bar_spans(&empty)
    )
    .into())
}

/// Lesson 22's goal: four roles, two sections and sixteen bars.
fn whole_song(now: &Seen) -> Said {
    four_roles(&now.project)?;
    two_sections(&now.project)?;
    sixteen_bars(&now.project)
}

/// Bars counted from 0, as runs in words: "bars 3 and 4, 7 and 8, and 9 to 16"; "bar 5".
fn bar_spans(bars: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &bar in bars {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == bar => *last = bar,
            _ => runs.push((bar, bar)),
        }
    }
    let words: Vec<String> = (runs.iter())
        .map(|&(first, last)| match last - first {
            0 => (first + 1).to_string(),
            1 => format!("{} and {}", first + 1, last + 1),
            _ => format!("{} to {}", first + 1, last + 1),
        })
        .collect();
    let noun = if bars.len() == 1 { "bar" } else { "bars" };
    match &words[..] {
        [one] => format!("{noun} {one}"),
        [rest @ .., last] => format!("{noun} {}, and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

fn bass_lines() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Bass lines",
        about: "Play each chord's root, then fifths and passing notes",
        song: || {
            band(
                4,
                &[
                    ("Bass", &start::BASS, &BASS, Vec::new()),
                    ("Chords", &start::PIANO, &PIANO, chords(&SMOOTH)),
                ],
            )
        },
        slug: "bass-lines",
        page: None,
        view: View {
            top: 50.5,
            bars: 4,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "The bass",
                text: "The bass plays the lowest notes, under the chords. Its simplest job is \
                       to play each chord's root as the chord arrives, so the chords stand on \
                       something solid."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "roots under I–V–vi–IV",
                        song: || {
                            let mut notes = chords(&SMOOTH);
                            notes.extend(tune(&ROOTS.map(|k| (k, W))));
                            piano(4, notes)
                        },
                    }],
                },
            },
            Step {
                heading: "Does it follow?",
                text: "Listen to both. In which one does the bass follow the chords?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                let mut notes = chords(&SMOOTH);
                                notes.extend(tune(&[(C3, W); 4]));
                                piano(4, notes)
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || {
                                let mut notes = chords(&SMOOTH);
                                notes.extend(tune(&ROOTS.map(|k| (k, W))));
                                piano(4, notes)
                            },
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: in the first the bass stays on C while the \
                                  chords change, so it doesn't follow them, and under G it \
                                  clashes. In the second it moves to each chord's root.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Its bass moves to each chord's root as the chord arrives: \
                                  C, G, A and F.",
                        },
                    ],
                },
            },
            Step {
                heading: "Roots",
                text: "The Bass track is selected, and the Chords track plays C, G, Am and F, \
                       a bar each. Write a bass note at the very start of each bar on its \
                       chord's root: C3, G2, A2 and F2."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| bass_roots(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Fifths and passing notes",
                text: "Between the roots, a bass line can move. The fifth, 7 semitones above \
                       the root or 5 below it, is the root's strongest partner: G under C. A \
                       passing note moves by a step toward the next root, as A2 leads down \
                       into G2 at the start of bar 2."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "roots, fifths and passing notes",
                        song: || {
                            let mut notes = chords(&SMOOTH);
                            notes.extend(beats(&WALKING));
                            piano(4, notes)
                        },
                    }],
                },
            },
            Step {
                heading: "Add some movement",
                text: "Keep each root on its bar's first beat, and add four or more notes \
                       between them: fifths, or notes a step from the next root."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| moving_bass(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your bass line under the chords.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(moving_bass(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "The bass plays each chord's root as it arrives, low down, and the \
                       chords stand on it. Between the roots it can move: to the fifth, 7 \
                       semitones above the root, or by passing notes that step to the next \
                       root."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Two bars of the kit: lesson 4's groove, then the same with a fill of snare and toms in
/// its last two beats, or without.
fn into_the_next(fill: bool) -> Project {
    let mut notes = groove(2);
    if fill {
        let from = BAR + 2 * PPQ;
        notes.retain(|n| n.start < from || n.key == KICK);
        let toms = beat(&[
            (SNARE, "........................x.x....."),
            (MID_TOM, "............................x.x."),
            (LOW_TOM, "..............................xx"),
        ]);
        notes.extend(toms.into_iter().filter(|n| n.start >= from));
    }
    let mut song = drums(BPM, 3, notes);
    let crash = Note {
        start: 2 * BAR,
        len: PPQ / 4,
        key: CRASH,
        vel: NORMAL,
    };
    let track = song.track_mut(0).expect("a track");
    track.add_note(crash).expect("a valid note");
    track
        .add_note(Note { key: KICK, ..crash })
        .expect("a valid note");
    song
}

fn drums_that_fit() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Drums that fit",
        about: "Add a fill at the end of each section",
        song: || {
            looped(band(
                4,
                &[
                    ("Drums", &start::DRUMS, &KIT, groove(4)),
                    ("Chords", &start::PIANO, &PIANO, chords(&ROOTED)),
                ],
            ))
        },
        slug: "drums-that-fit",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: PPQ / 4,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Sections",
                text: "Songs are built from sections, each with a job: the verse tells the \
                       story, the chorus is the part everyone sings. Arrange names this song's \
                       sections over its ruler: Verse, bars 1 and 2, then Chorus, bars 3 and \
                       4. If they're hidden, View → Song explanation shows them."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: Vec::new(),
                },
            },
            Step {
                heading: "Fills",
                text: "A fill is a burst of drums at the end of a section, often the snare \
                       and the toms (drums tuned from high to low) in its last beats. It tells \
                       everyone something new is coming. A crash, a big cymbal, often marks the \
                       next section's first beat."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "a beat, then a fill",
                            song: || into_the_next(true),
                        },
                        Example {
                            mixed: false,
                            label: "the same beat, no fill",
                            song: || into_the_next(false),
                        },
                    ],
                },
            },
            Step {
                heading: "Which leads on?",
                text: "Listen to both. Which one leads you into what comes next?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || into_the_next(false),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || into_the_next(true),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first keeps the same beat right up to the \
                                  crash. The second breaks into snare and toms in its last \
                                  beats, leading into it.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "It breaks into snare and toms in its last beats, a fill \
                                  that leads into the crash.",
                        },
                    ],
                },
            },
            Step {
                heading: "A fill into the chorus",
                text: "In the Drum grid, put a fill in bar 2, the verse's last bar: three or \
                       more snare or tom hits in its beats 3 and 4, steps 9 to 16, in the \
                       Snare, Low tom or High-mid tom rows."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| fills(now, &[(1, "verse")]),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "And back to the verse",
                text: "The song goes round, so bar 4, the chorus's last bar, leads back to the \
                       verse. Put a fill there too: scroll the Drum grid right to see it."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::DrumGrid)),
                    tab: Some(Tab::DrumGrid),
                    check: |now, _| two_fills(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your fills lead from section to section.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(two_fills(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "Songs are made of sections, such as a verse and a chorus. A fill, \
                       snare and toms in a section's last beats, leads into the next one, and \
                       a crash can mark where it starts."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Lesson 19's verse melody, two bars over C and G.
const VERSE: [(u8, u32); 7] = [
    (E4, Q),
    (G4, Q),
    (E4, Q),
    (D4, Q),
    (D4, Q),
    (B3, Q),
    (C4, H),
];

/// A verse, then a chorus: the same again, or lifted to a higher tune over Am and F.
fn verse_then_chorus(lift: bool) -> Project {
    let mut notes = chords(&ROOTED[..2]);
    notes.extend(tune(&VERSE));
    let chorus: Vec<Note> = match lift {
        false => {
            let mut chorus = chords(&ROOTED[..2]);
            chorus.extend(tune(&VERSE));
            chorus
        }
        true => {
            let mut chorus = chords(&ROOTED[2..]);
            chorus.extend(tune(&[
                (A4, Q),
                (C5, Q),
                (E5, H),
                (F5, Q),
                (E5, Q),
                (C5, H),
            ]));
            chorus
        }
    };
    notes.extend(chorus.into_iter().map(|n| Note {
        start: n.start + 2 * BAR,
        ..n
    }));
    piano(4, notes)
}

fn verse_and_chorus() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Verse and chorus",
        about: "Make a chorus that differs from the verse",
        song: || {
            let twice = |notes: Vec<Note>| {
                let mut both = notes.clone();
                both.extend(notes.into_iter().map(|n| Note {
                    start: n.start + 2 * BAR,
                    ..n
                }));
                both
            };
            band(
                4,
                &[
                    ("Melody", &start::PIANO, &PIANO, twice(tune(&VERSE))),
                    ("Chords", &start::PIANO, &PIANO, twice(chords(&ROOTED[..2]))),
                ],
            )
        },
        slug: "verse-and-chorus",
        page: None,
        view: View {
            top: 76.5,
            bars: 4,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Verse and chorus",
                text: "Most songs take turns between two kinds of section. Each verse has new \
                       words over the same music. The chorus is the high point, and comes back \
                       the same each time: it often climbs higher or changes chords, so the \
                       song lifts when it arrives."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "a verse, then a chorus that lifts",
                        song: || verse_then_chorus(true),
                    }],
                },
            },
            Step {
                heading: "Which chorus lifts?",
                text: "Both start with the same verse. In which one does the chorus lift?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || verse_then_chorus(false),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || verse_then_chorus(true),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first plays its verse twice, so nothing \
                                  changes. The second's chorus climbs higher, over new \
                                  chords.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Its chorus climbs higher, over new chords, where the \
                                  first plays its verse again.",
                        },
                    ],
                },
            },
            Step {
                heading: "Make the chorus lift",
                text: "This song's chorus, bars 3 and 4, is a copy of its verse; Arrange \
                       names them over its ruler (View → Song explanation, if hidden). Make \
                       the chorus differ: drag two or more of its melody notes higher, or \
                       change its chords, or both."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| chorus_differs(now),
                    done: None,
                    open: &[Target::Spot(Spot::TrackList)],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your verse, then your chorus.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(chorus_differs(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A song takes turns between verses and a chorus. The chorus is its high \
                       point: a higher tune, other chords, or both, make it stand out from \
                       the verse."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Lesson 20's chords: C, then F over C, a bar each.
const LOOP_CHORDS: [[u8; 3]; 2] = [[C4, E4, G4], [C4, F4, A4]];

fn who_plays_what() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Who plays what",
        about: "Give the band a bass line and a melody, four roles in all",
        song: || {
            band(
                2,
                &[
                    ("Drums", &start::DRUMS, &KIT, groove(2)),
                    ("Chords", &start::PIANO, &PIANO, chords(&LOOP_CHORDS)),
                    ("Bass", &start::BASS, &BASS, Vec::new()),
                    ("Melody", &start::FLUTE, &FLUTE, Vec::new()),
                ],
            )
        },
        slug: "who-plays-what",
        page: None,
        view: View {
            top: 76.5,
            bars: 2,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Roles",
                text: "Each track in a band has a job, its role. The melody is the tune. The \
                       harmony is the chords. The bass plays low notes under them. The \
                       rhythm, often drums, keeps the beat. Arrange shows each track's role \
                       beside its name; View → Song explanation shows them if they're hidden."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "rhythm",
                            song: || drums(BPM, 2, groove(2)),
                        },
                        Example {
                            mixed: false,
                            label: "harmony",
                            song: || chord_song(&LOOP_CHORDS),
                        },
                        Example {
                            mixed: false,
                            label: "bass",
                            song: || {
                                let line = [C3, G2, C3, G2, F2, C3, F2, C3];
                                song(BPM, 2, &[(&start::BASS, &BASS, beats(&line))])
                            },
                        },
                        Example {
                            mixed: false,
                            label: "melody",
                            song: || {
                                let notes = [(G4, Q), (E4, Q), (G4, Q), (C5, Q), (A4, H), (G4, H)];
                                song(BPM, 2, &[(&start::FLUTE, &FLUTE, tune(&notes))])
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Which is the harmony?",
                text: "Listen to both. Which one plays the harmony?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || {
                                let line = [C3, G2, C3, G2, F2, C3, F2, C3];
                                song(BPM, 2, &[(&start::BASS, &BASS, beats(&line))])
                            },
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || chord_song(&LOOP_CHORDS),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first plays low notes one at a time, a \
                                  bass line. The second plays chords, several notes \
                                  together: the harmony.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "It plays chords, several notes together: that's harmony. \
                                  The first is a bass line, low notes one at a time.",
                        },
                    ],
                },
            },
            Step {
                heading: "Pick the Bass track",
                text: "Click the Bass track's lane in Arrange, the third row, to select it. \
                       Its role, bass, shows beside its name, unless the song's explanation is \
                       hidden."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Lanes)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| match now.selected {
                        2 => Ok(()),
                        _ => Err(select("Bass", "third")),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Write a bass line",
                text: "Write a bass line: low notes one at a time, below G3, such as C3 in bar \
                       1 and F2 in bar 2. Scroll the Piano roll down with the mouse wheel to \
                       reach them."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| match roles(&now.project)[2] {
                        true => Ok(()),
                        false if now.selected != 2 => Err(select("Bass", "third")),
                        false => four_roles(&now.project),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Pick the Melody track",
                text: "Now click the Melody track's lane, the fourth row.".to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Lanes)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| match now.selected {
                        3 => Ok(()),
                        _ => Err(select("Melody", "fourth")),
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Write a melody",
                text: "Write a melody on the flute: four or more notes one at a time, from C4 \
                       up. Scroll the Piano roll back up to reach them."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| all_roles(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear all four roles together.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(all_roles(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A band's tracks share four roles: melody, the tune; harmony, the \
                       chords; bass, the low notes under them; and rhythm, the beat. Giving \
                       each track one job keeps a song clear."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Lesson 21's piano chords at `vel`: C, G, Am and F, a bar each, moving little.
fn gentle(vel: f32) -> Vec<Note> {
    at_vel(chords(&SMOOTH), vel)
}

/// I–V–vi–IV on the piano, the chorus (bars 3 and 4) at `chorus`'s velocity.
fn energy(chorus: f32) -> Project {
    let notes = (gentle(0.5).into_iter())
        .map(|n| match n.start >= 2 * BAR {
            true => Note { vel: chorus, ..n },
            false => n,
        })
        .collect();
    piano(4, notes)
}

fn building_energy() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Building energy",
        about: "Make the chorus louder, by velocity and by volume",
        song: || {
            band(
                4,
                &[
                    ("Piano", &start::PIANO, &PIANO, gentle(0.5)),
                    ("Drums", &start::DRUMS, &KIT, groove(4)),
                ],
            )
        },
        slug: "building-energy",
        page: None,
        view: View {
            top: 70.5,
            bars: 4,
            note_len: BAR,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Energy",
                text: "A song gains energy when it gets louder, busier or higher. Two ways to \
                       make a section louder: velocity, how hard each note is played, shown in \
                       the Piano roll's velocity lane; and volume automation, a line in \
                       Arrange that turns a whole track up or down as the song plays."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "flat",
                            song: || energy(0.5),
                        },
                        Example {
                            mixed: false,
                            label: "building into the chorus",
                            song: || energy(0.95),
                        },
                    ],
                },
            },
            Step {
                heading: "Which builds?",
                text: "Listen to both. Which one builds into its chorus, in bar 3?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || energy(0.95),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || energy(0.5),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "Its chords get louder from bar 3, so the chorus arrives \
                                  with more energy. The second stays as soft as it began.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second stays as soft as it began. The \
                                  first's chords get louder from bar 3.",
                        },
                    ],
                },
            },
            Step {
                heading: "Play the chorus harder",
                text: "Arrange names the sections (View → Song explanation, if hidden): \
                       Verse, bars 1 and 2, then Chorus, bars 3 and 4. Select the chorus's \
                       chords (click one note, then Shift-click the others), then drag one of \
                       their bars up in the velocity lane, under the Piano roll's grid."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Velocity)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| played_harder(now),
                    done: None,
                    open: &[Target::Spot(Spot::RollGrid)],
                },
            },
            Step {
                heading: "Turn the chorus up",
                text: "Volume automation lifts a whole track. In Arrange, click the \
                       automation button right of the Piano track's name and pick Volume lane. \
                       In the lane that opens, click a point low at bar 1 and a higher one at \
                       bar 3: the line turns the track up into the chorus."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Lanes)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| built_up(now),
                    done: None,
                    open: &[Target::Spot(Spot::Arrange)],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your song build into its chorus.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(built_up(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A chorus lifts when it's louder than the verse. Raise its notes' \
                       velocity in the Piano roll's velocity lane, or draw a track's volume up \
                       with automation in Arrange."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn a_whole_song() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "A whole song",
        about: "Write a song of 16 bars, two sections and four roles",
        song: || {
            band(
                16,
                &[
                    ("Drums", &start::DRUMS, &KIT, Vec::new()),
                    ("Chords", &start::PIANO, &PIANO, Vec::new()),
                    ("Bass", &start::BASS, &BASS, Vec::new()),
                    ("Melody", &start::FLUTE, &FLUTE, Vec::new()),
                ],
            )
        },
        slug: "a-whole-song",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "Your own song",
                text: "Time for a whole song of your own, with all you've learnt. The \
                       checklist: four roles, two sections that differ, and 16 bars or more. A \
                       tip: write a few bars, then copy them in Arrange (drag across the bars \
                       on every track and press Ctrl+D) and change the copy."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: Vec::new(),
                },
            },
            Step {
                heading: "1. Four roles",
                text: "Give each track its role: a beat on the Drums, chords on Chords, a low \
                       line on Bass and a tune on Melody. Click a track's lane in Arrange to \
                       select it."
                    .to_owned(),
                kind: Kind::Do {
                    target: None,
                    tab: None,
                    check: |now, _| four_roles(&now.project),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "2. Two sections",
                text: "Now make two sections, such as a verse and a chorus: two blocks of four \
                       bars whose chords or melody differ. Copy your bars on, then change the \
                       copy."
                    .to_owned(),
                kind: Kind::Do {
                    target: None,
                    tab: None,
                    check: |now, _| {
                        four_roles(&now.project)?;
                        two_sections(&now.project)
                    },
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "3. Sixteen bars",
                text: "Last, make the song 16 bars long or more: copy sections on in Arrange \
                       until every bar up to 16 holds music."
                    .to_owned(),
                kind: Kind::Do {
                    target: None,
                    tab: None,
                    check: |now, _| whole_song(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play your song",
                format!("Press {} to hear your whole song.", keys(Action::PlayStop)),
                |now, base| redone(whole_song(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: format!(
                    "You've written a whole song: four roles, two sections and 16 bars. That's \
                     all of Songwriting. Press {} to save it as a song of your own, and keep \
                     writing.",
                    keys(Action::Save)
                ),
                kind: Kind::Recap,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_and_songs_say_what_their_checks_want() {
        // Lesson 12's voicings and 14's progression are the chords named.
        let names: Vec<String> = (BUILT.iter())
            .map(|keys| chord_of(keys).unwrap().name(Some(C_MAJOR)))
            .collect();
        assert_eq!(names, ["C", "F/C", "G/D", "Am/C"]);
        assert_eq!(progression(&chords(&SMOOTH), C_MAJOR, &POP), Ok(()));
        assert_eq!(progression(&chords(&LEAPING), C_MAJOR, &POP), Ok(()));
        assert_eq!(progression(&chords(&LOW_CHORDS), C_MAJOR, &POP), Ok(()));
        // Lesson 16's examples: the fitting one's strong beats are all chord notes, the
        // other's none.
        let strong = |fits| {
            let song = over_chords(fits);
            let notes = song.tracks()[0].notes();
            let (low, high): (Vec<Note>, Vec<Note>) = notes.iter().partition(|n| n.key < C4);
            (0..8)
                .filter(|i| {
                    let tick = i * 2 * PPQ;
                    let key = high.iter().find(|n| n.start == tick).unwrap().key;
                    let chord = chord_of(&sounding(&low, tick)).unwrap();
                    chord.tones().any(|pc| pc == theory::pitch_class(key))
                })
                .count()
        };
        assert_eq!(strong(true), 8);
        assert_eq!(strong(false), 0);
        // Lesson 11's tune is in A major, and lowered, in A minor ending on A.
        assert!(MAJOR_TUNE.iter().all(|&(key, _)| A_MAJOR.contains(key)));
        // Lesson 17's walking line keeps each root on its bar's first beat.
        assert!((0..4).all(|bar| WALKING[bar * 4] == ROOTS[bar]));
        // Lesson 18's fill example holds a fill; without it, the groove's one snare.
        let fill_hits = |song: &Project| {
            let notes = song.tracks()[0].notes();
            (notes.iter())
                .filter(|n| (BAR + 2 * PPQ..2 * BAR).contains(&n.start))
                .filter(|n| FILL_DRUMS.contains(&n.key))
                .count()
        };
        assert!(fill_hits(&into_the_next(true)) >= 3);
        assert_eq!(fill_hits(&into_the_next(false)), 1);
        // Lesson 20's song has rhythm and harmony and lacks bass and melody; 22's has none.
        let lessons = lessons();
        let song = |name: &str| (lessons.iter().find(|l| l.name == name).unwrap().song)();
        assert_eq!(roles(&song("Who plays what")), [true, true, false, false]);
        assert_eq!(roles(&song("A whole song")), [false; 4]);
        // A line of four, two from C4 up and two below, is no melody: half isn't most.
        // The piano plays all four (the flute starts at C4).
        let half = tune(&[(B3, Q), (A3, Q), (E4, Q), (G4, Q)]);
        let half = band(1, &[("Piano", &start::PIANO, &PIANO, half)]);
        assert_eq!(roles(&half), [false; 4]);
        let most = tune(&[(B3, Q), (E4, Q), (F4, Q), (G4, Q)]);
        let most = band(1, &[("Piano", &start::PIANO, &PIANO, most)]);
        assert_eq!(roles(&most), [false, false, false, true]);
        assert!(sixteen_bars(&song("A whole song")).is_err());
        // A note held across every bar line fills all 16 bars; cut to 12, the song is short.
        let held = |bars: u32| {
            let note = Note::new(0, bars * BAR, C4);
            band(bars, &[("Piano", &start::PIANO, &PIANO, vec![note])])
        };
        assert_eq!(sixteen_bars(&held(16)), Ok(()));
        assert_eq!(
            sixteen_bars(&held(12)).unwrap_err(),
            "The song is 12 bars long. Set Length, at the top of the window, to 16 bars or more."
        );
        assert_eq!(
            bar_spans(&[2, 3, 6, 8, 9, 10]),
            "bars 3 and 4, 7, and 9 to 11"
        );
        assert!(two_sections(&song("A whole song")).is_err());
        // In 3/4, four bars are twelve beats: a tune of twelve copied on unchanged is one
        // section, and with two notes changed, two.
        let first = [C4, D4, E4, F4, G4, A4, B4, C5, D5, E5, F5, C4];
        let tune_of = |copy: [u8; 12]| {
            let notes = beats(&[first, copy].concat());
            let mut song = band(6, &[("Piano", &start::PIANO, &PIANO, notes)]);
            let three_four = synth_core::song::TimeSignature { beats: 3, unit: 4 };
            assert!(song.set_time_signature(0, three_four));
            assert_eq!(song.length(), 24 * PPQ);
            song
        };
        assert!(two_sections(&tune_of(first)).is_err());
        let changed = [E4, G4, E4, F4, G4, A4, B4, C5, D5, E5, F5, C4];
        assert_eq!(two_sections(&tune_of(changed)), Ok(()));
    }
}
