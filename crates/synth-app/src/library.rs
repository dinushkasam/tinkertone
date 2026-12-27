//! The Library (MVP design §2.11): every instrument there is to pick, grouped by
//! category, found by name and starred as favourites. Clicking one plays a short phrase
//! suited to it from the engine's preview slot; double-clicking it, or dragging it onto a
//! track, gives the track its own copy. Narrow, as in the Compose layout, it is a list
//! grouped by category; wide, a sidebar of categories beside cards, as its approved
//! mockup (`mockups/library.rs`).
//!
//! The built-in instruments are embedded ([`EMBEDDED`]): the nine POC presets as Classic
//! synth, and the instruments analysed from recordings or designed by hand in `library/`.
//! My instruments are the instrument files in the `My instruments` folder of the app's
//! data folder, where the Sound view's Save as… and Open… start.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Button, Color32, CursorIcon, DragAndDrop, FontId, Id, LayerId, Margin, Order,
    Painter, Pos2, Rect, Response, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_AIR, ICON_ALBUM, ICON_APPS, ICON_CAMPAIGN, ICON_EXPAND_MORE, ICON_LINE_WEIGHT,
    ICON_MUSIC_NOTE, ICON_PERSON, ICON_PIANO, ICON_SEARCH, ICON_SPEAKER, ICON_SSID_CHART,
    ICON_STAR, ICON_STOP, ICON_TOUCH_APP,
};
use synth_core::instrument::{Category, Instrument};
use synth_core::song::Event;

use crate::actions::{self, Action, IconButton};
use crate::presets;
use crate::theme::{
    self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, Palette, SMALL_SIZE,
    TEXT_SIZE, TOOLBAR_ICON_SIZE,
};
use crate::widgets::empty_hint;

/// The favourites' key in eframe's storage.
pub const STORAGE_KEY: &str = "library";
/// The folder of My instruments, in the app's data folder.
pub const MY_INSTRUMENTS: &str = "My instruments";
/// What every embedded instrument may take together, in bytes (MVP design §3.4); a test
/// holds them to it.
#[cfg(test)]
const EMBEDDED_BUDGET: usize = 25_000_000;

// ---------------------------------------------------------------------------------------
// The embedded instruments

/// An instrument built into the app.
pub struct Embedded {
    /// Its name, as its file has it.
    name: &'static str,
    category: Category,
    /// The line under its name in the Library: where it comes from.
    detail: &'static str,
    /// What its preview plays.
    phrase: Phrase,
    /// Its instrument file.
    json: &'static str,
    /// How far over its file's level the Library plays it, dB: a drum's, so its typical
    /// part sounds about as loud as the other instruments' (#249); 0 for the rest.
    level_db: f32,
}

/// One of the POC's presets, a POC preset file, in Classic synth; its preview plays
/// `phrase`.
const fn classic(name: &'static str, phrase: Phrase, json: &'static str) -> Embedded {
    Embedded {
        name,
        category: Category::Synth,
        detail: "Classic synth",
        phrase,
        json,
        level_db: 0.0,
    }
}

/// An instrument analysed from recordings (MVP design §5) or designed by hand, an
/// instrument file in `library/` whose category is `category`; `detail` says where it
/// comes from ("Recorded · Iowa"), and its preview plays its category's phrase.
const fn recorded(
    name: &'static str,
    category: Category,
    detail: &'static str,
    json: &'static str,
) -> Embedded {
    Embedded {
        name,
        category,
        detail,
        phrase: Phrase::of(category),
        json,
        level_db: 0.0,
    }
}

impl Embedded {
    /// Played `level_db` over its file's level.
    const fn louder(self, level_db: f32) -> Embedded {
        Embedded { level_db, ..self }
    }
}

/// The embedded instruments, in the order the Library lists each category. Adding one is
/// one line here, with its file in `library/`, for example
///
/// ```text
/// recorded("Flute", Category::Woodwinds, "Recorded · Iowa", include_str!("../../../library/flute.instrument.json")),
/// ```
///
/// The tests check that each loads, with the name and category given here, and that all
/// of them stay within [`EMBEDDED_BUDGET`].
pub const EMBEDDED: &[Embedded] = &[
    classic(
        "Organ",
        Phrase::Melody,
        include_str!("../../../presets/organ.json"),
    ),
    classic(
        "Chip square",
        Phrase::Melody,
        include_str!("../../../presets/chip-square.json"),
    ),
    classic(
        "Piano-ish",
        Phrase::Melody,
        include_str!("../../../presets/piano-ish.json"),
    ),
    classic(
        "Bowed string",
        Phrase::Melody,
        include_str!("../../../presets/bowed-string.json"),
    ),
    classic(
        "Flute",
        Phrase::Melody,
        include_str!("../../../presets/flute.json"),
    ),
    classic(
        "Bass",
        Phrase::Bass,
        include_str!("../../../presets/bass.json"),
    ),
    classic(
        "Kick",
        Phrase::Hits(36),
        include_str!("../../../presets/kick.json"),
    )
    .louder(2.2),
    classic(
        "Snare",
        Phrase::Hits(38),
        include_str!("../../../presets/snare.json"),
    )
    .louder(7.2),
    classic(
        "Hi-hat",
        Phrase::Hits(42),
        include_str!("../../../presets/hi-hat.json"),
    )
    .louder(8.3),
    recorded(
        "Drums",
        Category::Drums,
        "Recorded · VCSL",
        include_str!("../../../library/drums.instrument.json"),
    )
    .louder(8.2),
    recorded(
        "Flute",
        Category::Woodwinds,
        "Recorded · Iowa",
        include_str!("../../../library/flute.instrument.json"),
    ),
    recorded(
        "Trumpet",
        Category::Brass,
        "Recorded · Iowa",
        include_str!("../../../library/trumpet.instrument.json"),
    ),
    recorded(
        "Trumpet, straight mute",
        Category::Brass,
        "Recorded · VSCO 2",
        include_str!("../../../library/trumpet-straight.instrument.json"),
    ),
    recorded(
        "Trumpet, harmon mute",
        Category::Brass,
        "Recorded · VSCO 2",
        include_str!("../../../library/trumpet-harmon.instrument.json"),
    ),
    recorded(
        "Violin",
        Category::Strings,
        "Recorded · Iowa",
        include_str!("../../../library/violin.instrument.json"),
    ),
    recorded(
        "Cello",
        Category::Strings,
        "Recorded · Iowa",
        include_str!("../../../library/cello.instrument.json"),
    ),
    recorded(
        "Double bass, bowed",
        Category::Strings,
        "Recorded · Karoryfer",
        include_str!("../../../library/double-bass-bowed.instrument.json"),
    ),
    recorded(
        "Acoustic guitar",
        Category::Guitars,
        "Recorded · Iowa",
        include_str!("../../../library/guitar.instrument.json"),
    ),
    recorded(
        "Electric bass",
        Category::Bass,
        "Recorded · Karoryfer",
        include_str!("../../../library/bass.instrument.json"),
    ),
    recorded(
        "Double bass, plucked",
        Category::Bass,
        "Recorded · Iowa",
        include_str!("../../../library/double-bass-plucked.instrument.json"),
    ),
    recorded(
        "Grand piano",
        Category::Keys,
        "Recorded · VCSL",
        include_str!("../../../library/piano.instrument.json"),
    ),
    recorded(
        "Pipe organ",
        Category::Keys,
        "Recorded · VCSL",
        include_str!("../../../library/organ.instrument.json"),
    ),
    recorded(
        "Pipe organ, quiet",
        Category::Keys,
        "Recorded · VCSL",
        include_str!("../../../library/organ-quiet.instrument.json"),
    ),
    recorded(
        "Electric piano",
        Category::Keys,
        "Recorded · jRhodes3d",
        include_str!("../../../library/epiano.instrument.json"),
    ),
    recorded(
        "Drawbar organ",
        Category::Keys,
        "Designed · TinkerTone",
        include_str!("../../../library/designed/drawbar-organ.instrument.json"),
    ),
];

impl Embedded {
    /// The instrument, read from its file, in its category, at its level.
    fn load(&self) -> Result<Instrument, String> {
        let mut instrument = synth_core::file::instrument_from_json(self.json)?;
        instrument.category = self.category;
        if self.level_db != 0.0 {
            raise(&mut instrument, self.level_db);
            instrument.check().map_err(|e| e.to_string())?;
        }
        Ok(instrument)
    }
}

/// Plays `inst` `db` louder: its gain goes up, to 1 at most, and each zone's boost takes
/// the rest.
fn raise(inst: &mut Instrument, db: f32) {
    let wanted = inst.gain * 10_f32.powf(db / 20.0);
    let gain = wanted.min(1.0);
    inst.gain = gain;
    for i in 0..inst.zones().len() {
        if let Some(zone) = inst.zone_mut(i) {
            zone.sound.boost *= wanted / gain;
        }
    }
}

