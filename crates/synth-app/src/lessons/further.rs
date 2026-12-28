//! Tier 4, Further (v0.5 design §5): lessons that go on from Songwriting, on its song
//! builders and checks. Seventh chords, the dominant seventh and ii–V–I place chords from
//! the chord strip with its Sevenths switch on; Inversions and the bass moves a bass line
//! under Smooth chords' I–V–vi–IV. Dorian, and Mixolydian and Lydian, turn a tune into a
//! mode from the Scale menu; The lift and Pivot chords change key at a bar, in Arrange's
//! Scale row. Every check reads chords and scales through the theory core and the song.

use std::borrow::Cow;

use synth_core::song::{BAR, Note, PPQ, Project, Scale, ScaleKind};
use synth_core::theory::{self, Chord};

use super::first_music::{
    BASS, C_MAJOR, H, PIANO, Q, Said, W, notes_of, piano, play, play_step, redone, rows, shown,
    tune,
};
use super::songwriting::{
    SMOOTH, at, band, bar_chord, built, chord_of, chord_on, chords, in_key, list, no_chord_under,
    progression, select, sounding, tones,
};
use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::start;
use crate::tours::{Seen, Spot, Target, keys};
use crate::widgets::canvas::note_name;

pub(super) const CHAPTER: &str = "Further";

const F2: u8 = 41;
const B2: u8 = 47;
const G2: u8 = 43;
const A2: u8 = 45;
const C3: u8 = 48;
const D3: u8 = 50;
const E3: u8 = 52;
const F3: u8 = 53;
const G3: u8 = 55;
const B3: u8 = 59;
const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const FS4: u8 = 66;
const G4: u8 = 67;
const A4: u8 = 69;
const BB4: u8 = 70;
const B4: u8 = 71;
const C5: u8 = 72;
const D5: u8 = 74;

/// The tier's lessons, in order.
pub fn lessons() -> Vec<Lesson> {
    vec![
        seventh_chords(),
        the_dominant_seventh(),
        ii_v_i(),
        inversions_and_the_bass(),
        dorian_lesson(),
        mixolydian_and_lydian(),
        the_lift_up_a_key(),
        pivot_chords(),
    ]
}

// ---------------------------------------------------------------------------------------
// Songs

/// Chords a bar long each, from bar 1, each the keys held together.
fn held(bars: &[&[u8]]) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar, keys) in (0..).zip(bars) {
        notes.extend(keys.iter().map(|&key| Note::new(bar * BAR, BAR, key)));
    }
    notes
}

/// The Grand piano holding each of `bars` together for a bar, one after another.
fn piano_chords(bars: &[&[u8]]) -> Project {
    piano(bars.len() as u32, held(bars))
}

/// ii7–V7–Imaj7 in C major moved `by` semitones, a bar each: each root low, and the
/// chord's other notes close together above it.
fn ii_v_i_in(by: i8) -> Project {
    let ii_v_i: [[u8; 4]; 3] = [[D3, F4, A4, C5], [G2, F4, B4, D5], [C3, E4, G4, B4]];
    let moved = ii_v_i.map(|keys| keys.map(|k| k.saturating_add_signed(by)));
    let bars: Vec<&[u8]> = moved.iter().map(|keys| keys.as_slice()).collect();
    piano_chords(&bars)
}

/// The same ii–V–I as plain triads, root low: Dm, G and C.
fn ii_v_i_triads() -> Project {
    piano_chords(&[&[D3, D4, F4, A4], &[G2, D4, G4, B4], &[C3, C4, E4, G4]])
}

/// I–V–vi–IV moving little, as Smooth chords leaves it, over the bass line `bass`, each
/// note a key and a length in 16ths.
fn over_bass(bass: &[(u8, u32)]) -> Project {
    let mut notes = chords(&SMOOTH);
    notes.extend(tune(bass));
    piano(4, notes)
}

/// Lesson 43's G7 and the chords it goes to, each root low: C, and Am.
const G7: [u8; 4] = [G2, B3, D4, F4];
const C: [u8; 4] = [C3, C4, E4, G4];
const AM: [u8; 4] = [A2, C4, E4, A4];

/// Lesson 45's walking line under I–V–vi–IV, a bar a note: C, then G/D, Am/E and F.
const WALKING: [(u8, u32); 4] = [(C3, W), (D3, W), (E3, W), (F3, W)];

/// Lesson 45's pedal: C held under all four bars.
const PEDAL: [(u8, u32); 1] = [(C3, 4 * W)];

// ---------------------------------------------------------------------------------------
// The checks

/// Lesson 42's goal: Cmaj7, Dm7 and G7 placed. With the strip on triads, switching
/// Sevenths on is the way to the rest.
fn three_sevenths(now: &Seen) -> Said {
    let want = ["Imaj7", "ii7", "V7"].map(|n| chord_on(n, C_MAJOR));
    built(shown(now), &want, C_MAJOR, "place").map_err(|said| match now.sevenths {
        true => said,
        false => "The chord strip shows triads now. Click Sevenths, beside the key, to show \
                  its seventh chords again."
            .into(),
    })
}

/// Lesson 43's tritone let go: F and B held together, then, later, the E a semitone under
/// that F and the C a semitone over that B held together, in any octaves, with that F and
/// B let go: E and C added to a tritone still held haven't resolved it until the last of
/// the two is let go, which starts no note, so the keys held now count too.
fn tritone_let_go(now: &Seen, base: &Seen) -> Said {
    let heard: Vec<Vec<u8>> = now.heard.together(base.played()).collect();
    // The latest F and B sounding together, with the keys they go to: down from F, up
    // from B.
    let mut wanted = None;
    for keys in &heard {
        if let Some((f, b, e, c)) = wanted
            && keys.contains(&e)
            && keys.contains(&c)
            && !keys.contains(&f)
            && !keys.contains(&b)
        {
            return Ok(());
        }
        let f = keys.iter().find(|&&k| theory::pitch_class(k) == 5);
        let b = keys.iter().find(|&&k| theory::pitch_class(k) == 11);
        if let (Some(&f), Some(&b)) = (f, b) {
            wanted = Some((f, b, f - 1, b + 1));
        }
    }
    let held: Vec<u8> = now.heard.held().collect();
    if let Some((f, b, e, c)) = wanted
        && held.contains(&e)
        && held.contains(&c)
        && !held.contains(&f)
        && !held.contains(&b)
    {
        return Ok(());
    }
    match wanted {
        None => Err("Hold F and B down together: F and J on your computer keyboard.".into()),
        Some((_, _, e, c)) => {
            // The computer keyboard's keys, where it plays them.
            let keys = if (e, c) == (E4, C5) { ": D and K" } else { "" };
            Err(format!(
                "Now let them go, then hold {} and {} together{keys}.",
                note_name(e),
                note_name(c)
            )
            .into())
        }
    }
}

/// Lesson 43's goal: I–IV–V7–I, a bar each.
fn cadence(now: &Seen) -> Said {
    progression(shown(now), C_MAJOR, &["I", "IV", "V7", "I"])
}

/// Lesson 44's goal: ii7–V7–Imaj7, a bar each.
fn two_five_one(now: &Seen) -> Said {
    progression(shown(now), C_MAJOR, &["ii7", "V7", "Imaj7"])
}

/// The bass of each of bars 1 to 4 in lesson 45's song: track 0's lowest note sounding as
/// the bar starts, a note held over from the bar before included, under all of the Chords
/// track's notes sounding then, and a note of the chord they make. A note must start there
/// too, so the line moves on each bar.
fn basses(now: &Seen) -> Result<Vec<u8>, Cow<'static, str>> {
    let (bass, chords) = (notes_of(now, 0), notes_of(now, 1));
    if bass.is_empty() && now.selected != 0 {
        return Err(select("Bass", "first"));
    }
    let mut found = Vec::new();
    for bar in 0..4 {
        let (tick, n) = (bar * BAR, bar + 1);
        let under = sounding(chords, tick);
        let Some(chord) = chord_of(&under) else {
            return Err(no_chord_under(&under, &format!("bar {n}")));
        };
        let name = Chord {
            inversion: 0,
            ..chord
        }
        .name(Some(C_MAJOR));
        let notes = tones(chord, C_MAJOR);
        let started = bass.iter().any(|note| note.start == tick);
        let Some(&key) = sounding(bass, tick).first().filter(|_| started) else {
            return Err(format!(
                "Bar {n} needs a bass note at its very start: one of {name}'s notes, {notes}."
            )
            .into());
        };
        under_the_chords(key, &under, n)?;
        if !chord.tones().any(|pc| pc == theory::pitch_class(key)) {
            return Err(format!(
                "Bar {n}'s bass note, {}, isn't in {name}. Try one of its notes: {notes}.",
                note_name(key)
            )
            .into());
        }
        found.push(key);
    }
    Ok(found)
}

/// Whether bar `n`'s bass note `key` is under `chords`, the keys sounding over it, lowest
/// first; or what to try.
fn under_the_chords(key: u8, chords: &[u8], n: u32) -> Said {
    match chords.first() {
        Some(&lowest) if key >= lowest => Err(format!(
            "Bar {n}'s bass note, {}, isn't under the chords. Write it below {}.",
            note_name(key),
            note_name(lowest)
        )
        .into()),
        _ => Ok(()),
    }
}

/// Lesson 45's walking line: a bass note starting each of bars 1 to 4 under the chords,
/// each a note of its bar's chord, and each a step (1 or 2 semitones) from the one before.
fn walking(now: &Seen) -> Said {
    let basses = basses(now)?;
    for (bar, pair) in (1..).zip(basses.windows(2)) {
        let (from, to) = (pair[0], pair[1]);
        let said = match from.abs_diff(to) {
            1 | 2 => continue,
            0 => format!(
                "From bar {bar} to bar {}, the bass stays on {}. Walk it a step: one or two \
                 semitones.",
                bar + 1,
                note_name(from)
            ),
            far => format!(
                "From bar {bar} to bar {}, the bass moves from {} to {}: {far} semitones. Walk \
                 it a step: one or two semitones.",
                bar + 1,
                note_name(from),
                note_name(to)
            ),
        };
        return Err(said.into());
    }
    Ok(())
}

