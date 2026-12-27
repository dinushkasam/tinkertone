//! Music theory for the learning tools (beta design §6.3; design §7): pitch classes and
//! intervals, note names spelt as a key spells them, chords and their names, the chords
//! of a key with their Roman numerals, a song's key guessed from its notes, and how two
//! lines move against each other. The scales are the scale helper's ([`ScaleKind`]).

use crate::instrument::{Category, Instrument};
use crate::song::{Note, PITCH_CLASSES, Project, Scale, ScaleKind};

/// The pitch class of MIDI key `key`: 0 is C, 11 is B.
pub fn pitch_class(key: u8) -> u8 {
    key % 12
}

/// The semitones up from pitch class `from` to pitch class `to`: 0 to 11.
pub fn interval(from: u8, to: u8) -> u8 {
    (to % 12 + 12 - from % 12) % 12
}

/// The name of an interval of `semitones`, from "unison" to "octave"; a wider one is
/// named as the interval it is over whole octaves.
pub fn interval_name(semitones: u8) -> &'static str {
    const NAMES: [&str; 13] = [
        "unison",
        "minor second",
        "major second",
        "minor third",
        "major third",
        "perfect fourth",
        "tritone",
        "perfect fifth",
        "minor sixth",
        "major sixth",
        "minor seventh",
        "major seventh",
        "octave",
    ];
    let reduced = match semitones {
        0..=12 => semitones,
        s if s.is_multiple_of(12) => 12,
        s => s % 12,
    };
    NAMES[usize::from(reduced)]
}

/// The pitch classes of the letters C to B.
const LETTERS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Each letter double flat, flat, natural, sharp and double sharp, with # and b.
const SPELLINGS: [[&str; 5]; 7] = [
    ["Cbb", "Cb", "C", "C#", "C##"],
    ["Dbb", "Db", "D", "D#", "D##"],
    ["Ebb", "Eb", "E", "E#", "E##"],
    ["Fbb", "Fb", "F", "F#", "F##"],
    ["Gbb", "Gb", "G", "G#", "G##"],
    ["Abb", "Ab", "A", "A#", "A##"],
    ["Bbb", "Bb", "B", "B#", "B##"],
];
const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// How far pitch class `pc` is from the natural on letter `letter` (0 is C, wrapping
/// past B): −2 for a double flat to 2 for a double sharp, or `None` if further.
fn alteration(letter: usize, pc: u8) -> Option<i32> {
    let up = i32::from((pc % 12 + 14 - LETTERS[letter % 7]) % 12) - 2;
    (up <= 2).then_some(up)
}

/// Pitch class `pc` written on letter `letter`, if two sharps or flats at most do it.
fn on_letter(letter: usize, pc: u8) -> Option<&'static str> {
    alteration(letter, pc).map(|a| SPELLINGS[letter % 7][(a + 2) as usize])
}

/// The major key whose notes the scale's are, or for a pentatonic or blues scale the
/// major or relative major it comes from, as a pitch class.
fn parent_major(scale: Scale) -> u8 {
    let up = match scale.kind {
        ScaleKind::Major | ScaleKind::MajorPentatonic => 0,
        ScaleKind::Minor | ScaleKind::MinorPentatonic | ScaleKind::Blues => 3,
        ScaleKind::Dorian => 10,
        ScaleKind::Phrygian => 8,
        ScaleKind::Lydian => 7,
        ScaleKind::Mixolydian => 5,
        ScaleKind::Locrian => 1,
    };
    (scale.root + up) % 12
}

/// The sharps (positive) or flats (negative) of the major key on pitch class `parent`
/// written on `letter`, a double one counting two, or `None` if a note won't go on its
/// letter.
fn signature(letter: usize, parent: u8) -> Option<i32> {
    (0..7).try_fold(0, |sum, i| {
        Some(sum + alteration(letter + i, parent + MAJOR[i])?)
    })
}

/// The letter the scale's parent major starts on: the spelling with the fewest sharps
/// or flats, and of F# and Gb major, the one that spells the scale's own tonic as
/// [`PITCH_CLASSES`] does (F# major and Eb minor).
fn parent_letter(scale: Scale) -> usize {
    let parent = parent_major(scale);
    let above = usize::from(interval(parent, scale.root));
    let degree = MAJOR.iter().position(|&d| usize::from(d) == above);
    let degree = degree.expect("every scale's tonic is a note of its parent major");
    (0..7)
        .filter_map(|l| signature(l, parent).map(|s| (l, s)))
        .min_by_key(|&(l, s)| {
            let tonic = on_letter(l + degree, scale.root);
            (
                s.abs(),
                tonic != Some(PITCH_CLASSES[usize::from(scale.root % 12)]),
            )
        })
        .expect("every major key has a spelling without double sharps or flats")
        .0
}

/// How many letters above the tonic's a note `above` semitones over it is written, as the
/// degree of a scale of `kind`: Lydian's raised fourth on the fourth letter, and every
/// other kind's tritone (Locrian's and the blues scale's) on the fifth.
fn degree_letter(kind: ScaleKind, above: u8) -> usize {
    match above {
        6 if kind == ScaleKind::Lydian => 3,
        _ => [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6][usize::from(above % 12)],
    }
}

/// Pitch class `pc` named as `key` spells it, with # and b (the app's fonts have no ♯ or
/// ♭); with no key, as [`PITCH_CLASSES`] names it.
///
/// The scale's own notes are written on their degrees' letters, so each letter appears
/// once in a seven-note scale (F# in G major, Bb in F major, E# in C# minor), and a
/// blues scale's flattened fifth is a flat fifth (Bb in E blues). The key signature's
/// other notes (F in C major pentatonic) take it. Of the rest, the note below the tonic
/// is its leading tone, on the letter below the tonic's (G# in A minor, C# in D Dorian,
/// F## in G# minor); the others are sharps in a key with sharps, flats in a key with
/// flats, and as [`PITCH_CLASSES`] names them in a key with neither.
pub fn spell(pc: u8, key: Option<Scale>) -> &'static str {
    let pc = pc % 12;
    let Some(key) = key else {
        return PITCH_CLASSES[usize::from(pc)];
    };
    let parent = parent_major(key);
    let letter = parent_letter(key);
    let degree = |pc: u8| MAJOR.iter().position(|&d| d == interval(parent, pc));
    let tonic_letter = letter + degree(key.root).expect("the tonic is a degree");
    let above = interval(key.root, pc);
    if key.kind.degrees().contains(&above) {
        let name = on_letter(tonic_letter + degree_letter(key.kind, above), pc);
        return name.expect("a scale's note is two sharps or flats from its letter at most");
    }
    if let Some(i) = degree(pc) {
        return on_letter(letter + i, pc).expect("the parent letter spells every degree");
    }
    if above == 11
        && let Some(name) = on_letter(tonic_letter + 6, pc)
    {
        return name;
    }
    let flats = match signature(letter, parent).map(i32::signum) {
        Some(1) => false,
        Some(-1) => true,
        _ => return PITCH_CLASSES[usize::from(pc)],
    };
    // A natural, else the sharp of the letter below or the flat of the letter above.
    let below = LETTERS.iter().rposition(|&l| l <= pc).expect("C is 0");
    let l = if LETTERS[below] == pc {
        below
    } else {
        below + usize::from(flats)
    };
    on_letter(l, pc).expect("a natural, or a sharp or flat beside one")
}

