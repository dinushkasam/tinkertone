//! Guided tours (MVP design §2.12): short lessons on top of the real app. Each step points
//! at one control, dims the rest of the window, and says in a card beside it what to do.
//! Once the app sees the step done, the card says so with a tick and waits for Next; it
//! has Back, Skip and Exit too. A step that needs another tab brings it forward, opening
//! it if it is closed.
//!
//! A step is data: its target (a command of the registry, or a named spot in the window),
//! the tab it needs, its heading and text, and its check, a test of what the app sees now
//! against what it saw when the step began, run only once an edit is finished (no button
//! held, no field being typed in). The controls a step can point at report where they are
//! each frame with [`report`]; every command's control does so as it gets its tooltip.
//!
//! While a step runs, only its controls work ([`Gate`]): its target and the commands that
//! act on it, Play / Stop, Loop, Undo, Redo, and the card. The rest of the window is dimmed
//! and takes no input, and trying it says so on the card.
//!
//! The same engine runs the lessons (`lessons.rs`, beta design §6.2), one tour or lesson
//! at a time: their do steps are a tour's steps, and their explain, question and recap
//! steps add Listen, answer and link buttons to the card, and end through it.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, LazyLock};

use eframe::egui::accesskit::{self, NodeId};
use eframe::egui::{
    Align, Area, Button, Color32, Context, Event, FontId, Frame, FullOutput, Hyperlink, Id, Key,
    Label, Layout, Mesh, ModifierNames, Order, Painter, PointerButton, Pos2, RawInput, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, Vec2b, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_CHECK_CIRCLE, ICON_GRAPHIC_EQ, ICON_KEYBOARD, ICON_PIANO, ICON_SCHOOL, ICON_TUNE,
    ICON_VIEW_TIMELINE,
};
use synth_core::instrument::{Instrument, Zone};
use synth_core::loudness::FullPlay;
use synth_core::song::{Project, Track};
use synth_core::wave::Wave;

use crate::actions::{self, Action};
use crate::dock::{Layout as DockLayout, Tab};
use crate::file_menu::{FileMenu, Pending};
use crate::keyboard::NoteEvent;
use crate::lessons::{self, Example, Kind, Lesson};
use crate::start;
use crate::theme::{self, CONTROL_HEIGHT, INLINE_ICON_SIZE, PANEL_RADIUS, Palette, SMALL_SIZE};
use crate::widgets::arrange::BarRange;
use crate::widgets::canvas::soft;

/// The tours' progress's key in eframe's storage.
pub const STORAGE_KEY: &str = "tours";

/// The spotlight's margin around the control it shows, and its corner radius.
const SPOT_MARGIN: f32 = 4.0;
const SPOT_RADIUS: f32 = 10.0;
/// The card's width, its padding, its gap from the spotlight, and the least room it keeps
/// from the window's edges.
const CARD_WIDTH: f32 = 360.0;
const CARD_PAD: f32 = 16.0;
const CARD_GAP: f32 = 16.0;
const EDGE: f32 = 8.0;
/// Half the width of the caret pointing from the card at the spotlight.
const CARET: f32 = 8.0;

/// A place in the window a step can point at that isn't a command's control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The File menu's button.
    FileMenu,
    /// The Piano roll's key strip, along its left edge.
    RollKeys,
    /// The Piano roll's grid of notes.
    RollGrid,
    /// Arrange's lanes.
    Lanes,
    /// The Library's instruments.
    Library,
    /// Sound's audition strip, along its bottom.
    SoundKeys,
    /// Sound's wave editor.
    Wave,
    /// Sound's Amp envelope.
    AmpEnvelope,
    /// Sound's Tone filter: its switch, Type, Envelope and knobs.
    ToneFilter,
    /// Sound's keyframe tiles, with the tile adding one; their kind, Curve or Harmonics,
    /// over the wave editor, works with them.
    Keyframes,
    /// Sound's harmonic bars, where the keyframe shown is made of harmonics.
    Harmonics,
    /// Sound's Morph envelope, under the keyframes.
    Morph,
    /// Sound's Pitch envelope, in the Envelopes card.
    PitchEnvelope,
    /// Sound's Noise card: its switch, bands, Follows amp and level lanes.
    Noise,
    /// Sound's Partials card: its switch, overtones, level lane and fields.
    Partials,
    /// Sound's Voice: Unison, the knobs under it, Legato, Glide and Attack.
    Voice,
    /// Sound's instrument name and Category; Save as… works with them.
    SoundName,
    /// Each track's fader in the Mixer, the first in sight spotlit.
    Fader,
    /// Each track's Pan knob, with its M and S, in the Mixer, the first in sight spotlit.
    Pan,
    /// Each track's Reverb and Delay sends in the Mixer, the first in sight spotlit.
    Sends,
    /// Each track's EQ in the Mixer, the first in sight spotlit.
    Eq,
    /// Each track's compressor in the Mixer, the first in sight spotlit.
    Compressor,
    /// The Mixer's Reverb return.
    Reverb,
    /// The Mixer's Delay return.
    Delay,
    /// The Mixer's Master strip, its Limiter included.
    Master,
    /// The Master strip's Limiter.
    Limiter,
    /// The Master strip's Loudness readout, with the limiter's largest reduction.
    Loudness,
    /// The transport's Tempo field.
    Tempo,
    /// The transport's Time signature menu.
    TimeSignature,
    /// The transport's Swing button; its menu works with it.
    Swing,
    /// The Drum grid's drums and steps.
    DrumGrid,
    /// The Piano roll's Scale menu.
    ScaleMenu,
    /// The Piano roll's velocity lane.
    Velocity,
    /// Arrange's Scale row, the last of its Time lane, with its markers.
    ScaleLane,
    /// The chord helper's row (the chord's name, the inversions and the strip) and the
    /// Piano roll under it, which it works on.
    ChordHelper,
    /// The chord helper's Sevenths switch.
    Sevenths,
    /// The View menu's button, whose Song explanation works during every step.
    ViewMenu,
    /// The track list, on the window's left.
    TrackList,
    /// The whole of Arrange: its toolbar, its tracks' headers and its lanes.
    Arrange,
    /// The Help menu's button, whose Send feedback… works during every step.
    HelpMenu,
}

impl Spot {
    /// The registry's commands that act on the spot, whose shortcuts work while a step
    /// points at it.
    fn commands(self) -> &'static [Action] {
        use Action as A;
        match self {
            Spot::RollGrid | Spot::ChordHelper | Spot::Velocity => &[
                A::SelectTool,
                A::DrawTool,
                A::EraseTool,
                A::Cut,
                A::Copy,
                A::Paste,
                A::Duplicate,
                A::Delete,
                A::SelectAll,
                A::Quantize,
                A::TransposeUp,
                A::TransposeDown,
                A::OctaveUp,
                A::OctaveDown,
                A::NudgeEarlier,
                A::NudgeLater,
                A::NextInversion,
                A::PreviousInversion,
                A::PlaceChord,
            ],
            // Their buttons, outside the spot: the kind over the wave editor, its zoom, and
            // Save as… beside the name.
            Spot::Keyframes => &[A::ConvertToCurve, A::ConvertToHarmonics],
            Spot::Wave | Spot::Harmonics => &[A::CurveZoomIn, A::CurveZoomOut, A::CurveFit],
            Spot::SoundName => &[A::SaveInstrument],
            Spot::ScaleLane => &[A::AddScaleChange],
            _ => &[],
        }
    }

    /// The axes, x and y, along which the view holding the spot scrolls: Sound's cards up
    /// and down, the Mixer's tab either way (`Views::scroll_bars`); the rest stay put.
    fn scrolls(self) -> Vec2b {
        use Spot as S;
        match self {
            S::Wave
            | S::AmpEnvelope
            | S::ToneFilter
            | S::Keyframes
            | S::Harmonics
            | S::Morph
            | S::PitchEnvelope
            | S::Noise
            | S::Partials
            | S::Voice
            | S::SoundName => Vec2b::new(false, true),
            S::Fader
            | S::Pan
            | S::Sends
            | S::Eq
            | S::Compressor
            | S::Reverb
            | S::Delay
            | S::Master
            | S::Limiter
            | S::Loudness => Vec2b::TRUE,
            _ => Vec2b::FALSE,
        }
    }

    /// Whether the spot is in Sound, the one view scrolling up and down alone, whose
    /// cards open with their header and switch: one taller than Sound is shown from its
    /// top as its step begins.
    fn headed(self) -> bool {
        self.scrolls() == Vec2b::new(false, true)
    }
}

/// What works during every step besides its own controls: the transport's Play / Stop
/// and Loop, Undo and Redo, Send feedback… and the song's explanation, which change
/// nothing in the song.
const ALWAYS: [Action; 6] = [
    Action::PlayStop,
    Action::Loop,
    Action::Undo,
    Action::Redo,
    Action::SendFeedback,
    Action::SongExplanation,
];

/// What a step points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Action(Action),
    Spot(Spot),
}

fn wanted_id() -> Id {
    Id::unique("tour target")
}

/// While a tour or lesson runs, where every target was in sight this frame.
fn collect_id() -> Id {
    Id::unique("tour collect targets")
}

fn reported_id() -> Id {
    Id::unique("tour targets reported")
}

/// Whether the step's spot has been in sight from its start since the step began.
fn started_id() -> Id {
    Id::unique("tour spot started")
}

/// `target` shows at `rect` this frame, `shown` of it in sight: while a tour or lesson
/// runs, the spotlight and the gate find it there, whichever step needs it, so a step
/// beginning knows at once where its controls are. Returns whether the step points at it
/// while it is wholly out of sight (scrolled away), for the caller to scroll it into view.
pub fn report(ctx: &Context, target: Target, rect: Rect, shown: Rect) -> bool {
    let wanted = wanted(ctx, target);
    let collecting = ctx.data(|d| d.get_temp::<bool>(collect_id()).unwrap_or(false));
    if collecting && shown.is_positive() {
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<(Target, Rect)>>(reported_id())
                .push((target, shown));
        });
    }
    wanted && !shown.is_positive() && rect.is_positive()
}