/// The Classic synth instruments: the POC's nine presets, in order.
pub fn classic_synth() -> impl Iterator<Item = Instrument> {
    (EMBEDDED.iter())
        .filter(|embedded| embedded.category == Category::Synth)
        .map(|embedded| embedded.load().expect("the embedded instruments are valid"))
}

/// The embedded instrument named `name` in `category`, read from its file: for songs
/// built without the Library at hand, as the lessons' are.
pub fn built_in(name: &str, category: Category) -> Instrument {
    (EMBEDDED.iter())
        .find(|e| e.name == name && e.category == category)
        .unwrap_or_else(|| panic!("no embedded {name} in {category:?}"))
        .load()
        .expect("the embedded instruments are valid")
}

/// The key a Classic synth drum (Kick, Snare or Hi-hat) is played on, as its preview
/// plays it, if `inst` is one: known by its name and category.
pub fn piece_key(inst: &Instrument) -> Option<u8> {
    EMBEDDED.iter().find_map(|e| match e.phrase {
        Phrase::Hits(key) if e.category == inst.category && e.name == inst.name => Some(key),
        _ => None,
    })
}

// ---------------------------------------------------------------------------------------
// Previews

/// An eighth note at the previews' tempo, 120 BPM, in seconds.
pub const EIGHTH: f64 = 0.25;

/// The short phrase a preview plays, suited to the instrument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phrase {
    /// Up a chord to the octave and back, from the C nearest the middle of the keys the
    /// instrument plays.
    Melody,
    /// The same from C2, two octaves under middle C: for a bass.
    Bass,
    /// A rhythm on one key: a single drum.
    Hits(u8),
    /// A bar of kick, snare and hi-hat on the General MIDI drum keys: a kit.
    Groove,
}

/// A note of a phrase: when it starts and how long its key is held, in seconds, its key
/// and its velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhraseNote {
    pub start: f64,
    pub len: f64,
    pub key: u8,
    pub vel: f32,
}

impl Phrase {
    /// The phrase for an instrument of `category` that names none: a groove for drums, a
    /// low melody for a bass, a melody otherwise.
    pub const fn of(category: Category) -> Phrase {
        match category {
            Category::Drums => Phrase::Groove,
            Category::Bass => Phrase::Bass,
            _ => Phrase::Melody,
        }
    }

    /// Its notes for `inst`, by start: about two seconds of them.
    pub fn notes(self, inst: &Instrument) -> Vec<PhraseNote> {
        // (start, length) in eighths, key, velocity.
        let notes: Vec<(f64, f64, u8, f32)> = match self {
            Phrase::Melody | Phrase::Bass => {
                let root = melody_root(inst, self == Phrase::Bass);
                let steps = [0, 4, 7, 12, 7, 4, 0];
                (steps.iter().enumerate())
                    .map(|(i, &step)| {
                        let len = if i + 1 == steps.len() { 3.0 } else { 0.9 };
                        (i as f64, len, root.saturating_add(step).min(127), 0.8)
                    })
                    .collect()
            }
            Phrase::Hits(key) => [(0.0, 1.0), (2.0, 0.8), (3.0, 0.6), (4.0, 1.0), (6.0, 0.8)]
                .into_iter()
                .map(|(start, vel)| (start, 0.5, key, vel))
                .collect(),
            Phrase::Groove => {
                let hats = (0..8).map(|i| {
                    let vel = if i % 2 == 0 { 0.6 } else { 0.45 };
                    (f64::from(i), 0.5, 42, vel)
                });
                let kicks =
                    [(0.0, 1.0), (3.0, 0.8), (4.0, 1.0)].map(|(at, vel)| (at, 0.5, 36, vel));
                let snares = [2.0, 6.0].map(|at| (at, 0.5, 38, 0.9));
                let mut notes: Vec<_> = hats.chain(kicks).chain(snares).collect();
                notes.sort_by(|a, b| a.0.total_cmp(&b.0));
                notes
            }
        };
        (notes.into_iter())
            .map(|(start, len, key, vel)| PhraseNote {
                start: start * EIGHTH,
                len: len * EIGHTH,
                key,
                vel,
            })
            .collect()
    }
}

/// Where a melody starts: the C nearest the middle of the keys `inst` plays (C4 for one
/// that plays every key), or C2 for a bass, and kept where the octave above it is in those
/// keys, if it fits.
fn melody_root(inst: &Instrument, bass: bool) -> u8 {
    let low = (inst.zones().iter()).map(|z| z.keys.0).min().unwrap_or(0);
    let high = (inst.zones().iter()).map(|z| z.keys.1).max().unwrap_or(127);
    // A recorded bass's middle is already low: two octaves under it would be C1.
    let wanted = if bass {
        36
    } else {
        (u32::from(low) + u32::from(high)) / 2
    };
    let c = ((wanted + 6) / 12 * 12).min(127) as u8;
    c.clamp(low, high.saturating_sub(12).max(low))
}

