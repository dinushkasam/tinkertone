//! The song model: a project of tracks, each an instrument and its notes, timed in ticks
//! (design §7, §10; MVP design §3.1), and its compiled form for the engine, timed in
//! samples.

use std::borrow::Cow;
use std::fmt;
use std::ops::{Range, RangeInclusive};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::automation::{
    Automation, BusAutomation, BusParam, EffectParam, Knot, LineScale, Param, Point, RateCycles,
    value_at_sample,
};
use crate::effects::{
    EqCoefficients, EqParams, LimiterCoefficients, RotaryCoefficients, RotaryParams,
};
use crate::engine::{
    EffectSettings, MAX_TRACKS, MasterParams, Played, RETURNS, ReturnParams, Strip,
};
use crate::instrument::{Instrument, InstrumentError, InstrumentV1};
use crate::lfo::{self, MAX_LFOS};
use crate::meter::{Meter, SignatureChange};
use crate::mix::{
    self, CompressorSettings, ExtraReturn, MasterBus, MixError, NO_SENDS, Returns, balance,
    db_to_gain, send_gain,
};
use crate::scales::{ScaleChange, Scales};
use crate::swing::{self, Swing};
use crate::tempo::{Tempo, TempoChange, TempoMap};

/// Ticks per quarter note.
pub const PPQ: u32 = 960;
/// Ticks in a bar of 4/4, the time signature of new songs and of upgraded POC songs.
pub const BAR: u32 = 4 * PPQ;
/// The velocity of a new note.
pub const NEW_NOTE_VEL: f32 = 0.8;
/// Tempo range, in beats per minute.
pub const BPM_RANGE: RangeInclusive<f64> = 20.0..=300.0;
/// A new project's tempo.
pub const DEFAULT_BPM: f64 = 120.0;
/// Track and master gain range, in dB.
pub const GAIN_DB_RANGE: RangeInclusive<f32> = -60.0..=12.0;
/// Track pan range: -1 is hard left, 1 hard right.
pub const PAN_RANGE: RangeInclusive<f32> = -1.0..=1.0;
/// How many track colours there are (the app's palette); a track's colour indexes them.
pub const TRACK_COLOURS: u8 = 12;
/// The bars a new project runs to, and the fewest an upgraded POC project gets.
pub const DEFAULT_BARS: u32 = 4;

/// A note on a track, timed in ticks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub start: u32,
    pub len: u32,
    /// MIDI key.
    pub key: u8,
    pub vel: f32,
}

impl Note {
    /// A note at the velocity new notes get.
    pub fn new(start: u32, len: u32, key: u8) -> Note {
        Note {
            start,
            len,
            key,
            vel: NEW_NOTE_VEL,
        }
    }

    /// The tick where the note ends.
    pub fn end(&self) -> u32 {
        self.start.saturating_add(self.len)
    }

    /// At least one tick long, ending by the last tick; a MIDI key (0..=127); a velocity
    /// in 0..=1.
    pub fn is_valid(&self) -> bool {
        self.len >= 1
            && self.start.checked_add(self.len).is_some()
            && self.key <= 127
            && (0.0..=1.0).contains(&self.vel)
    }
}

/// Beats per bar, and the note value of a beat (MVP design §3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSignature {
    pub beats: u8,
    /// 2 for halves, 4 for quarters, 8 for eighths, 16 for sixteenths.
    pub unit: u8,
}

impl TimeSignature {
    pub const FOUR_FOUR: TimeSignature = TimeSignature { beats: 4, unit: 4 };
    /// The time signatures the transport offers (MVP design §2.4).
    pub const CHOICES: [TimeSignature; 8] = [
        TimeSignature { beats: 2, unit: 4 },
        TimeSignature { beats: 3, unit: 4 },
        TimeSignature::FOUR_FOUR,
        TimeSignature { beats: 5, unit: 4 },
        TimeSignature { beats: 6, unit: 8 },
        TimeSignature { beats: 7, unit: 8 },
        TimeSignature { beats: 9, unit: 8 },
        TimeSignature { beats: 12, unit: 8 },
    ];

    /// 1 to 16 beats of a half, quarter, eighth or sixteenth note.
    pub fn is_valid(self) -> bool {
        (1..=16).contains(&self.beats) && matches!(self.unit, 2 | 4 | 8 | 16)
    }

    /// The length of a bar in ticks: `beats × 4 × PPQ / unit`.
    pub fn bar(self) -> u32 {
        u32::from(self.beats) * 4 * PPQ / u32::from(self.unit)
    }

    /// The length of a beat in ticks, the note value of `unit`: `4 × PPQ / unit`.
    pub fn beat(self) -> u32 {
        4 * PPQ / u32::from(self.unit)
    }
}

impl fmt::Display for TimeSignature {
    /// As written: "3/4".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.beats, self.unit)
    }
}

/// A key and scale, for the Piano roll's scale helper (MVP design §2.7) and a song's
/// scales ([`Scales`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scale {
    /// The key's pitch class: 0 is C, 11 is B.
    pub root: u8,
    pub kind: ScaleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleKind {
    Major,
    Minor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
}

/// The pitch classes' names, from C, spelt as keys usually are (with # and b: the app's
/// fonts have no ♯ or ♭).
pub const PITCH_CLASSES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

impl ScaleKind {
    /// Every kind, in the order the scale helper lists them.
    pub const ALL: [ScaleKind; 10] = [
        ScaleKind::Major,
        ScaleKind::Minor,
        ScaleKind::Dorian,
        ScaleKind::Phrygian,
        ScaleKind::Lydian,
        ScaleKind::Mixolydian,
        ScaleKind::Locrian,
        ScaleKind::MajorPentatonic,
        ScaleKind::MinorPentatonic,
        ScaleKind::Blues,
    ];

    /// The scale's degrees, in semitones above its root.
    pub fn degrees(self) -> &'static [u8] {
        match self {
            ScaleKind::Major => &[0, 2, 4, 5, 7, 9, 11],
            ScaleKind::Minor => &[0, 2, 3, 5, 7, 8, 10],
            ScaleKind::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            ScaleKind::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            ScaleKind::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            ScaleKind::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            ScaleKind::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            ScaleKind::MajorPentatonic => &[0, 2, 4, 7, 9],
            ScaleKind::MinorPentatonic => &[0, 3, 5, 7, 10],
            ScaleKind::Blues => &[0, 3, 5, 6, 7, 10],
        }
    }

    /// The kind's name, as it follows a key: "major" in "D major", "Dorian" in "E Dorian".
    pub fn name(self) -> &'static str {
        match self {
            ScaleKind::Major => "major",
            ScaleKind::Minor => "minor",
            ScaleKind::Dorian => "Dorian",
            ScaleKind::Phrygian => "Phrygian",
            ScaleKind::Lydian => "Lydian",
            ScaleKind::Mixolydian => "Mixolydian",
            ScaleKind::Locrian => "Locrian",
            ScaleKind::MajorPentatonic => "major pentatonic",
            ScaleKind::MinorPentatonic => "minor pentatonic",
            ScaleKind::Blues => "blues",
        }
    }
}

impl Scale {
    /// Whether MIDI key `key` is in the scale.
    pub fn contains(self, key: u8) -> bool {
        let above_root = (i16::from(key) - i16::from(self.root)).rem_euclid(12) as u8;
        self.kind.degrees().contains(&above_root)
    }

    /// The key in the scale nearest MIDI key `key`: `key` itself if it is in the scale, and
    /// of two as near, the lower. Only MIDI's keys, 0 to 127, count.
    pub fn nearest(self, key: u8) -> u8 {
        (0..12)
            .flat_map(|d| [key.checked_sub(d), key.checked_add(d).filter(|&k| k <= 127)])
            .flatten()
            .find(|&k| self.contains(k))
            .expect("128 keys hold every pitch class, so a degree is within an octave")
    }
}

impl fmt::Display for Scale {
    /// The key, then the kind: "D major", "F# minor pentatonic".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = PITCH_CLASSES[usize::from(self.root % 12)];
        write!(f, "{key} {}", self.kind.name())
    }
}

/// A Piano roll hint dismissed for the song (beta design §6.6), by the pitch classes it is
/// about, so it stays dismissed for every note it would mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Hint {
    /// Notes of this pitch class outside the song's key.
    OutOfKey(u8),
    /// Clashes between this pitch class and the one a semitone above it.
    Clash(u8),
}

impl Hint {
    fn pitch_class(self) -> u8 {
        match self {
            Hint::OutOfKey(pc) | Hint::Clash(pc) => pc,
        }
    }
}

/// An instrument, its notes and its mix settings: gain, pan, mute and solo, its rotary
/// speaker (v0.5 design §3), EQ, compressor and sends (MVP design §4.3), and its gain and
/// pan automation (beta design §3.3). The instrument and the notes are shared until changed (copy-on-write, MVP
/// design §3.3), so a copy of a project costs a few pointers per track.
///
/// The notes stay valid and sorted by start, notes that start together in the order they
/// were added: they change only through the methods below. The automation changes only
/// through [`Project`]'s, which keep its points in the song. The other fields are public;
/// deserialising and [`Track::check`] verify them, and code that assigns them must keep
/// them in range.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "RawTrack")]
pub struct Track {
    pub name: String,
    /// Below [`TRACK_COLOURS`].
    pub colour: u8,
    /// Edited through `Arc::make_mut`, which copies it first if it is shared.
    pub instrument: Arc<Instrument>,
    notes: Arc<Vec<Note>>,
    /// In [`GAIN_DB_RANGE`].
    pub gain_db: f32,
    /// In [`PAN_RANGE`].
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    #[serde(skip_serializing_if = "mix::is_default")]
    pub rotary: RotaryParams,
    #[serde(skip_serializing_if = "mix::is_default")]
    pub eq: EqParams,
    #[serde(skip_serializing_if = "mix::is_default")]
    pub compressor: CompressorSettings,
    /// Post-fader sends to the reverb and the delay, in [`mix::SEND_DB_RANGE`]; off at
    /// its bottom.
    #[serde(skip_serializing_if = "mix::sends_off")]
    pub sends_db: [f32; 2],
    /// Sends to returns 3 and 4, as `sends_db`; off while the song lacks the return.
    #[serde(skip_serializing_if = "mix::sends_off")]
    pub extra_sends_db: [f32; 2],
    #[serde(skip_serializing_if = "mix::is_default")]
    automation: Automation,
}

impl PartialEq for Track {
    /// Equal content. A shared instrument or note list is equal without looking inside,
    /// so comparing a project with a copy of itself is quick.
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.colour == other.colour
            && (Arc::ptr_eq(&self.instrument, &other.instrument)
                || self.instrument == other.instrument)
            && (Arc::ptr_eq(&self.notes, &other.notes) || self.notes == other.notes)
            && self.gain_db == other.gain_db
            && self.pan == other.pan
            && self.mute == other.mute
            && self.solo == other.solo
            && self.rotary == other.rotary
            && self.eq == other.eq
            && self.compressor == other.compressor
            && self.sends_db == other.sends_db
            && self.extra_sends_db == other.extra_sends_db
            && self.automation == other.automation
    }
}

#[derive(Deserialize)]
struct RawTrack {
    name: String,
    colour: u8,
    instrument: Instrument,
    notes: Vec<Note>,
    gain_db: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    #[serde(default)]
    rotary: RotaryParams,
    #[serde(default)]
    eq: EqParams,
    #[serde(default)]
    compressor: CompressorSettings,
    #[serde(default = "mix::no_sends")]
    sends_db: [f32; 2],
    #[serde(default = "mix::no_sends")]
    extra_sends_db: [f32; 2],
    #[serde(default)]
    automation: Automation,
}

impl TryFrom<RawTrack> for Track {
    type Error = SongError;

    /// Sorts the notes (hand-edited files may not be), then checks the track.
    fn try_from(raw: RawTrack) -> Result<Self, SongError> {
        let mut notes = raw.notes;
        notes.sort_by_key(|n| n.start);
        let track = Track {
            name: raw.name,
            colour: raw.colour,
            instrument: Arc::new(raw.instrument),
            notes: Arc::new(notes),
            gain_db: raw.gain_db,
            pan: raw.pan,
            mute: raw.mute,
            solo: raw.solo,
            rotary: raw.rotary,
            eq: raw.eq,
            compressor: raw.compressor,
            sends_db: raw.sends_db,
            extra_sends_db: raw.extra_sends_db,
            automation: raw.automation,
        };
        track.check()?;
        Ok(track)
    }
}

impl Track {
    /// An empty track at 0 dB, centred, in the first colour, with its effects off.
    pub fn new(name: impl Into<String>, instrument: Instrument) -> Track {
        Track {
            name: name.into(),
            colour: 0,
            instrument: Arc::new(instrument),
            notes: Arc::new(Vec::new()),
            gain_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            rotary: RotaryParams::default(),
            eq: EqParams::default(),
            compressor: CompressorSettings::default(),
            sends_db: NO_SENDS,
            extra_sends_db: NO_SENDS,
            automation: Automation::default(),
        }
    }

    /// Its sends to every return in the engine's order, in dB.
    pub fn all_sends_db(&self) -> [f32; RETURNS] {
        let [a, b] = self.sends_db;
        let [c, d] = self.extra_sends_db;
        [a, b, c, d]
    }

    /// Its send to return `bus` (from 0), in dB.
    ///
    /// # Panics
    /// If `bus` is [`RETURNS`] or more.
    pub fn send_db_mut(&mut self, bus: usize) -> &mut f32 {
        match bus {
            0 | 1 => &mut self.sends_db[bus],
            _ => &mut self.extra_sends_db[bus - 2],
        }
    }

    /// The notes, sorted by start.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Its automation.
    pub fn automation(&self) -> &Automation {
        &self.automation
    }

    /// `param`'s setting where no line moves it, as its line holds it: the fader, the pan,
    /// the send, no change of brightness, an LFO's knobs, as places along their travel (0
    /// for an LFO that's off), or the effect's setting (log₂ of it for one on a log scale,
    /// [`crate::automation::LineScale`]).
    pub fn setting(&self, param: Param) -> f32 {
        match param {
            Param::Gain => self.gain_db,
            Param::Pan => self.pan,
            Param::Send(n) => self.all_sends_db()[usize::from(n)],
            Param::Brightness => 0.0,
            Param::LfoRate(n) => self.lfo(n).map_or(0.0, |lfo| lfo::rate_place(lfo.rate)),
            Param::LfoDepth(n) => {
                (self.lfo(n)).map_or(0.0, |lfo| lfo::depth_place(lfo.depth, lfo.target))
            }
            Param::Effect(e) => {
                let value = (e.eq_value(&self.eq))
                    .or_else(|| e.compressor_value(&self.compressor))
                    .unwrap_or(if self.rotary.fast { 1.0 } else { 0.0 });
                e.to_line(value)
            }
        }
    }

    /// Its instrument's LFO `n` (from 0), if it is on.
    pub fn lfo(&self, n: u8) -> Option<&crate::lfo::Lfo> {
        self.instrument.voice.lfos.get(usize::from(n))?.as_ref()
    }

    /// Adds `note` after any that start at the same tick; returns its index, or `None` if
    /// the note is invalid.
    pub fn add_note(&mut self, note: Note) -> Option<usize> {
        if !note.is_valid() {
            return None;
        }
        let i = self.notes.partition_point(|n| n.start <= note.start);
        Arc::make_mut(&mut self.notes).insert(i, note);
        Some(i)
    }

    /// Moves note `i` to `start` and `key`; returns its new index, or `None` (leaving the
    /// track alone) if there is no note `i` or it would end past the last tick. A note that
    /// keeps its start keeps its place; one moved to another start goes after the notes
    /// already starting there, as if just added.
    pub fn move_note(&mut self, i: usize, start: u32, key: u8) -> Option<usize> {
        let current = self.notes.get(i)?;
        let note = Note {
            start,
            key,
            ..*current
        };
        if !note.is_valid() {
            return None;
        }
        if start == current.start {
            Arc::make_mut(&mut self.notes)[i] = note;
            return Some(i);
        }
        Arc::make_mut(&mut self.notes).remove(i);
        self.add_note(note)
    }

    /// Sets note `i`'s length; `false` (and no change) if there is no note `i` or the
    /// length is invalid.
    pub fn resize_note(&mut self, i: usize, len: u32) -> bool {
        let Some(note) = self.notes.get(i) else {
            return false;
        };
        let resized = Note { len, ..*note };
        if !resized.is_valid() {
            return false;
        }
        Arc::make_mut(&mut self.notes)[i] = resized;
        true
    }

    /// Removes and returns note `i`.
    pub fn remove_note(&mut self, i: usize) -> Option<Note> {
        (i < self.notes.len()).then(|| Arc::make_mut(&mut self.notes).remove(i))
    }

    /// Adds `notes`, each after any already starting at its tick, in order; returns their
    /// indices, in the same order. `None` (and no change) if any is invalid.
    pub fn add_notes(&mut self, notes: &[Note]) -> Option<Vec<usize>> {
        if !notes.iter().all(Note::is_valid) {
            return None;
        }
        if notes.is_empty() {
            return Some(Vec::new());
        }
        let all = Arc::make_mut(&mut self.notes);
        let mut placed: Vec<usize> = Vec::with_capacity(notes.len());
        for &note in notes {
            let at = all.partition_point(|n| n.start <= note.start);
            all.insert(at, note);
            for i in &mut placed {
                if *i >= at {
                    *i += 1;
                }
            }
            placed.push(at);
        }
        Some(placed)
    }

    /// Removes the notes at `indices` and returns them, in the track's order. Indices past
    /// the last note are left out.
    pub fn remove_notes(&mut self, indices: &[usize]) -> Vec<Note> {
        if !indices.iter().any(|&i| i < self.notes.len()) {
            return Vec::new();
        }
        let mut gone = vec![false; self.notes.len()];
        for &i in indices {
            if let Some(flag) = gone.get_mut(i) {
                *flag = true;
            }
        }
        let mut removed = Vec::new();
        let mut i = 0;
        Arc::make_mut(&mut self.notes).retain(|note| {
            let keep = !gone[i];
            i += 1;
            if !keep {
                removed.push(*note);
            }
            keep
        });
        removed
    }

    /// Applies `edit` to each note at `indices` (without repeats), all at once; returns
    /// their new indices, in the same order. `None` (and no change) if an index is past
    /// the last note or an edited note is invalid. If every edited note keeps its start,
    /// each keeps its place; otherwise the edited notes go, in order, after the notes
    /// already starting where they land.
    pub fn edit_notes(
        &mut self,
        indices: &[usize],
        mut edit: impl FnMut(Note) -> Note,
    ) -> Option<Vec<usize>> {
        let edited: Vec<Note> = indices
            .iter()
            .map(|&i| self.notes.get(i).map(|&note| edit(note)))
            .collect::<Option<_>>()?;
        if !edited.iter().all(Note::is_valid) {
            return None;
        }
        if edited.is_empty() {
            return Some(Vec::new());
        }
        if indices
            .iter()
            .zip(&edited)
            .all(|(&i, note)| self.notes[i].start == note.start)
        {
            let all = Arc::make_mut(&mut self.notes);
            for (&i, &note) in indices.iter().zip(&edited) {
                all[i] = note;
            }
            return Some(indices.to_vec());
        }
        self.remove_notes(indices);
        self.add_notes(&edited)
    }

