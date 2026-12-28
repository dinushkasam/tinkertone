//! The action registry (MVP design §2.3): every command once, with its label, help line,
//! icon and shortcuts, and the controls built from it. Menus, buttons, tooltips and
//! shortcuts all read the registry, so they never disagree. Whoever owns a command says
//! whether it can run now, and if not, why; its controls show the reason.

use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{
    Align, Button, Color32, Context, Event, FontId, Frame, Id, Key, KeyboardShortcut, Margin,
    Modifiers, Response, RichText, Role, Ui, ViewportCommand, WidgetInfo, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_ADD, ICON_ARROW_SELECTOR_TOOL, ICON_BAR_CHART, ICON_CELL_MERGE, ICON_CONTENT_COPY,
    ICON_DELETE, ICON_EDIT, ICON_FIBER_MANUAL_RECORD, ICON_FIT_SCREEN, ICON_FOLDER_OPEN,
    ICON_HORIZONTAL_SPLIT, ICON_INK_ERASER, ICON_LIBRARY_MUSIC, ICON_PLAY_ARROW, ICON_REPEAT,
    ICON_SAVE_AS, ICON_SHOW_CHART, ICON_STAR, ICON_STOP, ICON_TIMER, ICON_VERTICAL_SPLIT,
    ICON_ZOOM_IN, ICON_ZOOM_OUT,
};
use synth_core::curve::InterpKind;

use crate::dock::{Layout, Tab};
use crate::theme;

/// Whether a command can run now; if not, why, in words its control's tooltip shows.
pub type Availability = Result<(), &'static str>;

/// Why a file command waits: one of its owner's file dialogs is open.
pub const DIALOG_OPEN: &str = "A file dialog is open";
/// Why New, Open… and the track list wait while an instrument file dialog is open: its
/// file goes to the track it was chosen for.
pub const INSTRUMENT_DIALOG_OPEN: &str = "Waiting for the instrument file dialog";
/// Why what would lose or misplace a recording's notes waits until it ends: deleting the
/// armed track, undo and redo, the tempo, and the audio output.
pub const RECORDING: &str = "Stop recording first";

/// A starting shape for a wave keyframe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveShape {
    Sine,
    Triangle,
    Saw,
    Square,
}

impl WaveShape {
    pub const ALL: [WaveShape; 4] = [
        WaveShape::Sine,
        WaveShape::Triangle,
        WaveShape::Saw,
        WaveShape::Square,
    ];
}

/// A command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    // The File menu.
    New,
    Open,
    /// The File menu's list of songs last opened or saved.
    OpenRecent,
    Save,
    SaveAs,
    ImportMidi,
    ExportMidi,
    ExportAudio,
    ExportStems,
    StartScreen,
    Settings,
    Quit,
    // The Edit menu.
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    /// Deletes the selected notes, or else the note under the pointer.
    Delete,
    SelectAll,
    Quantize,
    TransposeUp,
    TransposeDown,
    OctaveUp,
    OctaveDown,
    /// Moves the selected notes a snap step earlier.
    NudgeEarlier,
    NudgeLater,
    // The transport bar.
    PlayStop,
    /// Records what is played into the armed track; pressed again, it stops.
    Record,
    Metronome,
    // Record's options.
    CountIn,
    QuantizeRecording,
    Loop,
    /// Sets the loop's start at the playhead, or from the ruler's menu, where it opened.
    LoopStart,
    LoopEnd,
    // The View menu.
    /// Shows a tab, or hides it.
    Show(Tab),
    /// Arranges the dock in a ready-made layout.
    Arrange(Layout),
    ResetLayout,
    /// Shows a demo song's explanation in Arrange, or hides it.
    SongExplanation,
    ZoomIn,
    ZoomOut,
    ActualSize,
    // The Help menu.
    ShortcutOverview,
    Tutorial,
    SendFeedback,
    About,
    // The track list.
    AddTrack,
    DeleteTrack,
    Mute,
    Solo,
    /// The track Record records into.
    Arm,
    // The Piano roll's tools.
    SelectTool,
    DrawTool,
    EraseTool,
    // The Piano roll's helpers.
    /// New and dragged notes land on the scale.
    SnapToScale,
    /// Other tracks' notes, faintly behind the shown track's.
    GhostNotes,
    /// The chord helper's row under the Piano roll's toolbar.
    ChordHelper,
    /// Rings on notes outside the key, and on clashes.
    Hints,
    /// Turns the selected chord to its next inversion.
    NextInversion,
    PreviousInversion,
    /// Places the chord picked in the chord strip at the playhead.
    PlaceChord,
    // Arrange.
    /// Inserts as many bars as the range covers, at its start, in every track.
    InsertBars,
    /// Deletes the bars the range covers, in every track.
    DeleteBars,
    /// Adds a tempo change at the playhead, on the snap, at the tempo in effect there.
    AddTempoChange,
    /// Adds a time signature change at the bar line nearest the playhead, in the time
    /// signature in effect there.
    AddSignatureChange,
    /// Adds a scale change at the bar line nearest the playhead, in the scale in effect
    /// there.
    AddScaleChange,
    /// Adds a point at the playhead, on the snap, to the selected track's open automation
    /// lane, at the line's value there.
    AddAutomationPoint,
    /// Arrange's timeline, closer in or further out.
    ZoomTimeIn,
    ZoomTimeOut,
    // Sound.
    OpenInstrument,
    SaveInstrument,
    /// Shows the Library, to pick another instrument for the selected track.
    PickFromLibrary,
    AddKeyframe,
    DuplicateKeyframe,
    DeleteKeyframe,
    /// Makes the wave keyframe a basic shape.
    Shape(WaveShape),
    /// Turns a curve keyframe into its harmonics, or harmonics into a curve.
    ConvertToHarmonics,
    ConvertToCurve,
    // The zone map.
    /// Splits the selected zone at a key, with every velocity layer over its keys.
    SplitAtKey,
    /// Splits the selected zone at a velocity.
    SplitAtVelocity,
    /// Opens the choice of neighbours to merge the selected zone with.
    Merge,
    MergeLeft,
    MergeRight,
    MergeBelow,
    MergeAbove,
    // A curve editor's zoom.
    CurveZoomIn,
    CurveZoomOut,
    CurveFit,
    // Partials and noise.
    DeletePartial,
    DeleteNoiseBand,
    // A curve editor's menu for a point or a segment.
    DeletePoint,
    SustainHere,
    LoopFromHere,
    LoopToHere,
    NoSustain,
    /// Joins a segment's two points with this kind of line.
    Segment(InterpKind),
    // The Library.
    /// Lists only the favourites.
    FavouritesOnly,
    /// Stops the instrument being tried.
    StopPreview,
    /// Gives the selected track a copy of the instrument picked.
    UseInstrument,
}