/// `notes` as engine events at `sample_rate`.
pub fn events(notes: &[PhraseNote], sample_rate: f32) -> Arc<[Event]> {
    let samples = |seconds: f64| (seconds * f64::from(sample_rate)).round() as u64;
    (notes.iter())
        .map(|note| Event {
            at: samples(note.start),
            hold: samples(note.len),
            key: note.key,
            vel: note.vel,
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// The Library's instruments

/// An instrument the Library lists.
struct Entry {
    name: String,
    /// Where the Library lists it: its category, or My instruments for the ones saved.
    section: Category,
    /// The line under its name: where it comes from, or when it was saved.
    detail: String,
    phrase: Phrase,
    /// Its key among the favourites.
    key: String,
    source: Source,
}

/// Where an entry's instrument comes from.
enum Source {
    Embedded(&'static Embedded),
    /// One of My instruments, read when the folder was.
    Saved(Arc<Instrument>),
}

/// The Library's own state: its instruments, the favourites, the search, and which
/// instrument was picked last. Only the favourites are kept between sessions.
pub struct Library {
    entries: Vec<Entry>,
    /// The embedded instruments read so far, by their place in [`EMBEDDED`].
    loaded: Vec<Option<Arc<Instrument>>>,
    /// Where My instruments live; none without a data folder.
    folder: Option<PathBuf>,
    favourites: BTreeSet<String>,
    search: String,
    /// What the wide layout shows.
    shown: Shown,
    /// Whether the narrow layout lists only the favourites.
    favourites_only: bool,
    /// The sections the narrow layout has folded away.
    folded: BTreeSet<Category>,
    /// The key of the instrument clicked last: the one tried, and the one Use takes.
    picked: Option<String>,
    /// The search field takes the keyboard on the next frame.
    focus_search: bool,
    /// Why the last instrument picked couldn't be read.
    error: Option<String>,
}

/// What the wide layout shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    All,
    Favourites,
    Category(Category),
}

/// What the app tells the Library each frame.
pub struct Situation<'a> {
    /// The selected track's name, which Use gives the instrument to.
    pub track: &'a str,
    /// Whether the engine is playing a preview.
    pub previewing: bool,
}

/// What a frame of the Library asks of the app.
#[derive(Debug, Default, PartialEq)]
pub struct LibraryOutput {
    /// Play this instrument's preview.
    pub try_entry: Option<usize>,
    /// Stop the preview.
    pub stop: bool,
    /// Give the selected track a copy of this instrument.
    pub use_entry: Option<usize>,
}

/// An instrument being dragged from the Library.
#[derive(Clone, Copy, Debug)]
struct Dragged(usize);

/// An instrument dropped on a track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    pub entry: usize,
    pub track: usize,
}

impl Library {
    /// The Library with the embedded instruments, `favourites` as kept, and My instruments
    /// from the folder in `data`, the app's data folder (none: no My instruments).
    pub fn new(favourites: BTreeSet<String>, data: Option<&Path>) -> Self {
        let entries = (EMBEDDED.iter())
            .map(|embedded| Entry {
                name: embedded.name.to_owned(),
                section: embedded.category,
                detail: embedded.detail.to_owned(),
                phrase: embedded.phrase,
                key: format!("{}/{}", embedded.category.name(), embedded.name),
                source: Source::Embedded(embedded),
            })
            .collect();
        let mut library = Self {
            entries,
            loaded: vec![None; EMBEDDED.len()],
            folder: data.map(|data| data.join(MY_INSTRUMENTS)),
            favourites,
            search: String::new(),
            shown: Shown::All,
            favourites_only: false,
            folded: BTreeSet::new(),
            picked: None,
            focus_search: false,
            error: None,
        };
        library.refresh();
        library
    }

    /// The favourites, for eframe's storage.
    pub fn favourites(&self) -> &BTreeSet<String> {
        &self.favourites
    }

    /// The folder of My instruments, if there is a data folder.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Reads My instruments again from their folder: every instrument file in it that
    /// opens, by file name. A file that doesn't open is left out.
    pub fn refresh(&mut self) {
        self.entries.truncate(EMBEDDED.len());
        let Some(folder) = &self.folder else {
            return;
        };
        let Ok(dir) = std::fs::read_dir(folder) else {
            return;
        };
        let mut files: Vec<PathBuf> = (dir.filter_map(Result::ok))
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();
        for path in files {
            let Ok(instrument) = presets::load(&path) else {
                continue;
            };
            let file = path
                .file_name()
                .map_or_else(String::new, |f| f.to_string_lossy().into_owned());
            let saved = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            self.entries.push(Entry {
                name: instrument.name.clone(),
                section: Category::Mine,
                detail: saved.map_or_else(|| "Saved".to_owned(), saved_on),
                phrase: Phrase::of(instrument.category),
                key: format!("{}/{file}", Category::Mine.name()),
                source: Source::Saved(Arc::new(instrument)),
            });
        }
    }

    /// The instrument My instruments lists from the file at `path`, as Use gives it, if it
    /// lists one from there.
    pub fn saved(&self, path: &Path) -> Option<&Arc<Instrument>> {
        let file = path.file_name()?.to_string_lossy();
        if path.parent() != self.folder.as_deref() {
            return None;
        }
        let key = format!("{}/{file}", Category::Mine.name());
        (self.entries.iter())
            .find(|entry| entry.key == key)
            .and_then(|entry| match &entry.source {
                Source::Saved(instrument) => Some(instrument),
                Source::Embedded(_) => None,
            })
    }

    /// The search field takes the keyboard on the next frame, as Pick from Library asks.
    pub fn focus_search(&mut self) {
        self.focus_search = true;
    }

    /// Entry `entry`'s instrument, read once, in its category.
    pub fn instrument(&mut self, entry: usize) -> Result<Arc<Instrument>, String> {
        let source = &self.entries.get(entry).ok_or("no such instrument")?.source;
        match source {
            Source::Saved(instrument) => Ok(Arc::clone(instrument)),
            Source::Embedded(embedded) => {
                let place = EMBEDDED
                    .iter()
                    .position(|e| std::ptr::eq(e, *embedded))
                    .expect("an embedded instrument");
                if let Some(loaded) = &self.loaded[place] {
                    return Ok(Arc::clone(loaded));
                }
                let loaded = Arc::new(embedded.load()?);
                self.loaded[place] = Some(Arc::clone(&loaded));
                Ok(loaded)
            }
        }
    }

    /// The embedded instrument named `name` in `category`, read once.
    pub fn embedded(&mut self, name: &str, category: Category) -> Arc<Instrument> {
        // The embedded instruments come first among the entries, in their order.
        let entry = (EMBEDDED.iter())
            .position(|e| e.name == name && e.category == category)
            .unwrap_or_else(|| panic!("no embedded {name} in {category:?}"));
        self.instrument(entry)
            .expect("the embedded instruments are valid")
    }

    /// Entry `entry`'s instrument and the events of its preview at `sample_rate`; if it
    /// can't be read, the Library says why.
    pub fn preview(
        &mut self,
        entry: usize,
        sample_rate: f32,
    ) -> Option<(Arc<Instrument>, Arc<[Event]>)> {
        let instrument = self.read(entry)?;
        let notes = self.entries[entry].phrase.notes(&instrument);
        Some((instrument, events(&notes, sample_rate)))
    }

    /// Entry `entry`'s instrument; if it can't be read, the Library says why.
    pub fn read(&mut self, entry: usize) -> Option<Arc<Instrument>> {
        match self.instrument(entry) {
            Ok(instrument) => {
                self.error = None;
                Some(instrument)
            }
            Err(e) => {
                let name = self.entries.get(entry).map_or("", |e| e.name.as_str());
                self.error = Some(format!("Could not read {name}: {e}"));
                None
            }
        }
    }

    /// The place of the instrument named `name` (as the Library names it).
    #[cfg(test)]
    pub fn find(&self, name: &str) -> Option<usize> {
        (0..self.entries.len()).find(|&i| self.label(i) == name)
    }

    /// How entry `i` is named for screen readers: its name, and its section too where
    /// another instrument, or another section's header and sidebar row, has the name
    /// (Classic synth's Bass and the Bass category).
    pub(crate) fn label(&self, i: usize) -> String {
        let entry = &self.entries[i];
        let shared = (self.entries.iter())
            .filter(|e| e.name == entry.name)
            .count()
            > 1
            || (Category::ALL.iter()).any(|c| *c != entry.section && c.name() == entry.name);
        if shared {
            format!("{} ({})", entry.name, entry.section.name())
        } else {
            entry.name.clone()
        }
    }

    fn is_favourite(&self, i: usize) -> bool {
        self.favourites.contains(&self.entries[i].key)
    }

    fn is_picked(&self, i: usize) -> bool {
        self.picked.as_deref() == Some(self.entries[i].key.as_str())
    }

    /// The entry picked last, if it is still there.
    fn picked(&self) -> Option<usize> {
        (0..self.entries.len()).find(|&i| self.is_picked(i))
    }

    /// Whether entry `i`'s name has what the search field holds, in any case.
    fn found(&self, i: usize) -> bool {
        let wanted = self.search.trim().to_lowercase();
        wanted.is_empty() || self.entries[i].name.to_lowercase().contains(&wanted)
    }

    /// The entries listed, in section order: those found by the search, and only the
    /// favourites or a section where the layout (`wide` or not) says so.
    fn listed(&self, wide: bool) -> Vec<usize> {
        let keep = |i: usize| {
            let entry = &self.entries[i];
            let shown = if wide {
                match self.shown {
                    Shown::All => true,
                    Shown::Favourites => self.is_favourite(i),
                    Shown::Category(c) => entry.section == c,
                }
            } else {
                !self.favourites_only || self.is_favourite(i)
            };
            shown && self.found(i)
        };
        (Category::ALL.iter())
            .flat_map(|&c| (0..self.entries.len()).filter(move |&i| self.entries[i].section == c))
            .filter(|&i| keep(i))
            .collect()
    }

    /// Whether My instruments is listed even with nothing in it, to say how it fills:
    /// nothing narrows the list.
    fn shows_empty_mine(&self, wide: bool) -> bool {
        let unfiltered = if wide {
            matches!(self.shown, Shown::All | Shown::Category(Category::Mine))
        } else {
            !self.favourites_only
        };
        unfiltered && self.search.trim().is_empty()
    }

    /// What the Library says while it lists nothing: the search found nothing, or else
    /// nothing is starred for Favourites to list.
    fn nothing_listed(&self) -> &'static str {
        if self.search.trim().is_empty() {
            "No favourites yet. Click an instrument's star to list it here."
        } else {
            "No instrument has that name."
        }
    }

    /// The sections listed and their entries, in order.
    fn sections(&self, wide: bool) -> Vec<(Category, Vec<usize>)> {
        let listed = self.listed(wide);
        (Category::ALL.iter())
            .map(|&c| {
                let entries: Vec<usize> = (listed.iter().copied())
                    .filter(|&i| self.entries[i].section == c)
                    .collect();
                (c, entries)
            })
            .filter(|(c, entries)| {
                !entries.is_empty() || (*c == Category::Mine && self.shows_empty_mine(wide))
            })
            .collect()
    }

    // -----------------------------------------------------------------------------------
    // The view

    /// Shows the Library in all the space left in `ui`: a list when narrow, a sidebar and
    /// cards when wide.
    pub fn show(&mut self, ui: &mut Ui, situation: &Situation<'_>) -> LibraryOutput {
        let body = ui.available_rect_before_wrap();
        ui.allocate_rect(body, Sense::hover());
        crate::tours::spot(ui, crate::tours::Spot::Library, body);
        let mut out = LibraryOutput::default();
        if body.width() < WIDE {
            self.narrow(ui, body, situation, &mut out);
        } else {
            self.wide(ui, body, situation, &mut out);
        }
        self.drag_ghost(ui);
        out
    }

    /// The narrow layout: search and the favourites filter, the instruments grouped by
    /// section, and a footer with the instrument picked and how to use one.
    fn narrow(&mut self, ui: &mut Ui, body: Rect, s: &Situation<'_>, out: &mut LibraryOutput) {
        let inner = body.shrink(PAD);
        let toggle_width = 32.0;
        let search = Rect::from_min_size(
            inner.min,
            vec2(inner.width() - toggle_width - 4.0, CONTROL_HEIGHT + 4.0),
        );
        self.search_field(ui, search);
        let toggle = Rect::from_min_size(
            pos2(search.right() + 4.0, search.top()),
            vec2(toggle_width, search.height()),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(toggle));
        let filter = IconButton::new(Action::FavouritesOnly).toggle(self.favourites_only);
        if filter.show(&mut child, Ok(())) {
            self.favourites_only = !self.favourites_only;
        }

        let footer = self.narrow_footer(ui, body, s, out);
        let list = Rect::from_min_max(
            pos2(inner.left(), search.bottom() + 8.0),
            pos2(inner.right(), footer.top() - 4.0),
        );
        let sections = self.sections(false);
        if sections.is_empty() {
            empty_hint(ui, list, self.nothing_listed(), None);
            return;
        }
        let mut child = ui.new_child(UiBuilder::new().id_salt("library list").max_rect(list));
        ScrollArea::vertical()
            .id_salt("library list scroll")
            .auto_shrink(false)
            .show(&mut child, |ui| {
                let width = ui.available_width();
                for (section, entries) in &sections {
                    let (row, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                    self.section_header(ui, row, *section, entries.len());
                    if self.folded.contains(section) {
                        continue;
                    }
                    if entries.is_empty() {
                        let (row, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                        empty_mine(ui, row.shrink2(vec2(8.0, 0.0)), 34.0);
                    }
                    for &i in entries {
                        let (row, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                        self.row(ui, row, i, s, out);
                    }
                }
            });
    }

    /// A section's header in the list: a chevron, its icon, its name and how many
    /// instruments it lists. Clicking it folds the section away, or shows it again.
    fn section_header(&mut self, ui: &mut Ui, row: Rect, section: Category, count: usize) {
        let p = theme::palette(ui.visuals());
        let id = Id::unique(("library section", section));
        let response = ui.interact(row, id, Sense::click());
        let folded = self.folded.contains(&section);
        let name = section.name();
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, !folded, name));
        let help = "Folds the category away, or shows it again.";
        if actions::describe(response.clone(), name, help, Ok(())).clicked() {
            if folded {
                self.folded.remove(&section);
            } else {
                self.folded.insert(section);
            }
        }
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(row, CONTROL_RADIUS, p.raised);
        }
        let y = row.center().y;
        let chevron = if folded {
            egui_material_icons::icons::ICON_CHEVRON_RIGHT
        } else {
            ICON_EXPAND_MORE
        };
        icon_at(
            painter,
            pos2(row.left() + 8.0, y),
            chevron,
            INLINE_ICON_SIZE,
            p.muted,
        );
        icon_at(
            painter,
            pos2(row.left() + 28.0, y),
            icon(section),
            INLINE_ICON_SIZE,
            p.muted,
        );
        painter.text(
            pos2(row.left() + 42.0, y),
            Align2::LEFT_CENTER,
            name,
            FontId::new(TEXT_SIZE, theme::heading_font().family),
            p.text,
        );
        painter.text(
            pos2(row.right() - 8.0, y),
            Align2::RIGHT_CENTER,
            count.to_string(),
            theme::number_font(),
            p.muted,
        );
    }

    /// An instrument's row in the list: its name and star; the one picked is
    /// highlighted, and while its preview plays, it says so beside a stop button.
    fn row(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        i: usize,
        s: &Situation<'_>,
        out: &mut LibraryOutput,
    ) {
        let p = theme::palette(ui.visuals());
        let response = self.pickable(ui, row, i, out);
        let picked = self.is_picked(i);
        let playing = picked && s.previewing;
        let y = row.center().y;
        let fill = if picked {
            Some(theme::mix(p.panel, p.accent, theme::PICKED))
        } else if response.hovered() {
            Some(p.raised)
        } else {
            None
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(row, CONTROL_RADIUS, fill);
        }
        if playing {
            playing_bars(ui.painter(), &p, pos2(row.left() + 28.0, y), 12.0);
        }
        let star = pos2(row.right() - 16.0, y);
        let mut right = star.x - 16.0;
        if playing {
            let stop = Rect::from_center_size(pos2(star.x - 26.0, y), vec2(24.0, 24.0));
            out.stop |= stop_button(ui, stop, &p, false, &self.entries[i].key);
            let label = ui.painter().text(
                pos2(stop.left() - 4.0, y),
                Align2::RIGHT_CENTER,
                "Playing",
                FontId::proportional(SMALL_SIZE),
                p.text,
            );
            right = label.left() - 6.0;
        }
        let name = Rect::from_min_max(
            pos2(row.left() + 42.0, row.top()),
            pos2(right, row.bottom()),
        );
        ui.painter().with_clip_rect(name).text(
            pos2(name.left(), y),
            Align2::LEFT_CENTER,
            &self.entries[i].name,
            FontId::proportional(TEXT_SIZE),
            p.text,
        );
        self.star(ui, star, i);
        self.entry_tooltip(response, i);
    }

    /// The narrow footer along the bottom of `body`: the instrument picked, with Use, and
    /// the hint on using one. Returns its rectangle.
    fn narrow_footer(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        s: &Situation<'_>,
        out: &mut LibraryOutput,
    ) -> Rect {
        let p = theme::palette(ui.visuals());
        let width = body.width() - 2.0 * PAD;
        let galley = ui.painter().layout(
            USING_HINT.to_owned(),
            FontId::proportional(SMALL_SIZE),
            p.muted,
            width - INLINE_ICON_SIZE - 8.0,
        );
        let picked = self.picked();
        let extra = if picked.is_some() || self.error.is_some() {
            CONTROL_HEIGHT + 12.0
        } else {
            0.0
        };
        let height = galley.size().y + 2.0 * PAD + extra;
        let footer = Rect::from_min_max(pos2(body.left(), body.bottom() - height), body.max);
        ui.painter()
            .hline(footer.x_range(), footer.top(), Stroke::new(1.0, p.border));
        let left = footer.left() + PAD;
        let mut top = footer.top() + PAD;
        if extra > 0.0 {
            let line = Rect::from_min_size(pos2(left, top), vec2(width, CONTROL_HEIGHT + 4.0));
            self.picked_line(ui, line, picked, s, out);
            top += extra;
        }
        icon_at(
            ui.painter(),
            pos2(left + INLINE_ICON_SIZE / 2.0, top + 7.0),
            ICON_TOUCH_APP,
            INLINE_ICON_SIZE,
            p.muted,
        );
        ui.painter()
            .galley(pos2(left + INLINE_ICON_SIZE + 8.0, top), galley, p.muted);
        footer
    }

    /// The wide layout: the sidebar of categories beside the cards, grouped by section,
    /// with the instrument picked and the hint on using one in a footer.
    fn wide(&mut self, ui: &mut Ui, body: Rect, s: &Situation<'_>, out: &mut LibraryOutput) {
        let p = theme::palette(ui.visuals());
        let sidebar = Rect::from_min_size(body.min, vec2(SIDEBAR, body.height()));
        ui.painter()
            .vline(sidebar.right(), body.y_range(), Stroke::new(1.0, p.border));
        self.side_bar(ui, sidebar);

        let main = Rect::from_min_max(pos2(sidebar.right() + 1.0, body.top()), body.max);
        let footer = Rect::from_min_max(pos2(main.left(), main.bottom() - FOOTER), main.max);
        self.wide_footer(ui, footer, s, out);

        let inner = Rect::from_min_max(
            main.min + vec2(16.0, 16.0),
            pos2(main.right() - 16.0, footer.top()),
        );
        let title = ui.painter().text(
            pos2(inner.left(), inner.top() + 12.0),
            Align2::LEFT_CENTER,
            self.shown_title(),
            theme::heading_font(),
            p.text,
        );
        let listed = self.listed(true).len();
        let favourites = (0..self.entries.len())
            .filter(|&i| self.is_favourite(i))
            .count();
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let counts = format!(
            "{} · {}",
            plural(listed, "instrument", "instruments"),
            plural(favourites, "favourite", "favourites")
        );
        ui.painter().text(
            pos2(title.right() + 12.0, title.center().y + 1.0),
            Align2::LEFT_CENTER,
            counts,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );

        let area = Rect::from_min_max(
            pos2(main.left(), inner.top() + 32.0),
            pos2(main.right(), footer.top()),
        );
        let sections = self.sections(true);
        if sections.is_empty() {
            empty_hint(ui, area, self.nothing_listed(), None);
            return;
        }
        let mut child = ui.new_child(UiBuilder::new().id_salt("library cards").max_rect(area));
        ScrollArea::vertical()
            .id_salt("library cards scroll")
            .auto_shrink(false)
            .show(&mut child, |ui| {
                let width = ui.available_width() - 32.0;
                let left = ui.max_rect().left() + 16.0;
                // Sections flow in bands: side by side while they fit on one row of cards.
                let cols = (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor() as usize).max(1);
                let card_w = (width - (cols - 1) as f32 * CARD_GAP) / cols as f32;
                let col_x = |col: usize| left + col as f32 * (card_w + CARD_GAP);
                let mut top = ui.max_rect().top() + 8.0;
                let (mut col, mut band_rows) = (0, 0);
                for (section, entries) in &sections {
                    let count = entries.len().max(1);
                    let rows = count.div_ceil(cols);
                    if col > 0 && (col + count > cols || rows > 1) {
                        top += band_height(band_rows) + BAND_GAP;
                        col = 0;
                        band_rows = 0;
                    }
                    ui.painter().text(
                        pos2(col_x(col), top + 10.0),
                        Align2::LEFT_CENTER,
                        section.name(),
                        FontId::new(TEXT_SIZE, theme::heading_font().family),
                        p.muted,
                    );
                    if entries.is_empty() {
                        // The rest of the row: no card to fit in.
                        let rect = Rect::from_min_max(
                            pos2(col_x(col), top + SECTION_HEAD),
                            pos2(col_x(cols - 1) + card_w, top + SECTION_HEAD + ROW),
                        );
                        empty_mine(ui, rect, 0.0);
                    }
                    for (n, &i) in entries.iter().enumerate() {
                        let card = Rect::from_min_size(
                            pos2(
                                col_x(col + n % cols),
                                top + SECTION_HEAD + (n / cols) as f32 * (CARD_HEIGHT + CARD_GAP),
                            ),
                            vec2(card_w, CARD_HEIGHT),
                        );
                        self.card(ui, card, i, s, out);
                    }
                    col += count.min(cols);
                    band_rows = band_rows.max(rows);
                }
                let bottom = top + band_height(band_rows) + PAD;
                let used = bottom - ui.max_rect().top();
                ui.allocate_space(vec2(width, used.max(0.0)));
            });
    }

    /// What the wide layout shows, as its title.
    fn shown_title(&self) -> &'static str {
        match self.shown {
            Shown::All => "All instruments",
            Shown::Favourites => "Favourites",
            Shown::Category(c) => c.name(),
        }
    }

    /// The sidebar: search, All instruments and Favourites, then each category with how
    /// many instruments it has; clicking one shows it.
    fn side_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let p = theme::palette(ui.visuals());
        let inner = rect.shrink(PAD);
        let search = Rect::from_min_size(inner.min, vec2(inner.width(), CONTROL_HEIGHT + 4.0));
        self.search_field(ui, search);
        let mut y = search.bottom() + 12.0;
        let all = self.entries.len();
        let favourites = (0..all).filter(|&i| self.is_favourite(i)).count();
        let rows = [
            (
                Shown::All,
                "All instruments",
                ICON_APPS,
                all,
                "Lists every instrument.",
            ),
            (
                Shown::Favourites,
                "Favourites",
                ICON_STAR,
                favourites,
                "Lists the instruments you starred.",
            ),
        ];
        for (shown, name, glyph, count, help) in rows {
            let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), SIDE_ROW));
            self.side_row(ui, row, shown, name, glyph, count, help);
            y += SIDE_ROW + 2.0;
        }
        y += 6.0;
        ui.painter()
            .hline(inner.x_range(), y, Stroke::new(1.0, p.border));
        y += 8.0;
        ui.painter().text(
            pos2(inner.left() + 8.0, y + 10.0),
            Align2::LEFT_CENTER,
            "Categories",
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        y += 24.0;
        for c in Category::ALL {
            let count = (self.entries.iter()).filter(|e| e.section == c).count();
            let row = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), SIDE_ROW));
            let help = "Lists the instruments in this category.";
            self.side_row(ui, row, Shown::Category(c), c.name(), icon(c), count, help);
            y += SIDE_ROW + 2.0;
        }
    }

    /// A sidebar row: icon, name and count; the one shown is in the accent.
    #[allow(clippy::too_many_arguments)]
    fn side_row(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        shown: Shown,
        name: &str,
        glyph: MaterialIcon,
        count: usize,
        help: &str,
    ) {
        let p = theme::palette(ui.visuals());
        let response = ui.interact(row, Id::unique(("library shows", name)), Sense::click());
        let on = self.shown == shown;
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
        if actions::describe(response.clone(), name, help, Ok(())).clicked() {
            self.shown = shown;
        }
        let painter = ui.painter();
        if on {
            painter.rect_filled(
                row,
                CONTROL_RADIUS,
                theme::mix(p.panel, p.accent, theme::PICKED),
            );
        } else if response.hovered() {
            painter.rect_filled(row, CONTROL_RADIUS, p.raised);
        }
        let y = row.center().y;
        let colour = if on { p.accent } else { p.muted };
        icon_at(
            painter,
            pos2(row.left() + 18.0, y),
            glyph,
            INLINE_ICON_SIZE + 2.0,
            colour,
        );
        painter.text(
            pos2(row.left() + 36.0, y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(TEXT_SIZE),
            p.text,
        );
        painter.text(
            pos2(row.right() - 10.0, y),
            Align2::RIGHT_CENTER,
            count.to_string(),
            theme::number_font(),
            p.muted,
        );
    }

    /// An instrument's card: its section's icon, its star, its name and a line about it.
    /// The one picked has the accent's outline; while its preview plays, a playing
    /// indicator and a stop button.
    fn card(
        &mut self,
        ui: &mut Ui,
        card: Rect,
        i: usize,
        s: &Situation<'_>,
        out: &mut LibraryOutput,
    ) {
        let p = theme::palette(ui.visuals());
        let response = self.pickable(ui, card, i, out);
        let picked = self.is_picked(i);
        let playing = picked && s.previewing;
        let (fill, stroke) = if picked {
            (
                theme::mix(p.panel, p.accent, 0.1),
                Stroke::new(1.5, p.accent),
            )
        } else if response.hovered() {
            (p.raised, Stroke::new(1.0, p.border))
        } else {
            (p.panel, Stroke::new(1.0, p.border))
        };
        let painter = ui.painter();
        painter.rect(card, PANEL_RADIUS, fill, stroke, StrokeKind::Inside);
        let tile = Rect::from_min_size(card.min + vec2(12.0, 12.0), vec2(36.0, 36.0));
        if playing {
            painter.rect_filled(tile, CONTROL_RADIUS, theme::mix(p.panel, p.accent, 0.24));
            playing_bars(painter, &p, tile.center(), 16.0);
        } else {
            painter.rect_filled(tile, CONTROL_RADIUS, p.raised);
            let glyph = icon(self.entries[i].section);
            icon_at(painter, tile.center(), glyph, TOOLBAR_ICON_SIZE, p.muted);
        }
        let star = pos2(card.right() - 20.0, tile.center().y);
        let entry = &self.entries[i];
        let left = card.left() + 12.0;
        let text = Rect::from_min_max(
            pos2(left, card.top()),
            pos2(card.right() - 8.0, card.bottom()),
        );
        let clipped = painter.with_clip_rect(text);
        clipped.text(
            pos2(left, card.top() + 64.0),
            Align2::LEFT_CENTER,
            &entry.name,
            FontId::proportional(TEXT_SIZE),
            p.text,
        );
        let (detail, colour) = if playing {
            ("Playing a short phrase", p.text)
        } else {
            (entry.detail.as_str(), p.muted)
        };
        clipped.text(
            pos2(left, card.top() + 81.0),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(SMALL_SIZE),
            colour,
        );
        if playing {
            let stop = Rect::from_center_size(pos2(star.x - 30.0, star.y), vec2(28.0, 28.0));
            let key = self.entries[i].key.clone();
            out.stop |= stop_button(ui, stop, &p, true, &key);
        }
        self.star(ui, star, i);
        self.entry_tooltip(response, i);
    }

    /// The wide footer: the instrument picked, with Use, at the left; the hint on using
    /// one at the right.
    fn wide_footer(
        &mut self,
        ui: &mut Ui,
        footer: Rect,
        s: &Situation<'_>,
        out: &mut LibraryOutput,
    ) {
        let p = theme::palette(ui.visuals());
        ui.painter()
            .hline(footer.x_range(), footer.top(), Stroke::new(1.0, p.border));
        let y = footer.center().y;
        let hint = ui.painter().text(
            pos2(footer.right() - 16.0, y),
            Align2::RIGHT_CENTER,
            USING_HINT,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        icon_at(
            ui.painter(),
            pos2(hint.left() - 14.0, y),
            ICON_TOUCH_APP,
            INLINE_ICON_SIZE,
            p.muted,
        );
        let line = Rect::from_min_max(
            pos2(footer.left() + 16.0, y - (CONTROL_HEIGHT + 4.0) / 2.0),
            pos2(hint.left() - 32.0, y + (CONTROL_HEIGHT + 4.0) / 2.0),
        );
        let picked = self.picked();
        if line.width() > 80.0 {
            self.picked_line(ui, line, picked, s, out);
        }
    }

    /// The instrument picked, "Trying" while its preview plays, and Use, which gives the
    /// selected track a copy; or why the last one picked couldn't be read.
    fn picked_line(
        &mut self,
        ui: &mut Ui,
        line: Rect,
        picked: Option<usize>,
        s: &Situation<'_>,
        out: &mut LibraryOutput,
    ) {
        let p = theme::palette(ui.visuals());
        let y = line.center().y;
        if let Some(error) = &self.error {
            ui.painter().with_clip_rect(line).text(
                pos2(line.left(), y),
                Align2::LEFT_CENTER,
                error,
                FontId::proportional(SMALL_SIZE),
                ui.visuals().error_fg_color,
            );
            return;
        }
        let Some(i) = picked else {
            return;
        };
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(line)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let text = format!("{} on {}", Action::UseInstrument.label(), s.track);
        let button =
            child.add(Button::new(text.as_str()).min_size(vec2(0.0, CONTROL_HEIGHT + 4.0)));
        if actions::tooltip(button, Action::UseInstrument, Ok(())).clicked() {
            out.use_entry = Some(i);
        }
        let room = Rect::from_min_max(line.min, pos2(child.min_rect().left() - 8.0, line.bottom()));
        let painter = ui.painter().with_clip_rect(room);
        let mut x = line.left();
        if s.previewing {
            playing_bars(&painter, &p, pos2(x + 8.0, y), 14.0);
            x += 24.0;
        }
        let caption = if s.previewing { "Trying" } else { "Picked" };
        let caption = painter.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            caption,
            FontId::proportional(TEXT_SIZE),
            p.muted,
        );
        painter.text(
            pos2(caption.right() + 6.0, y),
            Align2::LEFT_CENTER,
            &self.entries[i].name,
            FontId::proportional(TEXT_SIZE),
            p.text,
        );
    }

    /// The search field, with its icon, in `rect`; it takes the keyboard if Pick from
    /// Library asked.
    fn search_field(&mut self, ui: &mut Ui, rect: Rect) {
        let p = theme::palette(ui.visuals());
        let field = TextEdit::singleline(&mut self.search)
            .id(Id::unique("library search"))
            .hint_text("Search instruments")
            .margin(Margin {
                left: 30,
                right: 6,
                top: 4,
                bottom: 4,
            })
            .min_size(rect.size());
        let response = ui.put(rect, field);
        response.widget_info(|| WidgetInfo::labeled(Role::SearchInput, true, "Search instruments"));
        if std::mem::take(&mut self.focus_search) {
            response.request_focus();
        }
        let help = "Lists the instruments whose name holds what you type.";
        actions::describe(response, "Search", help, Ok(()));
        icon_at(
            ui.painter(),
            pos2(rect.left() + 16.0, rect.center().y),
            ICON_SEARCH,
            INLINE_ICON_SIZE + 2.0,
            p.muted,
        );
    }

    /// Makes `rect` entry `i`'s: a click tries it, a double-click uses it, and a drag
    /// carries it to a track. Returns its response, for [`Self::entry_tooltip`].
    fn pickable(&mut self, ui: &mut Ui, rect: Rect, i: usize, out: &mut LibraryOutput) -> Response {
        let key = &self.entries[i].key;
        let id = Id::unique(("library entry", key));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let label = self.label(i);
        let picked = self.is_picked(i);
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, &label));
        if response.double_clicked() {
            out.use_entry = Some(i);
        } else if response.clicked() {
            self.picked = Some(self.entries[i].key.clone());
            out.try_entry = Some(i);
        }
        if response.drag_started() {
            DragAndDrop::set_payload(ui.ctx(), Dragged(i));
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        response
    }

    /// Entry `i`'s tooltip. It comes after the controls drawn over the entry, its star and
    /// Stop: egui shows the first tooltip given, and the entry, beneath them, is hovered too.
    fn entry_tooltip(&self, response: Response, i: usize) {
        let help = "Click to hear it; double-click it, or drag it onto a track, to use it. The \
                    track gets its own copy.";
        actions::describe(response, &self.label(i), help, Ok(()));
    }

    /// Entry `i`'s favourite star, centred at `centre`: a click stars it, or takes the
    /// star away.
    fn star(&mut self, ui: &mut Ui, centre: Pos2, i: usize) {
        let p = theme::palette(ui.visuals());
        let rect = Rect::from_center_size(centre, vec2(24.0, 24.0));
        let key = self.entries[i].key.clone();
        let response = ui.interact(rect, Id::unique(("library star", &key)), Sense::click());
        let on = self.favourites.contains(&key);
        let label = format!("Favourite {}", self.label(i));
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &label));
        let help = "Stars the instrument, so Favourites lists it; click again to take the \
                    star away.";
        if actions::describe(response.clone(), "Favourite", help, Ok(())).clicked() {
            if on {
                self.favourites.remove(&key);
            } else {
                self.favourites.insert(key);
            }
        }
        let on = self.favourites.contains(&self.entries[i].key);
        let colour = if on {
            p.accent
        } else if response.hovered() {
            p.muted
        } else {
            theme::mix(p.panel, p.muted, 0.35)
        };
        icon_at(
            ui.painter(),
            centre,
            ICON_STAR,
            INLINE_ICON_SIZE + 2.0,
            colour,
        );
    }

    /// While an instrument is dragged from the Library, its name by the pointer.
    fn drag_ghost(&self, ui: &Ui) {
        let Some(dragged) = DragAndDrop::payload::<Dragged>(ui.ctx()) else {
            return;
        };
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let Some(entry) = self.entries.get(dragged.0) else {
            return;
        };
        let p = theme::palette(ui.visuals());
        let painter = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Tooltip, Id::unique("library drag")));
        let font = FontId::proportional(TEXT_SIZE);
        let galley = painter.layout_no_wrap(entry.name.clone(), font, p.text);
        let chip = Rect::from_min_size(
            pointer + vec2(14.0, 10.0),
            galley.size() + vec2(INLINE_ICON_SIZE + 22.0, 10.0),
        );
        painter.rect(
            chip,
            CONTROL_RADIUS,
            p.raised,
            Stroke::new(1.0, p.accent),
            StrokeKind::Inside,
        );
        let y = chip.center().y;
        let glyph = icon(entry.section);
        icon_at(
            &painter,
            pos2(chip.left() + 16.0, y),
            glyph,
            INLINE_ICON_SIZE,
            p.muted,
        );
        painter.galley(
            pos2(
                chip.left() + INLINE_ICON_SIZE + 14.0,
                y - galley.size().y / 2.0,
            ),
            galley,
            p.text,
        );
    }
}

