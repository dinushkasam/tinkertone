//! Hints (beta design §6.6): the Piano roll rings a note outside the song's key, and a note
//! a semitone from one another track holds, on a strong beat. They point things out and
//! forbid nothing; each can be dismissed for the song ([`Project::dismiss_hint`]).
//!
//! - *The key* is the chord helper's at the note's bar ([`piano_roll::helper_key`]): the
//!   song's Scale there, or the key guessed from the notes between the scale changes either
//!   side. With neither, no note is outside it.
//! - *Passing notes* aren't marked: a note no longer than a beat, not on a strong beat, with
//!   an in-key note a step (one or two semitones) from it among the notes starting just
//!   before it and among those starting just after it.
//! - *Blue notes* aren't marked: the flat third, fifth or seventh above the tonic of a key
//!   with a major third, once the song plays at least two of the three in that key's
//!   stretch.
//! - *Strong beats* are a bar's first beat, and its middle one in a bar of four, six, eight
//!   or more beats (4/4's third, 6/8's fourth), in that bar's time signature.
//! - Only notes that sound at their pitch count ([`theory::is_pitched`]), so drums never
//!   have hints nor cause them.

use synth_core::instrument::Instrument;
use synth_core::meter::Meter;
use synth_core::song::{Hint, Note, Project, Scale};
use synth_core::theory;

use crate::tracks;
use crate::widgets::piano_roll;

/// The flat third, fifth and seventh, in semitones above the tonic.
const BLUE: [u8; 3] = [3, 6, 10];

/// A hint on one of the shown track's notes.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteHint {
    pub note: Note,
    pub hint: Hint,
    /// What it is about, in a few words: "F# outside the key", "E against F".
    pub name: String,
    /// What the note's tooltip says.
    pub text: String,
}

/// The hints on track `track`'s notes, in their order, but those the song has dismissed.
pub fn find(project: &Project, track: usize) -> Vec<NoteHint> {
    let Some(shown) = project.tracks().get(track) else {
        return Vec::new();
    };
    let meter = project.meter();
    // Each stretch between scale changes: its first bar, its key and whether it's a blues.
    let stretches: Vec<_> = (project.scales().changes())
        .map(|change| {
            let key = piano_roll::helper_key(project, change.bar);
            let blues = key.is_some_and(|(scale, _)| blues(project, scale, change.bar));
            (change.bar, key, blues)
        })
        .collect();
    let notes = shown.notes();
    let wanted = |hint| !project.dismissed_hints().contains(&hint);
    let mut hints = Vec::new();
    for (i, note) in notes.iter().enumerate() {
        if !theory::is_pitched(&shown.instrument, note) {
            continue;
        }
        let bar = meter.bar(note.start);
        let (_, key, blues) = stretches[stretches.partition_point(|s| s.0 <= bar) - 1];
        let spelt = |pc: u8| theory::spell(pc, key.map(|(scale, _)| scale));
        let pc = theory::pitch_class(note.key);
        if let Some((scale, guessed)) = key
            && !scale.contains(note.key)
            && wanted(Hint::OutOfKey(pc))
            && !(blues && BLUE.contains(&theory::interval(scale.root, pc)))
            && !passing(notes, i, scale, meter, &shown.instrument)
        {
            let seem = if guessed {
                ", the key your notes seem to be in"
            } else {
                ""
            };
            hints.push(NoteHint {
                note: *note,
                hint: Hint::OutOfKey(pc),
                name: format!("{} outside the key", spelt(pc)),
                text: format!(
                    "{} isn't in {}{seem}. That's fine if you meant it.",
                    spelt(pc),
                    theory::key_name(scale)
                ),
            });
        }
        if !strong(meter, note.start) {
            continue;
        }
        // shortcut: every other track's notes are scanned for each strong-beat note; index
        // them by start if songs of many thousand notes slow the Piano roll.
        for (j, other) in project.tracks().iter().enumerate() {
            let held = (other.notes().iter()).filter(|m| {
                j != track
                    && m.start <= note.start
                    && note.start < m.end()
                    && matches!(m.key.abs_diff(note.key), 1 | 13)
                    && theory::is_pitched(&other.instrument, m)
            });
            for m in held {
                let theirs = theory::pitch_class(m.key);
                let lower = if theory::interval(pc, theirs) == 1 {
                    pc
                } else {
                    theirs
                };
                let hint = Hint::Clash(lower);
                if !wanted(hint)
                    || hints
                        .iter()
                        .any(|h: &NoteHint| h.note == *note && h.hint == hint)
                {
                    continue;
                }
                let apart = if m.key.abs_diff(note.key) == 1 {
                    "a semitone (one key) apart"
                } else {
                    "an octave and a semitone apart"
                };
                hints.push(NoteHint {
                    note: *note,
                    hint,
                    name: format!("{} against {}", spelt(lower), spelt((lower + 1) % 12)),
                    text: format!(
                        "{} clashes with {} in {}: {apart}, on a strong beat of the bar. \
                         That's fine if you meant it.",
                        spelt(pc),
                        spelt(theirs),
                        tracks::name_stand_in(&other.name, j).unwrap_or_else(|| other.name.clone())
                    ),
                });
            }
        }
    }
    hints
}