/// The key's name, its tonic spelt as [`spell`] spells it: "Db major", "C# minor",
/// "D Dorian".
pub fn key_name(key: Scale) -> String {
    format!("{} {}", spell(key.root, Some(key)), key.kind.name())
}

/// The kinds of chord the theory core names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus4,
    Sus2,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Major6,
    Minor6,
}

impl Quality {
    /// Every quality, in the order [`name_chord`] offers names that have no root in the
    /// bass.
    pub const ALL: [Quality; 14] = [
        Quality::Major,
        Quality::Minor,
        Quality::Diminished,
        Quality::Augmented,
        Quality::Sus4,
        Quality::Sus2,
        Quality::Dominant7,
        Quality::Major7,
        Quality::Minor7,
        Quality::HalfDiminished7,
        Quality::Diminished7,
        Quality::MinorMajor7,
        Quality::Major6,
        Quality::Minor6,
    ];

    /// The chord's tones in semitones above its root, stacked from the root up: root,
    /// third (or the suspended note), fifth, then the seventh or sixth.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Quality::Major => &[0, 4, 7],
            Quality::Minor => &[0, 3, 7],
            Quality::Diminished => &[0, 3, 6],
            Quality::Augmented => &[0, 4, 8],
            Quality::Sus4 => &[0, 5, 7],
            Quality::Sus2 => &[0, 2, 7],
            Quality::Dominant7 => &[0, 4, 7, 10],
            Quality::Major7 => &[0, 4, 7, 11],
            Quality::Minor7 => &[0, 3, 7, 10],
            Quality::HalfDiminished7 => &[0, 3, 6, 10],
            Quality::Diminished7 => &[0, 3, 6, 9],
            Quality::MinorMajor7 => &[0, 3, 7, 11],
            Quality::Major6 => &[0, 4, 7, 9],
            Quality::Minor6 => &[0, 3, 7, 9],
        }
    }

    /// What follows the root in the chord's symbol: "" in "C", "m7" in "Am7".
    pub fn symbol(self) -> &'static str {
        match self {
            Quality::Major => "",
            Quality::Minor => "m",
            Quality::Diminished => "dim",
            Quality::Augmented => "aug",
            Quality::Sus4 => "sus4",
            Quality::Sus2 => "sus2",
            Quality::Dominant7 => "7",
            Quality::Major7 => "maj7",
            Quality::Minor7 => "m7",
            Quality::HalfDiminished7 => "m7b5",
            Quality::Diminished7 => "dim7",
            Quality::MinorMajor7 => "mMaj7",
            Quality::Major6 => "6",
            Quality::Minor6 => "m6",
        }
    }

    /// Its name in words: "C major", "A minor seventh".
    pub fn name(self) -> &'static str {
        match self {
            Quality::Major => "major",
            Quality::Minor => "minor",
            Quality::Diminished => "diminished",
            Quality::Augmented => "augmented",
            Quality::Sus4 => "suspended fourth",
            Quality::Sus2 => "suspended second",
            Quality::Dominant7 => "dominant seventh",
            Quality::Major7 => "major seventh",
            Quality::Minor7 => "minor seventh",
            Quality::HalfDiminished7 => "half-diminished seventh",
            Quality::Diminished7 => "diminished seventh",
            Quality::MinorMajor7 => "minor-major seventh",
            Quality::Major6 => "major sixth",
            Quality::Minor6 => "minor sixth",
        }
    }

    /// The pitch classes of the chord on `root`, as bits: bit 0 is C.
    fn mask(self, root: u8) -> u16 {
        self.intervals()
            .iter()
            .fold(0, |m, &i| m | 1 << ((root + i) % 12))
    }
}

/// A chord: its root's pitch class, its quality, and which of its tones is in the bass,
/// as an index into [`Quality::intervals`]: 0 is root position, 1 the first inversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub root: u8,
    pub quality: Quality,
    /// Below the quality's number of tones.
    pub inversion: u8,
}

impl Chord {
    /// The chord in root position.
    pub fn new(root: u8, quality: Quality) -> Chord {
        Chord {
            root: root % 12,
            quality,
            inversion: 0,
        }
    }

    /// Its tones' pitch classes, stacked from the root.
    pub fn tones(self) -> impl Iterator<Item = u8> {
        let root = self.root;
        self.quality
            .intervals()
            .iter()
            .map(move |i| (root + i) % 12)
    }

    /// The bass note's pitch class.
    pub fn bass(self) -> u8 {
        (self.root + self.quality.intervals()[usize::from(self.inversion)]) % 12
    }

    /// Its symbol, spelt as `key` spells notes (see [`spell`]), and over its bass note
    /// when inverted: "C", "Am7", "C/E", "Bbmaj7/D".
    pub fn name(self, key: Option<Scale>) -> String {
        let root = spell(self.root, key);
        let symbol = self.quality.symbol();
        match self.inversion {
            0 => format!("{root}{symbol}"),
            _ => format!("{root}{symbol}/{}", spell(self.bass(), key)),
        }
    }

    /// The MIDI keys of the chord in close position: its bass the first key at or above
    /// `lowest`, and the tones below the bass in root position an octave up. `None` if they
    /// go past 127.
    pub fn keys(self, lowest: u8) -> Option<Vec<u8>> {
        let intervals = self.quality.intervals();
        let inversion = usize::from(self.inversion);
        let bass = i32::from(lowest) + i32::from(interval(lowest, self.bass()));
        let root = bass - i32::from(intervals[inversion]);
        (inversion..intervals.len())
            .chain(0..inversion)
            .map(|i| root + i32::from(intervals[i]) + if i < inversion { 12 } else { 0 })
            .map(|k| u8::try_from(k).ok().filter(|&k| k <= 127))
            .collect()
    }

    /// Its Roman numeral in `key`: the degree its root is on, upper case for a major
    /// third or none, lower case for a minor one, then ° (diminished), + (augmented),
    /// ø7 (half-diminished) or the symbol's seventh, sixth or suspension. Pentatonic and
    /// blues keys number their degrees as the major or minor scale they come from. The
    /// degree is the letter the root is spelt on (see [`spell`]), with the sharps or flats
    /// that set it apart from the key's note there, so the name and the numeral agree:
    /// F#dim in C major is #iv°, Bb is bVII. The inversion isn't shown.
    pub fn numeral(self, key: Scale) -> String {
        const NUMERALS: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let letter = |pc| {
            "CDEFGAB"
                .find(&spell(pc, Some(key))[..1])
                .expect("a letter")
        };
        let degree = (letter(self.root) + 7 - letter(key.root)) % 7;
        let off = i32::from(interval(
            key.root + seven_notes(key.kind)[degree],
            self.root,
        ));
        let accidental = match off {
            0..=6 => "#".repeat(off as usize),
            _ => "b".repeat((12 - off) as usize),
        };
        let minor = self.quality.intervals()[1] == 3;
        let numeral = match minor {
            true => NUMERALS[degree].to_lowercase(),
            false => NUMERALS[degree].to_owned(),
        };
        let suffix = match self.quality {
            Quality::Major | Quality::Minor => "",
            Quality::Diminished => "°",
            Quality::Augmented => "+",
            Quality::HalfDiminished7 => "ø7",
            Quality::Diminished7 => "°7",
            Quality::Minor7 => "7",
            Quality::MinorMajor7 => "maj7",
            Quality::Minor6 => "6",
            q => q.symbol(),
        };
        format!("{accidental}{numeral}{suffix}")
    }
}