/// Makes `rect` a place a track takes an instrument dragged from the Library: outlined
/// in the accent while one is held over it, and once dropped there, kept for
/// [`take_drop`].
pub fn drop_target(ui: &Ui, rect: Rect, track: usize) {
    if !DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx()) || !ui.rect_contains_pointer(rect) {
        return;
    }
    let accent = theme::palette(ui.visuals()).accent;
    ui.ctx()
        .layer_painter(LayerId::new(Order::Foreground, Id::unique("library drop")))
        .rect_stroke(
            rect,
            CONTROL_RADIUS,
            Stroke::new(2.0, accent),
            StrokeKind::Inside,
        );
    if ui.input(|i| i.pointer.any_released())
        && let Some(dragged) = DragAndDrop::take_payload::<Dragged>(ui.ctx())
    {
        let dropped = Dropped {
            entry: dragged.0,
            track,
        };
        ui.ctx().data_mut(|d| d.insert_temp(drop_id(), dropped));
    }
}

/// The instrument dropped on a track this frame, if any; clears it.
pub fn take_drop(ctx: &egui::Context) -> Option<Dropped> {
    ctx.data_mut(|d| d.remove_temp(drop_id()))
}

fn drop_id() -> Id {
    Id::unique("library dropped")
}

// ---------------------------------------------------------------------------------------
// Parts