    /// Checks the invariants listed on [`Track`].
    pub fn check(&self) -> Result<(), SongError> {
        if let Some(note) = self.notes.iter().find(|n| !n.is_valid()) {
            return Err(SongError::InvalidNote(*note));
        }
        if !self.notes.is_sorted_by_key(|n| n.start) {
            return Err(SongError::NotesUnsorted);
        }
        if !GAIN_DB_RANGE.contains(&self.gain_db) {
            return Err(SongError::GainOutOfRange(self.gain_db));
        }
        if !PAN_RANGE.contains(&self.pan) {
            return Err(SongError::PanOutOfRange(self.pan));
        }
        if self.colour >= TRACK_COLOURS {
            return Err(SongError::ColourOutOfRange(self.colour));
        }
        mix::check_track(&self.eq, &self.compressor, self.all_sends_db())
            .map_err(SongError::Mix)?;
        self.automation.check(u32::MAX)?;
        self.instrument.check().map_err(SongError::Instrument)
    }

    /// The track's mixer strip (MVP design §4.3) at `sample_rate`: its gain, with its pan
    /// as a constant-power balance (each side −3 dB at the centre), silent if muted or if
    /// other tracks are soloed (`any_solo`) and this one isn't; its sends after them; and
    /// its rotary speaker's, EQ's and compressor's coefficients. An automated gain, pan or
    /// send follows its line in place of the fader or knob, which the engine applies after
    /// the strip: here it counts as 0 dB, or as both sides at full.
    pub fn strip(&self, any_solo: bool, sample_rate: f32) -> Strip {
        let (gain_l, gain_r) = if self.mute || (any_solo && !self.solo) {
            (0.0, 0.0)
        } else {
            let automated = |param| self.automation.is_automated(param);
            let level = if automated(Param::Gain) {
                1.0
            } else {
                db_to_gain(self.gain_db)
            };
            let (left, right) = if automated(Param::Pan) {
                (1.0, 1.0)
            } else {
                balance(self.pan)
            };
            (level * left, level * right)
        };
        Strip {
            gain_l,
            gain_r,
            sends: std::array::from_fn(|bus| {
                if self.automation.is_automated(Param::Send(bus as u8)) {
                    1.0
                } else {
                    send_gain(self.all_sends_db()[bus])
                }
            }),
            rotary: RotaryCoefficients::new(self.rotary, sample_rate),
            eq: EqCoefficients::new(self.eq, sample_rate),
            compressor: self.compressor.coefficients(sample_rate),
            settings: EffectSettings {
                eq: self.eq,
                compressor: self.compressor,
            },
        }
    }
}

/// A song: its tempo, time signatures, swing, length, loop range, scales, master gain and
/// effects, returns and tracks (design §10; MVP design §3.1).
///
/// Invariants, kept by the methods and checked when deserialising: every tempo in
/// [`BPM_RANGE`], the changes after the start each later than the one before; valid time
/// signatures, the changes after the start each at a later bar than the one before; a
/// swing amount in [`swing::AMOUNT_RANGE`]; a length of whole bars, at least one,
/// reaching the end of the bar the last note ends in, past the last tempo change, over
/// the last signature or scale change's first bar and to the last automation point
/// ([`Project::min_length`]); a loop range that starts before it ends; scale roots below
/// 12, the scale changes after the start each at a later bar than the one before;
/// dismissed hints of pitch classes below 12; the master gain in
/// [`GAIN_DB_RANGE`]; the master's effects and the returns within their ranges ([`mix`]);
/// 1 to [`MAX_TRACKS`] valid tracks, whose notes end by the last whole bar
/// ([`Meter::max_length`]), past which the song can't run, and whose automation points lie
/// in the song, at or before its end. A file whose
/// notes, tempo, signature or scale changes or points run past its length (saved before the
/// length followed them) opens with the length grown.
///
/// While looping is off, the project keeps the range Loop comes back with, which bar
/// edits move as they move the loop ([`Project::kept_loop_range`]). It isn't part of the
/// song: it isn't saved, and projects differing only in it are equal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawProject")]
pub struct Project {
    #[serde(flatten)]
    tempo: Tempo,
    #[serde(flatten)]
    meter: Meter,
    /// Left out of the file while off, so such a song saves as before.
    #[serde(skip_serializing_if = "Option::is_none")]
    swing: Option<Swing>,
    /// In ticks.
    length: u32,
    loop_range: Option<(u32, u32)>,
    #[serde(flatten)]
    scales: Scales,
    /// Sorted, each once; left out of the file while empty, so such a song saves as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dismissed_hints: Vec<Hint>,
    master_gain_db: f32,
    #[serde(skip_serializing_if = "mix::is_default")]
    master: MasterBus,
    #[serde(skip_serializing_if = "mix::is_default")]
    returns: Returns,
    tracks: Vec<Track>,
    /// The master's (and later the returns') lanes; left out of the file while empty.
    #[serde(skip_serializing_if = "BusAutomation::is_empty")]
    bus_automation: BusAutomation,
    #[serde(skip)]
    kept_loop: KeptLoop,
}

/// The loop range kept while looping is off, for switching it back on. A wrapper equal to
/// any other, so [`Project`] can derive its comparison and still leave it out: a project
/// differing only in it has no change to save or undo, and a field added to [`Project`]
/// later is compared without anyone having to remember a hand-written `PartialEq`.
#[derive(Clone, Copy, Debug, Default)]
struct KeptLoop(Option<(u32, u32)>);

impl PartialEq for KeptLoop {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Deserialize)]
struct RawProject {
    bpm: f64,
    #[serde(default)]
    tempo_ramp: bool,
    #[serde(default)]
    tempo_changes: Vec<TempoChange>,
    time_signature: TimeSignature,
    #[serde(default)]
    signature_changes: Vec<SignatureChange>,
    #[serde(default)]
    swing: Option<Swing>,
    length: u32,
    loop_range: Option<(u32, u32)>,
    scale: Option<Scale>,
    #[serde(default)]
    scale_changes: Vec<ScaleChange>,
    #[serde(default)]
    dismissed_hints: Vec<Hint>,
    master_gain_db: f32,
    #[serde(default)]
    master: MasterBus,
    #[serde(default)]
    returns: Returns,
    tracks: Vec<Track>,
    #[serde(default)]
    bus_automation: BusAutomation,
}

impl TryFrom<RawProject> for Project {
    type Error = SongError;

    fn try_from(mut raw: RawProject) -> Result<Self, SongError> {
        raw.dismissed_hints.sort_unstable();
        raw.dismissed_hints.dedup();
        let mut project = Project {
            tempo: Tempo::with_changes(raw.bpm, raw.tempo_ramp, raw.tempo_changes),
            meter: Meter::with_changes(raw.time_signature, raw.signature_changes)?,
            swing: raw.swing,
            length: raw.length,
            loop_range: raw.loop_range,
            scales: Scales::with_changes(raw.scale, raw.scale_changes)?,
            dismissed_hints: raw.dismissed_hints,
            master_gain_db: raw.master_gain_db,
            master: raw.master,
            returns: raw.returns,
            tracks: raw.tracks,
            bus_automation: raw.bus_automation,
            kept_loop: KeptLoop::default(),
        };
        project.check()?;
        project.fit_length();
        Ok(project)
    }
}

/// A POC project, as version 1 files hold it.
#[derive(Deserialize)]
pub(crate) struct ProjectV1 {
    bpm: f64,
    loop_range: Option<(u32, u32)>,
    master_gain_db: f32,
    tracks: Vec<TrackV1>,
}

#[derive(Deserialize)]
struct TrackV1 {
    name: String,
    instrument: InstrumentV1,
    notes: Vec<Note>,
    gain_db: f32,
    pan: f32,
    mute: bool,
    solo: bool,
}

impl TryFrom<ProjectV1> for Project {
    type Error = SongError;