/// [`report`] for a spot of `ui` at `rect`, scrolled into view while a step points at it
/// and it isn't in sight ([`in_sight`]): centred, or its start at the view's start if it
/// is bigger than the view. One of Sound's cards ([`Spot::headed`]) is in sight from its
/// top once in the step, so its header and switch show; after that, scrolled on through,
/// it stays where it is.
pub fn spot(ui: &Ui, spot: Spot, rect: Rect) {
    let (ctx, target) = (ui.ctx(), Target::Spot(spot));
    let (clip, scrolls) = (ui.clip_rect(), spot.scrolls());
    report(ctx, target, rect, sighted(rect, clip, scrolls));
    if !rect.is_positive() || !wanted(ctx, target) {
        return;
    }
    let started = ctx.data(|d| d.get_temp::<bool>(started_id()).unwrap_or(false));
    if in_sight(rect, clip, scrolls, spot.headed() && !started) {
        ctx.data_mut(|d| d.insert_temp(started_id(), true));
    } else {
        let big = (0..2).any(|d| scrolls[d] && rect.size()[d] > clip.size()[d]);
        ui.scroll_to_rect(rect, Some(if big { Align::Min } else { Align::Center }));
    }
}

/// Whether `rect` is in sight in a view showing `clip` that scrolls along `scrolls`: on
/// each axis the view scrolls, whole if it fits the view, so a control cut off at the
/// view's edge is scrolled to; any of it if it doesn't, or `from_start`, its start (its
/// top, or left edge), so its header and switch show. On an axis that can't scroll, any
/// of it.
fn in_sight(rect: Rect, clip: Rect, scrolls: Vec2b, from_start: bool) -> bool {
    rect.intersect(clip).is_positive()
        && (0..2).all(|d| {
            let start = rect.min[d] >= clip.min[d];
            !scrolls[d]
                || if rect.size()[d] > clip.size()[d] {
                    start || !from_start
                } else {
                    start && rect.max[d] <= clip.max[d]
                }
        })
}

/// What of `rect` a spot reports as shown in a view showing `clip` that scrolls along
/// `scrolls`: what is in sight of it, or nothing if it isn't [`in_sight`], so neither the
/// spotlight nor the gate goes to a control cut off at the edge of a view that can
/// scroll it whole into sight.
fn sighted(rect: Rect, clip: Rect, scrolls: Vec2b) -> Rect {
    if in_sight(rect, clip, scrolls, false) {
        rect.intersect(clip)
    } else {
        Rect::NOTHING
    }
}

/// Whether the step under way points at `target`.
fn wanted(ctx: &Context, target: Target) -> bool {
    ctx.data(|d| d.get_temp::<Target>(wanted_id()) == Some(target))
}

/// [`report`] for a spot of `ui` with a place in each of `rects`, as each track strip's
/// fader is: every one works during its steps, the first in sight is spotlit, and the
/// first is scrolled into view only while none is in sight ([`in_sight`]), so one
/// scrolled to stays.
pub fn spots(ui: &Ui, spot: Spot, rects: impl IntoIterator<Item = Rect>) {
    let (target, clip, scrolls) = (Target::Spot(spot), ui.clip_rect(), spot.scrolls());
    let mut first = None;
    let mut any = false;
    for rect in rects {
        first.get_or_insert(rect);
        report(ui.ctx(), target, rect, sighted(rect, clip, scrolls));
        any |= in_sight(rect, clip, scrolls, false);
    }
    if let Some(first) = first.filter(|rect| rect.is_positive() && !any)
        && wanted(ui.ctx(), target)
    {
        ui.scroll_to_rect(first, Some(Align::Center));
    }
}

/// The most notes [`Heard`] keeps.
const HEARD: usize = 64;

/// The notes played lately from the computer keyboard, the key strips and MIDI keyboards,
/// the last [`HEARD`] of them: each with its key, and when it started and ended counted in
/// note events, so which were held together shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// Notes started so far.
    count: u64,
    /// Note events so far, starts and ends.
    events: u64,
    /// Oldest first.
    notes: VecDeque<HeardNote>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HeardNote {
    key: u8,
    /// Its place among the notes started, from 0.
    n: u64,
    /// The note events before its start, and before its end once it has ended.
    on: u64,
    off: Option<u64>,
}

impl Heard {
    /// Notes started so far.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Key `key` went down.
    pub fn on(&mut self, key: u8) {
        if self.notes.len() == HEARD {
            self.notes.pop_front();
        }
        self.notes.push_back(HeardNote {
            key,
            n: self.count,
            on: self.events,
            off: None,
        });
        self.count += 1;
        self.events += 1;
    }

    /// Key `key` came up: its latest note held ends.
    pub fn off(&mut self, key: u8) {
        let held = (self.notes.iter_mut().rev()).find(|n| n.key == key && n.off.is_none());
        if let Some(note) = held {
            note.off = Some(self.events);
        }
        self.events += 1;
    }

    /// The keys `events` played and let go of, in order.
    pub fn hear(&mut self, events: &[NoteEvent]) {
        for event in events {
            match *event {
                NoteEvent::On(key) => self.on(key),
                NoteEvent::Off(key) => self.off(key),
            }
        }
    }

    /// The keys of the notes kept that started as note `since` or later, in the order they
    /// went down, held together or not.
    pub fn keys(&self, since: u64) -> impl Iterator<Item = u8> + '_ {
        (self.notes.iter())
            .filter(move |note| note.n >= since)
            .map(|note| note.key)
    }

    /// The keys held now, in the order they went down.
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        (self.notes.iter())
            .filter(|note| note.off.is_none())
            .map(|note| note.key)
    }

    /// For each note kept that started as note `since` or later, the keys sounding as it
    /// started, its own among them, lowest first: a chord's notes held together show as
    /// one, and notes played one after another each alone.
    pub fn together(&self, since: u64) -> impl Iterator<Item = Vec<u8>> + '_ {
        (self.notes.iter()).filter(move |b| b.n >= since).map(|b| {
            let mut keys: Vec<u8> = (self.notes.iter())
                .filter(|a| a.on <= b.on && a.off.is_none_or(|off| off > b.on))
                .map(|a| a.key)
                .collect();
            keys.sort_unstable();
            keys
        })
    }
}

/// What the tours' checks look at: the song, and counts of what was done.
#[derive(Clone)]
pub struct Seen<'a> {
    pub project: Cow<'a, Project>,
    /// The track Sound and the Piano roll show.
    pub selected: usize,
    /// The notes played lately, and how many so far.
    pub heard: Cow<'a, Heard>,
    /// Times Play started the song.
    pub plays: u64,
    /// The song is playing.
    pub playing: bool,
    /// The bars selected in Arrange.
    pub range: Option<BarRange>,
    /// Exports of the mix finished, as Export audio… writes them; stems' don't count.
    pub exports: u64,
    /// The last exported mix's integrated loudness, LUFS.
    pub export_loudness: Option<f64>,
    /// The last full play's integrated loudness, and the limiter's largest reduction
    /// during it, if it played all of the song as it is now (its revision).
    pub last_play: Option<FullPlay>,
    /// The song has changes not saved yet.
    pub unsaved: bool,
    /// MIDI keyboards playing.
    pub keyboards: usize,
    /// Instruments saved into My instruments so far.
    pub saves: u64,
    /// The one saved last, as the Library reads it back.
    pub saved: Option<Arc<Instrument>>,
    /// The chord helper's strip shows seventh chords (its Sevenths switch).
    pub sevenths: bool,
}

impl Seen<'_> {
    fn owned(&self) -> Seen<'static> {
        Seen {
            project: Cow::Owned(self.project.clone().into_owned()),
            selected: self.selected,
            heard: Cow::Owned(self.heard.clone().into_owned()),
            plays: self.plays,
            playing: self.playing,
            range: self.range,
            exports: self.exports,
            export_loudness: self.export_loudness,
            last_play: self.last_play,
            unsaved: self.unsaved,
            keyboards: self.keyboards,
            saves: self.saves,
            saved: self.saved.clone(),
            sevenths: self.sevenths,
        }
    }

    /// Notes played so far from the computer keyboard, the key strips and MIDI keyboards.
    pub fn played(&self) -> u64 {
        self.heard.count()
    }

    /// Notes in every track.
    fn notes(&self) -> usize {
        self.project.tracks().iter().map(|t| t.notes().len()).sum()
    }

    /// The selected track's instrument.
    pub fn instrument(&self) -> Option<&Instrument> {
        (self.project.tracks().get(self.selected)).map(|track| &*track.instrument)
    }

    /// Wave keyframes made of harmonics in the selected track's instrument.
    fn harmonics(&self) -> usize {
        self.instrument().map_or(0, |inst| {
            (inst.zones().iter())
                .flat_map(|zone| zone.sound.waves())
                .filter(|wave| matches!(wave, Wave::Harmonics(_)))
                .count()
        })
    }
}

/// Whether `part` of a zone of the selected track's instrument changed since `base`.
fn zones_changed<T: PartialEq + ?Sized>(now: &Seen, base: &Seen, part: fn(&Zone) -> &T) -> bool {
    match (now.instrument(), base.instrument()) {
        (Some(now), Some(base)) => !now
            .zones()
            .iter()
            .map(part)
            .eq(base.zones().iter().map(part)),
        _ => false,
    }
}

/// Whether `part` of a track's mix changed since `base`.
fn mix_changed(now: &Seen, base: &Seen, part: fn(&Track) -> f32) -> bool {
    let parts = |seen: &Seen| seen.project.tracks().iter().map(part).collect::<Vec<_>>();
    parts(now) != parts(base)
}

/// One step of a tour.
struct Step {
    target: Target,
    /// The tab the target is in, brought forward as the step begins.
    tab: Option<Tab>,
    /// Other controls that work during the step: the Piano roll's grid, where a step picks
    /// a tool to use there; the View menu, where a step suggests a layout giving its view
    /// more room; and the File menu's commands a step pointing at the menu uses.
    open: &'static [Target],
    heading: &'static str,
    /// What to do: what to press or click, by the controls' names and shortcuts.
    text: String,
    /// How the step ends, under the text.
    hint: &'static str,
    /// Whether the step is done, from what the app sees now and saw as it began.
    done: fn(&Seen, &Seen) -> bool,
}

/// A guided tour.
pub struct Tour {
    pub name: &'static str,
    /// What it covers, in a line.
    pub about: &'static str,
    pub icon: MaterialIcon,
    /// The demo song it runs on, by its place among them, or none for a new, empty song.
    demo: Option<usize>,
    steps: Vec<Step>,
}

impl Tour {
    pub fn steps(&self) -> usize {
        self.steps.len()
    }
}