/// How to use an instrument (MVP design §2.11).
const USING_HINT: &str =
    "Double-click an instrument, or drag it onto a track, to use it. The track gets its own copy.";
/// Below this width the Library is a list.
const WIDE: f32 = 560.0;
/// Padding inside the pane, px.
const PAD: f32 = 12.0;
/// Height of a section's header and of an instrument's row in the list, px.
const ROW: f32 = 28.0;
/// The sidebar's width and a sidebar row's height, px.
const SIDEBAR: f32 = 224.0;
const SIDE_ROW: f32 = 32.0;
/// A card's height and its narrowest width, and the gap between cards, px.
const CARD_HEIGHT: f32 = 96.0;
const CARD_MIN: f32 = 164.0;
const CARD_GAP: f32 = 12.0;
/// A section heading's height, and the gap between bands of sections, px.
const SECTION_HEAD: f32 = 28.0;
const BAND_GAP: f32 = 20.0;
/// The wide footer's height, px.
const FOOTER: f32 = 48.0;

/// The height of a band of sections whose tallest has `rows` rows of cards.
fn band_height(rows: usize) -> f32 {
    SECTION_HEAD + rows.max(1) as f32 * (CARD_HEIGHT + CARD_GAP) - CARD_GAP
}

/// A category's icon (as in the mockups).
fn icon(category: Category) -> MaterialIcon {
    match category {
        Category::Keys => ICON_PIANO,
        Category::Strings => ICON_LINE_WEIGHT,
        Category::Woodwinds => ICON_AIR,
        Category::Brass => ICON_CAMPAIGN,
        Category::Guitars => ICON_MUSIC_NOTE,
        Category::Bass => ICON_SPEAKER,
        Category::Drums => ICON_ALBUM,
        Category::Synth => ICON_SSID_CHART,
        Category::Mine => ICON_PERSON,
    }
}