    /// The POC project in version 2 (MVP design §3.4): in 4/4, running to the end of the
    /// bar its last note ends in and at least [`DEFAULT_BARS`] bars, without a scale, with
    /// its tracks' colours given out in turn, and with every effect off. Each instrument
    /// becomes one zone over every key and velocity, holding the POC sound unchanged.
    fn try_from(v1: ProjectV1) -> Result<Self, SongError> {
        let tracks = v1
            .tracks
            .into_iter()
            .enumerate()
            .map(|(i, track)| {
                Track::try_from(RawTrack {
                    name: track.name,
                    colour: (i % usize::from(TRACK_COLOURS)) as u8,
                    instrument: track.instrument.try_into().map_err(SongError::Instrument)?,
                    notes: track.notes,
                    gain_db: track.gain_db,
                    pan: track.pan,
                    mute: track.mute,
                    solo: track.solo,
                    rotary: RotaryParams::default(),
                    eq: EqParams::default(),
                    compressor: CompressorSettings::default(),
                    sends_db: NO_SENDS,
                    extra_sends_db: NO_SENDS,
                    automation: Automation::default(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let meter = Meter::new(TimeSignature::FOUR_FOUR);
        let bar = TimeSignature::FOUR_FOUR.bar();
        let last_end = tracks
            .iter()
            .flat_map(|track| track.notes.iter())
            .map(Note::end)
            .max()
            .unwrap_or(0);
        let bars = last_end.div_ceil(bar).max(DEFAULT_BARS);
        let project = Project {
            tempo: Tempo::new(v1.bpm),
            // A last note in the final, partial bar of the tick range ends the song at the
            // last whole bar.
            length: bars.checked_mul(bar).unwrap_or(meter.max_length()),
            meter,
            swing: None,
            loop_range: v1.loop_range,
            scales: Scales::default(),
            dismissed_hints: Vec::new(),
            master_gain_db: v1.master_gain_db,
            master: MasterBus::default(),
            returns: Returns::default(),
            tracks,
            bus_automation: BusAutomation::default(),
            kept_loop: KeptLoop::default(),
        };
        project.check()?;
        Ok(project)
    }
}

impl Default for Project {
    /// One empty "Init" track at 120 BPM throughout, in 4/4, [`DEFAULT_BARS`] long,
    /// without a loop or a scale, the master at 0 dB, and every effect off.
    fn default() -> Self {
        Project {
            tempo: Tempo::new(DEFAULT_BPM),
            meter: Meter::new(TimeSignature::FOUR_FOUR),
            swing: None,
            length: DEFAULT_BARS * TimeSignature::FOUR_FOUR.bar(),
            loop_range: None,
            scales: Scales::default(),
            dismissed_hints: Vec::new(),
            master_gain_db: 0.0,
            master: MasterBus::default(),
            returns: Returns::default(),
            tracks: vec![Track::new("Track 1", Instrument::init())],
            bus_automation: BusAutomation::default(),
            kept_loop: KeptLoop::default(),
        }
    }
}

impl Project {
    /// Checks the invariants listed on [`Project`], its tracks' included.
    fn check(&self) -> Result<(), SongError> {
        self.meter.check()?;
        self.tempo.check(self.meter.max_length())?;
        if let Some(swing) = self.swing
            && !swing::AMOUNT_RANGE.contains(&swing.amount)
        {
            return Err(SongError::SwingAmount(swing.amount));
        }
        if !self.is_whole_bars(self.length) {
            return Err(SongError::Length(self.length));
        }
        if let Some((start, end)) = self.loop_range
            && start >= end
        {
            return Err(SongError::LoopBackwards(start, end));
        }
        if let Some(root) = self
            .scales
            .changes()
            .find_map(|c| c.scale.filter(|s| s.root >= 12))
        {
            return Err(SongError::ScaleRoot(root.root));
        }
        if self.last_scale_end(&self.meter).is_none() {
            return Err(SongError::ScaleChange(self.scales.last_bar()));
        }
        if let Some(hint) = self.dismissed_hints.iter().find(|h| h.pitch_class() >= 12) {
            return Err(SongError::HintPitchClass(hint.pitch_class()));
        }
        if !GAIN_DB_RANGE.contains(&self.master_gain_db) {
            return Err(SongError::MasterGainOutOfRange(self.master_gain_db));
        }
        self.master.check().map_err(SongError::Mix)?;
        self.returns.check().map_err(SongError::Mix)?;
        if !(1..=MAX_TRACKS).contains(&self.tracks.len()) {
            return Err(SongError::TrackCount(self.tracks.len()));
        }
        self.tracks.iter().try_for_each(Track::check)?;
        if let Some(bus) = self.missing_return(&self.returns) {
            return Err(SongError::SendToMissingReturn(bus));
        }
        // The song can't run past its last whole bar, so playback would never reach a note
        // there.
        let last = self.meter.max_length();
        let mut notes = self.tracks.iter().flat_map(|track| track.notes.iter());
        if let Some(note) = notes.find(|note| note.end() > last) {
            return Err(SongError::NotePastLastBar(*note));
        }
        self.tracks
            .iter()
            .try_for_each(|track| track.automation.check(last))?;
        // Every line's points first: a line saved without any is refused there. Then a
        // return's lane only for a return the song has, of its kind.
        self.bus_automation.check(last)?;
        if let Some(param) = (self.bus_automation.automated()).find(|&p| !self.has_bus_param(p)) {
            let point = self.bus_automation.line(param).points()[0];
            return Err(SongError::BusAutomation(param, point));
        }
        Ok(())
    }

    /// Whether `ticks` is a whole number of bars, at least one.
    fn is_whole_bars(&self, ticks: u32) -> bool {
        ticks > 0 && self.meter.is_bar_line(ticks)
    }

    /// The tempo at the start and its changes.
    pub fn tempo(&self) -> &Tempo {
        &self.tempo
    }

    /// The time signature at the start and its changes.
    pub fn meter(&self) -> &Meter {
        &self.meter
    }

    /// Sets the time signatures; `false` (and no change) if a signature isn't valid, a
    /// change's first bar runs past the last tick, or the last whole bar
    /// ([`Meter::max_length`]) comes before a tempo change, a note's end or an automation
    /// point. The bar lines move over the same music: notes, tempo changes, points and the
    /// loop keep their ticks, and the length keeps its number of bars, grown if the notes
    /// or the changes run past them.
    pub fn set_meter(&mut self, meter: Meter) -> bool {
        // Before anything takes a bar's length, which an invalid signature hasn't.
        if meter.check().is_err() {
            return false;
        }
        let last = meter.max_length();
        let last_end = self.notes().map(Note::end).max().unwrap_or(0);
        let strands = self.tempo.last_tick() >= last || last_end > last;
        if strands || self.last_point() > last || self.last_scale_end(&meter).is_none() {
            return false;
        }
        let bars = self.meter.bar(self.length);
        self.length = meter.bar_tick(bars).unwrap_or(last);
        self.meter = meter;
        self.fit_length();
        true
    }

    /// Sets the time signature from the bar starting at `tick` on: the change there (the
    /// start's at 0), or a new one. The changes after it keep their bars. `false` (and no
    /// change) unless the signature is valid and `tick` a bar line before the song's end,
    /// or as [`Project::set_meter`] refuses.
    pub fn set_time_signature(&mut self, tick: u32, sig: TimeSignature) -> bool {
        if !sig.is_valid() || tick >= self.length || !self.meter.is_bar_line(tick) {
            return false;
        }
        let mut meter = self.meter.clone();
        meter.set(self.meter.bar(tick), sig);
        self.set_meter(meter)
    }

    /// Adds a time signature change at the bar starting at `tick`, in the signature
    /// already in effect there, so no bar moves until it is set; `false` (and no change)
    /// if a change, the start's included, is there already, or `tick` is no bar line
    /// before the song's end.
    pub fn add_signature_change(&mut self, tick: u32) -> bool {
        let at = self.meter.at(tick);
        at.tick != tick && self.set_time_signature(tick, at.signature)
    }

    /// Moves the time signature change at `from` to the bar line `to` of the bars it would
    /// leave without it, keeping the other changes' bars; `false` (and no change) unless
    /// there is one after the start at `from`, and `to` is after the start, before the
    /// song's end and free of another, or as [`Project::set_meter`] refuses.
    pub fn move_signature_change(&mut self, from: u32, to: u32) -> bool {
        let change = self.meter.at(from);
        if from == 0 || change.tick != from {
            return false;
        }
        let bars = self.meter.bar(self.length);
        let mut meter = self.meter.clone();
        meter.remove(change.bar);
        let bar = meter.bar(to);
        if meter.at(to).tick == to || !meter.is_bar_line(to) || bar >= bars {
            return false;
        }
        meter.set(bar, change.signature);
        self.set_meter(meter)
    }

    /// Removes the time signature change at `tick`, the bars after it keeping their
    /// numbers; `false` (and no change) if there is none after the start there, or as
    /// [`Project::set_meter`] refuses.
    pub fn remove_signature_change(&mut self, tick: u32) -> bool {
        let change = self.meter.at(tick);
        let mut meter = self.meter.clone();
        change.tick == tick && meter.remove(change.bar) && self.set_meter(meter)
    }

    /// Every note of every track.
    fn notes(&self) -> impl Iterator<Item = &Note> {
        self.tracks.iter().flat_map(|track| track.notes.iter())
    }

    /// The song's length, in ticks.
    pub fn length(&self) -> u32 {
        self.length
    }

    /// Sets the length, in ticks; `false` (and no change) unless it is whole bars, at
    /// least [`Project::min_length`].
    pub fn set_length(&mut self, length: u32) -> bool {
        if !self.is_whole_bars(length) || length < self.min_length() {
            return false;
        }
        self.length = length;
        true
    }

    /// The shortest length the song can have: whole bars, at least one, reaching the end
    /// of the bar its last note ends in, past its last tempo change, over its last time
    /// signature or scale change's first bar, and to its last automation point.
    pub fn min_length(&self) -> u32 {
        let last_end = self
            .notes()
            .map(Note::end)
            .max()
            .unwrap_or(0)
            .max(self.tempo.last_tick() + 1)
            .max(self.meter.last_bar_end())
            .max(self.last_scale_end(&self.meter).unwrap_or(0))
            .max(self.last_point());
        // The bar line at or after it, at least bar 1's end; a note ending in the last bar
        // a u32 can hold gets that bar.
        let bars = self.meter.bar(last_end.saturating_sub(1)) + 1;
        self.meter.bar_tick(bars).unwrap_or(self.meter.max_length())
    }

    /// The last automation point's tick, of any track or bus: 0 without points.
    fn last_point(&self) -> u32 {
        let ticks = self.tracks.iter().map(|t| t.automation.last_tick());
        ticks
            .max()
            .unwrap_or(0)
            .max(self.bus_automation.last_tick())
    }

    /// Grows the length to [`Project::min_length`] if a note runs past it; true if it grew.
    pub fn fit_length(&mut self) -> bool {
        let min = self.min_length();
        if self.length >= min {
            return false;
        }
        self.length = min;
        true
    }

    /// Where the last scale change's first bar ends in `meter`'s bars (the first bar's end
    /// without changes); none past the last tick.
    fn last_scale_end(&self, meter: &Meter) -> Option<u32> {
        meter.bar_tick(self.scales.last_bar().checked_add(1)?)
    }

    /// The swing, if it is on.
    pub fn swing(&self) -> Option<Swing> {
        self.swing
    }

    /// Switches swing on, at its amount clamped to [`swing::AMOUNT_RANGE`], or off; `false`
    /// (and no change) for a NaN amount.
    pub fn set_swing(&mut self, swing: Option<Swing>) -> bool {
        if swing.is_some_and(|s| s.amount.is_nan()) {
            return false;
        }
        self.swing = swing.map(|s| Swing {
            amount: s
                .amount
                .clamp(*swing::AMOUNT_RANGE.start(), *swing::AMOUNT_RANGE.end()),
            ..s
        });
        true
    }

    /// Where `tick` plays, in ticks, unrounded: swung if the song swings.
    fn played_tick(&self, tick: u32) -> f64 {
        self.swing
            .map_or(f64::from(tick), |swing| swing.warp(&self.meter, tick))
    }

    /// Track `track`'s notes as they play, on the nearest ticks: swung if the song swings,
    /// for MIDI export. The swing never reorders them. A note whose ends round to one
    /// tick keeps that end and starts a tick before, so it stays inside the song.
    pub fn played_notes(&self, track: usize) -> Cow<'_, [Note]> {
        let notes = self.tracks[track].notes();
        if self.swing.is_none() {
            return Cow::Borrowed(notes);
        }
        let at = |tick| self.played_tick(tick).round() as u32;
        let swung = notes.iter().map(|note| {
            // A note ends on a tick past 0, and the warp never moves a tick earlier.
            let end = at(note.end());
            let start = at(note.start).min(end - 1);
            Note {
                start,
                len: end - start,
                ..*note
            }
        });
        Cow::Owned(swung.collect())
    }

    /// The note written that plays as `played`, recorded against the song timed by
    /// `tempo`: the swing undone on each end's unrounded tick, then rounded once, as
    /// [`Played::note`] rounds.
    pub fn written(&self, played: &Played, tempo: &TempoMap) -> Note {
        played.note_at(|sample| {
            let tick = tempo.tick(sample);
            self.swing
                .map_or(tick, |swing| swing.unwarp(&self.meter, tick))
        })
    }

    /// The scale at the start and its changes.
    pub fn scales(&self) -> &Scales {
        &self.scales
    }

    /// The scale at `tick`: the one of the bar it falls in.
    pub fn scale_at(&self, tick: u32) -> Option<Scale> {
        self.scales.at_bar(self.meter.bar(tick)).scale
    }

    /// The ticks the scale in effect in bar `bar` holds for: from its change's bar to the
    /// next change's, or to the last tick after the last change.
    pub fn scale_stretch(&self, bar: u32) -> Range<u32> {
        let bars = self.scales.stretch(bar);
        let tick = |bar| self.meter.bar_tick(bar).unwrap_or(u32::MAX);
        tick(bars.start)..tick(bars.end)
    }

    /// Sets or clears the scale from bar `bar` (counted from 0) on: the change there (the
    /// start's at 0), or a new one. The changes after it keep their bars. `false` (and no
    /// change) if its root is not a pitch class or the bar is past the song's last.
    pub fn set_scale(&mut self, bar: u32, scale: Option<Scale>) -> bool {
        if scale.is_some_and(|s| s.root >= 12) || bar >= self.meter.bar(self.length) {
            return false;
        }
        self.scales.set(bar, scale);
        true
    }

    /// Adds a scale change at bar `bar`, in the scale already in effect there, so nothing
    /// changes until it is set; `false` (and no change) if a change, the start's included,
    /// is there already, or the bar is past the song's last.
    pub fn add_scale_change(&mut self, bar: u32) -> bool {
        let at = self.scales.at_bar(bar);
        at.bar != bar && self.set_scale(bar, at.scale)
    }

    /// Moves the scale change at bar `from` to bar `to`; `false` (and no change) unless
    /// there is one after the start at `from`, and `to` is after the start, within the
    /// song and free of another.
    pub fn move_scale_change(&mut self, from: u32, to: u32) -> bool {
        let change = self.scales.at_bar(from);
        let taken = to != from && self.scales.at_bar(to).bar == to;
        let outside = to == 0 || to >= self.meter.bar(self.length);
        if from == 0 || change.bar != from || taken || outside {
            return false;
        }
        self.scales.remove(from);
        self.scales.set(to, change.scale);
        true
    }

    /// Removes the scale change at bar `bar`; `false` (and no change) if there is none
    /// after the start there.
    pub fn remove_scale_change(&mut self, bar: u32) -> bool {
        self.scales.remove(bar)
    }

    /// The hints dismissed for the song, sorted.
    pub fn dismissed_hints(&self) -> &[Hint] {
        &self.dismissed_hints
    }

    /// Dismisses `hint` for the song; `false` (and no change) if it already is, or its pitch
    /// class is not one.
    pub fn dismiss_hint(&mut self, hint: Hint) -> bool {
        match self.dismissed_hints.binary_search(&hint) {
            Err(at) if hint.pitch_class() < 12 => {
                self.dismissed_hints.insert(at, hint);
                true
            }
            _ => false,
        }
    }

    /// Brings back every hint dismissed for the song.
    pub fn restore_hints(&mut self) {
        self.dismissed_hints.clear();
    }

    /// Sets the tempo from `tick` on, clamped to [`BPM_RANGE`]: the change there (the
    /// start's at 0), or a new one. `false` (and no change) for a NaN or a tick at or past
    /// the song's end.
    pub fn set_tempo(&mut self, tick: u32, bpm: f64) -> bool {
        if bpm.is_nan() || tick >= self.length {
            return false;
        }
        self.tempo.set(tick, bpm);
        true
    }

    /// Adds a tempo change at `tick` at the tempo already there, gliding on if a ramp is,
    /// so nothing moves until its tempo is set; `false` (and no change) if a change, the
    /// start's included, is there already, or `tick` is at or past the song's end.
    pub fn add_tempo_change(&mut self, tick: u32) -> bool {
        let at = self.tempo.at(tick);
        if at.tick == tick || !self.set_tempo(tick, self.tempo.bpm_at(tick)) {
            return false;
        }
        // A change inside a ramp has the ramp's next change after it.
        self.tempo.set_ramp(tick, at.ramp);
        true
    }

    /// Makes the tempo change at `tick` (the start's at 0) glide to the next one, or step;
    /// `false` (and no change) if there is none there, or it is the last: nothing follows
    /// it to glide to.
    pub fn set_tempo_ramp(&mut self, tick: u32, ramp: bool) -> bool {
        self.tempo.at(tick).tick == tick && self.tempo.set_ramp(tick, ramp)
    }

    /// Moves the tempo change at `from` to `to`; `false` (and no change) unless there is
    /// one after the start at `from`, and `to` is after the start, before the song's end
    /// and free of another.
    pub fn move_tempo_change(&mut self, from: u32, to: u32) -> bool {
        let change = self.tempo.at(from);
        let taken = to != from && self.tempo.at(to).tick == to;
        if from == 0 || change.tick != from || to == 0 || to >= self.length || taken {
            return false;
        }
        self.tempo.move_change(from, to);
        true
    }

    /// Removes the tempo change at `tick`; `false` if there is none after the start
    /// there.
    pub fn remove_tempo_change(&mut self, tick: u32) -> bool {
        self.tempo.remove(tick)
    }

    /// Sets track `track`'s `param` point at `tick` to `value`, clamped to
    /// [`Param::range`]: the point there, or a new one. `false` (and no change) for a NaN,
    /// a track the project lacks, a tick past the song's end, a send to a return the song
    /// lacks, or an effect setting a track doesn't have (a return's).
    pub fn set_point(&mut self, track: usize, param: Param, tick: u32, value: f32) -> bool {
        let range = param.range();
        // A send to a return the song has, and only a track's own effects.
        let missing = match param {
            Param::Send(n) => usize::from(n) >= self.returns.count(),
            Param::Effect(e) => e.index() >= EffectParam::TRACK,
            _ => false,
        };
        match self.tracks.get_mut(track) {
            Some(track) if !value.is_nan() && tick <= self.length && !missing => {
                let value = value.clamp(*range.start(), *range.end());
                track.automation.line_mut(param).set(tick, value);
                true
            }
            _ => false,
        }
    }

    /// Moves track `track`'s `param` point at `from` to `to`, its value clamped as
    /// [`Project::set_point`] clamps it; `false` (and no change) unless there is a point at
    /// `from`, and `to` is in the song, free of another and not a NaN.
    pub fn move_point(&mut self, track: usize, param: Param, from: u32, to: Point) -> bool {
        let Some(line) = self.tracks.get(track).map(|t| t.automation.line(param)) else {
            return false;
        };
        let at = |tick| {
            (line.points())
                .binary_search_by_key(&tick, |p| p.tick)
                .is_ok()
        };
        let free = to.tick == from || !at(to.tick);
        if !at(from) || !free || to.tick > self.length || to.value.is_nan() {
            return false;
        }
        self.tracks[track].automation.line_mut(param).remove(from);
        self.set_point(track, param, to.tick, to.value)
    }

    /// Removes track `track`'s `param` point at `tick`; `false` if there is none.
    pub fn remove_point(&mut self, track: usize, param: Param, tick: u32) -> bool {
        (self.tracks.get_mut(track)).is_some_and(|t| t.automation.line_mut(param).remove(tick))
    }

    /// The buses' automation: the master's lanes.
    pub fn bus_automation(&self) -> &BusAutomation {
        &self.bus_automation
    }

    /// Whether the song has `param`'s setting: the master's always, and a return's only on a
    /// return it has, of the return's kind.
    pub fn has_bus_param(&self, param: BusParam) -> bool {
        bus_param_fits(&self.returns, param)
    }

    /// `param`'s setting where no line moves it, as its line holds it: the master fader,
    /// or the effect's setting (log₂ of it for one on a log scale).
    pub fn bus_setting(&self, param: BusParam) -> f32 {
        match param {
            BusParam::MasterGain => self.master_gain_db,
            BusParam::Master(e) => {
                let m = &self.master;
                let value = (e.eq_value(&m.eq))
                    .or_else(|| e.compressor_value(&m.compressor))
                    .unwrap_or(0.0);
                e.to_line(value)
            }
            BusParam::Return(n, e) => {
                let value = match return_bus(&self.returns, usize::from(n)) {
                    Some(ReturnKind::Reverb(params)) => e.reverb_value(&params),
                    Some(ReturnKind::Delay(params)) => match e {
                        EffectParam::Feedback => Some(params.feedback),
                        EffectParam::HighCutHz => Some(params.high_cut_hz),
                        _ => None,
                    },
                    None => None,
                };
                e.to_line(value.unwrap_or(*e.value_range().start()))
            }
        }
    }

    /// Sets the buses' `param` point at `tick` to `value`, clamped to [`BusParam::range`],
    /// as [`Project::set_point`] sets a track's; `false` (and no change) for a setting the
    /// song lacks ([`Project::has_bus_param`]).
    pub fn set_bus_point(&mut self, param: BusParam, tick: u32, value: f32) -> bool {
        if value.is_nan() || tick > self.length || !self.has_bus_param(param) {
            return false;
        }
        let range = param.range();
        let value = value.clamp(*range.start(), *range.end());
        self.bus_automation
            .edit(param, |line| line.set(tick, value));
        true
    }

    /// Moves the buses' `param` point at `from` to `to`, as [`Project::move_point`] moves
    /// a track's.
    pub fn move_bus_point(&mut self, param: BusParam, from: u32, to: Point) -> bool {
        let line = self.bus_automation.line(param);
        let at = |tick| {
            (line.points())
                .binary_search_by_key(&tick, |p| p.tick)
                .is_ok()
        };
        let free = to.tick == from || !at(to.tick);
        if !at(from) || !free || to.tick > self.length || to.value.is_nan() {
            return false;
        }
        self.bus_automation.edit(param, |line| line.remove(from));
        self.set_bus_point(param, to.tick, to.value)
    }

    /// Removes the buses' `param` point at `tick`; `false` if there is none.
    pub fn remove_bus_point(&mut self, param: BusParam, tick: u32) -> bool {
        self.bus_automation.edit(param, |line| line.remove(tick))
    }

    /// The loop's start and end, in ticks.
    pub fn loop_range(&self) -> Option<(u32, u32)> {
        self.loop_range
    }

    /// Sets or clears the loop; `false` (and no change) if it would not start before it
    /// ends. Clearing it keeps its range to come back with ([`Project::kept_loop_range`]);
    /// setting one drops the kept range.
    pub fn set_loop_range(&mut self, range: Option<(u32, u32)>) -> bool {
        if range.is_some_and(|(start, end)| start >= end) {
            return false;
        }
        if range.is_some() {
            self.kept_loop = KeptLoop(None);
        } else if self.loop_range.is_some() {
            self.kept_loop = KeptLoop(self.loop_range);
        }
        self.loop_range = range;
        true
    }

    /// While looping is off, the range it last had, for switching it back on; bar edits
    /// move it as they move the loop. Not saved, and not compared.
    pub fn kept_loop_range(&self) -> Option<(u32, u32)> {
        self.kept_loop.0
    }

    pub fn master_gain_db(&self) -> f32 {
        self.master_gain_db
    }

    /// Sets the master gain in dB, clamped to [`GAIN_DB_RANGE`]. A NaN leaves it
    /// unchanged.
    pub fn set_master_gain_db(&mut self, db: f32) {
        if !db.is_nan() {
            self.master_gain_db = db.clamp(*GAIN_DB_RANGE.start(), *GAIN_DB_RANGE.end());
        }
    }

    /// The master's EQ, compressor and limiter.
    pub fn master_bus(&self) -> &MasterBus {
        &self.master
    }

    /// Sets the master's EQ, compressor and limiter; `false` (and no change) if a setting
    /// is out of its range.
    pub fn set_master_bus(&mut self, master: MasterBus) -> bool {
        if master.check().is_err() {
            return false;
        }
        self.master = master;
        true
    }

    /// The reverb and delay returns.
    pub fn returns(&self) -> &Returns {
        &self.returns
    }

    /// Sets the returns; `false` (and no change) if a setting is out of its range, or if a
    /// track sends to a return they lack ([`Project::remove_return`] takes the sends too).
    pub fn set_returns(&mut self, returns: Returns) -> bool {
        let lanes_fit = (self.bus_automation.automated()).all(|p| bus_param_fits(&returns, p));
        if returns.check().is_err() || self.missing_return(&returns).is_some() || !lanes_fit {
            return false;
        }
        self.returns = returns;
        true
    }

    /// Removes return `bus` (from 0), one after the reverb and the delay, and every
    /// track's send to it; the returns after it move up, their sends with them. `false`
    /// (and no change) if there is no such return.
    pub fn remove_return(&mut self, bus: usize) -> bool {
        let Some(i) = bus.checked_sub(2) else {
            return false;
        };
        if !self.returns.remove(i) {
            return false;
        }
        for track in &mut self.tracks {
            let sends = &mut track.extra_sends_db;
            sends[i..].rotate_left(1);
            sends[sends.len() - 1] = mix::SEND_OFF_DB;
            track.automation.remove_send(bus);
        }
        self.bus_automation.remove_return(bus);
        true
    }

    /// The first return a track sends to that `returns` lacks, from 0.
    fn missing_return(&self, returns: &Returns) -> Option<usize> {
        let used = |t: &Track, bus: usize| {
            t.all_sends_db()[bus] > mix::SEND_OFF_DB
                || t.automation.is_automated(Param::Send(bus as u8))
        };
        let mut sends = (self.tracks.iter())
            .flat_map(|t| (returns.count()..RETURNS).filter(move |&bus| used(t, bus)));
        sends.next()
    }

    /// The master's settings for the engine at `sample_rate`: its gain as a factor (1
    /// while its volume is automated, the engine applying the line after it, as a track's
    /// strip counts an automated gain), and its EQ, compressor and limiter coefficients.
    pub fn master_params(&self, sample_rate: f32) -> MasterParams {
        let automated = self.bus_automation.is_automated(BusParam::MasterGain);
        MasterParams {
            gain: if automated {
                1.0
            } else {
                db_to_gain(self.master_gain_db)
            },
            eq: EqCoefficients::new(self.master.eq, sample_rate),
            compressor: self.master.compressor.coefficients(sample_rate),
            limiter: LimiterCoefficients::new(self.master.limiter, sample_rate),
            settings: EffectSettings {
                eq: self.master.eq,
                compressor: self.master.compressor,
            },
        }
    }

    /// Every return's settings for the engine at `sample_rate`, in its order; a delay
    /// time set as a note value is timed at the start's tempo, and the engine times it
    /// again to the tempo at the playhead.
    pub fn return_params(&self, sample_rate: f32) -> [ReturnParams; RETURNS] {
        self.returns.params(self.tempo.at(0).bpm, sample_rate)
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn track_mut(&mut self, i: usize) -> Option<&mut Track> {
        self.tracks.get_mut(i)
    }

    /// Adds `track` after the others, in the colour after the last track's; returns its
    /// index, or `None` if the project already has [`MAX_TRACKS`] tracks or the track is
    /// invalid, its automation points included, which must lie by the song's last whole
    /// bar.
    pub fn add_track(&mut self, mut track: Track) -> Option<usize> {
        let last = self.meter.max_length();
        let valid = track.check().is_ok() && track.automation.check(last).is_ok();
        if self.tracks.len() >= MAX_TRACKS || !valid {
            return None;
        }
        track.colour = self
            .tracks
            .last()
            .map_or(0, |last| (last.colour + 1) % TRACK_COLOURS);
        self.tracks.push(track);
        Some(self.tracks.len() - 1)
    }

    /// Removes and returns track `i`, unless it is the only one.
    pub fn remove_track(&mut self, i: usize) -> Option<Track> {
        (self.tracks.len() > 1 && i < self.tracks.len()).then(|| self.tracks.remove(i))
    }

    /// Moves track `from` to place `to`, the tracks between shifting a place; `false` (and
    /// no change) if either is past the last track.
    pub fn move_track(&mut self, from: usize, to: usize) -> bool {
        let count = self.tracks.len();
        if from >= count || to >= count {
            return false;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        true
    }

    /// Inserts `bars` bars at the bar line `at` across every track, in the time signature
    /// before it (the start's at the start): the notes starting at or after it, the tempo,
    /// signature and scale changes and automation points there or later, and the loop's
    /// edges there or later (or the kept range's, while looping is off) move on by the bars'
    /// length, and the song grows as much. An automation line crossing `at` keeps a point
    /// there, so the new bars hold its value there ([`crate::automation::Line`]). `false`
    /// (and no change) unless `at` is a bar line within the song, `bars` at least one, and
    /// everything moved, the loop's edges included, still fits before the last tick.
    pub fn insert_bars(&mut self, at: u32, bars: u32) -> bool {
        let before = self.meter.at(at.saturating_sub(1));
        let Some(len) = bars.checked_mul(before.signature.bar()) else {
            return false;
        };
        let moves = |n: &Note| n.start >= at;
        let fits = self.length.checked_add(len).is_some()
            && self.tracks.iter().all(|t| {
                t.notes()
                    .iter()
                    .filter(|n| moves(n))
                    .all(|n| n.end().checked_add(len).is_some())
            })
            && [self.loop_range, self.kept_loop.0]
                .into_iter()
                .flatten()
                .flat_map(|(start, end)| [start, end])
                .all(|t| t < at || t.checked_add(len).is_some());
        if at > self.length || !self.meter.is_bar_line(at) || bars == 0 || !fits {
            return false;
        }
        for track in &mut self.tracks {
            let later: Vec<usize> = (0..track.notes().len())
                .filter(|&i| moves(&track.notes()[i]))
                .collect();
            track.edit_notes(&later, |n| Note {
                start: n.start + len,
                ..n
            });
            track.automation.insert(at, len);
        }
        self.bus_automation.insert(at, len);
        let shift = |t: u32| if t >= at { t + len } else { t };
        self.tempo.insert(at, len);
        let bar = self.meter.bar(at);
        self.meter.insert(bar, bars);
        self.scales.insert(bar, bars);
        let moved = |range: Option<(u32, u32)>| range.map(|(a, b)| (shift(a), shift(b)));
        self.loop_range = moved(self.loop_range);
        self.kept_loop = KeptLoop(moved(self.kept_loop.0));
        self.length += len;
        true
    }

    /// Deletes bars `start..end` across every track: the notes starting inside them go,
    /// the notes and tempo, signature and scale changes after them and the loop's edges (or
    /// the kept range's, while looping is off) move back by their length, and a note
    /// starting before them loses the part that lay inside. The tempo changes within them,
    /// their edges included, become one at `start` with the tempo in effect at `end`, and so
    /// do the signature and scale changes, so what follows keeps its tempo, signature and
    /// scale. The automation points inside them go and later ones move back; a line that
    /// reached into or over them gets a point at `start` with its value at `end`, so what
    /// follows keeps its levels ([`crate::automation::Line`]). The song shrinks as much, but
    /// keeps its last note's bar and at least one; a loop or kept range left with nothing in
    /// it goes.
    /// `false` (and no change) unless `start..end` are bar lines within the song.
    pub fn delete_bars(&mut self, start: u32, end: u32) -> bool {
        let on_bars = self.meter.is_bar_line(start) && self.meter.is_bar_line(end);
        if start >= end || end > self.length || !on_bars {
            return false;
        }
        let cut = end - start;
        let shift = |t: u32| match t {
            t if t <= start => t,
            t if t >= end => t - cut,
            _ => start,
        };
        for track in &mut self.tracks {
            let inside: Vec<usize> = (0..track.notes().len())
                .filter(|&i| (start..end).contains(&track.notes()[i].start))
                .collect();
            track.remove_notes(&inside);
            let all: Vec<usize> = (0..track.notes().len()).collect();
            track.edit_notes(&all, |n| {
                let first = shift(n.start);
                Note {
                    start: first,
                    len: shift(n.end()) - first,
                    ..n
                }
            });
            track.automation.delete(start, end);
        }
        self.bus_automation.delete(start, end);
        let moved = |range: Option<(u32, u32)>| {
            range
                .map(|(a, b)| (shift(a), shift(b)))
                .filter(|(a, b)| a < b)
        };
        self.loop_range = moved(self.loop_range);
        self.tempo.delete(start, end, self.length);
        let bar = |tick| self.meter.bar(tick);
        let (from, to, bars) = (bar(start), bar(end), bar(self.length));
        self.meter.delete(from, to, bars);
        self.scales.delete(from, to, bars);
        self.kept_loop = KeptLoop(moved(self.kept_loop.0));
        self.length -= cut;
        self.fit_length();
        true
    }

    /// Whether the song uses one of 0.5's features, which 0.4 would open and lose, so it
    /// must be saved as version 3 (v0.5 design §6); any of its instruments' counts too.
    /// Each feature adds its condition here as it lands: a rotary speaker's settings.
    pub fn needs_version_3(&self) -> bool {
        self.returns.count() > 2
            || self.swing.is_some()
            || self.scales.has_changes()
            || self.tempo.has_ramps()
            || !self.bus_automation.is_empty()
            || self.tracks.iter().any(|t| {
                t.instrument.needs_version_3()
                    || t.rotary != RotaryParams::default()
                    || t.automation.needs_version_3()
            })
    }

    /// Whether any track is soloed, which silences the others.
    pub fn any_solo(&self) -> bool {
        self.tracks.iter().any(|t| t.solo)
    }

    /// The notes as engine events, and the automation lines, at `sample_rate` (design §7),
    /// timed through the tempo. The notes swing if the song does; the automation, the
    /// end and the time signatures stay where they're written.
    pub fn compile(&self, sample_rate: f32) -> CompiledSong {
        let tempo = self.tempo.map(sample_rate);
        let at = |tick| tempo.sample(tick);
        // Unswung, the same rounding as `at`.
        let played = |tick| tempo.exact_sample(self.played_tick(tick)).round() as u64;
        let tracks: Vec<Box<[Event]>> = self
            .tracks
            .iter()
            .map(|track| {
                track
                    .notes
                    .iter()
                    .map(|note| {
                        let start = played(note.start);
                        Event {
                            at: start,
                            // From the rounded start to the rounded end, so a note that
                            // ends where the next one starts lets go on the same sample.
                            hold: played(note.end()) - start,
                            key: note.key,
                            vel: note.vel,
                        }
                    })
                    .collect()
            })
            .collect();
        let automation: Vec<[Box<[Knot]>; Param::COUNT]> = (self.tracks.iter())
            .map(|track| track.automation.compile(&self.tempo, &tempo))
            .collect();
        let bus = self.bus_automation.compile(&self.tempo, &tempo);
        let lfo_cycles = (automation.iter())
            .map(|lines| {
                std::array::from_fn(|n| {
                    RateCycles::new(&lines[Param::LfoRate(n as u8).index()], &tempo)
                })
            })
            .collect();
        let mut knots: Vec<u64> = (automation.iter().flatten().chain(&bus).flatten())
            .map(|knot| knot.at)
            .collect();
        knots.sort_unstable();
        knots.dedup();
        CompiledSong {
            tracks,
            automation,
            lfo_cycles,
            bus,
            knots: knots.into_boxed_slice(),
            end: at(self.length),
            tempo,
            meter: self.meter.clone(),
        }
    }

    /// The loop range in samples at `sample_rate`, for the engine.
    pub fn loop_samples(&self, sample_rate: f32) -> Option<(u64, u64)> {
        let tempo = self.tempo.map(sample_rate);
        self.loop_range
            .map(|(start, end)| (tempo.sample(start), tempo.sample(end)))
    }
}

/// Where place `i` ends up when the track at place `from` moves to place `to` and the
/// tracks between shift a place to make room.
pub fn moved_place(from: usize, to: usize, i: usize) -> usize {
    match i {
        i if i == from => to,
        i if from < to && (from + 1..=to).contains(&i) => i - 1,
        i if to < from && (to..from).contains(&i) => i + 1,
        i => i,
    }
}

/// A note for the engine: where it starts and how long its key stays down, in samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: u64,
    pub hold: u64,
    pub key: u8,
    pub vel: f32,
}

/// A project's notes in samples, for the engine (design §7). Immutable once built.
#[derive(Debug, PartialEq)]
pub struct CompiledSong {
    /// One list per track (the track's instrument slot), sorted by `at`.
    tracks: Vec<Box<[Event]>>,
    /// Per track, its lines in samples in [`Param::ALL`]'s order: empty where not
    /// automated.
    automation: Vec<[Box<[Knot]>; Param::COUNT]>,
    /// Per track, each LFO's rate line's cycles at its knots, for an LFO following the beat.
    lfo_cycles: Vec<[RateCycles; MAX_LFOS]>,
    /// The buses' lines in samples, in [`BusParam::ALL`]'s order.
    bus: [Box<[Knot]>; BusParam::COUNT],
    /// Every line's knots' samples, in order: blocks are cut there.
    knots: Box<[u64]>,
    end: u64,
    tempo: TempoMap,
    meter: Meter,
}

impl CompiledSong {
    /// Track `track`'s events, sorted by start; none for a track the song doesn't have.
    pub fn events(&self, track: usize) -> &[Event] {
        self.tracks.get(track).map_or(&[], |events| events)
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Track `track`'s automation at `sample`, which falls on `tick`: as left and right
    /// gains to put after its strip's, its gain line's level by the balance of its pan
    /// line; its sends' gains, to put after the strip's; its brightness in octaves; and
    /// its effects' lines' values. A line without points counts as 1 (or 0 octaves, or no
    /// value), and so does every line of a track the song doesn't have.
    pub(crate) fn automation(&self, track: usize, sample: u64, tick: f64) -> Lines {
        let Some(lines) = self.automation.get(track) else {
            return Lines::NONE;
        };
        let at = |param: Param| value_at_sample(&lines[param.index()], sample, tick);
        let level = at(Param::Gain).map_or(1.0, db_to_gain);
        let (left, right) = at(Param::Pan).map_or((1.0, 1.0), balance);
        Lines {
            gains: [level * left, level * right],
            sends: std::array::from_fn(|bus| at(Param::Send(bus as u8)).map_or(1.0, send_gain)),
            octaves: at(Param::Brightness).unwrap_or(0.0),
            lfo_rates: std::array::from_fn(|n| at(Param::LfoRate(n as u8))),
            lfo_depths: std::array::from_fn(|n| at(Param::LfoDepth(n as u8))),
            effects: std::array::from_fn(|e| at(Param::Effect(EffectParam::ALL[e]))),
        }
    }

    /// Where track `track`'s LFO `n`, following the beat, is at `sample`, on `tick`, in
    /// cycles, while its rate follows a line: the line's rate integrated from the song's
    /// start, over its seconds for an LFO in Hz (`hz`) or its quarter notes for one in Tempo.
    /// `None` without a rate line.
    pub(crate) fn lfo_cycles(
        &self,
        track: usize,
        n: usize,
        hz: bool,
        sample: u64,
        tick: f64,
    ) -> Option<f64> {
        let knots = &self.automation.get(track)?[Param::LfoRate(n as u8).index()];
        self.lfo_cycles[track][n].at(knots, &self.tempo, hz, sample, tick)
    }

    /// The master's gain line's factor at `sample`, which falls on `tick`: 1 without points.
    pub(crate) fn master_gain(&self, sample: u64, tick: f64) -> f32 {
        let line = &self.bus[BusParam::MasterGain.index()];
        value_at_sample(line, sample, tick).map_or(1.0, db_to_gain)
    }

    /// The master's and the returns' effect lanes' values at `sample`, which falls on
    /// `tick`, as their lines hold them; `None` where no lane moves a setting.
    pub(crate) fn bus_effects(&self, sample: u64, tick: f64) -> BusEffects {
        let at = |param: BusParam| value_at_sample(&self.bus[param.index()], sample, tick);
        BusEffects {
            master: std::array::from_fn(|e| at(BusParam::Master(EffectParam::ALL[e]))),
            returns: std::array::from_fn(|n| {
                std::array::from_fn(|e| {
                    at(BusParam::Return(
                        n as u8,
                        EffectParam::ALL[EffectParam::TRACK + e],
                    ))
                })
            }),
        }
    }

    /// The sample of the first knot of any automation line after `sample`, if any.
    pub(crate) fn next_knot(&self, sample: u64) -> Option<u64> {
        let i = self.knots.partition_point(|&at| at <= sample);
        self.knots.get(i).copied()
    }

    /// Where the song ends, in samples: the end of its length. Playback stops there
    /// unless looping.
    pub fn end(&self) -> u64 {
        self.end
    }

    /// The song's tempo at the engine's sample rate: the metronome, the count-in, the
    /// delay's note values and recording follow it.
    pub fn tempo(&self) -> &TempoMap {
        &self.tempo
    }

    /// The time signature in effect at `sample`, which the metronome and the count-in
    /// count: a change counts from the sample its bar starts on.
    pub fn signature_at(&self, sample: u64) -> SignatureChange {
        self.meter
            .last_reached(|tick| self.tempo.sample(tick) <= sample)
    }
}

/// The master's and the returns' effect lanes at one sample, for the engine
/// ([`CompiledSong::bus_effects`]), in [`EffectParam::ALL`]'s order: the master's EQ and
/// compressor settings, and each return's reverb and delay settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BusEffects {
    pub master: [Option<f32>; EffectParam::MASTER],
    pub returns: [[Option<f32>; EffectParam::COUNT - EffectParam::TRACK]; RETURNS],
}

impl BusEffects {
    pub const NONE: BusEffects = BusEffects {
        master: [None; EffectParam::MASTER],
        returns: [[None; EffectParam::COUNT - EffectParam::TRACK]; RETURNS],
    };
}

/// What kind return `n` (from 0) of `returns` is, with its settings; `None` past the last.
enum ReturnKind {
    Reverb(crate::effects::ReverbParams),
    Delay(crate::effects::DelayParams),
}

fn return_bus(returns: &Returns, n: usize) -> Option<ReturnKind> {
    match n {
        0 => Some(ReturnKind::Reverb(returns.reverb.params)),
        1 => Some(ReturnKind::Delay(returns.delay.params)),
        _ => returns.extra().get(n - 2).map(|bus| match bus {
            ExtraReturn::Reverb(bus) => ReturnKind::Reverb(bus.params),
            ExtraReturn::Delay(bus) => ReturnKind::Delay(bus.params),
        }),
    }
}

/// Whether `returns` leave room for `param`: the master's always, and a return's setting
/// on a return there, of its kind.
fn bus_param_fits(returns: &Returns, param: BusParam) -> bool {
    match param {
        BusParam::MasterGain => true,
        BusParam::Master(e) => e.index() < EffectParam::MASTER,
        BusParam::Return(n, e) => match return_bus(returns, usize::from(n)) {
            Some(ReturnKind::Reverb(_)) => EffectParam::REVERB.contains(&e),
            Some(ReturnKind::Delay(_)) => EffectParam::DELAY.contains(&e),
            None => false,
        },
    }
}

/// A track's automation at one sample, for the engine ([`CompiledSong::automation`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lines {
    pub gains: [f32; 2],
    pub sends: [f32; RETURNS],
    pub octaves: f32,
    /// Each LFO's rate and depth lines' places, where they have points.
    pub lfo_rates: [Option<f32>; MAX_LFOS],
    pub lfo_depths: [Option<f32>; MAX_LFOS],
    /// Each of the track's effect settings' lines' values, in
    /// [`EffectParam::ALL`]'s order, as the lines hold them; `None` where none moves it.
    pub effects: [Option<f32>; EffectParam::TRACK],
}

impl Lines {
    /// No line: nothing moved.
    pub const NONE: Lines = Lines {
        gains: [1.0; 2],
        sends: [1.0; RETURNS],
        octaves: 0.0,
        lfo_rates: [None; MAX_LFOS],
        lfo_depths: [None; MAX_LFOS],
        effects: [None; EffectParam::TRACK],
    };
}

/// What makes a track or project invalid.
#[derive(Clone, Debug, PartialEq)]
pub enum SongError {
    InvalidNote(Note),
    NotesUnsorted,
    /// A note ends past the last whole bar a song's ticks can hold, where playback stops.
    NotePastLastBar(Note),
    GainOutOfRange(f32),
    MasterGainOutOfRange(f32),
    PanOutOfRange(f32),
    ColourOutOfRange(u8),
    Instrument(InstrumentError),
    BpmOutOfRange(f64),
    /// A tempo change at the start, not after the one before it, or past the last whole
    /// bar.
    TempoChange(u32),
    /// The last tempo change, at this tick, glides: nothing follows it to glide to.
    TempoRamp(u32),
    TimeSignature(TimeSignature),
    /// A time signature change at the start, not at a later bar than the one before it,
    /// or whose first bar runs past the last tick; its bar, counted from 0.
    SignatureChange(u32),
    Length(u32),
    LoopBackwards(u32, u32),
    ScaleRoot(u8),
    /// A scale change at the start, not at a later bar than the one before it, or whose
    /// first bar runs past the last tick; its bar, counted from 0.
    ScaleChange(u32),
    HintPitchClass(u8),
    TrackCount(usize),
    Mix(MixError),
    /// A track's send, on, to a return the song lacks; the return, from 0.
    SendToMissingReturn(usize),
    /// A swing amount outside [`swing::AMOUNT_RANGE`].
    SwingAmount(f32),
    /// An automation point not after the one before, out of its parameter's range, or past
    /// the last whole bar.
    Automation(Param, Point),
    /// A bus's automation point, as [`SongError::Automation`], or a line saved without
    /// points.
    BusAutomation(BusParam, Point),
}

impl fmt::Display for SongError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNote(note) => write!(
                f,
                "a note needs a length of at least one tick, a key up to 127 and a \
                 velocity between 0 and 1: {note:?}"
            ),
            Self::NotePastLastBar(note) => write!(
                f,
                "a note ends past the last whole bar a song can reach: {note:?}"
            ),
            Self::NotesUnsorted => write!(f, "a track's notes must be sorted by start"),
            Self::GainOutOfRange(db) => write!(
                f,
                "track gain {db} dB is outside {} to {} dB",
                GAIN_DB_RANGE.start(),
                GAIN_DB_RANGE.end()
            ),
            Self::MasterGainOutOfRange(db) => write!(
                f,
                "master gain {db} dB is outside {} to {} dB",
                GAIN_DB_RANGE.start(),
                GAIN_DB_RANGE.end()
            ),
            Self::PanOutOfRange(pan) => write!(f, "track pan {pan} is outside -1 to 1"),
            Self::SendToMissingReturn(bus) => write!(
                f,
                "a track sends to return {}, which the song doesn't have",
                bus + 1
            ),
            Self::ColourOutOfRange(colour) => write!(
                f,
                "track colour {colour} is outside 0 to {}",
                TRACK_COLOURS - 1
            ),
            Self::Instrument(e) => e.fmt(f),
            Self::BpmOutOfRange(bpm) => write!(
                f,
                "tempo {bpm} BPM is outside {} to {} BPM",
                BPM_RANGE.start(),
                BPM_RANGE.end()
            ),
            Self::TempoChange(tick) => write!(
                f,
                "tempo changes must come after the start, each later than the one before \
                 and before the last whole bar a song can reach, not at tick {tick}"
            ),
            Self::TempoRamp(tick) => write!(
                f,
                "the last tempo change, at tick {tick}, can't glide: no change follows it"
            ),
            Self::TimeSignature(ts) => write!(
                f,
                "a time signature needs 1 to 16 beats of 2, 4, 8 or 16, not {}/{}",
                ts.beats, ts.unit
            ),
            Self::SignatureChange(bar) => write!(
                f,
                "time signature changes must come after the start, each at a later bar than \
                 the one before and with a whole bar before the last tick, not at bar {}",
                u64::from(*bar) + 1
            ),
            Self::Length(ticks) => write!(
                f,
                "a song's length must be whole bars, at least one, not {ticks} ticks"
            ),
            Self::LoopBackwards(start, end) => {
                write!(f, "the loop must start before it ends ({start} to {end})")
            }
            Self::ScaleRoot(root) => {
                write!(
                    f,
                    "a scale's root must be a pitch class, 0 to 11, not {root}"
                )
            }
            Self::ScaleChange(bar) => write!(
                f,
                "scale changes must come after the start, each at a later bar than the one \
                 before and with a whole bar before the last tick, not at bar {}",
                u64::from(*bar) + 1
            ),
            Self::HintPitchClass(pc) => {
                write!(
                    f,
                    "a dismissed hint's note must be a pitch class, 0 to 11, not {pc}"
                )
            }
            Self::TrackCount(n) => write!(f, "a project needs 1 to {MAX_TRACKS} tracks, not {n}"),
            Self::Mix(e) => e.fmt(f),
            Self::SwingAmount(amount) => write!(
                f,
                "swing {} % is outside {} to {} %",
                amount * 100.0,
                swing::AMOUNT_RANGE.start() * 100.0,
                swing::AMOUNT_RANGE.end() * 100.0
            ),
            Self::Automation(param, point) => {
                let (name, unit) = match param {
                    Param::Gain => (String::from("gain"), " dB"),
                    Param::Pan => (String::from("pan"), ""),
                    Param::Send(n) => (format!("send {}", n + 1), " dB"),
                    Param::Brightness => (String::from("brightness"), " octaves"),
                    Param::LfoRate(n) => (format!("LFO {} rate", n + 1), ""),
                    Param::LfoDepth(n) => (format!("LFO {} depth", n + 1), ""),
                    Param::Effect(e) => (
                        format!("effect {}", e.key()),
                        match e.scale() {
                            LineScale::Linear => "",
                            LineScale::Log => " (log₂)",
                        },
                    ),
                };
                let range = param.range();
                write!(
                    f,
                    "{name} automation needs points each later than the one before, by the \
                     last whole bar a song can reach, with values from {} to {}{unit}, not \
                     {} at tick {}",
                    range.start(),
                    range.end(),
                    point.value,
                    point.tick
                )
            }
            Self::BusAutomation(param, point) => {
                let range = param.range();
                write!(
                    f,
                    "{} automation needs points, each later than the one before, by the last \
                     whole bar a song can reach, with values from {} to {}, not {} at tick {}",
                    param.key(),
                    range.start(),
                    range.end(),
                    point.value,
                    point.tick
                )
            }
        }
    }
}

impl std::error::Error for SongError {}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn track() -> Track {
        Track::new("Lead", Instrument::init())
    }