/// Where the shortcut overview lists a command with a shortcut, in the overview's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Playback,
    Edit,
    Notes,
    Tools,
    File,
    View,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Playback,
        Group::Edit,
        Group::Notes,
        Group::Tools,
        Group::File,
        Group::View,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Playback => "Playback",
            Group::Edit => "Edit",
            Group::Notes => "Notes",
            Group::Tools => "Tools",
            Group::File => "File",
            Group::View => "View",
        }
    }
}

/// What the registry holds for a command.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// Its name: menus and buttons show it, and it names icon buttons for screen readers
    /// and tests.
    pub label: &'static str,
    /// One line of help, below the name in its tooltip.
    pub help: &'static str,
    /// The icon of its button, if it has one.
    pub icon: Option<MaterialIcon>,
    /// The keys that run it, the first one shown; empty if none.
    pub keys: &'static [KeyboardShortcut],
    /// Where the shortcut overview lists it; given with its keys.
    pub group: Option<Group>,
}

impl Info {
    const fn new(label: &'static str, help: &'static str) -> Self {
        Self {
            label,
            help,
            icon: None,
            keys: &[],
            group: None,
        }
    }

    const fn icon(self, icon: MaterialIcon) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    const fn keys(self, group: Group, keys: &'static [KeyboardShortcut]) -> Self {
        Self {
            keys,
            group: Some(group),
            ..self
        }
    }
}

const fn ctrl(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}

const fn ctrl_shift(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), key)
}

const fn bare(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, key)
}

impl Action {
    /// Every command. The window runs the shortcuts of those here, and the shortcut
    /// overview lists them, so a new command joins this list.
    pub const ALL: &[Action] = &[
        Action::New,
        Action::Open,
        Action::OpenRecent,
        Action::Save,
        Action::SaveAs,
        Action::ImportMidi,
        Action::ExportMidi,
        Action::ExportAudio,
        Action::ExportStems,
        Action::StartScreen,
        Action::Settings,
        Action::Quit,
        Action::Undo,
        Action::Redo,
        Action::Cut,
        Action::Copy,
        Action::Paste,
        Action::Duplicate,
        Action::Delete,
        Action::SelectAll,
        Action::Quantize,
        Action::TransposeUp,
        Action::TransposeDown,
        Action::OctaveUp,
        Action::OctaveDown,
        Action::NudgeEarlier,
        Action::NudgeLater,
        Action::PlayStop,
        Action::Record,
        Action::Metronome,
        Action::CountIn,
        Action::QuantizeRecording,
        Action::Loop,
        Action::LoopStart,
        Action::LoopEnd,
        Action::Show(Tab::Arrange),
        Action::Show(Tab::PianoRoll),
        Action::Show(Tab::DrumGrid),
        Action::Show(Tab::Sound),
        Action::Show(Tab::Mixer),
        Action::Show(Tab::Library),
        Action::Show(Tab::Learn),
        Action::Arrange(Layout::Compose),
        Action::Arrange(Layout::SoundDesign),
        Action::Arrange(Layout::Mix),
        Action::ResetLayout,
        Action::SongExplanation,
        Action::ZoomIn,
        Action::ZoomOut,
        Action::ActualSize,
        Action::ShortcutOverview,
        Action::Tutorial,
        Action::SendFeedback,
        Action::About,
        Action::AddTrack,
        Action::DeleteTrack,
        Action::Mute,
        Action::Solo,
        Action::Arm,
        Action::SelectTool,
        Action::DrawTool,
        Action::EraseTool,
        Action::SnapToScale,
        Action::GhostNotes,
        Action::ChordHelper,
        Action::Hints,
        Action::NextInversion,
        Action::PreviousInversion,
        Action::PlaceChord,
        Action::InsertBars,
        Action::DeleteBars,
        Action::AddTempoChange,
        Action::AddSignatureChange,
        Action::AddScaleChange,
        Action::AddAutomationPoint,
        Action::ZoomTimeIn,
        Action::ZoomTimeOut,
        Action::OpenInstrument,
        Action::SaveInstrument,
        Action::PickFromLibrary,
        Action::AddKeyframe,
        Action::DuplicateKeyframe,
        Action::DeleteKeyframe,
        Action::Shape(WaveShape::Sine),
        Action::Shape(WaveShape::Triangle),
        Action::Shape(WaveShape::Saw),
        Action::Shape(WaveShape::Square),
        Action::ConvertToHarmonics,
        Action::ConvertToCurve,
        Action::SplitAtKey,
        Action::SplitAtVelocity,
        Action::Merge,
        Action::MergeLeft,
        Action::MergeRight,
        Action::MergeBelow,
        Action::MergeAbove,
        Action::CurveZoomIn,
        Action::CurveZoomOut,
        Action::CurveFit,
        Action::DeletePartial,
        Action::DeleteNoiseBand,
        Action::DeletePoint,
        Action::SustainHere,
        Action::LoopFromHere,
        Action::LoopToHere,
        Action::NoSustain,
        Action::Segment(InterpKind::Linear),
        Action::Segment(InterpKind::Bezier),
        Action::Segment(InterpKind::Hold),
        Action::FavouritesOnly,
        Action::StopPreview,
        Action::UseInstrument,
    ];