/// The seven-note scale a kind's chords and numerals come from: its own, or for a
/// pentatonic or blues scale, the major or minor scale around it.
fn seven_notes(kind: ScaleKind) -> &'static [u8] {
    match kind {
        ScaleKind::MajorPentatonic => ScaleKind::Major.degrees(),
        ScaleKind::MinorPentatonic | ScaleKind::Blues => ScaleKind::Minor.degrees(),
        _ => kind.degrees(),
    }
}

/// The chords that MIDI keys `keys` make, best first; empty if they make none.
///
/// The pitch classes must be exactly a chord's tones, in any octave and any number of
/// times: a single note, two notes, or a chord with a note added (C E G D) is no chord,
/// and isn't guessed at. Where several chords have the same tones, as C6 and Am7 do, the
/// one whose root is the lowest key's comes first; the others follow, in
/// [`Quality::ALL`]'s order, each over that bass.
pub fn name_chord(keys: &[u8]) -> Vec<Chord> {
    let Some(&lowest) = keys.iter().min() else {
        return Vec::new();
    };
    let bass = lowest % 12;
    let notes = keys.iter().fold(0u16, |m, &k| m | 1 << (k % 12));
    let mut chords: Vec<Chord> = Quality::ALL
        .iter()
        .flat_map(|&quality| (0..12).map(move |root| Chord::new(root, quality)))
        .filter(|c| c.quality.mask(c.root) == notes)
        .map(|c| {
            let inversion = c
                .tones()
                .position(|t| t == bass)
                .expect("the bass is a tone");
            Chord {
                inversion: inversion as u8,
                ..c
            }
        })
        .collect();
    chords.sort_by_key(|c| c.inversion != 0);
    chords
}

/// The chords of `key`, one on each degree of its seven-note scale (see
/// [`Chord::numeral`]): triads stacked in thirds from the scale's notes, or with
/// `sevenths`, seventh chords. C major's are C, Dm, Em, F, G, Am and Bdim.
pub fn key_chords(key: Scale, sevenths: bool) -> [Chord; 7] {
    let degrees = seven_notes(key.kind);
    let tones = if sevenths { 4 } else { 3 };
    std::array::from_fn(|i| {
        let stacked: Vec<u8> = (0..tones)
            .map(|t| interval(degrees[i], degrees[(i + 2 * t) % 7]))
            .collect();
        let quality = Quality::ALL.into_iter().find(|q| q.intervals() == stacked);
        Chord::new(
            key.root + degrees[i],
            quality.expect("a mode's stacked thirds make a named chord"),
        )
    })
}

/// Whether `note` sounds at its pitch on `instrument`: not on a drum kit (the Drums
/// category), above velocity 0, and in a zone that plays its key at its velocity (as the
/// engine picks zones) and not at a fixed pitch.
pub fn is_pitched(instrument: &Instrument, note: &Note) -> bool {
    instrument.category != Category::Drums
        && note.vel > 0.0
        && instrument.zones().iter().any(|z| {
            let ((low, high), (soft, loud)) = z.place();
            (low..=high).contains(&note.key) && (soft..=loud).contains(&note.vel) && !z.fixed_pitch
        })
}

/// A key guessed from notes: the scale that fits best, the next best, and how much better
/// the first fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyGuess {
    pub scale: Scale,
    pub runner_up: Scale,
    /// How much better the guess explains the notes than the runner-up does: the
    /// difference of their log-likelihoods per tick of note, in nats. Near 0 the two are
    /// about as likely; the demo songs' are 0.036 to 0.216.
    pub margin: f64,
}

/// How likely each kind of degree is in a key, before normalising: the tonic, the fifth
/// (the diminished fifth in Locrian), the third, the scale's other notes, and notes
/// outside it.
const TONIC: f64 = 4.0;
const FIFTH: f64 = 2.0;
const THIRD: f64 = 1.5;
const OTHER: f64 = 1.0;
const OUTSIDE: f64 = 0.05;
/// The weight the final bass note adds, as a share of all the notes' weight.
const FINAL_BASS: f64 = 0.1;

/// Guesses the key of `notes`, of every pitch, or `None` with no notes.
///
/// Each of the 120 keys (12 tonics × [`ScaleKind::ALL`]) gives each pitch class a
/// likelihood (the constants above), and the key under which the notes are likeliest
/// wins: a profile method, after Krumhansl–Schmuckler, with the profiles made from the
/// scale helper's scales. A note counts for its length, and the lowest note sounding at
/// the last note's start counts for a tenth of the whole, as songs end at home. Among
/// keys of the same notes, as C major and A minor, the tonic's weight decides; among a
/// scale and a smaller one inside it, the notes outside the smaller decide. Ties go to the
/// first in [`ScaleKind::ALL`]'s order, then the lowest tonic.
pub fn guess_key(notes: &[Note]) -> Option<KeyGuess> {
    let last = notes.iter().map(|n| n.start).max()?;
    let final_bass = notes
        .iter()
        .filter(|n| n.start <= last && last < n.end())
        .map(|n| n.key)
        .min()?;
    let mut weights = [0.0; 12];
    for note in notes {
        weights[usize::from(note.key % 12)] += f64::from(note.len);
    }
    let total: f64 = weights.iter().sum();
    weights[usize::from(final_bass % 12)] += FINAL_BASS * total;
    let total = total * (1.0 + FINAL_BASS);

    let mut ranked = ScaleKind::ALL.into_iter().flat_map(|kind| {
        let degrees = kind.degrees();
        let fifth = if degrees.contains(&7) { 7 } else { 6 };
        let likely: [f64; 12] = std::array::from_fn(|d| match d as u8 {
            0 => TONIC,
            d if !degrees.contains(&d) => OUTSIDE,
            d if d == fifth => FIFTH,
            3 | 4 => THIRD,
            _ => OTHER,
        });
        let sum: f64 = likely.iter().sum();
        (0..12).map(move |root| {
            let fit: f64 = (0..12)
                .map(|d| weights[(root + d) % 12] / total * (likely[d] / sum).ln())
                .sum();
            (
                Scale {
                    root: root as u8,
                    kind,
                },
                fit,
            )
        })
    });
    let first = ranked.next()?;
    let (best, second) = ranked.fold((first, None::<(Scale, f64)>), |(best, second), k| {
        if k.1 > best.1 {
            (k, Some(best))
        } else if second.is_none_or(|s| k.1 > s.1) {
            (best, Some(k))
        } else {
            (best, second)
        }
    });
    let second = second?;
    Some(KeyGuess {
        scale: best.0,
        runner_up: second.0,
        margin: best.1 - second.1,
    })
}

/// Guesses the key of `project` at bar `bar` (counted from 0) from the notes starting in
/// the stretch between the scale changes either side of it ([`Project::scale_stretch`]),
/// the whole song without changes, that sound at their pitch (see [`is_pitched`]): drum
/// kits, fixed-pitch zones and notes no zone plays are left out. `None` if no note is left.
pub fn song_key(project: &Project, bar: u32) -> Option<KeyGuess> {
    let stretch = project.scale_stretch(bar);
    let notes: Vec<Note> = project
        .tracks()
        .iter()
        .flat_map(|t| {
            (t.notes().iter())
                .filter(|n| stretch.contains(&n.start) && is_pitched(&t.instrument, n))
        })
        .copied()
        .collect();
    guess_key(&notes)
}