    fn starts_and_keys(track: &Track) -> Vec<(u32, u8)> {
        track.notes().iter().map(|n| (n.start, n.key)).collect()
    }

    #[test]
    fn notes_stay_sorted_by_start_and_notes_starting_together_keep_their_order() {
        let mut t = track();
        assert_eq!(t.add_note(Note::new(960, 240, 60)), Some(0));
        assert_eq!(t.add_note(Note::new(0, 240, 62)), Some(0));
        assert_eq!(t.add_note(Note::new(480, 240, 64)), Some(1));
        assert_eq!(t.add_note(Note::new(0, 240, 65)), Some(1));
        assert_eq!(
            starts_and_keys(&t),
            [(0, 62), (0, 65), (480, 64), (960, 60)]
        );
        assert_eq!(t.notes()[0].vel, NEW_NOTE_VEL);
    }

    #[test]
    fn a_moved_note_is_sorted_again_and_its_new_index_returned() {
        let mut t = track();
        for start in [0, 480, 960] {
            t.add_note(Note::new(start, 240, 60));
        }
        // Later, past the note at 960: in time and pitch.
        assert_eq!(t.move_note(0, 1200, 67), Some(2));
        assert_eq!(starts_and_keys(&t), [(480, 60), (960, 60), (1200, 67)]);
        // Earlier: to the front, keeping its length.
        assert_eq!(t.move_note(2, 0, 67), Some(0));
        assert_eq!(t.notes()[0], Note::new(0, 240, 67));
        // A missing note, or one that would end past the last tick, stays put.
        assert_eq!(t.move_note(3, 0, 60), None);
        assert_eq!(t.move_note(0, u32::MAX - 100, 60), None);
        assert_eq!(starts_and_keys(&t), [(0, 67), (480, 60), (960, 60)]);
    }