    /// The registry's entry for the command; the shortcuts are those of MVP design §2.3.
    pub fn info(self) -> Info {
        match self {
            Action::New => {
                Info::new("New", "Starts a new song.").keys(Group::File, const { &[ctrl(Key::N)] })
            }
            Action::Open => Info::new("Open…", "Opens a song file.")
                .keys(Group::File, const { &[ctrl(Key::O)] }),
            Action::OpenRecent => Info::new(
                "Open recent",
                "Opens one of the songs you opened or saved last.",
            ),
            Action::Save => Info::new(
                "Save",
                "Saves the song to its file, asking where the first time.",
            )
            .keys(Group::File, const { &[ctrl(Key::S)] }),
            Action::SaveAs => Info::new("Save as…", "Saves the song to a new file.")
                .keys(Group::File, const { &[ctrl_shift(Key::S)] }),
            Action::ImportMidi => Info::new(
                "Import MIDI…",
                "Makes a song of a MIDI file: a track for each part, up to 16, each with the \
                 nearest built-in sound.",
            ),
            Action::ExportMidi => Info::new(
                "Export MIDI…",
                "Writes the song's notes, tempo and time signature to a MIDI file.",
            ),
            Action::ExportAudio => Info::new(
                "Export audio…",
                "Renders the song to a WAV, FLAC, OGG Vorbis, MP3 or Opus file; the file type picks which.",
            )
            .keys(Group::File, const { &[ctrl(Key::E)] }),
            Action::ExportStems => Info::new(
                "Export stems…",
                "Renders each heard track with notes to its own file in a folder you pick, \
                 in the format Export audio… used last: the track alone, with its effects \
                 and its share of the reverb and the delay, before the master. Together \
                 they make the mix before the master.",
            ),
            Action::StartScreen => Info::new(
                "Start screen",
                "New songs from templates, the demo songs, your recent songs and any \
                 autosaved copy to recover.",
            ),
            Action::Settings => Info::new(
                "Settings…",
                "The audio output, the computer keyboard and the look.",
            )
            .keys(Group::File, const { &[ctrl(Key::Comma)] }),
            Action::Quit => Info::new("Quit", "Closes the app."),
            Action::Undo => Info::new("Undo", "Takes back the last change.")
                .keys(Group::Edit, const { &[ctrl(Key::Z)] }),
            Action::Redo => Info::new("Redo", "Makes the change you took back again.")
                .keys(Group::Edit, const { &[ctrl_shift(Key::Z), ctrl(Key::Y)] }),
            Action::PlayStop => Info::new(
                "Play / Stop",
                "Plays from the playhead; press again to stop.",
            )
            .icon(ICON_PLAY_ARROW)
            .keys(Group::Playback, const { &[bare(Key::Space)] }),
            Action::Record => Info::new(
                "Record",
                "Records what you play into the armed track (or arms the selected one), from \
                 the playhead; press again to stop.",
            )
            .icon(ICON_FIBER_MANUAL_RECORD)
            .keys(Group::Playback, const { &[ctrl(Key::R)] }),
            Action::Metronome => Info::new(
                "Metronome",
                "Clicks every beat while the song plays, higher on the first beat of a bar.",
            )
            .icon(ICON_TIMER)
            .keys(Group::Playback, const { &[ctrl(Key::M)] }),
            Action::CountIn => Info::new(
                "Count-in",
                "Record plays a bar of clicks before the song starts.",
            ),
            Action::QuantizeRecording => Info::new(
                "Quantize recording",
                "Recorded notes start on the nearest snap step.",
            ),
            Action::Loop => Info::new(
                "Loop",
                "Plays the loop range over and over: the last one set in this song, or else \
                 the first 4 bars.",
            )
            .icon(ICON_REPEAT)
            .keys(Group::Playback, const { &[ctrl(Key::L)] }),
            Action::LoopStart => Info::new(
                "Set loop start",
                "Starts the loop at the playhead, or from the ruler's menu, where you \
                 clicked; looping goes on.",
            )
            .keys(Group::Playback, const { &[ctrl(Key::OpenBracket)] }),
            Action::LoopEnd => Info::new(
                "Set loop end",
                "Ends the loop at the playhead, or from the ruler's menu, where you clicked; \
                 looping goes on.",
            )
            .keys(Group::Playback, const { &[ctrl(Key::CloseBracket)] }),
            Action::Show(tab) => Info::new(
                tab.title(),
                match tab {
                    Tab::Arrange => "Shows or hides Arrange: every track's notes on one timeline.",
                    Tab::PianoRoll => "Shows or hides the Piano roll: the selected track's notes.",
                    Tab::DrumGrid => {
                        "Shows or hides the Drum grid: the selected drum track's hits, a row \
                         per drum."
                    }
                    Tab::Sound => "Shows or hides Sound: the selected track's instrument.",
                    Tab::Mixer => {
                        "Shows or hides the Mixer: a strip per track, the returns and the \
                         master."
                    }
                    Tab::Library => {
                        "Shows or hides the Library: every instrument, to try and to pick \
                         for a track."
                    }
                    Tab::Learn => {
                        "Shows or hides Learn: the lessons, by chapter, with how far you got \
                         in each."
                    }
                },
            ),
            Action::Arrange(layout) => Info::new(
                layout.title(),
                match layout {
                    Layout::Compose => {
                        "Arrange above the Piano roll, with Sound and the Mixer as tabs \
                         beside the Piano roll, and the Library and Learn on the right."
                    }
                    Layout::SoundDesign => "Sound above the Piano roll.",
                    Layout::Mix => "The Mixer above Arrange.",
                },
            ),
            Action::ResetLayout => {
                Info::new("Reset layout", "Puts the tabs back where they start.")
            }
            Action::SongExplanation => Info::new(
                "Song explanation",
                "Shows a demo song's sections, chords and track roles in Arrange, with a card \
                 about each section.",
            ),
            Action::ZoomIn => Info::new("Zoom in", "Makes everything larger.")
                .keys(Group::View, const { &[ctrl(Key::Plus), ctrl(Key::Equals)] }),
            Action::ZoomOut => Info::new("Zoom out", "Makes everything smaller.")
                .keys(Group::View, const { &[ctrl(Key::Minus)] }),
            Action::ActualSize => Info::new("Actual size", "Back to 100 %.")
                .keys(Group::View, const { &[ctrl(Key::Num0)] }),
            Action::ShortcutOverview => Info::new(
                "Shortcut overview",
                "Lists every keyboard shortcut, grouped, and the keys that play notes.",
            )
            .keys(Group::View, const { &[ctrl(Key::Slash)] }),
            Action::Tutorial => Info::new("Tutorial", "Opens the tutorial in your browser."),
            Action::SendFeedback => Info::new(
                "Send feedback…",
                "Writes a message to the app's developers, sent with the app's version and your \
                 system.",
            ),
            Action::About => Info::new("About", "The app's version and credits."),
            Action::AddTrack => Info::new(
                "Add track",
                "Adds a track with the Init sound, and selects it.",
            )
            .icon(ICON_ADD),
            Action::DeleteTrack => {
                Info::new("Delete track", "Deletes the selected track and its notes.")
            }
            Action::Mute => Info::new("Mute", "Silences the track."),
            Action::Solo => Info::new(
                "Solo",
                "While any track is soloed, only the soloed tracks play.",
            ),
            Action::Arm => Info::new(
                "Record arm",
                "Record puts what you play into this track; while it records, MIDI keyboards \
                 and the computer keyboard play it.",
            ),
            Action::Cut => Info::new(
                "Cut",
                "Copies the selected notes, then deletes them; or, if Arrange was used last, \
                 the selected bars, then empties them.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::X)] }),
            Action::Copy => Info::new(
                "Copy",
                "Copies the selected notes, or the bars selected in Arrange if it was used \
                 last, for Paste to put at the playhead.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::C)] }),
            Action::Paste => Info::new(
                "Paste",
                "Puts the notes copied last at the playhead, and selects them. In Arrange, \
                 puts the bars copied last at the playhead's bar.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::V)] }),
            Action::Duplicate => Info::new(
                "Duplicate",
                "Copies the selected notes, or the bars selected in Arrange if it was used \
                 last, to just after them, and selects the copies.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::D)] }),
            Action::Delete => Info::new(
                "Delete",
                "Deletes the selected notes, or else the note under the pointer; \
                 right-clicking a note deletes it too. If Arrange was used last, empties the \
                 bars selected there.",
            )
            .keys(
                Group::Edit,
                const { &[bare(Key::Delete), bare(Key::Backspace)] },
            ),
            Action::SelectAll => Info::new(
                "Select all",
                "Selects every note of the track in the Piano roll.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::A)] }),
            Action::Quantize => Info::new(
                "Quantize",
                "Moves the start of each selected note to the nearest snap step.",
            ),
            Action::TransposeUp => Info::new("Up a semitone", "Moves the selected notes up a key.")
                .keys(Group::Notes, const { &[bare(Key::ArrowUp)] }),
            Action::TransposeDown => {
                Info::new("Down a semitone", "Moves the selected notes down a key.")
                    .keys(Group::Notes, const { &[bare(Key::ArrowDown)] })
            }
            Action::OctaveUp => Info::new("Up an octave", "Moves the selected notes up 12 keys.")
                .keys(Group::Notes, const { &[ctrl(Key::ArrowUp)] }),
            Action::OctaveDown => {
                Info::new("Down an octave", "Moves the selected notes down 12 keys.")
                    .keys(Group::Notes, const { &[ctrl(Key::ArrowDown)] })
            }
            Action::NudgeEarlier => Info::new(
                "Nudge earlier",
                "Moves the selected notes a snap step earlier.",
            )
            .keys(Group::Notes, const { &[bare(Key::ArrowLeft)] }),
            Action::NudgeLater => {
                Info::new("Nudge later", "Moves the selected notes a snap step later.")
                    .keys(Group::Notes, const { &[bare(Key::ArrowRight)] })
            }
            Action::SelectTool => Info::new(
                "Select",
                "Click notes to select them, Shift-click to add more, or drag a box around \
                 them; drag selected notes to move them.",
            )
            .icon(ICON_ARROW_SELECTOR_TOOL)
            .keys(Group::Tools, const { &[bare(Key::Num1)] }),
            Action::DrawTool => Info::new(
                "Draw",
                "Click to add a note, or drag to draw one as long as you like; drag notes to \
                 move them.",
            )
            .icon(ICON_EDIT)
            .keys(Group::Tools, const { &[bare(Key::Num2)] }),
            Action::EraseTool => Info::new("Erase", "Click or drag over notes to erase them.")
                .icon(ICON_INK_ERASER)
                .keys(Group::Tools, const { &[bare(Key::Num3)] }),
            Action::SnapToScale => Info::new(
                "Snap to scale",
                "New notes, and notes you drag, land on the scale's nearest key; Alt ignores it.",
            ),
            Action::GhostNotes => Info::new(
                "Ghost notes",
                "Shows the other tracks' notes faintly behind this track's, so harmonies line \
                 up.",
            ),
            Action::ChordHelper => Info::new(
                "Chord helper",
                "Shows the row under the toolbar that names the selected notes' chord, turns \
                 it over, and offers the key's chords to hear and place.",
            ),
            Action::Hints => Info::new(
                "Hints",
                "Rings notes outside the song's key, and notes a semitone from another track's \
                 note on a strong beat. Hints point things out; they forbid nothing.",
            ),
            Action::NextInversion => Info::new(
                "Next inversion",
                "Turns the selected chord so its next note is lowest (C E G becomes E G C): \
                 the same chord, inverted.",
            )
            .keys(Group::Notes, const { &[ctrl_shift(Key::ArrowUp)] }),
            Action::PreviousInversion => Info::new(
                "Previous inversion",
                "Turns the selected chord so its previous note is lowest (C E G becomes G C \
                 E): the same chord, inverted.",
            )
            .keys(Group::Notes, const { &[ctrl_shift(Key::ArrowDown)] }),
            Action::PlaceChord => Info::new(
                "Place chord",
                "Places the chord picked in the Piano roll's chord strip at the playhead, in \
                 the selected track, from middle C up.",
            )
            .keys(Group::Notes, const { &[ctrl(Key::Enter)] }),
            Action::InsertBars => Info::new(
                "Insert bars",
                "Inserts as many empty bars as the Arrange selection covers, at its start, in \
                 every track; what follows moves on.",
            ),
            Action::DeleteBars => Info::new(
                "Delete bars",
                "Deletes the bars the Arrange selection covers, in every track; what follows \
                 moves back.",
            ),
            Action::AddTempoChange => Info::new(
                "Add tempo change",
                "Adds a tempo change at the playhead, on the snap, at the tempo already \
                 playing there; click its marker in the Time lane to set its tempo.",
            )
            .keys(Group::Edit, const { &[ctrl(Key::T)] }),
            Action::AddSignatureChange => Info::new(
                "Add time signature change",
                "Adds a time signature change at the bar line nearest the playhead, in the \
                 time signature already there; click its marker in the Time lane to set it.",
            )
            .keys(Group::Edit, const { &[ctrl_shift(Key::T)] }),
            Action::AddScaleChange => Info::new(
                "Add scale change",
                "Adds a scale change at the bar line nearest the playhead, in the scale already \
                 there; click its marker in the Time lane to set it.",
            )
            .keys(Group::Edit, const { &[ctrl_shift(Key::K)] }),
            Action::AddAutomationPoint => Info::new(
                "Add automation point",
                "Adds a point at the playhead, on the snap, to the selected track's automation \
                 lane, or to the Master row's once it is opened or used, at the value already \
                 playing there; drag it, or use its arrows, to set it.",
            )
            .keys(Group::Edit, const { &[ctrl_shift(Key::A)] }),
            Action::ZoomTimeIn => {
                Info::new("Zoom in time", "Shows less of the song, larger.").icon(ICON_ZOOM_IN)
            }
            Action::ZoomTimeOut => {
                Info::new("Zoom out time", "Shows more of the song, smaller.").icon(ICON_ZOOM_OUT)
            }
            Action::OpenInstrument => {
                Info::new("Open…", "Opens an instrument file into the selected track.")
                    .icon(ICON_FOLDER_OPEN)
            }
            Action::SaveInstrument => Info::new(
                "Save as…",
                "Saves the selected track's sound to an instrument file.",
            )
            .icon(ICON_SAVE_AS),
            Action::PickFromLibrary => Info::new(
                "Pick from Library",
                "Shows the Library, to try instruments and give this track another.",
            )
            .icon(ICON_LIBRARY_MUSIC),
            Action::AddKeyframe => {
                Info::new("Add keyframe", "Adds a sine-wave keyframe at the end.").icon(ICON_ADD)
            }
            Action::DuplicateKeyframe => {
                Info::new("Duplicate keyframe", "Copies this keyframe, next to it.")
                    .icon(ICON_CONTENT_COPY)
            }
            Action::DeleteKeyframe => {
                Info::new("Delete keyframe", "Deletes this keyframe.").icon(ICON_DELETE)
            }
            Action::Shape(shape) => match shape {
                WaveShape::Sine => Info::new(
                    "Sine",
                    "Makes this keyframe a sine wave: the fundamental alone.",
                ),
                WaveShape::Triangle => Info::new(
                    "Triangle",
                    "Makes this keyframe a triangle wave: odd harmonics, fading fast.",
                ),
                WaveShape::Saw => Info::new(
                    "Saw",
                    "Makes this keyframe a saw wave: every harmonic, bright.",
                ),
                WaveShape::Square => Info::new(
                    "Square",
                    "Makes this keyframe a square wave: odd harmonics, hollow.",
                ),
            },
            Action::ConvertToHarmonics => Info::new(
                "Harmonics",
                "Turns this keyframe into its harmonics 1 to 512, each a bar to set its level.",
            )
            .icon(ICON_BAR_CHART),
            Action::ConvertToCurve => Info::new(
                "Curve",
                "Turns this keyframe into a curve with few points, keeping its sound within \
                 0.5 dB.",
            )
            .icon(ICON_SHOW_CHART),
            Action::SplitAtKey => Info::new(
                "Split key",
                "Splits the zone in two at its middle key; the velocity layers over its keys \
                 split with it.",
            )
            .icon(ICON_VERTICAL_SPLIT),
            Action::SplitAtVelocity => Info::new(
                "Split velocity",
                "Splits the zone in two at the middle of the velocities it plays alone.",
            )
            .icon(ICON_HORIZONTAL_SPLIT),
            Action::Merge => Info::new("Merge", "Joins the zone with a neighbour you pick.")
                .icon(ICON_CELL_MERGE),
            Action::MergeLeft => Info::new(
                "Merge with the zone on the left",
                "Joins the zones' keys; this zone's sound plays across them.",
            ),
            Action::MergeRight => Info::new(
                "Merge with the zone on the right",
                "Joins the zones' keys; this zone's sound plays across them.",
            ),
            Action::MergeBelow => Info::new(
                "Merge with the softer zone",
                "Joins the zones' velocities; this zone's sound plays across them.",
            ),
            Action::MergeAbove => Info::new(
                "Merge with the louder zone",
                "Joins the zones' velocities; this zone's sound plays across them.",
            ),
            Action::CurveZoomIn => {
                Info::new("Zoom in on the curve", "Shows less of the curve, wider.")
                    .icon(ICON_ZOOM_IN)
            }
            Action::CurveZoomOut => Info::new(
                "Zoom out on the curve",
                "Shows more of the curve, narrower.",
            )
            .icon(ICON_ZOOM_OUT),
            Action::CurveFit => {
                Info::new("Fit", "Shows the whole curve again.").icon(ICON_FIT_SCREEN)
            }
            Action::DeletePartial => {
                Info::new("Delete partial", "Removes this overtone.").icon(ICON_DELETE)
            }
            Action::DeleteNoiseBand => {
                Info::new("Delete band", "Removes this noise band.").icon(ICON_DELETE)
            }
            Action::DeletePoint => Info::new("Delete point", "Removes this point."),
            Action::SustainHere => Info::new(
                "Sustain here",
                "While the key is held, the envelope waits at this point.",
            ),
            Action::LoopFromHere => Info::new(
                "Loop from here",
                "While the key is held, the envelope loops from this point to the loop's end.",
            ),
            Action::LoopToHere => Info::new(
                "Loop to here",
                "While the key is held, the envelope loops from the loop's start to this point.",
            ),
            Action::NoSustain => Info::new(
                "No sustain",
                "The envelope runs to its end, whether the key is held or not.",
            ),
            Action::Segment(kind) => match kind {
                InterpKind::Linear => Info::new("Linear", "A straight line to the next point."),
                InterpKind::Bezier => Info::new(
                    "Bezier",
                    "A curve to the next point, shaped by its two handles.",
                ),
                InterpKind::Hold => Info::new("Hold", "Stays level, then jumps at the next point."),
            },
            Action::FavouritesOnly => {
                Info::new("Favourites", "Lists only the instruments you starred.").icon(ICON_STAR)
            }
            Action::StopPreview => {
                Info::new("Stop", "Stops the instrument you are trying.").icon(ICON_STOP)
            }
            Action::UseInstrument => Info::new(
                "Use",
                "Gives the selected track its own copy of the instrument picked, as one step \
                 Undo takes back.",
            ),
        }
    }

    pub fn label(self) -> &'static str {
        self.info().label
    }

    pub fn keys(self) -> &'static [KeyboardShortcut] {
        self.info().keys
    }

    /// Whether a focused text field keeps the command's keys for itself, as Ctrl+Z
    /// takes back typing there and Ctrl+A selects its text.
    fn yields_to_text_fields(self) -> bool {
        matches!(
            self,
            Action::Undo
                | Action::Redo
                | Action::Cut
                | Action::Copy
                | Action::Paste
                | Action::SelectAll
                | Action::OctaveUp
                | Action::OctaveDown
                | Action::NextInversion
                | Action::PreviousInversion
        )
    }
}

/// Gives this frame's clipboard keys back to text that takes them, as egui's clipboard
/// events: all of them to a focused text field (`typing`), and Cut and Copy, which copy
/// it, to a label's selected text. eframe's clipboard shortcuts are off (see `main`) so
/// that the rest of the time the keys reach the window's Cut, Copy and Paste: left on,
/// eframe turns them into clipboard events, and Ctrl+V into nothing at all while the
/// system clipboard holds no text. egui can't read the clipboard, so a paste asks eframe
/// for its text, which comes a frame later.
pub fn give_clipboard_keys_to_text(ctx: &Context, typing: bool) {
    let selected = ctx.plugin::<LabelSelectionState>().lock().has_selection();
    if !typing && !selected {
        return;
    }
    let mut paste = false;
    ctx.input_mut(|input| {
        input.events.retain_mut(|event| {
            let &mut Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            match clipboard_command(key, modifiers) {
                Some(Action::Cut) => *event = Event::Cut,
                Some(Action::Copy) => *event = Event::Copy,
                Some(Action::Paste) if typing => {
                    paste = true;
                    return false;
                }
                _ => {}
            }
            true
        });
    });
    if paste {
        ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
    }
}

/// Which of Cut, Copy and Paste `key` with `modifiers` means to text, as egui-winit reads
/// the keys for egui (its `is_cut_command`, `is_copy_command` and `is_paste_command`):
/// Ctrl+X, Ctrl+C and Ctrl+V, a keyboard's own Cut, Copy and Paste keys, and on Windows
/// Shift+Delete, Ctrl+Insert and Shift+Insert.
fn clipboard_command(key: Key, modifiers: Modifiers) -> Option<Action> {
    let windows = cfg!(target_os = "windows");
    let ctrl = modifiers.command_only();
    match key {
        Key::Cut => Some(Action::Cut),
        Key::X if ctrl => Some(Action::Cut),
        Key::Delete if windows && modifiers.shift => Some(Action::Cut),
        Key::Copy => Some(Action::Copy),
        Key::C if ctrl => Some(Action::Copy),
        Key::Insert if windows && modifiers.ctrl => Some(Action::Copy),
        Key::Paste => Some(Action::Paste),
        Key::V if ctrl => Some(Action::Paste),
        Key::Insert if windows && modifiers.shift => Some(Action::Paste),
        _ => None,
    }
}

/// What has the keyboard's focus, which decides the keys the window's shortcuts leave to
/// it (MVP design §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// Nothing, or a canvas the window's shortcuts edit, such as the Piano roll's grid.
    Window,
    /// A control, such as a button or a knob: Space and Enter press it, and the arrows
    /// turn it or move the focus on.
    Control,
    /// A text field: it keeps every key without Ctrl, and some with it.
    Text,
}

/// The keys a focused control takes for itself.
const CONTROL_KEYS: [Key; 6] = [
    Key::Space,
    Key::Enter,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
];

/// Where a canvas that leaves the keys to the window notes its id while it has the focus.
const WINDOW_KEYS: &str = "keys to the window";

/// What has the keyboard's focus now.
pub fn focus(ctx: &Context) -> Focus {
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return Focus::Window;
    };
    if ctx.text_edit_focused() {
        Focus::Text
    } else if ctx.data(|d| d.get_temp::<Id>(Id::unique(WINDOW_KEYS))) == Some(focused) {
        Focus::Window
    } else {
        Focus::Control
    }
}

/// Leaves the keys to the window's shortcuts while `response`'s canvas has the focus, as
/// when nothing has: the arrows nudge and transpose notes rather than move the focus,
/// Space plays and letters play notes.
pub fn keys_to_window(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, crate::widgets::ARROWS));
        ui.data_mut(|d| d.insert_temp(Id::unique(WINDOW_KEYS), response.id));
    }
}