/// Whether a note starting at `tick` starts on a strong beat: its bar's first beat, or the
/// middle beat of a bar with an even number of beats, four or more.
fn strong(meter: &Meter, tick: u32) -> bool {
    let change = meter.at(tick);
    let signature = change.signature;
    let into = (tick - change.tick) % signature.bar();
    let even = signature.beats >= 4 && signature.beats.is_multiple_of(2);
    into == 0 || (even && into == signature.bar() / 2)
}

/// Whether `notes[i]` passes between notes of `scale`: no longer than a beat, off the strong
/// beats, with an in-key note a step from it among the notes starting just before it and
/// among those starting just after it.
fn passing(notes: &[Note], i: usize, scale: Scale, meter: &Meter, instrument: &Instrument) -> bool {
    let note = notes[i];
    if note.len > meter.at(note.start).signature.beat() || strong(meter, note.start) {
        return false;
    }
    let before = notes[..i]
        .iter()
        .rev()
        .map(|n| n.start)
        .find(|&s| s < note.start);
    let after = notes[i + 1..]
        .iter()
        .map(|n| n.start)
        .find(|&s| s > note.start);
    let step_at = |start: u32| {
        notes.iter().any(|n| {
            n.start == start
                && scale.contains(n.key)
                && (1..=2).contains(&n.key.abs_diff(note.key))
                && theory::is_pitched(instrument, n)
        })
    };
    before.is_some_and(step_at) && after.is_some_and(step_at)
}