/// `glyph` at `size`, centred at `centre`.
fn icon_at(painter: &Painter, centre: Pos2, glyph: MaterialIcon, size: f32, colour: Color32) {
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        glyph.codepoint,
        FontId::new(size, glyph.font_family()),
        colour,
    );
}

/// The playing indicator: four bars of an equaliser, `height` tall, centred at `centre`.
fn playing_bars(painter: &Painter, p: &Palette, centre: Pos2, height: f32) {
    let (bar, gap) = (3.0, 2.0);
    let left = centre.x - (4.0 * bar + 3.0 * gap) / 2.0;
    let bottom = centre.y + height / 2.0;
    for (i, h) in [0.55, 1.0, 0.75, 0.4].into_iter().enumerate() {
        let x = left + i as f32 * (bar + gap);
        let r = Rect::from_min_max(pos2(x, bottom - height * h), pos2(x + bar, bottom));
        painter.rect_filled(r, 1.5, p.accent);
    }
}

/// The stop button of the instrument whose preview plays (`key`), in `rect`: filled with
/// the accent on a card (`filled`), the accent's icon in a row. True when clicked.
fn stop_button(ui: &mut Ui, rect: Rect, p: &Palette, filled: bool, key: &str) -> bool {
    let response = ui.interact(rect, Id::unique(("library stop", key)), Sense::click());
    let label = Action::StopPreview.label();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let colour = if filled {
        ui.painter().rect_filled(rect, CONTROL_RADIUS, p.accent);
        theme::text_on(p.accent)
    } else {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, CONTROL_RADIUS, theme::mix(p.panel, p.accent, 0.28));
        }
        p.accent
    };
    icon_at(
        ui.painter(),
        rect.center(),
        ICON_STOP,
        INLINE_ICON_SIZE + 2.0,
        colour,
    );
    actions::tooltip(response, Action::StopPreview, Ok(())).clicked()
}