/// Takes this frame's presses of the shortcuts of `actions` from the input, so no widget
/// acts on them too, and adds the action of each to `pressed`. A key held down counts
/// once, however long it repeats. Shortcuts leave alone the keys `focus` takes: a text
/// field's typing, or a control's Space, Enter and arrows.
pub fn take_presses(ctx: &Context, actions: &[Action], focus: Focus, pressed: &mut Vec<Action>) {
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let Some(action) = pressed_action(actions, *key, *modifiers, focus) else {
                return true;
            };
            if !repeat {
                pressed.push(action);
            }
            false
        });
    });
}

/// The action of `actions` that `key` with `modifiers` runs. An exact match wins, so
/// Ctrl+Shift+S is Save as, not Save; failing that, extra Shift or Alt is allowed, as some
/// keyboards need Shift to type the + of Ctrl++. While typing, only Ctrl shortcuts that
/// a text field doesn't keep for itself act; while a control has the focus, only those
/// whose keys it doesn't take.
fn pressed_action(
    actions: &[Action],
    key: Key,
    modifiers: Modifiers,
    focus: Focus,
) -> Option<Action> {
    let shortcuts = || {
        actions
            .iter()
            .flat_map(|&action| action.keys().iter().map(move |keys| (action, keys)))
            .filter(|&(action, keys)| {
                let ctrl = keys.modifiers.command;
                let free = match focus {
                    Focus::Window => true,
                    Focus::Control => ctrl || !CONTROL_KEYS.contains(&keys.logical_key),
                    Focus::Text => ctrl && !action.yields_to_text_fields(),
                };
                keys.logical_key == key && free
            })
    };
    shortcuts()
        .find(|(_, keys)| modifiers.matches_exact(keys.modifiers))
        .or_else(|| shortcuts().find(|(_, keys)| modifiers.matches_logically(keys.modifiers)))
        .map(|(action, _)| action)
}