/// Whether the song plays the blues in `scale` in the stretch between the scale changes
/// either side of bar `bar`: the scale has a major third, and the notes starting there hold
/// at least two of its flat third, fifth and seventh.
fn blues(project: &Project, scale: Scale, bar: u32) -> bool {
    if !scale.kind.degrees().contains(&4) {
        return false;
    }
    let stretch = project.scale_stretch(bar);
    let mut played = [false; 3];
    for track in project.tracks() {
        for note in track.notes() {
            let above = theory::interval(scale.root, theory::pitch_class(note.key));
            if let Some(at) = BLUE.iter().position(|&b| b == above)
                && stretch.contains(&note.start)
                && theory::is_pitched(&track.instrument, note)
            {
                played[at] = true;
            }
        }
    }
    played.into_iter().filter(|&p| p).count() >= 2
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use synth_core::instrument::{Category, Instrument};
    use synth_core::song::{BAR, PPQ, ScaleKind, TimeSignature, Track};

    use super::*;

    const C_MAJOR: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };

    /// A song in `scale` (none: guessed) with a track for each of `tracks`' notes.
    fn song(scale: Option<Scale>, tracks: &[&[Note]]) -> Project {
        let mut project = Project::default();
        assert!(project.set_scale(0, scale));
        for (i, notes) in tracks.iter().enumerate() {
            if i > 0 {
                let track = Track::new(format!("Track {}", i + 1), Instrument::init());
                project.add_track(track).unwrap();
            }
            for &note in *notes {
                project.track_mut(i).unwrap().add_note(note).unwrap();
            }
        }
        project
    }

    /// The texts of track `track`'s hints, with the notes they are on.
    fn texts(project: &Project, track: usize) -> Vec<(Note, String)> {
        let found = find(project, track);
        found.into_iter().map(|h| (h.note, h.text)).collect()
    }

    #[test]
    fn a_note_outside_the_key_has_a_hint_but_a_passing_note_has_none() {
        // C, then F# on beat 1 of bar 2.
        let f_sharp = Note::new(BAR, PPQ, 66);
        let p = song(Some(C_MAJOR), &[&[Note::new(0, PPQ, 60), f_sharp]]);
        let hint = "F# isn't in C major. That's fine if you meant it.";
        assert_eq!(texts(&p, 0), [(f_sharp, hint.to_owned())]);
        assert_eq!(find(&p, 0)[0].hint, Hint::OutOfKey(6));

        // D, D#, E: an eighth on the second beat between steps either side passes.
        let d_sharp = Note::new(PPQ, PPQ / 2, 63);
        let passing = [Note::new(0, PPQ, 62), d_sharp, Note::new(2 * PPQ, PPQ, 64)];
        assert_eq!(texts(&song(Some(C_MAJOR), &[&passing]), 0), []);
        // So does one between two notes on the same side (D, C#, D), one beat long.
        let neighbour = [
            Note::new(0, PPQ, 62),
            Note::new(PPQ, PPQ, 61),
            Note::new(2 * PPQ, PPQ, 62),
        ];
        assert_eq!(texts(&song(Some(C_MAJOR), &[&neighbour]), 0), []);
        // Longer than a beat, on a strong beat, without a note after it, or three
        // semitones from one, it doesn't pass.
        let marked = |notes: &[Note]| find(&song(Some(C_MAJOR), &[notes]), 0).len();
        let mut long = passing;
        long[1].len = PPQ + 1;
        assert_eq!(marked(&long), 1, "longer than a beat");
        let strong = [
            Note::new(PPQ, PPQ, 62),
            Note::new(2 * PPQ, PPQ / 2, 63),
            Note::new(3 * PPQ, PPQ, 64),
        ];
        assert_eq!(marked(&strong), 1, "on beat 3 of 4/4");
        assert_eq!(marked(&passing[..2]), 1, "nothing after it");
        let mut leap = passing;
        leap[2].key = 60;
        assert_eq!(marked(&leap), 1, "C is three semitones from D#");

        // Without a scale, the key is the one the notes seem to be in; dismissed, no hint.
        // C major up the keys in eighths, a short F# (an eighth, on bar 2's first beat), a
        // long F, then home to C.
        let mut tune: Vec<Note> = (0..)
            .zip([60, 62, 64, 65, 67, 69, 71])
            .map(|(i, key)| Note::new(i * PPQ / 2, PPQ / 2, key))
            .collect();
        let short = Note::new(BAR, PPQ / 2, 66);
        let (f, home) = (
            Note::new(BAR + PPQ, 2 * PPQ, 65),
            Note::new(2 * BAR, BAR, 60),
        );
        tune.extend([short, f, home]);
        let mut p = song(None, &[&tune]);
        let guess = theory::song_key(&p, 0).unwrap().scale;
        assert!(!guess.contains(66), "{guess}");
        let seem = format!(
            "F# isn't in {}, the key your notes seem to be in. That's fine if you meant it.",
            theory::key_name(guess)
        );
        assert_eq!(texts(&p, 0), [(short, seem)]);
        assert!(p.dismiss_hint(Hint::OutOfKey(6)));
        assert_eq!(texts(&p, 0), []);
    }

    #[test]
    fn blue_notes_over_a_major_key_in_a_blues_have_no_hint() {
        // Eb and Bb over C major: the flat third and seventh, so a blues.
        let (e_flat, b_flat) = (Note::new(0, PPQ, 63), Note::new(BAR, PPQ, 70));
        let p = song(Some(C_MAJOR), &[&[e_flat, b_flat]]);
        assert_eq!(texts(&p, 0), []);
        // On another track, the second still makes the blues.
        assert_eq!(texts(&song(Some(C_MAJOR), &[&[e_flat], &[b_flat]]), 0), []);
        // One of them alone isn't one.
        let p = song(Some(C_MAJOR), &[&[e_flat]]);
        assert_eq!(find(&p, 0).len(), 1);
        // Over a key without a major third (A minor, holding the flat third and seventh, C
        // and G), the flat fifth is marked.
        let a_minor = Scale {
            root: 9,
            kind: ScaleKind::Minor,
        };
        let d_sharp = Note::new(0, PPQ, 63);
        let tones = [
            d_sharp,
            Note::new(BAR, PPQ, 60),
            Note::new(2 * BAR, PPQ, 67),
        ];
        let p = song(Some(a_minor), &[&tones]);
        assert_eq!(find(&p, 0).len(), 1);
        assert_eq!(find(&p, 0)[0].note, d_sharp);
    }

    #[test]
    fn a_note_is_judged_by_the_key_of_its_bar() {
        // F# in bar 1, in C major, and in bar 3, after a change to D major; F in bar 4.
        let early = Note::new(0, PPQ, 66);
        let late = Note::new(2 * BAR, PPQ, 66);
        let f = Note::new(3 * BAR, PPQ, 65);
        let mut p = song(Some(C_MAJOR), &[&[early, late, f]]);
        let d_major = Scale { root: 2, ..C_MAJOR };
        assert!(p.set_scale(2, Some(d_major)));
        let marked = |p: &Project| -> Vec<(Note, Hint)> {
            find(p, 0).into_iter().map(|h| (h.note, h.hint)).collect()
        };
        assert_eq!(
            marked(&p),
            [(early, Hint::OutOfKey(6)), (f, Hint::OutOfKey(5))]
        );
        // Eb and Bb over C major make a blues only in one stretch: a change, though to C
        // major again, between them leaves both marked.
        let (e_flat, b_flat) = (Note::new(0, PPQ, 63), Note::new(2 * BAR, PPQ, 70));
        let mut p = song(Some(C_MAJOR), &[&[e_flat, b_flat]]);
        assert!(p.set_scale(2, Some(C_MAJOR)));
        assert_eq!(
            marked(&p),
            [(e_flat, Hint::OutOfKey(3)), (b_flat, Hint::OutOfKey(10))]
        );
    }

    #[test]
    fn a_note_a_semitone_from_another_tracks_on_a_strong_beat_clashes() {
        // E and F, both in C major, together on bar 1's first beat.
        let e = Note::new(0, PPQ, 64);
        let mut p = song(Some(C_MAJOR), &[&[e], &[Note::new(0, PPQ, 65)]]);
        let semitone = "E clashes with F in Track 2: a semitone (one key) apart, on a strong \
                        beat of the bar. That's fine if you meant it.";
        assert_eq!(texts(&p, 0), [(e, semitone.to_owned())]);
        assert_eq!(find(&p, 0)[0].hint, Hint::Clash(4));
        assert_eq!(find(&p, 0)[0].name, "E against F");
        // The other track goes by its name, or with none (spaces only), by its stand-in.
        p.track_mut(1).unwrap().name = "Bass".into();
        assert!(
            find(&p, 0)[0]
                .text
                .starts_with("E clashes with F in Bass: ")
        );
        p.track_mut(1).unwrap().name = "  ".into();
        assert_eq!(
            texts(&p, 0),
            [(e, semitone.to_owned())],
            "Track 2 stands in"
        );
        let clashes = |p: &Project| find(p, 0).len();

        // An octave and a semitone (B3 under C4), held over from before the beat.
        let c = Note::new(BAR, PPQ, 60);
        p.track_mut(0).unwrap().add_note(c).unwrap();
        let b = Note::new(BAR - PPQ, 2 * PPQ, 47);
        p.track_mut(1).unwrap().add_note(b).unwrap();
        let ninth = "C clashes with B in Track 2: an octave and a semitone apart, on a strong \
                     beat of the bar. That's fine if you meant it.";
        assert_eq!(texts(&p, 0)[1], (c, ninth.to_owned()));
        assert_eq!(find(&p, 0)[1].hint, Hint::Clash(11));
        assert_eq!(
            find(&p, 1).len(),
            1,
            "the F clashes; the B started off the beat"
        );

        // Strong beats: 4/4's third beat, but not its second; 6/8's fourth, but not 3/4's
        // third.
        let at = |sig: TimeSignature, tick: u32| {
            let mut p = song(
                Some(C_MAJOR),
                &[
                    &[Note::new(tick, PPQ / 2, 64)],
                    &[Note::new(tick, PPQ / 2, 65)],
                ],
            );
            assert!(p.set_time_signature(0, sig));
            clashes(&p)
        };
        let four = TimeSignature::FOUR_FOUR;
        let three = TimeSignature { beats: 3, unit: 4 };
        let six = TimeSignature { beats: 6, unit: 8 };
        assert_eq!(at(four, 2 * PPQ), 1, "4/4 beat 3");
        assert_eq!(at(four, PPQ), 0, "4/4 beat 2");
        assert_eq!(at(four, PPQ / 4), 0, "off the beat");
        assert_eq!(at(six, 3 * PPQ / 2), 1, "6/8 beat 4");
        assert_eq!(at(three, 2 * PPQ), 0, "3/4 beat 3");
        assert_eq!(at(three, 3 * PPQ), 1, "3/4's next bar");
        let two = TimeSignature { beats: 2, unit: 4 };
        assert_eq!(
            at(two, PPQ),
            0,
            "2/4 beat 2: a bar of two has no middle beat"
        );

        // Drums neither clash nor are clashed with; a dismissed clash isn't marked.
        let mut p = song(Some(C_MAJOR), &[&[e], &[Note::new(0, PPQ, 65)]]);
        let mut kit = Instrument::init();
        kit.category = Category::Drums;
        p.track_mut(1).unwrap().instrument = Arc::new(kit.clone());
        assert_eq!(clashes(&p), 0);
        p.track_mut(1).unwrap().instrument = Arc::new(Instrument::init());
        p.track_mut(0).unwrap().instrument = Arc::new(kit);
        assert_eq!(clashes(&p), 0);
        p.track_mut(0).unwrap().instrument = Arc::new(Instrument::init());
        assert_eq!(clashes(&p), 1);
        assert!(p.dismiss_hint(Hint::Clash(4)));
        assert_eq!(clashes(&p), 0);
    }
}