/// `action`'s first shortcut, as its tooltip shows it.
pub fn keys(action: Action) -> String {
    let keys = action.keys().first().expect("the command has a shortcut");
    keys.format(&ModifierNames::NAMES, cfg!(target_os = "macos"))
}

/// The key egui zooms with as the wheel turns (its default `zoom_modifier`, Command), as
/// [`keys`] writes it: Ctrl, or Cmd on a Mac.
pub fn zoom_key() -> String {
    ModifierNames::NAMES.format(&eframe::egui::Modifiers::COMMAND, cfg!(target_os = "macos"))
}

/// The tours, in the order the start screen and the Help menu list them.
pub static TOURS: LazyLock<[Tour; 5]> = LazyLock::new(|| {
    use Action as A;
    let (draw, play, label) = (keys(A::DrawTool), keys(A::PlayStop), Action::label);
    [
        Tour {
            name: "First notes",
            about: "Play keys, write three notes, play them",
            icon: ICON_PIANO,
            demo: None,
            steps: vec![
                Step {
                    target: Target::Spot(Spot::RollKeys),
                    tab: Some(Tab::PianoRoll),
                    open: &[],
                    heading: "Play a few keys",
                    text: "Press A, S, D and F on your computer keyboard: they play C, D, E \
                           and F. Or click the keys along the Piano roll's left edge."
                        .to_owned(),
                    hint: "Done once you play a note",
                    done: |now, base| now.played() > base.played(),
                },
                Step {
                    target: Target::Action(A::DrawTool),
                    tab: Some(Tab::PianoRoll),
                    open: &[Target::Spot(Spot::RollGrid)],
                    heading: "Pick the draw tool",
                    text: format!(
                        "Press {draw} or click the pencil, then click in the piano roll to \
                         add a note."
                    ),
                    hint: "Done once your note appears",
                    done: |now, base| now.notes() > base.notes(),
                },
                Step {
                    target: Target::Spot(Spot::RollGrid),
                    tab: Some(Tab::PianoRoll),
                    open: &[],
                    heading: "Write two more notes",
                    text: "Click in two more places: higher rows are higher notes, and further \
                           right is later. Drag a note to move it."
                        .to_owned(),
                    hint: "Done once three notes are there",
                    done: |now, _| now.notes() >= 3,
                },
                Step {
                    target: Target::Action(A::PlayStop),
                    tab: None,
                    open: &[],
                    heading: "Play them",
                    text: format!(
                        "Press {play} or click {} at the top of the window to hear your \
                         notes. Press it again to stop.",
                        label(A::PlayStop)
                    ),
                    hint: "Done once the song plays",
                    done: |now, base| now.plays > base.plays,
                },
                Step {
                    target: Target::Action(A::Loop),
                    tab: None,
                    open: &[],
                    heading: "Play them over and over",
                    text: format!(
                        "Press {} or click {} beside Play: the song's first bars play over \
                         and over until you stop it.",
                        keys(A::Loop),
                        label(A::Loop)
                    ),
                    hint: "Done once Loop is on",
                    done: |now, _| now.project.loop_range().is_some(),
                },
            ],
        },
        Tour {
            name: "Shape a sound",
            about: "Change an instrument's tone and envelope",
            icon: ICON_GRAPHIC_EQ,
            demo: None,
            steps: vec![
                Step {
                    target: Target::Spot(Spot::SoundKeys),
                    tab: Some(Tab::Sound),
                    open: &[Target::Spot(Spot::ViewMenu)],
                    heading: "Hear the sound as it is",
                    text: format!(
                        "Sound shows the selected track's instrument; View → Layout → {} \
                         gives it more room. Click the keys along its bottom edge, or press \
                         A, S and D on your computer keyboard.",
                        label(A::Arrange(DockLayout::SoundDesign))
                    ),
                    hint: "Done once you play a note",
                    done: |now, base| now.played() > base.played(),
                },
                Step {
                    target: Target::Action(A::ConvertToHarmonics),
                    tab: Some(Tab::Sound),
                    open: &[],
                    heading: "Turn the wave into harmonics",
                    text: format!(
                        "Click {} above the wave: it becomes a row of bars, one for each \
                         harmonic.",
                        label(A::ConvertToHarmonics)
                    ),
                    hint: "Done once the bars appear",
                    done: |now, base| now.harmonics() > base.harmonics(),
                },
                Step {
                    target: Target::Spot(Spot::Wave),
                    tab: Some(Tab::Sound),
                    open: &[],
                    heading: "Add some overtones",
                    text: "Drag a few of the bars right of the first one up. Each is an \
                           overtone: the more of them, the brighter the sound."
                        .to_owned(),
                    hint: "Done once a bar changes",
                    done: |now, base| zones_changed(now, base, |zone| zone.sound.waves()),
                },
                Step {
                    target: Target::Spot(Spot::SoundKeys),
                    tab: Some(Tab::Sound),
                    open: &[],
                    heading: "Hear the change",
                    text: "Play the keys again to hear what the overtones do.".to_owned(),
                    hint: "Done once you play a note",
                    done: |now, base| now.played() > base.played(),
                },
                Step {
                    target: Target::Spot(Spot::AmpEnvelope),
                    tab: Some(Tab::Sound),
                    open: &[],
                    heading: "Shape the envelope",
                    text: "Amp, under Envelopes, is how loud a note is over time: up to its \
                           peak as the key goes down, then down to silence once it is let go. \
                           Drag the peak's point to the right for a slower start."
                        .to_owned(),
                    hint: "Done once the envelope changes",
                    done: |now, base| zones_changed(now, base, |zone| &zone.sound.amp),
                },
                Step {
                    target: Target::Spot(Spot::ToneFilter),
                    tab: Some(Tab::Sound),
                    open: &[],
                    heading: "Soften it with the tone filter",
                    text: "Switch on Tone filter, under Instrument on the right. It takes the \
                           highs off the sound; play a few keys to hear it."
                        .to_owned(),
                    hint: "Done once the filter is on",
                    done: |now, base| {
                        now.instrument().map(|i| &i.filter) != base.instrument().map(|i| &i.filter)
                    },
                },
            ],
        },
        Tour {
            name: "Build a song",
            about: "Tracks, instruments and a repeated section",
            icon: ICON_VIEW_TIMELINE,
            demo: None,
            steps: vec![
                Step {
                    target: Target::Action(A::AddTrack),
                    tab: None,
                    open: &[],
                    heading: "Add a track",
                    text: format!(
                        "Click {} (the + beside Tracks, on the left). Each track plays its \
                         own instrument.",
                        label(A::AddTrack)
                    ),
                    hint: "Done once the track appears",
                    done: |now, base| now.project.tracks().len() > base.project.tracks().len(),
                },
                Step {
                    target: Target::Spot(Spot::Library),
                    tab: Some(Tab::Library),
                    open: &[],
                    heading: "Give it an instrument",
                    text: format!(
                        "Click an instrument in the Library to hear it, then click {} to give \
                         the new track a copy.",
                        label(A::UseInstrument)
                    ),
                    hint: "Done once the track has it",
                    done: |now, base| now.instrument() != base.instrument(),
                },
                Step {
                    target: Target::Spot(Spot::RollGrid),
                    tab: Some(Tab::PianoRoll),
                    open: &[],
                    heading: "Write a tune",
                    text: format!(
                        "Press {draw} for the draw tool, then click in the Piano roll to add \
                         four notes in the first bar."
                    ),
                    hint: "Done once four notes appear",
                    done: |now, base| now.notes() >= base.notes() + 4,
                },
                Step {
                    target: Target::Spot(Spot::Lanes),
                    tab: Some(Tab::Arrange),
                    open: &[],
                    heading: "Select the first bar",
                    text: "Arrange shows every track's notes. Drag across the lanes over the \
                           first bar to select it."
                        .to_owned(),
                    hint: "Done once bars are selected",
                    done: |now, base| now.range.is_some() && now.range != base.range,
                },
                Step {
                    target: Target::Action(A::Duplicate),
                    tab: Some(Tab::Arrange),
                    open: &[],
                    heading: "Repeat it",
                    text: format!(
                        "Click {} in Arrange's toolbar, or press {}: the bar is copied just \
                         after itself.",
                        label(A::Duplicate),
                        keys(A::Duplicate)
                    ),
                    hint: "Done once the copy appears",
                    done: |now, base| now.notes() > base.notes(),
                },
                Step {
                    target: Target::Action(A::PlayStop),
                    tab: None,
                    open: &[],
                    heading: "Hear your song",
                    text: format!(
                        "Press {play} or click {} to hear both tracks.",
                        label(A::PlayStop)
                    ),
                    hint: "Done once the song plays",
                    done: |now, base| now.plays > base.plays,
                },
                Step {
                    target: Target::Spot(Spot::FileMenu),
                    tab: None,
                    open: &[Target::Action(A::Save), Target::Action(A::SaveAs)],
                    heading: "Save it",
                    text: format!(
                        "Press {} or choose File → {}, and give your song a name. File → \
                         Open recent finds it again.",
                        keys(A::Save),
                        label(A::Save)
                    ),
                    hint: "Done once the song is saved",
                    done: |now, _| !now.unsaved,
                },
            ],
        },
        Tour {
            name: "Mix and export",
            about: "Balance the tracks, then export the song",
            icon: ICON_TUNE,
            demo: Some(0),
            steps: vec![
                Step {
                    target: Target::Action(A::PlayStop),
                    tab: None,
                    open: &[],
                    heading: "Play the song",
                    text: format!(
                        "This is the demo song Canon in D. Press {play} or click {} to hear \
                         it, and leave it playing while you mix.",
                        label(A::PlayStop)
                    ),
                    hint: "Done once the song plays",
                    done: |now, base| now.plays > base.plays,
                },
                Step {
                    target: Target::Spot(Spot::Fader),
                    tab: Some(Tab::Mixer),
                    open: &[Target::Spot(Spot::ViewMenu)],
                    heading: "Turn a track down",
                    text: format!(
                        "The Mixer has a strip for each track; View → Layout → {} gives it \
                         more room. Drag the first strip's fader down a little to make that \
                         track quieter.",
                        label(A::Arrange(DockLayout::Mix))
                    ),
                    hint: "Done once a fader moves",
                    done: |now, base| mix_changed(now, base, |track| track.gain_db),
                },
                Step {
                    target: Target::Spot(Spot::Pan),
                    tab: Some(Tab::Mixer),
                    open: &[],
                    heading: "Move it left or right",
                    text: "Drag the Pan knob up to move the track to the right, or down to move \
                           it to the left."
                        .to_owned(),
                    hint: "Done once a track moves",
                    done: |now, base| mix_changed(now, base, |track| track.pan),
                },
                Step {
                    target: Target::Spot(Spot::Sends),
                    tab: Some(Tab::Mixer),
                    open: &[],
                    heading: "Add some reverb",
                    text: "Drag the Reverb knob up: some of the track goes to the reverb, as \
                           if it played in a hall."
                        .to_owned(),
                    hint: "Done once the reverb send moves",
                    done: |now, base| mix_changed(now, base, |track| track.sends_db[0]),
                },
                Step {
                    target: Target::Spot(Spot::FileMenu),
                    tab: None,
                    open: &[Target::Action(A::ExportAudio)],
                    heading: "Export the song",
                    text: format!(
                        "Press {} or choose File → {}, then pick a name and a file type and \
                         save. The song is written to a file that plays without TinkerTone, \
                         in any app that supports its file type.",
                        keys(A::ExportAudio),
                        label(A::ExportAudio)
                    ),
                    hint: "Done once the file is written",
                    done: |now, base| now.exports > base.exports,
                },
            ],
        },
        Tour {
            name: "Play in from a MIDI keyboard",
            about: "Connect a keyboard and record a take",
            icon: ICON_KEYBOARD,
            demo: None,
            steps: vec![
                Step {
                    target: Target::Spot(Spot::FileMenu),
                    tab: None,
                    open: &[Target::Action(A::Settings)],
                    heading: "Connect your keyboard",
                    text: format!(
                        "Plug a MIDI keyboard into this computer, by USB or through a MIDI \
                         interface. The app finds it within a second and plays from every \
                         keyboard; File → {} ({}) picks one. No keyboard? Skip: the computer \
                         keyboard plays too.",
                        label(A::Settings),
                        keys(A::Settings)
                    ),
                    hint: "Done once a keyboard plays",
                    done: |now, _| now.keyboards > 0,
                },
                Step {
                    target: Target::Spot(Spot::RollKeys),
                    tab: Some(Tab::PianoRoll),
                    open: &[],
                    heading: "Play a few notes",
                    text: "Play your keyboard: each key you hold lights up along the Piano \
                           roll's left edge. On the computer keyboard, A to K play."
                        .to_owned(),
                    hint: "Done once you play a note",
                    done: |now, base| now.played() > base.played(),
                },
                Step {
                    target: Target::Action(A::Record),
                    tab: Some(Tab::PianoRoll),
                    open: &[],
                    heading: "Record a take",
                    text: format!(
                        "Click {} or press {}, and play a short phrase once the bar of clicks \
                         has counted you in. Press {} again, or {play}, to stop.",
                        label(A::Record),
                        keys(A::Record),
                        keys(A::Record)
                    ),
                    hint: "Done once your notes appear",
                    done: |now, base| now.notes() > base.notes(),
                },
                Step {
                    target: Target::Action(A::PlayStop),
                    tab: None,
                    open: &[],
                    heading: "Hear your take",
                    text: format!(
                        "Press {play} or click {} to hear what you played.",
                        label(A::PlayStop)
                    ),
                    hint: "Done once the song plays",
                    done: |now, base| now.plays > base.plays,
                },
            ],
        },
    ]
});