/// How two lines move from one pair of notes to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// One goes up, the other down.
    Contrary,
    /// One moves, the other holds its note.
    Oblique,
    /// Both go the same way, the interval between them changing.
    Similar,
    /// Both go the same way and keep their interval's size (see [`motions`]).
    Parallel,
}

/// A change of notes in two lines: where it happens, the keys sounding just before it
/// and from it, each the first line's then the second's, and how the lines move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub tick: u32,
    pub from: (u8, u8),
    pub to: (u8, u8),
    pub motion: Motion,
}

impl Move {
    /// The semitones between the lines' keys from the move on, whichever line is higher,
    /// within the octave: 7 for a fifth or twelfth, 0 for a unison or octave. It tells a
    /// parallel fifth from a parallel octave (see [`parallel_fifths_and_octaves`]).
    pub fn apart(self) -> u8 {
        within_octave(self.to)
    }
}

/// The semitones between keys `a` and `b`, whichever is higher, within the octave.
fn within_octave((a, b): (u8, u8)) -> u8 {
    a.abs_diff(b) % 12
}

/// The key `line` sounds at `tick`; of notes overlapping there, the one started last.
fn sounding(line: &[Note], tick: u32) -> Option<u8> {
    line.iter()
        .filter(|n| n.start <= tick && tick < n.end())
        .max_by_key(|n| (n.start, n.key))
        .map(|n| n.key)
}

/// The size of the interval between keys `a` and `b` as counterpoint counts it, major
/// and minor alike: its whole octaves, then its size within the octave, 1 a unison to 7
/// a seventh. The tritone is 0, a size of its own.
fn size(a: u8, b: u8) -> (u8, u8) {
    const SIZES: [u8; 12] = [1, 2, 2, 3, 3, 4, 0, 5, 6, 6, 7, 7];
    let semitones = a.abs_diff(b);
    (semitones / 12, SIZES[usize::from(semitones % 12)])
}

/// How the keys `from` move to `to`, the first line's then the second's; one must change.
fn motion(from: (u8, u8), to: (u8, u8)) -> Motion {
    let step = |a: u8, b: u8| i16::from(b) - i16::from(a);
    let (a, b) = (step(from.0, to.0).signum(), step(from.1, to.1).signum());
    let order = |(a, b): (u8, u8)| a.cmp(&b);
    match (a, b) {
        (0, _) | (_, 0) => Motion::Oblique,
        _ if a != b => Motion::Contrary,
        _ if size(from.0, from.1) == size(to.0, to.1) && order(from) == order(to) => {
            Motion::Parallel
        }
        _ => Motion::Similar,
    }
}

/// How lines `a` and `b` move against each other, at each change of notes while both
/// sound. A line is notes played one at a time, as a track's notes or some of them; where
/// its notes overlap, the one started last counts. A rest in either line breaks the lines
/// off, so the notes either side of it aren't compared. Both lines repeating their keys
/// is no change. *Parallel* keeps the interval's size, its octaves included, and counts
/// major and minor alike: a major third to a minor third is parallel, and a third to a
/// tenth similar.
// shortcut: each change searches both lines whole (quadratic), fine for a lesson's
// lines; sort them by start and walk them together if whole songs come through here.
pub fn motions(a: &[Note], b: &[Note]) -> Vec<Move> {
    let mut ticks: Vec<u32> = a.iter().chain(b).flat_map(|n| [n.start, n.end()]).collect();
    ticks.sort_unstable();
    ticks.dedup();
    let mut moves = Vec::new();
    let mut last = None;
    for tick in ticks {
        let now = sounding(a, tick).zip(sounding(b, tick));
        if let (Some(from), Some(to)) = (last, now)
            && from != to
        {
            let motion = motion(from, to);
            moves.push(Move {
                tick,
                from,
                to,
                motion,
            });
        }
        last = now;
    }
    moves
}