/// A shortcut as tooltips, menus and the shortcut overview show it: egui's words for it,
/// with the key as its symbol where it has one ("Ctrl+[" rather than "Ctrl+OpenBracket",
/// "↑" rather than "Up").
pub fn keys_text(ctx: &Context, keys: &KeyboardShortcut) -> String {
    let key = keys.logical_key;
    let symbol = match key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        _ => key.symbol_or_name(),
    };
    let text = ctx.format_shortcut(keys);
    // egui ends it with the key's name, or on a Mac its symbol.
    [key.name(), key.symbol_or_name()]
        .iter()
        .find_map(|written| text.strip_suffix(written))
        .map_or_else(|| text.clone(), |rest| format!("{rest}{symbol}"))
}

/// Adds `action`'s tooltip to `response` (MVP design §2.3): its label and first shortcut,
/// then its help, or, while it can't run, why not. A guided tour's step pointing at the
/// command finds its control here, and scrolls it into view.
pub fn tooltip(response: Response, action: Action, availability: Availability) -> Response {
    let target = crate::tours::Target::Action(action);
    if crate::tours::report(&response.ctx, target, response.rect, response.interact_rect) {
        response.scroll_to_me(Some(Align::Center));
    }
    let info = action.info();
    tooltips(
        response,
        info.label,
        info.keys.first(),
        info.help,
        availability,
    )
}