/// What runs on the engine: a tour of [`TOURS`] or one of the lessons, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Course {
    Tour(usize),
    Lesson(usize),
}

/// The step under way: a tour's, or a lesson's.
#[derive(Clone, Copy)]
enum Now<'a> {
    Tour(&'a Step),
    Lesson(&'a lessons::Step),
}

impl Now<'_> {
    fn target(self) -> Option<Target> {
        match self {
            Now::Tour(step) => Some(step.target),
            Now::Lesson(step) => match step.kind {
                Kind::Do { target, .. } => target,
                _ => None,
            },
        }
    }

    fn tab(self) -> Option<Tab> {
        match self {
            Now::Tour(step) => step.tab,
            Now::Lesson(step) => match step.kind {
                Kind::Do { tab, .. } => tab,
                _ => None,
            },
        }
    }

    /// The controls that work during the step: its target and those it opens.
    fn open(self) -> impl Iterator<Item = Target> {
        let also = match self {
            Now::Tour(step) => step.open,
            Now::Lesson(step) => match step.kind {
                Kind::Do { open, .. } => open,
                _ => &[],
            },
        };
        self.target().into_iter().chain(also.iter().copied())
    }

    /// A lesson's do step with no target, a checklist over the whole song: every control
    /// works, and nothing is dimmed.
    fn free(self) -> bool {
        matches!(
            self,
            Now::Lesson(lessons::Step {
                kind: Kind::Do { target: None, .. },
                ..
            })
        )
    }

    /// Whether `action` works during the step: Play / Stop, Loop, Undo and Redo always,
    /// else if a control of the step is its or acts on it.
    fn allows(self, action: Action) -> bool {
        self.free()
            || ALWAYS.contains(&action)
            || self.open().any(|target| match target {
                Target::Action(own) => own == action,
                Target::Spot(spot) => spot.commands().contains(&action),
            })
    }
}

/// What the card says when something outside the step is tried.
pub const REFUSED_LESSON: &str =
    "During a lesson, only this step's controls work. Exit the lesson to explore on your own.";
pub const REFUSED_TOUR: &str =
    "During a tour, only this step's controls work. Exit the tour to explore on your own.";
/// Why a menu's entry is disabled during a step.
pub const NOT_NOW: &str = "Only this step's controls work now. Exit to use it.";
/// What the card says once a step is done, unless the step says more.
pub const DONE: &str = "Done. Press Next to go on.";

/// Keeps input from the window's controls outside the step under way (#255). It sits in
/// egui's input and output, before any widget sees input and after AccessKit's tree is
/// built, so no widget needs to know about steps. On the window's base layer (the panels
/// and the dock, where every view draws):
/// - a press or a turn of the wheel outside the step's controls is dropped, with the rest
///   of that press;
/// - the controls outside them are marked disabled for screen readers, their AccessKit
///   actions dropped, and Tab and Shift+Tab move between the controls that work, so they
///   are never reached;
/// - a control outside them that has the focus as the step begins loses it, so no key,
///   text or clipboard command reaches one; the window's shortcuts, Undo among them, go
///   to the registry.
///
/// Whatever shows over the base layer takes input as usual: the card, and the menus,
/// windows and questions the step's own controls open. The registry's shortcuts are
/// checked as they are run, with [`Tours::allows`]. Anything dropped sets the card's line
/// saying why.
#[derive(Default)]
pub struct Gate {
    /// A step is under way.
    on: bool,
    /// Where the step's controls are, as last drawn.
    open: Vec<Rect>,
    /// Where the pointer is, for the wheel.
    pointer: Option<Pos2>,
    /// The button of a press dropped, whose release is dropped too.
    held: Option<PointerButton>,
    /// Something outside the step was tried since the engine last looked.
    refused: bool,
    /// From AccessKit's last tree: the controls outside the step, and those taking the
    /// focus that work, in Tab's order.
    inert: HashSet<NodeId>,
    live: Vec<NodeId>,
}

impl Gate {
    /// Whether a press at `pos` reaches the window: on the step's controls, or on
    /// whatever shows over the base layer.
    fn takes(&self, ctx: &Context, pos: Pos2) -> bool {
        self.open.iter().any(|rect| rect.contains(pos))
            || ctx
                .layer_id_at(pos)
                .is_some_and(|layer| layer.order != Order::Background)
    }

    /// What reaches egui of `event`: itself, nothing, or for Tab the focus moved to the
    /// next control that works.
    fn lets(&mut self, ctx: &Context, event: &Event) -> Option<Event> {
        let keep = Some(event.clone());
        if let Event::PointerMoved(pos) | Event::PointerButton { pos, .. } = *event {
            self.pointer = Some(pos);
        }
        if !self.on {
            return match *event {
                Event::PointerButton {
                    button,
                    pressed: false,
                    ..
                } if self.held.take_if(|held| *held == button).is_some() => None,
                _ => keep,
            };
        }
        let refuse = |gate: &mut Gate| {
            gate.refused = true;
            None
        };
        match event {
            Event::PointerMoved(pos) => {
                self.pointer = Some(*pos);
                keep
            }
            &Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                self.pointer = Some(pos);
                if !pressed {
                    return self
                        .held
                        .take_if(|held| *held == button)
                        .is_none()
                        .then_some(event.clone());
                }
                if self.takes(ctx, pos) {
                    return keep;
                }
                self.held = Some(button);
                refuse(self)
            }
            Event::MouseWheel { .. } => {
                let pos = self
                    .pointer
                    .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                if pos.is_some_and(|pos| self.takes(ctx, pos)) {
                    keep
                } else {
                    refuse(self)
                }
            }
            // Scrolling one into view changes nothing; acting on it, focusing it or
            // scrolling what holds it would.
            Event::AccessKitActionRequest(request)
                if self.inert.contains(&request.target_node)
                    && request.action != accesskit::Action::ScrollIntoView =>
            {
                refuse(self)
            }
            &Event::Key {
                key: Key::Tab,
                pressed,
                modifiers,
                ..
            } if !self.live.is_empty() && (!modifiers.any() || modifiers.shift_only()) => {
                if !pressed {
                    return None;
                }
                let focused = ctx.memory(|m| m.focused()).map(|id| id.accesskit_id());
                let at = focused.and_then(|node| self.live.iter().position(|&n| n == node));
                let count = self.live.len();
                let next = match (at, modifiers.shift) {
                    (Some(i), false) => (i + 1) % count,
                    (Some(i), true) => (i + count - 1) % count,
                    (None, false) => 0,
                    (None, true) => count - 1,
                };
                Some(Event::AccessKitActionRequest(accesskit::ActionRequest {
                    action: accesskit::Action::Focus,
                    target_tree: accesskit::TreeId::ROOT,
                    target_node: self.live[next],
                    data: None,
                }))
            }
            _ => keep,
        }
    }

    /// Marks the controls outside the step disabled in AccessKit's `tree`, and keeps every
    /// node outside it (any of which a screen reader may ask to scroll what holds it) and
    /// the focusable controls that work, in Tab's order, for the next input. A node is
    /// judged by its own layer: one over the base layer works, and one on it works where
    /// the step's controls are, but not where a menu or window covers it.
    fn mark(&mut self, ctx: &Context, tree: &mut accesskit::TreeUpdate) {
        self.inert.clear();
        self.live.clear();
        if !self.on {
            return;
        }
        let children: HashMap<NodeId, Vec<NodeId>> = (tree.nodes.iter())
            .map(|(id, node)| (*id, node.children().to_vec()))
            .collect();
        let walk = |from: Vec<NodeId>| {
            let mut order = Vec::new();
            let mut stack = from;
            while let Some(id) = stack.pop() {
                order.push(id);
                if let Some(kids) = children.get(&id) {
                    stack.extend(kids.iter().rev());
                }
            }
            order
        };
        let place: HashMap<NodeId, usize> = (walk(tree.tree.iter().map(|t| t.root).collect()))
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        // An area's root node has its layer's id; a popup's hangs from the control that
        // opened it, so the layers' nodes are found from their roots down.
        let over: HashSet<NodeId> = walk(ctx.memory(|m| {
            (m.layer_ids())
                .filter(|layer| layer.order != Order::Background)
                .map(|layer| layer.id.accesskit_id())
                .filter(|id| children.contains_key(id))
                .collect()
        }))
        .into_iter()
        .collect();
        const ACTIONS: [accesskit::Action; 6] = [
            accesskit::Action::Focus,
            accesskit::Action::Click,
            accesskit::Action::SetValue,
            accesskit::Action::Increment,
            accesskit::Action::Decrement,
            accesskit::Action::ReplaceSelectedText,
        ];
        let mut live = Vec::new();
        for (id, node) in &mut tree.nodes {
            // A base-layer node in a step's open rect works, unless a layer over the base
            // covers it there: a menu item that is itself open (Send feedback…) leaves what
            // lies under it as dim as the rest of the menu's shadow.
            let outside = !over.contains(id)
                && node.bounds().is_some_and(|b| {
                    let centre = pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
                    let covered = ctx
                        .layer_id_at(centre)
                        .is_some_and(|layer| layer.order != Order::Background);
                    covered || !self.open.iter().any(|rect| rect.contains(centre))
                });
            if outside {
                self.inert.insert(*id);
                if ACTIONS.iter().any(|&action| node.supports_action(action)) {
                    node.set_disabled();
                }
            } else if node.supports_action(accesskit::Action::Focus) && !node.is_disabled() {
                live.push(*id);
            }
        }
        live.sort_by_key(|id| place.get(id).copied().unwrap_or(usize::MAX));
        self.live = live;
    }
}