/// What an empty My instruments says, in `rect` from `indent` in, onto a second line
/// where the rect is narrow.
fn empty_mine(ui: &Ui, rect: Rect, indent: f32) {
    let p = theme::palette(ui.visuals());
    let galley = ui.painter().layout(
        format!(
            "Instruments you save with Sound's {} come here.",
            Action::SaveInstrument.label()
        ),
        FontId::proportional(SMALL_SIZE),
        p.muted,
        (rect.width() - indent).max(0.0),
    );
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .with_clip_rect(rect)
        .galley(pos2(rect.left() + indent, top), galley, p.muted);
}

/// "Saved 12 Nov": the day `time` falls on, in UTC.
fn saved_on(time: SystemTime) -> String {
    format!("Saved {}", day(time))
}

/// "12 Nov": the day `time` falls on, in UTC.
pub fn day(time: SystemTime) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (_, month, day) = civil_date(seconds / 86_400);
    format!("{day} {}", MONTHS[month as usize - 1])
}

/// The year, month (1–12) and day (1–31) of day `days` since 1970-01-01, in the proleptic
/// Gregorian calendar (Howard Hinnant's `civil_from_days`).
fn civil_date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    #[test]
    fn the_embedded_instruments_stay_within_25_mb() {
        let size: usize = EMBEDDED.iter().map(|e| e.json.len()).sum();
        assert!(
            size <= EMBEDDED_BUDGET,
            "the embedded instruments take {size} bytes, past {EMBEDDED_BUDGET}"
        );
    }

    #[test]
    fn each_embedded_instrument_loads_with_its_listed_name_and_category() {
        for embedded in EMBEDDED {
            let instrument = embedded.load().unwrap();
            assert_eq!(instrument.name, embedded.name);
            assert_eq!(instrument.category, embedded.category);
            // Files from recordings name their own category, which must agree.
            let in_file = synth_core::file::instrument_from_json(embedded.json).unwrap();
            if embedded.category != Category::Synth {
                assert_eq!(in_file.category, embedded.category, "{}", embedded.name);
            }
        }
        let names: Vec<String> = classic_synth().map(|i| i.name).collect();
        assert_eq!(names.len(), 9, "the nine POC presets are Classic synth");
    }

    #[test]
    fn a_recorded_instrument_is_one_line_and_lists_under_its_category() {
        let mut kit = Instrument::init();
        kit.name = "Test kit".to_owned();
        kit.category = Category::Drums;
        let json: &'static str = synth_core::file::instrument_to_json(&kit).leak();
        let line = recorded("Test kit", Category::Drums, "Recorded · test", json);
        assert_eq!(line.load().unwrap(), kit);
        assert_eq!(line.phrase, Phrase::Groove, "a kit plays a groove");
    }

    #[test]
    fn the_recorded_kit_plays_the_grooves_keys_and_its_hi_hats_choke_each_other() {
        use synth_core::engine::Command;
        use synth_core::instrument::InstrumentBaker;
        use synth_core::offline::Offline;

        let drums = EMBEDDED.iter().find(|e| e.name == "Drums").unwrap();
        assert_eq!(drums.detail, "Recorded · VCSL");
        let kit = drums.load().unwrap();
        let baked = InstrumentBaker::new().bake(&kit);
        for note in drums.phrase.notes(&kit) {
            assert!(baked.choose(note.key, note.vel).is_some(), "{}", note.key);
        }
        // Closed (42), pedal (44) and open (46) hi-hat share a group; the crash (49) is in
        // one of its own, and the ride (51) and its bell (53) in another, so a new hit
        // takes over the cymbal's ringing (T24.7); the drums are in none.
        for zone in kit.zones() {
            let group = match zone.root {
                42 | 44 | 46 => Some(1),
                49 => Some(2),
                51 | 53 => Some(3),
                _ => None,
            };
            assert_eq!(zone.choke, group, "key {}", zone.root);
        }

        // The open hi-hat rings on; a closed one stops it, where a snare doesn't.
        let sr = 48_000.0;
        let sounding = |then: u8| {
            let mut offline = Offline::new(sr);
            let inst = std::sync::Arc::new(InstrumentBaker::new().bake(&kit));
            offline.send(Command::SetInstrument { slot: 0, inst });
            for key in [46, then] {
                offline.send(Command::NoteOn {
                    slot: 0,
                    key,
                    vel: 0.8,
                });
                offline.render((0.25 * sr) as usize);
            }
            offline.active_voices()
        };
        assert_eq!(sounding(38), 2);
        assert_eq!(sounding(42), 1);
    }

    /// Every embedded instrument starts the Sound view on a zone its audition strip plays at
    /// the key strip's velocity, so the strip starts as loud as the Piano roll's keys.
    #[test]
    fn every_instruments_audition_starts_as_loud_as_the_key_strip() {
        for e in EMBEDDED {
            let inst = e.load().unwrap();
            let z = crate::sound::starting_zone(&inst);
            let velocity = crate::sound::audition_velocity(&inst, z);
            assert_eq!(velocity, crate::app::AUDITION_VELOCITY, "{}", e.name);
        }
    }

    /// Every recorded zone that rings or plays once (a pluck or a strike: no sustain loop),
    /// played alone at its audition velocity, comes within 20 dB of its peak within 25 ms of
    /// its key (#174). The Iowa guitar's took up to 186 ms while its notes kept their runs'
    /// lead-in. Cut at their onsets, all but one speak within 14 ms; the soft E-flat5's
    /// fingertip touches the string 16 ms before its pluck, at 17 dB under its peak, and the
    /// fit's 10 ms frames average that touch to 28 dB under, so it speaks in 23 ms.
    #[test]
    fn every_plucked_or_struck_zone_speaks_within_25_ms() {
        use synth_core::engine::Command;
        use synth_core::envelope::Sustain;
        use synth_core::instrument::InstrumentBaker;
        use synth_core::offline::Offline;

        for e in EMBEDDED.iter().filter(|e| e.category != Category::Synth) {
            let inst = e.load().unwrap();
            let baked = Arc::new(InstrumentBaker::new().bake(&inst));
            for (z, zone) in inst.zones().iter().enumerate() {
                if matches!(zone.sound.amp.sustain(), Some(Sustain::Loop(..))) {
                    continue;
                }
                let mut offline = Offline::new(48_000.0);
                offline.send(Command::SetInstrument {
                    slot: 0,
                    inst: baked.clone(),
                });
                let vel = crate::sound::audition_velocity(&inst, z);
                offline.send(Command::NoteOn {
                    slot: 0,
                    key: zone.root,
                    vel,
                });
                // Half a second of 1 ms blocks, each its loudest sample of either channel.
                let rendered = offline.render(24_000);
                let blocks: Vec<f32> = (rendered.as_chunks::<96>().0.iter())
                    .map(|b| b.iter().fold(0.0_f32, |m, s| m.max(s.abs())))
                    .collect();
                let peak = blocks.iter().fold(0.0_f32, |m, b| m.max(*b));
                let onset = blocks.iter().position(|&b| b >= 0.1 * peak).unwrap();
                assert!(
                    onset <= 25,
                    "{} zone {z}, key {}: {onset} ms",
                    e.name,
                    zone.root
                );
            }
        }
    }

    /// Every embedded instrument's file peaks near the presets' level at velocity 0.9 on a
    /// mid key (G4; a bass's F2, its middle zone's root, the kit's snare, D2), and louder at
    /// each velocity step: 0.3, 0.6 and 0.9, peaks taken over 2 s, as the build sets them
    /// (a bowed or blown note swells for over a second). A drum plays its `level_db` over
    /// its file (#249). One with velocity curve 0 (the pipe organ) plays at one level
    /// instead.
    #[test]
    fn every_instrument_peaks_near_the_presets_and_grows_louder_with_velocity() {
        use synth_core::engine::Command;
        use synth_core::instrument::InstrumentBaker;
        use synth_core::offline::Offline;

        let sr = 48_000.0;
        for embedded in EMBEDDED {
            let instrument = embedded.load().unwrap();
            // G4 is above a bass, so it plays F2, the electric bass's middle zone's root.
            let key = match embedded.category {
                Category::Drums => 38,
                Category::Bass => 41,
                _ => 67,
            };
            let baked = std::sync::Arc::new(InstrumentBaker::new().bake(&instrument));
            let peaks: Vec<f32> = [0.3, 0.6, 0.9]
                .into_iter()
                .map(|vel| {
                    // The instrument's own peak, which the master's limiter would hold at
                    // −1 dBFS: a hi-hat at 0.9 reaches it.
                    let mut offline = Offline::new(sr);
                    offline.leave_out_master();
                    let inst = baked.clone();
                    offline.send(Command::SetInstrument { slot: 0, inst });
                    offline.send(Command::NoteOn { slot: 0, key, vel });
                    let out = offline.render((2.0 * sr) as usize);
                    let peak = out.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
                    20.0 * peak.max(1e-9).log10()
                })
                .collect();
            let name = embedded.name;
            // The presets peak at −12 to −7 dBFS at 0.9, and 6 then 3.5 dB louder per step.
            let filed = peaks[2] - embedded.level_db;
            assert!((-16.0..=-6.0).contains(&filed), "{name}: {peaks:?} dBFS");
            if instrument.voice.velocity_curve == 0.0 {
                assert!(
                    peaks.iter().all(|p| (p - peaks[2]).abs() < 0.01),
                    "{name}: {peaks:?} dBFS"
                );
                continue;
            }
            assert!(
                peaks[1] - peaks[0] >= 3.0 && peaks[2] - peaks[1] >= 3.0,
                "{name}: {peaks:?} dBFS"
            );
            assert!(
                (6.0..=35.0).contains(&(peaks[2] - peaks[0])),
                "{name}: {peaks:?} dBFS"
            );
        }
    }

    #[test]
    fn previews_play_a_groove_for_drums_and_a_melody_in_the_instruments_range() {
        let mut kit = Instrument::init();
        kit.category = Category::Drums;
        let groove = Phrase::of(kit.category).notes(&kit);
        let keys: BTreeSet<u8> = groove.iter().map(|n| n.key).collect();
        assert_eq!(keys, BTreeSet::from([36, 38, 42]), "kick, snare and hi-hat");
        assert!(groove.windows(2).all(|w| w[0].start <= w[1].start));

        // Every key: from C4. A bass: from C2, two octaves lower, even one that plays only
        // A#0–F4 (its middle's C is C3). An instrument that plays G3–E5: from the C nearest
        // its middle, C4, whose octave it plays too. One that plays G3–A7: from C6, the C
        // nearest its middle.
        let init = Instrument::init();
        let keys = |phrase: Phrase, inst: &Instrument| -> Vec<u8> {
            phrase.notes(inst).iter().map(|n| n.key).collect()
        };
        assert_eq!(keys(Phrase::Melody, &init), [60, 64, 67, 72, 67, 64, 60]);
        assert_eq!(keys(Phrase::Bass, &init)[0], 36);
        assert_eq!(Phrase::of(Category::Bass), Phrase::Bass);
        let mut ranged = Instrument::init();
        ranged.zone_mut(0).unwrap().keys = (55, 76);
        assert_eq!(keys(Phrase::Melody, &ranged), [60, 64, 67, 72, 67, 64, 60]);
        ranged.zone_mut(0).unwrap().keys = (55, 105);
        assert_eq!(keys(Phrase::Melody, &ranged)[0], 84);
        ranged.zone_mut(0).unwrap().keys = (22, 65);
        assert_eq!(keys(Phrase::Bass, &ranged), [36, 40, 43, 48, 43, 40, 36]);
        let total = Phrase::Melody.notes(&init).last().map(|n| n.start + n.len);
        assert!(
            total.is_some_and(|t| (1.5..=3.0).contains(&t)),
            "a short phrase"
        );
    }

    #[test]
    fn a_saved_day_reads_as_its_date() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(19_000), (2022, 1, 8));
        let day = UNIX_EPOCH + std::time::Duration::from_secs(20_404 * 86_400 + 3600);
        assert_eq!(saved_on(day), "Saved 12 Nov");
    }

    /// The Library alone, `width` wide, its output each frame kept.
    fn harness(width: f32) -> Harness<'static, (Library, Vec<LibraryOutput>)> {
        let mut h = Harness::builder()
            .with_size(vec2(width, 700.0))
            .build_ui_state(
                theme::themed(|ui, (library, outs): &mut (Library, Vec<LibraryOutput>)| {
                    let situation = Situation {
                        track: "Track 1",
                        previewing: false,
                    };
                    outs.push(library.show(ui, &situation));
                }),
                (Library::new(BTreeSet::new(), None), Vec::new()),
            );
        h.run();
        h
    }

    #[test]
    fn the_search_finds_instruments_by_name_in_either_layout() {
        for width in [300.0, 1000.0] {
            let mut h = harness(width);
            h.get_by_label("Organ");
            h.get_by_label("Search instruments").click();
            h.run();
            h.get_by_label("Search instruments").type_text("hi");
            h.run();
            // "Hi-hat" and "Chip square" hold "hi"; "Organ" doesn't.
            h.get_by_label("Hi-hat");
            h.get_by_label("Chip square");
            assert!(h.query_by_label("Organ").is_none(), "at {width} px");
            h.get_by_label("Search instruments").type_text("xyz");
            h.run();
            h.get_by_label("No instrument has that name.");
        }
    }

    #[test]
    fn favourites_with_nothing_starred_say_how_to_star_in_either_layout() {
        let hint = "No favourites yet. Click an instrument's star to list it here.";
        for width in [300.0, 1000.0] {
            let mut h = harness(width);
            h.get_by_label("Favourites").click();
            h.run();
            h.get_by_label(hint);
            // Back to every instrument: the filter's toggle, or the sidebar's first entry.
            let all = if width < WIDE {
                "Favourites"
            } else {
                "All instruments"
            };
            h.get_by_label(all).click();
            h.run();
            // With Bass, the narrow list's Classic synth rows are under the fold.
            h.get_by_label("Favourite Organ").scroll_to_me();
            h.run();
            h.get_by_label("Favourite Organ").click();
            h.run();
            h.get_by_label("Favourites").click();
            h.run();
            h.get_by_label("Organ");
            assert!(h.query_by_label(hint).is_none(), "at {width} px");
        }
    }

    #[test]
    fn the_sidebars_brass_lists_the_trumpet_which_previews_a_melody() {
        let mut h = harness(1000.0);
        h.get_by_label("Brass").click();
        h.run();
        h.get_by_label("Trumpet");
        assert!(h.query_by_label("Organ").is_none(), "only brass is listed");
        assert_eq!(Phrase::of(Category::Brass), Phrase::Melody);
    }

    #[test]
    fn the_sidebars_bass_lists_the_electric_bass_which_previews_from_c2() {
        let mut h = harness(1000.0);
        h.get_by_label("Bass").click();
        h.run();
        h.get_by_label("Electric bass");
        assert!(
            h.query_by_label("Organ").is_none(),
            "only basses are listed"
        );
        let bass = EMBEDDED.iter().find(|e| e.name == "Electric bass").unwrap();
        assert_eq!(bass.phrase, Phrase::Bass);
        assert_eq!(bass.phrase.notes(&bass.load().unwrap())[0].key, 36);
    }
}