/// Adds a tooltip to a control that isn't a command, such as a slider: `label`, then
/// `help`, or, while the control is disabled, why.
pub fn describe(
    response: Response,
    label: &str,
    help: &str,
    availability: Availability,
) -> Response {
    tooltips(response, label, None, help, availability)
}

fn tooltips(
    response: Response,
    label: &str,
    keys: Option<&KeyboardShortcut>,
    help: &str,
    availability: Availability,
) -> Response {
    match availability {
        Ok(()) => response.on_hover_ui(|ui| tip(ui, label, keys, help, false)),
        Err(why) => response.on_disabled_hover_ui(|ui| tip(ui, label, keys, why, true)),
    }
}

/// A tooltip's contents (as in the mockups): the label, with the keys in a chip, over a
/// line of help or, in the text colour, of why the control can't be used now.
fn tip(ui: &mut Ui, label: &str, keys: Option<&KeyboardShortcut>, line: &str, why_not: bool) {
    let palette = theme::palette(ui.visuals());
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(palette.text));
        if let Some(keys) = keys {
            let keys = keys_text(ui.ctx(), keys);
            Frame::new()
                .fill(palette.raised)
                .corner_radius(theme::CHIP_RADIUS)
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(keys)
                            .font(theme::number_font())
                            .color(palette.muted),
                    );
                });
        }
    });
    let colour = if why_not { palette.text } else { palette.muted };
    ui.label(RichText::new(line).size(theme::SMALL_SIZE).color(colour));
}