impl eframe::egui::Plugin for Gate {
    fn debug_name(&self) -> &'static str {
        "tour gate"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let events = std::mem::take(&mut input.events);
        input.events = (events.iter())
            .filter_map(|event| self.lets(ctx, event))
            .collect();
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        if let Some(tree) = &mut output.platform_output.accesskit_update {
            self.mark(ctx, tree);
        }
    }
}

/// Step `step` of `course`, among `lessons`.
fn step_of(lessons: &[Lesson], course: Course, step: usize) -> Now<'_> {
    match course {
        Course::Tour(tour) => Now::Tour(&TOURS[tour].steps[step]),
        Course::Lesson(lesson) => Now::Lesson(&lessons[lesson].steps[step]),
    }
}

/// The tours' and the lessons' progress, the lessons, and the tour or lesson under way.
pub struct Tours {
    /// The most steps passed in each tour, by its name, kept between sessions.
    progress: BTreeMap<String, usize>,
    /// The same for each lesson.
    lesson_progress: BTreeMap<String, usize>,
    /// The lessons the Learn tab lists, in order.
    pub lessons: Vec<Lesson>,
    running: Option<Running>,
    /// The tour or lesson to begin once its song has replaced the one open, while the File
    /// menu asks about unsaved changes first.
    waiting: Option<Course>,
    /// Runs begun so far, numbering each tour or lesson run, so one started again is a run
    /// of its own.
    runs: u64,
    /// The run and step whose Listen button played last, while its example may still
    /// sound.
    listening: Option<(u64, usize)>,
}

/// A tour or lesson under way.
struct Running {
    course: Course,
    /// Its number among the runs.
    run: u64,
    step: usize,
    /// What the app saw as the step began; none until the step's first frame.
    base: Option<Seen<'static>>,
    /// What a lesson's step says to try: what its check still wants, or why the answer
    /// picked is wrong.
    try_this: Option<Cow<'static, str>>,
    /// The step is done, saying so: its check passed as an edit finished, or its question
    /// was answered right. It waits for Next.
    done: Option<Cow<'static, str>>,
    /// Something outside the step was tried during it.
    refused: bool,
}

impl Running {
    /// Step `step` begins afresh: nothing seen yet, done or tried.
    fn begin(&mut self, step: usize) {
        self.step = step;
        self.base = None;
        self.try_this = None;
        self.done = None;
        self.refused = false;
    }

    /// Runs step `now`'s check against what the app sees, `seen`, and what it saw as the
    /// step began: done, saying so, or not yet, saying what to try. Explanations,
    /// questions and recaps have no check.
    fn check(&mut self, now: Now, seen: &Seen) {
        let Some(base) = &self.base else {
            return;
        };
        let said = match now {
            Now::Tour(step) => (step.done)(seen, base).then_some(None).ok_or(None),
            Now::Lesson(lessons::Step {
                kind: Kind::Do { check, done, .. },
                ..
            }) => check(seen, base).map(|()| *done).map_err(Some),
            Now::Lesson(_) => return,
        };
        match said {
            Ok(line) => {
                self.done = Some(Cow::Borrowed(line.unwrap_or(DONE)));
                self.try_this = None;
                self.refused = false;
            }
            Err(what) => {
                self.done = None;
                self.try_this = what;
            }
        }
    }

    /// The question was answered: rightly, which says so and why, then waits for Next;
    /// or wrongly, which says what to try. Once answered rightly, it stays done.
    fn answered(&mut self, right: bool, why: &'static str) {
        if right {
            self.done = Some(format!("Right. {why}").into());
            self.try_this = None;
        } else {
            self.try_this = Some(why.into());
        }
    }
}

/// What the app is to do for the step under way, from [`Tours::show`].
#[derive(Default)]
pub struct Shown {
    /// The tab a step beginning needs.
    pub tab: Option<Tab>,
    /// The example a Listen button asked for.
    pub listen: Option<Example>,
    /// The step whose example played has been left: the example stops.
    pub hush: bool,
}

/// What the card's buttons asked for.
#[derive(Clone, Copy)]
enum Press {
    Back,
    Skip,
    Exit,
    Listen(Example),
    Answer { right: bool, why: &'static str },
}

impl Tours {
    /// The tours and `lessons`, with the progress in each as it was kept.
    pub fn new(
        progress: BTreeMap<String, usize>,
        lesson_progress: BTreeMap<String, usize>,
        lessons: Vec<Lesson>,
    ) -> Self {
        Self {
            progress,
            lesson_progress,
            lessons,
            running: None,
            waiting: None,
            runs: 0,
            listening: None,
        }
    }

    /// The tours' progress, to keep for the next run.
    pub fn progress(&self) -> &BTreeMap<String, usize> {
        &self.progress
    }

    /// The lessons' progress, to keep for the next run.
    pub fn lesson_progress(&self) -> &BTreeMap<String, usize> {
        &self.lesson_progress
    }

    /// The most steps passed in tour `tour`.
    pub fn done(&self, tour: usize) -> usize {
        let tour = &TOURS[tour];
        let done = self.progress.get(tour.name).copied().unwrap_or(0);
        done.min(tour.steps())
    }

    /// The most steps passed in lesson `lesson`.
    pub fn lesson_done(&self, lesson: usize) -> usize {
        let lesson = &self.lessons[lesson];
        let done = self.lesson_progress.get(lesson.name).copied().unwrap_or(0);
        done.min(lesson.steps())
    }

    /// The lesson under way, if a lesson is.
    pub fn lesson(&self) -> Option<&Lesson> {
        match self.running.as_ref()?.course {
            Course::Lesson(lesson) => Some(&self.lessons[lesson]),
            Course::Tour(_) => None,
        }
    }

    /// The tour or lesson under way, and its step.
    #[cfg(test)]
    pub fn at(&self) -> Option<(Course, usize)> {
        (self.running.as_ref()).map(|running| (running.course, running.step))
    }

    /// What the step under way says it's done with, while it waits for Next.
    #[cfg(test)]
    pub fn step_done(&self) -> Option<&str> {
        self.running.as_ref()?.done.as_deref()
    }

    /// `course`'s icon, name and number of steps.
    fn about(&self, course: Course) -> (MaterialIcon, &str, usize) {
        match course {
            Course::Tour(tour) => (TOURS[tour].icon, TOURS[tour].name, TOURS[tour].steps()),
            Course::Lesson(lesson) => {
                let lesson = &self.lessons[lesson];
                (ICON_SCHOOL, lesson.name, lesson.steps())
            }
        }
    }

    /// Starts `course` on its own song, which replaces `project` through `files` as New
    /// does, asking first about unsaved changes: a tour's new song or demo, or a lesson's
    /// song under the lesson's name. Returns whether `project` was replaced; the course
    /// begins once it is, ending any under way.
    pub fn start(
        &mut self,
        course: Course,
        ctx: &Context,
        files: &mut FileMenu,
        project: &mut Project,
    ) -> bool {
        self.waiting = Some(course);
        let song = match course {
            Course::Tour(tour) => match TOURS[tour].demo {
                Some(i) => start::demo(i),
                None => Pending::New(Box::default(), None),
            },
            Course::Lesson(lesson) => {
                let lesson = &self.lessons[lesson];
                Pending::New(Box::new((lesson.song)()), Some(lesson.name))
            }
        };
        files.ask(ctx, song, project)
    }

    /// The song was replaced: a tour or lesson waiting for its song begins, as a new run,
    /// even of the one under way. Replaced otherwise (New, Open, a recent or demo song, a
    /// recovered copy), the one under way ends, as Exit ends it, keeping its progress: its
    /// steps were about the song that went. Returns the lesson that began, if one did.
    pub fn song_replaced(&mut self) -> Option<&Lesson> {
        let Some(course) = self.waiting.take() else {
            self.running = None;
            return None;
        };
        self.runs += 1;
        self.running = Some(Running {
            course,
            run: self.runs,
            step: 0,
            base: None,
            try_this: None,
            done: None,
            refused: false,
        });
        match course {
            Course::Lesson(lesson) => Some(&self.lessons[lesson]),
            Course::Tour(_) => None,
        }
    }