/// Lesson 45's pedal: one bass note, held or played again, sounding under the chords as
/// each of bars 1 to 4 starts.
fn pedal(now: &Seen) -> Said {
    let (bass, chords) = (notes_of(now, 0), notes_of(now, 1));
    if bass.is_empty() && now.selected != 0 {
        return Err(select("Bass", "first"));
    }
    let mut first: Option<(u8, u32)> = None;
    for bar in 0..4 {
        let (tick, n) = (bar * BAR, bar + 1);
        let Some(&key) = sounding(bass, tick).first() else {
            return Err(format!(
                "Nothing in the bass sounds as bar {n} starts. A pedal sounds under every \
                 bar: hold one note on, or play it again in each bar."
            )
            .into());
        };
        under_the_chords(key, &sounding(chords, tick), n)?;
        match first {
            None => first = Some((key, n)),
            Some((pedal, at)) if pedal != key => {
                return Err(format!(
                    "The bass moves from {} in bar {at} to {} in bar {n}. A pedal keeps one \
                     note: move it to {}.",
                    note_name(pedal),
                    note_name(key),
                    note_name(pedal)
                )
                .into());
            }
            Some(_) => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------
// Lessons 46 to 49: modes and key changes

const D_MINOR: Scale = Scale {
    root: 2,
    kind: ScaleKind::Minor,
};
const D_DORIAN: Scale = Scale {
    root: 2,
    kind: ScaleKind::Dorian,
};
const C_MIXOLYDIAN: Scale = Scale {
    root: 0,
    kind: ScaleKind::Mixolydian,
};
const C_LYDIAN: Scale = Scale {
    root: 0,
    kind: ScaleKind::Lydian,
};
const D_MAJOR: Scale = Scale {
    root: 2,
    kind: ScaleKind::Major,
};
const G_MAJOR: Scale = Scale {
    root: 7,
    kind: ScaleKind::Major,
};

/// Lesson 46's tune in D minor, a quarter note each; in D Dorian its two Bbs are Bs.
const MINOR_TUNE: [u8; 8] = [D4, F4, A4, BB4, C5, BB4, A4, D4];
/// Lesson 47's tune in C major, a quarter note each; C Mixolydian lowers its B to Bb, and
/// C Lydian raises its F to F#.
const MAJOR_TUNE: [u8; 8] = [C4, E4, G4, B4, A4, F4, E4, C4];
/// Lesson 48's chorus: a melody over C, then G, a bar each.
const CHORUS: [(u8, u32); 7] = [
    (E4, Q),
    (G4, Q),
    (A4, Q),
    (G4, Q),
    (F4, Q),
    (E4, Q),
    (D4, H),
];
const CHORUS_CHORDS: [[u8; 3]; 2] = [[C3, E3, G3], [B2, D3, G3]];
/// Lesson 49's chords, each moving little to the next: C, Am, Em, F, D and G.
const PIVOT_C: [u8; 3] = [C4, E4, G4];
const PIVOT_AM: [u8; 3] = [C4, E4, A4];
const PIVOT_EM: [u8; 3] = [B3, E4, G4];
const PIVOT_G: [u8; 3] = [B3, D4, G4];
const PIVOT_F: [u8; 3] = [C4, F4, A4];
const PIVOT_D: [u8; 3] = [D4, FS4, A4];
const PIVOT_G_HIGH: [u8; 3] = [D4, G4, B4];

/// The scales of a mode: from `tonic`, up to the octave, a quarter note each.
fn going_up(tonic: u8, kind: ScaleKind) -> Project {
    let mut keys: Vec<u8> = kind.degrees().iter().map(|d| tonic + d).collect();
    keys.push(tonic + 12);
    piano(2, tune(&keys.iter().map(|&k| (k, Q)).collect::<Vec<_>>()))
}

/// `keys` a quarter note each, from bar 1, each one `scale` lacks moved a semitone `way`.
fn tune_in(keys: &[u8], scale: Scale, way: i16) -> Vec<Note> {
    let notes: Vec<(u8, u32)> = (keys.iter())
        .map(|&k| match scale.contains(k) {
            true => (k, Q),
            false => (k.saturating_add_signed(way as i8), Q),
        })
        .collect();
    tune(&notes)
}

/// Lesson 48's chorus on the piano, its melody over its chords, then again `by`
/// semitones higher.
fn lift(by: u8) -> Project {
    let mut once = tune(&CHORUS);
    once.extend(chords(&CHORUS_CHORDS));
    let again = once.iter().map(|n| Note {
        start: n.start + 2 * BAR,
        key: n.key + by,
        ..*n
    });
    let notes: Vec<Note> = once.iter().copied().chain(again).collect();
    piano(4, notes)
}

/// `key`'s name with its octave, spelt as `scale` spells it: "Bb4", "F#4".
fn named_in(key: u8, scale: Scale) -> String {
    let name = theory::spell(theory::pitch_class(key), Some(scale));
    let octave = i32::from(key / 12) - 1;
    // B# and Cb are written across the octave's edge from the keys they play.
    let octave = match (name.as_bytes()[0], key % 12) {
        (b'B', 0) => octave - 1,
        (b'C', 11) => octave + 1,
        _ => octave,
    };
    format!("{name}{octave}")
}

/// A scale's name, or "no scale".
fn scale_name(scale: Option<Scale>) -> String {
    scale.map_or_else(|| "no scale".to_owned(), |s| s.to_string())
}

/// Whether the song's scale is `scale`, picked from the Scale menu; or what to try.
fn picked(now: &Seen, scale: Scale) -> Said {
    match now.project.scale_at(0) {
        Some(s) if s == scale => Ok(()),
        other => Err(format!(
            "The scale is {}. Open Scale and pick {scale}.",
            scale_name(other)
        )
        .into()),
    }
}

/// Whether the song is still in `scale`, set in the step before, and the selected track's
/// notes are `want`, the tune the step's text asks for, made from `source` (in `from`) by
/// moving the notes it names; or what to try: Redo for the scale (only Undo could have
/// changed it here), Undo for a note gone or added, or the first note that isn't as
/// wanted, with the rows to move it.
fn moved_into(now: &Seen, scale: Scale, from: Scale, source: &[Note], want: &[Note]) -> Said {
    if now.project.scale_at(0) != Some(scale) {
        let redo = keys(Action::Redo);
        return Err(format!(
            "The scale went back to {}. Press {redo} to set {scale} again.",
            scale_name(now.project.scale_at(0))
        )
        .into());
    }
    let notes = shown(now);
    let undo = keys(Action::Undo);
    for (was, want) in source.iter().zip(want) {
        let Some(found) = (notes.iter()).find(|n| n.start == want.start && n.len == want.len)
        else {
            return Err(
                format!("A note of the tune is gone: press {undo} to bring it back.").into(),
            );
        };
        if found.key == want.key {
            continue;
        }
        let name = match found.key == was.key {
            true => named_in(found.key, from),
            false => named_in(found.key, scale),
        };
        let rows = rows(i16::from(want.key) - i16::from(found.key));
        let to = named_in(want.key, scale);
        let said = match (scale.contains(found.key), was.key == want.key) {
            (false, _) => format!("{name} isn't in {scale}. Move it {rows}, to {to}."),
            (true, true) => format!("{name} should stay {to}: move it {rows}."),
            (true, false) => format!(
                "{name} is in {scale}, but this step moves {} to {to}: move it {rows}.",
                named_in(was.key, from)
            ),
        };
        return Err(said.into());
    }
    if notes.len() > want.len() {
        return Err(format!("The tune has a note it didn't: press {undo} to take it out.").into());
    }
    Ok(())
}

/// Lesson 46's goal: D Dorian, the tune's Bbs raised to B.
fn dorian(now: &Seen) -> Said {
    let source = tune_in(&MINOR_TUNE, D_MINOR, 0);
    let want = tune_in(&MINOR_TUNE, D_DORIAN, 1);
    moved_into(now, D_DORIAN, D_MINOR, &source, &want)
}

/// Lesson 47's first goal: C Mixolydian, the tune's B lowered to Bb.
fn mixolydian(now: &Seen) -> Said {
    let source = tune_in(&MAJOR_TUNE, C_MAJOR, 0);
    let want = tune_in(&MAJOR_TUNE, C_MIXOLYDIAN, -1);
    moved_into(now, C_MIXOLYDIAN, C_MAJOR, &source, &want)
}

/// Lesson 47's goal: C Lydian picked, then the tune's Bb raised back to B and its F to F#.
fn lydian(now: &Seen) -> Said {
    picked(now, C_LYDIAN)?;
    let source = tune_in(&MAJOR_TUNE, C_MIXOLYDIAN, -1);
    let want = tune_in(&MAJOR_TUNE, C_LYDIAN, 1);
    moved_into(now, C_LYDIAN, C_MIXOLYDIAN, &source, &want)
}

/// Whether the song starts in C major and changes to `to` at bar `bar` (from 0) and
/// nowhere else; or what to try in Arrange's Scale row, `why` saying why `to`.
fn key_changed(now: &Seen, bar: u32, to: Scale, why: &str) -> Said {
    let n = bar + 1;
    let mut changes = now.project.scales().changes();
    let start = changes.next().and_then(|c| c.scale);
    if start != Some(C_MAJOR) {
        return Err(format!(
            "The song starts in {} now. Click the first marker in the Scale row and pick C \
             major again.",
            scale_name(start)
        )
        .into());
    }
    let changes: Vec<_> = changes.collect();
    if let Some(other) = changes.iter().find(|c| c.bar != bar) {
        let m = other.bar + 1;
        let said = match changes.iter().any(|c| c.bar == bar) {
            true => format!(
                "The scale changes at bar {m} too. Click its marker and pick Delete scale \
                 change."
            ),
            false => format!("The scale changes at bar {m}. Drag its marker to bar {n}."),
        };
        return Err(said.into());
    }
    let Some(change) = changes.first() else {
        return Err(format!(
            "From bar {n} the song is still in C major. In Arrange, double-click the Scale \
             row, under 4/4, at bar {n} to add a scale change there."
        )
        .into());
    };
    if change.scale != Some(to) {
        return Err(format!(
            "The scale from bar {n} is {}. Click its marker and pick {to}: {why}.",
            scale_name(change.scale)
        )
        .into());
    }
    Ok(())
}

/// Lesson 48's key change: D major from bar 3.
fn up_a_key(now: &Seen) -> Said {
    key_changed(now, 2, D_MAJOR, "the Chords track plays D major there")
}

/// Lesson 48's lift: the Melody track's chorus in bars 1 and 2 as it was, and in bars 3
/// and 4 the same notes, each a tone higher.
fn lifted(now: &Seen) -> Said {
    let undo = keys(Action::Undo);
    let melody = notes_of(now, 0);
    let (first, again): (Vec<Note>, Vec<Note>) = (melody.iter()).partition(|n| n.start < 2 * BAR);
    if first != tune(&CHORUS) {
        return Err(format!(
            "The first chorus, bars 1 and 2, changed. Press {undo} to put it back: only bars 3 \
             and 4 move up."
        )
        .into());
    }
    for note in &first {
        let start = note.start + 2 * BAR;
        let want = note.key + 2;
        let Some(found) = again.iter().find(|n| n.start == start && n.len == note.len) else {
            return Err(format!(
                "The note at {} is gone. Press {undo} to bring it back.",
                at(start)
            )
            .into());
        };
        if found.key != want {
            return Err(format!(
                "The note at {} is {}; a tone above {}'s {} is {}: move it {}.",
                at(start),
                named_in(found.key, C_MAJOR),
                at(note.start),
                named_in(note.key, C_MAJOR),
                named_in(want, D_MAJOR),
                rows(i16::from(want) - i16::from(found.key))
            )
            .into());
        }
    }
    if again.len() != first.len() {
        return Err(format!(
            "Bars 3 and 4 hold notes the first chorus doesn't. Press {undo} to take them out."
        )
        .into());
    }
    Ok(())
}

/// Lesson 48's goal: D major from bar 3, and the melody there a tone higher.
fn the_lift(now: &Seen) -> Said {
    up_a_key(now)?;
    lifted(now)
}

/// Lesson 49's pivot: a chord in bar 2 whose notes are all in both C major and G major,
/// with C, D and G still in bars 1, 3 and 4.
fn pivot(now: &Seen) -> Said {
    let notes = shown(now);
    let undo = keys(Action::Undo);
    for (bar, want) in [(0, PIVOT_C), (2, PIVOT_D), (3, PIVOT_G_HIGH)] {
        let want = chord_of(&want).expect("a chord");
        let has = bar_chord(notes, bar).and_then(|(_, c)| c);
        if !has.is_some_and(|c| (c.root, c.quality) == (want.root, want.quality)) {
            return Err(format!(
                "Bar {} should still hold {}. Press {undo} to bring it back.",
                bar + 1,
                want.name(Some(C_MAJOR))
            )
            .into());
        }
    }
    let suggest = "Place a chord both keys share: C, Em, G or Am.";
    let chord = match bar_chord(notes, 1) {
        None => {
            return Err(
                "Bar 2 has no chord yet. Place one both keys share, such as vi Am from the \
                 chord strip."
                    .into(),
            );
        }
        Some((keys, None)) => {
            return Err(format!(
                "Bar 2's notes, {}, make no chord yet. {suggest}",
                list(&keys.iter().map(|&k| note_name(k)).collect::<Vec<_>>())
            )
            .into());
        }
        Some((_, Some(chord))) => chord,
    };
    for key in [C_MAJOR, G_MAJOR] {
        if let Some(tone) = chord.tones().find(|&t| !key.contains(t)) {
            let plain = Chord {
                inversion: 0,
                ..chord
            };
            return Err(format!(
                "Bar 2 holds {}, whose {} isn't in {key}. {suggest}",
                plain.name(Some(C_MAJOR)),
                theory::spell(tone, Some(C_MAJOR))
            )
            .into());
        }
    }
    Ok(())
}

/// Lesson 49's key change: G major from the pivot's bar, bar 2.
fn into_g(now: &Seen) -> Said {
    key_changed(now, 1, G_MAJOR, "from the pivot on, the song is in G major")
}

/// Lesson 49's goal: the pivot, and the key changing at it.
fn pivoted(now: &Seen) -> Said {
    pivot(now)?;
    into_g(now)
}

// ---------------------------------------------------------------------------------------
// The lessons

/// The chord strip's view: C4 to C5 across four bars, new notes a bar long, the chord
/// helper's row shown.
const STRIP_VIEW: View = View {
    top: 72.5,
    bars: 4,
    note_len: BAR,
    chord_helper: true,
};

fn seventh_chords() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Seventh chords",
        about: "Stack one more note on a chord: major, minor and dominant sevenths",
        song: || in_key(piano(4, Vec::new()), C_MAJOR),
        slug: "seventh-chords",
        page: None,
        view: STRIP_VIEW,
        steps: vec![
            Step {
                heading: "One more note",
                text: "A triad is a chord of three notes: a root, a third above the root \
                       and a fifth above the root. Stack one more third on top and you have a \
                       seventh chord, four notes. Its top note is a seventh above the root, 10 \
                       or 11 semitones: on C, that's Bb or B."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, then Cmaj7",
                        song: || piano_chords(&[&[C4, E4, G4], &[C4, E4, G4, B4]]),
                    }],
                },
            },
            Step {
                heading: "Three sevenths",
                text: "Three seventh chords are the most used. A major seventh, as Cmaj7, is \
                       a major chord with the note 11 semitones up: C, E, G and B. It sounds \
                       soft and dreamy. A minor seventh, as Dm7, is a minor chord with the \
                       note 10 up: D, F, A and C, mellow. A dominant seventh, as G7, is a \
                       major chord with the note 10 up: G, B, D and F. It sounds restless, \
                       as if it wants to move on."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "Cmaj7, a major seventh",
                            song: || piano_chords(&[&[C4, E4, G4, B4]]),
                        },
                        Example {
                            mixed: false,
                            label: "Dm7, a minor seventh",
                            song: || piano_chords(&[&[D4, F4, A4, C5]]),
                        },
                        Example {
                            mixed: false,
                            label: "G7, a dominant seventh",
                            song: || piano_chords(&[&[G3, B3, D4, F4]]),
                        },
                    ],
                },
            },
            Step {
                heading: "Which is Cmaj7?",
                text: "Both are C major with a seventh on top. Which one is Cmaj7, the major \
                       seventh?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano_chords(&[&[C4, E4, G4, BB4]]),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano_chords(&[&[C4, E4, G4, B4]]),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first's top note is Bb, 10 semitones \
                                  above C, which makes C7, a dominant seventh, restless. The \
                                  second's B, 11 up, makes Cmaj7, softer.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Its top note is B, 11 semitones above C, just under the \
                                  next C: soft and dreamy. The first's Bb, 10 up, makes C7, \
                                  a dominant seventh.",
                        },
                    ],
                },
            },
            Step {
                heading: "Show the sevenths",
                text: "The chord strip, under the Piano roll's toolbar, shows C major's \
                       chords as triads. Click Sevenths, beside the key, to show its seventh \
                       chords instead."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::Sevenths)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| match now.sevenths {
                        true => Ok(()),
                        false => Err("Click Sevenths, beside the key in the chord helper's \
                                      row."
                            .into()),
                    },
                    done: Some(
                        "The strip shows C major's seventh chords now, Imaj7 Cmaj7 to viiø7 \
                         Bm7b5, each numbered with its seventh.",
                    ),
                    open: &[],
                },
            },
            Step {
                heading: "Place three sevenths",
                text: "Place Imaj7 Cmaj7 in bar 1, ii7 Dm7 in bar 2 and V7 G7 in bar 3: \
                       click each in the strip to hear and pick it, then click in the grid at \
                       the start of its bar."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| three_sevenths(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play them",
                format!(
                    "Press {} to hear your three seventh chords.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(three_sevenths(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A seventh chord stacks one more third on a triad: four notes, the top \
                       one a seventh above the root. A major seventh, as Cmaj7, adds the note \
                       11 semitones up; a minor seventh, as Dm7, and a dominant seventh, as \
                       G7, add the note 10 up, over a minor or a major chord. The chord \
                       strip's Sevenths switch shows a key's seventh chords."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn the_dominant_seventh() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "The dominant seventh",
        about: "Hear V7 pull home as its tritone lets go",
        song: || in_key(piano(4, chords(&[SMOOTH[0], SMOOTH[3]])), C_MAJOR),
        slug: "the-dominant-seventh",
        page: None,
        view: STRIP_VIEW,
        steps: vec![
            Step {
                heading: "V7",
                text: "The chord on V, the fifth note of a major key, is called the \
                       dominant. With its seventh it's the dominant seventh, V7: in C major, \
                       G7, which is G, B, D and F. Of all a key's chords, it pulls hardest \
                       toward home, I."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "G7, then C",
                        song: || piano_chords(&[&G7, &C]),
                    }],
                },
            },
            Step {
                heading: "The tritone",
                text: "Inside G7, B and F are 6 semitones apart. That's a tritone, half an \
                       octave: of all the distances between two notes, the tensest. Each of \
                       its notes wants to move a semitone: B up to C, and F down to E. C and \
                       E are notes of C major, so G7 goes to C, and the tension lets go. \
                       That's called resolving."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "F and B, then E and C",
                        song: || piano_chords(&[&[F4, B4], &[E4, C5]]),
                    }],
                },
            },
            Step {
                heading: "Which comes home?",
                text: "Both play G7, then another chord. In which does G7 come home?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano_chords(&[&G7, &AM]),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano_chords(&[&G7, &C]),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first goes from G7 to Am, vi, a \
                                  surprise that leaves you waiting. The second goes to C, I, \
                                  home.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "G7 goes to C, I: B rises to C, F falls to E, and the song \
                                  is home. The first goes to Am, vi, a surprise.",
                        },
                    ],
                },
            },
            Step {
                heading: "Let the tritone go",
                text: "Play the tritone, then resolve it. Hold F and B down together: F and \
                       J on your computer keyboard. Then let go, and hold E and C together: \
                       D and K."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollKeys)),
                    tab: Some(Tab::PianoRoll),
                    check: tritone_let_go,
                    done: Some("B rose to C and F fell to E: the tritone resolved."),
                    open: &[],
                },
            },
            Step {
                heading: "Place V7 and I",
                text: "Bars 1 and 2 hold I and IV, C and F. With Sevenths on, beside the key, \
                       place V7 G7 at the start of bar 3. Then turn Sevenths off for the \
                       triads, and place I C at the start of bar 4."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| cadence(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear I–IV–V7–I come home.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(cadence(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "V7, the dominant seventh, is the chord on a key's fifth note with its \
                       seventh: G7 in C major. Its B and F make a tritone, 6 semitones apart, \
                       the tensest distance between two notes. It resolves as B rises to C \
                       and F falls to E, which is why V7 leads home to I."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn ii_v_i() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "ii–V–I",
        about: "Write ii7–V7–Imaj7, the move jazz leans on",
        song: || in_key(piano(3, Vec::new()), C_MAJOR),
        slug: "ii-v-i",
        page: None,
        view: View {
            bars: 3,
            ..STRIP_VIEW
        },
        steps: vec![
            Step {
                heading: "ii–V–I",
                text: "ii–V–I is three chords that lead home: ii, then V, then I. With \
                       sevenths, in C major, they're Dm7, G7 and Cmaj7. Each root is a \
                       fifth above the next: D is a fifth above G, and G a fifth above C. \
                       That's the strongest step between two roots, so the row lands firmly \
                       on I. Jazz is full of it, and pop and soul songs use it too."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "ii7–V7–Imaj7 in C major",
                        song: || ii_v_i_in(0),
                    }],
                },
            },
            Step {
                heading: "In any key",
                text: "Roman numerals work in every key, so ii–V–I does too. In F major it's \
                       Gm7, C7 and Fmaj7; in G major, Am7, D7 and Gmaj7. Learn it once and \
                       you can find it anywhere."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "ii7–V7–Imaj7 in F major",
                        song: || ii_v_i_in(-7),
                    }],
                },
            },
            Step {
                heading: "Which has sevenths?",
                text: "Both play ii–V–I in C major. Which one plays it with sevenths, Dm7, \
                       G7 and Cmaj7?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: ii_v_i_triads,
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || ii_v_i_in(0),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first's chords are triads, Dm, G and C, \
                                  plainer. The second's each have a seventh on top, which \
                                  makes them richer.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Each of its chords has a seventh on top, which makes them \
                                  richer. The first plays the triads, Dm, G and C, plainer.",
                        },
                    ],
                },
            },
            Step {
                heading: "Write ii–V–I",
                text: "With Sevenths on, beside the key, place ii7 Dm7 at the start of bar \
                       1, V7 G7 at the start of bar 2 and Imaj7 Cmaj7 at the start of bar 3."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| two_five_one(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!("Press {} to hear your ii–V–I.", keys(Action::PlayStop)),
                |now, base| redone(two_five_one(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "ii–V–I leads home in three chords, each root a fifth above the next: \
                       Dm7, G7 and Cmaj7 in C major. Written in Roman numerals, it works \
                       in every key: Gm7, C7 and Fmaj7 in F major."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn inversions_and_the_bass() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Inversions and the bass",
        about: "Walk the bass under the chords, then hold a pedal",
        song: || {
            band(
                4,
                &[
                    ("Bass", &start::BASS, &BASS, Vec::new()),
                    ("Chords", &start::PIANO, &PIANO, chords(&SMOOTH)),
                ],
            )
        },
        slug: "inversions-and-the-bass",
        page: None,
        view: View {
            top: 54.5,
            bars: 4,
            note_len: BAR,
            chord_helper: false,
        },
        steps: vec![
            Step {
                heading: "The bass names the chord",
                text: "The bass, the lowest note the band plays, decides how a chord is \
                       named. Over C (C, E and G), a C in the bass makes plain C. An E makes \
                       C/E, said \"C over E\", and a G makes C/G. A name with a slash is a \
                       slash chord: the chord, then its bass. It's an inversion, played by \
                       the bass."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, C/E and C/G",
                        song: || {
                            piano_chords(&[&[C3, C4, E4, G4], &[E3, C4, E4, G4], &[G3, C4, E4, G4]])
                        },
                    }],
                },
            },
            Step {
                heading: "Walking and standing still",
                text: "A bass can walk: step from chord to chord, a semitone or two at a \
                       time, on a note of each chord. Under Smooth chords' I–V–vi–IV it can \
                       climb C, D, E and F, making C, G/D, Am/E and F. Or it can stand still: \
                       one note held under every chord is a pedal. Over a C pedal, G rubs, \
                       and the rub lets go as Am arrives."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "a walking bass under I–V–vi–IV",
                            song: || over_bass(&WALKING),
                        },
                        Example {
                            mixed: false,
                            label: "a C pedal under I–V–vi–IV",
                            song: || over_bass(&PEDAL),
                        },
                    ],
                },
            },
            Step {
                heading: "Which bass walks?",
                text: "Both play I–V–vi–IV. In which does the bass walk, a step at a time?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || over_bass(&[(C3, W), (G2, W), (A2, W), (F2, W)]),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || over_bass(&WALKING),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first's bass leaps from root to root, C \
                                  down to G, up to A and down to F. The second's climbs a step \
                                  a bar.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Its bass climbs a step a bar, C, D, E and F, so the chords \
                                  over it become C, G/D, Am/E and F. The first's leaps from \
                                  root to root.",
                        },
                    ],
                },
            },
            Step {
                heading: "Walk the bass",
                text: "The Bass track is selected, under the Chords track's I–V–vi–IV. Write \
                       a bass note at the start of each bar, a note of that bar's chord and a \
                       step, one or two semitones, from the one before. Try C3, D3, E3 and F3."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| walking(now),
                    done: Some("Your bass walks, and the chords over it are named by it."),
                    open: &[],
                },
            },
            Step {
                heading: "Hold a pedal",
                text: "Now make it stand still: one bass note sounding as every bar starts, \
                       held on or played again. Move each bar's bass note to C3."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| pedal(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear the chords move over your pedal.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(pedal(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "The bass decides a chord's name: C with E in the bass is C/E, a slash \
                       chord. A bass can walk, a step at a time on notes of each chord, or \
                       stand still on a pedal while the chords change over it."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

/// Tier 1's view, C4 to C5 over two bars, with new notes a beat long.
const TUNE_VIEW: View = View {
    note_len: PPQ,
    ..View::FIRST_MUSIC
};

/// A step setting the Scale menu to `scale`.
fn pick_step(heading: &'static str, text: &str, check: super::Check) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Do {
            target: Some(Target::Spot(Spot::ScaleMenu)),
            tab: Some(Tab::PianoRoll),
            check,
            done: None,
            open: &[],
        },
    }
}

fn dorian_lesson() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Dorian",
        about: "Turn a tune in D minor into D Dorian, its sixth raised",
        song: || in_key(piano(2, tune_in(&MINOR_TUNE, D_MINOR, 0)), D_MINOR),
        slug: "dorian",
        page: None,
        view: TUNE_VIEW,
        steps: vec![
            Step {
                heading: "Modes",
                text: "A mode is a scale made from another scale's notes, starting on a \
                       different one. Play C major's notes from D up to the next D and you \
                       have D Dorian: D, E, F, G, A, B and C. The Scale menu lists the modes \
                       after major and minor: Dorian, Phrygian, Lydian, Mixolydian and \
                       Locrian."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "C major, going up",
                            song: || going_up(C4, ScaleKind::Major),
                        },
                        Example {
                            mixed: false,
                            label: "D Dorian, going up",
                            song: || going_up(D4, ScaleKind::Dorian),
                        },
                    ],
                },
            },
            Step {
                heading: "Minor, with a brighter sixth",
                text: "D Dorian is D minor with one note a semitone higher: its sixth, \
                       counting D as the first. D minor has Bb there, and D Dorian has B. Its \
                       third, F, keeps it minor, but the raised sixth makes it less sad. It \
                       gives D Dorian a G major chord, which D minor doesn't have: Dm to G is \
                       the Dorian sound. \"Scarborough Fair\" and Miles Davis's \"So What\" \
                       use it."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "D minor, going up",
                            song: || going_up(D4, ScaleKind::Minor),
                        },
                        Example {
                            mixed: false,
                            label: "Dm, then G, and again",
                            song: || {
                                let (dm, g) = ([D4, F4, A4], [D4, G4, B4]);
                                piano_chords(&[&dm, &g, &dm, &g])
                            },
                        },
                    ],
                },
            },
            Step {
                heading: "Which is Dorian?",
                text: "Both play the same tune, one in D minor and one in D Dorian. Which is \
                       Dorian?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano(2, tune_in(&MINOR_TUNE, D_MINOR, 0)),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano(2, tune_in(&MINOR_TUNE, D_DORIAN, 1)),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: the first's fourth and sixth notes are Bb, \
                                  D minor's darker sixth. The second's are B, a semitone \
                                  higher: that's Dorian.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "Its fourth and sixth notes are B, a semitone above D \
                                  minor's Bb: Dorian's raised sixth, brighter but still \
                                  minor.",
                        },
                    ],
                },
            },
            pick_step(
                "Set D Dorian",
                "This tune is in D minor, and so is the song's Scale. Open Scale, in the Piano \
                 roll's toolbar, and pick D Dorian.",
                |now, _| picked(now, D_DORIAN),
            ),
            Step {
                heading: "Raise the sixth",
                text: "The tune's two Bbs aren't in D Dorian. Click each one, then press ↑ to \
                       move it up a semitone, to B."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| dorian(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your tune in D Dorian.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(dorian(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A mode is a scale made from another's notes, starting on another one. \
                       Dorian is a minor scale with its sixth a semitone higher: D Dorian has \
                       B where D minor has Bb. It sounds minor, but brighter."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn mixolydian_and_lydian() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Mixolydian and Lydian",
        about: "Lower a major tune's seventh, then raise its fourth",
        song: || in_key(piano(2, tune_in(&MAJOR_TUNE, C_MAJOR, 0)), C_MAJOR),
        slug: "mixolydian-and-lydian",
        page: None,
        view: TUNE_VIEW,
        steps: vec![
            Step {
                heading: "Mixolydian",
                text: "C Mixolydian is C major with its seventh, B, a semitone lower: Bb. It \
                       still sounds major, but with no B leading up to C, it sounds relaxed \
                       and earthy. Rock and folk songs lean on it."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "C major, going up",
                            song: || going_up(C4, ScaleKind::Major),
                        },
                        Example {
                            mixed: false,
                            label: "C Mixolydian, going up",
                            song: || going_up(C4, ScaleKind::Mixolydian),
                        },
                    ],
                },
            },
            Step {
                heading: "Lydian",
                text: "C Lydian is C major with its fourth, F, a semitone higher: F#. It \
                       sounds bright and floating, like a dream, and film music often uses it."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C Lydian, going up",
                        song: || going_up(C4, ScaleKind::Lydian),
                    }],
                },
            },
            Step {
                heading: "Which is Lydian?",
                text: "Both play a tune in C major with one note moved. Which one is Lydian, \
                       its fourth raised?"
                    .to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano(2, tune_in(&MAJOR_TUNE, C_LYDIAN, 1)),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano(2, tune_in(&MAJOR_TUNE, C_MIXOLYDIAN, -1)),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "Its F#, a semitone above F, is Lydian's raised fourth: \
                                  bright and floating. The second's Bb, a lowered seventh, \
                                  makes it Mixolydian.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second's Bb, a semitone under B, is \
                                  Mixolydian's lowered seventh. The first's F#, a raised \
                                  fourth, is Lydian's.",
                        },
                    ],
                },
            },
            pick_step(
                "Set C Mixolydian",
                "This tune is in C major. Open Scale, in the Piano roll's toolbar, and pick C \
                 Mixolydian.",
                |now, _| picked(now, C_MIXOLYDIAN),
            ),
            Step {
                heading: "Lower the seventh",
                text: "The tune's B isn't in C Mixolydian. Click it, then press ↓ to move it \
                       down a semitone, to Bb."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| mixolydian(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Now Lydian",
                text: "Now make it Lydian: pick C Lydian from Scale, then move the Bb back up \
                       to B, and the F up a semitone to F#, each with ↑."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ScaleMenu)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| lydian(now),
                    done: None,
                    open: &[Target::Spot(Spot::RollGrid)],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear your tune in C Lydian.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(lydian(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "Mixolydian is a major scale with its seventh a semitone lower: C \
                       Mixolydian has Bb. Lydian is a major scale with its fourth a semitone \
                       higher: C Lydian has F#. Both still sound major, Mixolydian relaxed and \
                       Lydian bright."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn the_lift_up_a_key() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "The lift: up a key",
        about: "Move the last chorus up a tone, with the scale changing at its bar",
        song: || {
            let melody = [CHORUS, CHORUS].concat();
            let [c, g] = CHORUS_CHORDS;
            let up = |chord: [u8; 3]| chord.map(|k| k + 2);
            band(
                4,
                &[
                    ("Melody", &start::PIANO, &PIANO, tune(&melody)),
                    (
                        "Chords",
                        &start::PIANO,
                        &PIANO,
                        chords(&[c, g, up(c), up(g)]),
                    ),
                ],
            )
        },
        slug: "the-lift-up-a-key",
        page: None,
        view: View {
            bars: 4,
            ..TUNE_VIEW
        },
        steps: vec![
            Step {
                heading: "The lift",
                text: "Many pop songs move everything up for the last chorus: a semitone, or \
                       a tone, which is two semitones. It's called a key change, or the lift. \
                       The same tune, higher, sounds brighter and bigger, so the end feels \
                       like a new start."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "a chorus, then the same a tone up",
                        song: || lift(2),
                    }],
                },
            },
            Step {
                heading: "Which one lifts?",
                text: "Both play a chorus twice. In which does the second time lift?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || lift(1),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || lift(0),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "Its second time is a semitone higher, from C major to Db \
                                  major: it lifts. The second plays it the same twice.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second plays the chorus the same both \
                                  times. In the first, the second time is a semitone higher.",
                        },
                    ],
                },
            },
            Step {
                heading: "Change the key at bar 3",
                text: "Here the Chords track already moves up a tone in bars 3 and 4, from C \
                       major to D major, but the song's scale doesn't yet. A scale can \
                       change at a bar: in Arrange, double-click the Scale row, the last row \
                       of the Time lane, under 4/4, at bar 3. Then click the marker it adds \
                       and pick D."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ScaleLane)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| up_a_key(now),
                    done: Some(
                        "From bar 3 the song is in D major: the Scale row shows it, and so \
                         does the Piano roll's ruler.",
                    ),
                    open: &[],
                },
            },
            Step {
                heading: "Lift the melody",
                text: "The Melody track still plays bars 3 and 4 in C major. Press 1 for the \
                       Select tool, drag a box around bars 3 and 4's notes, then press ↑ \
                       twice to move them up a tone."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::RollGrid)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| lifted(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!("Press {} to hear the lift.", keys(Action::PlayStop)),
                |now, base| redone(the_lift(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "A lift moves the last chorus up a semitone or a tone, into a new key, \
                       so the song's end sounds bigger. The scale changes with it, from that \
                       bar on: a scale change in Arrange's Scale row."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

fn pivot_chords() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Pivot chords",
        about: "Move from C major to G major through a chord both keys share",
        song: || {
            let bars: [&[u8]; 4] = [&PIVOT_C, &[], &PIVOT_D, &PIVOT_G_HIGH];
            in_key(piano_chords(&bars), C_MAJOR)
        },
        slug: "pivot-chords",
        page: None,
        view: STRIP_VIEW,
        steps: vec![
            Step {
                heading: "Shared chords",
                text: "Keys next to each other share chords. C major and G major differ in \
                       one note: F in C major, F# in G major. Of C major's triads, the four \
                       without F are also in G major: C, Em, G and Am. Each has a numeral in \
                       each key: Am is vi in C major and ii in G major."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, Em, G and Am, in both keys",
                        song: || piano_chords(&[&PIVOT_C, &PIVOT_EM, &PIVOT_G, &PIVOT_AM]),
                    }],
                },
            },
            Step {
                heading: "The pivot",
                text: "To change key smoothly, a song can use a chord both keys share as a \
                       hinge: a pivot chord. C to Am is C major's I to vi. Am to D to G is G \
                       major's ii, V and I. Am belongs to both, so the song turns from one \
                       key to the other on it, and the scale changes at its bar."
                    .to_owned(),
                kind: Kind::Explain {
                    examples: vec![Example {
                        mixed: false,
                        label: "C, Am, D and G: into G major through Am",
                        song: || piano_chords(&[&PIVOT_C, &PIVOT_AM, &PIVOT_D, &PIVOT_G_HIGH]),
                    }],
                },
            },
            Step {
                heading: "Which turns smoothly?",
                text: "Both go from C major to G major. Which one turns smoothly?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: || piano_chords(&[&PIVOT_C, &PIVOT_F, &PIVOT_D, &PIVOT_G_HIGH]),
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: || piano_chords(&[&PIVOT_C, &PIVOT_AM, &PIVOT_D, &PIVOT_G_HIGH]),
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: false,
                            why: "Listen again: in the first, F goes straight to D, whose \
                                  F# rubs against the F just heard. The second goes through \
                                  Am, which both keys share.",
                        },
                        Answer {
                            text: "The second",
                            right: true,
                            why: "It goes through Am, which both keys share, so C major \
                                  hands over to G major. In the first, F goes straight to D, \
                                  whose F# rubs against the F.",
                        },
                    ],
                },
            },
            Step {
                heading: "Place the pivot",
                text: "Bars 1, 3 and 4 hold C, D and G. Place a chord both keys share at the \
                       start of bar 2: vi Am from the chord strip (vi7 Am7 if it shows \
                       sevenths)."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ChordHelper)),
                    tab: Some(Tab::PianoRoll),
                    check: |now, _| pivot(now),
                    done: None,
                    open: &[],
                },
            },
            Step {
                heading: "Change the key at the pivot",
                text: "Now the scale. In Arrange, double-click the Scale row, the last row of \
                       the Time lane, under 4/4, at bar 2, the pivot's bar. Then click the \
                       marker it adds and pick G: from there the song is in G major."
                    .to_owned(),
                kind: Kind::Do {
                    target: Some(Target::Spot(Spot::ScaleLane)),
                    tab: Some(Tab::Arrange),
                    check: |now, _| into_g(now),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play it",
                format!(
                    "Press {} to hear the song turn into G major.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(pivoted(now)).and(play(now, base)),
            ),
            Step {
                heading: "What you learnt",
                text: "Keys next to each other share chords: C major and G major share C, Em, \
                       G and Am. A pivot chord is one of them, used as a hinge between the \
                       keys: Am is vi in C major and ii in G major. The scale changes at the \
                       pivot's bar."
                    .to_owned(),
                kind: Kind::Recap,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use crate::tours::Heard;

    use super::*;

    const E5: u8 = 76;
    const F5: u8 = 77;
    const G5: u8 = 79;

    /// What a check sees of `song`, its first track selected, the strip on `sevenths`.
    fn seen(song: Project, sevenths: bool) -> Seen<'static> {
        Seen {
            project: Cow::Owned(song),
            selected: 0,
            heard: Cow::Owned(Heard::default()),
            plays: 0,
            playing: false,
            range: None,
            exports: 0,
            export_loudness: None,
            last_play: None,
            unsaved: false,
            keyboards: 0,
            saves: 0,
            saved: None,
            sevenths,
        }
    }

    /// Lesson 45's song, its Bass track playing `bass`, each a key and a length in 16ths.
    fn with_bass(bass: &[(u8, u32)]) -> Seen<'static> {
        let mut song = (inversions_and_the_bass().song)();
        let track = song.track_mut(0).unwrap();
        for note in tune(bass) {
            track.add_note(note).unwrap();
        }
        seen(song, false)
    }

    fn said(result: Said) -> String {
        result.expect_err("it fails").into_owned()
    }

    /// The names of the chords sounding as each bar of `song`'s first track starts.
    fn named(song: &Project) -> Vec<String> {
        let notes = song.tracks()[0].notes();
        let bars = song.length() / BAR;
        (0..bars)
            .map(|bar| {
                chord_of(&sounding(notes, bar * BAR))
                    .map_or_else(String::new, |c| c.name(Some(C_MAJOR)))
            })
            .collect()
    }

    #[test]
    fn the_examples_play_the_chords_their_words_name() {
        let lessons = lessons();
        let examples: Vec<(&str, Project)> = (lessons.iter())
            .flat_map(|lesson| &lesson.steps)
            .flat_map(|step| match &step.kind {
                Kind::Explain { examples } => examples.as_slice(),
                _ => &[],
            })
            .map(|e| (e.label, (e.song)()))
            .collect();
        let wanted: [(&str, &[&str]); 10] = [
            ("C, then Cmaj7", &["C", "Cmaj7"]),
            ("Cmaj7, a major seventh", &["Cmaj7"]),
            ("Dm7, a minor seventh", &["Dm7"]),
            ("G7, a dominant seventh", &["G7"]),
            ("G7, then C", &["G7", "C"]),
            ("F and B, then E and C", &["", ""]),
            ("ii7–V7–Imaj7 in C major", &["Dm7", "G7", "Cmaj7"]),
            ("C, C/E and C/G", &["C", "C/E", "C/G"]),
            ("a walking bass under I–V–vi–IV", &["C", "G/D", "Am/E", "F"]),
            ("a C pedal under I–V–vi–IV", &["C", "", "Am/C", "F/C"]),
        ];
        for (label, names) in wanted {
            let song = &examples.iter().find(|(l, _)| *l == label).unwrap().1;
            assert_eq!(named(song), names, "{label}");
        }
        let f_major = &examples
            .iter()
            .find(|(l, _)| l.ends_with("F major"))
            .unwrap()
            .1;
        let notes = f_major.tracks()[0].notes();
        let f = synth_core::song::Scale {
            root: 5,
            kind: synth_core::song::ScaleKind::Major,
        };
        let names: Vec<String> = (0..3)
            .map(|bar| chord_of(&sounding(notes, bar * BAR)).unwrap().name(Some(f)))
            .collect();
        assert_eq!(names, ["Gm7", "C7", "Fmaj7"]);
        // Lesson 43's question: G7 to Am, then G7 to C, each root low.
        assert_eq!(named(&piano_chords(&[&G7, &AM])), ["G7", "Am"]);
        assert_eq!(named(&ii_v_i_triads()), ["Dm", "G", "C"]);
        // The walking example is lesson 45's walk, and the pedal its pedal.
        assert_eq!(walking(&with_bass(&WALKING)), Ok(()));
        assert_eq!(pedal(&with_bass(&PEDAL)), Ok(()));
    }

    #[test]
    fn three_sevenths_want_cmaj7_dm7_and_g7_and_say_when_the_strip_shows_triads() {
        let placed = |bars: &[&[u8]], sevenths| {
            three_sevenths(&seen(in_key(piano_chords(bars), C_MAJOR), sevenths))
        };
        let (cmaj7, dm7, g7) = ([C4, E4, G4, B4], [D4, F4, A4, C5], [G4, B4, D5, F5]);
        assert_eq!(placed(&[&cmaj7, &dm7, &g7], true), Ok(()));
        assert_eq!(placed(&[&g7, &cmaj7, &dm7], false), Ok(()), "in any bars");
        assert_eq!(
            said(placed(&[&cmaj7, &[D4, F4, A4]], true)),
            "The notes at bar 2 make Dm, D minor: not one of the chords to place."
        );
        assert_eq!(
            said(placed(&[&cmaj7, &dm7], true)),
            "So far: Cmaj7 and Dm7. Still to place: G7 (G, B, D and F)."
        );
        assert_eq!(
            said(placed(&[&cmaj7, &[D4, F4, A4]], false)),
            "The chord strip shows triads now. Click Sevenths, beside the key, to show its \
             seventh chords again."
        );
    }

    #[test]
    fn the_tritone_lets_go_once_f_and_b_held_go_a_semitone_out_or_in() {
        // Keys pressed (positive) and let go (negative), in order, after the step began.
        let played = |events: &[i16]| {
            let base = seen(Project::default(), false);
            let mut heard = Heard::default();
            for &e in events {
                match e > 0 {
                    true => heard.on(e as u8),
                    false => heard.off(e.unsigned_abs() as u8),
                }
            }
            let now = Seen {
                heard: Cow::Owned(heard),
                ..seen(Project::default(), false)
            };
            tritone_let_go(&now, &base)
        };
        let (f, b, e, c) = (F4 as i16, B4 as i16, E4 as i16, C5 as i16);
        let hold = "Hold F and B down together: F and J on your computer keyboard.";
        assert_eq!(said(played(&[])), hold);
        assert_eq!(said(played(&[f, -f, b, -b])), hold, "one after the other");
        let now = "Now let them go, then hold E4 and C5 together: D and K.";
        assert_eq!(said(played(&[f, b, -f, -b])), now);
        assert_eq!(said(played(&[f, b, -f, -b, e, -e, c, -c])), now);
        assert_eq!(said(played(&[e, c, -e, -c, f, b])), now, "E and C first");
        assert_eq!(played(&[f, b, -f, -b, e, c]), Ok(()));
        // E and C added while F and B still sound haven't resolved them, nor with one of F
        // and B still held; once the last is let go, E and C held resolve it.
        assert_eq!(said(played(&[f, b, e, c])), now);
        assert_eq!(said(played(&[f, b, -f, e, c])), now);
        assert_eq!(played(&[f, b, -f, e, c, -b]), Ok(()));
        assert_eq!(played(&[f, b, e, c, -f, -b]), Ok(()));
        assert_eq!(played(&[f, b, e, c, -f, -b, -e, -c, e, c]), Ok(()));
        // Let go of too, E and C no longer sound together.
        assert_eq!(said(played(&[f, b, e, c, -f, -b, -e, -c])), now);
        // B3 under F4 goes in, to C4 and E4; the keys aren't the computer keyboard's.
        let b3 = i16::from(B3);
        assert_eq!(
            said(played(&[b3, f, -b3, -f])),
            "Now let them go, then hold E4 and C4 together."
        );
        assert_eq!(played(&[b3, f, -b3, -f, i16::from(C4), e]), Ok(()));
        // C and E a semitone off the tritone's own keys, or an octave away, don't count.
        assert!(played(&[f, b, -f, -b, e - 12, c]).is_err());
    }

    #[test]
    fn a_walking_bass_steps_on_each_chords_notes_under_them() {
        let walk = |keys: [u8; 4]| walking(&with_bass(&keys.map(|k| (k, W))));
        assert_eq!(walk([C3, D3, E3, F3]), Ok(()));
        assert_eq!(walk([E3, D3, E3, F3]), Ok(()), "down then up");
        assert_eq!(
            said(walking(&with_bass(&[(C3, W)]))),
            "Bar 2 needs a bass note at its very start: one of G's notes, G, B and D."
        );
        assert_eq!(
            said(walk([C3, C3, E3, F3])),
            "Bar 2's bass note, C3, isn't in G. Try one of its notes: G, B and D."
        );
        assert_eq!(
            said(walk([C3, D3, A2, F3])),
            "From bar 2 to bar 3, the bass moves from D3 to A2: 5 semitones. Walk it a step: \
             one or two semitones."
        );
        assert_eq!(
            said(walk([C3, B2, A2, A2])),
            "From bar 3 to bar 4, the bass stays on A2. Walk it a step: one or two semitones."
        );
        assert_eq!(
            said(walk([C3, D3, E3, C4])),
            "Bar 4's bass note, C4, isn't under the chords. Write it below C4."
        );
        // A lower note held on under the line is the bass: C3 held four bars under D3, E3
        // and F3 stays on C.
        let mut held = with_bass(&[]);
        let track = held.project.to_mut().track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, C3)).unwrap();
        for (bar, key) in [(1, D3), (2, E3), (3, F3)] {
            track.add_note(Note::new(bar * BAR, BAR, key)).unwrap();
        }
        assert_eq!(
            said(walking(&held)),
            "Bar 2's bass note, C3, isn't in G. Try one of its notes: G, B and D."
        );
        // A note held over from bar 3 isn't bar 4's: the line needs a note there.
        assert_eq!(
            said(walking(&with_bass(&[(C3, W), (D3, W), (E3, 2 * W)]))),
            "Bar 4 needs a bass note at its very start: one of F's notes, F, A and C."
        );
        // With the Chords track's notes gone there's no chord to walk under.
        let mut gone = with_bass(&WALKING);
        let chords = gone.project.to_mut().track_mut(1).unwrap();
        let all: Vec<usize> = (0..chords.notes().len()).collect();
        chords.remove_notes(&all);
        assert!(said(walking(&gone)).starts_with("There's no chord under bar 1"));
    }

    #[test]
    fn a_pedal_holds_one_bass_note_under_every_bar() {
        assert_eq!(pedal(&with_bass(&[(C3, W); 4])), Ok(()), "played again");
        assert_eq!(pedal(&with_bass(&[(G2, 4 * W)])), Ok(()), "any note");
        assert_eq!(
            said(pedal(&with_bass(&WALKING))),
            "The bass moves from C3 in bar 1 to D3 in bar 2. A pedal keeps one note: move it \
             to C3."
        );
        assert_eq!(
            said(pedal(&with_bass(&[(C3, 3 * W)]))),
            "Nothing in the bass sounds as bar 4 starts. A pedal sounds under every bar: hold \
             one note on, or play it again in each bar."
        );
        assert_eq!(
            said(pedal(&with_bass(&[(C4, 4 * W)]))),
            "Bar 1's bass note, C4, isn't under the chords. Write it below C4."
        );
    }

    #[test]
    fn the_cadence_and_ii_v_i_want_their_sevenths() {
        let check = |goal: fn(&Seen) -> Said, bars: &[&[u8]]| {
            goal(&seen(in_key(piano_chords(bars), C_MAJOR), true))
        };
        let (c, f) = ([C4, E4, G4], [C4, F4, A4]);
        let g7 = [G4, B4, D5, F5];
        assert_eq!(check(cadence, &[&c, &f, &g7, &c]), Ok(()));
        assert_eq!(
            said(check(cadence, &[&c, &f, &[G4, B4, D5], &c])),
            "Bar 3 holds G (V). It needs V7, G7 (G, B, D and F)."
        );
        assert_eq!(
            said(check(cadence, &[&c, &f, &g7, &[C4, E4, G4, B4]])),
            "Bar 4 holds Cmaj7 (Imaj7). It needs I, C (C, E and G)."
        );
        let (dm7, cmaj7) = ([D4, F4, A4, C5], [C4, E4, G4, B4]);
        assert_eq!(check(two_five_one, &[&dm7, &g7, &cmaj7]), Ok(()));
        assert_eq!(
            said(check(two_five_one, &[&dm7, &g7, &[A4, C5, E5, G5]])),
            "Bar 3 holds Am7 (vi7). It needs Imaj7, Cmaj7 (C, E, G and B)."
        );
    }

    /// Lesson `name`'s song as it starts, changed by `edit`.
    fn lesson_song(name: &str, edit: impl FnOnce(&mut Project)) -> Seen<'static> {
        let lesson = lessons().into_iter().find(|l| l.name == name).unwrap();
        let mut song = (lesson.song)();
        edit(&mut song);
        seen(song, false)
    }

    /// Track `track`'s notes made `notes`.
    fn renote(song: &mut Project, track: usize, notes: &[Note]) {
        let track = song.track_mut(track).unwrap();
        let all: Vec<usize> = (0..track.notes().len()).collect();
        track.remove_notes(&all);
        for &note in notes {
            track.add_note(note).unwrap();
        }
    }

    #[test]
    fn a_mode_is_picked_from_the_scale_menu_then_the_tune_moved_into_it() {
        let dorian_set = |song: &mut Project| assert!(song.set_scale(0, Some(D_DORIAN)));
        let start = lesson_song("Dorian", |_| {});
        assert_eq!(
            said(picked(&start, D_DORIAN)),
            "The scale is D minor. Open Scale and pick D Dorian."
        );
        assert_eq!(
            said(dorian(&start)),
            "The scale went back to D minor. Press Ctrl+Shift+Z to set D Dorian again."
        );
        let set = lesson_song("Dorian", dorian_set);
        assert_eq!(picked(&set, D_DORIAN), Ok(()));
        assert_eq!(
            said(dorian(&set)),
            "Bb4 isn't in D Dorian. Move it one row up, to B4."
        );
        let one = lesson_song("Dorian", |song| {
            dorian_set(song);
            let mut keys = MINOR_TUNE;
            keys[3] = B4;
            renote(song, 0, &tune_in(&keys, D_MINOR, 0));
        });
        assert_eq!(
            said(dorian(&one)),
            "Bb4 isn't in D Dorian. Move it one row up, to B4.",
            "the second Bb"
        );
        let short = lesson_song("Dorian", |song| {
            dorian_set(song);
            renote(song, 0, &tune_in(&[D4, F4, A4], D_DORIAN, 0));
        });
        assert_eq!(
            said(dorian(&short)),
            "A note of the tune is gone: press Ctrl+Z to bring it back."
        );
        let raised = lesson_song("Dorian", |song| {
            dorian_set(song);
            renote(song, 0, &tune_in(&MINOR_TUNE, D_DORIAN, 1));
        });
        assert_eq!(dorian(&raised), Ok(()));
        // Each note goes where the step says, not just somewhere in the mode.
        let dorian_tune = |keys: [u8; 8]| {
            lesson_song("Dorian", move |song| {
                dorian_set(song);
                renote(song, 0, &tune_in(&keys, D_DORIAN, 0));
            })
        };
        assert_eq!(
            said(dorian(&dorian_tune([D4, F4, A4, A4, C5, A4, A4, D4]))),
            "A4 is in D Dorian, but this step moves Bb4 to B4: move it two rows up."
        );
        assert_eq!(
            said(dorian(&dorian_tune([E4, F4, A4, B4, C5, B4, A4, D4]))),
            "E4 should stay D4: move it two rows down."
        );
        let added = lesson_song("Dorian", |song| {
            dorian_set(song);
            renote(song, 0, &tune_in(&MINOR_TUNE, D_DORIAN, 1));
            song.track_mut(0)
                .unwrap()
                .add_note(Note::new(0, PPQ, G4))
                .unwrap();
        });
        assert_eq!(
            said(dorian(&added)),
            "The tune has a note it didn't: press Ctrl+Z to take it out."
        );

        // Mixolydian lowers the B; Lydian, picked after it, raises the Bb and the F.
        let with = |scale: Scale, tune: Vec<Note>| {
            lesson_song("Mixolydian and Lydian", move |song| {
                assert!(song.set_scale(0, Some(scale)));
                renote(song, 0, &tune);
            })
        };
        let major = tune_in(&MAJOR_TUNE, C_MAJOR, 0);
        let mixed = tune_in(&MAJOR_TUNE, C_MIXOLYDIAN, -1);
        assert_eq!(
            said(picked(
                &lesson_song("Mixolydian and Lydian", |_| {}),
                C_MIXOLYDIAN
            )),
            "The scale is C major. Open Scale and pick C Mixolydian."
        );
        assert_eq!(
            said(mixolydian(&with(C_MIXOLYDIAN, major.clone()))),
            "B4 isn't in C Mixolydian. Move it one row down, to Bb4."
        );
        assert_eq!(mixolydian(&with(C_MIXOLYDIAN, mixed.clone())), Ok(()));
        assert_eq!(
            said(lydian(&with(C_MIXOLYDIAN, mixed.clone()))),
            "The scale is C Mixolydian. Open Scale and pick C Lydian."
        );
        assert_eq!(
            said(lydian(&with(C_LYDIAN, mixed))),
            "Bb4 isn't in C Lydian. Move it one row up, to B4."
        );
        assert_eq!(
            said(lydian(&with(C_LYDIAN, major))),
            "F4 isn't in C Lydian. Move it one row up, to F#4."
        );
        let lydian_tune = tune_in(&MAJOR_TUNE, C_LYDIAN, 1);
        assert_eq!(lydian(&with(C_LYDIAN, lydian_tune)), Ok(()));
        // The wrong way, or too far, into a note of the mode isn't the move asked for.
        let keyed = |keys: [u8; 8]| tune_in(&keys, C_MAJOR, 0);
        assert_eq!(
            said(mixolydian(&with(
                C_MIXOLYDIAN,
                keyed([C4, E4, G4, A4, A4, F4, E4, C4])
            ))),
            "A4 is in C Mixolydian, but this step moves B4 to Bb4: move it one row up."
        );
        assert_eq!(
            said(mixolydian(&with(
                C_MIXOLYDIAN,
                keyed([C4, E4, G4, C5, A4, F4, E4, C4])
            ))),
            "C5 is in C Mixolydian, but this step moves B4 to Bb4: move it two rows down."
        );
        assert_eq!(
            said(lydian(&with(
                C_LYDIAN,
                keyed([C4, E4, G4, A4, A4, F4, E4, C4])
            ))),
            "A4 is in C Lydian, but this step moves Bb4 to B4: move it two rows up."
        );
        assert_eq!(
            said(lydian(&with(
                C_LYDIAN,
                keyed([C4, E4, G4, B4, A4, E4, E4, C4])
            ))),
            "E4 is in C Lydian, but this step moves F4 to F#4: move it two rows up."
        );
    }

    #[test]
    fn a_key_change_is_wanted_at_its_bar_in_its_key_and_nowhere_else() {
        let lift = |edit: fn(&mut Project)| up_a_key(&lesson_song("The lift: up a key", edit));
        assert_eq!(
            said(lift(|_| {})),
            "From bar 3 the song is still in C major. In Arrange, double-click the Scale row, \
             under 4/4, at bar 3 to add a scale change there."
        );
        assert_eq!(
            said(lift(|song| assert!(song.set_scale(3, Some(D_MAJOR))))),
            "The scale changes at bar 4. Drag its marker to bar 3."
        );
        assert_eq!(
            said(lift(|song| assert!(song.add_scale_change(2)))),
            "The scale from bar 3 is C major. Click its marker and pick D major: the Chords track \
             plays D major there."
        );
        assert_eq!(
            said(lift(|song| assert!(song.set_scale(2, None)))),
            "The scale from bar 3 is no scale. Click its marker and pick D major: the Chords track \
             plays D major there."
        );
        assert_eq!(
            said(lift(|song| {
                assert!(song.set_scale(2, Some(D_MAJOR)) && song.set_scale(3, Some(G_MAJOR)));
            })),
            "The scale changes at bar 4 too. Click its marker and pick Delete scale change."
        );
        assert_eq!(
            said(lift(|song| {
                assert!(song.set_scale(2, Some(D_MAJOR)) && song.set_scale(0, Some(G_MAJOR)));
            })),
            "The song starts in G major now. Click the first marker in the Scale row and pick \
             C major again."
        );
        assert_eq!(
            lift(|song| assert!(song.set_scale(2, Some(D_MAJOR)))),
            Ok(())
        );
        assert_eq!(
            said(lift(|song| assert!(song.set_scale(2, Some(D_DORIAN))))),
            "The scale from bar 3 is D Dorian. Click its marker and pick D major: the Chords \
             track plays D major there."
        );
        let pivot_song = |edit: fn(&mut Project)| into_g(&lesson_song("Pivot chords", edit));
        assert_eq!(
            said(pivot_song(|song| assert!(song.add_scale_change(1)))),
            "The scale from bar 2 is C major. Click its marker and pick G major: from the pivot \
             on, the song is in G major."
        );
        // The right key in another mode is no change of key.
        assert_eq!(
            said(pivot_song(|song| {
                let g_mixolydian = Scale {
                    root: 7,
                    kind: ScaleKind::Mixolydian,
                };
                assert!(song.set_scale(1, Some(g_mixolydian)));
            })),
            "The scale from bar 2 is G Mixolydian. Click its marker and pick G major: from the \
             pivot on, the song is in G major."
        );
        assert_eq!(
            pivot_song(|song| assert!(song.set_scale(1, Some(G_MAJOR)))),
            Ok(())
        );
    }

    #[test]
    fn the_lift_wants_bars_3_and_4_a_tone_above_bars_1_and_2() {
        let chorus = tune(&CHORUS);
        let up = |by: u8| -> Vec<Note> {
            let mut notes = chorus.clone();
            notes.extend(chorus.iter().map(|n| Note {
                start: n.start + 2 * BAR,
                key: n.key + by,
                ..*n
            }));
            notes
        };
        let melody = |notes: Vec<Note>| {
            lesson_song("The lift: up a key", move |song| renote(song, 0, &notes))
        };
        assert_eq!(
            said(lifted(&melody(up(0)))),
            "The note at bar 3 is E4; a tone above bar 1's E4 is F#4: move it two rows up."
        );
        assert_eq!(
            said(lifted(&melody(up(1)))),
            "The note at bar 3 is F4; a tone above bar 1's E4 is F#4: move it one row up."
        );
        assert_eq!(lifted(&melody(up(2))), Ok(()));
        // Bars 1 and 2 moved too.
        let all_up: Vec<Note> = (up(0).iter())
            .map(|n| Note {
                key: n.key + 2,
                ..*n
            })
            .collect();
        assert_eq!(
            said(lifted(&melody(all_up))),
            "The first chorus, bars 1 and 2, changed. Press Ctrl+Z to put it back: only bars 3 \
             and 4 move up."
        );
        let mut gone = up(2);
        gone.remove(8);
        assert_eq!(
            said(lifted(&melody(gone))),
            "The note at bar 3, beat 2 is gone. Press Ctrl+Z to bring it back."
        );
        let mut more = up(2);
        more.push(Note::new(3 * BAR + PPQ, PPQ, C5));
        assert_eq!(
            said(lifted(&melody(more))),
            "Bars 3 and 4 hold notes the first chorus doesn't. Press Ctrl+Z to take them out."
        );
        // The goal wants the key change too.
        let song = lesson_song("The lift: up a key", |song| {
            renote(song, 0, &up(2));
            assert!(song.set_scale(2, Some(D_MAJOR)));
        });
        assert_eq!(the_lift(&song), Ok(()));
        assert!(the_lift(&melody(up(2))).is_err());
        // Lesson 48's examples play bars 1 and 2 again from bar 3, lifted as they say.
        for by in [0, 1, 2] {
            let notes = lift(by).tracks()[0].notes().to_vec();
            let (first, again): (Vec<Note>, Vec<Note>) =
                notes.iter().partition(|n| n.start < 2 * BAR);
            let moved: Vec<Note> = (first.iter())
                .map(|n| Note {
                    start: n.start + 2 * BAR,
                    key: n.key + by,
                    ..*n
                })
                .collect();
            let mut again = again;
            let mut moved = moved;
            for list in [&mut again, &mut moved] {
                list.sort_by_key(|n| (n.start, n.key));
            }
            assert_eq!(again, moved, "{by}");
        }
    }

    #[test]
    fn a_pivot_is_a_chord_both_keys_share() {
        let bar_2 = |keys: &[u8]| {
            let keys = keys.to_vec();
            pivot(&lesson_song("Pivot chords", move |song| {
                let track = song.track_mut(0).unwrap();
                for key in keys {
                    track.add_note(Note::new(BAR, BAR, key)).unwrap();
                }
            }))
        };
        let try_shared = "Place a chord both keys share: C, Em, G or Am.";
        assert_eq!(
            said(bar_2(&[])),
            "Bar 2 has no chord yet. Place one both keys share, such as vi Am from the chord \
             strip."
        );
        assert_eq!(
            said(bar_2(&[C4, E4])),
            format!("Bar 2's notes, C4 and E4, make no chord yet. {try_shared}")
        );
        assert_eq!(
            said(bar_2(&[C4, F4, A4])),
            format!("Bar 2 holds F, whose F isn't in G major. {try_shared}")
        );
        assert_eq!(
            said(bar_2(&[D4, FS4, A4])),
            format!("Bar 2 holds D, whose F# isn't in C major. {try_shared}")
        );
        for shared in [
            &[A4, C5, E5][..],
            &[A4, C5, E5, G5],
            &[B3, E4, G4],
            &[C4, E4, G4],
        ] {
            assert_eq!(bar_2(shared), Ok(()), "{shared:?}");
        }
        let without_d = pivot(&lesson_song("Pivot chords", |song| {
            let track = song.track_mut(0).unwrap();
            track.add_note(Note::new(BAR, BAR, A4)).unwrap();
            let d: Vec<usize> = (track.notes().iter().enumerate())
                .filter(|(_, n)| n.start == 2 * BAR)
                .map(|(i, _)| i)
                .collect();
            track.remove_notes(&d);
        }));
        assert_eq!(
            said(without_d),
            "Bar 3 should still hold D. Press Ctrl+Z to bring it back."
        );
    }

    #[test]
    fn the_modes_examples_play_their_scales() {
        for (tonic, kind) in [
            (C4, ScaleKind::Major),
            (D4, ScaleKind::Dorian),
            (D4, ScaleKind::Minor),
            (C4, ScaleKind::Mixolydian),
            (C4, ScaleKind::Lydian),
        ] {
            let scale = Scale {
                root: tonic % 12,
                kind,
            };
            let song = going_up(tonic, kind);
            let keys: Vec<u8> = song.tracks()[0].notes().iter().map(|n| n.key).collect();
            assert_eq!(keys.len(), 8, "{scale}");
            assert!(keys.iter().all(|&k| scale.contains(k)), "{scale}");
            assert!(keys.windows(2).all(|w| w[0] < w[1]), "{scale} goes up");
        }
        // The tunes differ from their source in the notes the lessons move, and only those.
        let differ = |a: Vec<Note>, b: Vec<Note>| a.iter().zip(&b).filter(|(x, y)| x != y).count();
        assert_eq!(
            differ(
                tune_in(&MINOR_TUNE, D_MINOR, 0),
                tune_in(&MINOR_TUNE, D_DORIAN, 1)
            ),
            2
        );
        let major = || tune_in(&MAJOR_TUNE, C_MAJOR, 0);
        assert_eq!(differ(major(), tune_in(&MAJOR_TUNE, C_MIXOLYDIAN, -1)), 1);
        assert_eq!(differ(major(), tune_in(&MAJOR_TUNE, C_LYDIAN, 1)), 1);
        // Lesson 49's chords are the ones its words name, and its pivot both keys'.
        let names: Vec<String> = [PIVOT_C, PIVOT_EM, PIVOT_G, PIVOT_AM, PIVOT_F, PIVOT_D]
            .iter()
            .map(|keys| chord_of(keys).unwrap().name(None))
            .collect();
        assert_eq!(names, ["C", "Em/B", "G/B", "Am/C", "F/C", "D"]);
        assert_eq!(theory::name_chord(&PIVOT_G_HIGH)[0].name(None), "G/D");
    }
}