/// A text button for `action`, disabled while it can't run. True when clicked.
pub fn button(ui: &mut Ui, action: Action, availability: Availability) -> bool {
    let response = ui.add_enabled(availability.is_ok(), Button::new(action.label()));
    tooltip(response, action, availability).clicked()
}

/// A text button for `action` that switches something on or off: raised while off, and
/// the accent, softly, while on, as an [`IconButton::toggle`] is. Disabled while it can't
/// run. True when clicked.
pub fn toggle_button(ui: &mut Ui, action: Action, on: bool, availability: Availability) -> bool {
    let palette = theme::palette(ui.visuals());
    let label = action.label();
    let button = if on {
        Button::new(label).fill(theme::mix(palette.panel, palette.accent, theme::ON_ACCENT))
    } else {
        Button::new(label)
    };
    let enabled = availability.is_ok();
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, label));
    tooltip(response, action, availability).clicked()
}

/// A menu entry for `action`, with its first shortcut, disabled while it can't run. Its
/// label alone names it: egui would add the shortcut. True when clicked.
pub fn menu_item(ui: &mut Ui, action: Action, availability: Availability) -> bool {
    named_menu_item(ui, action, action.label(), availability)
}

/// A menu entry for `action` that says more than its label, as "Undo Add track" does.
pub fn named_menu_item(
    ui: &mut Ui,
    action: Action,
    label: &str,
    availability: Availability,
) -> bool {
    let mut button = Button::new(label);
    if let Some(keys) = action.keys().first() {
        button = button.shortcut_text(keys_text(ui.ctx(), keys));
    }
    let enabled = availability.is_ok();
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    tooltip(response, action, availability).clicked()
}

/// A menu entry ticked while `on`, such as a tab in the View menu. True when clicked.
pub fn check_item(ui: &mut Ui, action: Action, on: bool) -> bool {
    let mut on = on;
    tooltip(ui.checkbox(&mut on, action.label()), action, Ok(())).clicked()
}

/// A menu entry chosen among others while `selected`, such as a segment's kind. True when
/// clicked.
pub fn radio_item(ui: &mut Ui, action: Action, selected: bool) -> bool {
    tooltip(ui.radio(selected, action.label()), action, Ok(())).clicked()
}

/// How an icon button looks (MVP design §2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// Raised from the panel.
    Plain,
    /// Switched on: the accent, softly.
    On,
    /// The main command: filled with the accent.
    Main,
}

/// A toolbar button showing a command's icon. The command's label names it for screen
/// readers and tests, and its tooltip explains it.
pub struct IconButton {
    action: Action,
    icon: MaterialIcon,
    look: Look,
    /// For a button that switches something on or off: whether it is on.
    on: Option<bool>,
    /// The colour it takes in place of the accent.
    colour: Option<Color32>,
}

impl IconButton {
    /// A plain button with `action`'s icon.
    pub fn new(action: Action) -> Self {
        let icon = action
            .info()
            .icon
            .expect("an icon button's command has an icon");
        Self {
            action,
            icon,
            look: Look::Plain,
            on: None,
            colour: None,
        }
    }

    /// Shows `icon` instead of the command's own, as Play turns to Stop while playing.
    pub fn icon(mut self, icon: MaterialIcon) -> Self {
        self.icon = icon;
        self
    }

    /// The window's main command: filled with the accent.
    pub fn main(mut self) -> Self {
        self.look = Look::Main;
        self
    }

    /// A button that switches something on or off; a plain one takes the accent, softly,
    /// while on.
    pub fn toggle(mut self, on: bool) -> Self {
        self.on = Some(on);
        if on && self.look == Look::Plain {
            self.look = Look::On;
        }
        self
    }

    /// A button in its own `colour` rather than the accent: its icon while off, filling it
    /// while on, as Record's red.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    /// Shows the button, disabled while the command can't run. True when clicked.
    pub fn show(self, ui: &mut Ui, availability: Availability) -> bool {
        let palette = theme::palette(ui.visuals());
        let (fill, colour) = match (self.look, self.colour) {
            (Look::Plain, None) => (None, palette.text),
            (Look::Plain, Some(colour)) => (None, colour),
            (Look::On, None) => (
                Some(theme::mix(palette.panel, palette.accent, theme::ON_ACCENT)),
                palette.accent,
            ),
            (Look::On, Some(colour)) => (Some(colour), theme::text_on(colour)),
            (Look::Main, _) => (Some(palette.accent), theme::text_on(palette.accent)),
        };
        let glyph = RichText::new(self.icon.codepoint)
            .font(FontId::new(
                theme::TOOLBAR_ICON_SIZE,
                self.icon.font_family(),
            ))
            .color(colour);
        let mut button = Button::new(glyph)
            .min_size(vec2(30.0, theme::CONTROL_HEIGHT + 4.0))
            .corner_radius(theme::CONTROL_RADIUS);
        if let Some(fill) = fill {
            button = button.fill(fill);
        }
        let enabled = availability.is_ok();
        let response = ui.add_enabled(enabled, button);
        let label = self.action.label();
        response.widget_info(|| match self.on {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, label),
            None => WidgetInfo::labeled(Role::Button, enabled, label),
        });
        tooltip(response, self.action, availability).clicked()
    }
}

/// Where this frame's status-bar hint is kept.
fn hint_id() -> Id {
    Id::unique("status bar hint")
}