    /// Whether `action`'s shortcut works now: always, but during a step only for the
    /// step's own commands, Play / Stop, Loop, Undo and Redo.
    pub fn allows(&self, action: Action) -> bool {
        self.running.as_ref().is_none_or(|running| {
            step_of(&self.lessons, running.course, running.step).allows(action)
        })
    }

    /// A tour or lesson is under way: the tours and lessons can't be started meanwhile.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the computer keyboard plays notes now: always, but during a step only one
    /// that plays them, by a key strip or by recording, or that gives free rein.
    pub fn plays_keys(&self) -> bool {
        self.running.as_ref().is_none_or(|running| {
            let now = step_of(&self.lessons, running.course, running.step);
            now.free()
                || now.open().any(|target| {
                    matches!(
                        target,
                        Target::Spot(Spot::RollKeys | Spot::SoundKeys)
                            | Target::Action(Action::Record)
                    )
                })
        })
    }

    /// A tour or lesson step is under way that keeps the window to its own controls.
    pub fn stepping(&self) -> bool {
        (self.running.as_ref())
            .is_some_and(|running| !step_of(&self.lessons, running.course, running.step).free())
    }

    /// Whether the step under way opens `target` (its target, or another it opens).
    pub fn opens(&self, target: Target) -> bool {
        (self.running.as_ref()).is_some_and(|running| {
            step_of(&self.lessons, running.course, running.step)
                .open()
                .any(|open| open == target)
        })
    }

    /// While a sheet over the window (Send feedback…) has the card wait unseen, the step
    /// stays as it is, its gate too; closed, the card comes back as it was. Meanwhile what
    /// the step's controls report is let go, so it doesn't pile up frame on frame.
    pub fn wait(&self, ctx: &Context) {
        ctx.data_mut(|d| d.remove::<Vec<(Target, Rect)>>(reported_id()));
    }

    /// A command outside the step was tried: the card says only the step's controls work.
    pub fn refuse(&mut self) {
        if let Some(running) = &mut self.running {
            running.refused = true;
        }
    }