    #[test]
    fn changing_only_a_notes_pitch_keeps_its_place_among_notes_starting_with_it() {
        let mut t = track();
        for key in [60, 64, 67] {
            t.add_note(Note::new(0, 240, key));
        }
        assert_eq!(t.move_note(0, 0, 62), Some(0));
        assert_eq!(starts_and_keys(&t), [(0, 62), (0, 64), (0, 67)]);
        // Moved to another start, a note goes after the notes already there.
        t.add_note(Note::new(480, 240, 72));
        assert_eq!(t.move_note(0, 480, 62), Some(3));
        assert_eq!(
            starts_and_keys(&t),
            [(0, 64), (0, 67), (480, 72), (480, 62)]
        );
    }

    #[test]
    fn a_resized_note_keeps_at_least_one_tick() {
        let mut t = track();
        t.add_note(Note::new(480, 240, 60));
        assert!(t.resize_note(0, 960));
        assert_eq!(t.notes()[0].end(), 1440);
        assert!(!t.resize_note(0, 0));
        assert!(!t.resize_note(0, u32::MAX));
        assert!(!t.resize_note(1, 100));
        assert_eq!(t.notes()[0].len, 960);
    }

    #[test]
    fn a_removed_note_is_returned_and_the_rest_close_up() {
        let mut t = track();
        for (start, key) in [(0, 60), (480, 62), (960, 64)] {
            t.add_note(Note::new(start, 240, key));
        }
        assert_eq!(t.remove_note(1), Some(Note::new(480, 240, 62)));
        assert_eq!(starts_and_keys(&t), [(0, 60), (960, 64)]);
        assert_eq!(t.remove_note(2), None);
    }

    #[test]
    fn many_notes_go_in_and_come_out_at_once_each_index_followed() {
        let mut t = track();
        t.add_note(Note::new(480, 240, 60));
        // Each after any already at its tick; the indices follow the later inserts.
        let added = t.add_notes(&[Note::new(960, 240, 62), Note::new(0, 240, 64)]);
        assert_eq!(added, Some(vec![2, 0]));
        assert_eq!(starts_and_keys(&t), [(0, 64), (480, 60), (960, 62)]);
        assert_eq!(
            t.add_notes(&[Note::new(0, 0, 60)]),
            None,
            "a note must last a tick"
        );
        assert_eq!(t.notes().len(), 3);
        let removed = t.remove_notes(&[2, 0, 7]);
        assert_eq!(removed, [Note::new(0, 240, 64), Note::new(960, 240, 62)]);
        assert_eq!(starts_and_keys(&t), [(480, 60)]);
    }

    #[test]
    fn notes_edited_together_keep_their_places_unless_they_move_in_time() {
        let mut t = track();
        for (start, key) in [(0, 60), (0, 64), (480, 67)] {
            t.add_note(Note::new(start, 240, key));
        }
        let up = |n: Note| Note {
            key: n.key + 1,
            ..n
        };
        assert_eq!(t.edit_notes(&[0, 2], up), Some(vec![0, 2]));
        assert_eq!(starts_and_keys(&t), [(0, 61), (0, 64), (480, 68)]);
        // Moved in time, they go after the note already where they land, in order.
        let later = |n: Note| Note {
            start: n.start + 480,
            ..n
        };
        assert_eq!(t.edit_notes(&[0, 1], later), Some(vec![1, 2]));
        assert_eq!(starts_and_keys(&t), [(480, 68), (480, 61), (480, 64)]);
        let off_the_keyboard = |n: Note| Note {
            key: n.key + 60,
            ..n
        };
        assert_eq!(
            t.edit_notes(&[0, 1], off_the_keyboard),
            None,
            "128 is no key"
        );
        assert_eq!(t.edit_notes(&[3], up), None, "no note 3");
        assert_eq!(starts_and_keys(&t), [(480, 68), (480, 61), (480, 64)]);
    }

    #[test]
    fn invalid_notes_are_refused() {
        let mut t = track();
        let loud = Note {
            vel: 1.5,
            ..Note::new(0, 240, 60)
        };
        let silent_nan = Note {
            vel: f32::NAN,
            ..Note::new(0, 240, 60)
        };
        for note in [
            Note::new(0, 0, 60),
            Note::new(0, 240, 128),
            Note::new(u32::MAX, 1, 60),
            loud,
            silent_nan,
        ] {
            assert_eq!(t.add_note(note), None, "{note:?}");
        }
        assert!(t.notes().is_empty());
    }

    fn project() -> Project {
        let mut p = Project::default();
        assert!(p.set_tempo(0, 96.0));
        assert!(p.set_loop_range(Some((0, 4 * BAR))));
        let lead = p.track_mut(0).unwrap();
        for (start, key) in [(0, 60), (PPQ, 64), (2 * PPQ, 67)] {
            lead.add_note(Note::new(start, PPQ / 2, key));
        }
        lead.gain_db = -3.0;
        lead.pan = 0.25;
        p.set_master_gain_db(-2.5);
        p
    }

    #[test]
    fn a_project_round_trips_through_json() {
        let p = project();
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn loading_sorts_the_notes_and_refuses_invalid_projects() {
        let mut json: serde_json::Value = serde_json::to_value(project()).unwrap();
        json["tracks"][0]["notes"].as_array_mut().unwrap().reverse();
        let back: Project = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(back, project());

        let broken = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut bad = json.clone();
            edit(&mut bad);
            serde_json::from_value::<Project>(bad).is_err()
        };
        assert!(broken(&|p| p["bpm"] = 500.0.into()));
        assert!(broken(&|p| p["loop_range"] = serde_json::json!([960, 960])));
        assert!(broken(&|p| p["tracks"] = serde_json::json!([])));
        assert!(broken(&|p| p["tracks"][0]["notes"][0]["len"] = 0.into()));
        assert!(broken(&|p| p["tracks"][0]["pan"] = 2.0.into()));
        assert!(broken(&|p| p["master_gain_db"] = 13.0.into()));
        assert!(broken(&|p| p["time_signature"]["beats"] = 0.into()));
        assert!(broken(&|p| p["time_signature"]["unit"] = 3.into()));
        assert!(broken(&|p| p["length"] = 0.into()));
        assert!(broken(&|p| p["length"] = (BAR + PPQ).into()));
        assert!(broken(
            &|p| p["scale"] = serde_json::json!({"root": 12, "kind": "Major"})
        ));
        assert!(broken(&|p| p["tracks"][0]["colour"] = TRACK_COLOURS.into()));
    }

    #[test]
    fn tempo_changes_save_only_when_a_song_has_them() {
        let mut p = project();
        let one_tempo = serde_json::to_string(&p).unwrap();
        assert!(one_tempo.starts_with(r#"{"bpm":96.0,"time_signature":"#));
        assert!(!one_tempo.contains("tempo_changes"));
        assert!(p.set_tempo(BAR, 140.0));
        let json = serde_json::to_string(&p).unwrap();
        let changes = r#"{"bpm":96.0,"tempo_changes":[{"tick":3840,"bpm":140.0}],"#;
        assert!(json.starts_with(changes), "{json}");
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);

        let broken = |changes: serde_json::Value| {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["tempo_changes"] = changes;
            serde_json::from_value::<Project>(bad).is_err()
        };
        assert!(broken(serde_json::json!([{"tick": 0, "bpm": 140.0}])));
        assert!(broken(serde_json::json!([{"tick": 960, "bpm": 400.0}])));
        let unordered = serde_json::json!([
            {"tick": 1920, "bpm": 140.0},
            {"tick": 960, "bpm": 90.0}
        ]);
        assert!(broken(unordered));
        // A change past the end (saved before the length followed it) grows the length.
        let mut late: serde_json::Value = serde_json::from_str(&json).unwrap();
        late["tempo_changes"] = serde_json::json!([{"tick": 9 * BAR, "bpm": 140.0}]);
        let late: Project = serde_json::from_value(late).unwrap();
        assert_eq!(late.length(), 10 * BAR);
    }

    #[test]
    fn dismissed_hints_save_only_when_a_song_has_them_and_bad_ones_are_refused() {
        let mut p = project();
        let none = serde_json::to_string(&p).unwrap();
        assert!(!none.contains("dismissed_hints"), "{none}");
        assert!(p.dismiss_hint(Hint::OutOfKey(6)));
        assert!(p.dismiss_hint(Hint::Clash(4)));
        assert!(!p.dismiss_hint(Hint::OutOfKey(6)), "once each");
        assert!(!p.dismiss_hint(Hint::Clash(12)), "not a pitch class");
        assert_eq!(p.dismissed_hints(), [Hint::OutOfKey(6), Hint::Clash(4)]);
        let json = serde_json::to_string(&p).unwrap();
        let saved = r#""dismissed_hints":[{"OutOfKey":6},{"Clash":4}]"#;
        assert!(json.contains(saved), "{json}");
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
        p.restore_hints();
        assert_eq!(serde_json::to_string(&p).unwrap(), none);

        let with = |hints: serde_json::Value| {
            let mut file: serde_json::Value = serde_json::from_str(&json).unwrap();
            file["dismissed_hints"] = hints;
            serde_json::from_value::<Project>(file)
        };
        let unordered = with(serde_json::json!([{"Clash": 4}, {"OutOfKey": 6}, {"Clash": 4}]));
        assert_eq!(
            unordered.unwrap().dismissed_hints(),
            [Hint::OutOfKey(6), Hint::Clash(4)]
        );
        let message = with(serde_json::json!([{"OutOfKey": 12}]))
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("pitch class, 0 to 11, not 12"),
            "{message}"
        );
    }

    #[test]
    fn automation_saves_only_where_a_track_has_it_and_bad_points_are_refused() {
        let mut p = project();
        assert!(!serde_json::to_string(&p).unwrap().contains("automation"));
        assert!(p.set_point(0, Param::Gain, BAR, -6.0));
        let json = serde_json::to_string(&p).unwrap();
        let saved = r#""automation":{"gain_db":[{"tick":3840,"value":-6.0}]}"#;
        assert!(json.contains(&format!("{saved}}}]")), "{json}");
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);