/// Shows `hint`, how to use a canvas such as the Piano roll, in the status bar while
/// `response`'s canvas is hovered or dragged. Canvases get this rather than a tooltip,
/// which would cover the work.
pub fn status_hint(response: &Response, hint: &'static str) {
    if response.hovered() || response.dragged() {
        response.ctx.data_mut(|d| d.insert_temp(hint_id(), hint));
    }
}

/// The hint a canvas gave during the last frame, for the status bar to show; clears it
/// for this frame's.
pub fn take_status_hint(ctx: &Context) -> Option<&'static str> {
    ctx.data_mut(|d| d.remove_temp(hint_id()))
}

/// The hint a canvas has given during this frame so far.
pub fn status_hint_now(ctx: &Context) -> Option<&'static str> {
    ctx.data(|d| d.get_temp(hint_id()))
}

/// Rests the pointer on the control named `label`, long enough for its tooltip to show.
/// The pointer comes from elsewhere: egui shows no tooltip for a click.
#[cfg(test)]
pub fn rest_on<State>(h: &mut egui_kittest::Harness<'_, State>, label: &str) {
    use egui_kittest::kittest::Queryable;
    h.hover_at(eframe::egui::Pos2::ZERO);
    h.step();
    h.get_by_label(label).hover();
    // Long enough for the tooltip delay at a harness's quarter- or sixtieth-second steps.
    h.run_steps(40);
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;

    use super::*;
    use crate::keyboard;

    /// Every shortcut in the registry, with its command.
    fn shortcuts() -> impl Iterator<Item = (Action, KeyboardShortcut)> {
        Action::ALL
            .iter()
            .flat_map(|&action| action.keys().iter().map(move |&keys| (action, keys)))
    }

    #[test]
    fn every_command_has_a_label_and_a_help_line() {
        for action in Action::ALL {
            let info = action.info();
            assert!(!info.label.is_empty(), "{action:?}");
            assert!(info.help.ends_with('.'), "{action:?}: {}", info.help);
        }
    }

    #[test]
    fn no_two_commands_share_a_shortcut() {
        for (i, (a, keys)) in shortcuts().enumerate() {
            for (b, other) in shortcuts().skip(i + 1) {
                assert_ne!(keys, other, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn shortcuts_read_with_the_keys_own_symbols() {
        let ctx = Context::default();
        let text = |keys| keys_text(&ctx, &keys);
        assert_eq!(text(ctrl(Key::OpenBracket)), "Ctrl+[");
        assert_eq!(text(ctrl(Key::Slash)), "Ctrl+/");
        assert_eq!(text(ctrl(Key::ArrowUp)), "Ctrl+↑");
        assert_eq!(text(bare(Key::ArrowLeft)), "←");
        assert_eq!(text(ctrl_shift(Key::Z)), "Ctrl+Shift+Z");
        assert_eq!(text(bare(Key::Delete)), "Delete");
    }

    #[test]
    fn no_shortcut_without_ctrl_or_alt_takes_a_key_of_the_computer_keyboard_piano() {
        for (action, keys) in shortcuts() {
            let m = keys.modifiers;
            if !(m.command || m.ctrl || m.alt) {
                assert!(!keyboard::takes(keys.logical_key), "{action:?}");
            }
        }
    }

    /// A harness that gathers the presses of `actions`, with the focus its state says.
    fn presses(actions: &'static [Action]) -> Harness<'static, (Focus, Vec<Action>)> {
        Harness::new_ui_state(
            move |ui, (focus, pressed): &mut (Focus, Vec<Action>)| {
                take_presses(ui.ctx(), actions, *focus, pressed);
            },
            (Focus::Window, Vec::new()),
        )
    }

    fn key(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn holding_a_shortcut_runs_its_command_once() {
        let mut h = presses(&[Action::PlayStop]);
        // Pressed, then the key repeats twice while held, then released.
        for pressed in [true, true, true, false] {
            h.event(key(Key::Space, Modifiers::NONE, pressed));
            h.run();
        }
        assert_eq!(h.state().1, [Action::PlayStop]);
        h.event(key(Key::Space, Modifiers::NONE, true));
        h.run();
        assert_eq!(h.state().1, [Action::PlayStop; 2]);
    }

    #[test]
    fn the_most_exact_shortcut_wins() {
        let mut h = presses(&[Action::Save, Action::SaveAs, Action::ZoomIn]);
        let ctrl_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        for (pressed_key, modifiers) in [
            (Key::S, ctrl_shift),
            (Key::S, Modifiers::COMMAND),
            // Ctrl++ as typed on a keyboard where + needs Shift.
            (Key::Plus, ctrl_shift),
        ] {
            h.event(key(pressed_key, modifiers, true));
            h.event(key(pressed_key, modifiers, false));
            h.run();
        }
        assert_eq!(h.state().1, [Action::SaveAs, Action::Save, Action::ZoomIn]);
    }

    /// The commands of a few keys pressed with `focus`.
    fn pressed_with(focus: Focus) -> Vec<Action> {
        let mut h = presses(&[
            Action::PlayStop,
            Action::Loop,
            Action::Undo,
            Action::SelectAll,
            Action::Copy,
            Action::NudgeLater,
            Action::OctaveUp,
            Action::Duplicate,
            Action::Delete,
        ]);
        h.state_mut().0 = focus;
        for (pressed_key, modifiers) in [
            (Key::Space, Modifiers::NONE),
            (Key::L, Modifiers::COMMAND),
            (Key::Z, Modifiers::COMMAND),
            (Key::A, Modifiers::COMMAND),
            (Key::C, Modifiers::COMMAND),
            (Key::ArrowRight, Modifiers::NONE),
            (Key::ArrowUp, Modifiers::COMMAND),
            (Key::D, Modifiers::COMMAND),
            (Key::Delete, Modifiers::NONE),
        ] {
            h.event(key(pressed_key, modifiers, true));
            h.event(key(pressed_key, modifiers, false));
            h.run();
        }
        h.state().1.clone()
    }

    #[test]
    fn while_typing_only_ctrl_shortcuts_the_text_field_doesnt_keep_act() {
        // The text field takes back the typing, selects and copies its text, and moves
        // its cursor.
        assert_eq!(pressed_with(Focus::Text), [Action::Loop, Action::Duplicate]);
    }

    #[test]
    fn a_focused_control_keeps_space_and_the_arrows_and_the_other_shortcuts_act() {
        assert_eq!(
            pressed_with(Focus::Control),
            [
                Action::Loop,
                Action::Undo,
                Action::SelectAll,
                Action::Copy,
                Action::OctaveUp,
                Action::Duplicate,
                Action::Delete
            ]
        );
    }
}