    /// Runs the tour or lesson under way, seeing `seen`: once an edit is `settled` (no
    /// button held, no field being typed in), the step's check runs, and a step done says
    /// so and waits for Next. The spotlight and the card show, and the [`Gate`] keeps
    /// input to the step's controls. While the File menu isn't `asking` about unsaved
    /// changes, a course waiting for its song gives up. Returns what the app is to do:
    /// bring a tab forward, or play or stop an example.
    pub fn show(&mut self, ctx: &Context, seen: &Seen, asking: bool, settled: bool) -> Shown {
        if !asking {
            self.waiting = None;
        }
        if ctx.plugin_opt::<Gate>().is_none() {
            ctx.add_plugin(Gate::default());
        }
        // Where each target was in sight this frame.
        let reported = ctx.data_mut(|d| {
            let reported = d
                .get_temp::<Vec<(Target, Rect)>>(reported_id())
                .unwrap_or_default();
            d.remove::<Vec<(Target, Rect)>>(reported_id());
            reported
        });
        let refused = ctx
            .with_plugin(|gate: &mut Gate| std::mem::take(&mut gate.refused))
            .unwrap_or(false);
        let mut shown = Shown::default();
        let before = self.running.as_ref().map(|r| (r.run, r.step));
        if let Some(running) = &mut self.running {
            running.refused |= refused;
            let now = step_of(&self.lessons, running.course, running.step);
            if running.base.is_none() {
                shown.tab = now.tab();
            }
            running.base.get_or_insert_with(|| seen.owned());
            if settled {
                running.check(now, seen);
            }
        }
        // The step's target, and the controls open during it, where they are: a spot's
        // commands too, so their buttons (the Piano roll's tools) work as their shortcuts do.
        let place = |tours: &Tours| {
            let now = (tours.running.as_ref()).map(|r| step_of(&tours.lessons, r.course, r.step));
            let target = now.and_then(Now::target);
            let own: Vec<Target> = (now.into_iter())
                .flat_map(|now| now.open())
                .flat_map(|open| {
                    let commands = match open {
                        Target::Spot(spot) => spot.commands(),
                        Target::Action(_) => &[],
                    };
                    std::iter::once(open).chain(commands.iter().copied().map(Target::Action))
                })
                .collect();
            let open: Vec<Target> = (own.iter().copied())
                .chain(ALWAYS.map(Target::Action))
                .chain([Target::Spot(Spot::HelpMenu), Target::Spot(Spot::ViewMenu)])
                .collect();
            let found = (reported.iter())
                .find(|(t, _)| Some(*t) == target)
                .map(|(_, r)| *r);
            let rects = |targets: &[Target]| -> Vec<Rect> {
                (reported.iter())
                    .filter(|(t, _)| targets.contains(t))
                    .map(|(_, r)| *r)
                    .collect()
            };
            (target, found, rects(&open), rects(&own))
        };
        let (_, found, opened, own) = place(self);
        let press = (self.running.as_ref())
            .and_then(|running| self.card(ctx, running, found, &opened, &own));
        match press {
            Some(Press::Back) => self.go_back(),
            Some(Press::Skip) => self.pass(),
            Some(Press::Exit) => self.running = None,
            Some(Press::Listen(example)) => {
                shown.listen = Some(example);
                self.listening = self.running.as_ref().map(|r| (r.run, r.step));
            }
            Some(Press::Answer { right, why }) => {
                if let Some(running) = &mut self.running {
                    running.answered(right, why);
                }
            }
            None => {}
        }
        if press.is_some() {
            ctx.request_repaint();
        }
        let at = self.running.as_ref().map(|r| (r.run, r.step));
        if self.listening.is_some_and(|step| Some(step) != at) {
            self.listening = None;
            shown.hush = true;
        }
        // A step beginning brings its tab forward at once, and its controls work from the
        // next frame on, where this frame showed them; its spot is to be shown from its
        // start.
        if at != before {
            ctx.data_mut(|d| d.remove::<bool>(started_id()));
        }
        if at != before
            && let Some(running) = &self.running
        {
            shown.tab = step_of(&self.lessons, running.course, running.step).tab();
            ctx.request_repaint();
        }
        let (target, _, opened, _) = place(self);
        let on = self.stepping();
        ctx.data_mut(|d| {
            match target {
                Some(target) => {
                    d.insert_temp(wanted_id(), target);
                }
                None => {
                    d.remove::<Target>(wanted_id());
                }
            }
            d.insert_temp(collect_id(), self.running.is_some());
        });
        if on {
            ctx.enable_accesskit();
        }
        // A control outside the step that has the focus as the step begins loses it. One
        // of the step's own may take the focus while scrolled out of sight (the Drum
        // grid's arrows walk past its edge), so later the focus is left where it goes.
        let began = at != before || !ctx.with_plugin(|gate: &mut Gate| gate.on).unwrap_or(false);
        let outside = (on && began)
            .then(|| ctx.memory(|m| m.focused()))
            .flatten()
            .filter(|&id| {
                ctx.read_response(id).is_some_and(|focused| {
                    focused.layer_id.order == Order::Background
                        && !opened
                            .iter()
                            .any(|open| open.contains(focused.rect.center()))
                })
            });
        if let Some(id) = outside {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        ctx.with_plugin(|gate: &mut Gate| {
            gate.on = on;
            gate.open = opened;
        });
        shown
    }

    /// Moves past the step under way, done, skipped or answered; past the last, the tour
    /// or lesson ends.
    fn pass(&mut self) {
        let Some(running) = &mut self.running else {
            return;
        };
        let (name, steps, progress) = match running.course {
            Course::Tour(tour) => (TOURS[tour].name, TOURS[tour].steps(), &mut self.progress),
            Course::Lesson(lesson) => {
                let lesson = &self.lessons[lesson];
                (lesson.name, lesson.steps(), &mut self.lesson_progress)
            }
        };
        let passed = running.step + 1;
        let kept = progress.entry(name.to_owned()).or_default();
        *kept = (*kept).max(passed);
        if passed < steps {
            running.begin(passed);
        } else {
            self.running = None;
        }
    }

    fn go_back(&mut self) {
        if let Some(running) = &mut self.running {
            running.begin(running.step.saturating_sub(1));
        }
    }

    /// The window dimmed but for the step's controls, `found` where the step's target is
    /// and `open` where the others are, the target ringed in the accent; and the step's
    /// card beside the target, off the step's `own` controls where there is room (or,
    /// while the target isn't in sight or there is none, in the window's lower right
    /// corner). Returns what the card's buttons asked for.
    fn card(
        &self,
        ctx: &Context,
        running: &Running,
        found: Option<Rect>,
        open: &[Rect],
        own: &[Rect],
    ) -> Option<Press> {
        let visuals = ctx.global_style().visuals.clone();
        let p = theme::palette(&visuals);
        let window = ctx.content_rect();
        let hole = found.map(|rect| rect.expand(SPOT_MARGIN).intersect(window));
        #[cfg(test)]
        ctx.data_mut(|d| d.insert_temp(Id::unique("tour hole"), hole));
        // Below windows opened since, menus and the card; it takes no clicks, which the
        // gate keeps from what it dims. A step with free rein dims nothing.
        let now = step_of(&self.lessons, running.course, running.step);
        if !now.free() {
            Area::new(Id::unique("tour spotlight"))
                .order(Order::Middle)
                .interactable(false)
                .fixed_pos(window.min)
                .show(ctx, |ui| {
                    ui.set_clip_rect(window);
                    let open: Vec<Rect> = (open.iter())
                        .map(|rect| rect.expand(2.0).intersect(window))
                        .collect();
                    spotlight(
                        ui.painter(),
                        p.accent,
                        start::scrim(&p, visuals.dark_mode),
                        window,
                        hole,
                        &open,
                    );
                });
        }
        let id = Id::unique("tour card");
        let size = ctx
            .memory(|m| m.area_rect(id))
            .map_or(vec2(CARD_WIDTH, 240.0), |rect| rect.size());
        let (at, caret) = place(window, hole, size, own);
        let about = self.about(running.course);
        let page = match running.course {
            Course::Tour(_) => None,
            Course::Lesson(lesson) => self.lessons[lesson].page.as_deref(),
        };
        let step = (running, now);
        let mut press = None;
        let shown = Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(at)
            .show(ctx, |ui| {
                let frame = Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(PANEL_RADIUS)
                    .inner_margin(CARD_PAD as i8)
                    .shadow(visuals.window_shadow);
                let card = frame.show(ui, |ui| {
                    ui.set_width(CARD_WIDTH - 2.0 * CARD_PAD);
                    press = contents(ui, &p, about, step, page);
                });
                if let Some((tip, base)) = caret {
                    paint_caret(ui.painter(), &p, card.response.rect, tip, base);
                }
            });
        // It was placed by its last size: grown or shrunk (a line saying it's done), it is
        // placed again by its new one, which may be on another side of the spotlight.
        if shown.response.rect.size() != size {
            ctx.request_repaint();
        }
        press
    }

    /// Where the card and the spotlight's hole were last shown, for the tests to check
    /// that one doesn't cover the other.
    #[cfg(test)]
    pub fn shown(ctx: &Context) -> (Option<Rect>, Option<Rect>) {
        let card = ctx.memory(|m| m.area_rect(Id::unique("tour card")));
        let hole = ctx.data(|d| d.get_temp::<Option<Rect>>(Id::unique("tour hole")));
        (card, hole.flatten())
    }
}

/// The card's top left corner, and its caret (the spotlight's point it aims at, and the
/// card's side it stands on), for a card of `size` beside `hole`: below it if there is
/// room, else above, right or left, else in the window's lower right corner, uncaretted.
/// On the first side with room, it slides along the hole the least that clears the
/// step's own controls, at `avoid`, so none is covered; if no side has room for that, it
/// covers them.
fn place(
    window: Rect,
    hole: Option<Rect>,
    size: Vec2,
    avoid: &[Rect],
) -> (Pos2, Option<(Pos2, Side)>) {
    let room = window.shrink(EDGE);
    let corner = (room.right_bottom() - size, None);
    let Some(hole) = hole else {
        return corner;
    };
    let x = (hole.left() - 12.0).clamp(room.left(), (room.right() - size.x).max(room.left()));
    let y = (hole.center().y - size.y / 2.0)
        .clamp(room.top(), (room.bottom() - size.y).max(room.top()));
    let options = [
        (pos2(x, hole.bottom() + CARD_GAP), Side::Top),
        (pos2(x, hole.top() - CARD_GAP - size.y), Side::Bottom),
        (pos2(hole.right() + CARD_GAP, y), Side::Left),
        (pos2(hole.left() - CARD_GAP - size.x, y), Side::Right),
    ];
    let fits = |at: Pos2| room.contains_rect(Rect::from_min_size(at, size));
    let clear = |at: Pos2| {
        let card = Rect::from_min_size(at, size);
        !avoid.iter().any(|control| control.intersects(card))
    };
    // Beside each control, along the hole's side: past its right or left for a card
    // above or below, past its bottom or top for one beside.
    let slid = |at: Pos2, side: Side| {
        let past = avoid.iter().flat_map(move |r| match side {
            Side::Top | Side::Bottom => [
                pos2(r.right() + CARD_GAP, at.y),
                pos2(r.left() - CARD_GAP - size.x, at.y),
            ],
            Side::Left | Side::Right => [
                pos2(at.x, r.bottom() + CARD_GAP),
                pos2(at.x, r.top() - CARD_GAP - size.y),
            ],
        });
        std::iter::once(at)
            .chain(past)
            .filter(|&to| fits(to) && clear(to))
            .min_by(|a, b| (a.distance(at)).total_cmp(&b.distance(at)))
            .map(|to| (to, side))
    };
    (options.into_iter())
        .find_map(|(at, side)| slid(at, side))
        .or_else(|| options.into_iter().find(|&(at, _)| fits(at)))
        .map_or(corner, |(at, side)| {
            let tip = match side {
                Side::Top => hole.center_bottom(),
                Side::Bottom => hole.center_top(),
                Side::Left => hole.right_center(),
                Side::Right => hole.left_center(),
            };
            (at, Some((tip, side)))
        })
}

/// The card's side the caret stands on.
#[derive(Clone, Copy)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// The small triangle on the card's `side`, pointing at `tip`, the spotlight's edge, as
/// far along the side as the card allows.
fn paint_caret(p: &Painter, palette: &Palette, card: Rect, tip: Pos2, side: Side) {
    let inset = PANEL_RADIUS as f32 + CARET;
    let along_x = tip.x.clamp(card.left() + inset, card.right() - inset);
    let along_y = tip.y.clamp(card.top() + inset, card.bottom() - inset);
    // The caret's base on the card's edge, just inside it so it covers the border, and
    // the way it points.
    let (base, out, across) = match side {
        Side::Top => (
            pos2(along_x, card.top() + 0.5),
            vec2(0.0, -1.0),
            vec2(1.0, 0.0),
        ),
        Side::Bottom => (
            pos2(along_x, card.bottom() - 0.5),
            vec2(0.0, 1.0),
            vec2(1.0, 0.0),
        ),
        Side::Left => (
            pos2(card.left() + 0.5, along_y),
            vec2(-1.0, 0.0),
            vec2(0.0, 1.0),
        ),
        Side::Right => (
            pos2(card.right() - 0.5, along_y),
            vec2(1.0, 0.0),
            vec2(0.0, 1.0),
        ),
    };
    let (a, b) = (base - across * CARET, base + across * CARET);
    let point = base + out * CARET;
    p.add(Shape::convex_polygon(
        vec![a, point, b],
        palette.panel,
        Stroke::NONE,
    ));
    let edge = Stroke::new(1.0, palette.border);
    p.line_segment([a, point], edge);
    p.line_segment([point, b], edge);
}

/// The card's contents (as in the mockup): the course's icon and name with where in it
/// this step is, the step's heading and text, then what a lesson's step offers (Listen
/// buttons, answers, or the Learn page's link, if it has a page), how the step ends or
/// what to try, or, once it is done, a tick and what it says; a line if something outside
/// the step was tried; then the progress dots beside Exit, Back and the button moving on:
/// Skip, Next once the step is done or after an explanation, and Finish at a recap.
fn contents(
    ui: &mut Ui,
    p: &Palette,
    (icon, name, count): (MaterialIcon, &str, usize),
    (running, now): (&Running, Now),
    page: Option<&str>,
) -> Option<Press> {
    let (step, try_this) = (running.step, running.try_this.as_deref());
    let (heading, text) = match now {
        Now::Tour(step) => (step.heading, &step.text),
        Now::Lesson(step) => (step.heading, &step.text),
    };
    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
    ui.horizontal(|ui| {
        let icon = RichText::new(icon.codepoint)
            .font(FontId::new(INLINE_ICON_SIZE, icon.font_family()))
            .color(p.accent);
        ui.label(icon);
        ui.label(RichText::new(name).color(p.accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let place = format!("Step {} of {count}", step + 1);
            ui.label(RichText::new(place).size(SMALL_SIZE).color(p.muted));
        });
    });
    ui.add_space(12.0);
    ui.label(
        RichText::new(heading)
            .font(theme::heading_font())
            .color(p.text),
    );
    ui.add_space(8.0);
    ui.label(RichText::new(text).color(p.text));
    let mut press = None;
    const SKIP: (&str, &str) = ("Skip", "Moves on to the next step without doing this one.");
    const NEXT: (&str, &str) = ("Next", "Moves on to the next step.");
    let (hint, forward) = match now {
        Now::Tour(step) => (Some(step.hint), SKIP),
        Now::Lesson(step) => match &step.kind {
            Kind::Explain { examples } => {
                listen(ui, examples, &mut press);
                (None, NEXT)
            }
            Kind::Do { .. } => (try_this, SKIP),
            Kind::Question { examples, answers } => {
                listen(ui, examples, &mut press);
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for answer in answers {
                        let button = Button::new(answer.text).min_size(vec2(0.0, CONTROL_HEIGHT));
                        let help = "Answers the question with this.";
                        if actions::describe(ui.add(button), answer.text, help, Ok(())).clicked() {
                            press = Some(Press::Answer {
                                right: answer.right,
                                why: answer.why,
                            });
                        }
                    }
                });
                (try_this, SKIP)
            }
            Kind::Recap => {
                if let Some(page) = page {
                    ui.add_space(12.0);
                    let label = "Read more on the Learn page";
                    let link = Hyperlink::from_label_and_url(label, page).open_in_new_tab(true);
                    let help = "Opens this lesson's page on the Learn site in your browser.";
                    actions::describe(ui.add(link), label, help, Ok(()));
                }
                (
                    None,
                    (
                        "Finish",
                        "Ends the lesson. The Learn tab keeps how far you got.",
                    ),
                )
            }
        },
    };
    let forward = if running.done.is_some() && forward == SKIP {
        NEXT
    } else {
        forward
    };
    if let Some(done) = &running.done {
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            let tick = RichText::new(ICON_CHECK_CIRCLE.codepoint)
                .font(FontId::new(
                    INLINE_ICON_SIZE,
                    ICON_CHECK_CIRCLE.font_family(),
                ))
                .color(p.accent);
            ui.label(tick);
            ui.add(Label::new(RichText::new(done.as_ref()).color(p.text)).wrap());
        });
    }
    // A step done hides its hint, but not why a wrong answer tried after the right one is
    // wrong.
    if let Some(hint) = hint.filter(|_| running.done.is_none() || try_this.is_some()) {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 16.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.0, p.accent);
            // Wrapped: a horizontal row lets a label run on, and a long hint would widen
            // the card over what it points at.
            ui.add(Label::new(RichText::new(hint).size(SMALL_SIZE).color(p.muted)).wrap());
        });
    }
    if running.refused {
        let refused = match now {
            Now::Tour(_) => REFUSED_TOUR,
            Now::Lesson(_) => REFUSED_LESSON,
        };
        ui.add_space(8.0);
        ui.label(RichText::new(refused).size(SMALL_SIZE).color(p.text));
    }
    ui.add_space(16.0);
    // The rule runs the card's whole width.
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rule.x_range().expand(CARD_PAD),
        rule.center().y,
        Stroke::new(1.0, p.border),
    );
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        progress_dots(ui, p, step, count);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let size = vec2(0.0, CONTROL_HEIGHT + 4.0);
            let (label, help) = forward;
            let skip = ui.add(Button::new(label).min_size(size));
            if actions::describe(skip, label, help, Ok(())).clicked() {
                press = Some(Press::Skip);
            }
            let back = ui.add_enabled(step > 0, Button::new("Back").min_size(size));
            let why = if step > 0 {
                Ok(())
            } else {
                Err("This is the first step")
            };
            if actions::describe(back, "Back", "Goes back to the step before.", why).clicked() {
                press = Some(Press::Back);
            }
            // Quiet, so it reads as leaving rather than a step.
            let exit = Button::new(RichText::new("Exit").color(p.muted))
                .frame(false)
                .min_size(size);
            let help = match now {
                Now::Tour(_) => {
                    "Ends the tour. The start screen and the Help menu keep how far you got."
                }
                Now::Lesson(_) => "Ends the lesson. The Learn tab keeps how far you got.",
            };
            if actions::describe(ui.add(exit), "Exit", help, Ok(())).clicked() {
                press = Some(Press::Exit);
            }
        });
    });
    press
}