        let with = |automation: serde_json::Value| {
            let mut file: serde_json::Value = serde_json::from_str(&json).unwrap();
            file["tracks"][0]["automation"] = automation;
            serde_json::from_value::<Project>(file)
        };
        let message = |automation| with(automation).unwrap_err().to_string();
        let unordered = serde_json::json!({"pan": [
            {"tick": 1920, "value": 0.5},
            {"tick": 960, "value": -0.5}
        ]});
        assert!(message(unordered).starts_with("pan automation needs points each later"));
        let twice = serde_json::json!({"pan": [
            {"tick": 960, "value": 0.5},
            {"tick": 960, "value": -0.5}
        ]});
        assert!(with(twice).is_err());
        let loud = serde_json::json!({"gain_db": [{"tick": 0, "value": 12.5}]});
        assert!(message(loud).ends_with("from -60 to 12 dB, not 12.5 at tick 0"));
        assert!(with(serde_json::json!({"pan": [{"tick": 0, "value": -1.5}]})).is_err());
        let last = Meter::new(TimeSignature::FOUR_FOUR).max_length();
        let past = serde_json::json!({"pan": [{"tick": last + 1, "value": 0.0}]});
        assert!(with(past).is_err());
        // A point past the end (saved before the length followed it) grows the length.
        let late = with(serde_json::json!({"pan": [{"tick": 9 * BAR + 1, "value": 0.0}]}));
        assert_eq!(late.unwrap().length(), 10 * BAR);
    }

    #[test]
    fn the_masters_volume_points_stay_in_the_song_and_move_with_its_bars() {
        let master = BusParam::MasterGain;
        let mut p = Project::default();
        let line = |p: &Project| -> Vec<(u32, f32)> {
            let line = p.bus_automation().line(master);
            line.points().iter().map(|p| (p.tick, p.value)).collect()
        };
        assert!(!p.set_bus_point(master, 4 * BAR + 1, 0.0), "past the end");
        assert!(!p.set_bus_point(master, 0, f32::NAN));
        assert!(p.set_bus_point(master, 0, -100.0), "clamped");
        assert!(p.set_bus_point(master, 4 * BAR, 0.0));
        assert!(!p.set_length(3 * BAR), "the last point keeps its bar");
        let to = |tick, value| Point { tick, value };
        assert!(!p.move_bus_point(master, 0, to(4 * BAR, 0.0)), "taken");
        assert!(p.move_bus_point(master, 4 * BAR, to(2 * BAR, -12.0)));
        assert_eq!(line(&p), [(0, -60.0), (2 * BAR, -12.0)]);
        // Two bars inserted at bar 2 hold the line's −36 dB there; bar 1 deleted takes the
        // first point, and one at the cut takes the line's value there.
        assert!(p.insert_bars(BAR, 2));
        assert_eq!(line(&p), [(0, -60.0), (BAR, -36.0), (4 * BAR, -12.0)]);
        assert!(p.delete_bars(0, BAR));
        assert_eq!(line(&p), [(0, -36.0), (3 * BAR, -12.0)]);
        assert!(p.remove_bus_point(master, 0) && p.remove_bus_point(master, 3 * BAR));
        assert!(p.bus_automation().is_empty(), "no line left behind");
        assert!(!p.remove_bus_point(master, 0));
    }

    #[test]
    fn automation_points_stay_in_the_song_and_move_with_its_bars() {
        let mut p = Project::default();
        let gain = |p: &Project| -> Vec<(u32, f32)> {
            let line = p.tracks()[0].automation().line(Param::Gain);
            line.points().iter().map(|p| (p.tick, p.value)).collect()
        };
        assert!(
            !p.set_point(0, Param::Gain, 4 * BAR + 1, 0.0),
            "past the end"
        );
        assert!(!p.set_point(1, Param::Gain, 0, 0.0), "no such track");
        assert!(!p.set_point(0, Param::Gain, 0, f32::NAN));
        assert!(p.set_point(0, Param::Gain, 4 * BAR, 0.0), "on the end");
        assert!(p.set_point(0, Param::Gain, 0, -100.0), "clamped");
        assert!(p.set_point(0, Param::Gain, BAR, -12.0));
        assert_eq!(gain(&p), [(0, -60.0), (BAR, -12.0), (4 * BAR, 0.0)]);
        assert!(!p.set_length(3 * BAR), "the last point keeps its bar");
        assert!(!p.move_point(
            0,
            Param::Gain,
            PPQ,
            Point {
                tick: 0,
                value: 0.0
            }
        ));
        let to = |tick, value| Point { tick, value };
        assert!(!p.move_point(0, Param::Gain, BAR, to(0, 0.0)), "taken");
        assert!(!p.move_point(0, Param::Gain, BAR, to(4 * BAR + 1, 0.0)));
        assert!(p.move_point(0, Param::Gain, BAR, to(2 * BAR, -24.0)));
        assert!(
            p.move_point(0, Param::Gain, 2 * BAR, to(2 * BAR, -36.0)),
            "in place"
        );
        assert_eq!(gain(&p), [(0, -60.0), (2 * BAR, -36.0), (4 * BAR, 0.0)]);
        // Bars inserted at bar 2, where the line runs from −60 to −36 dB, hold −48 dB, and
        // the points from there on move on.
        assert!(p.insert_bars(BAR, 2));
        let moved = [(0, -60.0), (BAR, -48.0), (4 * BAR, -36.0), (6 * BAR, 0.0)];
        assert_eq!(gain(&p), moved);
        // Bars 2 to 5 go: the point inside them, and the line from bar 6 on, where it was
        // −18 dB, starts at bar 2.
        assert!(p.delete_bars(BAR, 5 * BAR));
        assert_eq!(gain(&p), [(0, -60.0), (BAR, -18.0), (2 * BAR, 0.0)]);
        // Bars wholly before or after a line's points leave it be.
        let before = gain(&p);
        assert!(p.set_length(4 * BAR) && p.delete_bars(3 * BAR, 4 * BAR));
        assert!(p.insert_bars(3 * BAR, 1));
        assert_eq!(gain(&p), before);
        assert!(!p.remove_point(0, Param::Gain, PPQ) && !p.remove_point(0, Param::Pan, 0));
        assert!(p.remove_point(0, Param::Gain, BAR));
        assert_eq!(gain(&p), [(0, -60.0), (2 * BAR, 0.0)]);
    }

    #[test]
    fn a_time_signature_or_track_bringing_a_point_past_the_last_bar_is_refused() {
        // As with a tempo change: in 1/16 the last whole bar ends at 4 294 967 280, in 16/2
        // at 4 294 963 200, before the point.
        let sixteenth = TimeSignature { beats: 1, unit: 16 };
        let mut p = Project::default();
        assert!(p.set_time_signature(0, sixteenth));
        assert!(p.set_length(p.meter().max_length()));
        assert!(p.set_point(0, Param::Pan, 4_294_965_000, 0.5));
        let before = p.clone();
        assert!(!p.set_time_signature(0, TimeSignature { beats: 16, unit: 2 }));
        // Signatures with no bar at all are refused before their last bar is worked out.
        assert!(!p.set_time_signature(0, TimeSignature { beats: 4, unit: 0 }));
        assert!(!p.set_time_signature(0, TimeSignature { beats: 0, unit: 4 }));
        assert_eq!(p, before);
        assert!(p.set_time_signature(0, TimeSignature { beats: 2, unit: 16 }));
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
        // Nor does the point come in on a track added to a song in 16/2.
        let mut sixteen_two = Project::default();
        assert!(sixteen_two.set_time_signature(0, TimeSignature { beats: 16, unit: 2 }));
        assert_eq!(sixteen_two.add_track(p.tracks()[0].clone()), None);
        assert_eq!(sixteen_two.add_track(track()), Some(1));
    }

    #[test]
    fn signature_changes_save_only_when_a_song_has_them() {
        let mut p = project();
        let one = serde_json::to_string(&p).unwrap();
        assert!(one.contains(r#""time_signature":{"beats":4,"unit":4},"length""#));
        assert!(!one.contains("signature_changes"));
        assert!(p.set_time_signature(2 * BAR, TimeSignature { beats: 3, unit: 4 }));
        let json = serde_json::to_string(&p).unwrap();
        let changes = r#""signature_changes":[{"bar":2,"beats":3,"unit":4}],"length""#;
        assert!(json.contains(changes), "{json}");
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);

        let broken = |changes: serde_json::Value| {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["signature_changes"] = changes;
            let error = serde_json::from_value::<Project>(bad).unwrap_err();
            error.to_string().contains("time signature")
        };
        assert!(broken(
            serde_json::json!([{"bar": 0, "beats": 3, "unit": 4}])
        ));
        assert!(broken(
            serde_json::json!([{"bar": 1, "beats": 3, "unit": 3}])
        ));
        let unordered = serde_json::json!([
            {"bar": 2, "beats": 3, "unit": 4},
            {"bar": 1, "beats": 6, "unit": 8}
        ]);
        assert!(broken(unordered));
        // A change past the end (saved before the length followed it) grows the length
        // over its first bar.
        let mut late: serde_json::Value = serde_json::from_str(&json).unwrap();
        late["signature_changes"] = serde_json::json!([{"bar": 9, "beats": 3, "unit": 4}]);
        late["length"] = BAR.into();
        let late: Project = serde_json::from_value(late).unwrap();
        assert_eq!(late.length(), 9 * BAR + 3 * PPQ);
    }

    #[test]
    fn a_song_in_4_4_that_turns_to_3_4_counts_its_bars_through_the_change() {
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let mut p = Project::default();
        let note = Note::new(2 * BAR + 3 * PPQ, PPQ, 60);
        p.track_mut(0).unwrap().add_note(note);
        assert!(p.set_time_signature(2 * BAR, three_four));
        // Bars 3 and 4 are in 3/4: the song keeps its 4 bars, and the note its tick.
        let meter = p.meter();
        assert_eq!(meter.bar_tick(3), Some(2 * BAR + 3 * PPQ));
        assert_eq!(meter.bar(note.start), 3);
        assert_eq!(p.length(), 2 * BAR + 6 * PPQ);
        assert_eq!(p.tracks()[0].notes(), [note]);
        // Changes go on bar lines inside the song, one to a bar.
        let before = p.clone();
        assert!(
            !p.set_time_signature(2 * BAR + PPQ, three_four),
            "not on a bar line"
        );
        assert!(!p.set_time_signature(p.length(), three_four), "at the end");
        assert!(!p.add_signature_change(2 * BAR), "taken");
        assert!(!p.add_signature_change(0), "the start's");
        assert!(!p.move_signature_change(0, BAR), "the start's stays");
        assert!(!p.move_signature_change(2 * BAR, 0));
        assert!(
            !p.move_signature_change(2 * BAR, BAR + PPQ),
            "not on a bar line"
        );
        assert!(!p.move_signature_change(2 * BAR, 4 * BAR), "past the end");
        assert!(!p.remove_signature_change(0) && !p.remove_signature_change(BAR));
        assert_eq!(p, before);
        // Moved to bar 2, it keeps the song's 4 bars: 1 of 4/4, 3 of 3/4.
        assert!(p.move_signature_change(2 * BAR, BAR));
        let changes = |p: &Project| -> Vec<(u32, u32)> {
            p.meter().changes().map(|c| (c.bar, c.tick)).collect()
        };
        assert_eq!(changes(&p), [(0, 0), (1, BAR)]);
        assert_eq!(p.length(), BAR + 9 * PPQ);
        // Added at bar 3, in 3/4 until set; set, the bars after it keep their numbers.
        assert!(p.add_signature_change(BAR + 3 * PPQ));
        assert_eq!(p.meter().at_bar(2).signature, three_four);
        assert!(p.set_time_signature(BAR + 3 * PPQ, TimeSignature::FOUR_FOUR));
        assert_eq!(p.length(), BAR + 3 * PPQ + 2 * BAR);
        assert!(p.remove_signature_change(BAR + 3 * PPQ));
        assert_eq!(changes(&p), [(0, 0), (1, BAR)]);
    }

    #[test]
    fn bar_edits_count_bars_through_the_signature_changes() {
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let mut p = Project::default();
        assert!(p.set_length(6 * BAR));
        assert!(p.set_time_signature(2 * BAR, three_four));
        let note = Note::new(2 * BAR, PPQ, 60);
        p.track_mut(0).unwrap().add_note(note);
        // A bar inserted at the change is in 4/4, and the change moves on with its note.
        assert!(p.insert_bars(2 * BAR, 1));
        let moved = p.meter().at_bar(3);
        assert_eq!((moved.tick, moved.signature), (3 * BAR, three_four));
        assert_eq!(p.meter().at_bar(2).signature, TimeSignature::FOUR_FOUR);
        assert_eq!(p.tracks()[0].notes()[0].start, 3 * BAR);
        assert!(!p.insert_bars(3 * BAR + 2 * PPQ, 1), "inside a bar of 3/4");
        // Bars 3 and 4, 4/4 then 3/4, go: bar 5 is still in 3/4, now from bar 3.
        assert!(p.delete_bars(2 * BAR, 3 * BAR + 3 * PPQ));
        assert_eq!(p.meter().at_bar(2).tick, 2 * BAR);
        assert_eq!(p.meter().at_bar(2).signature, three_four);
        assert_eq!(p.length(), 2 * BAR + 3 * 3 * PPQ);
    }

    const C_MAJOR: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    const D_MAJOR: Scale = Scale { root: 2, ..C_MAJOR };

    #[test]
    fn scale_changes_go_at_bars_inside_the_song_and_save_only_when_a_song_has_them() {
        let mut p = project();
        assert!(p.set_scale(0, Some(C_MAJOR)));
        assert!(!serde_json::to_string(&p).unwrap().contains("scale_changes"));
        assert!(p.add_scale_change(2), "in C major until set");
        assert_eq!(p.scale_at(2 * BAR), Some(C_MAJOR));
        assert!(p.set_scale(2, Some(D_MAJOR)));
        assert_eq!(p.scale_at(2 * BAR - 1), Some(C_MAJOR));
        assert_eq!(p.scale_at(3 * BAR + 1), Some(D_MAJOR));
        assert_eq!(p.scale_stretch(3), 2 * BAR..u32::MAX);
        let before = p.clone();
        assert!(!p.add_scale_change(2), "taken");
        assert!(!p.add_scale_change(0), "the start's");
        assert!(!p.set_scale(4, Some(D_MAJOR)), "at the end");
        assert!(!p.set_scale(
            1,
            Some(Scale {
                root: 12,
                ..C_MAJOR
            })
        ));
        assert!(!p.move_scale_change(0, 1), "the start's stays");
        assert!(!p.move_scale_change(2, 0) && !p.move_scale_change(2, 4));
        assert!(!p.remove_scale_change(0) && !p.remove_scale_change(1));
        assert_eq!(p, before);
        // The song can't end before a change's bar.
        assert!(!p.set_length(2 * BAR));
        let json = serde_json::to_string(&p).unwrap();
        let changes = r#""scale_changes":[{"bar":2,"scale":{"root":2,"kind":"Major"}}]"#;
        assert!(json.contains(changes), "{json}");
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
        let broken = |changes: serde_json::Value| {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["scale_changes"] = changes;
            serde_json::from_value::<Project>(bad).is_err()
        };
        assert!(broken(serde_json::json!([{"bar": 0, "scale": null}])));
        let unordered = serde_json::json!([{"bar": 3, "scale": null}, {"bar": 2, "scale": null}]);
        assert!(broken(unordered));
        // A change past the end (saved before the length followed it) grows the length
        // over its bar.
        let mut late: serde_json::Value = serde_json::from_str(&json).unwrap();
        late["scale_changes"] = serde_json::json!([{"bar": 9, "scale": null}]);
        let late: Project = serde_json::from_value(late).unwrap();
        assert_eq!(late.length(), 10 * BAR);

        assert!(p.move_scale_change(2, 1));
        assert_eq!(p.scale_at(BAR), Some(D_MAJOR));
        assert!(p.remove_scale_change(1));
        assert_eq!(p.scale_at(3 * BAR), Some(C_MAJOR));
    }

    #[test]
    fn bar_edits_move_the_scale_changes() {
        let mut p = Project::default();
        assert!(p.set_length(6 * BAR));
        assert!(p.set_scale(0, Some(C_MAJOR)) && p.set_scale(2, Some(D_MAJOR)));
        // A bar inserted at the change is in C major, and the change moves on.
        assert!(p.insert_bars(2 * BAR, 1));
        assert_eq!(p.scale_at(2 * BAR), Some(C_MAJOR));
        assert_eq!(p.scales().at_bar(3).bar, 3);
        // Bars 3 and 4, C then D major, go: bar 5 is still in D major, now from bar 3.
        assert!(p.delete_bars(2 * BAR, 4 * BAR));
        let bars: Vec<_> = p.scales().changes().map(|c| (c.bar, c.scale)).collect();
        assert_eq!(bars, [(0, Some(C_MAJOR)), (2, Some(D_MAJOR))]);
    }

    #[test]
    fn bar_edits_move_automation_points_by_the_bars_of_each_signature() {
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let mut p = Project::default();
        assert!(p.set_length(6 * BAR));
        assert!(p.set_time_signature(2 * BAR, three_four));
        // A gain line from −12 dB at bar 3 to 0 dB at bar 5, two bars of 3/4 on.
        let bar_4 = 2 * BAR + 3 * PPQ;
        assert!(p.set_point(0, Param::Gain, 2 * BAR, -12.0));
        assert!(p.set_point(0, Param::Gain, bar_4 + 3 * PPQ, 0.0));
        let gain = |p: &Project| -> Vec<(u32, f32)> {
            let line = p.tracks()[0].automation().line(Param::Gain);
            line.points().iter().map(|p| (p.tick, p.value)).collect()
        };
        // A bar inserted at bar 4 is a bar of 3/4: the line keeps −6 dB there, and the
        // point at bar 5 moves on 3 beats.
        assert!(p.insert_bars(bar_4, 1));
        let inserted = [(2 * BAR, -12.0), (bar_4, -6.0), (bar_4 + 6 * PPQ, 0.0)];
        assert_eq!(gain(&p), inserted);
        // Deleting it again takes 3 beats out; what follows keeps its level, the −3 dB the
        // line had where the cut ends.
        assert!(p.delete_bars(bar_4, bar_4 + 3 * PPQ));
        let deleted = [(2 * BAR, -12.0), (bar_4, -3.0), (bar_4 + 3 * PPQ, 0.0)];
        assert_eq!(gain(&p), deleted);
        // A change whose last whole bar comes before a point is refused, as one at the
        // start is: from bar 2 of 1/16, 16/2's last bar ends before a point near the end.
        let mut p = Project::default();
        assert!(p.set_time_signature(0, TimeSignature { beats: 1, unit: 16 }));
        assert!(p.set_length(p.meter().max_length()));
        assert!(p.set_point(0, Param::Pan, 4_294_965_000, 0.5));
        let before = p.clone();
        let sixteen_two = TimeSignature { beats: 16, unit: 2 };
        assert!(!p.set_time_signature(240, sixteen_two));
        assert_eq!(p, before);
    }

    #[test]
    fn a_bar_lasts_beats_times_4_ppq_over_the_unit() {
        let bar = |beats, unit| TimeSignature { beats, unit }.bar();
        assert_eq!(bar(4, 4), BAR);
        assert_eq!(bar(3, 4), 3 * PPQ);
        assert_eq!(bar(6, 8), 3 * PPQ);
        assert_eq!(bar(7, 8), 7 * PPQ / 2);
        assert_eq!(bar(1, 16), PPQ / 4);
        let mut p = Project::default();
        assert_eq!(p.length(), DEFAULT_BARS * BAR);
        assert!(p.set_length(9 * BAR));
        for not_whole in [0, BAR - 1, 2 * BAR + PPQ] {
            assert!(!p.set_length(not_whole), "{not_whole}");
        }
        assert_eq!(p.length(), 9 * BAR);
    }

    #[test]
    fn the_length_reaches_the_end_of_the_last_notes_bar_and_grows_with_it() {
        let mut p = Project::default();
        assert_eq!(p.min_length(), BAR, "an empty song: one bar");
        // A note ending a beat into bar 6.
        let track = p.track_mut(0).unwrap();
        track.add_note(Note::new(5 * BAR - PPQ, 2 * PPQ, 60));
        assert_eq!(p.min_length(), 6 * BAR);
        assert!(p.fit_length(), "4 bars grew to 6");
        assert_eq!(p.length(), 6 * BAR);
        assert!(!p.fit_length());
        assert!(!p.set_length(5 * BAR), "shorter would cut the note off");
        assert!(p.set_length(8 * BAR));
        // A note ending right on a bar line needs no bar after it.
        p.track_mut(0)
            .unwrap()
            .add_note(Note::new(7 * BAR, BAR, 62));
        assert_eq!(p.min_length(), 8 * BAR);
        assert!(!p.fit_length());
    }

    #[test]
    fn every_offered_time_signature_has_its_bar_and_beat_length() {
        let lengths: Vec<_> = TimeSignature::CHOICES
            .iter()
            .map(|&sig| (sig.to_string(), sig.bar(), sig.beat()))
            .collect();
        let s = |text: &str| text.to_owned();
        assert_eq!(
            lengths,
            [
                (s("2/4"), 2 * PPQ, PPQ),
                (s("3/4"), 3 * PPQ, PPQ),
                (s("4/4"), 4 * PPQ, PPQ),
                (s("5/4"), 5 * PPQ, PPQ),
                (s("6/8"), 3 * PPQ, PPQ / 2),
                (s("7/8"), 7 * PPQ / 2, PPQ / 2),
                (s("9/8"), 9 * PPQ / 2, PPQ / 2),
                (s("12/8"), 6 * PPQ, PPQ / 2),
            ]
        );
    }

    #[test]
    fn a_new_time_signature_keeps_the_bar_count_and_the_music() {
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let mut p = Project::default();
        assert!(p.set_loop_range(Some((PPQ, 5 * PPQ))));
        assert!(p.set_time_signature(0, three_four));
        assert_eq!(p.meter(), &Meter::new(three_four));
        assert_eq!(p.length(), 4 * 3 * PPQ, "4 bars of 3/4");
        assert_eq!(
            p.loop_range(),
            Some((PPQ, 5 * PPQ)),
            "the loop keeps its ticks"
        );
        // A note in the last bar of 4/4 runs past 4 bars of 3/4: the song grows to fit it.
        let note = Note::new(3 * BAR, PPQ, 60);
        assert!(p.set_time_signature(0, TimeSignature::FOUR_FOUR));
        p.track_mut(0).unwrap().add_note(note);
        assert!(p.set_time_signature(0, three_four));
        assert_eq!(p.length(), 5 * 3 * PPQ);
        assert_eq!(p.tracks()[0].notes(), [note], "the note keeps its ticks");
        let before = p.clone();
        assert!(!p.set_time_signature(0, TimeSignature { beats: 7, unit: 3 }));
        assert_eq!(p, before);
    }

    #[test]
    fn a_meter_starting_in_an_invalid_signature_is_refused_before_its_bars_are_counted() {
        let mut p = Project::default();
        let before = p.clone();
        for beats_unit in [(7, 3), (4, 0), (0, 4), (17, 4)] {
            let sig = TimeSignature {
                beats: beats_unit.0,
                unit: beats_unit.1,
            };
            assert!(!p.set_meter(Meter::new(sig)), "{sig}");
            assert_eq!(p, before, "{sig}");
        }
        // What is left saves and opens again.
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
    }

    #[test]
    fn a_compiled_song_carries_its_time_signature() {
        let mut p = Project::default();
        for (beats, unit) in [(3, 4), (6, 8)] {
            let sig = TimeSignature { beats, unit };
            assert!(p.set_time_signature(0, sig));
            let song = p.compile(48_000.0);
            assert_eq!(song.signature_at(1_000_000).signature, sig);
            // At 120 BPM and 48 kHz, a quarter note is 24 000 samples.
            assert_eq!(song.end(), 4 * 72_000, "{sig}: 4 bars");
        }
    }

    #[test]
    fn ticks_land_on_the_exact_sample_at_60_120_and_173_bpm() {
        for bpm in [60_u32, 120, 173] {
            for sr in [44_100_u32, 48_000] {
                // Every tick of the first bar, then a few up to 10 000 bars in.
                let far = [BAR + 1, 1_000 * BAR - 1, 10_000 * BAR + 7];
                for tick in (0..BAR).chain(far) {
                    // round(tick · sr · 60 / (bpm · PPQ)) in integers, halves rounding up.
                    let num = u128::from(tick) * u128::from(sr) * 60;
                    let den = u128::from(bpm) * u128::from(PPQ);
                    let exact = ((2 * num + den) / (2 * den)) as u64;
                    assert_eq!(
                        Tempo::new(f64::from(bpm)).map(sr as f32).sample(tick),
                        exact,
                        "tick {tick} at {bpm} BPM and {sr} Hz"
                    );
                }
            }
        }
        // A beat is 24 000 samples at 120 BPM and 48 kHz, 44 100 at 60 BPM and 44.1 kHz.
        assert_eq!(Tempo::new(120.0).map(48_000.0).sample(PPQ), 24_000);
        assert_eq!(Tempo::new(60.0).map(44_100.0).sample(PPQ), 44_100);
    }

    #[test]
    fn a_compiled_song_has_each_note_in_samples_and_ends_at_the_songs_length() {
        let new_song = Project::default().compile(48_000.0).end();
        assert_eq!(
            new_song,
            Tempo::new(120.0).map(48_000.0).sample(DEFAULT_BARS * BAR)
        );
        let mut p = Project::default();
        assert!(p.set_tempo(0, 173.0));
        let lead = p.track_mut(0).unwrap();
        lead.add_note(Note::new(0, 1, 60));
        lead.add_note(Note::new(1, PPQ, 62));
        assert!(p.set_loop_range(Some((BAR, 2 * BAR))));

        let song = p.compile(44_100.0);
        let at = |tick| Tempo::new(173.0).map(44_100.0).sample(tick);
        let events = song.events(0);
        assert_eq!(
            events[0],
            Event {
                at: 0,
                hold: at(1),
                key: 60,
                vel: NEW_NOTE_VEL
            }
        );
        // Back to back: the first lets go on the very sample the second starts.
        assert_eq!(events[0].at + events[0].hold, events[1].at);
        assert_eq!(
            song.end(),
            at(DEFAULT_BARS * BAR),
            "the length, not the last note"
        );
        assert_eq!(song.track_count(), 1);
        assert!(song.events(1).is_empty());
        assert_eq!(p.loop_samples(44_100.0), Some((at(BAR), at(2 * BAR))));
    }

    #[test]
    fn a_tempo_change_moves_the_notes_after_it_to_the_samples_the_list_gives() {
        // 120 BPM, then 60 from bar 2: at 48 kHz a beat is 24 000 samples, then 48 000.
        let mut p = Project::default();
        let lead = p.track_mut(0).unwrap();
        for start in [PPQ, BAR + PPQ, 2 * BAR] {
            lead.add_note(Note::new(start, PPQ, 60));
        }
        assert!(p.set_tempo(BAR, 60.0));
        assert!(p.set_loop_range(Some((BAR + PPQ, 3 * BAR))));
        let song = p.compile(48_000.0);
        let bar_2 = 4 * 24_000;
        let starts: Vec<(u64, u64)> = song.events(0).iter().map(|e| (e.at, e.hold)).collect();
        let expected = [
            (24_000, 24_000),
            (bar_2 + 48_000, 48_000),
            (bar_2 + 4 * 48_000, 48_000),
        ];
        assert_eq!(starts, expected);
        assert_eq!(song.end(), bar_2 + 3 * 4 * 48_000);
        let loop_samples = Some((bar_2 + 48_000, bar_2 + 8 * 48_000));
        assert_eq!(p.loop_samples(48_000.0), loop_samples);
        // A note played maps back to its tick through the same list.
        assert_eq!(
            p.tempo().map(48_000.0).tick(bar_2 + 48_000),
            f64::from(BAR + PPQ)
        );
    }

    #[test]
    fn notes_under_a_ramp_play_on_the_samples_of_its_integral() {
        // 60 BPM gliding to 120 over bar 1: tick t falls 4 · 48 000 · ln(1 + t / 3840)
        // samples in, at 48 kHz; the integral of 60/BPM.
        let mut p = Project::default();
        let starts = [PPQ, 2 * PPQ + PPQ / 3, BAR, BAR + PPQ];
        for start in starts {
            p.track_mut(0)
                .unwrap()
                .add_note(Note::new(start, PPQ / 4, 60));
        }
        assert!(p.set_tempo(0, 60.0) && p.set_tempo(BAR, 120.0));
        assert!(p.set_tempo_ramp(0, true));
        let integral = |tick: u32| {
            let into = f64::from(tick.min(BAR));
            let ramp = 4.0 * 48_000.0 * (1.0 + into / f64::from(BAR)).ln();
            (ramp + f64::from(tick.saturating_sub(BAR)) * 24_000.0 / f64::from(PPQ)).round()
        };
        let song = p.compile(48_000.0);
        let at: Vec<u64> = song.events(0).iter().map(|e| e.at).collect();
        let want: Vec<u64> = starts.iter().map(|&t| integral(t) as u64).collect();
        assert_eq!(at, want);
        // A change added inside the ramp splits it where it stands: nothing moves.
        assert!(p.add_tempo_change(2 * PPQ));
        assert_eq!(p.tempo().at(2 * PPQ).bpm, 90.0);
        let again = p.compile(48_000.0);
        assert!(
            again
                .events(0)
                .iter()
                .map(|e| e.at)
                .eq(want.iter().copied())
        );
    }

    /// Eighths at 62.5 %: the second 8th of a beat plays 120 ticks late, at 600.
    const SWING: Swing = Swing {
        unit: crate::swing::SwingUnit::Eighths,
        amount: 0.625,
    };

    /// An 8th on the beat, a note from the last 16th of beat 1 into beat 2, and an
    /// off-beat 8th after the tempo halves at beat 3.
    fn swung() -> Project {
        let mut p = Project::default();
        let lead = p.track_mut(0).unwrap();
        for (start, len) in [
            (0, PPQ / 2),
            (3 * PPQ / 4, PPQ / 2),
            (2 * PPQ + PPQ / 2, PPQ / 2),
        ] {
            lead.add_note(Note::new(start, len, 60));
        }
        assert!(p.set_tempo(2 * PPQ, 60.0));
        p.set_swing(Some(SWING));
        p
    }

    #[test]
    fn swing_plays_each_note_on_the_samples_of_its_warped_ticks() {
        let p = swung();
        let song = p.compile(48_000.0);
        let at = |tick| p.tempo().map(48_000.0).sample(tick);
        // The first 8th ends at 600, held through the pair's longer half. The note across
        // the beat starts 3/4 into the short half (780) and ends 1/4 into the next long one
        // (960 + 300); the 8th after the tempo change starts at 1920 + 600 and ends on the
        // beat.
        let expected = [(0, 600), (780, 1260), (2520, 2880)]
            .map(|(start, end)| (at(start), at(end) - at(start)));
        let events: Vec<_> = song.events(0).iter().map(|e| (e.at, e.hold)).collect();
        assert_eq!(events, expected);
        // What isn't a note stays as written.
        let mut straight = p.clone();
        straight.set_swing(None);
        let plain = straight.compile(48_000.0);
        assert_eq!(song.tempo(), plain.tempo());
        assert_eq!(song.end(), plain.end());
        assert_ne!(song.events(0), plain.events(0));
    }

    #[test]
    fn swung_notes_round_to_the_ticks_they_play_on_and_stay_in_the_song() {
        let p = swung();
        let played = p.played_notes(0);
        let ticks: Vec<_> = played.iter().map(|n| (n.start, n.len)).collect();
        assert_eq!(ticks, [(0, 600), (780, 480), (2520, 360)]);
        let mut straight = p.clone();
        straight.set_swing(None);
        assert!(matches!(straight.played_notes(0), Cow::Borrowed(_)));

        // The last tick of a one-bar song plays from 3839.5 to 3840 at 75 %: both ends
        // round to 3840, so it starts a tick before, ending with the song.
        let mut last = Project::default();
        assert!(last.set_length(BAR));
        last.track_mut(0)
            .unwrap()
            .add_note(Note::new(BAR - 1, 1, 60));
        last.set_swing(Some(Swing {
            amount: 0.75,
            ..SWING
        }));
        let note = last.played_notes(0)[0];
        assert_eq!((note.start, note.len), (BAR - 1, 1));
    }

    #[test]
    fn a_note_recorded_against_swing_is_unwarped_before_it_is_rounded() {
        // At 120 BPM and 48 kHz, sample 3014 is tick 120.56, which 60 % 8ths play from
        // written tick 100.47; rounded first, 121 would unwarp to 100.83, so 101.
        let mut p = Project::default();
        p.set_swing(Some(Swing {
            amount: 0.6,
            ..SWING
        }));
        let played = Played {
            key: 60,
            vel: 1.0,
            start: 3014,
            end: 12_000,
        };
        let note = p.written(&played, &p.tempo().map(48_000.0));
        // Sample 12 000 is tick 480, which plays from written 400.
        assert_eq!((note.start, note.len), (100, 300));
        p.set_swing(None);
        let tempo = p.tempo().map(48_000.0);
        assert_eq!(p.written(&played, &tempo), played.note(&tempo), "unswung");
    }

    #[test]
    fn a_swing_amount_outside_its_range_is_clamped_or_refused() {
        let mut p = Project::default();
        p.set_swing(Some(Swing {
            amount: 0.9,
            ..SWING
        }));
        assert_eq!(p.swing().unwrap().amount, 0.75);
        // A NaN would warp every note to the start: refused, the swing as it was.
        let nan = Swing {
            amount: f32::NAN,
            ..SWING
        };
        assert!(!p.set_swing(Some(nan)));
        assert_eq!(p.swing().unwrap().amount, 0.75);
        let mut json: serde_json::Value = serde_json::to_value(&p).unwrap();
        json["swing"]["amount"] = 0.4.into();
        let refused = serde_json::from_value::<Project>(json).unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("swing 40 % is outside 50 to 75 %"),
            "{refused}"
        );
    }

    #[test]
    fn a_time_signature_whose_last_bar_comes_before_a_tempo_change_or_a_note_is_refused() {
        // In 1/16 a bar is 240 ticks, and the last whole one ends at 4 294 967 280; in 16/2
        // a bar is 30 720 ticks, and the last ends at 4 294 963 200, before the change.
        let sixteenth = TimeSignature { beats: 1, unit: 16 };
        let mut p = Project::default();
        assert!(p.set_time_signature(0, sixteenth));
        assert!(p.set_length(p.meter().max_length()));
        assert!(p.set_tempo(4_294_965_000, 90.0));
        let before = p.clone();
        assert!(!p.set_time_signature(0, TimeSignature { beats: 16, unit: 2 }));
        assert_eq!(p, before);
        // One that still reaches it is taken, and the song still saves and opens.
        assert!(p.set_time_signature(0, TimeSignature { beats: 2, unit: 16 }));
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
        // So is one whose last bar comes before a note's end, from the start or a later bar:
        // here a note ends with 1/16's last bar.
        let mut p = Project::default();
        assert!(p.set_time_signature(0, sixteenth));
        let last = p.meter().max_length();
        assert!(p.set_length(last));
        p.track_mut(0)
            .unwrap()
            .add_note(Note::new(last - PPQ, PPQ, 60));
        let before = p.clone();
        assert!(!p.set_time_signature(0, TimeSignature { beats: 16, unit: 2 }));
        assert!(!p.set_time_signature(PPQ, TimeSignature { beats: 16, unit: 2 }));
        assert_eq!(p, before);
    }

    #[test]
    fn tempo_changes_stay_in_the_song_and_move_with_its_bars() {
        let mut p = Project::default();
        assert!(!p.set_tempo(4 * BAR, 90.0), "past the end");
        assert!(!p.set_tempo(BAR, f64::NAN));
        assert!(p.set_tempo(BAR, 90.0) && p.set_tempo(3 * BAR, 150.0));
        assert!(!p.set_length(3 * BAR), "the last change keeps its bar");
        assert!(!p.move_tempo_change(BAR, 3 * BAR), "taken");
        assert!(!p.move_tempo_change(0, PPQ), "the start's stays");
        assert!(!p.move_tempo_change(BAR, 0));
        assert!(p.move_tempo_change(BAR, BAR + PPQ));
        assert!(p.insert_bars(BAR, 1));
        let ticks = |p: &Project| -> Vec<(u32, f64)> {
            p.tempo().changes().map(|c| (c.tick, c.bpm)).collect()
        };
        assert_eq!(
            ticks(&p),
            [(0, 120.0), (2 * BAR + PPQ, 90.0), (4 * BAR, 150.0)]
        );
        // Bars 3 and 4 go: bar 5's 150 starts where they were.
        assert!(p.delete_bars(2 * BAR, 4 * BAR));
        assert_eq!(ticks(&p), [(0, 120.0), (2 * BAR, 150.0)]);
        assert!(!p.remove_tempo_change(0) && !p.remove_tempo_change(BAR));
        assert!(p.remove_tempo_change(2 * BAR));
        assert_eq!(ticks(&p), [(0, 120.0)]);
    }

    #[test]
    fn a_project_holds_one_to_sixteen_tracks() {
        let mut p = Project::default();
        for n in 2..=MAX_TRACKS {
            assert_eq!(p.add_track(track()), Some(n - 1));
        }
        assert_eq!(p.add_track(track()), None, "full");
        let invalid = Track {
            pan: 3.0,
            ..track()
        };
        assert!(p.remove_track(0).is_some());
        assert_eq!(p.add_track(invalid), None, "invalid");
        while p.tracks().len() > 1 {
            assert!(p.remove_track(0).is_some());
        }
        assert_eq!(p.remove_track(0), None, "the last track stays");
        assert_eq!(p.remove_track(5), None);
    }

    #[test]
    fn a_moved_track_takes_its_place_and_the_tracks_between_shift() {
        let mut p = Project::default();
        for name in ["B", "C"] {
            p.add_track(Track::new(name, Instrument::init()));
        }
        p.track_mut(0).unwrap().name = "A".to_owned();
        let names = |p: &Project| {
            p.tracks()
                .iter()
                .map(|t| t.name.clone())
                .collect::<Vec<_>>()
        };
        for (from, to, after) in [(0, 2, ["B", "C", "A"]), (2, 0, ["A", "B", "C"])] {
            let before = p.clone();
            assert!(p.move_track(from, to));
            assert_eq!(names(&p), after);
            // `moved_place` says where each place's track went.
            for i in 0..3 {
                assert_eq!(p.tracks()[moved_place(from, to, i)], before.tracks()[i]);
            }
        }
        assert!(!p.move_track(1, 3), "there is no place 3");
        assert_eq!(names(&p), ["A", "B", "C"]);
    }

    #[test]
    fn inserted_bars_push_later_notes_and_the_loop_on_and_grow_the_song() {
        let mut p = Project::default();
        let track = p.track_mut(0).unwrap();
        // A note before the bar line, one on it and one after: the last two move on.
        for start in [0, BAR, 2 * BAR] {
            track.add_note(Note::new(start, PPQ, 60));
        }
        assert!(p.set_loop_range(Some((BAR, 3 * BAR))));
        assert!(p.insert_bars(BAR, 2));
        let starts: Vec<u32> = p.tracks()[0].notes().iter().map(|n| n.start).collect();
        assert_eq!(starts, [0, 3 * BAR, 4 * BAR]);
        assert_eq!(p.loop_range(), Some((3 * BAR, 5 * BAR)));
        assert_eq!(p.length(), 6 * BAR);
        let before = p.clone();
        assert!(!p.insert_bars(BAR + PPQ, 1), "not on a bar line");
        assert!(!p.insert_bars(BAR, 0), "no bars");
        assert_eq!(p, before);
    }

    #[test]
    fn inserted_bars_that_would_push_the_loop_past_the_last_tick_are_refused() {
        // A crafted file's loop over the last beat a u32 holds: moved on, both its edges
        // would pass the last tick, and a loop starting where it ends won't open again.
        let mut p = Project::default();
        assert!(p.set_loop_range(Some((u32::MAX - PPQ, u32::MAX))));
        let before = p.clone();
        assert!(!p.insert_bars(BAR, 1));
        assert_eq!(p, before);
        // So is the range it would come back with, switched off.
        assert!(p.set_loop_range(None));
        assert!(!p.insert_bars(BAR, 1));
        assert_eq!(p.kept_loop_range(), Some((u32::MAX - PPQ, u32::MAX)));
        assert_eq!(p.length(), DEFAULT_BARS * BAR);
    }

    #[test]
    fn a_loop_switched_off_keeps_its_range_which_bar_edits_move_but_saving_leaves_out() {
        let mut p = Project::default();
        assert!(p.set_length(12 * BAR));
        assert!(p.set_loop_range(Some((4 * BAR, 8 * BAR))));
        assert_eq!(p.kept_loop_range(), None, "looping is on");
        assert!(p.set_loop_range(None));
        assert_eq!(p.kept_loop_range(), Some((4 * BAR, 8 * BAR)));
        // Bars move it as they move the loop.
        assert!(p.insert_bars(0, 1));
        assert_eq!(p.kept_loop_range(), Some((5 * BAR, 9 * BAR)));
        assert!(p.delete_bars(0, 2 * BAR));
        assert_eq!(p.kept_loop_range(), Some((3 * BAR, 7 * BAR)));
        assert_eq!(p.loop_range(), None, "looping stays off");
        // It isn't saved, and a project differing only in it is the same song.
        let saved = serde_json::to_value(&p).unwrap();
        let opened: Project = serde_json::from_value(saved).unwrap();
        assert_eq!(opened.kept_loop_range(), None);
        assert_eq!(opened, p);
        // Bars deleted from under all of it take it away.
        assert!(p.delete_bars(3 * BAR, 7 * BAR));
        assert_eq!(p.kept_loop_range(), None);
        // A new loop replaces it.
        assert!(p.set_loop_range(Some((0, BAR))));
        assert!(p.set_loop_range(Some((BAR, 2 * BAR))));
        assert_eq!(p.kept_loop_range(), None);
        assert!(p.set_loop_range(None));
        assert!(p.set_loop_range(None), "switched off twice");
        assert_eq!(p.kept_loop_range(), Some((BAR, 2 * BAR)));
    }

    #[test]
    fn a_file_with_a_note_past_the_last_whole_bar_is_refused() {
        // The song can't run past the last whole bar a u32 holds, so neither playback nor
        // an export would reach such a note.
        let last = u32::MAX / BAR * BAR;
        let with_note = |note: Note| {
            let mut json = serde_json::to_value(Project::default()).unwrap();
            json["tracks"][0]["notes"] = serde_json::json!([note]);
            serde_json::from_value::<Project>(json)
        };
        let ending_there = with_note(Note::new(last - PPQ, PPQ, 60)).unwrap();
        assert_eq!(ending_there.length(), last);
        let past = Note::new(last - PPQ, PPQ + 1, 60);
        let message = with_note(past).unwrap_err().to_string();
        assert!(message.contains("past the last whole bar"), "{message}");
        // In 7/8 the last whole bar falls elsewhere.
        let seven_eight = TimeSignature { beats: 7, unit: 8 };
        let last = u32::MAX / seven_eight.bar() * seven_eight.bar();
        let mut json = serde_json::to_value(Project::default()).unwrap();
        json["time_signature"] = serde_json::to_value(seven_eight).unwrap();
        json["length"] = seven_eight.bar().into();
        json["tracks"][0]["notes"] = serde_json::json!([Note::new(last, 1, 60)]);
        assert!(serde_json::from_value::<Project>(json).is_err());
    }

    #[test]
    fn deleted_bars_take_their_notes_and_pull_the_rest_back() {
        let mut p = Project::default();
        let track = p.track_mut(0).unwrap();
        // One note held into the bars, one inside them, one after them.
        for (start, len) in [(0, 2 * BAR), (BAR + PPQ, PPQ), (3 * BAR, PPQ)] {
            track.add_note(Note::new(start, len, 60));
        }
        assert!(p.set_loop_range(Some((2 * BAR, 4 * BAR))));
        assert!(p.delete_bars(BAR, 3 * BAR));
        let notes: Vec<(u32, u32)> = p.tracks()[0]
            .notes()
            .iter()
            .map(|n| (n.start, n.len))
            .collect();
        assert_eq!(notes, [(0, BAR), (BAR, PPQ)]);
        assert_eq!(p.loop_range(), Some((BAR, 2 * BAR)));
        assert_eq!(p.length(), 2 * BAR);
        // Deleting every bar leaves one, and a loop with nothing in it goes.
        assert!(p.delete_bars(0, 2 * BAR));
        assert!(p.tracks()[0].notes().is_empty());
        assert_eq!((p.length(), p.loop_range()), (BAR, None));
        assert!(!p.delete_bars(PPQ, BAR), "not on a bar line");
        assert!(!p.delete_bars(0, 2 * BAR), "past the song's end");
    }

    #[test]
    fn every_scale_holds_the_keys_music_gives_it() {
        use ScaleKind::*;
        let middle_octave =
            |scale: Scale| (60..72).filter(|&k| scale.contains(k)).collect::<Vec<u8>>();
        let c_major = [60, 62, 64, 65, 67, 69, 71];
        // Each church mode is the major scale from one of its degrees: these all hold C
        // major's keys.
        let modes = [
            (0, Major),
            (2, Dorian),
            (4, Phrygian),
            (5, Lydian),
            (7, Mixolydian),
            (9, Minor),
            (11, Locrian),
        ];
        for (root, kind) in modes {
            let scale = Scale { root, kind };
            assert_eq!(middle_octave(scale), c_major, "{scale}");
        }
        // The pentatonics leave out the major scale's 4th and 7th; A minor's is C major's.
        let c_pentatonic = [60, 62, 64, 67, 69];
        let pentatonics = [(0, MajorPentatonic), (9, MinorPentatonic)];
        for (root, kind) in pentatonics {
            let scale = Scale { root, kind };
            assert_eq!(middle_octave(scale), c_pentatonic, "{scale}");
        }
        // The blues scale: the minor pentatonic and its flat 5th.
        let c_blues = Scale {
            root: 0,
            kind: Blues,
        };
        assert_eq!(middle_octave(c_blues), [60, 63, 65, 66, 67, 70]);
        // Every octave alike, out to MIDI's ends, in every key.
        for kind in ScaleKind::ALL {
            for root in 0..12 {
                let scale = Scale { root, kind };
                for key in 0..=115 {
                    assert_eq!(
                        scale.contains(key),
                        scale.contains(key + 12),
                        "{scale} {key}"
                    );
                }
            }
        }
        let f_sharp_minor = Scale {
            root: 6,
            kind: MinorPentatonic,
        };
        assert_eq!(f_sharp_minor.to_string(), "F# minor pentatonic");
    }

    #[test]
    fn snapping_to_a_scale_takes_a_key_to_its_nearest_degree_the_lower_of_two() {
        use ScaleKind::*;
        let c_major = Scale {
            root: 0,
            kind: Major,
        };
        assert_eq!(c_major.nearest(64), 64, "in the scale");
        assert_eq!(c_major.nearest(61), 60, "a semitone either way: the lower");
        assert_eq!(c_major.nearest(66), 65);
        // Across the pentatonic's gaps of three semitones, the nearer.
        let c_pentatonic = Scale {
            root: 0,
            kind: MajorPentatonic,
        };
        assert_eq!(c_pentatonic.nearest(65), 64, "F to E");
        assert_eq!(c_pentatonic.nearest(66), 67, "F♯ to G");
        assert_eq!(c_pentatonic.nearest(71), 72, "B to the C above");
        // At MIDI's ends only real keys count: past 127 or below 0 there are none.
        let d_major = Scale {
            root: 2,
            kind: Major,
        };
        assert_eq!(d_major.nearest(0), 1, "C♯, as no B lies below");
        let c_sharp_pentatonic = Scale {
            root: 1,
            kind: MajorPentatonic,
        };
        assert_eq!(
            c_sharp_pentatonic.nearest(127),
            125,
            "F, as G♯ would be 128"
        );
    }

    #[test]
    fn added_tracks_take_the_colour_after_the_last_ones() {
        let mut p = Project::default();
        let colours = |p: &Project| p.tracks().iter().map(|t| t.colour).collect::<Vec<_>>();
        for _ in 0..2 {
            p.add_track(track());
        }
        assert_eq!(colours(&p), [0, 1, 2]);
        // A deleted track's colour isn't given to the next one, which follows the last.
        p.remove_track(1);
        p.add_track(track());
        assert_eq!(colours(&p), [0, 2, 3]);
        while p.tracks().len() < MAX_TRACKS {
            p.add_track(track());
        }
        // After the twelfth colour, the first again.
        assert_eq!(
            colours(&p),
            [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4]
        );
    }

    #[test]
    fn editing_a_copy_leaves_the_original_unchanged() {
        let mut original = Project::default();
        original.add_track(track());
        original
            .track_mut(0)
            .unwrap()
            .add_note(Note::new(0, PPQ, 60));
        let mut copy = original.clone();
        let edited = copy.track_mut(0).unwrap();
        edited.add_note(Note::new(PPQ, PPQ, 62));
        Arc::make_mut(&mut edited.instrument).gain = 0.25;
        assert_eq!(original.tracks()[0].notes().len(), 1);
        assert_eq!(
            original.tracks()[0].instrument.gain,
            Instrument::init().gain
        );
        assert_ne!(copy, original);
        // The untouched track still shares its instrument and notes with the original.
        let (kept, copied) = (&original.tracks()[1], &copy.tracks()[1]);
        assert!(Arc::ptr_eq(&kept.instrument, &copied.instrument));
        assert!(Arc::ptr_eq(&kept.notes, &copied.notes));
    }

    #[test]
    fn removing_a_return_takes_its_sends_and_moves_the_next_up_with_its_own() {
        use crate::mix::{ExtraReturn, SEND_OFF_DB};
        let mut p = Project::default();
        let mut returns = *p.returns();
        let reverb = ExtraReturn::Reverb(returns.reverb);
        let delay = ExtraReturn::Delay(returns.delay);
        assert!(returns.add(reverb) && returns.add(delay));
        assert!(!returns.add(reverb), "four at most");
        assert!(p.set_returns(returns));
        p.track_mut(0).unwrap().extra_sends_db = [-6.0, -12.0];
        assert!(!p.set_returns(Returns::default()), "a track sends to them");
        assert!(!p.remove_return(1), "the delay stays");
        assert!(p.remove_return(2));
        assert_eq!(p.returns().extra(), [delay]);
        assert_eq!(p.tracks()[0].extra_sends_db, [-12.0, SEND_OFF_DB]);
        assert!(!p.remove_return(3));
        assert!(p.remove_return(2));
        assert_eq!(*p.returns(), Returns::default());
        assert_eq!(p.tracks()[0].extra_sends_db, NO_SENDS);
    }

    #[test]
    fn a_returns_effect_lanes_go_with_it_and_need_a_return_of_its_kind() {
        use crate::automation::BusParam;
        use crate::mix::ExtraReturn;
        let mut p = Project::default();
        // A track has no reverb or delay of its own: their lanes are the returns'.
        for e in &EffectParam::ALL[EffectParam::TRACK..] {
            assert!(!p.set_point(0, Param::Effect(*e), 0, 0.5), "{e:?}");
        }
        assert!(p.set_point(0, Param::Effect(EffectParam::RotarySpeed), 0, 0.5));
        let decay = |n| BusParam::Return(n, EffectParam::DecayS);
        let feedback = |n| BusParam::Return(n, EffectParam::Feedback);
        assert!(!p.set_bus_point(decay(1), 0, 1.0), "the delay has no decay");
        assert!(!p.set_bus_point(feedback(2), 0, 0.5), "no third return");
        let mut returns = *p.returns();
        assert!(returns.add(ExtraReturn::Delay(returns.delay)));
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(p.set_returns(returns));
        assert!(p.set_bus_point(feedback(2), 0, 0.5));
        assert!(p.set_bus_point(decay(3), BAR, 1.0));
        // A third return of another kind would leave its lane with nothing to move.
        let mut swapped = Returns::default();
        assert!(swapped.add(ExtraReturn::Reverb(swapped.reverb)));
        assert!(swapped.add(ExtraReturn::Reverb(swapped.reverb)));
        assert!(!p.set_returns(swapped));
        // Removing the third takes its lane; the fourth's moves up with it.
        assert!(p.remove_return(2));
        assert!(p.bus_automation().line(feedback(2)).is_empty());
        let moved = p.bus_automation().line(decay(2)).points().to_vec();
        assert_eq!(
            moved,
            [Point {
                tick: BAR,
                value: 1.0
            }]
        );
        assert!(p.bus_automation().line(decay(3)).is_empty());
    }

    #[test]
    fn removing_a_return_takes_its_send_lane_and_moves_the_next_up_with_its_own() {
        use crate::mix::ExtraReturn;
        let mut p = Project::default();
        let send = |n| Param::Send(n);
        assert!(!p.set_point(0, send(2), 0, -6.0), "no third return yet");
        let mut returns = *p.returns();
        let reverb = ExtraReturn::Reverb(returns.reverb);
        assert!(returns.add(reverb) && returns.add(reverb));
        assert!(p.set_returns(returns));
        assert!(p.set_point(0, send(2), 0, -6.0));
        assert!(p.set_point(0, send(3), BAR, -12.0));
        assert!(!p.set_returns(Returns::default()), "a lane sends to them");
        // The strip leaves an automated send at full, for its line to set.
        assert_eq!(
            p.tracks()[0].strip(false, 48_000.0).sends,
            [0.0, 0.0, 1.0, 1.0]
        );
        let points = |p: &Project, n| p.tracks()[0].automation().line(send(n)).points().to_vec();
        assert!(p.remove_return(2));
        assert_eq!(
            points(&p, 2),
            [Point {
                tick: BAR,
                value: -12.0
            }]
        );
        assert_eq!(points(&p, 3), []);
        assert!(!p.set_point(0, send(3), 0, -6.0), "return 4 is gone");
        assert!(p.remove_return(2));
        assert_eq!(points(&p, 2), []);
        assert!(!p.tracks()[0].automation().needs_version_3());
        assert_eq!(p.tracks()[0].strip(false, 48_000.0).sends, [0.0; 4]);
    }

    #[test]
    fn a_tracks_strip_follows_its_gain_pan_mute_solo_and_sends() {
        const RATE: f32 = 48_000.0;
        let gains = |s: Strip| (s.gain_l, s.gain_r);
        let close = |s: Strip, (l, r): (f32, f32)| {
            (s.gain_l - l).abs() < 1e-6 && (s.gain_r - r).abs() < 1e-6
        };
        let mut t = track();
        let centre = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            close(t.strip(false, RATE), (centre, centre)),
            "-3 dB each side"
        );
        assert_eq!(t.strip(false, RATE).sends, [0.0; 4], "no sends");
        t.pan = -1.0;
        assert!(close(t.strip(false, RATE), (1.0, 0.0)));
        t.pan = 1.0;
        t.gain_db = -6.0;
        assert!(close(t.strip(false, RATE), (0.0, 10_f32.powf(-0.3))));
        // Constant power: the same total at any pan.
        t.pan = 0.3;
        let (gain_l, gain_r) = gains(t.strip(false, RATE));
        assert!((gain_l * gain_l + gain_r * gain_r - 10_f32.powf(-0.6)).abs() < 1e-6);
        t.sends_db = [0.0, -6.0];
        t.extra_sends_db = [-6.0, 0.0];
        let sends = t.strip(false, RATE).sends;
        assert!(sends[0] == 1.0 && (sends[1] - 0.501_187).abs() < 1e-6);
        assert!((sends[2] - 0.501_187).abs() < 1e-6 && sends[3] == 1.0);
        // Silent when muted, or when others are soloed; a soloed track plays.
        t.mute = true;
        assert_eq!(gains(t.strip(false, RATE)), (0.0, 0.0));
        t.mute = false;
        assert_eq!(gains(t.strip(true, RATE)), (0.0, 0.0));
        t.solo = true;
        assert_eq!(t.strip(true, RATE), t.strip(false, RATE));
        let mut p = Project::default();
        assert!(!p.any_solo());
        p.track_mut(0).unwrap().solo = true;
        assert!(p.any_solo());
    }

    #[test]
    fn the_tempo_and_master_gain_stay_in_range_and_the_loop_runs_forwards() {
        let mut p = Project::default();
        assert!(p.set_tempo(0, 1_000.0));
        assert_eq!(p.tempo().at(0).bpm, *BPM_RANGE.end());
        assert!(!p.set_tempo(0, f64::NAN));
        assert_eq!(p.tempo().at(0).bpm, *BPM_RANGE.end());
        p.set_master_gain_db(-6.0);
        assert!((p.master_params(48_000.0).gain - 0.501_187).abs() < 1e-6);
        p.set_master_gain_db(-100.0);
        assert_eq!(p.master_gain_db(), *GAIN_DB_RANGE.start());
        p.set_master_gain_db(f32::NAN);
        assert_eq!(p.master_gain_db(), *GAIN_DB_RANGE.start());
        assert!(!p.set_loop_range(Some((BAR, 0))));
        assert_eq!(p.loop_range(), None);
        assert!(p.set_loop_range(Some((0, BAR))));
        assert!(p.set_loop_range(None));
        assert_eq!(p.loop_range(), None);
    }

    #[derive(Clone, Debug)]
    enum Op {
        Add(u32, u32, u8),
        Move(usize, u32, u8),
        Resize(usize, u32),
        Remove(usize),
    }

    fn op() -> impl Strategy<Value = Op> {
        // Starts cluster on a few ticks so ties are common; lengths and keys run past
        // their limits so refusals happen too.
        let start = prop_oneof![0..4u32, 0..10 * BAR, Just(u32::MAX - 10)];
        let len = prop_oneof![0..2u32, 1..2 * BAR];
        let key = 0..=130u8;
        prop_oneof![
            (start.clone(), len.clone(), key.clone()).prop_map(|(s, l, k)| Op::Add(s, l, k)),
            (any::<usize>(), start, key).prop_map(|(i, s, k)| Op::Move(i, s, k)),
            (any::<usize>(), len).prop_map(|(i, l)| Op::Resize(i, l)),
            any::<usize>().prop_map(Op::Remove),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn random_note_edits_keep_the_notes_valid_and_sorted(ops in prop::collection::vec(op(), 100)) {
            let mut t = track();
            for op in &ops {
                let before = t.notes().len();
                // Indices run past the end now and then.
                let pick = |i: usize| i % (before + 1);
                let count_change = match *op {
                    Op::Add(s, l, k) => isize::from(t.add_note(Note::new(s, l, k)).is_some()),
                    Op::Move(i, s, k) => {
                        if let Some(at) = t.move_note(pick(i), s, k) {
                            prop_assert_eq!((t.notes()[at].start, t.notes()[at].key), (s, k));
                        }
                        0
                    }
                    Op::Resize(i, l) => {
                        t.resize_note(pick(i), l);
                        0
                    }
                    Op::Remove(i) => -isize::from(t.remove_note(pick(i)).is_some()),
                };
                prop_assert_eq!(t.notes().len() as isize, before as isize + count_change);
                prop_assert!(t.check().is_ok(), "{:?} left {:?}", op, t.notes());
            }
        }
    }
}