/// The parallel fifths and octaves between lines `a` and `b` (see [`motions`]): each
/// move where both lines go the same way from a perfect fifth to a perfect fifth, or from
/// an octave or unison to an octave or unison, compound intervals reduced (a fifth to a
/// twelfth counts). Fifths and octaves by contrary motion aren't parallel. Each move's
/// [`Move::apart`] tells which: 7 for fifths, 0 for octaves.
pub fn parallel_fifths_and_octaves(a: &[Note], b: &[Note]) -> Vec<Move> {
    motions(a, b)
        .into_iter()
        .filter(|m| {
            matches!(m.motion, Motion::Similar | Motion::Parallel)
                && matches!(m.apart(), 0 | 7)
                && within_octave(m.from) == m.apart()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::project_from_bytes;
    use crate::instrument::Sound;
    use crate::song::{BAR, PPQ, Track};

    const C_MAJOR: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    const A_MINOR: Scale = Scale {
        root: 9,
        kind: ScaleKind::Minor,
    };

    /// The pitch class of a written note name: "C", "F#", "Bb", "Cb".
    fn pc(name: &str) -> u8 {
        let natural: i8 = match &name[..1] {
            "C" => 0,
            "D" => 2,
            "E" => 4,
            "F" => 5,
            "G" => 7,
            "A" => 9,
            "B" => 11,
            _ => panic!("{name}"),
        };
        let alter = match &name[1..] {
            "" => 0,
            "#" => 1,
            "##" => 2,
            "b" => -1,
            "bb" => -2,
            _ => panic!("{name}"),
        };
        (natural + alter).rem_euclid(12) as u8
    }

    /// MIDI keys of a chord written from its root up ("D F# A"), turned to `inversion`:
    /// its lower tones moved up an octave, each the first key above the one before.
    fn voiced(notes: &str, inversion: usize) -> Vec<u8> {
        let mut tones: Vec<u8> = notes.split(' ').map(pc).collect();
        tones.rotate_left(inversion);
        let mut keys = vec![48 + tones[0]];
        for &t in &tones[1..] {
            let last = *keys.last().unwrap();
            keys.push((last + 1..).find(|k| k % 12 == t).unwrap());
        }
        keys
    }

    /// A line of quarter notes from bar 1, one per key; 0 is a quarter's rest.
    fn line(keys: &[u8]) -> Vec<Note> {
        (0..)
            .zip(keys)
            .filter(|&(_, &k)| k != 0)
            .map(|(i, &k)| Note::new(i * PPQ, PPQ, k))
            .collect()
    }

    fn motions_of(a: &[u8], b: &[u8]) -> Vec<Motion> {
        motions(&line(a), &line(b))
            .iter()
            .map(|m| m.motion)
            .collect()
    }

    fn faults(a: &[u8], b: &[u8]) -> Vec<(u32, (u8, u8))> {
        parallel_fifths_and_octaves(&line(a), &line(b))
            .iter()
            .map(|m| (m.tick / PPQ, m.to))
            .collect()
    }

    #[test]
    fn lines_moving_opposite_ways_move_in_contrary_motion() {
        // C D E G under C B A F.
        let (upper, lower) = ([72, 71, 69, 65], [60, 62, 64, 67]);
        assert_eq!(motions_of(&upper, &lower), [Motion::Contrary; 3]);
        assert!(faults(&upper, &lower).is_empty());
    }

    #[test]
    fn a_held_note_against_a_moving_line_is_oblique_motion() {
        // G held three beats, as one note and as repeated ones, against C D E.
        let held = [Note::new(0, 3 * PPQ, 67)];
        let moving = line(&[60, 62, 64]);
        let found: Vec<Motion> = motions(&held, &moving).iter().map(|m| m.motion).collect();
        assert_eq!(found, [Motion::Oblique; 2]);
        assert_eq!(
            motions_of(&[60, 62, 64], &[67, 67, 67]),
            [Motion::Oblique; 2]
        );
        // Both repeating their notes is no change.
        assert!(motions_of(&[67, 67], &[60, 60]).is_empty());
    }

    #[test]
    fn thirds_in_parallel_major_or_minor_are_parallel_motion_and_no_fault() {
        // E F G A over C D E F: major, minor, minor, major thirds.
        let (upper, lower) = ([64, 65, 67, 69], [60, 62, 64, 65]);
        assert_eq!(motions_of(&upper, &lower), [Motion::Parallel; 3]);
        assert!(faults(&upper, &lower).is_empty());
        // A third to a tenth, or to a fourth, is similar motion.
        assert_eq!(motions_of(&[64, 77], &[60, 62]), [Motion::Similar]);
        assert_eq!(motions_of(&[64, 67], &[60, 62]), [Motion::Similar]);
    }

    #[test]
    fn parallel_fifths_and_octaves_are_found_compound_ones_reduced() {
        // G A over C D.
        assert_eq!(faults(&[67, 69], &[60, 62]), [(1, (69, 62))]);
        assert_eq!(motions_of(&[67, 69], &[60, 62]), [Motion::Parallel]);
        // C D over C D an octave down, and at the unison.
        assert_eq!(faults(&[72, 74], &[60, 62]), [(1, (74, 62))]);
        assert_eq!(faults(&[60, 62], &[60, 62]), [(1, (62, 62))]);
        // A fifth to a twelfth and an octave to a double octave, the line below first.
        assert_eq!(faults(&[60, 62], &[67, 81]), [(1, (62, 81))]);
        assert_eq!(faults(&[48, 50], &[60, 74]), [(1, (50, 74))]);
        // A tenth to a fifth by contrary motion, then down a step in fifths: only the
        // second change is a fault.
        assert_eq!(faults(&[76, 74, 72], &[60, 67, 65]), [(2, (72, 65))]);
        // A fifth to a sixth, or a fifth then a rest then a fifth, is no fault.
        assert!(faults(&[67, 69], &[60, 61]).is_empty());
        assert!(faults(&[67, 0, 69], &[60, 0, 62]).is_empty());
    }

    #[test]
    fn a_fault_says_fifths_or_octaves_whichever_line_is_higher() {
        let apart = |a: &[u8], b: &[u8]| -> Vec<u8> {
            parallel_fifths_and_octaves(&line(a), &line(b))
                .iter()
                .map(|m| m.apart())
                .collect()
        };
        // Fifths, the upper line first and then the lower, and a fifth to a twelfth.
        assert_eq!(apart(&[67, 69], &[60, 62]), [7]);
        assert_eq!(apart(&[60, 62], &[67, 69]), [7]);
        assert_eq!(apart(&[60, 62], &[67, 81]), [7]);
        // Octaves, the upper line first and then the lower.
        assert_eq!(apart(&[72, 74], &[60, 62]), [0]);
        assert_eq!(apart(&[60, 62], &[72, 74]), [0]);
    }

    #[test]
    fn fifths_and_octaves_by_contrary_motion_are_not_parallel() {
        // C3–G4 to D3–A3, and C3–C5 to D3–D4: lower up, upper down.
        assert_eq!(motions_of(&[67, 57], &[48, 50]), [Motion::Contrary]);
        assert!(faults(&[67, 57], &[48, 50]).is_empty());
        assert!(faults(&[72, 62], &[48, 50]).is_empty());
    }

    #[test]
    fn names_every_chord_of_the_reference_table_in_each_inversion() {
        let key = |root, kind| Scale { root, kind };
        use ScaleKind::{Dorian, Major, Minor};
        // Key, the chord from its root up, and its name in each inversion: written by
        // hand. Where an inversion has the same notes as another chord in root position,
        // that chord is the name (D F A C over F is F6).
        #[rustfmt::skip]
        let table: &[(Scale, &str, &[&str])] = &[
            (C_MAJOR, "C E G", &["C", "C/E", "C/G"]),
            (C_MAJOR, "D F A", &["Dm", "Dm/F", "Dm/A"]),
            (C_MAJOR, "B D F", &["Bdim", "Bdim/D", "Bdim/F"]),
            (C_MAJOR, "C E G#", &["Caug", "Eaug", "Abaug"]),
            (C_MAJOR, "C F G", &["Csus4", "Fsus2", "Csus4/G"]),
            (C_MAJOR, "C D G", &["Csus2", "Gsus4/D", "Gsus4"]),
            (C_MAJOR, "G B D F", &["G7", "G7/B", "G7/D", "G7/F"]),
            (C_MAJOR, "C E G B", &["Cmaj7", "Cmaj7/E", "Cmaj7/G", "Cmaj7/B"]),
            (C_MAJOR, "D F A C", &["Dm7", "F6", "Dm7/A", "Dm7/C"]),
            (C_MAJOR, "B D F A", &["Bm7b5", "Dm6", "Bm7b5/F", "Bm7b5/A"]),
            (C_MAJOR, "B D F Ab", &["Bdim7", "Ddim7", "Fdim7", "Abdim7"]),
            (C_MAJOR, "C Eb G B", &["CmMaj7", "CmMaj7/Eb", "CmMaj7/G", "CmMaj7/B"]),
            (C_MAJOR, "F A C D", &["F6", "Dm7/A", "Dm7/C", "Dm7"]),
            (C_MAJOR, "D F A B", &["Dm6", "Bm7b5/F", "Bm7b5/A", "Bm7b5"]),
            (key(7, Major), "D F# A", &["D", "D/F#", "D/A"]),
            (key(7, Major), "F# A C", &["F#dim", "F#dim/A", "F#dim/C"]),
            (key(7, Major), "E G B D", &["Em7", "G6", "Em7/B", "Em7/D"]),
            (key(5, Major), "Bb D F", &["Bb", "Bb/D", "Bb/F"]),
            (key(5, Major), "C E G Bb", &["C7", "C7/E", "C7/G", "C7/Bb"]),
            (key(5, Major), "Bb D F A", &["Bbmaj7", "Bbmaj7/D", "Bbmaj7/F", "Bbmaj7/A"]),
            (A_MINOR, "E G# B", &["E", "E/G#", "E/B"]),
            (A_MINOR, "G# B D F", &["G#dim7", "Bdim7", "Ddim7", "Fdim7"]),
            (A_MINOR, "A C E G#", &["AmMaj7", "AmMaj7/C", "AmMaj7/E", "AmMaj7/G#"]),
            (A_MINOR, "C E G#", &["Caug", "Eaug", "G#aug"]),
            (key(4, Major), "C# E G#", &["C#m", "C#m/E", "C#m/G#"]),
            (key(4, Major), "D# F# A C#", &["D#m7b5", "F#m6", "D#m7b5/A", "D#m7b5/C#"]),
            (key(4, Major), "B D# F# A", &["B7", "B7/D#", "B7/F#", "B7/A"]),
            (key(3, Major), "Ab C Eb", &["Ab", "Ab/C", "Ab/Eb"]),
            (key(3, Major), "Eb G Bb D", &["Ebmaj7", "Ebmaj7/G", "Ebmaj7/Bb", "Ebmaj7/D"]),
            (key(1, Major), "Bb Db F Ab", &["Bbm7", "Db6", "Bbm7/F", "Bbm7/Ab"]),
            (key(1, Major), "Gb Bb Db", &["Gb", "Gb/Bb", "Gb/Db"]),
            (key(1, Major), "C Eb Gb", &["Cdim", "Cdim/Eb", "Cdim/Gb"]),
            (key(1, Minor), "G# B# D#", &["G#", "G#/B#", "G#/D#"]),
            (key(2, Dorian), "A C# E", &["A", "A/C#", "A/E"]),
            (key(6, Major), "C# E# G#", &["C#", "C#/E#", "C#/G#"]),
            (key(3, Minor), "Bb D F", &["Bb", "Bb/D", "Bb/F"]),
            (key(3, Minor), "Cb Eb Gb", &["Cb", "Cb/Eb", "Cb/Gb"]),
            (key(8, Minor), "D# F## A#", &["D#", "D#/F##", "D#/A#"]),
            (key(8, Minor), "F## A# C#", &["F##dim", "F##dim/A#", "F##dim/C#"]),
        ];
        let mut named = std::collections::HashSet::new();
        for &(key, notes, names) in table {
            for (inversion, &want) in names.iter().enumerate() {
                let keys = voiced(notes, inversion);
                let chords = name_chord(&keys);
                let got = chords.first().map(|c| c.name(Some(key)));
                assert_eq!(
                    got.as_deref(),
                    Some(want),
                    "{notes} in {}, {keys:?}",
                    key_name(key)
                );
                named.insert(chords[0].quality);
            }
        }
        assert_eq!(
            named.len(),
            Quality::ALL.len(),
            "the table holds every quality"
        );
    }

    #[test]
    fn chords_sharing_notes_are_all_offered_the_bass_deciding_the_first() {
        let names = |keys: &[u8]| -> Vec<String> {
            name_chord(keys).iter().map(|c| c.name(None)).collect()
        };
        // C E G A: C6 over C, Am7 over A, and over E neither root, so Am7 first.
        assert_eq!(names(&[60, 64, 67, 69]), ["C6", "Am7/C"]);
        assert_eq!(names(&[57, 60, 64, 67]), ["Am7", "C6/A"]);
        assert_eq!(names(&[52, 57, 60, 67]), ["Am7/E", "C6/E"]);
        // A diminished seventh has four names, one on each note.
        assert_eq!(
            names(&[59, 62, 65, 68]),
            ["Bdim7", "Ddim7/B", "Fdim7/B", "Abdim7/B"]
        );
        // Doubled notes and wide spacing don't change the chord.
        assert_eq!(names(&[36, 55, 64, 72, 79]), ["C"]);
    }

    #[test]
    fn notes_that_make_no_chord_get_no_name() {
        let no_chord: [&[u8]; 6] = [
            &[],
            &[60],
            &[60, 72],
            &[60, 67],
            &[60, 62, 64],
            &[60, 62, 64, 67],
        ];
        for keys in no_chord {
            assert_eq!(name_chord(keys), [], "{keys:?}");
        }
    }

    #[test]
    fn a_chord_is_voiced_in_its_inversion_from_the_lowest_key() {
        let c_major = Chord::new(0, Quality::Major);
        assert_eq!(c_major.keys(60), Some(vec![60, 64, 67]));
        assert_eq!(c_major.keys(61), Some(vec![72, 76, 79]));
        let first = Chord {
            inversion: 1,
            ..c_major
        };
        assert_eq!(first.keys(60), Some(vec![64, 67, 72]));
        let g7_third = Chord {
            inversion: 3,
            ..Chord::new(7, Quality::Dominant7)
        };
        assert_eq!(g7_third.keys(60), Some(vec![65, 67, 71, 74]));
        assert_eq!(Chord::new(0, Quality::Major7).keys(121), None);
        // Every chord, voiced, is named back as itself, or by the name its bass prefers.
        for quality in Quality::ALL {
            for root in 0..12 {
                for inversion in 0..quality.intervals().len() as u8 {
                    let chord = Chord {
                        root,
                        quality,
                        inversion,
                    };
                    let keys = chord.keys(48).unwrap();
                    assert_eq!(keys[0] % 12, chord.bass());
                    assert!(name_chord(&keys).contains(&chord), "{chord:?}");
                }
            }
        }
    }

    #[test]
    fn keys_are_named_and_spelt_as_written() {
        let names =
            |kind| -> Vec<String> { (0..12).map(|root| key_name(Scale { root, kind })).collect() };
        #[rustfmt::skip]
        assert_eq!(names(ScaleKind::Major), [
            "C major", "Db major", "D major", "Eb major", "E major", "F major",
            "F# major", "G major", "Ab major", "A major", "Bb major", "B major",
        ]);
        #[rustfmt::skip]
        assert_eq!(names(ScaleKind::Minor), [
            "C minor", "C# minor", "D minor", "Eb minor", "E minor", "F minor",
            "F# minor", "G minor", "G# minor", "A minor", "Bb minor", "B minor",
        ]);
        let named = |root, kind| key_name(Scale { root, kind });
        assert_eq!(named(3, ScaleKind::Dorian), "Eb Dorian");
        assert_eq!(named(1, ScaleKind::Mixolydian), "C# Mixolydian");
        assert_eq!(named(11, ScaleKind::Lydian), "B Lydian");
        assert_eq!(named(5, ScaleKind::Locrian), "F Locrian");
        assert_eq!(named(8, ScaleKind::Phrygian), "G# Phrygian");
        assert_eq!(named(1, ScaleKind::MajorPentatonic), "Db major pentatonic");
        assert_eq!(named(3, ScaleKind::Blues), "Eb blues");

        let d_major = Scale { root: 2, ..C_MAJOR };
        let f_major = Scale { root: 5, ..C_MAJOR };
        let spelt = |pc, key| spell(pc, Some(key));
        assert_eq!(spelt(6, C_MAJOR), "F#");
        assert_eq!(spelt(8, C_MAJOR), "Ab");
        assert_eq!(spelt(8, A_MINOR), "G#");
        assert_eq!(spelt(6, d_major), "F#");
        assert_eq!(spelt(5, d_major), "F");
        assert_eq!(spelt(10, d_major), "A#");
        assert_eq!(spelt(10, f_major), "Bb");
        assert_eq!(spelt(1, f_major), "Db");
        assert_eq!(spelt(11, f_major), "B");
        let g_sharp_minor = Scale { root: 8, ..A_MINOR };
        assert_eq!(spelt(7, g_sharp_minor), "F##");
        assert_eq!(spell(1, None), "C#");
    }

    #[test]
    fn every_scale_is_spelt_a_letter_per_degree() {
        use ScaleKind::*;
        let spelt = |root: u8, kind: ScaleKind| -> Vec<&str> {
            let key = Scale { root, kind };
            kind.degrees()
                .iter()
                .map(|d| spell(root + d, Some(key)))
                .collect()
        };
        assert_eq!(spelt(4, Blues), ["E", "G", "A", "Bb", "B", "D"]);
        assert_eq!(spelt(9, Blues), ["A", "C", "D", "Eb", "E", "G"]);
        assert_eq!(spelt(3, Blues), ["Eb", "Gb", "Ab", "Bbb", "Bb", "Db"]);
        assert_eq!(spelt(8, Minor), ["G#", "A#", "B", "C#", "D#", "E", "F#"]);
        assert_eq!(spelt(11, Locrian), ["B", "C", "D", "E", "F", "G", "A"]);
        assert_eq!(spelt(6, Lydian), ["Gb", "Ab", "Bb", "C", "Db", "Eb", "F"]);
        assert_eq!(spelt(1, Phrygian), ["C#", "D", "E", "F#", "G#", "A", "B"]);
        assert_eq!(spelt(3, Dorian), ["Eb", "F", "Gb", "Ab", "Bb", "C", "Db"]);
        assert_eq!(
            spelt(10, Mixolydian),
            ["Bb", "C", "D", "Eb", "F", "G", "Ab"]
        );
        assert_eq!(spelt(1, MajorPentatonic), ["Db", "Eb", "F", "Ab", "Bb"]);
        assert_eq!(spelt(6, MinorPentatonic), ["F#", "A", "B", "C#", "E"]);

        // Every scale on every tonic: each degree on the letter its number gives, written
        // as the scale's note, and the tonic with one sharp or flat at most.
        let letter = |name: &str| "CDEFGAB".find(&name[..1]).unwrap();
        for kind in ScaleKind::ALL {
            let steps: &[usize] = match kind {
                MajorPentatonic => &[0, 1, 2, 4, 5],
                MinorPentatonic => &[0, 2, 3, 4, 6],
                Blues => &[0, 2, 3, 4, 4, 6],
                _ => &[0, 1, 2, 3, 4, 5, 6],
            };
            for root in 0..12 {
                let names = spelt(root, kind);
                assert!(names[0].len() <= 2, "{names:?}");
                for ((name, step), d) in names.iter().zip(steps).zip(kind.degrees()) {
                    assert_eq!(
                        (letter(name) + 7 - letter(names[0])) % 7,
                        *step,
                        "{names:?}"
                    );
                    assert_eq!(pc(name), (root + d) % 12, "{names:?}");
                }
            }
        }
    }

    #[test]
    fn intervals_are_counted_up_and_named() {
        assert_eq!(interval(0, 7), 7);
        assert_eq!(interval(7, 0), 5);
        assert_eq!(interval(62, 74), 0);
        assert_eq!(pitch_class(61), 1);
        let names: Vec<&str> = [0, 1, 3, 4, 6, 7, 11, 12, 16, 24]
            .into_iter()
            .map(interval_name)
            .collect();
        #[rustfmt::skip]
        assert_eq!(names, [
            "unison", "minor second", "minor third", "major third", "tritone",
            "perfect fifth", "major seventh", "octave", "major third", "octave",
        ]);
    }

    #[test]
    fn a_keys_chords_have_their_roman_numerals() {
        let strip = |key: Scale, sevenths| -> Vec<String> {
            key_chords(key, sevenths)
                .iter()
                .map(|c| format!("{} {}", c.name(Some(key)), c.numeral(key)))
                .collect()
        };
        #[rustfmt::skip]
        assert_eq!(strip(C_MAJOR, false), [
            "C I", "Dm ii", "Em iii", "F IV", "G V", "Am vi", "Bdim vii°",
        ]);
        #[rustfmt::skip]
        assert_eq!(strip(C_MAJOR, true), [
            "Cmaj7 Imaj7", "Dm7 ii7", "Em7 iii7", "Fmaj7 IVmaj7", "G7 V7", "Am7 vi7",
            "Bm7b5 viiø7",
        ]);
        #[rustfmt::skip]
        assert_eq!(strip(A_MINOR, false), [
            "Am i", "Bdim ii°", "C III", "Dm iv", "Em v", "F VI", "G VII",
        ]);
        let d_dorian = Scale {
            root: 2,
            kind: ScaleKind::Dorian,
        };
        #[rustfmt::skip]
        assert_eq!(strip(d_dorian, false), [
            "Dm i", "Em ii", "F III", "G IV", "Am v", "Bdim vi°", "C VII",
        ]);
        let pentatonic = Scale {
            kind: ScaleKind::MajorPentatonic,
            ..C_MAJOR
        };
        assert_eq!(key_chords(pentatonic, true), key_chords(C_MAJOR, true));
        let e_blues = Scale {
            root: 4,
            kind: ScaleKind::Blues,
        };
        let e_minor = Scale { root: 4, ..A_MINOR };
        assert_eq!(key_chords(e_blues, false), key_chords(e_minor, false));

        // Borrowed and secondary chords: the numeral agrees with the name's spelling.
        let both = |root, quality, key| {
            let chord = Chord::new(root, quality);
            format!("{} {}", chord.name(Some(key)), chord.numeral(key))
        };
        assert_eq!(both(10, Quality::Major, C_MAJOR), "Bb bVII");
        assert_eq!(both(3, Quality::Major, C_MAJOR), "Eb bIII");
        assert_eq!(both(8, Quality::Major, C_MAJOR), "Ab bVI");
        assert_eq!(both(6, Quality::Diminished, C_MAJOR), "F#dim #iv°");
        assert_eq!(both(2, Quality::Major, C_MAJOR), "D II");
        assert_eq!(both(4, Quality::Major, C_MAJOR), "E III");
        assert_eq!(both(0, Quality::Augmented, C_MAJOR), "Caug I+");
        assert_eq!(both(7, Quality::Sus4, C_MAJOR), "Gsus4 Vsus4");
        assert_eq!(both(0, Quality::Major6, C_MAJOR), "C6 I6");
        let d_major = Scale { root: 2, ..C_MAJOR };
        assert_eq!(both(0, Quality::Major, d_major), "C bVII");
        assert_eq!(both(4, Quality::Major, A_MINOR), "E V");
        assert_eq!(both(8, Quality::Diminished7, A_MINOR), "G#dim7 #vii°7");
        assert_eq!(both(6, Quality::Diminished, A_MINOR), "F#dim #vi°");
        assert_eq!(both(9, Quality::MinorMajor7, A_MINOR), "AmMaj7 imaj7");
        let g_sharp_minor = Scale { root: 8, ..A_MINOR };
        assert_eq!(both(3, Quality::Major, g_sharp_minor), "D# V");
        assert_eq!(both(7, Quality::Diminished, g_sharp_minor), "F##dim #vii°");
        assert_eq!(both(10, Quality::Major, e_blues), "Bb bV");
        // The inversion doesn't change the numeral.
        let c_over_e = Chord {
            inversion: 1,
            ..Chord::new(0, Quality::Major)
        };
        assert_eq!(c_over_e.numeral(C_MAJOR), "I");
    }

    /// Notes written "D4:1 F4:2", each a name, an octave (C4 is 60) and a length in
    /// beats, one after another.
    fn melody(written: &str) -> Vec<Note> {
        let mut start = 0;
        written
            .split_whitespace()
            .map(|n| {
                let (name, beats) = n.split_once(':').unwrap();
                let (name, octave) = name.split_at(name.len() - 1);
                let octave: u8 = octave.parse().unwrap();
                let len = beats.parse::<u32>().unwrap() * PPQ;
                let note = Note::new(start, len, 12 * (octave + 1) + pc(name));
                start += len;
                note
            })
            .collect()
    }

    #[test]
    fn guesses_the_key_of_a_melody_in_each_scale() {
        use ScaleKind::*;
        // Each melody starts and ends on its tonic, as tunes in a key usually do.
        #[rustfmt::skip]
        let melodies = [
            (0, Major, "C4:1 E4:1 G4:1 F4:1 D4:1 B3:1 C4:2 E4:1 A4:1 G4:1 F4:1 E4:1 D4:1 C4:4"),
            (9, Minor, "A3:1 C4:1 E4:1 D4:1 C4:1 B3:1 C4:1 A3:1 G3:1 B3:1 D4:1 F4:1 E4:2 B3:1 C4:1 A3:4"),
            (2, Dorian, "D4:1 E4:1 F4:1 A4:1 B4:2 A4:1 G4:1 F4:1 E4:1 C4:1 E4:1 D4:4"),
            (4, Phrygian, "E4:1 F4:1 G4:1 F4:1 E4:1 D4:1 E4:2 B4:1 A4:1 G4:1 F4:2 E4:4"),
            (5, Lydian, "F4:1 G4:1 A4:1 B4:2 A4:1 G4:1 F4:1 C5:1 B4:1 A4:1 G4:1 E4:1 F4:4"),
            (7, Mixolydian, "G4:1 B4:1 D5:1 F5:2 E5:1 D5:1 C5:1 B4:1 A4:1 F4:1 A4:1 G4:4"),
            (11, Locrian, "B3:1 C4:1 D4:1 F4:2 E4:1 D4:1 C4:1 B3:1 G3:1 A3:1 C4:1 B3:4"),
            (7, MajorPentatonic, "G4:1 A4:1 B4:1 D5:2 E5:1 D5:1 B4:1 A4:1 G4:1 E4:1 G4:4"),
            (4, MinorPentatonic, "E4:1 G4:1 A4:1 B4:2 D5:1 B4:1 A4:1 G4:1 E4:1 D4:1 E4:4"),
            (9, Blues, "A3:1 C4:1 D4:1 Eb4:1 E4:2 G4:1 E4:1 Eb4:1 D4:1 C4:1 A3:4"),
        ];
        for (root, kind, written) in melodies {
            let want = Scale { root, kind };
            let guess = guess_key(&melody(written)).unwrap();
            assert_eq!(guess.scale, want, "{written}: {guess:?}");
            assert!(guess.margin > 0.0, "{guess:?}");
            // The same tune a fifth up is in the key a fifth up.
            let up: Vec<Note> = melody(written)
                .iter()
                .map(|n| Note::new(n.start, n.len, n.key + 7))
                .collect();
            let up_a_fifth = Scale {
                root: (root + 7) % 12,
                kind,
            };
            assert_eq!(guess_key(&up).unwrap().scale, up_a_fifth, "{written}");
        }
        assert_eq!(guess_key(&[]), None);
    }

    #[test]
    fn guesses_the_keys_of_the_demo_songs() {
        let demos: [(&[u8], Scale); 3] = [
            (
                include_bytes!("../../../examples/canon-in-d.synth.json"),
                Scale { root: 2, ..C_MAJOR },
            ),
            (
                include_bytes!("../../../examples/the-lantern-road.synth.json"),
                Scale {
                    root: 2,
                    kind: ScaleKind::Dorian,
                },
            ),
            (
                include_bytes!("../../../examples/band-demo.synth.json"),
                A_MINOR,
            ),
        ];
        for (bytes, want) in demos {
            let project = project_from_bytes(bytes).unwrap();
            let guess = song_key(&project, 0).unwrap();
            assert_eq!(guess.scale, want, "{guess:?}");
        }
    }

    #[test]
    fn percussion_is_left_out_of_the_key() {
        let mut kit = Instrument::new("Kit", Sound::init());
        kit.category = Category::Drums;
        let mut toms = Instrument::new("Toms", Sound::init());
        toms.zone_mut(0).unwrap().fixed_pitch = true;
        let mut gap = Instrument::new("Low only", Sound::init());
        gap.zone_mut(0).unwrap().keys = (0, 59);
        let synth = Instrument::new("Synth", Sound::init());
        // Soft notes play a pitched layer, loud ones a fixed-pitch one, and 0.5 to 0.6
        // plays nothing.
        let mut layered = Instrument::new("Layered", Sound::init());
        layered.zone_mut(0).unwrap().velocities = (0.0, 0.5);
        let mut loud = layered.zones()[0].clone();
        loud.velocities = (0.6, 1.0);
        loud.fixed_pitch = true;
        layered.insert_zone(1, loud).unwrap();
        let at = |key, vel| Note {
            vel,
            ..Note::new(0, PPQ, key)
        };
        assert!(is_pitched(&synth, &at(61, 0.8)));
        assert!(!is_pitched(&synth, &at(61, 0.0)));
        assert!(!is_pitched(&kit, &at(61, 0.8)));
        assert!(!is_pitched(&toms, &at(61, 0.8)));
        assert!(!is_pitched(&gap, &at(61, 0.8)));
        assert!(is_pitched(&gap, &at(59, 0.8)));
        assert!(is_pitched(&layered, &at(61, 0.3)));
        assert!(!is_pitched(&layered, &at(61, 0.55)));
        assert!(!is_pitched(&layered, &at(61, 0.8)));

        let tune = "G4:1 B4:1 D5:1 C5:1 A4:1 F#4:1 G4:2 D4:1 E4:1 F#4:1 G4:4";
        let played = |instrument: &Instrument, vel| {
            let mut project = crate::song::Project::default();
            let mut track = Track::new("Tune", instrument.clone());
            for note in melody(tune) {
                track.add_note(Note { vel, ..note });
            }
            project.add_track(track);
            project
        };
        let g_major = Scale { root: 7, ..C_MAJOR };
        assert_eq!(song_key(&played(&layered, 0.3), 0).unwrap().scale, g_major);
        // Silent, or only percussion: no key.
        assert_eq!(song_key(&played(&synth, 0.0), 0), None);
        assert_eq!(song_key(&played(&layered, 0.55), 0), None);
        assert_eq!(song_key(&played(&layered, 0.8), 0), None);

        let project = played(&synth, 0.8);
        let alone = song_key(&project, 0).unwrap();
        assert_eq!(alone.scale, g_major);
        // Hits on C#, D# and A# all through, the last one lowest of all, would make it
        // Eb Mixolydian if they counted.
        for instrument in [kit, toms] {
            let mut drums = Track::new("Drums", instrument);
            for beat in 0..14 {
                for key in [37, 39, 46] {
                    drums.add_note(Note::new(beat * PPQ, PPQ, key));
                }
            }
            let mut with_drums = project.clone();
            with_drums.add_track(drums);
            assert_eq!(song_key(&with_drums, 0), Some(alone));
        }
    }

    #[test]
    fn the_key_is_guessed_between_the_scale_changes_either_side() {
        let mut project = crate::song::Project::default();
        assert!(project.set_length(8 * BAR));
        let tune = melody("G4:1 B4:1 D5:1 C5:1 A4:1 F#4:1 G4:2 D4:1 E4:1 F#4:1 G4:4");
        let track = project.track_mut(0).unwrap();
        for note in tune {
            track.add_note(note);
            // The tune a tone up from bar 5: A major.
            let up = Note {
                start: note.start + 4 * BAR,
                key: note.key + 2,
                ..note
            };
            track.add_note(up);
        }
        // A change at bar 5, though to no scale, splits the song in two.
        assert!(project.set_scale(4, None));
        let g_major = Scale { root: 7, ..C_MAJOR };
        let a_major = Scale { root: 9, ..C_MAJOR };
        assert_eq!(song_key(&project, 3).unwrap().scale, g_major);
        assert_eq!(song_key(&project, 4).unwrap().scale, a_major);
        assert_eq!(song_key(&project, 7).unwrap().scale, a_major);
    }
}