/// A Listen button for each of `examples`, which asks through `press` to play it.
fn listen(ui: &mut Ui, examples: &[Example], press: &mut Option<Press>) {
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for example in examples {
            let label = format!("Listen: {}", example.label);
            let button = Button::new(&label).min_size(vec2(0.0, CONTROL_HEIGHT));
            let help = "Plays the example. Another Listen, or moving on, stops it.";
            if actions::describe(ui.add(button), &label, help, Ok(())).clicked() {
                *press = Some(Press::Listen(*example));
            }
        }
    });
}

/// The tour's progress: done steps soft, the current one a longer accent pill, the rest
/// in the border colour.
fn progress_dots(ui: &mut Ui, p: &Palette, step: usize, count: usize) {
    let width = 16.0 + (count - 1) as f32 * 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    let mut x = rect.left();
    for i in 0..count {
        let (width, colour) = match i.cmp(&step) {
            std::cmp::Ordering::Less => (6.0, soft(p, p.accent, 0.5)),
            std::cmp::Ordering::Equal => (16.0, p.accent),
            std::cmp::Ordering::Greater => (6.0, p.border),
        };
        let dot = Rect::from_min_size(pos2(x, rect.top()), vec2(width, 6.0));
        ui.painter().rect_filled(dot, 3.0, colour);
        x = dot.right() + 6.0;
    }
}

/// Dims `window` in `scrim` except `hole` and the `open` rects, and rings the hole in
/// `accent`, the open rects faintly.
pub fn spotlight(
    p: &Painter,
    accent: Color32,
    scrim: Color32,
    window: Rect,
    hole: Option<Rect>,
    open: &[Rect],
) {
    p.add(Shape::mesh(dim_around(
        window,
        hole,
        open,
        SPOT_RADIUS,
        scrim,
    )));
    let halo = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64);
    for &rect in open {
        p.rect_stroke(rect, 4.0, Stroke::new(1.0, halo), StrokeKind::Outside);
    }
    let Some(hole) = hole else {
        return;
    };
    p.rect_stroke(
        hole.expand(3.0),
        SPOT_RADIUS + 3.0,
        Stroke::new(4.0, halo),
        StrokeKind::Middle,
    );
    p.rect_stroke(
        hole,
        SPOT_RADIUS,
        Stroke::new(2.0, accent),
        StrokeKind::Middle,
    );
}

/// One mesh covering `window` except a rounded `hole` and the square `open` rects: the
/// window cut into a grid at every rect's edges, each cell outside them all filled, and a
/// fan in each of the hole's corners between its bounds and its rounding. egui has no
/// even-odd fill, and one mesh keeps the pieces from overlapping at their seams.
fn dim_around(
    window: Rect,
    hole: Option<Rect>,
    open: &[Rect],
    radius: f32,
    colour: Color32,
) -> Mesh {
    let mut mesh = Mesh::default();
    let holes: Vec<Rect> = (hole.iter().chain(open))
        .map(|rect| rect.intersect(window))
        .filter(|rect| rect.is_positive())
        .collect();
    let edges = |ends: fn(&Rect) -> [f32; 2], window: [f32; 2]| {
        let mut edges: Vec<f32> = (holes.iter()).flat_map(ends).chain(window).collect();
        edges.sort_by(f32::total_cmp);
        edges.dedup();
        edges
    };
    let xs = edges(|r| [r.left(), r.right()], [window.left(), window.right()]);
    let ys = edges(|r| [r.top(), r.bottom()], [window.top(), window.bottom()]);
    for (x, y) in xs
        .windows(2)
        .flat_map(|x| ys.windows(2).map(move |y| (x, y)))
    {
        let cell = Rect::from_min_max(pos2(x[0], y[0]), pos2(x[1], y[1]));
        if !holes.iter().any(|hole| hole.contains(cell.center())) {
            mesh.add_colored_rect(cell, colour);
        }
    }
    let Some(hole) = hole else {
        return mesh;
    };
    // Each corner: the hole's square corner, the centre of its rounding, and where the
    // quarter circle starts (clockwise, y down).
    let radius = radius.min(hole.width() / 2.0).min(hole.height() / 2.0);
    let corners = [
        (hole.left_top(), hole.left_top() + vec2(radius, radius), PI),
        (
            hole.right_top(),
            hole.right_top() + vec2(-radius, radius),
            1.5 * PI,
        ),
        (
            hole.right_bottom(),
            hole.right_bottom() - vec2(radius, radius),
            0.0,
        ),
        (
            hole.left_bottom(),
            hole.left_bottom() + vec2(radius, -radius),
            FRAC_PI_2,
        ),
    ];
    let segments = 12;
    for (corner, centre, start) in corners {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, colour);
        for i in 0..=segments {
            let a = start + FRAC_PI_2 * i as f32 / segments as f32;
            mesh.colored_vertex(centre + radius * vec2(a.cos(), a.sin()), colour);
        }
        for i in 0..segments {
            mesh.add_triangle(base, base + 1 + i, base + 2 + i);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heard_notes_show_which_were_held_together_and_keep_the_last_64() {
        // C, E and G pressed one by one and held: each sounds with those held before it.
        let mut heard = Heard::default();
        heard.hear(&[60, 64, 67].map(NoteEvent::On));
        heard.hear(&[60, 64, 67].map(NoteEvent::Off));
        let held: Vec<_> = heard.together(0).collect();
        assert_eq!(held, [vec![60], vec![60, 64], vec![60, 64, 67]]);
        // C, E and G one after another, then C an octave up joining G, and E joining it
        // once G is let go.
        let mut heard = Heard::default();
        for event in [
            NoteEvent::On(60),
            NoteEvent::Off(60),
            NoteEvent::On(64),
            NoteEvent::Off(64),
            NoteEvent::On(67),
            NoteEvent::On(72),
            NoteEvent::Off(67),
            NoteEvent::On(76),
        ] {
            heard.hear(&[event]);
        }
        let together: Vec<_> = heard.together(0).collect();
        assert_eq!(
            together,
            [vec![60], vec![64], vec![67], vec![67, 72], vec![72, 76]]
        );
        assert_eq!(heard.together(3).count(), 2, "from the fourth note on");
        assert_eq!(heard.held().collect::<Vec<_>>(), [72, 76]);
        // Every key in the order it went down, held together or not.
        assert_eq!(heard.keys(0).collect::<Vec<_>>(), [60, 64, 67, 72, 76]);
        assert_eq!(heard.keys(3).collect::<Vec<_>>(), [72, 76]);
        // A hundred more: the last 64 are kept, and every one is counted.
        for _ in 0..100 {
            heard.hear(&[NoteEvent::On(48), NoteEvent::Off(48)]);
        }
        assert_eq!(heard.count(), 105);
        assert_eq!(heard.together(0).count(), 64);
        assert_eq!(heard.held().count(), 0, "the oldest are let go of");
    }

    #[test]
    fn a_spot_bigger_than_its_view_is_in_sight_from_its_start_and_whole_across() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let both = Vec2b::TRUE;
        let sight = |rect, from_start| in_sight(rect, clip, both, from_start);
        // Taller than the view: its top in it, not only its bottom, as a step begins;
        // after that, scrolled on through, any of it.
        let tall = at(10.0, -60.0, 50.0, 150.0);
        assert!(sight(at(10.0, 20.0, 50.0, 150.0), true));
        assert!(!sight(tall, true) && sight(tall, false));
        // Taller, and cut off sideways: not in sight, though it fits across.
        let aside = at(80.0, 20.0, 50.0, 150.0);
        assert!(!sight(aside, true) && !sight(aside, false));
        // Wider than the view: its left edge in it.
        assert!(sight(at(10.0, 20.0, 150.0, 50.0), true));
        assert!(!sight(at(-10.0, 20.0, 150.0, 50.0), true));
        // Fitting: whole, or not at all.
        assert!(sight(at(10.0, 20.0, 50.0, 50.0), true));
        assert!(!sight(at(10.0, 60.0, 50.0, 50.0), false));
        assert!(!sight(at(200.0, 20.0, 50.0, 50.0), false));
    }

    #[test]
    fn a_spot_cut_off_along_an_axis_its_view_cannot_scroll_shows_what_is_in_sight() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        // Sound's name, fitting the view's width but inset past its right edge.
        let name = Rect::from_min_size(pos2(60.0, 20.0), vec2(50.0, 24.0));
        let vertical = Vec2b::new(false, true);
        assert!(in_sight(name, clip, vertical, true));
        assert_eq!(
            sighted(name, clip, vertical),
            Rect::from_min_max(pos2(60.0, 20.0), pos2(100.0, 44.0))
        );
        // Cut off at the top, which scrolling up shows whole.
        let above = name.translate(vec2(-50.0, -30.0));
        assert!(!in_sight(above, clip, vertical, false));
        // A strip's control in the Mixer, which scrolls sideways: whole or nothing.
        assert!(!in_sight(name, clip, Vec2b::TRUE, false));
        assert_eq!(sighted(name, clip, Vec2b::TRUE), Rect::NOTHING);
        // Nothing of it in sight on a fixed axis.
        let past = name.translate(vec2(100.0, 0.0));
        assert!(!in_sight(past, clip, Vec2b::FALSE, false));
    }
}
