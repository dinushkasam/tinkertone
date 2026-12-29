//! The app: owns the project and the audio connection, and lays out the window.

use std::borrow::Cow;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Color32, FontId, RichText, Role, Stroke, TextFormat, WidgetInfo};
use egui_dock::{DockArea, DockState, TabViewer};
use synth_core::automation::Param;
use synth_core::engine::{MidiEvent, PREVIEW_SLOT, Played, PreviewMix};
use synth_core::instrument::{BakedInstrument, DEFAULT_MAX_RATE, Instrument, InstrumentBaker};
use synth_core::loudness::FullPlay;
use synth_core::meter::SignatureChange;
use synth_core::song::{Event, GAIN_DB_RANGE, NEW_NOTE_VEL, Note, Project, Track, moved_place};
use synth_core::tempo::TempoChange;

use crate::actions::{self, Action, Availability, INSTRUMENT_DIALOG_OPEN, IconButton, RECORDING};
use crate::assist::{self, Assist};
use crate::audio::{Audio, Output};
use crate::bake_worker::{BakeWorker, SentBakes};
use crate::crash::{self, CrashSheet};
use crate::dock::{self, Layout, Tab};
use crate::explain::Explanation;
use crate::feedback::FeedbackSheet;
use crate::file_menu::{self, FileMenu};
use crate::hints::{self, NoteHint};
use crate::history::{self, History};
use crate::keyboard::{self, KeyboardPiano, NoteEvent, NoteHolds};
use crate::lessons;
use crate::library::{self, Library, Situation};
use crate::midi::{self, Midi};
use crate::mixer::{Levels, Mixer};
use crate::report::Reports;
use crate::settings::{self, Settings, SettingsWindow};
use crate::shortcuts;
use crate::sound::{Change, LfoLanes, Owner, SoundView};
use crate::start::{self, StartScreen};
use crate::theme::{self, Look};
use crate::tours::{self, Course, Heard, Seen, Spot, TOURS, Tours};
use crate::tracks::{TrackList, name_stand_in};
use crate::transport::{Playback, Snap, Transport, position_text};
use crate::update::{self, Store, UpdateCheck};
use crate::widgets::arrange::{Arrange, ArrangeView, RangeClip};
use crate::widgets::automation::{FocusedPoint, Target};
use crate::widgets::drum_grid::{self, DrumGrid};
use crate::widgets::meter::Meter;
use crate::widgets::piano_roll::{self, PianoRoll, RollView, Tool};
use crate::widgets::timeline::RulerOutput;
use crate::widgets::{self, focus_ring, keep_together};

/// Velocity of notes played from the computer keyboard and the key strip; the Sound view's
/// audition strip plays as near to it as the zone being edited allows.
pub(crate) const AUDITION_VELOCITY: f32 = 0.8;

/// How soon the next frame looks for bakes from the bake worker, while any are on their
/// way: about a frame at 60 Hz.
const BAKE_POLL: Duration = Duration::from_millis(16);

/// The window's size when it first opens: tall enough that a beginner's Piano roll, under
/// its chord helper, shows an octave in the Compose layout.
pub const DEFAULT_WINDOW: egui::Vec2 = egui::Vec2::new(1100.0, 760.0);

/// The chord helper plays its chords, and Place chord places them, from here up.
const MIDDLE_C: u8 = 60;

/// The Piano roll's view and the snap as a lesson found them (see `App::lesson_ended`).
#[derive(Clone, Debug)]
struct BeforeLesson {
    left: f64,
    top: f32,
    zoom: f32,
    note_len: u32,
    snap: Snap,
    /// With a lesson that starts with the Draw tool (`Lesson::draws`): the tool before it.
    tool: Option<Tool>,
    /// With a lesson whose chapter arranges the dock (`Lesson::layout`): the dock before
    /// it, and how the lesson arranged it, to tell whether you rearranged it since.
    dock: Option<(DockState<Tab>, dock::Arrangement)>,
}

/// How many of the song's latest revisions [`Revisions`] keeps.
const KEPT_REVISIONS: usize = 16;

/// The song's revisions (`Command::Revision`): what it sounds like, numbered from 1
/// (`engine::UNSETTLED` is none), so a full play counts for the lessons only if it played
/// all of the song as it is now. The song back as one of the latest was, by Undo or by
/// hand, is that revision again: it sounds the same.
#[derive(Default)]
struct Revisions {
    /// The latest, newest last, each with the song as it was.
    latest: VecDeque<(u64, Project)>,
    /// The last revision numbered.
    last: u64,
}

impl Revisions {
    /// The revision of `song`, numbered afresh if it isn't one of the latest.
    fn of(&mut self, song: &Project) -> u64 {
        if let Some((revision, _)) = self.latest.back().filter(|(_, s)| s == song) {
            return *revision;
        }
        let entry = match self.latest.iter().position(|(_, s)| s == song) {
            Some(i) => self.latest.remove(i).expect("found"),
            None => {
                self.last += 1;
                if self.latest.len() == KEPT_REVISIONS {
                    self.latest.pop_front();
                }
                (self.last, song.clone())
            }
        };
        let revision = entry.0;
        self.latest.push_back(entry);
        revision
    }
}

/// What plays from the engine's preview slot, one at a time: each stops, and shows as
/// playing, only its own sound, so a newer one isn't cut off or shown as another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Previewer {
    /// An instrument tried in the Library.
    Library,
    /// A lesson's Listen example.
    Listen,
    /// A chord of the chord helper's strip.
    Chord,
    /// A drum of the Drum grid.
    Drum,
}

/// The commands the window runs from their shortcuts, wherever the pointer is: every
/// command in the registry with a shortcut.
static SHORTCUTS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    (Action::ALL.iter().copied())
        .filter(|action| !action.keys().is_empty())
        .collect()
});

/// Where Help → Tutorial goes.
const TUTORIAL_URL: &str = "https://github.com/dinushkasam/tinkertone/blob/main/docs/tutorial.md";

/// Opens an audio output: [`Audio::start`], or in tests, none or an offline one.
pub type StartAudio = fn(&Output) -> Result<Audio, String>;

pub struct App {
    audio: Result<Audio, String>,
    start_audio: StartAudio,
    settings: Settings,
    settings_window: SettingsWindow,
    /// The look last applied to egui's styles.
    look: Option<Look>,
    piano: KeyboardPiano,
    /// Bakes edits at once, for sample rates up to the output's (at least 96 kHz).
    baker: InstrumentBaker,
    /// Bakes what loading brings in, sharing the baker's cache (MVP design §4.2).
    bakes: BakeWorker,
    /// The last bake sent for each instrument a track holds, for a new output.
    sent: SentBakes,
    project: Project,
    files: FileMenu,
    /// The track the Sound view and the piano roll show, and auditions play.
    selected: usize,
    tracks: TrackList,
    master_meter: Meter,
    mixer: Mixer,
    editor: SoundView,
    transport: Transport,
    roll: RollView,
    /// Note events of the current frame; kept to reuse the allocation.
    notes: Vec<NoteEvent>,
    /// The Sound view's audition strip's note events of the current frame, and the
    /// velocity they play at: the zone being edited's.
    zone_notes: Vec<NoteEvent>,
    zone_velocity: f32,
    /// Whether the Sound view's frame was part of a gesture (the wheel turning a noise
    /// band's Q), for the undo history.
    sound_gesture: bool,
    /// The widget with the keyboard's focus at the end of the last frame: arrows turning a
    /// knob or fader are one step until the focus moves on.
    focused: Option<egui::Id>,
    /// Which audition notes the computer keyboard and the key strips hold.
    holds: NoteHolds,
    /// The views' tabs and how they are arranged (MVP design §2.1).
    dock: DockState<Tab>,
    /// Shortcut presses of the current frame; kept to reuse the allocation.
    pressed: Vec<Action>,
    /// Whether the About window is open.
    about: bool,
    /// Whether the shortcut overview is open.
    shortcuts: bool,
    /// Undo and redo (MVP design §2.13).
    history: History,
    /// The notes copied last, where they were.
    clipboard: Vec<Note>,
    /// What Arrange shows, and its range.
    arrange: ArrangeView,
    /// Whether a demo song's explanation shows in Arrange (View → Song explanation); each
    /// song opened shows it again.
    show_explanation: bool,
    /// The range copied last in Arrange.
    range_clip: Option<RangeClip>,
    /// Where Cut, Copy, Paste, Duplicate and Delete act: the view used last.
    edit_target: EditTarget,
    /// A tab to bring forward once the dock has drawn; the dock is set aside meanwhile.
    reveal: Option<Tab>,
    /// MIDI keyboards (MVP design §4.5).
    midi: Midi,
    /// The recording under way, if any (MVP design §4.5).
    take: Option<Take>,
    /// The instruments to pick from (MVP design §2.11).
    library: Library,
    /// The instrument previewed last and its bake, for trying it again, and using it, at
    /// once.
    preview_bake: Option<(Arc<Instrument>, Arc<BakedInstrument>)>,
    /// Who played what the engine's preview slot plays, or played last: each one stops,
    /// and shows as playing, only its own sound.
    previewer: Option<Previewer>,
    /// The Piano roll's view, its new notes' length and the snap as they were before the
    /// lesson under way set its own (`lessons::View`), put back as it ends.
    before_lesson: Option<BeforeLesson>,
    /// The layout a lesson just started wants, for the dock once it is drawn.
    lesson_layout: Option<Layout>,
    /// The start screen (MVP design §2.12), shown at launch.
    start: StartScreen,
    /// The guided tours (MVP design §2.12) and the lessons (beta design §6.2).
    tours: Tours,
    /// The notes played lately from the computer keyboard, the key strips and MIDI
    /// keyboards, with how many so far, then times Play started the song: what the tours
    /// and lessons see done.
    heard: Heard,
    plays: u64,
    /// The song's revisions, what it sounds like numbered, so a full play counts for the
    /// lessons only if it played all of the song as it is now.
    revisions: Revisions,
    /// Instruments saved into My instruments so far, and the one saved last, as the
    /// Library reads it back: all the lessons' checks read.
    saves: u64,
    saved: Option<Arc<Instrument>>,
    /// Whether a newer version is out (beta design §5.3).
    update: UpdateCheck,
    /// The store this build is made for, if any: Settings and About say so.
    store: Option<Store>,
    /// Where feedback and crash reports go (beta design §5.2), Help → Send feedback…, and
    /// the launch's question about the crash reports written since the last.
    reports: Reports,
    feedback: FeedbackSheet,
    crash_sheet: CrashSheet,
}

/// The view whose selection the Edit commands act on: the one used last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditTarget {
    /// The Piano roll's selected notes.
    Notes,
    /// Arrange's range.
    Range,
}

/// A recording under way: the notes the engine has returned so far.
#[derive(Default)]
struct Take {
    played: Vec<Played>,
    /// Stop was sent: once the engine says it isn't recording, every note is in.
    stopping: bool,
}

impl App {
    /// The app, with the settings, the dock's layout, the recent songs, the export format
    /// and the Library's favourites as they were when `storage` was last saved (or as
    /// new), playing through the output the settings chose, opened with `start_audio`,
    /// and from the MIDI keyboards `ports` finds. `data` is the app's data folder, where
    /// the song is autosaved and My instruments live (none: neither).
    pub fn new(
        start_audio: StartAudio,
        ports: midi::Ports,
        storage: Option<&dyn eframe::Storage>,
        data: Option<PathBuf>,
    ) -> Self {
        let project = Project::default();
        let history = History::new(&project);
        let recent = storage
            .and_then(|storage| eframe::get_value(storage, file_menu::STORAGE_KEY))
            .unwrap_or_default();
        let settings: Settings = storage
            .and_then(|storage| eframe::get_value(storage, settings::STORAGE_KEY))
            .unwrap_or_default();
        let favourites: BTreeSet<String> = storage
            .and_then(|storage| eframe::get_value(storage, library::STORAGE_KEY))
            .unwrap_or_default();
        let progress = storage
            .and_then(|storage| eframe::get_value(storage, tours::STORAGE_KEY))
            .unwrap_or_default();
        let lesson_progress = storage
            .and_then(|storage| eframe::get_value(storage, lessons::STORAGE_KEY))
            .unwrap_or_default();
        let library = Library::new(favourites, data.as_deref());
        let reports = Reports::new(data.as_deref());
        // Asked about at once, unless Send crash reports says to send them without asking.
        let crashes = if settings.send_crash_reports {
            Vec::new()
        } else {
            crash::pending(reports.crashes.as_deref())
        };
        let editor = SoundView::new(library.folder().map(Path::to_path_buf));
        let baker = InstrumentBaker::new();
        let mut app = Self {
            audio: start_audio(&settings.output),
            start_audio,
            settings,
            settings_window: SettingsWindow::default(),
            look: None,
            piano: KeyboardPiano::default(),
            bakes: BakeWorker::start(baker.sharing_cache()),
            baker,
            sent: SentBakes::default(),
            files: FileMenu::new(&project, recent, data),
            project,
            selected: 0,
            tracks: TrackList::default(),
            master_meter: Meter::default(),
            mixer: Mixer::default(),
            editor,
            transport: Transport::default(),
            roll: RollView::default(),
            notes: Vec::new(),
            zone_notes: Vec::new(),
            zone_velocity: AUDITION_VELOCITY,
            sound_gesture: false,
            focused: None,
            holds: NoteHolds::default(),
            dock: storage
                .and_then(|storage| eframe::get_value(storage, dock::STORAGE_KEY))
                .map(dock::deduplicated)
                .unwrap_or_else(|| dock::DEFAULT.dock()),
            pressed: Vec::new(),
            about: false,
            shortcuts: false,
            history,
            clipboard: Vec::new(),
            arrange: ArrangeView::default(),
            show_explanation: true,
            range_clip: None,
            edit_target: EditTarget::Notes,
            reveal: None,
            midi: Midi::new(ports),
            take: None,
            library,
            preview_bake: None,
            previewer: None,
            before_lesson: None,
            lesson_layout: None,
            start: StartScreen::new(),
            tours: Tours::new(progress, lesson_progress, lessons::lessons()),
            heard: Heard::default(),
            plays: 0,
            revisions: Revisions::default(),
            saves: 0,
            saved: None,
            update: UpdateCheck::default(),
            store: update::STORE,
            reports,
            feedback: FeedbackSheet::default(),
            crash_sheet: CrashSheet::new(crashes),
        };
        if let Some(format) = storage.and_then(|s| eframe::get_value(s, file_menu::FORMAT_KEY)) {
            app.files.set_format(format);
        }
        app.connect_midi();
        app.apply_assist();
        app.send_everything();
        app
    }

    /// MIDI keyboards play into the engine of the audio output opened last.
    fn connect_midi(&mut self) {
        let queue = self.audio.as_mut().ok().and_then(Audio::take_midi_queue);
        self.midi.set_queue(queue);
    }

    fn sample_rate(&self) -> f32 {
        self.audio.as_ref().map_or(0, |a| a.sample_rate) as f32
    }

    /// Whether the engine was playing after its last buffer.
    fn playing(&self) -> bool {
        self.audio.as_ref().is_ok_and(|a| a.shared.is_playing())
    }

    /// The last full play's loudness and the limiter's largest reduction during it, as
    /// the Master strip shows it.
    #[cfg(test)]
    fn last_play(&self) -> Option<FullPlay> {
        self.audio.as_ref().ok().and_then(|a| a.loudness.last())
    }

    /// The last full play, if it played all of the song as it is now: what the lessons
    /// measure by, so a change needs another play (v0.3 design §8).
    fn current_play(&mut self) -> Option<FullPlay> {
        let revision = self.revisions.of(&self.project);
        self.audio.as_ref().ok()?.loudness.last_of(revision)
    }

    /// Tells the engine the song's revision once it has all of its sound: everything
    /// sent, each track with notes holding the bake of its instrument as it is now.
    fn tell_revision(&mut self) {
        let revision = self.revisions.of(&self.project);
        let baked = (self.project.tracks().iter())
            .filter(|track| !track.notes().is_empty())
            .all(|track| self.sent.get(&track.instrument).is_some());
        if let Ok(audio) = &mut self.audio
            && baked
            && audio.told() != Some(revision)
        {
            audio.set_revision(revision);
        }
    }

    /// The fastest sample rate bakes serve: the output's, and at least 96 kHz, so a slower
    /// output and the 48 kHz export play the same tables (MVP design §2.14).
    fn max_rate(&self) -> f32 {
        DEFAULT_MAX_RATE.max(self.sample_rate())
    }

    /// Every instrument, baked in the background, then the song, the loop, the mix, the
    /// returns and the master: for a song loaded. Each track keeps its sound until its
    /// bake arrives.
    fn send_everything(&mut self) {
        self.baker.set_max_rate(self.max_rate());
        // Bakes for the tracks there were are no longer wanted.
        self.forget_unheld();
        for track in 0..self.project.tracks().len() {
            self.queue_instrument(track);
        }
        self.send_arrangement();
    }

    /// Every instrument, baked at once, then the song, the loop, the mix, the returns and
    /// the master: for an edit that changes the set of tracks.
    fn resend_tracks(&mut self) {
        for track in 0..self.project.tracks().len() {
            self.send_instrument(track);
        }
        self.send_arrangement();
    }

    /// The song, the loop, the mix, the returns and the master.
    fn send_arrangement(&mut self) {
        self.send_song_with(false, true);
        self.send_returns();
        self.send_master();
    }

    /// Opens the output the settings chose in place of the current one (closed first,
    /// as a device may not open twice), and sends it everything. The playhead stays where
    /// it was, and a song that was playing plays on.
    fn restart_audio(&mut self) {
        let old = std::mem::replace(&mut self.audio, Err("restarting".to_owned()));
        // Read once the old stream is closed: a buffer in progress could still move it.
        let (playing, seconds) = match old {
            Ok(mut audio) => {
                // A recording ends with the stream, keeping the notes returned so far.
                if let Some(take) = &mut self.take {
                    take.played.extend(audio.played());
                    take.stopping = true;
                }
                let (shared, rate) = (Arc::clone(&audio.shared), audio.sample_rate);
                drop(audio);
                let seconds = shared.playhead() as f64 / f64::from(rate);
                (shared.is_playing(), seconds)
            }
            Err(_) => (false, 0.0),
        };
        self.audio = (self.start_audio)(&self.settings.output);
        self.mixer.output_changed();
        // The new output's preview slot is empty, and its rate may want another bake.
        self.preview_bake = None;
        self.connect_midi();
        self.resend_instruments();
        self.send_arrangement();
        if let Ok(audio) = &mut self.audio {
            audio.seek((seconds * f64::from(audio.sample_rate)).round() as u64);
            if playing {
                audio.play();
            }
        }
    }

    /// Every instrument, for a new output: each track's last bake at once, so a song plays
    /// on without a gap. If the output needs another maximum rate, every instrument is
    /// also baked again in the background, and the new bakes replace the old ones as they
    /// arrive; meanwhile voices keep to the levels the old bakes have. A track with no bake
    /// yet, nor one on its way, is baked in the background.
    fn resend_instruments(&mut self) {
        let rate = self.max_rate();
        let rebake = rate != self.baker.max_rate();
        self.baker.set_max_rate(rate);
        if rebake {
            // The bakes on their way serve the old rate.
            self.bakes.skip(|_| true);
        }
        for track in 0..self.project.tracks().len() {
            let instrument = Arc::clone(&self.project.tracks()[track].instrument);
            let sent = self.sent.get(&instrument).cloned();
            if let (Some(baked), Ok(audio)) = (&sent, &mut self.audio) {
                audio.set_instrument(track, Arc::clone(baked));
            }
            if (rebake || sent.is_none()) && !self.bakes.waiting_for(&instrument) {
                self.queue_instrument(track);
            }
        }
    }

    /// Bakes track `track`'s instrument at once, as edits do, and hands it to the engine,
    /// which plays it from its next buffer on, sounding notes included. The bake replaces
    /// any background bake of the instrument on its way, so it goes to every track holding
    /// the instrument.
    fn send_instrument(&mut self, track: usize) {
        let Some(track_data) = self.project.tracks().get(track) else {
            return;
        };
        let instrument = Arc::clone(&track_data.instrument);
        self.bakes.skip(|pending| Arc::ptr_eq(pending, &instrument));
        let baked = Arc::new(self.baker.bake(&instrument));
        self.deliver(&instrument, &baked);
    }

    /// Sends track `track`'s instrument to the bake worker, as loading does; the track
    /// keeps its sound until the bake arrives.
    fn queue_instrument(&mut self, track: usize) {
        if let Some(track_data) = self.project.tracks().get(track) {
            let instrument = Arc::clone(&track_data.instrument);
            self.bakes.bake(instrument, self.baker.max_rate());
        }
    }

    /// Hands `baked`, baked from `instrument`, to the engine for every track holding that
    /// very instrument (the same `Arc`), wherever the track is now, and keeps it as the
    /// bake sent for that instrument. A track edited since holds a copy, and is left
    /// alone.
    fn deliver(&mut self, instrument: &Arc<Instrument>, baked: &Arc<BakedInstrument>) {
        let mut held = false;
        for (i, track) in self.project.tracks().iter().enumerate() {
            if !Arc::ptr_eq(&track.instrument, instrument) {
                continue;
            }
            held = true;
            if let Ok(audio) = &mut self.audio {
                audio.set_instrument(i, Arc::clone(baked));
            }
        }
        if held {
            self.sent.insert(instrument, baked);
        }
    }

    /// Drops the background bakes, and the bakes kept, of instruments that no track holds
    /// any more.
    fn forget_unheld(&mut self) {
        let tracks = self.project.tracks();
        self.bakes.skip(|instrument| {
            !(tracks.iter()).any(|track| Arc::ptr_eq(&track.instrument, instrument))
        });
        self.sent.retain(|address| {
            (tracks.iter()).any(|track| Arc::as_ptr(&track.instrument) == address)
        });
    }

    /// Hands the engine the background bakes that have arrived and are still wanted.
    fn receive_bakes(&mut self) {
        self.forget_unheld();
        while let Some(bake) = self.bakes.try_next() {
            self.deliver(&bake.instrument, &Arc::new(bake.baked));
        }
    }

    /// Another track is selected: the Sound view starts at the zone its keys play at middle C
    /// and at its first keyframe, and the Piano roll's selection, of the track before, goes,
    /// whether the Piano roll is in sight or not.
    fn selection_changed(&mut self) {
        self.roll.show_track(self.selected);
        // Add automation point adds to the selected track's lane again.
        self.arrange.master_active = false;
        if let Some(track) = self.project.tracks().get(self.selected) {
            self.editor.select_start(&track.instrument);
        }
    }

    /// Compiles the song and hands it to the engine with its loop; notes already sounding
    /// play on.
    fn send_song(&mut self) {
        self.send_song_with(false, false);
    }

    /// Hands the engine the song with everything that must change in the same buffer
    /// (design §8): the loop, timed by its tempo; where `retime` (the tempo changed), the
    /// playhead keeping its tick, which the engine works out from the song it had; and
    /// where `mix`, every track's strip, which counts an automated gain, pan or send as
    /// the line's, so a line and its fader never meet halfway.
    fn send_song_with(&mut self, retime: bool, mix: bool) {
        if let Ok(audio) = &mut self.audio {
            let rate = audio.sample_rate as f32;
            let song = Arc::new(self.project.compile(rate));
            let any_solo = self.project.any_solo();
            let tracks = self.project.tracks().iter();
            let strips: Vec<_> = tracks
                .filter(|_| mix)
                .map(|track| track.strip(any_solo, rate))
                .collect();
            if mix {
                // The master's fader counts its volume line's, as a strip does.
                audio.queue_master(self.project.master_params(rate));
            }
            audio.set_song(song, self.project.loop_samples(rate), &strips, retime);
        }
    }

    /// A track's automation changed: the engine gets the song, which carries the lines, and
    /// the strips, which count an automated gain, pan or send as the line's, together. Nothing
    /// seeks, so the notes sounding play on.
    fn automation_changed(&mut self) {
        self.send_song_with(false, true);
    }

    fn send_loop(&mut self) {
        if let Ok(audio) = &mut self.audio {
            audio.set_loop(self.project.loop_samples(audio.sample_rate as f32));
        }
    }

    /// Every track's strip: its gain, pan, mute and solo, its sends, and its EQ and
    /// compressor coefficients at the output's rate.
    fn send_mix(&mut self) {
        let any_solo = self.project.any_solo();
        if let Ok(audio) = &mut self.audio {
            let rate = audio.sample_rate as f32;
            for (i, track) in self.project.tracks().iter().enumerate() {
                audio.set_strip(i, track.strip(any_solo, rate));
            }
        }
    }

    /// Both returns' settings at the output's rate, the delay's time at the tempo.
    fn send_returns(&mut self) {
        if let Ok(audio) = &mut self.audio {
            let params = self.project.return_params(audio.sample_rate as f32);
            for (bus, params) in params.into_iter().enumerate() {
                audio.set_return(bus, params);
            }
        }
    }

    fn send_master(&mut self) {
        if let Ok(audio) = &mut self.audio {
            audio.set_master(self.project.master_params(audio.sample_rate as f32));
        }
    }

    fn toggle_play(&mut self) {
        if self.playing() || self.take.is_some() {
            self.stop();
        } else if let Ok(audio) = &mut self.audio {
            audio.play();
            self.plays += 1;
        }
    }

    /// Stops the song, and with it a recording or its count-in.
    fn stop(&mut self) {
        if let Ok(audio) = &mut self.audio {
            audio.stop();
        }
        if let Some(take) = &mut self.take {
            take.stopping = true;
        }
    }

    /// Records into the armed track, arming the selected one if none is; while recording,
    /// stops instead.
    fn toggle_record(&mut self) {
        if self.take.is_some() {
            self.stop();
            return;
        }
        let Ok(audio) = &mut self.audio else {
            return;
        };
        // Notes a recording dropped by New or Open returned late.
        audio.played().for_each(drop);
        // Ahead of Record, so MIDI keyboards play the armed track from its first buffer on.
        let armed = self.tracks.armed.unwrap_or(self.selected);
        audio.set_midi_target(armed);
        if audio.record(self.settings.count_in) {
            self.tracks.armed = Some(armed);
            self.take = Some(Take::default());
        }
    }

    /// Gathers the notes a recording has returned; once it has ended, they join the armed
    /// track.
    fn collect_take(&mut self) {
        let Some(take) = &mut self.take else {
            return;
        };
        let ended = match &mut self.audio {
            Ok(audio) => {
                // Read first: once it says recording has ended, every note is queued.
                let recording = audio.shared.is_recording();
                take.played.extend(audio.played());
                take.stopping && !recording
            }
            // The output closed: what it returned is all there is.
            Err(_) => true,
        };
        if ended {
            let played = std::mem::take(&mut take.played);
            self.take = None;
            self.add_take(&played);
        }
    }

    /// Adds the notes `played` while recording to the armed track as one undo step, where
    /// they're written if the song swings, and on the snap if recordings are quantized. If
    /// the Piano roll shows that track, they come in selected.
    fn add_take(&mut self, played: &[Played]) {
        let Some(armed) = self.tracks.armed else {
            return;
        };
        let tempo = self.project.tempo().map(self.sample_rate());
        let snap = self
            .settings
            .quantize_recording
            .then_some(self.transport.snap);
        let notes: Vec<Note> = played
            .iter()
            .map(|played| {
                let note = self.project.written(played, &tempo);
                match snap {
                    Some(snap) => Note {
                        start: snap.nearest(self.project.meter(), f64::from(note.start)),
                        ..note
                    },
                    None => note,
                }
            })
            .filter(Note::is_valid)
            .collect();
        let Some(first) = notes.iter().map(|n| n.start).min() else {
            return;
        };
        let Some(track) = self.project.track_mut(armed) else {
            return;
        };
        let added = if armed == self.selected {
            // Pasted where they are.
            self.roll.paste(track, &notes, first)
        } else {
            track.add_notes(&notes).is_some()
        };
        if added {
            self.history.label(match notes.len() {
                1 => "Record note".to_owned(),
                count => format!("Record {count} notes"),
            });
            self.send_song();
        }
    }

    /// The track MIDI keyboards and the computer keyboard play: the armed one while
    /// recording, else the selected one.
    fn play_target(&self) -> usize {
        self.tracks
            .armed
            .filter(|_| self.take.is_some())
            .unwrap_or(self.selected)
    }

    /// The song and the loop in samples change with the tempo, and so does a delay time
    /// set as a note value, which the engine times to the tempo at the playhead. The
    /// playhead moves to stay on its tick, which releases the notes sounding; an edit that
    /// leaves its sample where it was (a change at the tempo already playing, or one after
    /// the playhead) doesn't move it, so nothing is cut. The engine moves it, from the song
    /// it was playing, in the buffer it takes the new one.
    fn tempo_changed(&mut self) {
        self.send_song_with(true, false);
    }

    /// Sends the notes gathered so far from the computer keyboard and the key strip as
    /// audition notes, each note once however many inputs hold it.
    fn audition(&mut self) {
        let target = self.play_target();
        let zone_velocity = self.zone_velocity;
        let zone = self.zone_notes.drain(..).map(|n| (n, zone_velocity));
        let notes = self.notes.drain(..).map(|n| (n, AUDITION_VELOCITY));
        for (note, velocity) in notes.chain(zone) {
            let Some(event) = self.holds.apply(note) else {
                continue;
            };
            if let Ok(audio) = &mut self.audio {
                match event {
                    NoteEvent::On(key) => audio.note_on(target, key, velocity),
                    NoteEvent::Off(key) => audio.note_off(key),
                }
            }
        }
    }

    /// The computer-keyboard piano's keys, then the window's shortcuts (MVP design §2.3).
    /// While a text field has focus, the piano waits and only shortcuts with Ctrl act;
    /// the clipboard keys go to a focused text field, or Cut and Copy to selected label text.
    /// A focused control keeps Space, Enter and the arrows.
    fn read_keyboard(&mut self, ctx: &egui::Context) {
        let focus = actions::focus(ctx);
        let typing = focus == actions::Focus::Text;
        // Switched off in the settings, the piano still hears releases, so no note sticks.
        // During a tour or lesson step, it plays only for a step that plays notes; a key
        // pressed for another says so on the card.
        let gated = !self.tours.plays_keys();
        let piano_off = typing || !self.settings.keyboard_piano || gated;
        if gated && !typing && self.settings.keyboard_piano {
            let tried = ctx.input(|input| {
                input.events.iter().any(|event| {
                    matches!(event, egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers }
                        if !modifiers.command && !modifiers.ctrl && !modifiers.alt
                            && keyboard::takes(physical_key.unwrap_or(*key)))
                })
            });
            if tried {
                self.tours.refuse();
            }
        }
        let before = self.notes.len();
        ctx.input(|input| {
            for event in &input.events {
                self.piano.handle(event, piano_off, &mut self.notes);
            }
        });
        self.heard.hear(&self.notes[before..]);
        let mut pressed = std::mem::take(&mut self.pressed);
        actions::give_clipboard_keys_to_text(ctx, typing);
        actions::take_presses(ctx, &SHORTCUTS, focus, &mut pressed);
        for action in pressed.drain(..) {
            // During a tour or lesson step, only its own commands' shortcuts work, with
            // Play / Stop, Loop, Undo and Redo; the card says why another did nothing.
            if !self.tours.allows(action) {
                self.tours.refuse();
                continue;
            }
            if self.availability(action).is_ok() {
                self.run(ctx, action);
            }
        }
        self.pressed = pressed;
    }

    /// Whether one of the window's commands can run now, and if not, why. Everything
    /// else can always run, or is checked by the view that owns it.
    fn availability(&self, action: Action) -> Availability {
        match action {
            Action::New
            | Action::Open
            | Action::Save
            | Action::SaveAs
            | Action::ImportMidi
            | Action::ExportMidi
            | Action::ExportAudio
            | Action::ExportStems => self.files.availability(action, self.editor.dialog_open()),
            // A step could take away the armed track or change the tempo under the take.
            Action::Undo | Action::Redo if self.take.is_some() => Err(RECORDING),
            // A preset file dialog's file goes to the selected track, which a step could
            // take away.
            Action::Undo | Action::Redo if self.editor.dialog_open() => Err(INSTRUMENT_DIALOG_OPEN),
            Action::Undo => self.history.undo_name().map(drop).ok_or("Nothing to undo"),
            Action::Redo => self.history.redo_name().map(drop).ok_or("Nothing to redo"),
            // A take is timed in samples, which moving bars or tempo changes would move.
            Action::InsertBars | Action::DeleteBars | Action::AddTempoChange
                if self.take.is_some() =>
            {
                Err(RECORDING)
            }
            Action::PlayStop
            | Action::Record
            | Action::LoopStart
            | Action::LoopEnd
            | Action::AddTempoChange
            | Action::AddSignatureChange
            | Action::AddScaleChange => match &self.audio {
                Ok(_) => Ok(()),
                Err(_) => Err("No audio output"),
            },
            Action::AddAutomationPoint if self.audio.is_err() => Err("No audio output"),
            Action::AddAutomationPoint => (self.active_lane())
                .map(drop)
                .ok_or("The selected track's automation lane isn't open"),
            Action::SongExplanation if self.explanation().is_none() => {
                Err("Only the demo songs opened from the start screen have one")
            }
            // On the automation point the keyboard has reached in Arrange.
            Action::Delete if self.focused_point().is_some() => Ok(()),
            // While the pointer is on a note in the Piano roll, Delete works there: on the
            // selected notes or, while none is selected, on the note under the pointer.
            Action::Delete if self.roll.hovered.is_some() => Ok(()),
            // On Arrange's range, if Arrange was used last.
            Action::Cut | Action::Copy | Action::Duplicate | Action::Delete if self.on_range() => {
                Ok(())
            }
            Action::Paste if self.edit_target == EditTarget::Range => self
                .range_clip
                .as_ref()
                .map(drop)
                .ok_or("Nothing copied yet"),
            Action::SnapToScale => (self.project.scales().changes())
                .find_map(|c| c.scale)
                .map(drop)
                .ok_or("The song has no scale"),
            Action::InsertBars | Action::DeleteBars => self
                .arrange
                .range
                .map(drop)
                .ok_or("No bars selected in Arrange"),
            Action::Cut
            | Action::Copy
            | Action::Duplicate
            | Action::Delete
            | Action::Quantize
            | Action::TransposeUp
            | Action::TransposeDown
            | Action::OctaveUp
            | Action::OctaveDown
            | Action::NudgeEarlier
            | Action::NudgeLater => self.some_selected(),
            Action::NextInversion | Action::PreviousInversion => {
                self.some_selected()?;
                let up = action == Action::NextInversion;
                piano_roll::inverted(&self.selected_keys(), up).map(drop)
            }
            Action::PlaceChord => self
                .roll
                .chord
                .map(drop)
                .ok_or("No chord picked in the strip"),
            Action::Paste if self.clipboard.is_empty() => Err("Nothing copied yet"),
            Action::SelectAll if self.project.tracks()[self.selected].notes().is_empty() => {
                Err("The track has no notes")
            }
            _ => Ok(()),
        }
    }

    fn some_selected(&self) -> Availability {
        if self.roll.selected.is_empty() {
            Err("No notes selected")
        } else {
            Ok(())
        }
    }

    /// The keys of the Piano roll's selected notes.
    fn selected_keys(&self) -> Vec<u8> {
        let track = &self.project.tracks()[self.selected];
        self.roll.copy(track).iter().map(|n| n.key).collect()
    }

    /// The automation point the keyboard has reached in Arrange, while it keeps the focus.
    /// The lane Add automation point adds to: the Master row's, if it was opened or used
    /// since a track was last selected, or else the selected track's open lane.
    fn active_lane(&self) -> Option<Target> {
        let master = (self.arrange.master_automation)
            .filter(|_| self.arrange.master_active)
            .map(Target::Bus);
        let track = self.selected;
        master.or_else(|| self.arrange.automation[track].map(|p| Target::Track(track, p)))
    }

    fn focused_point(&self) -> Option<FocusedPoint> {
        (self.arrange.focused_point).filter(|p| self.focused == Some(p.id))
    }

    /// Whether the Edit commands act on Arrange's range: Arrange was used last, and has one.
    fn on_range(&self) -> bool {
        self.edit_target == EditTarget::Range && self.arrange.range.is_some()
    }

    /// Runs one of the window's commands, from its menu entry, button or shortcut.
    fn run(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::New
            | Action::Open
            | Action::Save
            | Action::SaveAs
            | Action::ImportMidi
            | Action::ExportMidi
            | Action::ExportAudio
            | Action::ExportStems => {
                if self.files.run(ctx, action, &mut self.project) {
                    self.project_replaced();
                }
            }
            Action::PlayStop => self.toggle_play(),
            Action::Record => self.toggle_record(),
            Action::Metronome => self.settings.metronome = !self.settings.metronome,
            Action::CountIn => self.settings.count_in = !self.settings.count_in,
            Action::QuantizeRecording => {
                self.settings.quantize_recording = !self.settings.quantize_recording;
            }
            Action::Loop => {
                self.transport.toggle_loop(&mut self.project);
                self.send_loop();
            }
            Action::LoopStart | Action::LoopEnd => {
                if let Some(at) = self.playhead_on_snap() {
                    self.set_loop_edge(action == Action::LoopStart, at);
                }
            }
            // At the tempo already playing there, so nothing moves and nothing is sent.
            Action::AddTempoChange => {
                if let Some(at) = self.playhead_on_snap() {
                    self.project.add_tempo_change(at);
                }
            }
            // In the time signature already there, so no bar moves until it is set.
            Action::AddSignatureChange => {
                if let Some(tick) = self.playhead_tick() {
                    let at = Snap::Bar.nearest(self.project.meter(), tick);
                    if self.project.add_signature_change(at) {
                        self.send_song();
                    }
                }
            }
            // In the scale already there, so nothing changes until it is set.
            Action::AddScaleChange => {
                if let Some(tick) = self.playhead_tick() {
                    let meter = self.project.meter();
                    let bar = meter.bar(Snap::Bar.nearest(meter, tick));
                    self.project.add_scale_change(bar);
                }
            }
            // At the line's value there (the fader's, before the first), so what plays
            // changes only once the point is set.
            Action::AddAutomationPoint => {
                // A step of its own, not part of the arrows' turn of a focused point.
                self.history.record(&self.project, false);
                if let (Some(target), Some(at)) = (self.active_lane(), self.playhead_on_snap()) {
                    let line = target.line(&self.project);
                    let value = line
                        .value(f64::from(at))
                        .unwrap_or(target.held(&self.project));
                    if target.set(&mut self.project, at, value) {
                        self.automation_changed();
                    }
                }
            }
            Action::Delete if self.focused_point().is_some() => {
                self.history.record(&self.project, false);
                if let Some(p) = self.focused_point()
                    && p.target.remove(&mut self.project, p.tick)
                {
                    self.automation_changed();
                }
            }
            Action::Show(tab) => {
                if dock::is_open(&self.dock, tab) {
                    dock::close(&mut self.dock, tab);
                } else {
                    dock::open(&mut self.dock, tab);
                }
            }
            Action::Arrange(layout) => self.dock = layout.dock(),
            Action::ResetLayout => self.dock = dock::DEFAULT.dock(),
            Action::ZoomIn => egui::gui_zoom::zoom_in(ctx),
            Action::ZoomOut => egui::gui_zoom::zoom_out(ctx),
            Action::ActualSize => ctx.set_zoom_factor(1.0),
            Action::Tutorial => ctx.open_url(egui::OpenUrl::new_tab(TUTORIAL_URL)),
            Action::About => self.about = true,
            Action::SendFeedback => self.feedback.open(),
            Action::ShortcutOverview => self.shortcuts = true,
            Action::Settings => self.settings_window.open(),
            Action::StartScreen => self.start.open(),
            Action::Undo => self.jump(true),
            Action::Redo => self.jump(false),
            Action::Cut | Action::Copy if self.on_range() => {
                self.range_clip = self.arrange.copy(&self.project);
                if action == Action::Cut {
                    self.history.label("Cut bars");
                    self.edit_range(ArrangeView::delete);
                }
            }
            Action::Paste if self.edit_target == EditTarget::Range => {
                if let Some(clip) = self.range_clip.clone() {
                    // On the range's first track (or the selected one), at the bar of the
                    // playhead (without audio, the range's start).
                    let first = self.arrange.range.map_or(self.selected, |r| r.first);
                    let at = match self.playhead_tick() {
                        Some(tick) => Snap::Bar.down(self.project.meter(), tick),
                        None => self.arrange.range.map_or(0, |r| r.start),
                    };
                    self.history.label("Paste bars");
                    self.edit_range(|view, project| view.paste(project, &clip, first, at));
                }
            }
            Action::Duplicate if self.on_range() => {
                self.history.label("Duplicate bars");
                self.edit_range(ArrangeView::duplicate);
            }
            Action::Delete if self.on_range() && self.roll.hovered.is_none() => {
                self.history.label("Clear bars");
                self.edit_range(ArrangeView::delete);
            }
            Action::InsertBars => {
                if let Some(range) = self.arrange.range {
                    self.history.label("Insert bars");
                    let meter = self.project.meter();
                    let bars = meter.bar(range.end) - meter.bar(range.start);
                    if self.project.insert_bars(range.start, bars) {
                        self.tempo_changed();
                    }
                }
            }
            Action::DeleteBars => {
                if let Some(range) = self.arrange.range {
                    self.history.label("Delete bars");
                    if self.project.delete_bars(range.start, range.end) {
                        self.arrange.range = None;
                        self.tempo_changed();
                    }
                }
            }
            Action::Cut | Action::Copy => {
                self.clipboard = self.roll.copy(&self.project.tracks()[self.selected]);
                if action == Action::Cut {
                    self.edit_notes(RollView::delete);
                }
            }
            Action::Paste => {
                let notes = std::mem::take(&mut self.clipboard);
                // At the playhead, on the snap step at or before it; without audio, where
                // the notes were copied from.
                let at = match self.playhead_tick() {
                    Some(tick) => self.transport.snap.down(self.project.meter(), tick),
                    None => notes.iter().map(|n| n.start).min().unwrap_or(0),
                };
                self.edit_notes(|roll, track| roll.paste(track, &notes, at));
                self.clipboard = notes;
            }
            Action::Duplicate => {
                let snap = self.selection_step();
                self.edit_notes(|roll, track| roll.duplicate(track, snap));
            }
            Action::Delete => self.edit_notes(RollView::delete),
            Action::SelectAll => {
                self.edit_target = EditTarget::Notes;
                self.roll.select_all(&self.project.tracks()[self.selected]);
            }
            Action::Quantize => {
                let (snap, meter) = (self.transport.snap, self.project.meter().clone());
                self.edit_notes(|roll, track| roll.quantize(track, snap, &meter));
            }
            Action::TransposeUp => self.edit_notes(|roll, track| roll.shift(track, 0, 1)),
            Action::TransposeDown => self.edit_notes(|roll, track| roll.shift(track, 0, -1)),
            Action::OctaveUp => self.edit_notes(|roll, track| roll.shift(track, 0, 12)),
            Action::OctaveDown => self.edit_notes(|roll, track| roll.shift(track, 0, -12)),
            Action::NudgeEarlier | Action::NudgeLater => {
                let step = i64::from(self.selection_step());
                let ticks = if action == Action::NudgeLater {
                    step
                } else {
                    -step
                };
                self.edit_notes(|roll, track| roll.shift(track, ticks, 0));
            }
            Action::SelectTool => self.roll.tool = Tool::Select,
            Action::DrawTool => self.roll.tool = Tool::Draw,
            Action::EraseTool => self.roll.tool = Tool::Erase,
            Action::SnapToScale => self.roll.snap_to_scale = !self.roll.snap_to_scale,
            Action::GhostNotes => self.roll.ghosts = !self.roll.ghosts,
            Action::ChordHelper => {
                self.roll.chord_helper = !self.roll.chord_helper;
                // A chord picked in a strip out of sight would still be placed by Draw.
                if !self.roll.chord_helper {
                    self.roll.chord = None;
                }
            }
            Action::Hints => self.roll.hints = !self.roll.hints,
            Action::NextInversion | Action::PreviousInversion => {
                let up = action == Action::NextInversion;
                self.history.label(action.label());
                self.edit_notes(|roll, track| roll.invert(track, up));
            }
            // At the snap step at or before the playhead; without audio, the song's start.
            Action::PlaceChord => {
                let meter = self.project.meter();
                let at = (self.playhead_tick()).map_or(0, |t| self.transport.snap.down(meter, t));
                self.label_placed();
                self.edit_notes(|roll, track| roll.place(track, MIDDLE_C, at));
            }
            Action::SongExplanation => self.show_explanation = !self.show_explanation,
            Action::Quit
            | Action::OpenRecent
            | Action::AddTrack
            | Action::DeleteTrack
            | Action::Mute
            | Action::Solo
            | Action::Arm
            | Action::OpenInstrument
            | Action::SaveInstrument
            | Action::PickFromLibrary
            | Action::FavouritesOnly
            | Action::StopPreview
            | Action::UseInstrument
            | Action::AddKeyframe
            | Action::DuplicateKeyframe
            | Action::DeleteKeyframe
            | Action::Shape(_)
            | Action::ConvertToHarmonics
            | Action::ConvertToCurve
            | Action::SplitAtKey
            | Action::SplitAtVelocity
            | Action::Merge
            | Action::MergeLeft
            | Action::MergeRight
            | Action::MergeBelow
            | Action::MergeAbove
            | Action::CurveZoomIn
            | Action::CurveZoomOut
            | Action::CurveFit
            | Action::DeletePartial
            | Action::DeleteNoiseBand
            | Action::DeletePoint
            | Action::SustainHere
            | Action::LoopFromHere
            | Action::LoopToHere
            | Action::NoSustain
            | Action::Segment(_)
            | Action::ZoomTimeIn
            | Action::ZoomTimeOut => {
                unreachable!("the File menu or a view runs {action:?} itself")
            }
        }
    }

    /// The snap step where the Piano roll's selection starts, in the time signature there.
    fn selection_step(&self) -> u32 {
        let notes = self.project.tracks()[self.selected].notes();
        let first = self.roll.selected.first().and_then(|&i| notes.get(i));
        let meter = self.project.meter();
        self.transport
            .snap
            .step_at(meter, first.map_or(0, |n| n.start))
    }

    /// Runs `edit` on the piano roll's selection in the selected track, then sends the
    /// song if the notes changed. A note it puts past the end grows the song at the end
    /// of the frame, in the same undo step.
    fn edit_notes(&mut self, edit: impl FnOnce(&mut RollView, &mut Track) -> bool) {
        let Some(track) = self.project.track_mut(self.selected) else {
            return;
        };
        if edit(&mut self.roll, track) {
            self.send_song();
        }
    }

    /// Runs `edit` on Arrange's range, then sends the song if the notes changed.
    fn edit_range(&mut self, edit: impl FnOnce(&mut ArrangeView, &mut Project) -> bool) {
        if edit(&mut self.arrange, &mut self.project) {
            self.send_song();
        }
    }

    /// A new or opened project: its first track selected, the playhead stopped at its
    /// start, and everything sent to the engine again. Being a new `Project`, it has no
    /// loop range kept for switching Loop back on.
    fn project_replaced(&mut self) {
        // The start screen has done its job, whichever way the song came.
        self.start.close();
        // A tour waiting for its song begins on it. A lesson sets the Piano roll as its
        // steps' words expect it at the default window (`lessons::View`), and the snap to
        // 1/16, so the Drum grid's steps are the 16ths lessons count, four to a beat. What
        // they were is kept, for the lesson's end (`App::lesson_ended`): a lesson started
        // from another keeps the first one's.
        // A lesson whose chapter wants a layout arranges the dock as the Layout menu does
        // (`App::arrange_for_lesson`), once the dock is drawn: the Learn tab starting it
        // is drawn inside it.
        if let Some(lesson) = self.tours.song_replaced() {
            let view = lesson.view;
            self.lesson_layout = lesson.layout();
            let before = self.before_lesson.get_or_insert(BeforeLesson {
                left: self.roll.left,
                top: self.roll.top,
                zoom: self.roll.zoom,
                note_len: self.roll.note_len,
                snap: self.transport.snap,
                tool: None,
                dock: None,
            });
            if lesson.draws() {
                before.tool.get_or_insert(self.roll.tool);
                self.roll.tool = Tool::Draw;
            }
            self.roll.left = 0.0;
            self.roll.top = view.top;
            self.roll.zoom = view.zoom();
            self.roll.note_len = view.note_len;
            self.transport.snap = Snap::Sixteenth;
        }
        self.selected = 0;
        // A recording under way is dropped, and the arm with it.
        self.take = None;
        self.tracks.armed = None;
        // The old song's loudness, played or exported, isn't this one's.
        if let Ok(audio) = &mut self.audio {
            audio.stop();
            audio.seek(0);
            audio.forget_plays();
        }
        self.files.song_replaced();
        self.history.clear(&self.project);
        self.roll.deselect();
        // The chord picked was in the old song's key.
        self.roll.chord = None;
        self.arrange.range = None;
        self.arrange.automation = Default::default();
        self.arrange.master_automation = None;
        self.arrange.master_active = false;
        self.arrange.section = 0;
        self.arrange.playhead_section = None;
        self.show_explanation = self.assist() != Assist::Pro;
        self.mixer = Mixer::default();
        self.send_everything();
    }

    /// The assist level chosen, or Standard until the first launch's question is answered.
    fn assist(&self) -> Assist {
        self.settings.assist.unwrap_or_default()
    }

    /// Switches the helpers as the assist level has them (beta design §6.6): Beginner has
    /// them all on, Standard hints and the demo songs' explanations alone, Pro none.
    fn apply_assist(&mut self) {
        let level = self.assist();
        let beginner = level == Assist::Beginner;
        self.roll.hints = level != Assist::Pro;
        self.show_explanation = level != Assist::Pro;
        self.roll.snap_to_scale = beginner;
        self.roll.chord_helper = beginner;
        if !beginner {
            self.roll.chord = None;
        }
    }

    /// Undoes (`back`) or redoes a step, then sends the engine only what changed.
    fn jump(&mut self, back: bool) {
        let old = self.project.clone();
        let jumped = if back {
            self.history.undo(&mut self.project)
        } else {
            self.history.redo(&mut self.project)
        };
        if !jumped {
            return;
        }
        let mut changes = history::changes(&old, &self.project);
        let last = self.project.tracks().len() - 1;
        let reselected = self.selected > last;
        self.selected = self.selected.min(last);
        // The selection may no longer point at the notes it did.
        self.roll.deselect();
        // A step that took the selected track away leaves the one before it selected.
        if reselected {
            self.selection_changed();
        }
        if changes.tracks {
            // Arrange's range, its automation lanes and the arm name tracks by place, which
            // this changes.
            self.arrange.range = None;
            self.arrange.automation = Default::default();
            self.tracks.armed = None;
            // The Mixer's meters name tracks by place too.
            self.mixer = Mixer::default();
            self.resend_tracks();
            return;
        }
        // A track moved back or again: the engine moves it, sounding notes and all, and the
        // selection goes with it.
        if let Some((from, to)) = history::moved_track(old.tracks(), self.project.tracks()) {
            self.arrange.range = None;
            self.selected = moved_place(from, to, self.selected);
            self.tracks.track_moved(from, to);
            self.move_track(from, to);
            return;
        }
        // The song goes with the loop timed by its tempo, and with the strips where the mix
        // changed too (automation taking over or handing back), in one buffer.
        if changes.tempo || changes.song {
            self.send_song_with(changes.tempo, changes.mix);
            // The master went with the song.
            changes.master &= !changes.mix;
        } else {
            if changes.loop_range {
                self.send_loop();
            }
            if changes.mix {
                self.send_mix();
            }
        }
        for &track in &changes.instruments {
            self.send_instrument(track);
        }
        if changes.returns {
            self.send_returns();
        }
        if changes.master {
            self.send_master();
        }
    }

    /// The File, Edit, View and Help menus, the project's name, the transport and the master,
    /// on a second row if the window is narrow.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            // Labels move to the next row whole rather than break mid-text.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            // A preset file dialog's file goes to the selected track: keep that track.
            let locked = self.editor.dialog_open();
            let window = &mut self.settings_window;
            let start = &mut self.start;
            // During a tour or lesson step, only the step's own File commands work.
            let tours = &self.tours;
            let allowed = |action| !tours.stepping() || tours.allows(action);
            let gated = |action| match allowed(action) {
                true => Ok(()),
                false => Err(tours::NOT_NOW),
            };
            let more_items = |ui: &mut egui::Ui| {
                if actions::menu_item(ui, Action::StartScreen, gated(Action::StartScreen)) {
                    start.open();
                }
                if actions::menu_item(ui, Action::Settings, gated(Action::Settings)) {
                    window.open();
                }
            };
            if self
                .files
                .menu(ui, &mut self.project, locked, allowed, more_items)
            {
                self.project_replaced();
            }
            self.edit_menu(ui);
            self.view_menu(ui);
            self.help_menu(ui);
            ui.separator();
            self.files.project_name(ui, &self.project);
            ui.separator();
            let playback = Playback {
                playing: self.playing(),
                recording: self.take.is_some(),
                available: self.availability(Action::PlayStop),
                metronome: self.settings.metronome,
                count_in: self.settings.count_in,
                quantize: self.settings.quantize_recording,
                tempo: self.tempo_at_playhead(),
                signature: self.signature_at_playhead(),
            };
            let out = self.transport.show(ui, &mut self.project, playback);
            if let Some(action) = out.run {
                self.run(ui.ctx(), action);
            }
            if out.tempo_changed {
                self.tempo_changed();
            }
            if out.loop_changed {
                self.send_loop();
            }
            if out.song_changed {
                self.send_song();
            }
            ui.separator();
            self.master(ui);
        });
    }

    /// The View menu (MVP design §2.1, §2.4): each tab, the ready-made layouts, Reset
    /// layout, and zoom.
    fn view_menu(&mut self, ui: &mut egui::Ui) {
        // During a tour or lesson step, only Song explanation works, unless the step opens
        // the whole menu for its layouts (beta design §6.2).
        let free =
            !self.tours.stepping() || self.tours.opens(tours::Target::Spot(tours::Spot::ViewMenu));
        let menu = ui.menu_button("View", |ui| {
            ui.add_enabled_ui(free, |ui| {
                for tab in Tab::ALL {
                    let action = Action::Show(tab);
                    if actions::check_item(ui, action, dock::is_open(&self.dock, tab)) {
                        self.run(ui.ctx(), action);
                    }
                }
                ui.separator();
                ui.menu_button("Layout", |ui| {
                    for layout in Layout::ALL {
                        self.menu_entry(ui, Action::Arrange(layout));
                    }
                });
                self.menu_entry(ui, Action::ResetLayout);
            });
            // Ticked while it shows; only a demo song has one.
            let action = Action::SongExplanation;
            let available = self.availability(action);
            let mut on = self.show_explanation && available.is_ok();
            let item = ui.add_enabled(
                available.is_ok(),
                egui::Checkbox::new(&mut on, action.label()),
            );
            if actions::tooltip(item, action, available).clicked() {
                self.run(ui.ctx(), action);
            }
            ui.add_enabled_ui(free, |ui| {
                // The Piano roll's helpers that take room, kept off its toolbar so it stays one
                // row at the default size.
                let helpers = [
                    (Action::ChordHelper, self.roll.chord_helper),
                    (Action::Hints, self.roll.hints),
                ];
                for (action, on) in helpers {
                    if actions::check_item(ui, action, on) {
                        self.run(ui.ctx(), action);
                    }
                }
                ui.separator();
                for action in [Action::ZoomIn, Action::ZoomOut, Action::ActualSize] {
                    self.menu_entry(ui, action);
                }
            });
        });
        let help = "Which tabs are open, the ready-made layouts, the song's explanation, the \
                    Piano roll's chord helper and hints, and the zoom.";
        let menu = actions::describe(menu.response, "View", help, Ok(()));
        tours::spot(ui, tours::Spot::ViewMenu, menu.rect);
    }

    /// The Edit menu (MVP design §2.4): Undo and Redo, each naming its step, then the
    /// commands on the Piano roll's selected notes.
    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let menu = ui.menu_button("Edit", |ui| {
            let label = |action: Action, step: Option<&str>| match step {
                Some(step) => format!("{} {step}", action.label()),
                None => action.label().to_owned(),
            };
            let steps = [
                (Action::Undo, label(Action::Undo, self.history.undo_name())),
                (Action::Redo, label(Action::Redo, self.history.redo_name())),
            ];
            for (action, label) in steps {
                if actions::named_menu_item(ui, action, &label, self.availability(action)) {
                    self.run(ui.ctx(), action);
                }
            }
            ui.separator();
            for action in [
                Action::Cut,
                Action::Copy,
                Action::Paste,
                Action::Duplicate,
                Action::Delete,
            ] {
                self.menu_entry(ui, action);
            }
            ui.separator();
            self.menu_entry(ui, Action::SelectAll);
            self.menu_entry(ui, Action::Quantize);
            ui.menu_button("Transpose", |ui| {
                for action in [
                    Action::TransposeUp,
                    Action::TransposeDown,
                    Action::OctaveUp,
                    Action::OctaveDown,
                ] {
                    self.menu_entry(ui, action);
                }
            });
        });
        let help = "Undo and redo, and editing the selected notes or Arrange's range.";
        actions::describe(menu.response, "Edit", help, Ok(()));
    }

    /// The Help menu (MVP design §2.4): the guided tours, each with how far you got in it,
    /// the lessons by chapter, then the shortcut overview, the tutorial and About.
    fn help_menu(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        // During a tour or lesson step, only Send feedback… works (beta design §6.2); the
        // tours and lessons wait for the one under way to end, whatever its step.
        let free = !self.tours.stepping();
        let launch = !self.tours.running();
        let menu = ui.menu_button("Help", |ui| {
            let muted = theme::palette(ui.visuals()).muted;
            ui.add_enabled_ui(launch, |ui| {
                for (i, tour) in TOURS.iter().enumerate() {
                    let icon = RichText::new(tour.icon.codepoint)
                        .font(FontId::new(
                            theme::INLINE_ICON_SIZE,
                            tour.icon.font_family(),
                        ))
                        .color(muted);
                    let done = format!("{}/{}", self.tours.done(i), tour.steps());
                    let item = ui.add(egui::Button::new((icon, tour.name)).shortcut_text(done));
                    item.widget_info(|| WidgetInfo::labeled(Role::Button, true, tour.name));
                    let help = format!("{}. Starts the tour on a new song.", tour.about);
                    if actions::describe(item, tour.name, &help, Ok(())).clicked() {
                        chosen = Some(Course::Tour(i));
                    }
                }
                let chapters = lessons::chapters(&self.tours.lessons);
                if !chapters.is_empty() {
                    ui.separator();
                }
                for (chapter, list) in chapters {
                    let submenu = ui.menu_button(chapter, |ui| {
                        for i in list {
                            let lesson = &self.tours.lessons[i];
                            let done = format!("{}/{}", self.tours.lesson_done(i), lesson.steps());
                            let item = ui.add(egui::Button::new(lesson.name).shortcut_text(done));
                            item.widget_info(|| {
                                WidgetInfo::labeled(Role::Button, true, lesson.name)
                            });
                            let help =
                                format!("{}. Starts the lesson on its own song.", lesson.about);
                            if actions::describe(item, lesson.name, &help, Ok(())).clicked() {
                                chosen = Some(Course::Lesson(i));
                            }
                        }
                    });
                    let help = format!("The lessons of {chapter}.");
                    actions::describe(submenu.response, chapter, &help, Ok(()));
                }
            });
            ui.separator();
            ui.add_enabled_ui(free, |ui| {
                self.menu_entry(ui, Action::ShortcutOverview);
                self.menu_entry(ui, Action::Tutorial);
            });
            self.menu_entry(ui, Action::SendFeedback);
            ui.add_enabled_ui(free, |ui| self.menu_entry(ui, Action::About));
        });
        let help = "The guided tours, the lessons, the shortcut overview, the tutorial, \
                    feedback and About.";
        let menu = actions::describe(menu.response, "Help", help, Ok(()));
        tours::spot(ui, tours::Spot::HelpMenu, menu.rect);
        if let Some(course) = chosen
            && self
                .tours
                .start(course, ui.ctx(), &mut self.files, &mut self.project)
        {
            self.project_replaced();
        }
    }

    /// A menu entry for one of the window's commands; clicking it runs the command.
    fn menu_entry(&mut self, ui: &mut egui::Ui, action: Action) {
        if actions::menu_item(ui, action, self.availability(action)) {
            self.run(ui.ctx(), action);
        }
    }

    /// The master gain and meter. The meter shows the level going into the soft clipper,
    /// so it turns red before the clipper bends the peaks.
    fn master(&mut self, ui: &mut egui::Ui) {
        keep_together(ui, "master", |ui| {
            let label = ui.label("Master");
            // While automated, the master's volume line's value at the playhead, locked, as
            // the Mixer's Master fader shows it.
            let playhead = self.playhead_tick().unwrap_or(0.0);
            let line = (self.project.bus_automation())
                .line(synth_core::automation::BusParam::MasterGain)
                .value(playhead);
            let mut db = line.unwrap_or(self.project.master_gain_db());
            let gain = egui::Slider::new(&mut db, GAIN_DB_RANGE).suffix(" dB");
            let gain = ui.add_enabled(line.is_none(), gain).labelled_by(label.id);
            let help = "The volume of the whole mix, −60 to +12 dB.";
            let why = line.map_or(Ok(()), |_| Err(crate::mixer::MASTER_AUTOMATED));
            if actions::describe(gain, "Master", help, why).changed() && line.is_none() {
                self.project.set_master_gain_db(db);
                self.send_master();
            }
            let peak = self.audio.as_ref().map_or(0.0, |a| a.shared.master_peak());
            self.master_meter.update(peak, ui.input(|i| i.unstable_dt));
            // Narrow enough that the bar keeps to one row at 1440 points.
            self.master_meter.paint(ui, egui::vec2(48.0, 8.0));
        });
    }

    /// The open demo song's explanation, if it is one.
    fn explanation(&self) -> Option<&'static Explanation> {
        self.files.demo().and_then(start::explanation)
    }

    /// The playhead, in ticks; none without audio.
    fn playhead_tick(&self) -> Option<f64> {
        let audio = self.audio.as_ref().ok()?;
        let tempo = self.project.tempo().map(self.sample_rate());
        Some(tempo.tick(audio.shared.playhead()))
    }

    /// The bar the playhead is in, on the snap step at or before it, where Place chord puts
    /// a chord: the bar whose key the chord helper and the Scale menu show. Without audio,
    /// the first.
    fn playhead_bar(&self) -> u32 {
        let meter = self.project.meter();
        (self.playhead_tick()).map_or(0, |t| meter.bar(self.transport.snap.down(meter, t)))
    }

    /// The playhead on the nearest snap step, in ticks; none without audio.
    fn playhead_on_snap(&self) -> Option<u32> {
        let tick = self.playhead_tick()?;
        Some(self.transport.snap.nearest(self.project.meter(), tick))
    }

    /// The tempo change in effect at the playhead, by its sample: a change counts from the
    /// sample its tick falls on, as the engine plays it. Without audio, the start's.
    fn tempo_at_playhead(&self) -> TempoChange {
        match &self.audio {
            Ok(audio) => {
                (self.project.tempo().map(self.sample_rate())).change_at(audio.shared.playhead())
            }
            Err(_) => self.project.tempo().at(0),
        }
    }

    /// The time signature change in effect at the playhead, by its sample, as
    /// [`App::tempo_at_playhead`] finds the tempo's. Without audio, the start's.
    fn signature_at_playhead(&self) -> SignatureChange {
        let meter = self.project.meter();
        match &self.audio {
            Ok(audio) => {
                let tempo = self.project.tempo().map(self.sample_rate());
                let playhead = audio.shared.playhead();
                meter.last_reached(|tick| tempo.sample(tick) <= playhead)
            }
            Err(_) => meter.at(0),
        }
    }

    /// Sets the loop's start (`start`) or end at tick `at`, switching looping on.
    fn set_loop_edge(&mut self, start: bool, at: u32) {
        let changed = if start {
            self.transport.set_loop_start(&mut self.project, at)
        } else {
            self.transport.set_loop_end(&mut self.project, at)
        };
        if changed {
            self.send_loop();
        }
    }

    fn piano_roll(&mut self, ui: &mut egui::Ui) {
        let playhead = self.playhead_tick();
        let playing = self.playing();
        let snap = self.transport.snap;
        let hints = match self.roll.hints {
            true => hints::find(&self.project, self.selected),
            false => Vec::new(),
        };
        // The tools (MVP design §2.7), the one in use shown on; then the scale helper, ghost
        // notes, and the hints' count.
        ui.horizontal_wrapped(|ui| {
            let tools = [
                (Action::SelectTool, Tool::Select),
                (Action::DrawTool, Tool::Draw),
                (Action::EraseTool, Tool::Erase),
            ];
            for (action, tool) in tools {
                let button = IconButton::new(action).toggle(self.roll.tool == tool);
                if button.show(ui, Ok(())) {
                    self.roll.tool = tool;
                }
            }
            ui.separator();
            let bar = self.playhead_bar();
            keep_together(ui, "scale", |ui| {
                piano_roll::scale_menu(ui, &mut self.project, bar);
            });
            let snap_to_scale = Action::SnapToScale;
            let available = self.availability(snap_to_scale);
            if actions::toggle_button(ui, snap_to_scale, self.roll.snap_to_scale, available) {
                self.run(ui.ctx(), snap_to_scale);
            }
            ui.separator();
            if actions::toggle_button(ui, Action::GhostNotes, self.roll.ghosts, Ok(())) {
                self.run(ui.ctx(), Action::GhostNotes);
            }
            if self.roll.hints {
                self.hint_menu(ui, &hints);
            }
        });
        let helper = self.chord_helper_shown().then(|| self.chord_helper(ui));
        if pressed_in(ui) {
            self.edit_target = EditTarget::Notes;
        }
        let out = PianoRoll::new(&mut self.roll, &mut self.project, self.selected)
            .snap(snap)
            .playhead(playhead)
            .follow(playing)
            .held(&self.holds)
            .hints(&hints)
            .show(ui);
        // The chord helper works on the grid under it, so a lesson's step spotlights both,
        // and its card keeps clear of the two.
        if let Some(row) = helper {
            let pane = ui.min_rect();
            let area = egui::Rect::from_min_max(row.min, egui::pos2(pane.right(), pane.bottom()));
            tours::spot(ui, Spot::ChordHelper, area);
        }
        if out.placed {
            self.label_placed();
        }
        if out.notes_changed {
            self.send_song();
        }
        self.ruler(&out.ruler);
        self.heard.hear(&out.audition);
        self.notes.extend(out.audition);
    }

    /// The shown track's hints (beta design §6.6), counted quietly in a menu that lists each
    /// once, with the notes it marks, to dismiss for the song; and Show dismissed hints. Not
    /// there while there are neither.
    fn hint_menu(&mut self, ui: &mut egui::Ui, hints: &[NoteHint]) {
        let mut listed: Vec<&NoteHint> = Vec::new();
        for hint in hints {
            if !listed.iter().any(|l| l.hint == hint.hint) {
                listed.push(hint);
            }
        }
        let dismissed = !self.project.dismissed_hints().is_empty();
        if listed.is_empty() && !dismissed {
            return;
        }
        let count = match listed.len() {
            0 => "No hints".to_owned(),
            1 => "1 hint".to_owned(),
            n => format!("{n} hints"),
        };
        let muted = theme::palette(ui.visuals()).muted;
        let menu = ui.menu_button(RichText::new(&count).color(muted), |ui| {
            ui.set_max_width(320.0);
            for hint in &listed {
                ui.label(&hint.text);
                ui.horizontal(|ui| {
                    let label = format!("Dismiss {}", hint.name);
                    let button = ui.button("Dismiss");
                    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
                    let help = "Stops marking it in this song. Undo, or Show dismissed hints, \
                                brings it back.";
                    if actions::describe(button, &label, help, Ok(())).clicked() {
                        self.project.dismiss_hint(hint.hint);
                    }
                    let marked = hints.iter().filter(|h| h.hint == hint.hint).count();
                    if marked > 1 {
                        ui.weak(format!("on {marked} notes"));
                    }
                });
                ui.separator();
            }
            if dismissed {
                let label = "Show dismissed hints";
                let help = "Marks again what the hints dismissed for this song marked.";
                if actions::describe(ui.button(label), label, help, Ok(())).clicked() {
                    self.project.restore_hints();
                }
            }
        });
        let help = "The hints on this track's notes: a note outside the song's key, or one a \
                    semitone from another track's note on a strong beat. They point things \
                    out; dismiss one to stop marking it in this song.";
        actions::describe(menu.response, &count, help, Ok(()));
    }

    /// The chord helper (beta design §6.5), drawn here alone, in a row of its own under the
    /// Piano roll's toolbar: the selected notes' chord, the inversion buttons, and the
    /// strip of the key's chords. Clicking one plays it, picks it and takes up the Draw
    /// tool, which places it. Returns where its row is.
    fn chord_helper(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let key = piano_roll::helper_key(&self.project, self.playhead_bar());
        let track = &self.project.tracks()[self.selected];
        let selected = self.roll.copy(track);
        let keys: Vec<u8> = selected.iter().map(|n| n.key).collect();
        // The selected chord is named in the key of its own bar.
        let named = match selected.iter().map(|n| n.start).min() {
            Some(start) => piano_roll::helper_key(&self.project, self.project.meter().bar(start)),
            None => key,
        };
        let row = ui.horizontal_wrapped(|ui| {
            keep_together(ui, "chord", |ui| {
                piano_roll::chord_name(ui, &keys, named.map(|(scale, _)| scale));
            });
            for action in [Action::PreviousInversion, Action::NextInversion] {
                if actions::button(ui, action, self.availability(action)) {
                    self.run(ui.ctx(), action);
                }
            }
            ui.separator();
            let roll = &mut self.roll;
            if let Some(chord) =
                piano_roll::chord_strip(ui, &mut roll.chord, &mut roll.sevenths, key)
            {
                self.roll.tool = Tool::Draw;
                let voicing = chord
                    .keys(MIDDLE_C)
                    .expect("middle C's octave is on the keyboard");
                let len = 4.0 * library::EIGHTH;
                self.play_keys(Previewer::Chord, &voicing, len, NEW_NOTE_VEL);
            }
        });
        row.response.rect
    }

    /// Names this frame's step for the picked chord placed: "Place C major".
    fn label_placed(&mut self) {
        if let Some(chord) = self.roll.chord {
            let key = piano_roll::helper_key(&self.project, self.playhead_bar());
            let words = piano_roll::chord_words(chord, key.map(|(scale, _)| scale));
            self.history.label(format!("Place {words}"));
        }
    }

    /// The Drum grid (beta design §6.4): the selected track's hits, each edit one undo step
    /// named for it; a row's name plays its drum.
    fn drum_grid(&mut self, ui: &mut egui::Ui) {
        let out = DrumGrid::new(&mut self.project, self.selected)
            .snap(self.transport.snap)
            .show(ui);
        if let Some(name) = out.edit {
            self.history.label(name);
            self.send_song();
        }
        if let Some(key) = out.play {
            let len = library::EIGHTH / 2.0;
            self.play_keys(Previewer::Drum, &[key], len, drum_grid::NORMAL);
        }
    }

    /// Plays `keys` together on the selected track's instrument, once, for `len` seconds,
    /// from the engine's preview slot for `who`, as the Library's previews play: past every
    /// track, so a recording doesn't take them, and a new preview cuts them off. The
    /// track's bake plays them, or one made here while that is on its way.
    fn play_keys(&mut self, who: Previewer, keys: &[u8], len: f64, vel: f32) {
        let Ok(audio) = &self.audio else {
            return;
        };
        let rate = audio.sample_rate as f32;
        let instrument = &self.project.tracks()[self.selected].instrument;
        let baked = match self.sent.get(instrument) {
            Some(baked) => Arc::clone(baked),
            None => Arc::new(self.baker.bake(instrument)),
        };
        let notes: Vec<_> = (keys.iter())
            .map(|&key| library::PhraseNote {
                start: 0.0,
                len,
                key,
                vel,
            })
            .collect();
        self.start_preview(who, baked, library::events(&notes, rate), None);
    }

    /// Plays `events` on `baked` from the engine's preview slot, through `mix` if it has
    /// one, for `who`: whatever played there stops, and is no longer its owner's to stop
    /// or show.
    fn start_preview(
        &mut self,
        who: Previewer,
        baked: Arc<BakedInstrument>,
        events: Arc<[Event]>,
        mix: Option<Arc<PreviewMix>>,
    ) {
        if let Ok(audio) = &mut self.audio {
            audio.set_instrument(PREVIEW_SLOT, baked);
            audio.preview(Some(events), mix);
            self.previewer = Some(who);
        }
    }

    /// Stops the preview slot if `who` played what it plays; another's sound plays on.
    fn stop_preview(&mut self, who: Previewer) {
        if self.previewer == Some(who)
            && let Ok(audio) = &mut self.audio
        {
            audio.preview(None, None);
            self.previewer = None;
        }
    }

    /// Whether the preview slot is playing `who`'s sound.
    fn previewing(&self, who: Previewer) -> bool {
        self.previewer == Some(who) && (self.audio.as_ref()).is_ok_and(|a| a.shared.is_previewing())
    }

    /// Arrange (MVP design §2.6): a toolbar with Insert bars, Delete bars, the range with
    /// Duplicate, and zoom; under it, every track's lane below the ruler.
    fn arrange(&mut self, ui: &mut egui::Ui) {
        tours::spot(ui, tours::Spot::Arrange, ui.max_rect());
        if pressed_in(ui) {
            self.edit_target = EditTarget::Range;
        }
        let playhead = self.playhead_tick();
        let playing = self.playing();
        let snap = self.transport.snap;
        let width = ui.available_width();
        ui.horizontal(|ui| {
            for action in [
                Action::InsertBars,
                Action::DeleteBars,
                Action::AddTempoChange,
                Action::AddSignatureChange,
            ] {
                if actions::button(ui, action, self.availability(action)) {
                    self.run(ui.ctx(), action);
                }
            }
            ui.separator();
            let muted = theme::palette(ui.visuals()).muted;
            match self.arrange.range {
                Some(range) => {
                    let meter = self.project.meter();
                    let bars = format!(
                        "{}–{}",
                        position_text(range.start, meter),
                        position_text(range.end, meter)
                    );
                    let tracks = match range.last - range.first + 1 {
                        1 => "on 1 track".to_owned(),
                        n => format!("on {n} tracks"),
                    };
                    ui.label(RichText::new("Selection").color(muted));
                    ui.label(RichText::new(bars).font(theme::number_font()));
                    ui.label(RichText::new(tracks).color(muted));
                    // The toolbar's Duplicate is Arrange's, whichever view was used last.
                    if actions::button(ui, Action::Duplicate, Ok(())) {
                        self.edit_target = EditTarget::Range;
                        self.run(ui.ctx(), Action::Duplicate);
                    }
                }
                None => {
                    ui.label(RichText::new("Drag across the lanes to select bars").color(muted));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (action, factor) in [(Action::ZoomTimeIn, 1.25), (Action::ZoomTimeOut, 0.8)] {
                    if IconButton::new(action).show(ui, Ok(())) {
                        self.arrange.zoom_by(factor, width);
                    }
                }
            });
        });
        let explanation = self.explanation().filter(|_| self.show_explanation);
        // The pane's width, however wide the toolbar above, so nothing goes past its edge.
        let size = egui::vec2(width, ui.available_height());
        let arrange = |ui: &mut egui::Ui| {
            Arrange::new(&mut self.arrange, &mut self.project, self.selected)
                .snap(snap)
                .playhead(playhead)
                .follow(playing)
                .recording(self.take.is_some())
                .explain(explanation)
                .show(ui)
        };
        let out = ui.allocate_ui(size, arrange).inner;
        if out.hide_explanation {
            self.run(ui.ctx(), Action::SongExplanation);
        }
        if out.signature_changed {
            self.send_song();
        }
        if out.automation_changed {
            self.automation_changed();
        }
        if out.tempo_changed {
            self.tempo_changed();
        }
        // A preset file dialog's file goes to the selected track: keep that track.
        if let Some(track) = out.select_track
            && track != self.selected
            && !self.editor.dialog_open()
        {
            self.selected = track;
            self.selection_changed();
        }
        if let Some((_, tick)) = out.open_in_piano_roll {
            // The Piano roll comes forward with that beat a beat in from its left edge.
            self.reveal = Some(Tab::PianoRoll);
            let beat = self.project.meter().at(tick).signature.beat();
            self.roll.left = f64::from(tick.saturating_sub(beat));
        }
        self.ruler(&out.ruler);
        if out.start_screen {
            self.run(ui.ctx(), Action::StartScreen);
        }
    }

    /// Acts on what a view's ruler did: the song's end or the loop dragged, a loop edge set
    /// from its menu, or a seek.
    fn ruler(&mut self, ruler: &RulerOutput) {
        if ruler.length_changed {
            self.send_song();
        }
        if ruler.loop_changed {
            self.send_loop();
        }
        if let Some(at) = ruler.set_loop_start {
            self.set_loop_edge(true, at);
        }
        if let Some(at) = ruler.set_loop_end {
            self.set_loop_edge(false, at);
        }
        let tempo = self.project.tempo().map(self.sample_rate());
        if let Some(tick) = ruler.seek
            && let Ok(audio) = &mut self.audio
        {
            audio.seek(tempo.sample(tick));
        }
    }

    fn track_list(&mut self, ui: &mut egui::Ui) {
        tours::spot(ui, tours::Spot::TrackList, ui.max_rect());
        let dt = ui.input(|i| i.unstable_dt);
        let audio = self.audio.as_ref().ok();
        let peak = |track| audio.map_or(0.0, |a| a.shared.track_peak(track));
        let locked = self.editor.dialog_open();
        self.tracks.recording = self.take.is_some();
        let out = self
            .tracks
            .show(ui, &mut self.project, &mut self.selected, peak, dt, locked);
        // A range names tracks by place, which a move or a deletion changes.
        if out.removed.is_some() || out.moved.is_some() {
            self.arrange.range = None;
        }
        if let Some(track) = out.removed {
            self.remove_track(track);
        } else if let Some((from, to)) = out.moved {
            self.move_track(from, to);
        } else if out.added {
            // At the end, so the other tracks keep their places in the engine.
            self.send_instrument(self.project.tracks().len() - 1);
            self.send_song();
            self.send_mix();
            self.selection_changed();
        } else if out.selected_changed {
            self.selection_changed();
        }
        if out.mix_changed {
            self.send_mix();
        }
    }

    /// Track `track` is gone from the project. The Piano roll's selection goes too: its
    /// indices were the removed track's, and the track now in its place would take them.
    /// The engine releases the removed track's notes and moves the later tracks down one
    /// slot with their sounding notes (design §6), then gets the mix, which a removed solo
    /// changes; the Sound view starts at the newly selected track's first zone. If the
    /// command didn't fit in the queue, every track is sent again.
    fn remove_track(&mut self, track: usize) {
        self.roll.deselect();
        self.mixer.track_removed(track);
        self.arrange.track_removed(track);
        let moved = match &mut self.audio {
            Ok(audio) => {
                let song = self.project.compile(audio.sample_rate as f32);
                audio.remove_track(track, Arc::new(song))
            }
            Err(_) => false,
        };
        if moved {
            self.send_mix();
        } else {
            self.resend_tracks();
        }
        self.selection_changed();
    }

    /// Track `from` went to place `to` in the project. The engine moves it with its
    /// sounding notes, instrument and mix (MVP design §2.5). If the command didn't fit in
    /// the queue, every track is sent again.
    fn move_track(&mut self, from: usize, to: usize) {
        self.mixer.track_moved(from, to);
        self.arrange.track_moved(from, to);
        let moved = match &mut self.audio {
            Ok(audio) => {
                let song = self.project.compile(audio.sample_rate as f32);
                audio.move_track(from, to, Arc::new(song))
            }
            Err(_) => false,
        };
        if !moved {
            self.resend_tracks();
        }
    }

    /// The status bar: the audio device and anything amiss with it, the load and voices
    /// sounding, what the computer keyboard plays, and on the right, `hint`: how to use
    /// the canvas under the pointer.
    fn status(&self, ui: &mut egui::Ui, hint: Option<&'static str>) {
        ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
        match &self.audio {
            Ok(audio) => {
                let buffer = audio
                    .buffer
                    .map_or_else(String::new, |frames| format!(" · {frames} frames"));
                ui.label(format!(
                    "{} on {} · {} Hz{buffer}",
                    audio.device, audio.host, audio.sample_rate
                ));
                if let Some(notice) = &audio.notice {
                    ui.colored_label(ui.visuals().warn_fg_color, notice);
                }
                ui.separator();
                readouts(
                    ui,
                    audio.shared.callback_load(),
                    audio.shared.active_voices(),
                );
                let errors = audio.health.errors.load(Ordering::Relaxed);
                if errors > 0 {
                    ui.separator();
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("{errors} stream errors"),
                    );
                }
                if audio.health.realtime_denied.load(Ordering::Relaxed) {
                    ui.separator();
                    let help = "The system refused the audio thread real-time priority, so \
                                playback may glitch while the computer is busy.";
                    ui.colored_label(ui.visuals().warn_fg_color, "No real-time priority")
                        .on_hover_text(help);
                }
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("No audio: {e}"));
            }
        }
        if self.settings.keyboard_piano {
            ui.separator();
            let octave = self.piano.octave();
            ui.label(format!("A–K play C{octave}–C{} · Z/X octave", octave + 1));
        }
        if let Some(version) = self.update.newer() {
            ui.separator();
            ui.label(format!("Version {version} is out"));
            let label = "Download";
            let page = format!("{}/download/", update::SITE);
            let link = egui::Hyperlink::from_label_and_url(label, page).open_in_new_tab(true);
            let help = "Opens the download page in your browser. This version keeps working.";
            actions::describe(ui.add(link), label, help, Ok(()));
        }
        if let Some(hint) = hint {
            let muted = theme::palette(ui.visuals()).muted;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(hint).color(muted)).truncate());
            });
        }
    }

    /// The Sound tab: the selected track's instrument (MVP design §2.9). It is copied
    /// first if a snapshot, such as the last save, shares it. While a background bake of
    /// it is on its way, the copy is kept only if edited, as the bake finds its track by
    /// the instrument it was baked from. An unedited copy keeps the bake sent for the
    /// instrument. The audition strip's notes play at the edited zone's velocity.
    fn sound(&mut self, ui: &mut egui::Ui) {
        let selected = self.selected;
        let playhead = self.playhead_tick();
        let track = self.project.track_mut(selected).expect("a selected track");
        let waiting =
            (self.bakes.waiting_for(&track.instrument)).then(|| Arc::clone(&track.instrument));
        let name = name_stand_in(&track.name, selected).unwrap_or_else(|| track.name.clone());
        // The LFO lanes' places at the playhead lock the knobs they set.
        let at = playhead.unwrap_or(0.0);
        let lanes = track.automation();
        let lfo_lanes = std::array::from_fn(|n| LfoLanes {
            rate: lanes.line(Param::LfoRate(n as u8)).value(at),
            depth: lanes.line(Param::LfoDepth(n as u8)).value(at),
        });
        let owner = Owner {
            name: &name,
            colour: theme::track_colour(track.colour),
            lfo_lanes,
        };
        let before = Arc::as_ptr(&track.instrument);
        let instrument = Arc::make_mut(&mut track.instrument);
        let out = self.editor.show(ui, instrument, &owner, &self.holds);
        match out.change {
            Change::Unchanged => match waiting {
                Some(waiting) => track.instrument = waiting,
                None => self.sent.moved(before, &track.instrument),
            },
            Change::Edited => self.send_instrument(selected),
            Change::Opened => self.queue_instrument(selected),
        }
        self.heard.hear(&out.audition);
        self.zone_notes.extend(out.audition);
        self.zone_velocity = out.velocity;
        self.sound_gesture = out.gesture;
        if out.pick {
            self.show_library();
        }
        if let Some(path) = out.saved {
            self.library.refresh();
            if let Some(saved) = self.library.saved(&path) {
                self.saves += 1;
                self.saved = Some(Arc::clone(saved));
            }
        }
    }

    /// Brings the Library forward, opening it if it is closed, with its search field
    /// taking the keyboard: Pick from Library.
    fn show_library(&mut self) {
        self.reveal = Some(Tab::Library);
        self.library.focus_search();
    }

    /// The Library tab (MVP design §2.11): clicking an instrument tries it, and using one
    /// gives the selected track a copy.
    fn library(&mut self, ui: &mut egui::Ui) {
        let track = &self.project.tracks()[self.selected];
        let name = name_stand_in(&track.name, self.selected).unwrap_or_else(|| track.name.clone());
        let previewing = self.previewing(Previewer::Library);
        let situation = Situation {
            track: &name,
            previewing,
        };
        let out = self.library.show(ui, &situation);
        if let Some(entry) = out.try_entry {
            self.preview(entry);
        }
        if out.stop {
            self.stop_preview(Previewer::Library);
        }
        if let Some(entry) = out.use_entry {
            self.use_instrument(entry, self.selected);
        }
    }

    /// Plays the Library's entry `entry` from the engine's preview slot, past every
    /// track: its instrument, baked here as an edit is (or the bake kept from trying it
    /// last), then its phrase.
    fn preview(&mut self, entry: usize) {
        let Ok(audio) = &self.audio else {
            return;
        };
        let rate = audio.sample_rate as f32;
        let Some((instrument, phrase)) = self.library.preview(entry, rate) else {
            return;
        };
        let baked = match &self.preview_bake {
            Some((kept, baked)) if Arc::ptr_eq(kept, &instrument) => Arc::clone(baked),
            _ => {
                let baked = Arc::new(self.baker.bake(&instrument));
                self.preview_bake = Some((instrument, Arc::clone(&baked)));
                baked
            }
        };
        self.start_preview(Previewer::Library, baked, phrase, None);
    }

    /// Gives track `track` its own copy of the Library's entry `entry`, as one undo step
    /// named for it. The engine plays it at once with the bake of its preview, if it was
    /// tried, or else once the bake worker has baked it; meanwhile the track keeps its
    /// sound.
    fn use_instrument(&mut self, entry: usize, track: usize) {
        let Some(instrument) = self.library.read(entry) else {
            return;
        };
        let Some(held) = self.project.track_mut(track) else {
            return;
        };
        let copy = Arc::new(Instrument::clone(&instrument));
        held.instrument = Arc::clone(&copy);
        self.history.label(format!("Use {}", copy.name));
        if track == self.selected {
            self.selection_changed();
        }
        let previewed = (self.preview_bake.as_ref())
            .filter(|(kept, _)| Arc::ptr_eq(kept, &instrument))
            .map(|(_, baked)| Arc::clone(baked));
        match previewed {
            Some(baked) => self.deliver(&copy, &baked),
            None => self.queue_instrument(track),
        }
    }

    /// The Mixer tab (MVP design §2.10): a strip per track, the returns and the master.
    /// What it changes goes to the engine; selecting a strip selects its track, except
    /// while an instrument file dialog waits for the selected one.
    fn mixer(&mut self, ui: &mut egui::Ui) {
        let dt = ui.input(|i| i.unstable_dt);
        let levels = (self.audio.as_ref()).map_or_else(
            |_| Levels::default(),
            |a| Levels::read(&a.shared, &a.loudness),
        );
        let locked = self.editor.dialog_open();
        let bpm = self.tempo_at_playhead().bpm;
        let playhead = self.playhead_tick().unwrap_or(0.0);
        if let Ok(audio) = &mut self.audio {
            let rate = audio.sample_rate as f32;
            self.mixer.hear(audio.spectrum(), rate);
        }
        let out = self.mixer.show(
            ui,
            &mut self.project,
            &mut self.selected,
            &levels,
            dt,
            bpm,
            playhead,
            locked,
        );
        if out.selected {
            self.selection_changed();
        }
        if let Some(step) = out.step {
            self.history.label(step);
        }
        if out.mix && out.returns {
            // A return added or removed: the send lines move with the sends, so the song
            // goes with the strips.
            self.automation_changed();
        } else if out.mix {
            self.send_mix();
        }
        if out.returns {
            self.send_returns();
        }
        if out.master {
            self.send_master();
        }
    }

    /// The window: the transport bar, the status bar and the track list around the dock,
    /// and the About and Settings windows when they are open.
    fn draw(&mut self, ui: &mut egui::Ui) {
        let look = self.settings.look();
        if self.look != Some(look) {
            // The styles change from the next frame on.
            theme::apply(ui.ctx(), look);
            self.look = Some(look);
            ui.ctx().request_repaint();
        }
        self.update.poll(ui.ctx(), &mut self.settings);
        let crashes_allowed = self.settings.send_crash_reports;
        self.reports.launch(ui.ctx(), crashes_allowed);
        // MIDI keyboards come and go, and the keys they hold light up. The engine plays
        // their notes itself. Like the computer keyboard, during a tour or lesson step they
        // play only for a step that plays notes; a key pressed for another says so on the
        // card.
        self.midi.set_plays(self.tours.plays_keys());
        if self.midi.refused() {
            self.tours.refuse();
        }
        self.midi
            .refresh(&self.settings.midi_input, ui.ctx(), Instant::now());
        for event in self.midi.events() {
            self.holds.midi(event);
            match event {
                MidiEvent::NoteOn { key, .. } => self.heard.on(key),
                MidiEvent::NoteOff { key } => self.heard.off(key),
                MidiEvent::Pedal(_) => {}
            }
        }
        // A recording that has ended joins the armed track before the views draw it.
        self.collect_take();
        // The status bar is laid out before the dock, so it shows the hint a canvas gave
        // in the last frame, and another frame follows when this one's differs.
        let hint = actions::take_status_hint(ui.ctx());
        // Closing the window asks first about unsaved changes (MVP design §2.13).
        if ui.input(|i| i.viewport().close_requested()) && !self.files.may_close(&self.project) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // Before the File menu, whose question about unsaved changes shows on top of it. A
        // crash since the last launch is asked about first, alone; then the first launch
        // asks the assist level: it decides what the song opened shows.
        let locked = self.editor.dialog_open();
        if self.crash_sheet.is_open() {
            let endpoint = self.reports.endpoint.as_deref();
            self.crash_sheet
                .show(ui.ctx(), &mut self.settings, endpoint);
        } else if self.settings.assist.is_none() {
            if let Some(level) = assist::ask(ui.ctx()) {
                self.settings.assist = Some(level);
                self.apply_assist();
            }
        } else if self.start.show(
            ui.ctx(),
            &mut self.files,
            &mut self.library,
            &mut self.project,
            locked,
            &mut self.tours,
        ) {
            self.project_replaced();
        }
        egui::Panel::top("transport").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| self.status(ui, hint));
        });
        egui::Panel::left("tracks")
            .resizable(true)
            .default_size(200.0)
            .min_size(150.0)
            .show(ui, |ui| self.track_list(ui));
        let background = theme::palette(ui.visuals()).background;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(background)
                    .inner_margin(egui::Margin::same(dock::GAP as i8)),
            )
            .show(ui, |ui| self.dock_area(ui));
        // An instrument dragged from the Library onto a track, in the track list, Arrange's
        // headers or the Mixer.
        if let Some(dropped) = library::take_drop(ui.ctx()) {
            self.use_instrument(dropped.entry, dropped.track);
        }
        if actions::status_hint_now(ui.ctx()) != hint {
            ui.ctx().request_repaint();
        }
        let window = egui::Id::unique("about window");
        egui::Window::new("About")
            .id(window)
            .open(&mut self.about)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ui.ctx().content_rect().center())
            .show(ui.ctx(), |ui| about(ui, self.store));
        widgets::name_title_bar(ui.ctx(), window, "About");
        let octave = self.piano.octave();
        shortcuts::show(ui.ctx(), &mut self.shortcuts, octave);
        let endpoint = self.reports.endpoint.as_deref();
        self.feedback.show(ui.ctx(), &self.reports.outbox, endpoint);
        let recording = self.take.is_some();
        let level = self.settings.assist;
        if self.settings_window.show(
            ui.ctx(),
            &mut self.settings,
            &self.audio,
            &self.midi,
            recording,
            self.store,
        ) {
            self.restart_audio();
        }
        if self.settings.assist != level {
            self.apply_assist();
        }
        // A note placed past the end, by any editor, takes the end to its bar, in the
        // same undo step (MVP design §2.8).
        if self.project.fit_length() {
            self.send_song();
        }
        // A gesture is under way while a button is held, a text field has focus, a knob,
        // fader or slider keeps the focus it had, or the Sound view's wheel is turning a
        // noise band's Q, which takes many frames. A step's check waits for it to end, as
        // the history does before taking it as one step.
        let ctx = ui.ctx().clone();
        let wheeling = std::mem::take(&mut self.sound_gesture);
        let focus = actions::focus(&ctx);
        let focused = ctx.memory(|m| m.focused());
        let kept = focused == std::mem::replace(&mut self.focused, focused);
        let turning = focus == actions::Focus::Control
            && kept
            && (focused.and_then(|id| ctx.read_response(id)))
                .is_some_and(|r| r.sense.senses_drag());
        let gesture = wheeling
            || turning
            || focus == actions::Focus::Text
            || ui.input(|i| i.pointer.any_down());
        self.tour(ui.ctx(), !gesture);
        // The step may have changed this frame (Next, Back, Exit, a lesson begun): MIDI
        // keyboards follow it at once, not from the next frame.
        self.midi.set_plays(self.tours.plays_keys());
        // MIDI keyboards play the armed track while recording, else the selected one, and
        // the metronome clicks as set.
        let target = self.play_target();
        if let Ok(audio) = &mut self.audio {
            audio.set_midi_target(target);
            audio.set_metronome(self.settings.metronome);
        }
        self.history.record(&self.project, gesture);
        self.tell_revision();
        focus_ring(&ctx);
    }

    /// The guided tour or lesson under way (MVP design §2.12, beta design §6.2), seeing
    /// what the app has done, its step's check run once an edit is `settled`; a step
    /// beginning brings its tab forward, opening it if it is closed. A Listen button plays
    /// its example, and leaving its step stops it. While Send feedback… is open, its card
    /// and spotlight wait unseen, its step where it was, so one thing is on screen at a
    /// time.
    fn tour(&mut self, ctx: &egui::Context, settled: bool) {
        if self.feedback.is_open() {
            self.tours.wait(ctx);
            return;
        }
        let last_play = self.current_play();
        let seen = Seen {
            project: Cow::Borrowed(&self.project),
            selected: self.selected,
            heard: Cow::Borrowed(&self.heard),
            plays: self.plays,
            playing: self.playing(),
            range: self.arrange.range,
            exports: self.files.exports(),
            export_loudness: self.files.export_loudness(),
            last_play,
            unsaved: self.files.unsaved(&self.project),
            keyboards: self.midi.open().count(),
            saves: self.saves,
            saved: self.saved.clone(),
            sevenths: self.roll.sevenths,
        };
        let asking = self.files.availability(Action::New, false).is_err();
        let shown = self.tours.show(ctx, &seen, asking, settled);
        if let Some(tab) = shown.tab {
            dock::open(&mut self.dock, tab);
        }
        if let Some(example) = shown.listen {
            self.listen(&example);
        }
        if shown.hush {
            self.stop_preview(Previewer::Listen);
        }
        self.lesson_ended();
    }

    /// Arranges the dock as the lesson just started wants it, keeping the dock it found
    /// for its end; a lesson started from another keeps the first one's.
    fn arrange_for_lesson(&mut self) {
        let (Some(layout), Some(before)) = (self.lesson_layout.take(), &mut self.before_lesson)
        else {
            return;
        };
        let dock = std::mem::replace(&mut self.dock, layout.dock());
        let arranged = dock::arrangement(&self.dock);
        match &mut before.dock {
            Some((_, set)) => *set = arranged,
            None => before.dock = Some((dock, arranged)),
        }
    }

    /// Once no lesson is under way (finished, exited, or its song replaced by another, a
    /// tour's included), the view the lesson set goes back to what it was before, and the
    /// dock too, unless you rearranged its panes during the lesson: then yours stays.
    fn lesson_ended(&mut self) {
        if self.tours.lesson().is_some() {
            return;
        }
        if let Some(before) = self.before_lesson.take() {
            self.roll.left = before.left;
            self.roll.top = before.top;
            self.roll.zoom = before.zoom;
            self.roll.note_len = before.note_len;
            self.transport.snap = before.snap;
            if let Some(tool) = before.tool {
                self.roll.tool = tool;
            }
            // `save` keeps the same dock while the lesson runs.
            if let Some((dock, arranged)) = before.dock
                && dock::arrangement(&self.dock) == arranged
            {
                self.dock = dock;
            }
        }
    }

    /// Whether the chord helper's row shows: as the user switched it, or while a lesson
    /// needs it (`lessons::View::chord_helper`), whatever the assist level, leaving the
    /// user's switch as it was.
    fn chord_helper_shown(&self) -> bool {
        self.roll.chord_helper || self.tours.lesson().is_some_and(|l| l.view.chord_helper)
    }

    /// Plays a lesson's example from the engine's preview slot, as the Library's previews
    /// play: its song's first track's notes, timed by its tempo, with that track's
    /// instrument, past every track of the song open; a mixed example through that track's
    /// strip and its song's returns and master.
    // shortcut: one instrument per example, the preview slot's; an example needing a band
    // needs more preview slots in the engine.
    fn listen(&mut self, example: &lessons::Example) {
        let Ok(audio) = &self.audio else {
            return;
        };
        let song = (example.song)();
        let rate = audio.sample_rate as f32;
        let events = song.compile(rate).events(0).into();
        let mix = example.mixed.then(|| {
            Arc::new(PreviewMix {
                strip: song.tracks()[0].strip(song.any_solo(), rate),
                returns: song.return_params(rate),
                master: song.master_params(rate),
            })
        });
        // The examples share their instruments with the lesson's song, so the bake sent for
        // its tracks is usually there.
        let instrument = &song.tracks()[0].instrument;
        let baked = match self.sent.get(instrument) {
            Some(baked) => Arc::clone(baked),
            None => Arc::new(self.baker.bake(instrument)),
        };
        self.start_preview(Previewer::Listen, baked, events, mix);
    }

    /// The Learn tab (beta design §6.2): a lesson clicked starts on its own song, asking
    /// first about unsaved changes.
    fn learn(&mut self, ui: &mut egui::Ui) {
        // While a tour or lesson runs, another can't start over it, whatever its step.
        let running = self.tours.running();
        let chosen = ui
            .add_enabled_ui(!running, |ui| lessons::learn(ui, &self.tours))
            .inner;
        if let Some(lesson) = chosen
            && self.tours.start(
                Course::Lesson(lesson),
                ui.ctx(),
                &mut self.files,
                &mut self.project,
            )
        {
            self.project_replaced();
        }
    }

    /// The dock and its tabs.
    fn dock_area(&mut self, ui: &mut egui::Ui) {
        let style = dock::style(ui.style());
        // The tabs draw with the rest of the app, so the dock state is set aside while
        // the dock area shows it.
        let mut state = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        let active = dock::active_tabs(&state);
        // egui_dock leaves its splitters unnamed, and builds them where we can't name them.
        // `name_inputs` names every unnamed input the dock adds; the views inside are
        // checked on their own in their tests, so the splitters are what it names.
        ui.name_inputs("Resize panes", |ui| {
            DockArea::new(&mut state)
                .style(style)
                .show_add_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, &mut Views { app: self, active });
        });
        self.dock = state;
        self.arrange_for_lesson();
        if let Some(tab) = self.reveal.take() {
            dock::open(&mut self.dock, tab);
        }
        // Out of sight, Arrange's range is no longer what the Edit commands act on.
        if !dock::in_sight(&self.dock, Tab::Arrange) {
            self.edit_target = EditTarget::Notes;
        }
        // Out of sight, the Mixer's spectrum takes nothing from the engine.
        if let Ok(audio) = &mut self.audio {
            let shown = dock::in_sight(&self.dock, Tab::Mixer);
            audio.set_tap(self.mixer.tap().filter(|_| shown));
        }
    }
}

/// What the dock shows in each tab, and how each tab button looks.
struct Views<'a> {
    app: &'a mut App,
    /// Each pane's active tab, which gets the accent line under its name.
    active: Vec<Tab>,
}

impl TabViewer for Views<'_> {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::unique(*tab)
    }

    /// The tab's icon, then its name, both in the colour the dock gives the tab.
    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        let mut job = LayoutJob::default();
        let colour = Color32::PLACEHOLDER;
        job.append(
            tab.icon().codepoint,
            0.0,
            TextFormat::simple(
                FontId::new(theme::INLINE_ICON_SIZE, tab.icon().font_family()),
                colour,
            ),
        );
        job.append(
            tab.title(),
            6.0,
            TextFormat::simple(FontId::proportional(theme::TEXT_SIZE), colour),
        );
        job.into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Tab) {
        match tab {
            Tab::Arrange => self.app.arrange(ui),
            Tab::PianoRoll => self.app.piano_roll(ui),
            Tab::DrumGrid => self.app.drum_grid(ui),
            Tab::Sound => self.app.sound(ui),
            Tab::Mixer => self.app.mixer(ui),
            Tab::Library => self.app.library(ui),
            Tab::Learn => self.app.learn(ui),
        }
    }

    /// Names the tab by its title alone (not its icon's glyph), explains it in a tooltip,
    /// and underlines the active tab of each pane with the accent.
    fn on_tab_button(&mut self, tab: &mut Tab, response: &egui::Response) {
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tab.title()));
        actions::describe(response.clone(), tab.title(), tab.help(), Ok(()));
        if self.active.contains(tab) {
            let accent = theme::palette(&response.ctx.global_style().visuals).accent;
            let rect = response.rect;
            response.ctx.layer_painter(response.layer_id).hline(
                rect.x_range().shrink(6.0),
                rect.bottom() - 1.0,
                Stroke::new(2.0, accent),
            );
        }
    }

    /// Tabs stay docked: a tab dragged out of the dock goes back where it was.
    fn allowed_in_windows(&self, _tab: &mut Tab) -> bool {
        false
    }

    /// Arrange, the piano roll, the Drum grid, Sound, the Library and the Mixer scroll
    /// themselves (Sound keeps its audition strip in place below what scrolls, and the
    /// Mixer its master strip beside what scrolls); Learn scrolls up and down.
    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] {
        match tab {
            Tab::Arrange
            | Tab::PianoRoll
            | Tab::DrumGrid
            | Tab::Sound
            | Tab::Library
            | Tab::Mixer => [false, false],
            Tab::Learn => [false, true],
        }
    }
}

/// The audio thread's load (a fraction of each buffer's time) and the voices sounding,
/// as readouts that keep their width (design §2.2): each value in the number font,
/// padded to the widest it gets, so what follows them stays put as they change.
fn readouts(ui: &mut egui::Ui, load: f32, voices: u32) {
    let percent = (100.0 * load).round().clamp(0.0, 999.0) as u32;
    readout(ui, "load", &format!("{percent:>3} %"));
    ui.separator();
    readout(ui, "voices", &format!("{voices:>3}"));
}

/// `caption` in the body font, then `value` in the number font.
fn readout(ui: &mut egui::Ui, caption: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(caption);
        ui.label(egui::RichText::new(value).font(theme::number_font()));
    });
}

/// Whether a pointer button went down over `ui` this frame: the view is the one used last.
fn pressed_in(ui: &egui::Ui) -> bool {
    ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect())
}

/// The recordings the library's instruments are measured from, with their credits and
/// licences (MVP design §5.5).
const SOURCES: &str = include_str!("../../../library/SOURCES.md");

/// The About window's contents: the app, its version, the store it came from, its licence
/// and source, and its credits, the recordings' among them.
fn about(ui: &mut egui::Ui, store: Option<Store>) {
    ui.set_max_width(560.0);
    ui.label(RichText::new(crate::APP_NAME).font(theme::heading_font()));
    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
    if let Some(store) = store {
        ui.label(format!("From {}", store.name()));
    }
    ui.add_space(8.0);
    ui.label(
        "TinkerTone is free software under the GNU GPL, version 3 or later. It comes with no \
         warranty.",
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Its source:");
        ui.hyperlink("https://github.com/dinushkasam/tinkertone");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("The licence, also in the LICENSE file that comes with the app:");
        ui.hyperlink("https://www.gnu.org/licenses/gpl-3.0.html");
    });
    ui.add_space(8.0);
    ui.label("Text in Inter and JetBrains Mono, under the SIL Open Font License 1.1.");
    ui.label("Icons from Material Symbols, under the Apache License 2.0.");
    ui.label("The libraries it is built with, and their licences: THIRD-PARTY-LICENSES.md, beside the app.");
    // The LAME loaded, which may be a user's own build in place of the app's.
    let lame = match crate::export::lame() {
        Ok(lame) => format!("MP3 files are encoded by LAME {}", lame.version()),
        Err(reason) => format!("MP3 export is unavailable ({reason}); it uses LAME"),
    };
    ui.label(format!(
        "{lame} (lame.sourceforge.io), a separate library beside the app, under the GNU \
         Lesser General Public License 2.0 or later: LAME.md, beside the app, says where its \
         source is and how to use your own build of it."
    ));
    ui.add_space(8.0);
    // The text keeps clear of the scroll bar, which floats over the area's right edge.
    egui::ScrollArea::vertical()
        .max_height(360.0)
        .content_margin(egui::Margin {
            right: 3 * theme::GRID as i8,
            ..egui::Margin::ZERO
        })
        .show(ui, sources);
}

/// `SOURCES.md` as text: headings in the heading font, list items indented with a
/// bullet, Markdown's `**` and backticks dropped, and a link ending a line clickable.
fn sources(ui: &mut egui::Ui) {
    for line in SOURCES.lines() {
        let text = line.trim_start();
        if text.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if text.starts_with('#') {
            let heading = text.trim_start_matches('#').trim();
            ui.label(RichText::new(heading).font(theme::heading_font()));
            continue;
        }
        let depth = (line.len() - text.len()) / 2;
        let (bullet, text) = match text.strip_prefix("- ") {
            Some(item) => ("• ", item),
            None => ("", text),
        };
        let (words, link) = match text.strip_suffix('>').and_then(|t| t.rsplit_once(" <")) {
            Some((words, url)) if url.starts_with("http") => (words, Some(url)),
            _ => (text, None),
        };
        let words = words.replace("**", "").replace('`', "");
        ui.horizontal_wrapped(|ui| {
            ui.add_space(depth as f32 * 16.0);
            ui.label(format!("{bullet}{words}"));
            if let Some(url) = link {
                ui.hyperlink(url);
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.read_keyboard(&ctx);
        // Before drawing, so the key strip lights up the keys played this frame.
        self.audition();
        self.receive_bakes();
        if let Ok(audio) = &mut self.audio {
            audio.pump();
        }
        self.draw(ui);
        self.audition();
        // The Mixer's meters and spectrum move only while it is in sight.
        let mixer_moving = dock::in_sight(&self.dock, Tab::Mixer) && self.mixer.meters_moving();
        let meters_moving =
            self.tracks.meters_moving() || self.master_meter.is_moving() || mixer_moving;
        if self.playing() || self.take.is_some() || meters_moving {
            ctx.request_repaint();
        } else {
            // Keeps the load and voice count current.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.bakes.busy() {
            ctx.request_repaint_after(BAKE_POLL);
        }
    }

    /// With Reduce motion on, a turn of the wheel scrolls all its way at once.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if self.settings.reduce_motion {
            let line = ctx.options(|o| o.input_options.line_scroll_speed);
            wheel_at_once(&mut raw_input.events, line, ctx.content_rect().height());
        }
    }

    /// Keeps the settings, the dock's layout, the recent songs, the export format chosen
    /// last, the Library's favourites and the tours' and lessons' progress; eframe keeps
    /// egui's memory (panel sizes, theme and zoom). The lesson under way doesn't survive a
    /// restart, so the dock kept is the one it would put back (`App::lesson_ended`).
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, settings::STORAGE_KEY, &self.settings);
        let dock = match &self.before_lesson {
            Some(BeforeLesson {
                dock: Some((dock, arranged)),
                ..
            }) if dock::arrangement(&self.dock) == *arranged => dock,
            _ => &self.dock,
        };
        eframe::set_value(storage, dock::STORAGE_KEY, dock);
        eframe::set_value(storage, file_menu::STORAGE_KEY, &self.files.recent());
        eframe::set_value(storage, file_menu::FORMAT_KEY, &self.files.format());
        eframe::set_value(storage, library::STORAGE_KEY, self.library.favourites());
        eframe::set_value(storage, tours::STORAGE_KEY, self.tours.progress());
        eframe::set_value(storage, lessons::STORAGE_KEY, self.tours.lesson_progress());
    }
}

/// egui eases a wheel's turn in over about 0.1 s, but takes a turn of under 8 points as it
/// comes: so each turn in `events` goes in as such turns, a line being `line` points and a
/// page `page`.
fn wheel_at_once(events: &mut Vec<egui::Event>, line: f32, page: f32) {
    use egui::MouseWheelUnit;
    let mut i = 0;
    while i < events.len() {
        let egui::Event::MouseWheel {
            unit,
            delta,
            phase,
            source,
            modifiers,
        } = events[i]
        else {
            i += 1;
            continue;
        };
        let points = match unit {
            MouseWheelUnit::Point => delta,
            MouseWheelUnit::Line => line * delta,
            MouseWheelUnit::Page => page * delta,
        };
        let pieces = (points.length() / 7.5).ceil().max(1.0) as usize;
        let piece = egui::Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: points / pieces as f32,
            phase,
            source,
            modifiers,
        };
        events.splice(i..=i, std::iter::repeat_n(piece, pieces));
        i += pieces;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, HashMap};

    use eframe::egui::{Key, Modifiers, Pos2, pos2, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use synth_core::bake::Baker;
    use synth_core::curve::{Curve, Interp, Point};
    use synth_core::effects::{DelayTime, LowCut};
    use synth_core::engine::{Command, Engine, MAX_TRACKS, Shared};
    use synth_core::envelope::Envelope;
    use synth_core::instrument::{
        Category, FilterMode, NoiseBand, NoiseFilter, NoiseLayer, Sound, ToneFilter, Zone,
    };
    use synth_core::partials::{Beat, Partial};
    use synth_core::song::{BAR, Hint, NEW_NOTE_VEL, Note, PPQ, Scale, ScaleKind, TimeSignature};
    use synth_core::swing::{Swing, SwingUnit};
    use synth_core::tempo::Tempo;
    use synth_core::wave::Wave;

    use super::*;
    use crate::audio::{Offers, OutputDevice};
    use crate::export::Format;
    use crate::midi::MidiInput;
    use crate::midi::tests::{NO_PORTS, TEST_PORTS, plug, send};
    use crate::net::stand_in::{NOWHERE, StandIn};
    use crate::presets;
    use crate::report::{self, tests as report_tests};
    use crate::theme::Accent;
    use crate::widgets::arrange::BarRange;
    use crate::widgets::curve_editor::screen_pos;
    use crate::widgets::harmonic_bars::bar_pos;
    use crate::widgets::zone_map::{KeyAxis, velocity_y};
    use crate::widgets::{noise_bands, partials_editor};

    /// An output that can't open, as on a machine without audio.
    fn no_output(_: &Output) -> Result<Audio, String> {
        Err("no audio in tests".to_owned())
    }

    /// An app without audio, its first track's bake in, as once the first launch's
    /// question is answered.
    fn no_audio() -> App {
        let mut app = App::new(no_output, NO_PORTS, None, None);
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        app
    }

    /// Waits for every background bake on its way, and hands each to the engine as a
    /// frame would once it arrived.
    fn finish_bakes(app: &mut App) {
        app.forget_unheld();
        while let Some(bake) = app.bakes.wait_next() {
            app.deliver(&bake.instrument, &Arc::new(bake.baked));
        }
    }

    thread_local! {
        /// The outputs the app opened with [`offline_output`], and their engines.
        static OPENED: RefCell<Vec<(Output, Engine)>> = const { RefCell::new(Vec::new()) };
    }

    /// Opens an output no device runs, at the chosen sample rate or 48 kHz, offering what
    /// [`test_offers`] does, and keeps its engine for the test to render with.
    fn offline_output(output: &Output) -> Result<Audio, String> {
        let (mut audio, engine) = Audio::offline(output.sample_rate.unwrap_or(48_000));
        audio.offers = test_offers(None);
        OPENED.with(|opened| opened.borrow_mut().push((output.clone(), engine)));
        Ok(audio)
    }

    /// The engine of the output opened last.
    fn last_engine() -> Engine {
        OPENED.with(|opened| opened.borrow_mut().pop().expect("an output was opened").1)
    }

    /// `frames` stereo frames from `engine`.
    fn render(engine: &mut Engine, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * frames];
        engine.process(&mut out);
        out
    }

    /// Whether `engine` still plays 100 samples past `tick` (at 120 BPM and 48 kHz) when
    /// played from 100 samples before it. It is stopped again afterwards.
    fn plays_past(h: &mut Harness<'_, App>, engine: &mut Engine, tick: u32) -> bool {
        let audio = h.state_mut().audio.as_mut().expect("an offline output");
        audio.seek(Tempo::new(120.0).map(48_000.0).sample(tick) - 100);
        audio.play();
        render(engine, 200);
        let audio = h.state_mut().audio.as_mut().expect("an offline output");
        let playing = audio.shared.is_playing();
        audio.stop();
        render(engine, 32);
        playing
    }

    /// Two devices, each offering 44.1 and 48 kHz, and buffers of 256 or 512 frames.
    fn test_devices() -> Vec<OutputDevice> {
        let device = |id: &str, name: &str| OutputDevice {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        vec![device("test:usb", "USB Audio"), device("test:hdmi", "HDMI")]
    }

    fn test_offers(_: Option<&OutputDevice>) -> Offers {
        Offers {
            sample_rates: vec![44_100, 48_000],
            buffers: vec![256, 512],
        }
    }

    /// An app on offline outputs, whose Settings window lists [`test_devices`], its first
    /// track's bake in.
    fn offline_app(storage: Option<&dyn eframe::Storage>) -> App {
        let mut app = App::new(offline_output, NO_PORTS, storage, None);
        app.settings_window = SettingsWindow::answered_by(test_devices, test_offers);
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        app
    }

    fn open_settings(h: &mut Harness<'_, App>) {
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Settings…").click();
        h.run();
    }

    /// Picks `item` in the combo box labelled `combo`.
    fn choose(h: &mut Harness<'_, App>, combo: &str, item: &str) {
        h.get_by_label(combo).click();
        h.run();
        h.get_by_label(item).click();
        h.run();
    }

    /// The whole window for `app`, keyboard included, with the theme in from the first
    /// frame: the icons need its font. The start screen is closed, as once the song is
    /// under way.
    fn window(mut app: App) -> Harness<'static, App> {
        app.start.close();
        launched(app)
    }

    /// The whole window for `app` as it launches, with the start screen if it is open, the
    /// first launch's question answered with Standard if it wasn't.
    fn launched(mut app: App) -> Harness<'static, App> {
        app.settings.assist.get_or_insert_default();
        first_launch(app)
    }

    /// The whole window for `app` as it launches, asking the assist level if not yet asked.
    fn first_launch(app: App) -> Harness<'static, App> {
        let mut h = Harness::builder()
            .with_size(vec2(1100.0, 700.0))
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h
    }

    /// Each pane's tabs, in order.
    fn panes(app: &App) -> Vec<Vec<Tab>> {
        app.dock
            .iter_leaves()
            .map(|(_, leaf)| leaf.tabs().to_vec())
            .collect()
    }

    /// Opens the View menu and clicks its entry `item`, a widget of `role`.
    fn view_menu(h: &mut Harness<'_, App>, role: Role, item: &str) {
        h.get_by_label("View").click();
        h.run();
        h.get_by_role_and_label(role, item).click();
        h.run();
    }

    /// Drags with the mouse from `from` to `to`, a frame for each step on the way.
    fn drag(h: &mut Harness<'_, App>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.step();
        h.drag_at(from);
        h.step();
        for i in 1..=12 {
            h.hover_at(from + (to - from) * (i as f32 / 12.0));
            h.step();
        }
        h.drop_at(to);
        h.run();
    }

    /// eframe's storage, in memory.
    #[derive(Default)]
    struct Memory(HashMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }

        fn flush(&mut self) {}
    }

    fn panes_of(layout: Layout) -> Vec<Vec<Tab>> {
        let mut app = no_audio();
        app.dock = layout.dock();
        panes(&app)
    }

    #[test]
    fn the_view_menu_closes_a_tab_and_opens_it_again_once() {
        let mut h = window(no_audio());
        view_menu(&mut h, Role::CheckBox, "Sound");
        assert_eq!(
            panes(h.state()),
            [
                vec![Tab::Library, Tab::Learn],
                vec![Tab::Arrange],
                vec![Tab::PianoRoll, Tab::DrumGrid, Tab::Mixer]
            ]
        );
        assert!(h.query_by_role_and_label(Role::Button, "Sound").is_none());
        view_menu(&mut h, Role::CheckBox, "Sound");
        let sound = h
            .state()
            .dock
            .iter_all_tabs()
            .filter(|(_, t)| **t == Tab::Sound);
        assert_eq!(sound.count(), 1);
        h.get_by_role_and_label(Role::Button, "Sound");
    }

    #[test]
    fn a_ready_made_layout_and_reset_layout_rearrange_the_dock() {
        let mut h = window(no_audio());
        h.get_by_label("View").click();
        h.run();
        h.get_by_label("Layout").click();
        h.run();
        h.get_by_label("Sound design").click();
        h.run();
        assert_eq!(panes(h.state()), panes_of(Layout::SoundDesign));
        view_menu(&mut h, Role::Button, "Reset layout");
        assert_eq!(panes(h.state()), panes_of(Layout::Compose));
    }

    #[test]
    fn dragging_a_tab_to_a_pane_edge_splits_it_and_dragging_it_back_merges() {
        let mut app = no_audio();
        app.dock = DockState::new(vec![Tab::PianoRoll, Tab::Sound]);
        let mut h = window(app);
        // Sound's tab, dropped near the bottom edge of the pane: a pane of its own below.
        let sound = h.get_by_role_and_label(Role::Button, "Sound").rect();
        let piano = h.get_by_role_and_label(Role::Button, "Piano roll").rect();
        let bottom = h.get_by_label_contains("A–K play").rect().top() - 40.0;
        drag(
            &mut h,
            sound.center(),
            Pos2::new(piano.left() + 400.0, bottom),
        );
        assert_eq!(panes(h.state()), [vec![Tab::PianoRoll], vec![Tab::Sound]]);
        // Back onto the Piano roll's tab strip: one pane again.
        let sound = h.get_by_role_and_label(Role::Button, "Sound").rect();
        let piano = h.get_by_role_and_label(Role::Button, "Piano roll").rect();
        drag(
            &mut h,
            sound.center(),
            piano.right_center() + vec2(40.0, 0.0),
        );
        assert_eq!(panes(h.state()), [vec![Tab::PianoRoll, Tab::Sound]]);
    }

    #[test]
    fn the_dock_layout_survives_a_restart() {
        let mut app = no_audio();
        app.dock = Layout::Compose.dock();
        dock::open(&mut app.dock, Tab::Sound);
        let mut storage = Memory::default();
        eframe::App::save(&mut app, &mut storage);
        let restarted = App::new(no_output, NO_PORTS, Some(&storage), None);
        assert_eq!(panes(&restarted), panes_of(Layout::Compose));
        assert_eq!(
            dock::active_tabs(&restarted.dock),
            [Tab::Library, Tab::Arrange, Tab::Sound]
        );
    }

    #[test]
    fn a_stored_layout_that_cannot_be_read_gives_the_default() {
        let mut storage = Memory::default();
        eframe::Storage::set_string(&mut storage, dock::STORAGE_KEY, "(no layout".to_owned());
        let app = App::new(no_output, NO_PORTS, Some(&storage), None);
        assert_eq!(panes(&app), panes_of(dock::DEFAULT));
    }

    #[test]
    fn the_recent_songs_survive_a_restart() {
        let songs = vec![
            PathBuf::from("/songs/second.synth.json"),
            PathBuf::from("/songs/first.synth.json"),
        ];
        let mut storage = Memory::default();
        eframe::set_value(&mut storage, file_menu::STORAGE_KEY, &songs);
        let mut app = App::new(no_output, NO_PORTS, Some(&storage), None);
        let mut saved = Memory::default();
        eframe::App::save(&mut app, &mut saved);
        let restarted = App::new(no_output, NO_PORTS, Some(&saved), None);
        assert_eq!(restarted.files.recent(), songs);
        let mut h = window(restarted);
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Open recent").click();
        h.run();
        h.get_by_label("second");
        h.get_by_label("first");
    }

    #[test]
    fn the_export_format_chosen_last_survives_a_restart() {
        let mut app = no_audio();
        app.files.set_format(Format::Ogg);
        let mut storage = Memory::default();
        eframe::App::save(&mut app, &mut storage);
        let restarted = App::new(no_output, NO_PORTS, Some(&storage), None);
        assert_eq!(restarted.files.format(), Format::Ogg);
    }

    #[test]
    fn the_settings_survive_a_restart() {
        let mut h = window(offline_app(None));
        open_settings(&mut h);
        choose(&mut h, "Output device", "USB Audio");
        choose(&mut h, "Sample rate", "44100 Hz");
        choose(&mut h, "Buffer size", "256 frames (5.8 ms)");
        h.get_by_label("Play notes from the computer keyboard")
            .click();
        h.get_by_label("Violet").click();
        h.get_by_label("Reduce motion").click();
        h.run();
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);

        OPENED.with(|opened| opened.borrow_mut().clear());
        let mut h = window(offline_app(Some(&storage)));
        let opened = OPENED.with(|opened| {
            opened
                .borrow()
                .iter()
                .map(|(o, _)| o.clone())
                .collect::<Vec<_>>()
        });
        let chosen = Output {
            device: Some(test_devices()[0].clone()),
            sample_rate: Some(44_100),
            buffer: Some(256),
        };
        assert_eq!(
            opened,
            [chosen],
            "the restarted app opens the chosen output"
        );
        let style = h.ctx.global_style();
        let (dark, light) = Accent::Violet.colours();
        let violet = if style.visuals.dark_mode { dark } else { light };
        assert_eq!(theme::palette(&style.visuals).accent, violet);
        assert_eq!(style.animation_time, 0.0, "motion is reduced");
        h.key_press(Key::A);
        h.run();
        assert!(
            h.state().notes.is_empty(),
            "the computer keyboard plays nothing"
        );
        assert!(h.query_by_label_contains("A–K play").is_none());
    }

    #[test]
    fn a_kept_device_is_known_by_its_id_under_a_new_name() {
        let output = Output {
            device: Some(OutputDevice {
                id: "test:usb".to_owned(),
                name: "USB Audio (as it was named)".to_owned(),
            }),
            sample_rate: Some(44_100),
            buffer: Some(256),
        };
        let mut storage = Memory::default();
        let settings = Settings {
            output,
            ..Settings::default()
        };
        eframe::set_value(&mut storage, settings::STORAGE_KEY, &settings);
        let mut h = window(offline_app(Some(&storage)));
        let opened = OPENED.with(|opened| opened.borrow().len());
        open_settings(&mut h);
        choose(&mut h, "Output device", "USB Audio");
        assert_eq!(
            OPENED.with(|opened| opened.borrow().len()),
            opened,
            "the device playing: no restart"
        );
        let output = &h.state().settings.output;
        assert_eq!(
            (output.sample_rate, output.buffer),
            (Some(44_100), Some(256))
        );
    }

    #[test]
    fn settings_list_what_the_playing_device_offers_though_it_cannot_be_asked_again() {
        let mut app = App::new(offline_output, NO_PORTS, None, None);
        // Playing, the device answers nothing, as ALSA's `hw:` devices do.
        app.settings_window = SettingsWindow::answered_by(test_devices, |_| Offers::default());
        app.audio.as_mut().unwrap().offers = Offers {
            sample_rates: vec![96_000],
            buffers: vec![128],
        };
        let mut h = window(app);
        open_settings(&mut h);
        choose(&mut h, "Sample rate", "96000 Hz");
        assert_eq!(h.state().settings.output.sample_rate, Some(96_000));
    }

    #[test]
    fn a_newer_version_shows_in_the_status_bar_with_its_download_link() {
        // An ordinary build, even when the tests are built for a store.
        let mut app = no_audio();
        app.store = None;
        let mut h = window(app);
        // The thread's answer comes on a later frame.
        let (answer, answers) = std::sync::mpsc::channel();
        h.state_mut().update = UpdateCheck::Waiting(answers);
        h.run();
        assert!(h.query_by_label_contains("is out").is_none());
        answer.send(Some("9.0.0-beta.1".to_owned())).unwrap();
        h.run();
        h.get_by_label("Version 9.0.0-beta.1 is out");
        h.get_by_role_and_label(Role::Link, "Download").click();
        h.step();
        let opened = (h.output().platform_output.commands.iter()).any(|c| {
            matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == "https://tinkertone.moonlitmedow.com/download/")
        });
        assert!(opened, "the download page opens");
        h.run();

        // Settings switches the check off, and it stays off.
        open_settings(&mut h);
        assert!(h.state().settings.check_updates);
        h.get_by_label("Check for updates").click();
        h.run();
        assert!(!h.state().settings.check_updates);
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        let app = App::new(no_output, NO_PORTS, Some(&storage), None);
        assert!(!app.settings.check_updates);
    }

    #[test]
    fn a_store_build_says_its_store_updates_it_and_where_it_came_from() {
        for (store, updates, from) in [
            (
                Store::MicrosoftStore,
                "The Microsoft Store keeps the app up to date.",
                "From the Microsoft Store",
            ),
            (
                Store::Flathub,
                "Flathub keeps the app up to date.",
                "From Flathub",
            ),
        ] {
            let mut app = no_audio();
            app.store = Some(store);
            let mut h = window(app);
            open_settings(&mut h);
            h.get_by_label(updates);
            assert!(h.query_by_label("Check for updates").is_none());
            h.get_by_label("Help").click();
            h.run();
            h.get_by_label("About").click();
            h.run();
            h.get_by_label(from);
        }

        // An ordinary build names no store, even when the tests are built for one.
        let mut app = no_audio();
        app.store = None;
        let mut h = window(app);
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("About").click();
        h.run();
        assert!(h.query_by_label_contains("From ").is_none());
    }

    #[test]
    fn the_tutorial_opens_from_the_public_repository() {
        let mut h = window(no_audio());
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("Tutorial").click();
        h.step();
        let opened = (h.output().platform_output.commands.iter()).any(|c| {
            matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == "https://github.com/dinushkasam/tinkertone/blob/main/docs/tutorial.md")
        });
        assert!(opened, "the tutorial opens from the public repository");
    }

    /// An app as [`no_audio`], keeping its data in `data` and sending reports to `site`,
    /// with the settings in `storage`.
    fn reporting(
        data: &Path,
        site: Option<&StandIn>,
        storage: Option<&dyn eframe::Storage>,
    ) -> App {
        let mut app = App::new(no_output, NO_PORTS, storage, Some(data.to_owned()));
        app.reports.endpoint = site.map(|site| format!("{}/api/report", site.site));
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        app
    }

    /// Frames until `done`, as the reports' threads answer. One frame at a time: while a
    /// report is on its way, the sheet's spinner asks for every frame, so `run` would never
    /// settle.
    fn frames_until(h: &mut Harness<'_, App>, done: impl Fn(&Harness<'_, App>) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(h) {
            assert!(Instant::now() < deadline, "it didn't happen");
            std::thread::sleep(Duration::from_millis(10));
            h.step();
        }
        h.run();
    }

    fn shown(h: &Harness<'_, App>, text: &str) -> bool {
        h.query_by_label_contains(text).is_some()
    }

    fn open_feedback(h: &mut Harness<'_, App>) {
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("Send feedback…").click();
        h.run();
    }

    fn send_disabled(h: &Harness<'_, App>) -> bool {
        use egui_kittest::kittest::NodeT;
        let send = h.get_by_role_and_label(Role::Button, "Send");
        send.accesskit_node().is_disabled()
    }

    fn message_field<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
        h.get_by_role_and_label(Role::MultilineTextInput, "Message")
    }

    /// Clicks the text field of `role` named `label`, and types `text` into it.
    fn write_in(h: &mut Harness<'_, App>, role: Role, label: &str, text: &str) {
        h.get_by_role_and_label(role, label).click();
        h.run();
        h.get_by_role_and_label(role, label).type_text(text);
        h.run();
    }

    #[test]
    fn feedback_goes_with_the_version_and_system_and_leaves_the_outbox_empty() {
        let site = report_tests::site("201 Created");
        let data = report_tests::folder("app-feedback");
        let mut h = window(reporting(&data, Some(&site), None));
        open_feedback(&mut h);
        // Exactly what goes with it.
        let besides = format!(
            "the app's version, {}, and your system, {}",
            env!("CARGO_PKG_VERSION"),
            report::os()
        );
        assert!(shown(&h, &besides));
        // Send waits for a message (feedback's own tests check the email address).
        assert!(send_disabled(&h));
        write_in(&mut h, Role::MultilineTextInput, "Message", "It plays!");
        write_in(&mut h, Role::TextInput, "Email address", "me@example.com");
        assert!(!send_disabled(&h));
        h.get_by_role_and_label(Role::Button, "Send").click();
        frames_until(&mut h, |h| shown(h, "Sent. Thank you."));
        assert_eq!(
            report_tests::received(&site),
            vec![report::Report::feedback("It plays!", "me@example.com")]
        );
        assert!(report::reports_in(&data.join("Outbox")).is_empty());
        h.get_by_role_and_label(Role::Button, "Done").click();
        h.run();
        assert!(!shown(&h, "Send feedback"));
    }

    #[test]
    fn feedback_not_sent_is_kept_and_goes_at_the_next_launch() {
        let data = report_tests::folder("app-kept");
        let mut app = reporting(&data, None, None);
        // Nothing listens there.
        app.reports.endpoint = Some(format!("{NOWHERE}/api/report"));
        let mut h = window(app);
        open_feedback(&mut h);
        write_in(
            &mut h,
            Role::MultilineTextInput,
            "Message",
            "Kept for later",
        );
        h.get_by_role_and_label(Role::Button, "Send").click();
        frames_until(&mut h, |h| shown(h, "so it's kept"));
        assert_eq!(report::reports_in(&data.join("Outbox")).len(), 1);

        let site = report_tests::site("201 Created");
        let mut h = window(reporting(&data, Some(&site), None));
        frames_until(&mut h, |_| {
            report::reports_in(&data.join("Outbox")).is_empty()
        });
        assert_eq!(
            report_tests::received(&site),
            vec![report::Report::feedback("Kept for later", "")]
        );
    }

    #[test]
    fn a_full_outbox_makes_room_and_says_so() {
        let data = report_tests::folder("app-full");
        let outbox = report::Outbox::new(Some(&data));
        for i in 0..report::LIMIT {
            outbox
                .keep(&report::Report::feedback(&format!("{i}"), ""))
                .unwrap();
        }
        let mut app = reporting(&data, None, None);
        app.reports.endpoint = Some(format!("{NOWHERE}/api/report"));
        let mut h = window(app);
        open_feedback(&mut h);
        write_in(&mut h, Role::MultilineTextInput, "Message", "One more");
        h.get_by_role_and_label(Role::Button, "Send").click();
        frames_until(&mut h, |h| shown(h, "so it's kept"));
        assert!(shown(&h, "the oldest was deleted to make room"));
        assert_eq!(outbox.waiting().len(), report::LIMIT);
    }

    #[test]
    fn feedback_in_a_lesson_hides_its_card_and_leaves_it_where_it_was() {
        let mut h = learn_window();
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        let at = lesson_at(&h);
        assert_eq!(at, Some((0, 1)));
        assert!(shown(&h, "Step 2 of"));
        // Reached by Tab, a control outside the step has the focus as the sheet opens.
        h.get_by_label("Add track").focus();
        h.run();
        open_feedback(&mut h);
        assert!(shown(&h, "Send feedback"));
        assert!(!shown(&h, "Step 2 of"), "the card waits unseen");
        // The sheet's field takes what is typed.
        message_field(&h).click();
        h.run();
        h.event(egui::Event::Text("Lesson 1 is fun".to_owned()));
        h.run();
        use egui_kittest::kittest::NodeT;
        let typed = message_field(&h).accesskit_node().value();
        assert_eq!(typed.as_deref(), Some("Lesson 1 is fun"));
        h.get_by_role_and_label(Role::Button, "Cancel").click();
        h.run();
        assert!(!shown(&h, "Send feedback"));
        assert!(shown(&h, "Step 2 of"), "the card is back");
        assert_eq!(lesson_at(&h), at);
        // It carries on from there, only its controls working.
        let tracks = h.state().project.tracks().len();
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), tracks, "outside the step");
        h.get_by_label(tours::REFUSED_LESSON);
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 2)));
    }

    #[test]
    fn feedback_the_site_refuses_is_dropped_and_stays_to_edit() {
        let site = report_tests::site("413 Content Too Large");
        let data = report_tests::folder("app-refused");
        let mut h = window(reporting(&data, Some(&site), None));
        open_feedback(&mut h);
        write_in(
            &mut h,
            Role::MultilineTextInput,
            "Message",
            "Too long, it says",
        );
        h.get_by_role_and_label(Role::Button, "Send").click();
        frames_until(&mut h, |h| shown(h, "The site refused it"));
        // In the site's own words, its first line.
        assert!(shown(&h, &format!("It said: {}", report_tests::REASON)));
        assert!(!shown(&h, "A second line"));
        assert_eq!(site.count(), 1);
        assert!(report::reports_in(&data.join("Outbox")).is_empty());
        assert!(!send_disabled(&h), "it can be edited and sent again");
        use egui_kittest::kittest::NodeT;
        let message = message_field(&h).accesskit_node().value();
        assert_eq!(message.as_deref(), Some("Too long, it says"));
    }

    /// Writes a crash report into `data`, as a panic would.
    fn crashed(data: &Path) {
        let private = crash::Private::of(None, None, false);
        crash::record(
            &crash::folder(data),
            &private,
            "thread 'main' panicked: boom",
            "0: main\n",
        )
        .unwrap();
    }

    fn crash_reports(data: &Path) -> usize {
        report::reports_in(&crash::folder(data)).len()
    }

    #[test]
    fn the_next_launch_asks_and_sends_a_crash_report_only_on_yes() {
        let site = report_tests::site("201 Created");
        let data = report_tests::folder("app-crash-yes");
        crashed(&data);
        let mut h = window(reporting(&data, Some(&site), None));
        assert!(shown(&h, "The app closed unexpectedly"));
        // It shows what it sends.
        use egui_kittest::kittest::NodeT;
        let field = h.get_by_role_and_label(Role::MultilineTextInput, "What it sends");
        let shown_report = field.accesskit_node().value().unwrap_or_default();
        assert!(
            shown_report.contains("thread 'main' panicked: boom\n\n0: main"),
            "{shown_report}"
        );
        assert!(shown_report.starts_with(&format!(
            "Version: {}\nOS: {}",
            env!("CARGO_PKG_VERSION"),
            report::os()
        )));
        // Time for a stray request to arrive: nothing goes before the yes.
        std::thread::sleep(Duration::from_millis(300));
        h.run();
        assert_eq!(site.count(), 0);
        h.get_by_role_and_label(Role::Button, "Send").click();
        frames_until(&mut h, |h| shown(h, "Sent. Thank you."));
        let received = report_tests::received(&site);
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].message, "thread 'main' panicked: boom");
        assert_eq!(crash_reports(&data), 0);
        // The yes holds for later crashes.
        assert!(h.state().settings.send_crash_reports);
        h.get_by_role_and_label(Role::Button, "Done").click();
        h.run();
        assert!(!shown(&h, "The app closed unexpectedly"));

        // So the next crash goes at the next launch without asking.
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        crashed(&data);
        let mut h = window(reporting(&data, Some(&site), Some(&storage)));
        assert!(!shown(&h, "The app closed unexpectedly"));
        frames_until(&mut h, |_| crash_reports(&data) == 0);
        assert_eq!(site.count(), 2);
    }

    #[test]
    fn without_a_yes_no_crash_report_is_sent() {
        let site = report_tests::site("201 Created");
        let data = report_tests::folder("app-crash-no");
        // Don't send deletes it.
        crashed(&data);
        let mut h = window(reporting(&data, Some(&site), None));
        h.get_by_role_and_label(Role::Button, "Don't send").click();
        h.run();
        assert!(!shown(&h, "The app closed unexpectedly"));
        assert_eq!(crash_reports(&data), 0);
        assert!(!h.state().settings.send_crash_reports);
        // Closing the sheet keeps it, and the next launch asks again.
        crashed(&data);
        let mut h = window(reporting(&data, Some(&site), None));
        h.key_press(Key::Escape);
        h.run();
        assert!(!shown(&h, "The app closed unexpectedly"));
        assert_eq!(crash_reports(&data), 1);
        let h = window(reporting(&data, Some(&site), None));
        assert!(shown(&h, "The app closed unexpectedly"));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(site.count(), 0);
    }

    #[test]
    fn a_midi_keyboard_plays_the_selected_track_and_lights_its_keys() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        let organ = Track::new("Track 2", presets::built_in()[1].clone());
        app.project.add_track(organ).unwrap();
        app.send_everything();
        finish_bakes(&mut app);
        let mut h = window(app);
        // A4 from the keyboard: its key lights while held, and what it sounds like.
        let play = |h: &mut Harness<'_, App>, engine: &mut Engine| {
            assert!(
                send("Keys:Keys MIDI 1", &[0x90, 69, 100]),
                "the keyboard is open"
            );
            h.run();
            assert!(h.state().holds.is_held(69));
            let heard = render(engine, 4_800);
            assert!(send("Keys:Keys MIDI 1", &[0x80, 69, 0]));
            h.run();
            assert!(!h.state().holds.is_held(69));
            // Long enough for the release to die away.
            render(engine, 48_000);
            heard
        };
        let first = play(&mut h, &mut engine);
        assert!(first.iter().any(|&s| s != 0.0));
        // With Track 2 selected, the keyboard plays its sound; back on Track 1, the first.
        h.get_by_label("Track 2").click();
        h.run();
        assert_ne!(play(&mut h, &mut engine), first);
        h.get_by_label("Track 1").click();
        h.run();
        assert_eq!(play(&mut h, &mut engine), first);
    }

    /// Sends `bytes` from the MIDI keyboard the recording tests plug in.
    fn keys(bytes: &[u8]) {
        assert!(send("Keys:Keys MIDI 1", bytes), "the keyboard is open");
    }

    /// What 0.1 s of C4 at full velocity from the plugged-in MIDI keyboard sounds like;
    /// then it is let go of, long enough for its release to die away.
    fn midi_c4(engine: &mut Engine) -> Vec<f32> {
        keys(&[0x90, 60, 127]);
        let heard = render(engine, 4_800);
        keys(&[0x80, 60, 0]);
        render(engine, 43_200);
        heard
    }

    #[test]
    fn midi_keyboards_play_the_armed_track_from_a_recordings_first_buffer() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        app.settings.count_in = false;
        let organ = Track::new("Track 2", presets::built_in()[1].clone());
        app.project.add_track(organ).unwrap();
        app.send_everything();
        finish_bakes(&mut app);
        let mut h = window(app);
        h.get_by_label("Track 2").click();
        h.run();
        let organ = midi_c4(&mut engine);
        h.get_by_label("Track 1").click();
        h.run();
        h.get_all_by_label("Record arm").nth(1).unwrap().click();
        h.run();
        // Record, then a buffer before the frame is over.
        h.state_mut().toggle_record();
        assert_eq!(midi_c4(&mut engine), organ);
    }

    #[test]
    fn after_the_selected_first_track_goes_midi_keyboards_play_the_next() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        let organ = Track::new("Track 2", presets::built_in()[1].clone());
        app.project.add_track(organ).unwrap();
        app.send_everything();
        finish_bakes(&mut app);
        let mut h = window(app);
        h.get_by_label("Track 2").click();
        h.run();
        let organ = midi_c4(&mut engine);
        h.get_by_label("Track 1").click();
        h.run();
        assert_ne!(midi_c4(&mut engine), organ, "Track 1 plays");
        // Deleted, Track 1 gives way to Track 2, now first and selected.
        h.get_by_label("Delete track").click();
        h.run();
        assert_eq!(midi_c4(&mut engine), organ);
    }

    #[test]
    fn a_recording_joins_the_armed_track_when_it_stops_as_one_undo_step() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        app.settings.count_in = false;
        let organ = Track::new("Track 2", presets::built_in()[1].clone());
        app.project.add_track(organ).unwrap();
        app.send_everything();
        finish_bakes(&mut app);
        app.history.clear(&app.project);
        let mut h = window(app);
        // C4 at full velocity: what 0.1 s of it sounds like, then long enough for its
        // release to die away.
        let c4 = |engine: &mut Engine| {
            keys(&[0x90, 60, 127]);
            let heard = render(engine, 4_800);
            keys(&[0x80, 60, 0]);
            render(engine, 43_200);
            heard
        };
        h.get_by_label("Track 2").click();
        h.run();
        let organ = c4(&mut engine);
        // Track 2 armed and recording while Track 1 is selected: the keyboard plays Track 2.
        h.get_by_label("Track 1").click();
        h.run();
        h.get_all_by_label("Record arm").nth(1).unwrap().click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        // At 120 BPM and 48 kHz a beat is 24 000 samples: C4 on beat 2, then E4, softer,
        // on beat 4 for half a beat.
        render(&mut engine, 24_000);
        assert_eq!(c4(&mut engine), organ);
        keys(&[0x90, 64, 64]);
        render(&mut engine, 12_000);
        keys(&[0x80, 64, 0]);
        render(&mut engine, 600);
        h.run();
        assert!(
            track_notes(&h, 1).is_empty(),
            "nothing joins before it stops"
        );
        // Record again stops it.
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 600);
        h.run();
        let c4 = Note {
            vel: 1.0,
            ..Note::new(PPQ, PPQ / 5, 60)
        };
        let e4 = Note {
            vel: 64.0 / 127.0,
            ..Note::new(3 * PPQ, PPQ / 2, 64)
        };
        assert_eq!(track_notes(&h, 1), [c4, e4]);
        assert_eq!(track_notes(&h, 0), [], "the selected track isn't armed");
        assert_eq!(h.state().history.undo_name(), Some("Record 2 notes"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(track_notes(&h, 1), [], "one step undoes it");
    }

    #[test]
    fn record_arms_the_selected_track_and_can_quantize_what_it_records() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        app.settings.count_in = false;
        finish_bakes(&mut app);
        let mut h = window(app);
        h.get_by_label("Recording options").click();
        h.run();
        h.get_by_label("Quantize recording").click();
        h.run();
        h.get_by_label("Record").click();
        h.run();
        assert_eq!(h.state().tracks.armed, Some(0));
        // The snap is a 16th note: 240 ticks, 6 000 samples. A 16th struck 80 ticks late
        // starts on the snap step before it.
        render(&mut engine, 8_000);
        keys(&[0x90, 60, 127]);
        render(&mut engine, 6_000);
        keys(&[0x80, 60, 0]);
        render(&mut engine, 600);
        h.key_press(Key::Space);
        h.run();
        render(&mut engine, 600);
        h.run();
        let notes = track_notes(&h, 0);
        assert_eq!(
            notes.iter().map(|n| (n.start, n.len)).collect::<Vec<_>>(),
            [(PPQ / 4, PPQ / 4)]
        );
    }

    #[test]
    fn while_recording_what_could_lose_or_move_its_notes_waits() {
        use egui_kittest::kittest::NodeT;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        app.settings.count_in = false;
        let mut h = window(app);
        // A second track, added (a step Undo would take back), armed and recorded into.
        h.get_by_label("Add track").click();
        h.run();
        h.get_all_by_label("Record arm").nth(1).unwrap().click();
        h.run();
        // Bars selected in Arrange, which Insert and Delete bars would act on.
        h.state_mut().arrange.range = bar_range(0, 1, 0..1);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 4_800);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2, "Undo waits");
        let disabled =
            |h: &Harness<'_, App>, label| h.get_by_label(label).accesskit_node().is_disabled();
        // Bar edits and tempo changes would move what the take is timed against.
        let timing = ["Tempo", "Insert bars", "Delete bars", "Add tempo change"];
        assert!(disabled(&h, "Delete track"), "the armed track stays");
        for label in timing {
            assert!(disabled(&h, label), "{label}");
        }
        open_settings(&mut h);
        assert!(disabled(&h, "Output device"));
        // Once it stops, they are back.
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 600);
        h.run();
        assert!(!disabled(&h, "Delete track"));
        for label in timing {
            assert!(!disabled(&h, label), "{label}");
        }
        assert!(!disabled(&h, "Output device"));
    }

    #[test]
    fn stop_during_a_count_in_ends_it_without_playing() {
        let mut h = window(offline_app(None));
        let mut engine = last_engine();
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 4_800);
        h.run();
        let shared = Arc::clone(&h.state().audio.as_ref().unwrap().shared);
        assert!(shared.is_recording() && !shared.is_playing(), "counting in");
        h.key_press(Key::Space);
        h.run();
        render(&mut engine, 600);
        h.run();
        assert!(!shared.is_playing() && !shared.is_recording());
        assert!(h.state().take.is_none(), "the recording is over");
    }

    #[test]
    fn the_settings_choose_which_midi_keyboards_play() {
        plug(&["Keys:Keys MIDI 1", "Pads:Pads 1"]);
        let mut h = window(App::new(no_output, TEST_PORTS, None, None));
        open_settings(&mut h);
        h.get_by_label("Playing from Keys:Keys MIDI 1, Pads:Pads 1");
        choose(&mut h, "MIDI input", "Pads:Pads 1");
        let pads = MidiInput::Device("Pads:Pads 1".to_owned());
        assert_eq!(h.state().settings.midi_input, pads);
        h.get_by_label("Playing from Pads:Pads 1");
        assert!(!send("Keys:Keys MIDI 1", &[0x90, 60, 100]), "closed");
        choose(&mut h, "MIDI input", "None");
        h.get_by_label("No MIDI keyboard plays");
    }

    #[test]
    fn a_new_output_gets_the_whole_song_and_plays_on() {
        let mut app = offline_app(None);
        // A note, a mix and a master gain unlike a new song's.
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, PPQ, 69));
        track.gain_db = -6.0;
        track.pan = 0.5;
        app.project.set_master_gain_db(-3.0);
        app.send_everything();
        finish_bakes(&mut app);
        let mut engine = last_engine();
        // The output renders all along, so the new mix has glided in before Play.
        render(&mut engine, 4800);
        fn audio(app: &mut App) -> &mut Audio {
            app.audio.as_mut().expect("an offline output")
        }
        audio(&mut app).play();
        let first = render(&mut engine, 4800);
        assert!(first.iter().any(|&s| s != 0.0), "the note sounds");
        // Its mix and master gain reached the engine: it plays what an export does, the
        // limiter's look-ahead later, as the export makes up for it.
        let mut file = std::io::Cursor::new(Vec::new());
        crate::export::render(&app.project, &mut file, Format::Wav, &Default::default()).unwrap();
        let exported = hound::WavReader::new(file.get_ref().as_slice()).unwrap();
        let late = 2 * engine.latency();
        let exported: Vec<f32> = (exported.into_samples::<f32>())
            .take(first.len() - late)
            .map(Result::unwrap)
            .collect();
        assert!(first[..late].iter().all(|&s| s == 0.0));
        assert!(
            first[late..] == exported,
            "the output plays what an export does"
        );
        audio(&mut app).stop();
        audio(&mut app).seek(0);
        render(&mut engine, 32);

        let mut h = window(app);
        open_settings(&mut h);
        choose(&mut h, "Buffer size", "256 frames (5.3 ms)");
        let mut engine = last_engine();
        audio(h.state_mut()).play();
        assert_eq!(
            render(&mut engine, 4800),
            first,
            "the new output plays the same song"
        );

        // Changed while playing, the next output plays on from the same moment, at its
        // own rate.
        let playhead = audio(h.state_mut()).shared.playhead();
        choose(&mut h, "Sample rate", "44100 Hz");
        let mut engine = last_engine();
        render(&mut engine, 32);
        let shared = &audio(h.state_mut()).shared;
        assert!(shared.is_playing());
        let moment = (playhead as f64 * 44_100.0 / 48_000.0).round() as u64;
        assert_eq!(shared.playhead(), moment + 32);
    }

    /// What `engine` plays of the song from its start, for 0.75 s, once the voices of
    /// earlier renders have died away.
    fn heard(app: &mut App, engine: &mut Engine) -> Vec<f32> {
        let audio = app.audio.as_mut().expect("an offline output");
        audio.stop();
        audio.seek(0);
        render(engine, 9_600);
        audio.play();
        let heard = render(engine, 36_000);
        audio.stop();
        heard
    }

    /// What an output given all of `project` at once plays of it, as [`heard`].
    fn heard_fresh(project: &Project) -> Vec<f32> {
        let mut app = offline_app(None);
        app.project = project.clone();
        app.send_everything();
        finish_bakes(&mut app);
        let mut engine = last_engine();
        heard(&mut app, &mut engine)
    }

    #[test]
    fn after_undo_and_redo_the_engine_plays_the_song_as_it_stands() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        app.project
            .track_mut(0)
            .unwrap()
            .add_note(Note::new(0, PPQ, 60));
        app.send_everything();
        finish_bakes(&mut app);
        let mut h = window(app);
        // An edit of each kind the history tells the engine about. The effects' are ones
        // whose state settles in the pause before each hearing.
        let edits: [(&str, ProjectEdit); 10] = [
            ("a track", |p| {
                p.add_track(p.tracks()[0].clone()).unwrap();
            }),
            ("an instrument", |p| {
                Arc::make_mut(&mut p.track_mut(0).unwrap().instrument).gain = 0.25;
            }),
            ("the notes", |p| {
                p.track_mut(0)
                    .unwrap()
                    .add_note(Note::new(PPQ / 2, PPQ, 64));
            }),
            ("the mix", |p| p.track_mut(0).unwrap().pan = -0.5),
            ("a track's effects", |p| {
                p.track_mut(0).unwrap().eq.low_cut = LowCut {
                    on: true,
                    freq_hz: 400.0,
                };
            }),
            // Track 0 differs from the copy after it by now.
            ("a track's place", |p| assert!(p.move_track(0, 1))),
            ("the master gain", |p| p.set_master_gain_db(-6.0)),
            ("the master's effects", |p| {
                let mut master = *p.master_bus();
                master.eq.high_shelf.gain_db = 9.0;
                assert!(p.set_master_bus(master));
            }),
            ("the loop", |p| {
                p.set_loop_range(Some((0, PPQ)));
            }),
            ("the tempo", |p| assert!(p.set_tempo(0, 90.0))),
        ];
        for (what, edit) in edits {
            edit(&mut h.state_mut().project);
            // As the control that made the edit would.
            h.state_mut().send_everything();
            finish_bakes(h.state_mut());
            h.run();
            for (jump, key) in [("undo", Key::Z), ("redo", Key::Y)] {
                h.key_press_modifiers(Modifiers::COMMAND, key);
                h.run();
                let app = h.state_mut();
                let expected = heard_fresh(&app.project);
                assert_eq!(heard(app, &mut engine), expected, "{jump} {what}");
            }
        }
    }

    /// How many frames after the first sound in `out` (interleaved stereo) the first sound
    /// after 1 000 silent frames comes: a delay's echo.
    fn echo_after(out: &[f32]) -> usize {
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let first = left.iter().position(|&s| s != 0.0).expect("a sound");
        let mut quiet = 0;
        for (i, &s) in left.iter().enumerate().skip(first) {
            if s != 0.0 && quiet >= 1_000 {
                return i - first;
            }
            quiet = if s == 0.0 { quiet + 1 } else { 0 };
        }
        panic!("no echo")
    }

    #[test]
    fn the_delay_follows_a_tempo_change_as_the_song_plays_through_it() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        // 240 BPM, then 90 from beat 2: at 48 kHz an eighth note is 6 000 samples, then
        // 16 000. A note just after the change echoes an eighth at the new tempo later.
        assert!(app.project.set_tempo(0, 240.0) && app.project.set_tempo(PPQ, 90.0));
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(PPQ, PPQ / 8, 60));
        track.sends_db[1] = 0.0;
        let mut returns = *app.project.returns();
        returns.delay.params.time = DelayTime::Note(0.125);
        returns.delay.params.feedback = 0.0;
        assert!(app.project.set_returns(returns));
        app.send_everything();
        finish_bakes(&mut app);
        assert_eq!(echo_after(&heard(&mut app, &mut engine)), 16_000);
    }

    #[test]
    fn the_delay_follows_the_tempo_and_its_settings_through_undo_and_redo() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, PPQ / 8, 60));
        track.sends_db[1] = 0.0;
        let mut returns = *app.project.returns();
        returns.delay.params.time = DelayTime::Note(0.25);
        returns.delay.params.feedback = 0.0;
        assert!(app.project.set_returns(returns));
        app.send_everything();
        finish_bakes(&mut app);
        // A quarter note at 120 BPM, at 48 kHz.
        assert_eq!(echo_after(&heard(&mut app, &mut engine)), 24_000);
        let mut h = window(app);
        assert!(h.state_mut().project.set_tempo(0, 90.0));
        // As the tempo field would.
        h.state_mut().tempo_changed();
        h.run();
        let quarter_at_90 = 32_000;
        assert_eq!(
            echo_after(&heard(h.state_mut(), &mut engine)),
            quarter_at_90
        );
        returns.delay.params.time = DelayTime::Ms(250.0);
        assert!(h.state_mut().project.set_returns(returns));
        h.state_mut().send_returns();
        h.run();
        assert_eq!(echo_after(&heard(h.state_mut(), &mut engine)), 12_000);
        for (key, echo) in [
            (Key::Z, quarter_at_90),
            (Key::Z, 24_000),
            (Key::Y, quarter_at_90),
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, key);
            h.run();
            assert_eq!(echo_after(&heard(h.state_mut(), &mut engine)), echo);
        }
    }

    /// What an audition of middle C sounds like on track `slot` for 0.05 s, once earlier
    /// notes have died away; it dies away again afterwards.
    fn audition_on(app: &mut App, engine: &mut Engine, slot: usize) -> Vec<f32> {
        let audio = app.audio.as_mut().expect("an offline output");
        render(engine, 9_600);
        audio.note_on(slot, 60, 0.8);
        let heard = render(engine, 2_400);
        audio.note_off(60);
        render(engine, 9_600);
        heard
    }

    #[test]
    fn a_hundred_zone_instrument_loads_without_stalling_the_window() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let init = audition_on(&mut app, &mut engine, 0);
        // A zone for each of 100 keys, each with a wave of its own.
        let zones = (0..100u8)
            .map(|i| {
                let mut sound = Sound::init();
                *sound.wave_mut(0).unwrap() = Curve::new(
                    vec![
                        Point::new(0.0, -1.0),
                        Point::new(0.5, f32::from(i) / 100.0 - 0.5),
                        Point::new(1.0, 1.0),
                    ],
                    vec![Interp::Linear; 2],
                )
                .unwrap()
                .into();
                let key = 10 + i;
                Zone {
                    keys: (key, key),
                    root: key,
                    ..Zone::everywhere(sound)
                }
            })
            .collect();
        let mut project = Project::default();
        project.track_mut(0).unwrap().instrument =
            Arc::new(Instrument::from_zones("Hundred", zones).unwrap());
        let mut h = window(app);
        // Opened as File → Open opens a song.
        h.state_mut().project = project;
        h.state_mut().project_replaced();
        // Meanwhile the track plays Init: loading baked nothing on the window's thread.
        assert_eq!(audition_on(h.state_mut(), &mut engine, 0), init);
        let bake = h.state_mut().bakes.wait_next().expect("the worker's bake");
        // With the worker's bake held back, a frame doesn't bake the instrument itself.
        h.step();
        assert_eq!(audition_on(h.state_mut(), &mut engine, 0), init);
        // Handed over as a frame hands it over, it plays.
        let waves = bake.baked.zones()[0].waves.clone();
        h.state_mut()
            .deliver(&bake.instrument, &Arc::new(bake.baked));
        let hundred = audition_on(h.state_mut(), &mut engine, 0);
        assert!(hundred != init && hundred.iter().any(|&s| s != 0.0));
        assert!(Arc::ptr_eq(&sent_waves(h.state())[0], &waves[0]));
    }

    #[test]
    fn a_bake_arriving_after_its_track_changed_goes_only_where_the_track_is_now() {
        // What a track's audition sounds like once Track 1's bake has arrived.
        #[derive(Debug)]
        enum Heard {
            /// As before it arrived, and not silent.
            Unchanged,
            /// Silent, as Track 1's newly loaded instrument is.
            Silent,
        }
        // Each change a track can go through while its bake is on its way.
        type TrackChange = fn(&mut App);
        let changes: [(&str, TrackChange, &[Heard]); 3] = [
            (
                "edited",
                |app| {
                    instrument(app).gain = 0.5;
                    app.send_instrument(0);
                },
                &[Heard::Unchanged, Heard::Unchanged],
            ),
            (
                "moved",
                |app| {
                    assert!(app.project.move_track(0, 1));
                    app.move_track(0, 1);
                },
                &[Heard::Unchanged, Heard::Silent],
            ),
            (
                "deleted",
                |app| {
                    app.project.remove_track(0).unwrap();
                    app.remove_track(0);
                },
                &[Heard::Unchanged],
            ),
        ];
        for (what, change, expected) in changes {
            let mut app = offline_app(None);
            let mut engine = last_engine();
            app.project
                .add_track(Track::new("Track 2", Instrument::init()))
                .unwrap();
            app.send_everything();
            finish_bakes(&mut app);
            // A song whose Track 1 is silent and whose Track 2 is an organ.
            let mut silent = Instrument::init();
            silent.gain = 0.0;
            let mut song = Project::default();
            song.track_mut(0).unwrap().instrument = Arc::new(silent);
            let organ = Track::new("Track 2", presets::built_in()[1].clone());
            song.add_track(organ).unwrap();
            app.project = song;
            app.project_replaced();
            // Track 1's bake comes back first, and is held back while the track changes.
            let bake = app.bakes.wait_next().expect("Track 1's bake");
            change(&mut app);
            let before: Vec<_> = (0..expected.len())
                .map(|slot| audition_on(&mut app, &mut engine, slot))
                .collect();
            app.deliver(&bake.instrument, &Arc::new(bake.baked));
            for (slot, expected) in expected.iter().enumerate() {
                let heard = audition_on(&mut app, &mut engine, slot);
                let silent = heard.iter().all(|&s| s == 0.0);
                let as_expected = match expected {
                    Heard::Unchanged => heard == before[slot] && !silent,
                    Heard::Silent => silent,
                };
                assert!(as_expected, "{what}: track {} not {expected:?}", slot + 1);
            }
        }
    }

    #[test]
    fn a_new_output_at_the_same_rate_plays_the_bakes_sent_before_from_its_first_buffer() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let organ = Track::new("Track 2", presets::built_in()[1].clone());
        app.project.add_track(organ).unwrap();
        for (track, key) in [(0, 69), (1, 64)] {
            let track = app.project.track_mut(track).unwrap();
            track.add_note(Note::new(0, PPQ, key));
        }
        app.send_everything();
        finish_bakes(&mut app);
        let audio = app.audio.as_mut().expect("an offline output");
        audio.play();
        let first = render(&mut engine, 4800);
        assert!(first.iter().any(|&s| s != 0.0), "the notes sound");
        audio.stop();
        audio.seek(0);
        render(&mut engine, 32);
        let sent = |app: &App| -> Vec<Arc<BakedInstrument>> {
            (app.project.tracks().iter())
                .map(|track| Arc::clone(app.sent.get(&track.instrument).unwrap()))
                .collect()
        };
        let before = sent(&app);

        app.settings.output.buffer = Some(256);
        app.restart_audio();
        let mut engine = last_engine();
        assert!(
            !app.bakes.busy(),
            "nothing is baked again in the background"
        );
        // With no frame in between, the new output plays the song from its first buffer.
        app.audio.as_mut().expect("an offline output").play();
        assert_eq!(render(&mut engine, 4800), first);
        // ...with the very bakes sent before: none was baked at once either.
        let after = sent(&app);
        assert!(before.iter().zip(&after).all(|(b, a)| Arc::ptr_eq(b, a)));
    }

    #[test]
    fn with_the_sound_tab_in_sight_a_new_output_still_gets_the_bakes_sent_before() {
        let mut app = offline_app(None);
        app.dock = Layout::SoundDesign.dock();
        let mut h = window(app);
        // Each frame hands the editor the instrument through `Arc::make_mut`.
        for _ in 0..3 {
            h.step();
        }
        let app = h.state_mut();
        app.settings.output.buffer = Some(256);
        app.restart_audio();
        assert!(
            !app.bakes.busy(),
            "nothing is baked again in the background"
        );
        assert!(app.sent.get(&app.project.tracks()[0].instrument).is_some());
    }

    #[test]
    fn an_output_at_192_khz_plays_the_old_bakes_at_once_then_gets_bakes_for_its_rate() {
        let mut app = offline_app(None);
        // A treble zone: the faster the rate its bakes serve, the more levels it keeps.
        let treble = Zone {
            keys: (84, 96),
            root: 90,
            ..Zone::everywhere(Sound::init())
        };
        let treble = Instrument::from_zones("Treble", vec![treble]).unwrap();
        let track = app.project.track_mut(0).unwrap();
        track.instrument = Arc::new(treble.clone());
        track.add_note(Note::new(0, PPQ, 90));
        app.send_everything();
        finish_bakes(&mut app);
        // At 48 kHz, bakes serve the default 96 kHz.
        let at_96k = sent_waves(&app)[0].first_level();
        let default = InstrumentBaker::new().bake(&treble);
        assert_eq!(at_96k, default.zones()[0].waves[0].first_level());
        let old = Arc::clone(app.sent.get(&app.project.tracks()[0].instrument).unwrap());

        app.settings.output.sample_rate = Some(192_000);
        app.restart_audio();
        let mut engine = last_engine();
        // The old bake plays from the new output's first buffer, while the new one bakes.
        app.audio.as_mut().expect("an offline output").play();
        let first = render(&mut engine, 4800);
        assert!(first.iter().any(|&s| s != 0.0), "the note sounds at once");
        assert!(app.bakes.busy(), "a bake for 192 kHz is on its way");
        finish_bakes(&mut app);
        assert_eq!(sent_waves(&app)[0].first_level(), at_96k - 1);
        let new = app.sent.get(&app.project.tracks()[0].instrument).unwrap();
        assert!(!Arc::ptr_eq(new, &old), "the new bake replaced the old one");
        // Edits bake for that rate too.
        instrument(&mut app).gain = 0.5;
        app.send_instrument(0);
        assert_eq!(sent_waves(&app)[0].first_level(), at_96k - 1);
    }

    #[test]
    fn the_play_buttons_tooltip_gives_its_shortcut_and_why_it_cannot_play() {
        let mut h = window(no_audio());
        actions::rest_on(&mut h, "Play / Stop");
        h.get_by_label("Space");
        h.get_by_label("No audio output");
    }

    #[test]
    fn the_theme_and_accent_choices_say_what_they_do() {
        let mut h = window(offline_app(None));
        open_settings(&mut h);
        actions::rest_on(&mut h, "System");
        h.get_by_label("Light or dark, as the system is set.");
        actions::rest_on(&mut h, "Violet");
        h.get_by_label_contains("The colour of what is active");
    }

    #[test]
    fn the_loop_shortcut_switches_looping_on_and_off() {
        let mut h = window(no_audio());
        h.key_press_modifiers(Modifiers::COMMAND, Key::L);
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((0, 4 * BAR)));
        h.key_press_modifiers(Modifiers::COMMAND, Key::L);
        h.run();
        assert_eq!(h.state().project.loop_range(), None);
    }

    /// The selected track's instrument, for an edit made as the Sound tab makes them.
    fn instrument(app: &mut App) -> &mut synth_core::instrument::Instrument {
        let track = app.project.track_mut(0).unwrap();
        Arc::make_mut(&mut track.instrument)
    }

    fn sound(app: &mut App) -> &mut synth_core::instrument::Sound {
        &mut instrument(app).zone_mut(0).unwrap().sound
    }

    /// An envelope from 0 up to 1 and down again, unlike any of Init's.
    fn bump() -> Envelope {
        Envelope::new(synth_core::curve::Curve::triangle(), None).unwrap()
    }

    /// An edit made straight to the project.
    type ProjectEdit = fn(&mut Project);

    /// An edit made to the whole window.
    type Edit = Box<dyn Fn(&mut Harness<'_, App>)>;

    #[test]
    fn every_kind_of_edit_undoes_and_redoes_by_name() {
        // Sound in sight, for its buttons.
        let mut h = sound_window();
        let click = |label: &'static str| {
            move |h: &mut Harness<'_, App>| {
                h.get_by_role_and_label(Role::Button, label).click();
            }
        };
        let edit = |change: fn(&mut App)| move |h: &mut Harness<'_, App>| change(h.state_mut());
        // An entry of the first keyframe's menu.
        let keyframe_menu = |item: &'static str| {
            move |h: &mut Harness<'_, App>| {
                h.get_by_label("Keyframe 1").click_secondary();
                h.run();
                h.get_by_role_and_label(Role::Button, item).click();
            }
        };
        let choose_kind = |kind: &'static str| {
            move |h: &mut Harness<'_, App>| {
                h.get_by_role_and_label(Role::RadioButton, kind).click();
            }
        };
        let ctrl_l = |h: &mut Harness<'_, App>| h.key_press_modifiers(Modifiers::COMMAND, Key::L);
        let steps: Vec<(&str, Edit)> = vec![
            ("Add track", Box::new(click("Add track"))),
            ("Delete track", Box::new(click("Delete track"))),
            (
                "Rename track",
                Box::new(edit(|a| a.project.track_mut(0).unwrap().name += "!")),
            ),
            ("Mute", Box::new(click("Mute"))),
            ("Unmute", Box::new(click("Mute"))),
            ("Solo", Box::new(click("Solo"))),
            (
                "Change track gain",
                Box::new(edit(|a| a.project.track_mut(0).unwrap().gain_db = -6.0)),
            ),
            (
                "Change pan",
                Box::new(edit(|a| a.project.track_mut(0).unwrap().pan = 0.5)),
            ),
            (
                "Change tempo",
                Box::new(edit(|a| assert!(a.project.set_tempo(0, 90.0)))),
            ),
            ("Switch looping on", Box::new(ctrl_l)),
            (
                "Set the loop",
                Box::new(edit(|a| {
                    a.project.set_loop_range(Some((BAR, 2 * BAR)));
                })),
            ),
            ("Switch looping off", Box::new(ctrl_l)),
            (
                "Change the master gain",
                Box::new(edit(|a| a.project.set_master_gain_db(-3.0))),
            ),
            (
                "Change the scale",
                Box::new(edit(|a| {
                    let scale = Scale {
                        root: 2,
                        kind: ScaleKind::Dorian,
                    };
                    assert!(a.project.set_scale(0, Some(scale)));
                })),
            ),
            (
                "Add note",
                Box::new(edit(|a| {
                    a.project
                        .track_mut(0)
                        .unwrap()
                        .add_note(Note::new(0, PPQ, 60));
                })),
            ),
            (
                "Move note",
                Box::new(edit(|a| {
                    a.project.track_mut(0).unwrap().move_note(0, PPQ, 64);
                })),
            ),
            (
                "Resize note",
                Box::new(edit(|a| {
                    a.project.track_mut(0).unwrap().resize_note(0, 2 * PPQ);
                })),
            ),
            (
                "Change velocity",
                Box::new(edit(|a| {
                    let track = a.project.track_mut(0).unwrap();
                    track.edit_notes(&[0], |n| Note { vel: 0.3, ..n });
                })),
            ),
            (
                "Delete note",
                Box::new(edit(|a| {
                    a.project.track_mut(0).unwrap().remove_note(0);
                })),
            ),
            (
                "Rename instrument",
                Box::new(edit(|a| instrument(a).name += "!")),
            ),
            (
                "Change instrument gain",
                Box::new(edit(|a| instrument(a).gain = 0.25)),
            ),
            ("Add keyframe", Box::new(click("Add keyframe"))),
            (
                "Delete keyframe",
                Box::new(keyframe_menu("Delete keyframe")),
            ),
            ("Edit wave", Box::new(keyframe_menu("Square"))),
            (
                "Convert keyframe to harmonics",
                Box::new(choose_kind("Harmonics")),
            ),
            (
                "Edit harmonics",
                Box::new(edit(|a| {
                    if let Some(Wave::Harmonics(harmonics)) = sound(a).wave_mut(0) {
                        harmonics.set_amp(1, 0.5).unwrap();
                    }
                })),
            ),
            (
                "Convert keyframe to a curve",
                Box::new(choose_kind("Curve")),
            ),
            (
                "Edit amp envelope",
                Box::new(edit(|a| sound(a).amp = bump())),
            ),
            (
                "Edit pitch envelope",
                Box::new(edit(|a| sound(a).pitch = bump())),
            ),
            (
                "Edit morph envelope",
                Box::new(edit(|a| sound(a).morph = bump())),
            ),
            ("Change tone", Box::new(edit(|a| sound(a).tone_gain = 0.5))),
            (
                "Add noise",
                Box::new(edit(|a| {
                    sound(a).noise = Some(NoiseLayer::single(
                        bump(),
                        NoiseFilter {
                            mode: FilterMode::LowPass,
                            cutoff_hz: 500.0,
                            q: 1.0,
                        },
                    ));
                })),
            ),
            (
                "Edit noise band",
                Box::new(edit(|a| {
                    sound(a).noise.as_mut().unwrap().bands_mut()[0]
                        .filter
                        .cutoff_hz = 900.0;
                })),
            ),
            (
                "Switch noise follows amp off",
                Box::new(edit(|a| {
                    sound(a).noise.as_mut().unwrap().follows_amp = false
                })),
            ),
            ("Remove noise", Box::new(edit(|a| sound(a).noise = None))),
            (
                "Change sound",
                Box::new(edit(|a| *instrument(a) = presets::built_in()[1].clone())),
            ),
        ];
        for (name, make) in &steps {
            let before = h.state().project.clone();
            make(&mut h);
            h.run();
            let after = h.state().project.clone();
            assert_ne!(after, before, "{name} changed nothing");
            assert_eq!(h.state().history.undo_name(), Some(*name));
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(h.state().project, before, "undo {name}");
            h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
            h.run();
            assert_eq!(h.state().project, after, "redo {name}");
        }
    }

    /// A window showing `app`'s Sound tab alone, as large as the mockup, so the whole view
    /// is in sight.
    fn sound_window_of(mut app: App) -> Harness<'static, App> {
        app.dock = DockState::new(vec![Tab::Sound]);
        app.start.close();
        let mut h = Harness::builder()
            .with_size(vec2(1440.0, 1000.0))
            .with_step_dt(1.0 / 60.0)
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h
    }

    #[test]
    fn the_sound_tab_fits_at_1800_by_1000_with_the_lfos_off() {
        // Canon in D's ground bass in Sound alone, as the docs' screenshot shows it: the
        // instrument column, its LFOs off, is no taller than the zone's sections need, so
        // nothing scrolls.
        let margin = crate::mockups::HARNESS_MARGIN;
        let mut h = Harness::builder()
            .with_size(vec2(1800.0, 1000.0) + vec2(2.0, 2.0) * margin)
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                offline_app(None),
            );
        h.run();
        h.get_by_label("Canon in D").click();
        h.run();
        h.state_mut().dock = DockState::new(vec![Tab::Sound]);
        h.run();
        let track = (h.query_all_by_role_and_label(Role::Button, "Ground bass"))
            .map(|n| n.rect())
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("the track's button");
        click_at(&mut h, track.center());
        let inst = &h.state().project.tracks()[4].instrument;
        assert_eq!(
            (inst.name.as_str(), inst.voice.lfos),
            ("Bass", [None, None])
        );
        assert!(
            h.query_by_role(Role::ScrollBar).is_none(),
            "the Sound tab scrolls"
        );
    }

    /// The window with Sound in sight, Init's bake in.
    fn sound_window() -> Harness<'static, App> {
        sound_window_of(no_audio())
    }

    #[test]
    fn the_partial_fields_keep_room_for_their_values_and_labels() {
        let names = [
            "Partial ratio",
            "Partial level",
            "Partial attack",
            "Partial decay",
            "Partial knee",
            "Partial decay 2",
            "Partial beat",
            "Partial beat level",
            "Partial beat decay",
            "Partial beat phase",
        ];
        // Sound alone 1440 wide, Partials a third of the row beside the instrument
        // column; 1000 wide, the sections one under another.
        for width in [1440.0, 1000.0] {
            let mut app = no_audio();
            app.dock = DockState::new(vec![Tab::Sound]);
            app.start.close();
            let mut h = Harness::builder()
                .with_size(vec2(width, 1000.0))
                .build_ui_state(theme::themed(|ui, app: &mut App| app.draw(ui)), app);
            h.run();
            for name in names {
                let field = h.get_by_role_and_label(Role::SpinButton, name).rect();
                // Room for "−40.0 dB", whose label is no wider.
                assert!(field.width() >= 72.0, "{width} wide: {name} is {field:?}");
            }
        }
    }

    /// The first keyframe of the selected track's sound.
    fn first_wave(h: &Harness<'_, App>) -> Wave {
        h.state().project.tracks()[0].instrument.zones()[0]
            .sound
            .waves()[0]
            .clone()
    }

    /// The keyframes of the bake sent for track 1's instrument.
    fn sent_waves(app: &App) -> Vec<Arc<synth_core::bake::BakedWave>> {
        let instrument = &app.project.tracks()[0].instrument;
        let sent = app
            .sent
            .get(instrument)
            .expect("a bake sent for the instrument");
        sent.zones()[0].waves.clone()
    }

    /// Whether the bake the engine plays is the selected track's keyframes as they are
    /// now.
    fn plays_its_keyframes(h: &Harness<'_, App>) -> bool {
        let app = h.state();
        let waves = app.project.tracks()[0].instrument.zones()[0].sound.waves();
        let sent = sent_waves(app);
        let mut baker = Baker::new();
        waves.len() == sent.len()
            && waves.iter().zip(&sent).all(|(wave, baked)| {
                baker.bake_wave_from(wave, baked.first_level(), baked.fine()) == **baked
            })
    }

    #[test]
    fn converting_a_keyframe_plays_the_new_one_and_undoes_in_one_step() {
        let mut h = sound_window();
        let Wave::Curve(curve) = first_wave(&h) else {
            panic!("Init's keyframe is a curve");
        };
        let mut baker = Baker::new();
        h.get_by_role_and_label(Role::RadioButton, "Harmonics")
            .click();
        h.run();
        let harmonics = baker.curve_to_harmonics(&curve);
        assert_eq!(first_wave(&h), Wave::Harmonics(harmonics.clone()));
        assert!(plays_its_keyframes(&h));
        h.get_by_label("Harmonics keyframe 1");
        assert_eq!(
            h.state().history.undo_name(),
            Some("Convert keyframe to harmonics")
        );
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(first_wave(&h), Wave::Curve(curve.clone()));
        assert!(plays_its_keyframes(&h));
        h.get_by_label("Wave keyframe 1");

        h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
        h.run();
        h.get_by_role_and_label(Role::RadioButton, "Curve").click();
        h.run();
        let back = baker.harmonics_to_curve(&harmonics);
        assert_eq!(first_wave(&h), Wave::Curve(back));
        assert!(plays_its_keyframes(&h));
        h.get_by_label("Wave keyframe 1");
        assert_eq!(
            h.state().history.undo_name(),
            Some("Convert keyframe to a curve")
        );
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(first_wave(&h), Wave::Harmonics(harmonics));
        assert!(plays_its_keyframes(&h));
    }

    #[test]
    fn dragging_a_harmonic_bar_sets_its_level_in_one_named_step() {
        let mut h = sound_window();
        h.get_by_role_and_label(Role::RadioButton, "Harmonics")
            .click();
        h.run();
        let converted = h.state().project.clone();
        let Wave::Harmonics(before) = first_wave(&h) else {
            panic!("converted to harmonics");
        };
        // Init's triangle has no second harmonic: drag it up to -20 dB.
        let label = "Harmonics keyframe 1";
        let (from, to) = (
            bar_pos(&h.ctx, label, 2, -40.0),
            bar_pos(&h.ctx, label, 2, -20.0),
        );
        drag(&mut h, from, to);
        let Wave::Harmonics(after) = first_wave(&h) else {
            panic!("still harmonics");
        };
        let (amps, old) = (after.amps(), before.amps());
        let level = 20.0 * (amps[1] / amps[0]).log10();
        assert!((level + 20.0).abs() < 0.5, "{level} dB");
        assert!(
            amps.iter()
                .zip(old)
                .enumerate()
                .all(|(i, (a, b))| i == 1 || a == b)
        );
        assert_eq!(after.phases(), before.phases());
        assert!(plays_its_keyframes(&h), "the sound follows");
        assert_eq!(h.state().history.undo_name(), Some("Edit harmonics"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(h.state().project, converted, "one undo takes back the drag");
    }

    #[test]
    fn the_scale_menu_picks_a_key_then_a_kind_and_snap_to_scale_waits_for_one() {
        use egui_kittest::kittest::NodeT;
        let mut h = window(no_audio());
        let snap_disabled = |h: &Harness<'_, App>| {
            h.get_by_label("Snap to scale")
                .accesskit_node()
                .is_disabled()
        };
        assert!(snap_disabled(&h), "no scale yet");
        // A key gives its major scale; a kind keeps the key. The menu stays open for both.
        h.get_by_role_and_label(Role::ComboBox, "Scale").click();
        h.run();
        h.get_by_label("F#").click();
        h.run();
        let f_sharp_major = Scale {
            root: 6,
            kind: ScaleKind::Major,
        };
        assert_eq!(h.state().project.scale_at(0), Some(f_sharp_major));
        h.get_by_label("F# minor pentatonic").click();
        h.run();
        let chosen = Scale {
            root: 6,
            kind: ScaleKind::MinorPentatonic,
        };
        assert_eq!(h.state().project.scale_at(0), Some(chosen));
        assert_eq!(h.state().history.undo_name(), Some("Change the scale"));
        // Another key keeps the kind.
        h.get_by_label("A").click();
        h.run();
        let a_minor = Scale { root: 9, ..chosen };
        assert_eq!(h.state().project.scale_at(0), Some(a_minor));
        // Out of the menu, Snap to scale can switch on; Ghost notes, on at first, off.
        h.key_press(Key::Escape);
        h.run();
        assert!(!snap_disabled(&h));
        h.get_by_label("Snap to scale").click();
        h.run();
        assert!(h.state().roll.snap_to_scale);
        h.get_by_label("Ghost notes").click();
        h.run();
        assert!(!h.state().roll.ghosts);
        // None takes the scale away.
        h.get_by_role_and_label(Role::ComboBox, "Scale").click();
        h.run();
        h.get_by_label("None").click();
        h.run();
        assert_eq!(h.state().project.scale_at(0), None);
    }

    const C_MAJOR: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };

    #[test]
    fn the_chord_helper_names_the_selected_chord_by_symbol_and_numeral_in_the_strips_key() {
        use synth_core::theory;
        // No key without a scale or notes: the strip says how to get one. Standard keeps the
        // chord helper out of the way until View switches it on.
        let mut h = window(no_audio());
        view_menu(&mut h, Role::CheckBox, "Chord helper");
        h.get_by_label("No key yet: choose one from Scale, or add notes for the app to guess it");
        assert!(h.query_by_label("I C").is_none());
        // C E G, then D F A C over F.
        let notes = [
            Note::new(0, PPQ, 60),
            Note::new(0, PPQ, 64),
            Note::new(0, PPQ, 67),
            Note::new(BAR, PPQ, 65),
            Note::new(BAR, PPQ, 69),
            Note::new(BAR, PPQ, 72),
            Note::new(BAR, PPQ, 74),
        ];
        let mut app = no_audio();
        app.roll.chord_helper = true;
        let mut h = window_with_notes(app, &notes);
        h.get_by_label("none selected");
        // Without a scale, the key is the one guessed from the notes.
        let guess = theory::song_key(&h.state().project, 0).unwrap().scale;
        let guessed = format!("Chords of {} (guessed)", theory::key_name(guess));
        h.get_by_label(&guessed);
        // A scale sets it.
        assert!(h.state_mut().project.set_scale(0, Some(C_MAJOR)));
        h.state_mut().roll.selected = vec![0, 1, 2];
        h.run();
        h.get_by_label("Chords of C major");
        h.get_by_label("C · I");
        // The bass decides between names sharing notes, and the others are offered.
        h.state_mut().roll.selected = vec![3, 4, 5, 6];
        h.run();
        h.get_by_label("F6 · IV6");
        h.get_by_label("or Dm7/F");
        h.state_mut().roll.selected = vec![0, 1];
        h.run();
        h.get_by_label("no chord");
    }

    #[test]
    fn the_chord_helpers_sevenths_switch_shows_the_keys_seventh_chords() {
        let mut app = no_audio();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.roll.chord_helper = true;
        let mut h = window(app);
        let triads = [
            "I C",
            "ii Dm",
            "iii Em",
            "IV F",
            "V G",
            "vi Am",
            "vii° Bdim",
        ];
        let sevenths = [
            "Imaj7 Cmaj7",
            "ii7 Dm7",
            "iii7 Em7",
            "IVmaj7 Fmaj7",
            "V7 G7",
            "vi7 Am7",
            "viiø7 Bm7b5",
        ];
        // How many of `labels` the strip shows as buttons.
        let shown = |h: &Harness<'_, App>, labels: &[&str]| {
            labels
                .iter()
                .filter(|&&l| h.query_by_role_and_label(Role::Button, l).is_some())
                .count()
        };
        // A triad picked is put back when the sevenths take its place.
        h.get_by_role_and_label(Role::Button, "V G").click();
        h.run();
        assert!(h.state().roll.chord.is_some());
        assert_eq!((shown(&h, &triads), shown(&h, &sevenths)), (7, 0));
        h.get_by_role_and_label(Role::CheckBox, "Sevenths").click();
        h.run();
        assert_eq!((shown(&h, &triads), shown(&h, &sevenths)), (0, 7));
        assert_eq!(h.state().roll.chord, None);
        h.get_by_role_and_label(Role::CheckBox, "Sevenths").click();
        h.run();
        assert_eq!((shown(&h, &triads), shown(&h, &sevenths)), (7, 0));
    }

    /// Where `tick` falls in key `key`'s row of the Piano roll: 0.1 points per tick, as a
    /// new app shows it, and 14-point rows from the view's top key.
    fn in_row(h: &Harness<'_, App>, tick: u32, key: u8) -> Pos2 {
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        let y = roll.top() + (h.state().roll.top - f32::from(key) - 0.5) * 14.0;
        pos2(roll.left() + tick as f32 * 0.1, y)
    }

    #[test]
    fn each_of_a_keys_chords_is_placed_with_a_click_in_one_named_step_that_undoes() {
        use synth_core::theory;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.history.clear(&app.project);
        app.roll.chord_helper = true;
        let mut h = window(app);
        let chords = theory::key_chords(C_MAJOR, false);
        let mut placed = Vec::new();
        for (i, chord) in (0..).zip(chords) {
            let label = format!("{} {}", chord.numeral(C_MAJOR), chord.name(Some(C_MAJOR)));
            h.get_by_role_and_label(Role::Button, &label).click();
            h.run();
            assert_eq!(h.state().roll.chord, Some(chord), "{label} picked");
            // An eighth apart, each from its root's row in middle C's octave, scrolled
            // into view.
            let start = i * PPQ / 2;
            let root = 60 + chord.root;
            h.state_mut().roll.top = f32::from(root) + 3.0;
            h.run();
            let at = in_row(&h, start + 10, root);
            click_at(&mut h, at);
            for key in chord.keys(root).unwrap() {
                placed.push(Note::new(start, PPQ / 4, key));
            }
            assert_eq!(notes(&h), placed, "{label}");
            let name = format!("Place {}", piano_roll::chord_words(chord, Some(C_MAJOR)));
            assert_eq!(h.state().history.undo_name(), Some(name.as_str()));
            h.get_by_label(&format!(
                "{} · {}",
                chord.name(Some(C_MAJOR)),
                chord.numeral(C_MAJOR)
            ));
        }
        assert_eq!(placed[..3], [60, 64, 67].map(|k| Note::new(0, PPQ / 4, k)));
        // The previews die away; then the engine plays the chords.
        render(&mut engine, 96_000);
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected, "the engine plays them");
        for undone in (0..chords.len()).rev() {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(notes(&h), placed[..3 * undone]);
        }
        assert_eq!(h.state().history.undo_name(), None, "a step each");
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected, "undone, the chords go");
    }

    #[test]
    fn a_chord_picked_goes_with_its_song_on_new() {
        let mut app = no_audio();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.roll.chord_helper = true;
        let mut h = window(app);
        h.get_by_role_and_label(Role::Button, "V G").click();
        h.run();
        assert!(h.state().roll.chord.is_some());
        // With the Piano roll out of sight, New, then Place chord.
        h.state_mut().dock = DockState::new(vec![Tab::Arrange]);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::N);
        h.run();
        if let Some(answer) = h.query_by_role_and_label(Role::Button, "Don't save") {
            answer.click();
            h.run();
        }
        assert_eq!(h.state().project.scale_at(0), None, "a new song");
        assert_eq!(h.state().roll.chord, None);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        h.run();
        assert_eq!(notes(&h), [], "nothing placed");
    }

    #[test]
    fn a_chord_from_the_strip_isnt_shown_as_the_library_trying_its_instrument() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.roll.chord_helper = true;
        let mut h = window(app);
        let stop = |h: &Harness<'_, App>| h.query_by_role_and_label(Role::Button, "Stop").is_some();
        // The Library tries the Snare, and its Stop stops it; the Snare stays picked.
        entry_at(&mut h, "Snare");
        h.get_by_role_and_label(Role::Button, "Snare").click();
        h.run();
        render(&mut engine, 4_800);
        h.run();
        assert!(stop(&h), "trying the Snare");
        h.get_by_role_and_label(Role::Button, "Stop").click();
        h.run();
        render(&mut engine, 4_800);
        h.run();
        assert!(!stop(&h));
        // A chord from the strip plays, and the Library doesn't show it as the Snare's.
        h.get_by_role_and_label(Role::Button, "V G").click();
        h.run();
        render(&mut engine, 4_800);
        h.run();
        let audio = h.state().audio.as_ref().unwrap();
        assert!(audio.shared.is_previewing(), "the chord plays");
        assert!(!stop(&h), "no Stop for the Snare while the chord plays");
    }

    #[test]
    fn a_strip_chord_plays_from_the_preview_slot_and_ctrl_enter_places_it_at_the_playhead() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.history.clear(&app.project);
        app.roll.chord_helper = true;
        let instrument = Arc::clone(&app.project.tracks()[0].instrument);
        let mut h = window(app);
        let before = h.state().project.clone();
        // Nothing picked, nothing placed.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        h.run();
        assert_eq!(h.state().project, before);
        // From the keyboard: the focus on a chord's button, Space plays and picks it, and
        // takes up the Draw tool.
        h.state_mut().roll.tool = Tool::Select;
        h.get_by_role_and_label(Role::Button, "V G").focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
        let g = synth_core::theory::Chord::new(7, synth_core::theory::Quality::Major);
        assert_eq!(h.state().roll.chord, Some(g));
        assert_eq!(h.state().roll.tool, Tool::Draw);
        let heard_now = render(&mut engine, 48_000);
        // G B D from middle C up, alone in an engine's preview slot.
        let notes_played = [67, 71, 74].map(|key| library::PhraseNote {
            start: 0.0,
            len: 4.0 * library::EIGHTH,
            key,
            vel: NEW_NOTE_VEL,
        });
        let (mut alone, mut tx, _retired) = Engine::with_queues(48_000.0, Arc::default());
        let preview = [
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: Arc::new(InstrumentBaker::new().bake(&instrument)),
            },
            Command::Preview(Some(library::events(&notes_played, 48_000.0))),
        ];
        for command in preview {
            tx.push(command).unwrap();
        }
        let expected = render(&mut alone, 48_000);
        assert!(heard_now.iter().any(|&s| s.abs() > 0.01), "it plays");
        assert!(
            same_sound(&heard_now, &expected),
            "G, from the preview slot"
        );
        assert_eq!(h.state().project, before, "hearing changes no track");
        // Ctrl+Enter places it at the playhead, the song's start.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        h.run();
        assert_eq!(notes(&h), [67, 71, 74].map(|k| Note::new(0, PPQ / 4, k)));
        assert_eq!(h.state().history.undo_name(), Some("Place G major"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(h.state().project, before);
        // Pressed again, the chord's button puts it back.
        h.key_press(Key::Space);
        h.run();
        assert_eq!(h.state().roll.chord, None);
    }

    #[test]
    fn with_the_piano_roll_out_of_sight_another_tracks_selection_edits_nothing() {
        let c = [60, 64, 67].map(|k| Note::new(0, PPQ, k));
        let d = [62, 65, 69].map(|k| Note::new(0, PPQ, k));
        let mut app = no_audio();
        app.dock = DockState::new(vec![Tab::Arrange]);
        let mut h = window_with_tracks(app, &[&c, &d]);
        // Track 1's notes selected, and its first under the pointer, when last shown.
        h.state_mut().roll.selected = vec![0, 1, 2];
        h.state_mut().roll.hovered = Some(0);
        h.get_by_label("Track 2").click();
        h.run();
        h.key_press(Key::Escape);
        h.run();
        let before = h.state().project.clone();
        for (modifiers, key) in [
            (Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowUp),
            (Modifiers::NONE, Key::ArrowUp),
            (Modifiers::NONE, Key::Delete),
        ] {
            h.key_press_modifiers(modifiers, key);
            h.run();
            assert_eq!(h.state().project, before, "{modifiers:?} {key:?}");
        }
        // Track 2's own selection, made out of sight, is the one the commands act on.
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowUp);
        h.run();
        let keys: Vec<u8> = (h.state().project.tracks()[1].notes().iter())
            .map(|n| n.key)
            .collect();
        assert_eq!(keys, [74, 65, 69], "F A D");
        assert_eq!(notes(&h), c, "track 1 untouched");
        // A track added is selected, without track 2's selection: notes coming to it (from
        // the Drum grid, say) aren't selected.
        h.get_by_role_and_label(Role::Button, "Add track").click();
        h.run();
        assert_eq!(h.state().selected, 2);
        let added = h.state_mut().project.track_mut(2).unwrap();
        assert!(added.add_notes(&d).is_some());
        let before = h.state().project.clone();
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowUp);
        h.run();
        assert_eq!(h.state().project, before, "nothing selected on track 3");
    }

    #[test]
    fn the_inversion_commands_turn_the_selected_chord_a_step_each_and_undo() {
        use egui_kittest::kittest::NodeT;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        app.roll.chord_helper = true;
        let triad = [60, 64, 67].map(|k| Note::new(0, PPQ, k));
        let mut h = window_with_notes(app, &triad);
        let keys = |h: &Harness<'_, App>| notes(h).iter().map(|n| n.key).collect::<Vec<_>>();
        let disabled = |h: &Harness<'_, App>, label: &str| {
            (h.get_by_role_and_label(Role::Button, label))
                .accesskit_node()
                .is_disabled()
        };
        assert!(disabled(&h, "Next inversion"), "nothing selected");
        h.state_mut().roll.selected = vec![0, 1];
        h.run();
        assert!(disabled(&h, "Next inversion"), "not a chord");
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        let up = Modifiers::COMMAND | Modifiers::SHIFT;
        h.key_press_modifiers(up, Key::ArrowUp);
        h.run();
        assert_eq!(keys(&h), [72, 64, 67], "E G C");
        assert_eq!(h.state().history.undo_name(), Some("Next inversion"));
        h.get_by_label("C/E · I");
        h.get_by_role_and_label(Role::Button, "Next inversion")
            .click();
        h.run();
        assert_eq!(keys(&h), [72, 76, 67], "G C E");
        h.get_by_label("C/G · I");
        h.get_by_role_and_label(Role::Button, "Previous inversion")
            .click();
        h.run();
        assert_eq!(keys(&h), [72, 64, 67], "back to E G C");
        assert_eq!(h.state().history.undo_name(), Some("Previous inversion"));
        h.key_press_modifiers(up, Key::ArrowDown);
        h.run();
        assert_eq!(keys(&h), [60, 64, 67], "back to C E G");
        assert_eq!(h.state().roll.selected, [0, 1, 2], "still selected");
        // Each turn is a step; nothing else changed.
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected, "the engine plays C E G");
        for back in [[72, 64, 67], [72, 76, 67], [72, 64, 67], [60, 64, 67]] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(keys(&h), back);
        }
        assert_eq!(h.state().history.undo_name(), None, "a step each");
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        h.run();
        assert_eq!(keys(&h), [72, 64, 67], "redone");
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected, "the engine plays E G C");
    }

    /// Points at `tick` in key `key`'s row of the Piano roll, and lets the tooltip show.
    fn point_at(h: &mut Harness<'_, App>, tick: u32, key: u8) {
        let at = in_row(h, tick, key);
        h.hover_at(at);
        h.run();
    }

    #[test]
    fn hints_ring_a_note_outside_the_key_and_a_clash_but_not_a_passing_note() {
        // D, a passing D# and E, then G# on the strong third beat, under Track 2's A; on
        // the weak second beat, Track 2's F is a semitone from the E. (G# and D# are no
        // blues: only D# is a flat third, fifth or seventh of C.)
        let lead = [
            Note::new(0, PPQ / 2, 62),
            Note::new(PPQ / 2, PPQ / 2, 63),
            Note::new(PPQ, PPQ, 64),
            Note::new(2 * PPQ, PPQ, 68),
        ];
        let other = [Note::new(PPQ, PPQ, 65), Note::new(2 * PPQ, PPQ, 69)];
        let mut app = no_audio();
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        let mut h = window_with_tracks(app, &[&lead, &other]);
        h.state_mut().roll.top = 70.0;
        h.run();
        let g_sharp = synth_core::theory::spell(8, Some(C_MAJOR));
        let out_of_key = format!("{g_sharp} isn't in C major. That's fine if you meant it.");
        let out_of_key = out_of_key.as_str();
        let clash = format!(
            "{g_sharp} clashes with A in Track 2: a semitone (one key) apart, on a strong beat \
             of the bar. That's fine if you meant it."
        );
        let clash = clash.as_str();
        let hinted = 2 * PPQ + 50;
        point_at(&mut h, hinted, 68);
        h.get_by_label("G#4");
        h.get_by_label(out_of_key);
        h.get_by_label(clash);
        // The passing D# and the E on a weak beat have none.
        for (tick, key, name) in [(PPQ / 2 + 50, 63, "D#4"), (PPQ + 50, 64, "E4")] {
            point_at(&mut h, tick, key);
            h.get_by_label(name);
            assert!(h.query_by_label_contains("meant it").is_none(), "{name}");
        }
        // The count lists each hint, to dismiss for the song in one undo step.
        h.get_by_label("2 hints").click();
        h.run();
        let dismiss = format!("Dismiss {g_sharp} outside the key");
        h.get_by_role_and_label(Role::Button, &dismiss).click();
        h.run();
        assert_eq!(h.state().project.dismissed_hints(), [Hint::OutOfKey(8)]);
        assert_eq!(h.state().history.undo_name(), Some("Dismiss hint"));
        point_at(&mut h, hinted, 68);
        assert!(h.query_by_label(out_of_key).is_none());
        h.get_by_label(clash);
        h.get_by_label("1 hint");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        point_at(&mut h, hinted, 68);
        h.get_by_label(out_of_key);
        // Dismissed again, Show dismissed hints brings it back.
        h.get_by_label("2 hints").click();
        h.run();
        let dismiss = format!("Dismiss {g_sharp} against A");
        h.get_by_role_and_label(Role::Button, &dismiss).click();
        h.run();
        assert_eq!(h.state().project.dismissed_hints(), [Hint::Clash(8)]);
        h.get_by_label("1 hint").click();
        h.run();
        h.get_by_label("Show dismissed hints").click();
        h.run();
        assert_eq!(h.state().project.dismissed_hints(), []);
        assert_eq!(h.state().history.undo_name(), Some("Show dismissed hints"));
        // Hints off, nothing is marked or counted.
        view_menu(&mut h, Role::CheckBox, "Hints");
        point_at(&mut h, hinted, 68);
        h.get_by_label("G#4");
        assert!(h.query_by_label_contains("meant it").is_none());
        assert!(h.query_by_label("2 hints").is_none());
    }

    /// Which helpers are on: hints, Snap to scale, the chord helper's row, the explanation.
    fn helpers(h: &Harness<'_, App>) -> [bool; 4] {
        let app = h.state();
        let row = h.query_by_label_contains("No key yet").is_some();
        assert_eq!(row, app.roll.chord_helper, "the row shows while it is on");
        [
            app.roll.hints,
            app.roll.snap_to_scale,
            row,
            app.show_explanation,
        ]
    }

    #[test]
    fn each_assist_level_switches_the_helpers_and_settings_change_it_at_once() {
        let mut h = window(offline_app(None));
        assert_eq!(h.state().settings.assist, Some(Assist::Standard));
        assert_eq!(helpers(&h), [true, false, false, true], "Standard");
        open_settings(&mut h);
        h.get_by_role_and_label(Role::RadioButton, "Beginner")
            .click();
        h.run();
        assert_eq!(helpers(&h), [true, true, true, true], "Beginner");
        h.get_by_role_and_label(Role::RadioButton, "Pro").click();
        h.run();
        assert_eq!(helpers(&h), [false, false, false, false], "Pro");
        // Each keeps its own switch.
        view_menu(&mut h, Role::CheckBox, "Chord helper");
        assert_eq!(helpers(&h), [false, false, true, false]);
        h.get_by_role_and_label(Role::RadioButton, "Standard")
            .click();
        h.run();
        assert_eq!(helpers(&h), [true, false, false, true], "Standard again");
        h.get_by_role_and_label(Role::RadioButton, "Pro").click();
        h.run();

        // The level is a setting, kept for the next launch.
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        let mut app = offline_app(Some(&storage));
        app.files.answer_dialogs_in_tests();
        let mut h = first_launch(app);
        assert_eq!(h.state().settings.assist, Some(Assist::Pro));
        assert!(h.query_by_label("How much help?").is_none(), "asked once");
        // A demo opened under Pro keeps its explanation out of the way until View shows it.
        h.get_by_label("Band demo").click();
        h.run();
        assert_eq!(explained(&h), [false; 3]);
        view_menu(&mut h, Role::CheckBox, "Song explanation");
        assert_eq!(explained(&h), [true; 3]);
    }

    #[test]
    fn the_first_launch_asks_the_assist_level_before_the_start_screen() {
        let welcome = "Welcome to TinkerTone";
        let mut h = first_launch(App::new(no_output, NO_PORTS, None, None));
        h.get_by_label("How much help?");
        assert!(h.query_by_label(welcome).is_none());
        // Its line, long enough to wrap, wraps before the close button.
        let line = h
            .get_by_label_contains("How much should the app point out")
            .rect();
        let close = h.get_by_role_and_label(Role::Button, "Close").rect();
        assert!(!line.intersects(close), "{line:?} {close:?}");
        h.get_by_role_and_label(Role::Button, "Beginner").click();
        h.run();
        assert!(h.query_by_label("How much help?").is_none());
        h.get_by_label(welcome);
        assert_eq!(h.state().settings.assist, Some(Assist::Beginner));
        assert_eq!(helpers(&h)[..2], [true, true]);
        // Closed unanswered, it starts at Standard.
        let mut h = first_launch(App::new(no_output, NO_PORTS, None, None));
        h.key_press(Key::Escape);
        h.run();
        assert!(h.query_by_label("How much help?").is_none());
        assert_eq!(h.state().settings.assist, Some(Assist::Standard));
        h.get_by_label(welcome);
    }

    #[test]
    fn a_drag_and_a_bout_of_typing_are_one_step_each() {
        let mut h = window(no_audio());
        let before = h.state().project.clone();
        let slider = h.get_by_role_and_label(Role::Slider, "Master").rect();
        drag(&mut h, slider.center(), slider.left_center());
        assert!(h.state().project.master_gain_db() < before.master_gain_db());
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(
            h.state().project,
            before,
            "one undo takes back the whole drag"
        );

        h.get_by_role_and_label(Role::TextInput, "Name").click();
        h.run();
        h.get_by_role_and_label(Role::TextInput, "Name")
            .type_text(" lead");
        h.run();
        // In the field, Ctrl+Z is the field's own; leaving it ends the step.
        h.key_press(Key::Escape);
        h.run();
        assert_eq!(h.state().project.tracks()[0].name, "Track 1 lead");
        assert_eq!(h.state().history.undo_name(), Some("Rename track"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(h.state().project, before, "one undo takes back the typing");
    }

    #[test]
    fn edit_undo_names_the_step_and_undoing_to_the_saved_song_clears_its_star() {
        let mut h = window(no_audio());
        h.get_by_label("Untitled");
        h.get_by_role_and_label(Role::Button, "Add track").click();
        h.run();
        h.get_by_label("Untitled *");
        h.get_by_label("Edit").click();
        h.run();
        h.get_by_label("Undo Add track").click();
        h.run();
        h.get_by_label("Untitled");
        h.get_by_label("Edit").click();
        h.run();
        h.get_by_label("Redo Add track");
        actions::rest_on(&mut h, "Undo");
        h.get_by_label("Nothing to undo");
    }

    #[test]
    fn a_new_song_starts_its_own_history() {
        let mut h = window(no_audio());
        h.get_by_role_and_label(Role::Button, "Add track").click();
        h.run();
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New").click();
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert_eq!(h.state().history.undo_name(), None);
        assert_eq!(h.state().project.tracks().len(), 1);
    }

    #[test]
    fn a_note_clicked_in_past_the_end_takes_the_end_to_its_bar_in_the_same_undo_step() {
        let mut app = no_audio();
        // The 4 bars, and the 2 the view shows past the end.
        app.roll.zoom = 0.02;
        let mut h = window(app);
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        let in_bar_5 = pos2(
            roll.left() + (4 * BAR + PPQ / 2) as f32 * 0.02,
            roll.center().y,
        );
        h.hover_at(in_bar_5);
        h.run();
        h.drag_at(in_bar_5);
        h.step();
        h.drop_at(in_bar_5);
        // A few frames more, as moving the mouse would give: none may split the step.
        h.run_steps(3);
        assert_eq!(h.state().project.length(), 5 * BAR);
        assert_eq!(h.state().history.undo_name(), Some("Add note"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(
            h.state().project.length(),
            4 * BAR,
            "the note and its bar go together"
        );
        assert!(h.state().project.tracks()[0].notes().is_empty());
    }

    #[test]
    fn ctrl_brackets_set_the_loop_start_and_end_at_the_playhead() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window(app);
        // Moves the playhead to `tick` in the engine, then presses Ctrl with `key`.
        let mut press_at = |h: &mut Harness<'_, App>, tick: u32, key: Key| {
            let at = Tempo::new(120.0).map(48_000.0).sample(tick);
            let audio = h.state_mut().audio.as_mut().expect("an offline output");
            audio.seek(at);
            render(&mut engine, 32);
            h.key_press_modifiers(Modifiers::COMMAND, key);
            h.run();
        };
        press_at(&mut h, BAR + PPQ, Key::OpenBracket);
        assert_eq!(h.state().project.loop_range(), Some((BAR + PPQ, 4 * BAR)));
        press_at(&mut h, 2 * BAR + 2 * PPQ, Key::CloseBracket);
        assert_eq!(
            h.state().project.loop_range(),
            Some((BAR + PPQ, 2 * BAR + 2 * PPQ))
        );
        assert_eq!(h.state().history.undo_name(), Some("Set the loop"));
    }

    #[test]
    fn a_typed_length_is_one_undo_step_and_playback_stops_at_it() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window(app);
        assert!(plays_past(&mut h, &mut engine, 2 * BAR), "4 bars long");
        h.get_by_label("Length").click();
        h.run();
        h.get_by_label("Length").type_text("2");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(h.state().project.length(), 2 * BAR);
        assert_eq!(
            h.state().history.undo_name(),
            Some("Change the song length")
        );
        let stopped = !plays_past(&mut h, &mut engine, 2 * BAR);
        assert!(stopped, "stopped at the end of bar 2");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(h.state().project.length(), 4 * BAR);
        assert!(plays_past(&mut h, &mut engine, 2 * BAR), "4 bars again");
    }

    #[test]
    fn a_new_time_signature_is_one_undo_step_and_reaches_the_engine() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window(app);
        let end_of_4_bars_of_3_4 = 4 * 3 * PPQ;
        assert!(
            plays_past(&mut h, &mut engine, end_of_4_bars_of_3_4),
            "4 bars of 4/4"
        );
        h.get_by_label("Time signature").click();
        h.run();
        h.get_by_label("3/4").click();
        h.run();
        assert_eq!(
            h.state().history.undo_name(),
            Some("Change the time signature")
        );
        let stopped = !plays_past(&mut h, &mut engine, end_of_4_bars_of_3_4);
        assert!(stopped, "the song ends after 4 bars of 3/4");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        let start = h.state().project.meter().at(0).signature;
        assert_eq!(start, TimeSignature::FOUR_FOUR);
        let plays = plays_past(&mut h, &mut engine, end_of_4_bars_of_3_4);
        assert!(plays, "4 bars of 4/4 again");
    }

    #[test]
    fn with_the_eighth_triplet_snap_a_click_adds_a_note_on_a_triplet() {
        let mut app = no_audio();
        // An eighth-note triplet, 320 ticks, is 64 points wide.
        app.roll.zoom = 0.2;
        let mut h = window(app);
        h.get_by_label("snap").click();
        h.run();
        h.get_by_label("1/8T").click();
        h.run();
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        // Late in the second triplet, past where the third 16th starts.
        let x = roll.left() + (PPQ / 3 + 200) as f32 * 0.2;
        let in_triplet_2 = pos2(x, roll.center().y);
        h.hover_at(in_triplet_2);
        h.run();
        h.drag_at(in_triplet_2);
        h.step();
        h.drop_at(in_triplet_2);
        h.run();
        assert_eq!(h.state().project.tracks()[0].notes()[0].start, PPQ / 3);
    }

    /// The window for `app` with `notes` in its first track, and no history yet.
    fn window_with_notes(mut app: App, notes: &[Note]) -> Harness<'static, App> {
        let track = app.project.track_mut(0).unwrap();
        for &note in notes {
            track.add_note(note);
        }
        app.history.clear(&app.project);
        window(app)
    }

    fn notes(h: &Harness<'_, App>) -> Vec<Note> {
        h.state().project.tracks()[0].notes().to_vec()
    }

    /// Where `tick` falls in key 76's row of the Piano roll, as a new app shows it: 0.1
    /// points per tick, key 78 at the top, 14-point rows.
    fn in_row_76(h: &Harness<'_, App>, tick: u32) -> Pos2 {
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        pos2(roll.left() + tick as f32 * 0.1, roll.top() + 1.5 * 14.0)
    }

    #[test]
    fn the_arrow_keys_nudge_and_transpose_the_selection_each_press_one_undo_step() {
        let three = [
            Note::new(0, PPQ, 60),
            Note::new(PPQ, PPQ, 64),
            Note::new(2 * PPQ, PPQ, 67),
        ];
        let mut h = window_with_notes(no_audio(), &three);
        h.state_mut().roll.selected = vec![0, 1];
        // Nothing comes before the song's start: nothing moves.
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(h.state().history.undo_name(), None);
        for (modifiers, key) in [
            (Modifiers::NONE, Key::ArrowRight),
            (Modifiers::NONE, Key::ArrowUp),
            (Modifiers::COMMAND, Key::ArrowDown),
        ] {
            h.key_press_modifiers(modifiers, key);
            h.run();
            assert_eq!(h.state().history.undo_name(), Some("Move 2 notes"));
        }
        // A 16th later, a semitone up, then an octave down; the G stays.
        let moved = [
            Note::new(PPQ / 4, PPQ, 49),
            Note::new(PPQ + PPQ / 4, PPQ, 53),
            three[2],
        ];
        assert_eq!(notes(&h), moved);
        for _ in 0..3 {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
        }
        assert_eq!(notes(&h), three);
        assert_eq!(h.state().history.undo_name(), None, "a step each");
    }

    #[test]
    fn cut_then_paste_puts_the_notes_at_the_playhead_each_one_undo_step() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_notes(app, &[Note::new(0, PPQ, 60), Note::new(PPQ, PPQ, 64)]);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::X);
        h.run();
        assert!(notes(&h).is_empty());
        assert_eq!(h.state().history.undo_name(), Some("Delete 2 notes"));
        // The playhead just into bar 3: the notes go on the snap step before it.
        let audio = h.state_mut().audio.as_mut().expect("an offline output");
        audio.seek(Tempo::new(120.0).map(48_000.0).sample(2 * BAR + 100));
        render(&mut engine, 32);
        h.key_press_modifiers(Modifiers::COMMAND, Key::V);
        h.run();
        let pasted = [
            Note::new(2 * BAR, PPQ, 60),
            Note::new(2 * BAR + PPQ, PPQ, 64),
        ];
        assert_eq!(notes(&h), pasted);
        assert_eq!(h.state().history.undo_name(), Some("Add 2 notes"));
        assert_eq!(h.state().roll.selected, [0, 1], "the pasted notes");
    }

    /// Holds Ctrl and presses `key`. Gives what the press's frame put on the system
    /// clipboard, and whether it asked eframe for the clipboard's text, then lets go.
    fn ctrl_press(h: &mut Harness<'_, App>, key: Key) -> (Option<String>, bool) {
        let ctrl = Modifiers::COMMAND;
        h.event(egui::Event::ModifiersChanged(ctrl));
        h.step();
        h.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: ctrl,
        });
        h.step();
        let output = h.output();
        let copied = output
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        let asked = commands.contains(&egui::ViewportCommand::RequestPaste);
        h.key_up_modifiers(ctrl, key);
        h.run();
        (copied, asked)
    }

    #[test]
    fn a_focused_text_field_cuts_copies_and_pastes_with_ctrl_x_c_and_v() {
        let mut h = window(no_audio());
        h.get_by_role_and_label(Role::TextInput, "Name").click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        assert_eq!(
            ctrl_press(&mut h, Key::C),
            (Some("Track 1".to_owned()), false)
        );
        // Just the 1, so the track keeps a name for its button.
        h.key_press(Key::End);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
        h.run();
        assert_eq!(ctrl_press(&mut h, Key::X), (Some("1".to_owned()), false));
        assert_eq!(h.state().project.tracks()[0].name, "Track ");
        // egui can't read the clipboard: the field asks eframe, which answers with its text.
        assert_eq!(ctrl_press(&mut h, Key::V), (None, true));
        h.event(egui::Event::Paste("2".to_owned()));
        h.run();
        assert_eq!(h.state().project.tracks()[0].name, "Track 2");
    }

    #[test]
    fn with_a_labels_text_selected_ctrl_x_copies_it_and_ctrl_v_still_pastes_notes() {
        let note = Note::new(0, PPQ, 60);
        let mut h = window_with_notes(no_audio(), &[note]);
        h.state_mut().roll.selected = vec![0];
        let hint = "A–K play C4–C5 · Z/X octave";
        let rect = h.get_by_label(hint).rect();
        drag(
            &mut h,
            rect.left_center() + vec2(1.0, 0.0),
            rect.right_center(),
        );
        assert_eq!(ctrl_press(&mut h, Key::X), (Some(hint.to_owned()), false));
        assert_eq!(notes(&h), [note], "the selected note stays");
        assert!(h.state().clipboard.is_empty());
        // A label takes no paste: Ctrl+V pastes the notes copied before, where they were.
        let copied_before = Note::new(BAR, PPQ, 62);
        h.state_mut().clipboard = vec![copied_before];
        assert_eq!(ctrl_press(&mut h, Key::V), (None, false));
        assert_eq!(notes(&h), [note, copied_before]);
    }

    #[test]
    fn duplicate_puts_a_copy_just_after_the_selection() {
        let pair = [Note::new(0, PPQ, 60), Note::new(PPQ, PPQ / 2, 64)];
        let mut h = window_with_notes(no_audio(), &pair);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::D);
        h.run();
        // They span a beat and a half, so the copy starts a beat and a half later.
        let doubled = [
            pair[0],
            pair[1],
            Note::new(3 * PPQ / 2, PPQ, 60),
            Note::new(5 * PPQ / 2, PPQ / 2, 64),
        ];
        assert_eq!(notes(&h), doubled);
        assert_eq!(h.state().roll.selected, [2, 3], "the copies");
        assert_eq!(h.state().history.undo_name(), Some("Add 2 notes"));
    }

    #[test]
    fn quantize_from_the_edit_menu_moves_starts_to_the_nearest_snap_step() {
        let loose = [Note::new(100, PPQ, 60), Note::new(PPQ + 130, PPQ, 64)];
        let mut h = window_with_notes(no_audio(), &loose);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.get_by_label("Edit").click();
        h.run();
        h.get_by_label("Quantize").click();
        h.run();
        let tight = [Note::new(0, PPQ, 60), Note::new(PPQ + PPQ / 4, PPQ, 64)];
        assert_eq!(notes(&h), tight);
        assert_eq!(h.state().history.undo_name(), Some("Move 2 notes"));
    }

    #[test]
    fn delete_takes_the_selection_or_else_the_note_under_the_pointer() {
        let row = [0, 1, 2].map(|beat| Note::new(beat * PPQ, PPQ, 76));
        let mut h = window_with_notes(no_audio(), &row);
        h.state_mut().roll.selected = vec![0, 1];
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(notes(&h), [row[2]]);
        assert_eq!(h.state().history.undo_name(), Some("Delete 2 notes"));
        let over = in_row_76(&h, 2 * PPQ + 100);
        h.hover_at(over);
        h.run();
        h.key_press(Key::Backspace);
        h.run();
        assert!(notes(&h).is_empty());
        assert_eq!(h.state().history.undo_name(), Some("Delete note"));
    }

    #[test]
    fn dragging_selected_notes_moves_them_all_in_one_undo_step() {
        let pair = [Note::new(0, PPQ, 76), Note::new(PPQ, PPQ, 76)];
        let mut h = window_with_notes(no_audio(), &pair);
        h.state_mut().roll.selected = vec![0, 1];
        let (from, to) = (in_row_76(&h, 100), in_row_76(&h, 2 * PPQ + 100));
        drag(&mut h, from, to);
        let moved = [Note::new(2 * PPQ, PPQ, 76), Note::new(3 * PPQ, PPQ, 76)];
        assert_eq!(notes(&h), moved);
        assert_eq!(h.state().history.undo_name(), Some("Move 2 notes"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(notes(&h), pair);
    }

    #[test]
    fn deleting_the_first_track_leaves_nothing_selected_on_the_next() {
        let one = [Note::new(0, PPQ, 60), Note::new(PPQ, PPQ, 62)];
        let two = [Note::new(0, PPQ, 48), Note::new(PPQ, PPQ, 50)];
        let mut h = window_with_tracks(no_audio(), &[&one, &two]);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        assert_eq!(h.state().roll.selected, [0, 1]);
        h.get_by_label("Delete track").click();
        h.run();
        // Track 2 takes the first place; none of its notes are selected, so Delete leaves
        // them.
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(track_notes(&h, 0), two);
    }

    #[test]
    fn a_dragged_track_moves_in_one_undo_step_and_undo_puts_it_back() {
        let mut app = no_audio();
        for name in ["B", "C"] {
            let track = Track::new(name, synth_core::instrument::Instrument::init());
            app.project.add_track(track);
        }
        app.project.track_mut(0).unwrap().name = "A".to_owned();
        app.tracks.armed = Some(2);
        app.history.clear(&app.project);
        let mut h = window(app);
        let names = |h: &Harness<'_, App>| {
            let tracks = h.state().project.tracks();
            tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>()
        };
        let (a, c) = (h.get_by_label("A").rect(), h.get_by_label("C").rect());
        drag(&mut h, a.center(), c.center() + vec2(0.0, c.height()));
        assert_eq!(names(&h), ["B", "C", "A"]);
        assert_eq!(h.state().selected, 2, "A is still selected");
        assert_eq!(
            h.state().tracks.armed,
            Some(1),
            "C, armed, moves up a place"
        );
        assert_eq!(h.state().history.undo_name(), Some("Move track"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(names(&h), ["A", "B", "C"]);
        assert_eq!(h.state().selected, 0, "the selection goes back with A");
        assert_eq!(h.state().tracks.armed, Some(2), "and the arm with C");
    }

    /// The window for `app` with a track for each list of notes, and no history yet.
    fn window_with_tracks(mut app: App, tracks: &[&[Note]]) -> Harness<'static, App> {
        for (i, &notes) in tracks.iter().enumerate() {
            if i > 0 {
                let instrument = synth_core::instrument::Instrument::init();
                let track = Track::new(format!("Track {}", i + 1), instrument);
                app.project.add_track(track).unwrap();
            }
            for &note in notes {
                app.project.track_mut(i).unwrap().add_note(note);
            }
        }
        app.history.clear(&app.project);
        window(app)
    }

    fn track_notes(h: &Harness<'_, App>, track: usize) -> Vec<Note> {
        h.state().project.tracks()[track].notes().to_vec()
    }

    /// Where `tick` falls in track `track`'s lane in Arrange, as a new app shows it: 0.02
    /// points per tick, the lanes and the Master row under them sharing their height up
    /// to 72 points each.
    fn in_lane(h: &Harness<'_, App>, track: usize, tick: u32) -> Pos2 {
        let lanes = h.get_by_role_and_label(Role::Canvas, "Arrange").rect();
        let count = h.state().project.tracks().len() as f32 + 1.0;
        let height = (lanes.height() / count).min(72.0).floor();
        let y = lanes.top() + (track as f32 + 0.5) * height;
        pos2(lanes.left() + tick as f32 * 0.02, y)
    }

    /// A press and release of the left button at `pos`, both in the next frame. (Queued
    /// events get a frame each, and the harness's frames are a quarter of a second apart.)
    fn press_and_release(h: &mut Harness<'_, App>, pos: Pos2) {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }

    /// Clicks the left button at `pos`.
    fn click_at(h: &mut Harness<'_, App>, pos: Pos2) {
        h.hover_at(pos);
        h.run();
        press_and_release(h, pos);
        h.run();
    }

    /// Double-clicks at `pos`: the second click comes a frame after the first.
    fn double_click_at(h: &mut Harness<'_, App>, pos: Pos2) {
        h.hover_at(pos);
        h.run();
        press_and_release(h, pos);
        h.step();
        press_and_release(h, pos);
        h.run();
    }

    /// Bars `bars` (counted from 0) on tracks `first..=last`.
    fn bar_range(first: usize, last: usize, bars: std::ops::Range<u32>) -> Option<BarRange> {
        Some(BarRange {
            first,
            last,
            start: bars.start * BAR,
            end: bars.end * BAR,
        })
    }

    #[test]
    fn arranges_range_is_copied_pasted_duplicated_emptied_and_cut_on_every_track_it_covers() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let (a, late, b) = (
            Note::new(0, PPQ, 60),
            Note::new(BAR, PPQ, 62),
            Note::new(PPQ, PPQ, 48),
        );
        let mut h = window_with_tracks(app, &[&[a, late], &[b]]);
        // Track 2 selected from its header: Paste goes by the range's tracks, not this one.
        let headers = h
            .get_by_role_and_label(Role::Canvas, "Track headers")
            .rect();
        let header = pos2(headers.center().x, in_lane(&h, 1, 0).y);
        click_at(&mut h, header);
        assert_eq!(h.state().selected, 1);
        // A drag from bar 1 of the first lane down into the second: bar 1 of both tracks.
        let (from, to) = (in_lane(&h, 0, PPQ / 2), in_lane(&h, 1, PPQ));
        drag(&mut h, from, to);
        assert_eq!(h.state().arrange.range, bar_range(0, 1, 0..1));
        h.get_by_label("on 2 tracks");
        // Copied, then pasted with the playhead a beat into bar 3 (from a click on Arrange's
        // ruler): at bar 3's start on both tracks, and the range moves onto the paste.
        h.key_press_modifiers(Modifiers::COMMAND, Key::C);
        h.run();
        let ruler = h
            .get_by_role_and_label(Role::Canvas, "Arrange ruler")
            .rect();
        let bar_3 = ruler.left() + (2 * BAR + PPQ + 100) as f32 * 0.02;
        click_at(&mut h, pos2(bar_3, ruler.center().y));
        render(&mut engine, 32);
        h.key_press_modifiers(Modifiers::COMMAND, Key::V);
        h.run();
        let (a3, b3) = (
            Note::new(2 * BAR, PPQ, 60),
            Note::new(2 * BAR + PPQ, PPQ, 48),
        );
        assert_eq!(track_notes(&h, 0), [a, late, a3]);
        assert_eq!(track_notes(&h, 1), [b, b3]);
        assert_eq!(h.state().arrange.range, bar_range(0, 1, 2..3));
        assert_eq!(h.state().history.undo_name(), Some("Paste bars"));
        // Duplicate: a copy right after the range, which moves onto it.
        h.key_press_modifiers(Modifiers::COMMAND, Key::D);
        h.run();
        let (a4, b4) = (
            Note::new(3 * BAR, PPQ, 60),
            Note::new(3 * BAR + PPQ, PPQ, 48),
        );
        assert_eq!(track_notes(&h, 0), [a, late, a3, a4]);
        assert_eq!(track_notes(&h, 1), [b, b3, b4]);
        assert_eq!(h.state().arrange.range, bar_range(0, 1, 3..4));
        assert_eq!(h.state().history.undo_name(), Some("Duplicate bars"));
        // Delete empties the range's bars; nothing moves.
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(track_notes(&h, 0), [a, late, a3]);
        assert_eq!(track_notes(&h, 1), [b, b3]);
        assert_eq!(h.state().history.undo_name(), Some("Clear bars"));
        // Cut with nothing in the range changes nothing, and its name doesn't stick.
        h.key_press_modifiers(Modifiers::COMMAND, Key::X);
        h.run();
        assert_eq!(h.state().history.undo_name(), Some("Clear bars"));
        h.state_mut().project.track_mut(0).unwrap().name += "!";
        h.run();
        assert_eq!(h.state().history.undo_name(), Some("Rename track"));
        // Cut bar 1 of both tracks.
        drag(&mut h, from, to);
        h.key_press_modifiers(Modifiers::COMMAND, Key::X);
        h.run();
        assert_eq!(track_notes(&h, 0), [late, a3]);
        assert_eq!(track_notes(&h, 1), [b3]);
        assert_eq!(h.state().history.undo_name(), Some("Cut bars"));
        // Each change was one step.
        for _ in 0..5 {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
        }
        assert_eq!(track_notes(&h, 0), [a, late]);
        assert_eq!(track_notes(&h, 1), [b]);
        assert_eq!(h.state().history.undo_name(), None);
    }

    #[test]
    fn tempo_changes_are_added_set_dragged_and_deleted_in_the_time_lane_one_step_each() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let lane = h.get_by_role_and_label(Role::Canvas, "Tempo lane").rect();
        let at = |tick: u32| pos2(lane.left() + tick as f32 * 0.02, lane.center().y);
        let tempo = |h: &Harness<'_, App>| -> Vec<(u32, f64)> {
            let changes = h.state().project.tempo().changes();
            changes.map(|c| (c.tick, c.bpm)).collect()
        };
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        // A double-click just past bar 2 adds a change on the snap, a 16th, at the tempo
        // in effect there.
        double_click_at(&mut h, at(BAR + 30));
        assert_eq!(tempo(&h), [(0, 120.0), (BAR, 120.0)]);
        assert_eq!(step(&h).as_deref(), Some("Add tempo change"));
        // A click on it opens its tempo's field.
        h.get_by_label("Tempo change at 2.1").click();
        h.run();
        h.get_by_label("Beats per minute").click();
        h.run();
        h.get_by_label("Beats per minute").type_text("90");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(tempo(&h), [(0, 120.0), (BAR, 90.0)]);
        assert_eq!(step(&h).as_deref(), Some("Change tempo"));
        // The transport shows the tempo at the playhead: past the change, 90.
        let ruler = h
            .get_by_role_and_label(Role::Canvas, "Arrange ruler")
            .rect();
        click_at(&mut h, pos2(at(BAR + PPQ).x, ruler.center().y));
        render(&mut engine, 32);
        h.run();
        assert_eq!(h.get_by_label("Tempo").value().as_deref(), Some("90.0 BPM"));
        // Dragged a bar and a little on, from just inside its marker (which starts at its
        // tick), it lands on the snap.
        let from = at(BAR) + vec2(4.0, 0.0);
        drag(&mut h, from, from + vec2((BAR + 250) as f32 * 0.02, 0.0));
        assert_eq!(tempo(&h), [(0, 120.0), (2 * BAR + PPQ / 4, 90.0)]);
        assert_eq!(step(&h).as_deref(), Some("Move tempo change"));
        h.get_by_label("Tempo change at 3.1.2").click();
        h.run();
        h.get_by_label("Delete tempo change").click();
        h.run();
        assert_eq!(tempo(&h), [(0, 120.0)]);
        assert_eq!(step(&h).as_deref(), Some("Delete tempo change"));
        // Each edit undoes on its own.
        for before in [
            vec![(0, 120.0), (2 * BAR + PPQ / 4, 90.0)],
            vec![(0, 120.0), (BAR, 90.0)],
            vec![(0, 120.0), (BAR, 120.0)],
            vec![(0, 120.0)],
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(tempo(&h), before);
        }
    }

    #[test]
    fn a_tempo_change_is_set_to_glide_to_the_next_in_its_popup_as_one_step() {
        let mut app = offline_app(None);
        assert!(app.project.set_tempo(BAR, 90.0));
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let glides = |h: &Harness<'_, App>| -> Vec<bool> {
            h.state()
                .project
                .tempo()
                .changes()
                .map(|c| c.ramp)
                .collect()
        };
        // The last change has nothing to glide to.
        h.get_by_label("Tempo change at 2.1").click();
        h.run();
        assert!(h.query_by_label("Glide to the next tempo").is_none());
        h.get_by_label("Tempo at the start").click();
        h.run();
        h.get_by_label("Glide to the next tempo").click();
        h.run();
        assert_eq!(glides(&h), [true, false]);
        let step = h.state().history.undo_name().map(str::to_owned);
        assert_eq!(step.as_deref(), Some("Glide to the next tempo"));
        h.get_by_label("Glide to the next tempo").click();
        h.run();
        assert_eq!(glides(&h), [false, false]);
        let step = h.state().history.undo_name().map(str::to_owned);
        assert_eq!(step.as_deref(), Some("Step to the next tempo"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(glides(&h), [true, false]);
    }

    /// The time signatures as (bar, signature) pairs, the start's first.
    fn signatures(h: &Harness<'_, App>) -> Vec<(u32, String)> {
        let changes = h.state().project.meter().changes();
        changes.map(|c| (c.bar, c.signature.to_string())).collect()
    }

    #[test]
    fn signature_changes_are_added_set_dragged_and_deleted_in_the_time_lane_one_step_each() {
        let mut app = offline_app(None);
        // 8 bars, so a drag isn't stopped at the song's end.
        assert!(app.project.set_length(8 * BAR));
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let lane = h.get_by_role_and_label(Role::Canvas, "Time signature lane");
        let lane = lane.rect();
        let at = |tick: u32| pos2(lane.left() + tick as f32 * 0.02, lane.center().y);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let sig = |bar: u32, sig: &str| (bar, sig.to_owned());
        // A double-click a little before bar 3 adds a change there, in 4/4 until set.
        double_click_at(&mut h, at(2 * BAR - 300));
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(2, "4/4")]);
        assert_eq!(step(&h).as_deref(), Some("Add time signature change"));
        h.get_by_label("Time signature change at bar 3").click();
        h.run();
        h.get_by_label("3/4").click();
        h.run();
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(2, "3/4")]);
        assert_eq!(step(&h).as_deref(), Some("Change the time signature"));
        // The bars after it are 3/4: the song keeps its 8 bars. A click off the popup
        // closes it.
        click_at(&mut h, at(7 * BAR));
        assert_eq!(h.state().project.length(), 2 * BAR + 18 * PPQ);
        // Dragged most of a 4/4 bar on, it lands on bar 4, where bar 3 would end in 4/4.
        let from = at(2 * BAR) + vec2(4.0, 0.0);
        drag(&mut h, from, from + vec2((BAR - 600) as f32 * 0.02, 0.0));
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(3, "3/4")]);
        assert_eq!(h.state().project.meter().at_bar(3).tick, 3 * BAR);
        assert_eq!(step(&h).as_deref(), Some("Move time signature change"));
        h.get_by_label("Time signature change at bar 4").click();
        h.run();
        h.get_by_label("Delete time signature change").click();
        h.run();
        assert_eq!(signatures(&h), [sig(0, "4/4")]);
        assert_eq!(step(&h).as_deref(), Some("Delete time signature change"));
        // Each edit undoes on its own.
        for before in [
            vec![sig(0, "4/4"), sig(3, "3/4")],
            vec![sig(0, "4/4"), sig(2, "3/4")],
            vec![sig(0, "4/4"), sig(2, "4/4")],
            vec![sig(0, "4/4")],
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(signatures(&h), before);
        }
    }

    /// The scales as (bar, scale) pairs, the start's first.
    fn scales(h: &Harness<'_, App>) -> Vec<(u32, String)> {
        let changes = h.state().project.scales().changes();
        let name = |s: Option<Scale>| s.map_or("None".to_owned(), |s| s.to_string());
        changes.map(|c| (c.bar, name(c.scale))).collect()
    }

    #[test]
    fn scale_changes_are_added_set_dragged_and_deleted_in_the_time_lane_one_step_each() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_length(8 * BAR));
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let lane = h.get_by_role_and_label(Role::Canvas, "Scale lane").rect();
        let at = |tick: u32| pos2(lane.left() + tick as f32 * 0.02, lane.center().y);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let scale = |bar: u32, scale: &str| (bar, scale.to_owned());
        // A double-click a little before bar 3 adds a change there, with no scale until set.
        double_click_at(&mut h, at(2 * BAR - 300));
        assert_eq!(scales(&h), [scale(0, "None"), scale(2, "None")]);
        assert_eq!(step(&h).as_deref(), Some("Add scale change"));
        h.get_by_label("Scale change at bar 3").click();
        h.run();
        h.get_by_label("Eb").click();
        h.run();
        assert_eq!(scales(&h), [scale(0, "None"), scale(2, "Eb major")]);
        assert_eq!(step(&h).as_deref(), Some("Change the scale"));
        click_at(&mut h, at(7 * BAR));
        // Dragged most of a bar on, it lands on bar 4.
        let from = at(2 * BAR) + vec2(4.0, 0.0);
        drag(&mut h, from, from + vec2((BAR - 600) as f32 * 0.02, 0.0));
        assert_eq!(scales(&h), [scale(0, "None"), scale(3, "Eb major")]);
        assert_eq!(step(&h).as_deref(), Some("Move scale change"));
        h.get_by_label("Scale change at bar 4").click();
        h.run();
        h.get_by_label("Delete scale change").click();
        h.run();
        assert_eq!(scales(&h), [scale(0, "None")]);
        assert_eq!(step(&h).as_deref(), Some("Delete scale change"));
        for before in [
            vec![scale(0, "None"), scale(3, "Eb major")],
            vec![scale(0, "None"), scale(2, "Eb major")],
            vec![scale(0, "None"), scale(2, "None")],
            vec![scale(0, "None")],
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(scales(&h), before);
        }
        // Ctrl+Shift+K adds one at the bar line nearest the playhead, a beat before bar 6.
        let sample = Tempo::new(120.0).map(48_000.0).sample(5 * BAR - PPQ);
        seek_to(&mut h, &mut engine, sample);
        h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::K);
        h.run();
        assert_eq!(scales(&h), [scale(0, "None"), scale(5, "None")]);
        assert_eq!(step(&h).as_deref(), Some("Add scale change"));
    }

    #[test]
    fn the_chord_helper_and_the_scale_menu_follow_the_scale_at_the_playheads_bar() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let d_major = Scale { root: 2, ..C_MAJOR };
        assert!(app.project.set_scale(0, Some(C_MAJOR)));
        assert!(app.project.set_scale(2, Some(d_major)));
        app.roll.chord_helper = true;
        // D F# A in bar 3, selected: named in D major, its bar's key, with the playhead in
        // bar 1.
        let d = [62, 66, 69].map(|key| Note::new(2 * BAR, PPQ, key));
        let mut h = window_with_notes(app, &d);
        h.get_by_label("Chords of C major");
        h.state_mut().roll.selected = vec![0, 1, 2];
        h.run();
        h.get_by_label("D · I");
        // In bar 3, the strip has D major's chords, and the Scale menu sets its change.
        let sample = Tempo::new(120.0).map(48_000.0).sample(2 * BAR + PPQ);
        seek_to(&mut h, &mut engine, sample);
        h.get_by_label("Chords of D major");
        h.get_by_role_and_label(Role::ComboBox, "Scale").click();
        h.run();
        h.get_by_label("D minor").click();
        h.run();
        let d_minor = Scale {
            kind: ScaleKind::Minor,
            ..d_major
        };
        assert_eq!(h.state().project.scale_at(2 * BAR), Some(d_minor));
        assert_eq!(h.state().project.scale_at(0), Some(C_MAJOR));
    }

    #[test]
    fn signature_changes_are_added_set_moved_and_deleted_from_the_keyboard_one_step_each() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let sig = |bar: u32, sig: &str| (bar, sig.to_owned());
        // A beat before bar 3: the change goes on the nearest bar line, bar 3's.
        let sample = Tempo::new(120.0).map(48_000.0).sample(2 * BAR - PPQ);
        seek_to(&mut h, &mut engine, sample);
        h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::T);
        h.run();
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(2, "4/4")]);
        assert_eq!(step(&h).as_deref(), Some("Add time signature change"));
        // Tab to its marker and Enter opens its popup, whose controls take the keys.
        let enter = |h: &mut Harness<'_, App>, label: &str| {
            h.get_by_label(label).focus();
            h.run();
            h.key_press(Key::Enter);
            h.run();
        };
        enter(&mut h, "Time signature change at bar 3");
        enter(&mut h, "6/8");
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(2, "6/8")]);
        assert_eq!(step(&h).as_deref(), Some("Change the time signature"));
        h.get_by_label("Bar").focus();
        h.run();
        h.get_by_label("Bar").type_text("2");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(1, "6/8")]);
        assert_eq!(step(&h).as_deref(), Some("Move time signature change"));
        enter(&mut h, "Delete time signature change");
        assert_eq!(signatures(&h), [sig(0, "4/4")]);
        assert_eq!(step(&h).as_deref(), Some("Delete time signature change"));
        for before in [
            vec![sig(0, "4/4"), sig(1, "6/8")],
            vec![sig(0, "4/4"), sig(2, "6/8")],
            vec![sig(0, "4/4"), sig(2, "4/4")],
            vec![sig(0, "4/4")],
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(signatures(&h), before);
        }
        // Arrange's toolbar has it as a button too.
        h.get_by_role_and_label(Role::Button, "Add time signature change")
            .click();
        h.run();
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(2, "4/4")]);
    }

    #[test]
    fn the_transport_sets_the_time_signature_at_the_playhead_by_its_sample() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(
            app.project
                .set_time_signature(BAR, TimeSignature { beats: 3, unit: 4 })
        );
        let mut h = window(app);
        let shown = |h: &Harness<'_, App>| h.get_by_label("Time signature").value();
        // Bar 2 starts on sample 96 000; 10 samples before it the playhead's tick rounds
        // to bar 2, but bar 1 still plays there.
        seek_to(&mut h, &mut engine, 95_990);
        assert_eq!(shown(&h).as_deref(), Some("4/4"));
        seek_to(&mut h, &mut engine, 96_000);
        assert_eq!(shown(&h).as_deref(), Some("3/4"));
        h.get_by_label("Time signature").click();
        h.run();
        h.get_by_label("6/8").click();
        h.run();
        let sig = |bar: u32, sig: &str| (bar, sig.to_owned());
        assert_eq!(signatures(&h), [sig(0, "4/4"), sig(1, "6/8")]);
        assert_eq!(
            h.state().history.undo_name(),
            Some("Change the time signature")
        );
    }

    #[test]
    fn the_swing_menu_switches_swing_on_at_60_percent_and_takes_a_typed_amount() {
        let mut h = window(offline_app(None));
        assert!(h.query_by_label("Swing amount").is_none(), "off");
        h.get_by_label("Swing").click();
        h.run();
        h.get_by_label("8ths").click();
        h.run();
        let eighths = Swing {
            unit: SwingUnit::Eighths,
            amount: 0.6,
        };
        assert_eq!(h.state().project.swing(), Some(eighths));
        assert_eq!(
            h.get_by_label("Swing amount").value().as_deref(),
            Some("60 %")
        );
        assert_eq!(h.state().history.undo_name(), Some("Change the swing"));
        h.get_by_label("Swing amount").click();
        h.run();
        h.get_by_label("Swing amount").type_text("66 %");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        let swing = h.state().project.swing().unwrap();
        assert_eq!((swing.unit, swing.amount), (SwingUnit::Eighths, 0.66));
    }

    #[test]
    fn the_swing_button_opens_a_menu_the_arrow_keys_move_through() {
        use egui_kittest::kittest::NodeT;
        let mut h = window(offline_app(None));
        h.get_by_label("Swing").focus();
        h.run();
        h.key_press(Key::Enter);
        h.run();
        let mut menu = h.get_by_label("Off");
        while menu.accesskit_node().role() != Role::Menu {
            menu = menu.parent().expect("the choices are in a menu");
        }
        for choice in ["Off", "8ths"] {
            h.key_press(Key::ArrowDown);
            h.run();
            assert!(h.get_by_label(choice).is_focused(), "{choice}");
        }
        h.key_press(Key::Enter);
        h.run();
        let swing = h.state().project.swing().map(|s| s.unit);
        assert_eq!(swing, Some(SwingUnit::Eighths));
    }

    #[test]
    fn the_time_signature_menu_keeps_to_the_change_it_opened_on_as_the_playhead_moves() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(
            app.project
                .set_time_signature(BAR, TimeSignature { beats: 3, unit: 4 })
        );
        let mut h = window(app);
        // Opened in bar 1, then the playhead crosses into bar 2's 3/4 before a choice.
        seek_to(&mut h, &mut engine, 1_000);
        h.get_by_label("Time signature").click();
        h.run();
        seek_to(&mut h, &mut engine, 96_000 + 1_000);
        h.get_by_label("6/8").click();
        h.run();
        let sig = |bar: u32, sig: &str| (bar, sig.to_owned());
        assert_eq!(signatures(&h), [sig(0, "6/8"), sig(1, "3/4")]);
    }

    /// The tempo as (tick, BPM) pairs, the start's first.
    fn tempo_list(h: &Harness<'_, App>) -> Vec<(u32, f64)> {
        let changes = h.state().project.tempo().changes();
        changes.map(|c| (c.tick, c.bpm)).collect()
    }

    /// Moves the engine's playhead to `sample`, as a seek from the ruler would.
    fn seek_to(h: &mut Harness<'_, App>, engine: &mut Engine, sample: u64) {
        let audio = h.state_mut().audio.as_mut().expect("an offline output");
        audio.seek(sample);
        render(engine, 32);
        h.run();
    }

    #[test]
    fn a_tempo_change_is_added_at_the_playhead_from_the_keyboard_and_undone() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        // Just past bar 2's second beat: the change goes on the snap step, a 16th, there.
        let sample = Tempo::new(120.0).map(48_000.0).sample(BAR + PPQ + 50);
        seek_to(&mut h, &mut engine, sample);
        h.key_press_modifiers(Modifiers::COMMAND, Key::T);
        h.run();
        assert_eq!(tempo_list(&h), [(0, 120.0), (BAR + PPQ, 120.0)]);
        assert_eq!(h.state().history.undo_name(), Some("Add tempo change"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(tempo_list(&h), [(0, 120.0)]);
        // Arrange's toolbar has it as a button too.
        h.get_by_role_and_label(Role::Button, "Add tempo change")
            .click();
        h.run();
        assert_eq!(tempo_list(&h), [(0, 120.0), (BAR + PPQ, 120.0)]);
    }

    /// Track 1's `param` points as (tick, value) pairs, each value to the nearest whole.
    fn automation_points(h: &Harness<'_, App>, param: Param) -> Vec<(u32, f32)> {
        let line = h.state().project.tracks()[0].automation().line(param);
        line.points()
            .iter()
            .map(|p| (p.tick, p.value.round()))
            .collect()
    }

    /// Opens Track 1's `lane` ("Volume lane" or "Pan lane") from its header's menu.
    fn open_lane(h: &mut Harness<'_, App>, lane: &str) {
        h.get_by_label("Track 1 automation").click();
        h.run();
        h.get_by_label(lane).click();
        h.run();
    }

    /// Where `tick` and `db` fall in Track 1's volume lane, Arrange at 0.02 points a tick:
    /// −60 dB at the bottom of the room the points have, +12 at its top.
    fn in_volume_lane(h: &Harness<'_, App>, tick: u32, db: f32) -> Pos2 {
        let lane = h.get_by_role_and_label(Role::Canvas, "Track 1 volume lane");
        let rect = lane.rect();
        let inner = rect.shrink2(vec2(0.0, 6.0_f32.min(rect.height() / 4.0)));
        let y = inner.bottom() - (db + 60.0) / 72.0 * inner.height();
        pos2(inner.left() + tick as f32 * 0.02, y)
    }

    #[test]
    fn automation_points_are_added_dragged_on_the_snap_and_deleted_by_pointer_one_step_each() {
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        open_lane(&mut h, "Volume lane");
        // A click just past bar 2: a point on the snap, a 16th, at the height's −24 dB.
        let at = in_volume_lane(&h, BAR + 30, -24.0);
        click_at(&mut h, at);
        assert_eq!(automation_points(&h, Param::Gain), [(BAR, -24.0)]);
        assert_eq!(step(&h).as_deref(), Some("Add volume point"));
        // Dragged a bar and a little on and 12 dB up, it lands on the snap.
        let (from, to) = (
            in_volume_lane(&h, BAR, -24.0),
            in_volume_lane(&h, 2 * BAR + 250, -12.0),
        );
        drag(&mut h, from, to);
        let moved = [(2 * BAR + PPQ / 4, -12.0)];
        assert_eq!(automation_points(&h, Param::Gain), moved);
        assert_eq!(step(&h).as_deref(), Some("Move volume point"));
        // Its menu deletes it.
        h.get_by_label("Track 1 volume point at 3.1.2").click();
        h.run();
        h.get_by_label("Delete point").click();
        h.run();
        assert_eq!(automation_points(&h, Param::Gain), []);
        assert_eq!(step(&h).as_deref(), Some("Delete volume point"));
        for before in [moved.to_vec(), vec![(BAR, -24.0)], vec![]] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(automation_points(&h, Param::Gain), before);
        }
    }

    #[test]
    fn automation_points_are_added_moved_and_deleted_from_the_keyboard_one_step_each() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let enter = |h: &mut Harness<'_, App>, label: &str| {
            h.get_by_label(label).focus();
            h.run();
            h.key_press(Key::Enter);
            h.run();
        };
        let add = |h: &mut Harness<'_, App>| {
            h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::A);
            h.run();
        };
        // Just past bar 2's second beat. Until a lane is open there is nowhere to add.
        let sample = Tempo::new(120.0).map(48_000.0).sample(BAR + PPQ + 50);
        seek_to(&mut h, &mut engine, sample);
        add(&mut h);
        assert_eq!(automation_points(&h, Param::Pan), []);
        enter(&mut h, "Track 1 automation");
        enter(&mut h, "Pan lane");
        // On the snap at the playhead, at the pan already playing: the knob's centre.
        add(&mut h);
        assert_eq!(automation_points(&h, Param::Pan), [(BAR + PPQ, 0.0)]);
        assert_eq!(step(&h).as_deref(), Some("Add pan point"));
        // With the focus, → moves it a 16th on and ↓ ↓ ten points left, as one step.
        h.get_by_label("Track 1 pan point at 2.2").focus();
        h.run();
        for key in [Key::ArrowRight, Key::ArrowDown, Key::ArrowDown] {
            h.key_press(key);
            h.run();
        }
        let line = h.state().project.tracks()[0].automation().line(Param::Pan);
        let point = line.points()[0];
        assert_eq!(point.tick, BAR + PPQ + PPQ / 4);
        assert!((point.value + 0.1).abs() < 1e-6, "{}", point.value);
        assert_eq!(step(&h).as_deref(), Some("Move pan point"));
        // Delete deletes it, in a step of its own.
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(automation_points(&h, Param::Pan), []);
        assert_eq!(step(&h).as_deref(), Some("Delete pan point"));
        for before in [
            vec![(BAR + PPQ + PPQ / 4, 0.0)],
            vec![(BAR + PPQ, 0.0)],
            vec![],
        ] {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(automation_points(&h, Param::Pan), before);
        }
    }

    #[test]
    fn the_automation_menu_clears_only_lines_with_points_and_greys_brightness_without_a_filter() {
        use egui_kittest::kittest::NodeT;
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let menu = |h: &mut Harness<'_, App>| {
            h.get_by_label("Track 1 automation").click();
            h.run();
        };
        let close = |h: &mut Harness<'_, App>| {
            h.key_press(Key::Escape);
            h.run();
        };
        // No points: no Clear items. Init has no tone filter, so Brightness is greyed,
        // saying why.
        menu(&mut h);
        h.get_by_label("No automation lane");
        for clear in ["Clear volume automation", "Clear brightness automation"] {
            assert!(h.query_by_label(clear).is_none(), "{clear}");
        }
        let brightness = |h: &Harness<'_, App>| {
            h.get_by_label("Brightness lane")
                .accesskit_node()
                .is_disabled()
        };
        assert!(brightness(&h), "greyed without a filter");
        actions::rest_on(&mut h, "Brightness lane");
        h.get_by_label(crate::widgets::arrange::NO_TONE_FILTER);
        close(&mut h);
        // A volume point brings its Clear, after the lanes it scrolls with, which takes it
        // away again.
        assert!(h.state_mut().project.set_point(0, Param::Gain, BAR, -6.0));
        menu(&mut h);
        h.get_by_label("Clear volume automation").scroll_to_me();
        h.run();
        h.get_by_label("Clear volume automation").click();
        h.run();
        assert_eq!(automation_points(&h, Param::Gain), []);
        menu(&mut h);
        assert!(h.query_by_label("Clear volume automation").is_none());
        close(&mut h);
        // With a tone filter, Brightness opens.
        let mut inst = (*h.state().project.tracks()[0].instrument).clone();
        inst.filter = Some(synth_core::instrument::ToneFilter {
            mode: synth_core::instrument::FilterMode::LowPass,
            cutoff_hz: 2_000.0,
            resonance: 0.0,
            key_track: 0.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        h.state_mut().project.track_mut(0).unwrap().instrument = Arc::new(inst);
        menu(&mut h);
        assert!(!brightness(&h), "enabled with a filter");
        // The menu keeps where it was scrolled to, at the Clears.
        h.get_by_label("Brightness lane").scroll_to_me();
        h.run();
        h.get_by_label("Brightness lane").click();
        h.run();
        assert_eq!(h.state().arrange.automation[0], Some(Param::Brightness));
    }

    #[test]
    fn lfo_lanes_are_greyed_while_the_lfo_is_off_and_read_in_its_unit_once_on() {
        use egui_kittest::kittest::NodeT;
        use synth_core::lfo::{Lfo, LfoRate, LfoTarget};
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let disabled = |h: &Harness<'_, App>, label: &str| {
            h.get_by_label(label).accesskit_node().is_disabled()
        };
        // Init has no LFOs: each lane is greyed, saying why.
        h.get_by_label("Track 1 automation").click();
        h.run();
        for lane in ["LFO 1 rate lane", "LFO 1 depth lane", "LFO 2 rate lane"] {
            assert!(disabled(&h, lane), "{lane}");
        }
        actions::rest_on(&mut h, "LFO 2 depth lane");
        h.get_by_label(crate::widgets::arrange::LFO_OFF[1]);
        h.key_press(Key::Escape);
        h.run();
        // LFO 1 on, in Hz on the volume, 6 dB deep; LFO 2 still off.
        let mut inst = (*h.state().project.tracks()[0].instrument).clone();
        inst.voice.lfos[0] = Some(Lfo {
            rate: LfoRate::Hz(5.0),
            depth: 6.0,
            target: LfoTarget::Volume,
            ..Lfo::default()
        });
        h.state_mut().project.track_mut(0).unwrap().instrument = Arc::new(inst);
        h.get_by_label("Track 1 automation").click();
        h.run();
        assert!(!disabled(&h, "LFO 1 rate lane") && disabled(&h, "LFO 2 rate lane"));
        h.key_press(Key::Escape);
        h.run();
        // A point at the top of each lane: 30 Hz, and 24 dB, as its tooltip reads them.
        for (lane, param, added, text) in [
            (
                "LFO 1 rate",
                Param::LfoRate(0),
                "Add LFO 1 rate point",
                "30.0 Hz",
            ),
            (
                "LFO 1 depth",
                Param::LfoDepth(0),
                "Add LFO 1 depth point",
                "24.0 dB",
            ),
        ] {
            open_lane(&mut h, &format!("{lane} lane"));
            let canvas = format!("Track 1 {lane} lane");
            let rect = h.get_by_role_and_label(Role::Canvas, &canvas).rect();
            let inset = 6.0_f32.min(rect.height() / 4.0);
            click_at(
                &mut h,
                pos2(rect.left() + (BAR + 30) as f32 * 0.02, rect.top() + inset),
            );
            assert_eq!(automation_points(&h, param), [(BAR, 1.0)], "{lane}");
            assert_eq!(step(&h).as_deref(), Some(added));
            let point = format!("Track 1 {lane} point at 2.1");
            actions::rest_on(&mut h, &point);
            h.get_by_label_contains(text);
        }
    }

    #[test]
    fn a_master_clear_hands_the_shortcut_to_the_master_row_only_for_its_open_lane() {
        use synth_core::automation::BusParam;
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let master = BusParam::MasterGain;
        let points = |h: &Harness<'_, App>| {
            let line = h.state().project.bus_automation().line(master);
            line.points().iter().map(|p| p.tick).collect::<Vec<u32>>()
        };
        let add = |h: &mut Harness<'_, App>| {
            h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::A);
            h.run();
        };
        let clear = |h: &mut Harness<'_, App>| {
            for label in ["Master automation", "Clear volume automation"] {
                h.get_by_label(label).focus();
                h.run();
                h.key_press(Key::Enter);
                h.run();
            }
        };
        open_lane(&mut h, "Volume lane");
        let sample = Tempo::new(120.0).map(48_000.0).sample(BAR + PPQ + 50);
        seek_to(&mut h, &mut engine, sample);
        // A hidden Master line cleared: Add automation point stays with the track.
        assert!(h.state_mut().project.set_bus_point(master, 0, -6.0));
        clear(&mut h);
        assert!(points(&h).is_empty());
        add(&mut h);
        assert_eq!(automation_points(&h, Param::Gain), [(BAR + PPQ, 0.0)]);
        assert!(points(&h).is_empty());
        assert!(
            !h.state().arrange.master_active,
            "the target is still the track's"
        );
        // The open Master lane's line cleared, after the track was selected: the Master
        // row takes it.
        assert!(h.state_mut().project.set_bus_point(master, 0, -6.0));
        h.state_mut().arrange.master_automation = Some(master);
        h.run();
        clear(&mut h);
        assert!(points(&h).is_empty());
        add(&mut h);
        assert_eq!(points(&h), [BAR + PPQ]);
    }

    #[test]
    fn a_master_point_is_added_from_the_keyboard_and_new_closes_the_master_lane() {
        use synth_core::automation::BusParam;
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let enter = |h: &mut Harness<'_, App>, label: &str| {
            h.get_by_label(label).focus();
            h.run();
            h.key_press(Key::Enter);
            h.run();
        };
        let add = |h: &mut Harness<'_, App>| {
            h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::A);
            h.run();
        };
        let points = |h: &Harness<'_, App>| {
            let line = h
                .state()
                .project
                .bus_automation()
                .line(BusParam::MasterGain);
            line.points()
                .iter()
                .map(|p| (p.tick, p.value))
                .collect::<Vec<_>>()
        };
        // Track 1's volume lane is open too; the Master row's, opened after it, takes the
        // point, on the snap at the playhead, at the master fader's −6 dB.
        h.state_mut().project.set_master_gain_db(-6.0);
        open_lane(&mut h, "Volume lane");
        let sample = Tempo::new(120.0).map(48_000.0).sample(BAR + PPQ + 50);
        seek_to(&mut h, &mut engine, sample);
        enter(&mut h, "Master automation");
        enter(&mut h, "Volume lane");
        add(&mut h);
        assert_eq!(points(&h), [(BAR + PPQ, -6.0)]);
        assert_eq!(step(&h).as_deref(), Some("Add master volume point"));
        assert_eq!(
            automation_points(&h, Param::Gain),
            [],
            "not the track's lane"
        );
        // Selecting the track gives Add automation point back to its lane.
        let headers = h
            .get_by_role_and_label(Role::Canvas, "Track headers")
            .rect();
        let header = pos2(headers.center().x, in_lane(&h, 0, 0).y);
        click_at(&mut h, header);
        add(&mut h);
        assert_eq!(automation_points(&h, Param::Gain), [(BAR + PPQ, 0.0)]);
        // Choosing the Master's open lane again gives it back to the Master row, though it
        // was open already; a click in the selected track's lane gives it to the track.
        let later = Tempo::new(120.0).map(48_000.0).sample(BAR + 2 * PPQ + 50);
        seek_to(&mut h, &mut engine, later);
        enter(&mut h, "Master automation");
        enter(&mut h, "Volume lane");
        add(&mut h);
        assert_eq!(points(&h), [(BAR + PPQ, -6.0), (BAR + 2 * PPQ, -6.0)]);
        // Near the top of the first row: Track 1's notes, above its open lane.
        let arrange = h.get_by_role_and_label(Role::Canvas, "Arrange").rect();
        let lane = pos2(in_lane(&h, 0, 3 * BAR).x, arrange.top() + 3.0);
        click_at(&mut h, lane);
        assert_eq!(h.state().selected, 0);
        add(&mut h);
        let track = [(BAR + PPQ, 0.0), (BAR + 2 * PPQ, 0.0)];
        assert_eq!(automation_points(&h, Param::Gain), track);
        // A new song closes the Master lane, as it closes the tracks'.
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New").click();
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert_eq!(h.state().arrange.master_automation, None);
        assert_eq!(h.state().arrange.automation[0], None);
    }

    #[test]
    fn every_master_and_return_effect_lane_takes_a_point_from_the_keyboard_and_new_closes_it() {
        use synth_core::automation::BusParam;
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let sample = Tempo::new(120.0).map(48_000.0).sample(BAR + PPQ + 50);
        let params: Vec<_> = (BusParam::ALL.into_iter())
            .filter(|&p| p != BusParam::MasterGain && h.state().project.has_bus_param(p))
            .collect();
        assert_eq!(
            params.len(),
            13 + 3 + 2,
            "the master's, a reverb's and a delay's"
        );
        for param in params {
            // Opened from the Master row's menu, a lane takes Add automation point's point,
            // on the snap at the playhead, at its setting.
            let returns = *h.state().project.returns();
            let name = widgets::automation::bus_param_name(param, &returns);
            h.get_by_label("Master automation").click();
            h.run();
            let item = format!("{name} lane");
            h.get_by_label(&item).scroll_to_me();
            h.run();
            h.get_by_label(&item).click();
            h.run();
            seek_to(&mut h, &mut engine, sample);
            h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::A);
            h.run();
            let project = &h.state().project;
            let line = project.bus_automation().line(param);
            let held = project.bus_setting(param);
            let at: Vec<_> = line.points().iter().map(|p| (p.tick, p.value)).collect();
            assert_eq!(at, [(BAR + PPQ, held)], "{name}");
            let step = h.state().history.undo_name().unwrap_or_default().to_owned();
            let what = widgets::automation::in_sentence(&name);
            assert!(step.starts_with("Add") && step.contains(&what), "{step}");
        }
        // A new song closes the last of them.
        assert!(h.state().arrange.master_automation.is_some());
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New").click();
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert_eq!(h.state().arrange.master_automation, None);
    }

    #[test]
    fn sounds_lfo_knobs_follow_their_lanes_locked_saying_why() {
        use egui_kittest::kittest::NodeT;
        use synth_core::lfo::{self, Lfo, LfoRate, LfoTarget};
        let mut app = offline_app(None);
        let mut inst = (*app.project.tracks()[0].instrument).clone();
        inst.voice.lfos[0] = Some(Lfo {
            rate: LfoRate::Hz(5.0),
            depth: 6.0,
            target: LfoTarget::Volume,
            ..Lfo::default()
        });
        app.project.track_mut(0).unwrap().instrument = Arc::new(inst);
        assert!(
            app.project
                .set_point(0, Param::LfoRate(0), 0, lfo::rate_place(LfoRate::Hz(2.0)))
        );
        let mut h = sound_window_of(app);
        let value = |h: &Harness<'_, App>, name: &str| {
            h.get_by_label(name).accesskit_node().numeric_value()
        };
        // The rate follows its lane, locked; the depth, without one, is the knob's.
        let rate = value(&h, "LFO rate").unwrap();
        assert!((rate - 2.0).abs() < 1e-3, "{rate}");
        assert!(h.get_by_label("LFO rate").accesskit_node().is_disabled());
        assert!(!h.get_by_label("LFO depth").accesskit_node().is_disabled());
        assert_eq!(value(&h, "LFO depth"), Some(6.0));
        let song = h.state().project.clone();
        let centre = h.get_by_label("LFO rate").rect().center();
        drag(&mut h, centre, centre + vec2(0.0, -60.0));
        assert_eq!(h.state().project, song, "a drag moves nothing");
        actions::rest_on(&mut h, "LFO rate");
        h.get_by_label(crate::sound::LFO_RATE_AUTOMATED);
        // A depth lane locks the depth too, at its value: half of the volume's 24 dB.
        assert!(
            h.state_mut()
                .project
                .set_point(0, Param::LfoDepth(0), 0, 0.5)
        );
        h.run();
        assert_eq!(value(&h, "LFO depth"), Some(12.0));
        assert!(h.get_by_label("LFO depth").accesskit_node().is_disabled());
        actions::rest_on(&mut h, "LFO depth");
        h.get_by_label(crate::sound::LFO_DEPTH_AUTOMATED);
    }

    #[test]
    fn a_master_lane_for_a_removed_return_closes() {
        use synth_core::automation::{BusParam, EffectParam};
        use synth_core::mix::ExtraReturn;
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let mut returns = *h.state().project.returns();
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(h.state_mut().project.set_returns(returns));
        let lane = BusParam::Return(2, EffectParam::DecayS);
        h.state_mut().arrange.master_automation = Some(lane);
        h.state_mut().arrange.master_active = true;
        h.run();
        h.get_by_role_and_label(Role::Canvas, "Reverb 2 decay lane");
        // Reverb 2 goes: its lane closes, and Add automation point goes back to the track.
        assert!(h.state_mut().project.remove_return(2));
        h.run();
        assert_eq!(h.state().arrange.master_automation, None);
        assert!(!h.state().arrange.master_active);
    }

    #[test]
    fn the_master_row_opens_its_volume_lane_whose_points_are_named_and_undone() {
        use synth_core::automation::BusParam;
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window_with_tracks(app, &[&[Note::new(0, 4 * BAR, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        let points = |h: &Harness<'_, App>| {
            let line = h
                .state()
                .project
                .bus_automation()
                .line(BusParam::MasterGain);
            line.points()
                .iter()
                .map(|p| (p.tick, p.value.round()))
                .collect::<Vec<_>>()
        };
        h.state_mut().send_song();
        h.state_mut().audio.as_mut().unwrap().play();
        h.get_by_label("Master automation").click();
        h.run();
        assert!(h.query_by_label("Clear volume automation").is_none());
        h.get_by_label("Volume lane").click();
        h.run();
        assert_eq!(
            h.state().arrange.master_automation,
            Some(BusParam::MasterGain)
        );
        let rect = h
            .get_by_role_and_label(Role::Canvas, "Master volume lane")
            .rect();
        let inner = rect.shrink2(vec2(0.0, 6.0_f32.min(rect.height() / 4.0)));
        let y = inner.bottom() - (-24.0 + 60.0) / 72.0 * inner.height();
        click_at(&mut h, pos2(inner.left() + (BAR + 30) as f32 * 0.02, y));
        assert_eq!(points(&h), [(BAR, -24.0)]);
        assert_eq!(step(&h).as_deref(), Some("Add master volume point"));
        // The engine plays it: at −24 dB the master is far quieter than at its 0 dB.
        let quiet = settled_peak(&mut engine);
        assert!(quiet > 1e-4, "{quiet}");
        h.get_by_label("Master volume point at 2.1").click();
        h.run();
        h.get_by_label("Delete point").click();
        h.run();
        assert_eq!(points(&h), []);
        assert_eq!(step(&h).as_deref(), Some("Delete master volume point"));
        assert!(
            settled_peak(&mut engine) > 10.0 * quiet,
            "back at the fader's 0 dB"
        );
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(points(&h), [(BAR, -24.0)]);
        assert!(settled_peak(&mut engine) < 2.0 * quiet, "the line again");
    }

    #[test]
    fn send_and_brightness_lanes_open_from_the_menu_and_name_their_points() {
        use synth_core::mix::ExtraReturn;
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        h.get_by_label("Track 1 automation").click();
        h.run();
        assert!(
            h.query_by_label("Reverb 2 send lane").is_none(),
            "no third return"
        );
        h.key_press(Key::Escape);
        h.run();
        let mut returns = *h.state().project.returns();
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(h.state_mut().project.set_returns(returns));
        // Brightness needs a tone filter.
        let mut inst = (*h.state().project.tracks()[0].instrument).clone();
        inst.filter = Some(synth_core::instrument::ToneFilter {
            mode: synth_core::instrument::FilterMode::LowPass,
            cutoff_hz: 2_000.0,
            resonance: 0.0,
            key_track: 0.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        h.state_mut().project.track_mut(0).unwrap().instrument = Arc::new(inst);
        for (lane, param, value, added) in [
            (
                "Reverb send",
                Param::Send(0),
                -24.0,
                "Add reverb send point",
            ),
            (
                "Reverb 2 send",
                Param::Send(2),
                6.0,
                "Add reverb 2 send point",
            ),
            ("Brightness", Param::Brightness, 2.0, "Add brightness point"),
        ] {
            open_lane(&mut h, &format!("{lane} lane"));
            let canvas = format!("Track 1 {} lane", lane.to_lowercase());
            let rect = h.get_by_role_and_label(Role::Canvas, &canvas).rect();
            let inner = rect.shrink2(vec2(0.0, 6.0_f32.min(rect.height() / 4.0)));
            let range = param.range();
            let share = (value - range.start()) / (range.end() - range.start());
            let y = inner.bottom() - share * inner.height();
            click_at(&mut h, pos2(inner.left() + (BAR + 30) as f32 * 0.02, y));
            assert_eq!(automation_points(&h, param), [(BAR, value)], "{lane}");
            assert_eq!(step(&h).as_deref(), Some(added));
        }
        // Removing the return takes its line, and its open lane closes.
        assert!(
            h.state_mut()
                .project
                .remove_point(0, Param::Brightness, BAR)
        );
        open_lane(&mut h, "Reverb 2 send lane");
        assert!(h.state_mut().project.remove_return(2));
        h.run();
        assert_eq!(automation_points(&h, Param::Send(2)), []);
        assert_eq!(h.state().arrange.automation[0], None);
    }

    #[test]
    fn a_low_automation_lane_still_runs_from_its_bottom_to_its_top() {
        // Sixteen tracks, each with its volume lane open: rows only a few points high.
        let app = offline_app(None);
        let empty: &[Note] = &[];
        let mut h = window_with_tracks(app, &[empty; 16]);
        h.state_mut().arrange.automation = [Some(Param::Gain); MAX_TRACKS];
        h.run();
        let lane = h
            .get_by_role_and_label(Role::Canvas, "Track 1 volume lane")
            .rect();
        assert!(lane.height() < 12.0, "{}", lane.height());
        // Its top is +12 dB and its bottom −60 dB, as in a tall lane.
        let x = |tick: u32| lane.left() + tick as f32 * 0.02;
        click_at(&mut h, pos2(x(BAR), lane.top() + 0.1));
        click_at(&mut h, pos2(x(2 * BAR), lane.bottom() - 0.1));
        let points = [(BAR, 12.0), (2 * BAR, -60.0)];
        assert_eq!(automation_points(&h, Param::Gain), points);
    }

    #[test]
    fn a_long_lane_name_wraps_onto_two_lines_and_is_cut_only_where_they_dont_fit() {
        use synth_core::automation::{BusParam, EffectParam};
        let name = "EQ high shelf frequency";
        let lane = Param::Effect(EffectParam::HighShelfHz);
        let master = BusParam::Master(EffectParam::HighShelfHz);
        let label = |h: &Harness<'_, App>, i: usize| {
            let mut names = h.query_all_by_role_and_label(Role::Label, name);
            names.nth(i).map(|n| n.rect()).expect("the lane's name")
        };
        let header = |h: &Harness<'_, App>| {
            h.get_by_role_and_label(Role::Canvas, "Track headers")
                .rect()
        };
        // Room enough: two whole lines, within the header column, in a track's lane
        // header and the Master row's alike.
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        h.state_mut().dock = DockState::new(vec![Tab::Arrange]);
        h.state_mut().arrange.automation[0] = Some(lane);
        h.state_mut().arrange.master_automation = Some(master);
        h.run();
        for i in 0..2 {
            let rect = label(&h, i);
            let line = theme::SMALL_SIZE;
            assert!(
                rect.height() > 1.5 * line && rect.height() < 3.0 * line,
                "{rect:?}"
            );
            assert!(rect.right() <= header(&h).right(), "{rect:?}");
            assert!(!explains(&mut h, rect, name), "whole, with no tooltip");
        }
        // Sixteen tracks with their lanes open leave rows a line high: a name cut short
        // says the whole of it on hover.
        let app = offline_app(None);
        let empty: &[Note] = &[];
        let mut h = window_with_tracks(app, &[empty; 16]);
        h.state_mut().arrange.automation = [Some(lane); MAX_TRACKS];
        h.run();
        let rect = label(&h, 0);
        assert!(rect.height() < 1.5 * theme::SMALL_SIZE, "{rect:?}");
        assert!(explains(&mut h, rect, name), "its tooltip");
    }

    #[test]
    fn the_arrows_move_an_automation_point_off_the_grid_a_whole_snap_step() {
        let mut app = offline_app(None);
        // A 16th is 240 ticks; the point sits 100 ticks in, off the grid.
        assert!(app.project.set_point(0, Param::Pan, 100, 0.0));
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        h.state_mut().arrange.automation[0] = Some(Param::Pan);
        h.run();
        let tick = |h: &Harness<'_, App>| automation_points(h, Param::Pan)[0].0;
        h.get_by_label_contains("Track 1 pan point at").focus();
        h.run();
        h.key_press(Key::ArrowRight);
        h.run();
        assert_eq!(tick(&h), 340);
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(tick(&h), 100);
        // A step back would go before the song's start: it stays.
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(tick(&h), 100);
    }

    /// The loudest sample `engine` plays in the second half of its next 0.2 s, well past a
    /// gain's 20 ms glide.
    fn settled_peak(engine: &mut Engine) -> f32 {
        let heard = render(engine, 9_600);
        heard[9_600..].iter().fold(0.0, |peak, s| s.abs().max(peak))
    }

    #[test]
    fn undo_and_redo_of_a_point_change_what_the_engine_plays_as_the_song_plays() {
        let app = offline_app(None);
        let mut engine = last_engine();
        // A note held through the song.
        let mut h = window_with_tracks(app, &[&[Note::new(0, 4 * BAR - PPQ, 60)]]);
        open_lane(&mut h, "Volume lane");
        h.state_mut().send_song();
        h.state_mut().audio.as_mut().unwrap().play();
        let loud = settled_peak(&mut engine);
        assert!(loud > 0.01, "{loud}");
        // A point at the bottom of the lane, at the start: −60 dB all through.
        let bottom = in_volume_lane(&h, 0, -60.0);
        click_at(&mut h, bottom);
        assert_eq!(automation_points(&h, Param::Gain), [(0, -60.0)]);
        assert!(settled_peak(&mut engine) < loud / 100.0);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert!(
            settled_peak(&mut engine) > loud * 0.9,
            "the fader's level again"
        );
        h.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
        h.run();
        assert!(settled_peak(&mut engine) < loud / 100.0, "the line again");
    }

    #[test]
    fn the_top_bars_master_slider_follows_the_masters_volume_line_locked() {
        use egui_kittest::kittest::NodeT;
        use synth_core::automation::BusParam;
        let mut app = offline_app(None);
        assert!(app.project.set_bus_point(BusParam::MasterGain, 0, -18.0));
        app.history.clear(&app.project);
        let mut h = window(app);
        let slider = h.get_by_role_and_label(Role::Slider, "Master");
        assert_eq!(slider.accesskit_node().numeric_value(), Some(-18.0));
        assert!(slider.accesskit_node().is_disabled());
        let rect = slider.rect();
        let song = h.state().project.clone();
        drag(
            &mut h,
            rect.left_center() + vec2(4.0, 0.0),
            rect.right_center(),
        );
        assert_eq!(h.state().project, song, "a drag moves nothing");
        assert_eq!(h.state().history.undo_name(), None, "nor makes a step");
        h.hover_at(Pos2::ZERO);
        h.step();
        h.get_by_role_and_label(Role::Slider, "Master").hover();
        h.run_steps(40);
        h.get_by_label(crate::mixer::MASTER_AUTOMATED);
    }

    #[test]
    fn the_mixer_follows_automation_as_the_song_plays_its_controls_locked_saying_why() {
        use egui_kittest::kittest::NodeT;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_point(0, Param::Gain, 0, -60.0));
        assert!(app.project.set_point(0, Param::Gain, 2 * BAR, 0.0));
        assert!(app.project.set_point(0, Param::Pan, 0, -1.0));
        assert!(app.project.set_point(0, Param::Send(0), 0, -60.0));
        assert!(app.project.set_point(0, Param::Send(0), 2 * BAR, 0.0));
        let master = synth_core::automation::BusParam::MasterGain;
        assert!(app.project.set_bus_point(master, 0, -60.0));
        assert!(app.project.set_bus_point(master, 2 * BAR, 0.0));
        let song = app.project.clone();
        let mut h = mixer_window(app);
        let value = |h: &Harness<'_, App>, name: &str| {
            h.get_by_label(name).accesskit_node().numeric_value()
        };
        // A bar in, halfway along the gain's line; the pan holds its one point's value.
        h.state_mut().audio.as_mut().unwrap().play();
        render(&mut engine, 96_000);
        h.run();
        assert_eq!(value(&h, "Track 1 gain"), Some(-30.0));
        assert_eq!(value(&h, "Track 1 pan"), Some(-1.0));
        assert_eq!(value(&h, "Track 1 reverb send"), Some(-30.0));
        assert_eq!(value(&h, "Master gain"), Some(-30.0));
        render(&mut engine, 48_000);
        h.run();
        assert_eq!(value(&h, "Track 1 gain"), Some(-15.0));
        // Locked: a drag moves none, and the tooltips say why.
        for name in [
            "Track 1 gain",
            "Track 1 pan",
            "Track 1 reverb send",
            "Master gain",
        ] {
            assert!(
                h.get_by_label(name).accesskit_node().is_disabled(),
                "{name}"
            );
            let centre = h.get_by_label(name).rect().center();
            drag(&mut h, centre, centre + vec2(30.0, -60.0));
        }
        assert_eq!(h.state().project, song);
        actions::rest_on(&mut h, "Track 1 gain");
        h.get_by_label(crate::mixer::GAIN_AUTOMATED);
        actions::rest_on(&mut h, "Track 1 pan");
        h.get_by_label(crate::mixer::PAN_AUTOMATED);
        actions::rest_on(&mut h, "Track 1 reverb send");
        h.get_by_label(crate::mixer::SEND_AUTOMATED);
        actions::rest_on(&mut h, "Master gain");
        h.get_by_label(crate::mixer::MASTER_AUTOMATED);
    }

    #[test]
    fn effect_lanes_open_from_the_menu_and_name_their_points() {
        use synth_core::automation::EffectParam;
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        for (lane, e, value, added) in [
            (
                "EQ peak gain",
                EffectParam::PeakDb,
                12.0,
                "Add EQ peak gain point",
            ),
            (
                "Compressor threshold",
                EffectParam::ThresholdDb,
                -30.0,
                "Add compressor threshold point",
            ),
            (
                "Rotary speed",
                EffectParam::RotarySpeed,
                1.0,
                "Add rotary speed point",
            ),
        ] {
            h.get_by_label("Track 1 automation").click();
            h.run();
            // The effects' lanes scroll in the menu.
            let item = format!("{lane} lane");
            h.get_by_label(&item).scroll_to_me();
            h.run();
            h.get_by_label(&item).click();
            h.run();
            let canvas = format!("Track 1 {} lane", widgets::automation::in_sentence(lane));
            let rect = h.get_by_role_and_label(Role::Canvas, &canvas).rect();
            let inner = rect.shrink2(vec2(0.0, 6.0_f32.min(rect.height() / 4.0)));
            let range = Param::Effect(e).range();
            let share = (value - range.start()) / (range.end() - range.start());
            let y = inner.bottom() - share * inner.height();
            click_at(&mut h, pos2(inner.left() + (BAR + 30) as f32 * 0.02, y));
            assert_eq!(
                automation_points(&h, Param::Effect(e)),
                [(BAR, value)],
                "{lane}"
            );
            assert_eq!(step(&h).as_deref(), Some(added));
        }
    }

    #[test]
    fn the_mixers_effect_settings_follow_their_lanes_locked_saying_why() {
        use egui_kittest::kittest::NodeT;
        use synth_core::automation::EffectParam;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let lane = |e: EffectParam| Param::Effect(e);
        assert!(app.project.set_point(0, lane(EffectParam::PeakDb), 0, 0.0));
        assert!(
            app.project
                .set_point(0, lane(EffectParam::PeakDb), 2 * BAR, 24.0)
        );
        assert!(
            app.project
                .set_point(0, lane(EffectParam::ThresholdDb), 0, -40.0)
        );
        // The rotary's speed from slow to a fifth of the way to fast over two bars.
        let speed = lane(EffectParam::RotarySpeed);
        assert!(app.project.set_point(0, speed, 0, 0.0));
        assert!(app.project.set_point(0, speed, 2 * BAR, 0.2));
        let song = app.project.clone();
        let mut h = mixer_window(app);
        h.state_mut().audio.as_mut().unwrap().play();
        render(&mut engine, 96_000);
        h.run();
        // The rotary's speed shows the lane's, a tenth of the way, locked, in place of
        // its switches; and half a bar on, further along.
        let speed = |h: &Harness<'_, App>| {
            let node = h.get_by_label("Track 1 rotary speed");
            let node = node.accesskit_node();
            assert!(node.is_disabled());
            node.numeric_value().unwrap()
        };
        assert!((speed(&h) - 0.1).abs() < 1e-6, "{}", speed(&h));
        assert!(h.query_by_label("Track 1 rotary speaker fast").is_none());
        actions::rest_on(&mut h, "Track 1 rotary speed");
        h.get_by_label(crate::mixer::EFFECT_AUTOMATED);
        render(&mut engine, 48_000);
        h.run();
        assert!((speed(&h) - 0.15).abs() < 1e-6, "{}", speed(&h));
        // Along the peak gain's line, 1.5 bars in; the other EQ settings free.
        h.get_by_label("Track 1 EQ settings").click();
        h.run();
        let peak = h.get_by_role_and_label(Role::Slider, "Peak gain");
        assert_eq!(peak.accesskit_node().numeric_value(), Some(18.0));
        assert!(peak.accesskit_node().is_disabled());
        assert!(
            !h.get_by_role_and_label(Role::Slider, "Peak frequency")
                .accesskit_node()
                .is_disabled()
        );
        h.key_press(Key::Escape);
        h.run();
        h.get_by_label("Track 1 compressor settings").click();
        h.run();
        let threshold = h.get_by_role_and_label(Role::Slider, "Threshold");
        assert_eq!(threshold.accesskit_node().numeric_value(), Some(-40.0));
        assert!(threshold.accesskit_node().is_disabled());
        assert_eq!(h.state().project, song, "nothing set by showing them");
    }

    #[test]
    fn master_and_return_effect_lanes_open_from_the_master_row_and_name_their_points() {
        use synth_core::automation::{BusParam, EffectParam};
        let app = offline_app(None);
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let step = |h: &Harness<'_, App>| h.state().history.undo_name().map(str::to_owned);
        for (item, canvas, param, value, added) in [
            (
                "EQ peak gain lane",
                "Master EQ peak gain lane",
                BusParam::Master(EffectParam::PeakDb),
                12.0,
                "Add master EQ peak gain point",
            ),
            (
                "Reverb damping lane",
                "Reverb damping lane",
                BusParam::Return(0, EffectParam::Damping),
                0.5,
                "Add reverb damping point",
            ),
            (
                "Delay feedback lane",
                "Delay feedback lane",
                BusParam::Return(1, EffectParam::Feedback),
                0.5,
                "Add delay feedback point",
            ),
        ] {
            h.get_by_label("Master automation").click();
            h.run();
            assert!(
                h.query_by_label("Delay decay lane").is_none(),
                "only its kind's"
            );
            h.get_by_label(item).scroll_to_me();
            h.run();
            h.get_by_label(item).click();
            h.run();
            let rect = h.get_by_role_and_label(Role::Canvas, canvas).rect();
            let inner = rect.shrink2(vec2(0.0, 6.0_f32.min(rect.height() / 4.0)));
            let range = param.range();
            let share = (value - range.start()) / (range.end() - range.start());
            let y = inner.bottom() - share * inner.height();
            click_at(&mut h, pos2(inner.left() + (BAR + 30) as f32 * 0.02, y));
            let line = h.state().project.bus_automation().line(param);
            let points: Vec<_> = (line.points().iter())
                .map(|p| (p.tick, (p.value * 100.0).round() / 100.0))
                .collect();
            assert_eq!(points, [(BAR, value)], "{item}");
            assert_eq!(step(&h).as_deref(), Some(added));
        }
    }

    #[test]
    fn every_clear_in_a_full_master_menu_can_be_reached_and_clears() {
        use synth_core::automation::BusParam;
        let mut app = offline_app(None);
        // A point on every lane the Master row has: its menu's Clears run far past a
        // 700-point window unless they scroll with its lanes.
        let params: Vec<_> = (BusParam::ALL.into_iter())
            .filter(|&p| app.project.has_bus_param(p))
            .collect();
        for &param in &params {
            let range = param.range();
            assert!(app.project.set_bus_point(param, BAR, *range.start()));
        }
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        let last = *params.last().unwrap();
        h.get_by_label("Master automation").click();
        h.run();
        let name = *h.state().project.returns();
        let what = widgets::automation::bus_param_name(last, &name);
        let clear = format!(
            "Clear {} automation",
            widgets::automation::in_sentence(&what)
        );
        h.get_by_label(&clear).scroll_to_me();
        h.run();
        h.get_by_label(&clear).click();
        h.run();
        let bus = h.state().project.bus_automation().clone();
        assert!(!bus.is_automated(last), "{clear}");
        assert!(bus.is_automated(params[0]), "only that one");
    }

    #[test]
    fn the_master_and_returns_effect_settings_follow_their_lanes_locked() {
        use egui_kittest::kittest::NodeT;
        use synth_core::automation::{BusParam, EffectParam};
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let decay = BusParam::Return(0, EffectParam::DecayS);
        // From 1 s to 4 s on its log scale: 2 s halfway.
        assert!(app.project.set_bus_point(decay, 0, 0.0));
        assert!(app.project.set_bus_point(decay, 2 * BAR, 2.0));
        let feedback = BusParam::Return(1, EffectParam::Feedback);
        assert!(app.project.set_bus_point(feedback, 0, 0.5));
        let peak = BusParam::Master(EffectParam::PeakDb);
        assert!(app.project.set_bus_point(peak, 0, -6.0));
        let song = app.project.clone();
        let mut h = mixer_window(app);
        h.state_mut().audio.as_mut().unwrap().play();
        render(&mut engine, 96_000);
        h.run();
        let node = |h: &Harness<'_, App>, name: &str| {
            let node = h.get_by_role_and_label(Role::Slider, name);
            let node = node.accesskit_node();
            (node.numeric_value(), node.is_disabled())
        };
        assert!(node(&h, "Reverb decay").1);
        let shown = node(&h, "Reverb decay").0.unwrap();
        assert!((shown - 2.0).abs() < 1e-3, "{shown} s");
        assert_eq!(node(&h, "Delay feedback"), (Some(0.5), true));
        assert!(!node(&h, "Reverb size").1, "no lane moves the size");
        actions::rest_on(&mut h, "Reverb decay");
        h.get_by_label(crate::mixer::EFFECT_AUTOMATED);
        h.get_by_label("Master EQ settings").click();
        h.run();
        assert_eq!(node(&h, "Peak gain"), (Some(-6.0), true));
        assert_eq!(h.state().project, song, "nothing set by showing them");
    }

    #[test]
    fn the_transport_takes_a_tempo_change_from_the_sample_it_falls_on() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_tempo(BAR, 90.0));
        let mut h = window(app);
        // Bar 2 starts on sample 96 000; 10 samples before it the playhead's tick is
        // bar 2 less 0.4, which rounds to bar 2, but the song still plays at 120 there.
        seek_to(&mut h, &mut engine, 95_990);
        let shown = |h: &Harness<'_, App>| h.get_by_label("Tempo").value();
        assert_eq!(shown(&h).as_deref(), Some("120.0 BPM"));
        seek_to(&mut h, &mut engine, 96_000);
        assert_eq!(shown(&h).as_deref(), Some("90.0 BPM"));
    }

    #[test]
    fn bar_edits_that_move_a_tempo_change_keep_the_playhead_on_its_tick() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        assert!(app.project.set_tempo(2 * BAR, 60.0));
        // The engine plays the song with that tempo, as the app keeps it.
        app.send_song();
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        // At 48 kHz bars 1 and 2, at 120 BPM, are 192 000 samples; bar 3's second beat, at
        // 60, comes 48 000 later.
        seek_to(&mut h, &mut engine, 192_000 + 48_000);
        let tick = |h: &Harness<'_, App>| h.state().playhead_tick().unwrap();
        assert_eq!(tick(&h), f64::from(2 * BAR + PPQ));
        h.state_mut().arrange.range = bar_range(0, 0, 0..1);
        h.run();
        for edit in ["Insert bars", "Delete bars"] {
            h.get_by_label(edit).click();
            h.run();
            render(&mut engine, 32);
            h.run();
            assert_eq!(tick(&h), f64::from(2 * BAR + PPQ), "{edit}");
            h.state_mut().arrange.range = bar_range(0, 0, 0..1);
            h.run();
        }
        assert_eq!(tempo_list(&h), [(0, 120.0), (2 * BAR, 60.0)]);
    }

    #[test]
    fn a_tempo_change_that_moves_nothing_leaves_the_notes_sounding() {
        let mut app = offline_app(None);
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR - PPQ, 60)).unwrap();
        app.send_everything();
        finish_bakes(&mut app);
        let mut engine = last_engine();
        let mut h = window(app);
        h.state_mut().audio.as_mut().unwrap().play();
        let still_sounding = |engine: &mut Engine| {
            // Past Init's 0.1 s release, so a note let go would be silent by then.
            let out = render(engine, 9_600);
            out[out.len() - 2_000..].iter().any(|s| s.abs() > 0.01)
        };
        assert!(still_sounding(&mut engine), "playing");
        h.run();
        // A change added at bar 3, at the tempo already playing, then undone and redone.
        let lane = h.get_by_role_and_label(Role::Canvas, "Tempo lane").rect();
        let bar_3 = pos2(lane.left() + (2 * BAR) as f32 * 0.02, lane.center().y);
        double_click_at(&mut h, bar_3);
        assert_eq!(tempo_list(&h), [(0, 120.0), (2 * BAR, 120.0)]);
        assert!(still_sounding(&mut engine), "added");
        for (key, what) in [(Key::Z, "undone"), (Key::Y, "redone")] {
            h.key_press_modifiers(Modifiers::COMMAND, key);
            h.run();
            assert!(still_sounding(&mut engine), "{what}");
        }
    }

    /// Fills the engine's command queue but for `places`, as a busy moment can.
    fn leave_room(app: &mut App, engine: &mut Engine, places: usize) {
        render(engine, 32);
        let audio = app.audio.as_mut().expect("an offline output");
        for _ in 0..synth_core::engine::COMMAND_CAPACITY - places {
            audio.note_off(0);
        }
    }

    /// A full play's loudness, and the limiter's largest reduction during it, reach what
    /// the lessons see once the frame gathers them; a play stopped halfway leaves them.
    #[test]
    fn a_full_plays_loudness_and_limiter_reduction_reach_the_lessons() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 2 * BAR, 48)).unwrap();
        assert!(app.project.set_length(2 * BAR));
        // +12 dB: the limiter works.
        app.project.set_master_gain_db(12.0);
        app.send_everything();
        finish_bakes(&mut app);
        app.audio.as_mut().unwrap().play();
        // Two bars at 120 BPM, then the buffer it stops in.
        let out = render(&mut engine, 192_000);
        render(&mut engine, 32);
        assert!(!app.playing());
        assert_eq!(app.last_play(), None, "not gathered yet");
        app.audio.as_mut().unwrap().pump();
        let play = app.last_play().expect("a full play");
        let heard = synth_core::loudness::of(out.as_chunks::<2>().0, 48_000.0);
        assert!((play.lufs - heard).abs() < 0.01, "{play:?}, {heard} LUFS");
        assert!(play.limiter_db > 1.0, "{play:?}");

        let audio = app.audio.as_mut().unwrap();
        audio.play();
        render(&mut engine, 48_000);
        audio.stop();
        render(&mut engine, 32);
        audio.pump();
        assert_eq!(app.last_play(), Some(play));
    }

    /// A song keeps its revision while it stays the same; back as one of the latest 16
    /// were, it is that revision again; a 17th song pushes out the oldest, which comes
    /// back numbered afresh, and no more than 16 are kept.
    #[test]
    fn the_latest_sixteen_revisions_are_kept_and_an_older_song_is_numbered_afresh() {
        let at = |db: f32| {
            let mut song = Project::default();
            song.set_master_gain_db(db);
            song
        };
        let mut revisions = Revisions::default();
        assert_eq!(revisions.of(&at(0.0)), 1);
        assert_eq!(
            revisions.of(&at(0.0)),
            1,
            "the same song, the same revision"
        );
        assert_eq!(revisions.of(&at(-1.0)), 2);
        assert_eq!(revisions.of(&at(0.0)), 1, "back as it was");
        assert_eq!(revisions.of(&at(-1.0)), 2);
        for i in 2..KEPT_REVISIONS {
            assert_eq!(revisions.of(&at(-(i as f32))), i as u64 + 1);
        }
        assert_eq!(revisions.latest.len(), KEPT_REVISIONS);
        // A 17th pushes out the one used longest ago: 0 dB, revision 1.
        assert_eq!(revisions.of(&at(-30.0)), 17);
        assert_eq!(revisions.latest.len(), KEPT_REVISIONS);
        assert_eq!(revisions.of(&at(-1.0)), 2, "still kept");
        assert_eq!(revisions.of(&at(0.0)), 18, "numbered afresh");
        assert_eq!(revisions.latest.len(), KEPT_REVISIONS);
    }

    /// The lessons count a pass of the loop only if it played all of the song as it is
    /// now (its revision): not one a fader changed midway, nor one already under way as
    /// a change came in the same frame as the loop went round; the next whole pass, and
    /// the song back as a whole pass played it, do. The Master strip shows every full
    /// play, and its Largest is left alone by the changes.
    #[test]
    fn a_pass_counts_for_the_lessons_only_if_it_played_all_of_the_song_as_it_is_now() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR, 48)).unwrap();
        assert!(app.project.set_length(BAR));
        assert!(app.project.set_loop_range(Some((0, BAR))));
        // +12 dB: the limiter works.
        app.project.set_master_gain_db(12.0);
        app.send_everything();
        finish_bakes(&mut app);
        app.tell_revision();
        render(&mut engine, 4_800);
        // A frame: the engine renders, the app gathers what it sent, and an edit at the
        // frame's end tells the engine the revision, as `draw` does.
        let mut frame = |app: &mut App, frames, edit: Option<f32>| {
            render(&mut engine, frames);
            app.audio.as_mut().unwrap().pump();
            if let Some(db) = edit {
                app.project.track_mut(0).unwrap().gain_db = db;
                app.send_mix();
            }
            app.tell_revision();
            app.current_play()
        };
        app.audio.as_mut().unwrap().play();
        // Halfway round the first pass, the fader moves; Largest stays.
        assert_eq!(frame(&mut app, 48_000, None), None);
        let largest = app.audio.as_ref().unwrap().loudness.largest();
        assert!(largest > 1.0, "{largest}");
        assert_eq!(frame(&mut app, 0, Some(-6.0)), None);
        assert_eq!(app.audio.as_ref().unwrap().loudness.largest(), largest);
        // The pass ends: changed midway, it doesn't count, though the strip shows it.
        assert_eq!(frame(&mut app, 48_032, None), None);
        assert!(app.last_play().is_some());
        // The next, all at the new level, counts.
        let second = frame(&mut app, 96_000, None).expect("a whole pass at −6 dB");
        // The third ends, and the fourth begins, as the fader moves in the same frame:
        // the third was of the song before it, and the fourth was under way.
        assert_eq!(frame(&mut app, 95_968, None), Some(second));
        assert_eq!(frame(&mut app, 32, Some(-9.0)), None);
        assert_eq!(frame(&mut app, 96_000, None), None);
        let fifth = frame(&mut app, 96_000, None).expect("a whole pass at −9 dB");
        // Moved and moved back, unplayed, the song is the fifth pass's again.
        assert_eq!(frame(&mut app, 0, Some(-12.0)), None);
        assert_eq!(frame(&mut app, 0, Some(-9.0)), Some(fifth));
        // The same mix sent again, as a new bake or output would: the pass under way
        // doesn't count, and the engine is told the song's revision again, so the next
        // does.
        app.send_mix();
        app.tell_revision();
        assert_eq!(frame(&mut app, 96_000, None), None);
        assert!(frame(&mut app, 96_000, None).is_some());
    }

    /// Another song forgets the old one's loudness, played or exported: a full play the
    /// frame hasn't gathered yet, and one the engine ends after the forgetting but before
    /// it takes the reset, are ignored; the new song's plays then count.
    #[test]
    fn another_song_forgets_the_old_ones_loudness() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR, 48)).unwrap();
        assert!(app.project.set_length(BAR));
        app.send_everything();
        finish_bakes(&mut app);
        let audio = app.audio.as_mut().unwrap();
        audio.play();
        render(&mut engine, 96_032);
        audio.pump();
        assert!(app.last_play().is_some());
        // Exported, too, as far as the File menu knows: no worker to wait for.
        crate::file_menu::tests::exported(&mut app.files, -14.0);
        // Played to its end again, not gathered yet, as another song comes.
        let audio = app.audio.as_mut().unwrap();
        audio.play();
        render(&mut engine, 96_032);
        app.project = app.project.clone();
        app.project_replaced();
        app.audio.as_mut().unwrap().pump();
        assert_eq!(app.last_play(), None);
        assert_eq!(app.files.export_loudness(), None);
        render(&mut engine, 32);
        app.audio.as_mut().unwrap().pump();
        assert_eq!(app.last_play(), None);

        // Another song comes as the bar loops, the queue full, so its Stop and Seek are
        // dropped; then one place frees at a time, room for the reset but not for the song
        // it goes with. The old song plays on, its whole passes ignored.
        assert!(app.project.set_loop_range(Some((0, BAR))));
        let range = app.project.loop_samples(48_000.0);
        let audio = app.audio.as_mut().unwrap();
        audio.set_loop(range);
        audio.play();
        render(&mut engine, 32);
        leave_room(&mut app, &mut engine, 0);
        app.project = app.project.clone();
        app.project_replaced();
        // An instrument waiting may take the first places.
        for _ in 0..3 {
            leave_room(&mut app, &mut engine, 1);
            app.audio.as_mut().unwrap().pump();
        }
        render(&mut engine, 3 * 96_000);
        app.audio.as_mut().unwrap().pump();
        assert_eq!(app.last_play(), None, "the old song's passes");
        // The reset and the song came together: the new song's whole pass counts.
        render(&mut engine, 2 * 96_000);
        app.audio.as_mut().unwrap().pump();
        assert!(app.last_play().is_some());
    }

    #[test]
    fn a_tempo_edit_reaches_the_engine_whole_or_not_at_all() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        // Stopped on beat 3: sample 48 000 at 120 BPM, 96 000 at 60.
        app.audio.as_mut().unwrap().seek(48_000);
        // Room for one command: the new song alone, without the playhead on its tick.
        leave_room(&mut app, &mut engine, 1);
        assert!(app.project.set_tempo(0, 60.0));
        app.tempo_changed();
        render(&mut engine, 32);
        let playhead = |app: &App| app.audio.as_ref().unwrap().shared.playhead();
        assert_eq!(playhead(&app), 48_000, "none of it yet");
        app.audio.as_mut().unwrap().pump();
        render(&mut engine, 32);
        assert_eq!(playhead(&app), 96_000, "on its tick");
    }

    #[test]
    fn automation_taking_over_from_an_equal_fader_holds_the_level_even_through_a_full_queue() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR - PPQ, 60)).unwrap();
        track.gain_db = -12.0;
        app.send_everything();
        finish_bakes(&mut app);
        app.audio.as_mut().unwrap().play();
        let peak = |engine: &mut Engine| {
            let out = render(engine, 4_800);
            out.iter().fold(0.0_f32, |p, s| p.max(s.abs()))
        };
        render(&mut engine, 9_600);
        let steady = peak(&mut engine);
        assert!(steady > 0.01, "{steady}");
        // A first point at the fader's −12 dB takes over, while the queue has room for the
        // song and its loop but not the strip: the line and the strip that hands over to
        // it go together, or wait together.
        leave_room(&mut app, &mut engine, 2);
        assert!(app.project.set_point(0, Param::Gain, 0, -12.0));
        app.automation_changed();
        for pumped in [false, true] {
            if pumped {
                app.audio.as_mut().unwrap().pump();
            }
            for _ in 0..3 {
                let level = peak(&mut engine) / steady;
                assert!((level - 1.0).abs() < 0.02, "{level} (pumped: {pumped})");
            }
        }
    }

    #[test]
    fn insert_and_delete_bars_move_what_follows_on_every_track_and_the_loop() {
        use egui_kittest::kittest::NodeT;
        let (a, b) = (Note::new(0, PPQ, 60), Note::new(BAR, PPQ, 48));
        let mut app = no_audio();
        app.project.set_loop_range(Some((BAR, 2 * BAR)));
        let mut h = window_with_tracks(app, &[&[a], &[b]]);
        let disabled =
            |h: &Harness<'_, App>, button| h.get_by_label(button).accesskit_node().is_disabled();
        assert!(disabled(&h, "Insert bars") && disabled(&h, "Delete bars"));
        // Bar 2, on the first track alone: bars still go in and out of every track.
        let (from, to) = (in_lane(&h, 0, BAR + PPQ), in_lane(&h, 0, BAR + 2 * PPQ));
        drag(&mut h, from, to);
        h.get_by_label("Insert bars").click();
        h.run();
        assert_eq!(track_notes(&h, 0), [a]);
        assert_eq!(track_notes(&h, 1), [Note::new(2 * BAR, PPQ, 48)]);
        assert_eq!(h.state().project.length(), 5 * BAR);
        assert_eq!(h.state().project.loop_range(), Some((2 * BAR, 3 * BAR)));
        assert_eq!(h.state().history.undo_name(), Some("Insert bars"));
        // The range covers the new, empty bar: deleting it puts everything back.
        h.get_by_label("Delete bars").click();
        h.run();
        assert_eq!(track_notes(&h, 1), [b]);
        assert_eq!(h.state().project.length(), 4 * BAR);
        assert_eq!(h.state().project.loop_range(), Some((BAR, 2 * BAR)));
        assert_eq!(h.state().history.undo_name(), Some("Delete bars"));
        assert_eq!(h.state().arrange.range, None, "its bars are gone");
    }

    #[test]
    fn insert_bars_with_looping_off_moves_the_loop_it_comes_back_with_and_undo_restores_it() {
        let mut app = no_audio();
        // A loop over bars 5–8 (5.1–9.1), switched off.
        app.project.set_loop_range(Some((4 * BAR, 8 * BAR)));
        let mut h = window_with_tracks(app, &[&[Note::new(0, PPQ, 60)]]);
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), None);
        // A bar goes in at 1.1: switched on, the loop comes back a bar later, 6.1–10.1.
        let (from, to) = (in_lane(&h, 0, PPQ), in_lane(&h, 0, 2 * PPQ));
        drag(&mut h, from, to);
        h.get_by_label("Insert bars").click();
        h.run();
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((5 * BAR, 9 * BAR)));
        // Undoing Loop and the insert, Loop brings back 5.1–9.1 again.
        for _ in 0..2 {
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
        }
        assert_eq!(h.state().project.loop_range(), None);
        assert_eq!(h.state().project.length(), 4 * BAR);
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((4 * BAR, 8 * BAR)));
    }

    #[test]
    fn double_clicking_a_lane_opens_its_track_in_the_piano_roll_at_that_beat() {
        let mut h = window_with_tracks(no_audio(), &[&[], &[]]);
        // Sound in front of the Piano roll.
        dock::open(&mut h.state_mut().dock, Tab::Sound);
        h.run();
        let pos = in_lane(&h, 1, 2 * BAR + PPQ + 300);
        click_at(&mut h, pos);
        assert_eq!(h.state().selected, 1, "a click selects the track");
        assert_eq!(
            dock::active_tabs(&h.state().dock),
            [Tab::Library, Tab::Arrange, Tab::Sound]
        );
        double_click_at(&mut h, pos);
        assert_eq!(
            dock::active_tabs(&h.state().dock),
            [Tab::Library, Tab::Arrange, Tab::PianoRoll]
        );
        // The beat, a beat in from the Piano roll's left edge.
        assert_eq!(h.state().roll.left, f64::from(2 * BAR));
    }

    #[test]
    fn the_edit_commands_act_on_the_view_used_last_while_it_is_in_sight() {
        let (high, low) = (Note::new(0, PPQ, 76), Note::new(0, PPQ, 48));
        let mut h = window_with_tracks(no_audio(), &[&[high], &[low]]);
        h.state_mut().roll.selected = vec![0];
        let (from, to) = (in_lane(&h, 0, PPQ / 2), in_lane(&h, 1, PPQ / 2));
        drag(&mut h, from, to);
        // Arrange was used last: Delete empties its range, on both tracks.
        h.key_press(Key::Delete);
        h.run();
        assert!(track_notes(&h, 0).is_empty() && track_notes(&h, 1).is_empty());
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(
            h.state().arrange.range,
            bar_range(0, 1, 0..1),
            "undo keeps it"
        );
        // The pointer on a note in the Piano roll: Delete takes that note, range or not.
        h.hover_at(in_row_76(&h, PPQ / 2));
        h.run();
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(track_notes(&h, 0), []);
        assert_eq!(track_notes(&h, 1), [low]);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        // A press on the Piano roll's keys makes it the view used last: Delete takes its
        // selected note, and the range's other track keeps its note.
        h.state_mut().roll.selected = vec![0];
        let keys = h.get_by_role_and_label(Role::Canvas, "Keys").rect();
        click_at(&mut h, keys.center());
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(track_notes(&h, 0), []);
        assert_eq!(track_notes(&h, 1), [low]);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        // The toolbar's Duplicate is Arrange's all the same, even clicked from a screen
        // reader, without a press.
        h.get_by_label("Duplicate").click_accesskit();
        h.run();
        assert_eq!(track_notes(&h, 0), [high, Note::new(BAR, PPQ, 76)]);
        assert_eq!(track_notes(&h, 1), [low, Note::new(BAR, PPQ, 48)]);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        // Arrange used last again, then out of sight behind Sound design's Piano roll:
        // Delete no longer reaches its range.
        drag(&mut h, from, to);
        h.state_mut().dock = Layout::SoundDesign.dock();
        h.run();
        h.state_mut().roll.selected = vec![0];
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(track_notes(&h, 0), [], "the Piano roll's note");
        assert_eq!(track_notes(&h, 1), [low]);
    }

    #[test]
    fn a_track_moved_while_the_queue_is_full_reaches_the_engine_all_the_same() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let notes = [Note::new(0, PPQ, 60), Note::new(0, PPQ, 67)];
        let mut h = window_with_tracks(app, &[&notes[..1], &notes[1..]]);
        h.state_mut().send_everything();
        finish_bakes(h.state_mut());
        // The queue full, as when the engine falls behind; then Track 1 goes below Track 2.
        let audio = h.state_mut().audio.as_mut().expect("an offline output");
        for _ in 0..synth_core::engine::COMMAND_CAPACITY {
            audio.note_off(0);
        }
        let (first, second) = (
            h.get_by_label("Track 1").rect(),
            h.get_by_label("Track 2").rect(),
        );
        drag(
            &mut h,
            first.center(),
            second.center() + vec2(0.0, second.height()),
        );
        assert_eq!(h.state().project.tracks()[1].name, "Track 1");
        // The engine catches up, and the next frame hands it what waited.
        render(&mut engine, 32);
        h.state_mut().audio.as_mut().unwrap().pump();
        // A move alone sounds the same; muting Track 1 in its new place tells them apart.
        h.state_mut().project.track_mut(1).unwrap().mute = true;
        h.state_mut().send_mix();
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected);
    }

    #[test]
    fn arranges_range_goes_when_tracks_move_or_go_and_when_that_is_undone() {
        let mut h = window_with_tracks(no_audio(), &[&[], &[], &[]]);
        // A range names tracks by place, and each of these changes places.
        let range = bar_range(1, 2, 0..1);
        let gone = |h: &mut Harness<'_, App>, what: &str| {
            assert_eq!(h.state().arrange.range, None, "{what}");
            h.state_mut().arrange.range = range;
        };
        h.state_mut().arrange.range = range;
        let (first, last) = (
            h.get_by_label("Track 1").rect(),
            h.get_by_label("Track 3").rect(),
        );
        drag(
            &mut h,
            first.center(),
            last.center() + vec2(0.0, last.height()),
        );
        assert_eq!(h.state().project.tracks()[2].name, "Track 1");
        gone(&mut h, "moved");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        gone(&mut h, "moved back");
        h.get_by_role_and_label(Role::Button, "Delete track")
            .click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2);
        gone(&mut h, "deleted");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        gone(&mut h, "back again");
    }

    #[test]
    fn a_line_in_the_velocity_lane_is_one_undo_step() {
        let row = [0, 1, 2].map(|beat| Note::new(beat * PPQ, PPQ, 76));
        let mut h = window_with_notes(no_audio(), &row);
        let lane = h.get_by_role_and_label(Role::Canvas, "Velocity").rect();
        // 0.1 points per tick: from after the last note, high, back to between the first
        // two, low. The second and third notes are under the line.
        let at = |tick: u32, y: f32| pos2(lane.left() + tick as f32 * 0.1, y);
        let (from, to) = (
            at(5 * PPQ / 2, lane.top() + 16.0),
            at(PPQ / 2, lane.bottom() - 16.0),
        );
        drag(&mut h, from, to);
        let velocities: Vec<f32> = notes(&h).iter().map(|n| n.vel).collect();
        assert_eq!(velocities[0], row[0].vel);
        assert!(
            velocities[1] < velocities[2] && velocities[2] < 1.0,
            "{velocities:?}"
        );
        assert_eq!(h.state().history.undo_name(), Some("Change 2 velocities"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(notes(&h), row);
    }

    #[test]
    fn the_about_window_credits_the_recordings() {
        let mut h = window(no_audio());
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("About").click();
        h.run();
        // The GPL's notice, where to find the source and the licence itself.
        h.get_by_label(
            "TinkerTone is free software under the GNU GPL, version 3 or later. It comes with no \
             warranty.",
        );
        h.get_by_label("https://github.com/dinushkasam/tinkertone");
        h.get_by_label("https://www.gnu.org/licenses/gpl-3.0.html");
        h.get_by_label("University of Iowa Musical Instrument Samples");
        h.get_by_label_contains("Lawrence Fritts");
        h.get_by_label("Versilian Community Sample Library (VCSL)");
        h.get_by_label("Karoryfer Black And Blue Basses");
        h.get_by_label("Karoryfer Meatbass");
        h.get_by_label("VS Chamber Orchestra 2: Community Edition (VSCO 2 CE)");
        // VCSL, both of Karoryfer's and VSCO 2 are CC0.
        assert_eq!(
            h.get_all_by_label_contains("Creative Commons CC0").count(),
            4
        );
        h.get_by_label_contains("samples are based on jRhodes3d -");
        h.get_by_label_contains("Creative Commons Attribution 4.0");
        // And LAME, whose licence asks for it: the one loaded, or why none is.
        if cfg!(lame) {
            h.get_by_label_contains("MP3 files are encoded by LAME 3.100 (lame.sourceforge.io)");
        } else {
            h.get_by_label_contains("MP3 export is unavailable (LAME's library");
        }
    }

    #[test]
    fn keys_1_2_3_pick_the_tools_and_the_toolbar_shows_which() {
        use egui_kittest::kittest::NodeT;
        let mut h = window(no_audio());
        assert_eq!(h.state().roll.tool, Tool::Draw);
        for (key, tool, label) in [
            (Key::Num1, Tool::Select, "Select"),
            (Key::Num3, Tool::Erase, "Erase"),
            (Key::Num2, Tool::Draw, "Draw"),
        ] {
            h.key_press(key);
            h.run();
            assert_eq!(h.state().roll.tool, tool);
            let toggled = h.get_by_label(label).accesskit_node().toggled();
            assert_eq!(toggled, Some(egui::accesskit::Toggled::True), "{label}");
        }
        h.get_by_label("Erase").click();
        h.run();
        assert_eq!(h.state().roll.tool, Tool::Erase);
    }

    #[test]
    fn closing_the_window_with_unsaved_changes_asks_first() {
        let mut h = window(no_audio());
        // The window's close button; true if the app kept the window open.
        let close = |h: &mut Harness<'_, App>| {
            let root = h.input_mut().viewports.entry(egui::ViewportId::ROOT);
            root.or_default().events.push(egui::ViewportEvent::Close);
            h.step();
            h.output().viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::CancelClose)
        };
        assert!(!close(&mut h), "nothing to lose");
        h.get_by_role_and_label(Role::Button, "Add track").click();
        h.run();
        assert!(close(&mut h));
        h.run();
        h.get_by_label("Save the changes to “Untitled”?");
        h.get_by_role_and_label(Role::Button, "Don't save").click();
        h.step();
        assert!(file_menu::told_to_close(&h));
        h.run();
        assert!(!close(&mut h), "the changes were given up");
    }

    #[test]
    fn the_status_bar_says_how_to_use_the_canvas_under_the_pointer() {
        let mut h = window(no_audio());
        let roll = h
            .get_by_role_and_label(Role::Canvas, "Piano roll")
            .rect()
            .center();
        h.hover_at(roll);
        h.run();
        // The Draw tool's status hint; the empty roll's own hint starts as it does.
        let draw_hint = "Click to add a note, or drag to draw one";
        h.get_by_label_contains(draw_hint);
        h.hover_at(Pos2::ZERO);
        h.run();
        assert!(h.query_by_label_contains(draw_hint).is_none());
    }

    #[test]
    fn live_readouts_keep_their_width_as_their_values_change() {
        // Where the label after the readouts starts, for a given load and voice count.
        let after = |load: f32, voices: u32| {
            let mut h = Harness::new_ui(move |ui| {
                ui.horizontal(|ui| {
                    readouts(ui, load, voices);
                    ui.label("after");
                });
            });
            h.run();
            h.get_by_label("after").rect().left()
        };
        let quiet = after(0.004, 0);
        for (load, voices) in [(0.031, 7), (0.127, 12), (1.0, 276), (1.5, 99)] {
            assert_eq!(after(load, voices), quiet, "load {load}, voices {voices}");
        }
    }

    #[test]
    fn a_new_project_loops_its_first_4_bars() {
        let app = no_audio();
        let mut h = Harness::builder()
            .with_size(vec2(1100.0, 300.0))
            .build_ui_state(theme::themed(|ui, app: &mut App| app.top_bar(ui)), app);
        // Loop bars 5 to 8, then switch Loop off: the range is kept for switching it on.
        assert!(
            h.state_mut()
                .project
                .set_loop_range(Some((4 * BAR, 8 * BAR)))
        );
        h.run();
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), None);
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New").click();
        h.run();
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((0, 4 * BAR)));
    }

    #[test]
    fn the_top_bar_wraps_whole_controls_and_none_runs_off_the_window() {
        let mut h = window(no_audio());
        // Each control with its label and value.
        let groups: [&[(Role, &str)]; 4] = [
            &[(Role::Label, "Tempo"), (Role::SpinButton, "Tempo")],
            &[
                (Role::Button, "Loop"),
                (Role::SpinButton, "Loop start"),
                (Role::SpinButton, "Loop end"),
            ],
            &[(Role::Label, "Length"), (Role::SpinButton, "Length")],
            &[
                (Role::Label, "Master"),
                (Role::Slider, "Master"),
                (Role::SpinButton, "Master"),
            ],
        ];
        // Down to where the widest control, Master, still fits a row of its own.
        for width in (400..=1500).step_by(25) {
            let width = width as f32;
            h.set_size(vec2(width, 700.0));
            h.run();
            for group in groups {
                let row = h
                    .get_by_role_and_label(group[0].0, group[0].1)
                    .rect()
                    .center()
                    .y;
                for &(role, name) in group {
                    let rect = h.get_by_role_and_label(role, name).rect();
                    assert!(
                        (rect.center().y - row).abs() < 6.0,
                        "{name} left its row at {width}"
                    );
                    assert!(
                        rect.right() <= width,
                        "{name} runs off a window {width} wide"
                    );
                }
            }
        }
    }

    /// An app with an offline output, and its engine, holding a song every mixer control
    /// is heard in: two tracks playing at once, Track 1 into both returns through an EQ
    /// and a compressor at work, short tails, and the master into its limiter.
    fn mixing_app() -> (App, Engine) {
        let mut app = offline_app(None);
        let engine = last_engine();
        let project = &mut app.project;
        project
            .add_track(Track::new("Track 2", Instrument::init()))
            .unwrap();
        let shaped = |eq: &mut synth_core::effects::EqParams| {
            eq.low_cut = LowCut {
                on: true,
                freq_hz: 100.0,
            };
            (eq.low_shelf.gain_db, eq.peak.gain_db, eq.high_shelf.gain_db) = (6.0, 6.0, 6.0);
        };
        for (track, key) in [(0, 60), (1, 64)] {
            let track = project.track_mut(track).unwrap();
            track.add_note(Note::new(0, PPQ, key));
        }
        let track = project.track_mut(0).unwrap();
        track.sends_db = [0.0, 0.0];
        shaped(&mut track.eq);
        track.compressor.on = true;
        track.compressor.params.threshold_db = -40.0;
        let mut returns = *project.returns();
        returns.reverb.params.decay_s = 0.3;
        returns.delay.params.feedback = 0.1;
        // A dotted sixteenth: its echoes come well within a hearing.
        returns.delay.params.time = DelayTime::Note(3.0 / 32.0);
        assert!(project.set_returns(returns));
        let mut master = *project.master_bus();
        shaped(&mut master.eq);
        master.compressor.on = true;
        master.compressor.params.threshold_db = -20.0;
        master.compressor.params.ratio = 2.0;
        master.limiter.ceiling_db = -6.0;
        assert!(project.set_master_bus(master));
        project.set_master_gain_db(12.0);
        // A song of its own: nothing to undo yet.
        app.project_replaced();
        finish_bakes(&mut app);
        (app, engine)
    }

    /// A window showing the Mixer alone, large enough for every strip whole.
    fn mixer_window(mut app: App) -> Harness<'static, App> {
        app.dock = DockState::new(vec![Tab::Mixer]);
        app.start.close();
        let mut h = Harness::builder()
            .with_size(vec2(1440.0, 960.0))
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h
    }

    /// What `engine` plays of the song from its start for 0.75 s, once the voices, the
    /// effects' tails and the gain reductions of earlier hearings have died away.
    fn heard_settled(app: &mut App, engine: &mut Engine) -> Vec<f32> {
        let audio = app.audio.as_mut().expect("an offline output");
        audio.stop();
        audio.seek(0);
        render(engine, 4_800);
        let settled = |s: &Shared| {
            !s.effects_ringing()
                && s.active_voices() == 0
                && s.master_gain_reduction_db() == 0.0
                && s.limiter_gain_reduction_db() == 0.0
                && (0..MAX_TRACKS).all(|track| s.track_gain_reduction_db(track) == 0.0)
        };
        for _ in 0..1_000 {
            if settled(&audio.shared) {
                break;
            }
            render(engine, 4_800);
        }
        audio.play();
        let heard = render(engine, 36_000);
        audio.stop();
        heard
    }

    /// What a new output plays of each of `songs` in turn, given each whole at once, as
    /// [`heard_settled`]: its last hearing. Noise and per-note variation are drawn from the
    /// number of notes an output has started, so an output checking another's later
    /// hearings must first hear what that one heard.
    fn heard_in_turn(songs: &[&Project]) -> Vec<f32> {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        let mut heard = Vec::new();
        for &song in songs {
            app.project = song.clone();
            app.send_everything();
            finish_bakes(&mut app);
            heard = heard_settled(&mut app, &mut engine);
        }
        heard
    }

    /// Whether two hearings are the same but for what the tails of earlier ones left
    /// behind, far below hearing.
    fn same_sound(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    /// How a test works a mixer control.
    #[derive(Clone, Copy, Debug)]
    enum Gesture {
        Click,
        /// A drag this far from the control's centre.
        Drag(f32, f32),
        /// A click, then on the entry of its menu with this name.
        Choose(&'static str),
    }

    /// A mixer control: the button opening the popup it is in, if any; its role and
    /// name; how to work it; and the undo step it makes.
    type MixerControl = (
        Option<&'static str>,
        Role,
        &'static str,
        Gesture,
        &'static str,
    );

    /// Works each of `controls` in turn in the Mixer, showing [`mixing_app`]'s song: each
    /// changes the song and what the engine plays, which is what an output given the
    /// whole song plays, and one Edit → Undo, named for the change, takes it back.
    fn works_and_undoes(controls: &[MixerControl]) {
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        let before = h.state().project.clone();
        let base = heard_settled(h.state_mut(), &mut engine);
        assert!(same_sound(&base, &heard_in_turn(&[&before])));
        for &(popup, role, name, gesture, step) in controls {
            if let Some(popup) = popup {
                h.get_by_label(popup).click();
                h.run();
            }
            let control = h.get_by_role_and_label(role, name).rect();
            match gesture {
                Gesture::Click => {
                    h.get_by_role_and_label(role, name).click();
                    h.run();
                }
                Gesture::Drag(dx, dy) => {
                    drag(&mut h, control.center(), control.center() + vec2(dx, dy));
                }
                Gesture::Choose(item) => {
                    h.get_by_role_and_label(role, name).click();
                    h.run();
                    h.get_by_label(item).click();
                    h.run();
                }
            }
            let project = h.state().project.clone();
            assert_ne!(project, before, "{name} changes the song");
            let heard = heard_settled(h.state_mut(), &mut engine);
            assert!(!same_sound(&heard, &base), "{name} changes the sound");
            assert!(
                same_sound(&heard, &heard_in_turn(&[&project])),
                "the engine gets what {name} changed"
            );
            h.get_by_label("Edit").click();
            h.run();
            h.get_by_label(&format!("Undo {step}")).click();
            h.run();
            assert_eq!(h.state().project, before, "{name} undone");
            let heard = heard_settled(h.state_mut(), &mut engine);
            assert!(same_sound(&heard, &base), "the engine plays {name} undone");
        }
    }

    #[test]
    fn every_control_of_a_track_strip_is_heard_and_undone() {
        use Gesture::{Click, Drag};
        works_and_undoes(&[
            (None, Role::Button, "Track 1 EQ", Click, "Switch the EQ off"),
            (
                None,
                Role::Button,
                "Track 1 compressor",
                Click,
                "Switch the compressor off",
            ),
            (
                None,
                Role::Slider,
                "Track 1 reverb send",
                Drag(0.0, -30.0),
                "Change reverb send",
            ),
            (
                None,
                Role::Slider,
                "Track 1 delay send",
                Drag(0.0, -30.0),
                "Change delay send",
            ),
            (
                None,
                Role::Slider,
                "Track 1 pan",
                Drag(0.0, -30.0),
                "Change pan",
            ),
            (None, Role::Button, "Track 1 mute", Click, "Mute"),
            (None, Role::Button, "Track 1 solo", Click, "Solo"),
            (
                None,
                Role::Slider,
                "Track 1 gain",
                Drag(0.0, -30.0),
                "Change track gain",
            ),
        ]);
    }

    /// The controls of an EQ's settings, opened by `popup`, each making `step`.
    fn eq_settings(popup: &'static str, step: &'static str) -> Vec<MixerControl> {
        let popup = Some(popup);
        let mut controls = vec![(popup, Role::CheckBox, "Low cut", Gesture::Click, step)];
        for name in [
            "Low cut frequency",
            "Low shelf frequency",
            "Low shelf gain",
            "Peak frequency",
            "Peak gain",
            "Peak Q",
            "High shelf frequency",
            "High shelf gain",
        ] {
            controls.push((popup, Role::Slider, name, Gesture::Drag(30.0, 0.0), step));
        }
        controls
    }

    /// The controls of a compressor's settings, opened by `popup`, each making `step`.
    fn compressor_settings(popup: &'static str, step: &'static str) -> Vec<MixerControl> {
        let names = [
            "Threshold",
            "Ratio",
            "Knee",
            "Attack",
            "Release",
            "Make-up gain",
        ];
        let drag = Gesture::Drag(30.0, 0.0);
        (names.into_iter())
            .map(|name| (Some(popup), Role::Slider, name, drag, step))
            .collect()
    }

    #[test]
    fn every_setting_of_a_tracks_eq_and_compressor_is_heard_and_undone() {
        let mut controls = eq_settings("Track 1 EQ settings", "Change track EQ");
        let step = "Change track compressor";
        controls.extend(compressor_settings("Track 1 compressor settings", step));
        works_and_undoes(&controls);
    }

    #[test]
    fn every_control_of_the_returns_is_heard_and_undone() {
        use Gesture::{Choose, Click, Drag};
        let reverb = "Change the reverb";
        let delay = "Change the delay";
        let up = Drag(0.0, -30.0);
        let down = Drag(0.0, 30.0);
        works_and_undoes(&[
            (None, Role::Slider, "Reverb size", up, reverb),
            (None, Role::Slider, "Reverb decay", up, reverb),
            (None, Role::Slider, "Reverb damping", up, reverb),
            (None, Role::Slider, "Reverb pre-delay", up, reverb),
            (None, Role::Slider, "Reverb width", down, reverb),
            (None, Role::Slider, "Reverb level", down, reverb),
            (None, Role::RadioButton, "Delay time in ms", Click, delay),
            (None, Role::ComboBox, "Delay time", Choose("1/4"), delay),
            (None, Role::Slider, "Delay feedback", up, delay),
            (None, Role::Slider, "Delay high cut", up, delay),
            (None, Role::Switch, "Delay ping-pong", Click, delay),
            (None, Role::Slider, "Delay level", down, delay),
        ]);
    }

    #[test]
    fn a_return_added_sent_to_and_removed_is_heard_and_undone() {
        use synth_core::mix::{ExtraReturn, SEND_OFF_DB};
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        let before = h.state().project.clone();
        let base = heard_settled(h.state_mut(), &mut engine);
        h.get_by_role_and_label(Role::Button, "Add return").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Reverb").click();
        h.run();
        let added = h.state().project.clone();
        assert_eq!(added.returns().extra(), [ExtraReturn::default()]);
        let send = (h.get_by_role_and_label(Role::Slider, "Track 1 reverb 2 send")).rect();
        drag(&mut h, send.center(), send.center() + vec2(0.0, -30.0));
        let sent = h.state().project.clone();
        assert!(sent.tracks()[0].extra_sends_db[0] > SEND_OFF_DB);
        let heard = heard_settled(h.state_mut(), &mut engine);
        assert!(!same_sound(&heard, &base), "the new return is heard");
        assert!(same_sound(&heard, &heard_in_turn(&[&sent])));
        // Removed, its send goes with it.
        h.get_by_role_and_label(Role::Button, "Remove Reverb 2")
            .click();
        h.run();
        assert_eq!(h.state().project, before);
        let heard = heard_settled(h.state_mut(), &mut engine);
        assert!(same_sound(&heard, &base), "the engine plays it removed");
        for (step, undone) in [
            ("Remove Reverb 2", &sent),
            ("Change reverb 2 send", &added),
            ("Add Reverb 2", &before),
        ] {
            h.get_by_label("Edit").click();
            h.run();
            h.get_by_label(&format!("Undo {step}")).click();
            h.run();
            assert_eq!(h.state().project, *undone, "{step} undone");
            let heard = heard_settled(h.state_mut(), &mut engine);
            let expected = if step.starts_with("Remove") {
                heard_in_turn(&[&sent])
            } else {
                base.clone()
            };
            assert!(
                same_sound(&heard, &expected),
                "the engine plays {step} undone"
            );
        }
    }

    #[test]
    fn removing_a_return_moves_the_next_ones_send_line_up_in_the_engine() {
        use synth_core::mix::ExtraReturn;
        // Reverb 2 and Delay 2, Track 1 sending to Delay 2 by a line held at −12 dB. Once
        // Reverb 2 goes, the engine plays the line on the slot Delay 2 moves into.
        let (mut app, mut engine) = mixing_app();
        let mut returns = *app.project.returns();
        let mut delay = returns.delay;
        delay.params.time = DelayTime::Ms(120.0);
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(returns.add(ExtraReturn::Delay(delay)));
        assert!(app.project.set_returns(returns));
        assert!(app.project.set_point(0, Param::Send(3), 0, -12.0));
        app.project_replaced();
        finish_bakes(&mut app);
        let mut h = mixer_window(app);
        h.get_by_role_and_label(Role::Button, "Remove Reverb 2")
            .click();
        h.run();
        let removed = h.state().project.clone();
        let line = removed.tracks()[0].automation().line(Param::Send(2));
        assert_eq!(line.value(0.0), Some(-12.0));
        let heard = heard_settled(h.state_mut(), &mut engine);
        assert!(same_sound(&heard, &heard_in_turn(&[&removed])));
    }

    #[test]
    fn the_master_strip_stays_in_sight_beside_strips_that_scroll() {
        let (app, _engine) = mixing_app();
        let h = mixer_window(app);
        let meter =
            |h: &Harness<'_, App>, name: &str| h.get_by_role_and_label(Role::Meter, name).rect();
        // The master's meter ends higher than a track's, over its limiter's reduction.
        let fitting = meter(&h, "Track 1 level");
        let raised = fitting.bottom() - meter(&h, "Master level").bottom();
        drop(h);
        let (mut app, _engine) = mixing_app();
        while app.project.tracks().len() < MAX_TRACKS {
            let name = format!("Track {}", app.project.tracks().len() + 1);
            app.project
                .add_track(Track::new(name, Instrument::init()))
                .unwrap();
        }
        let mut h = mixer_window(app);
        let window = h.ctx.content_rect();
        let master = h.get_by_role_and_label(Role::Slider, "Master gain").rect();
        assert!(window.contains_rect(master), "{master:?} in {window:?}");
        let first = h.get_by_role_and_label(Role::Slider, "Track 1 gain").rect();
        assert!(
            window.contains_rect(first),
            "the first track's in sight too"
        );
        // The last track's strip is past the view, and scrolls to beside the master.
        let last = format!("Track {MAX_TRACKS} gain");
        let hidden = h.get_by_role_and_label(Role::Slider, &last).rect();
        assert!(hidden.left() > master.left(), "{hidden:?}");
        h.get_by_role_and_label(Role::Slider, &last).scroll_to_me();
        h.run();
        let shown = h.get_by_role_and_label(Role::Slider, &last).rect();
        assert!(shown.right() < master.left(), "{shown:?} beside {master:?}");
        // The strips' scroll bar shows under them, taking room of its own: the meters,
        // the master's with them, end that much higher than while every strip fits.
        let bar = eframe::egui::style::ScrollStyle::solid().allocated_width();
        let (track, master) = (meter(&h, "Track 1 level"), meter(&h, "Master level"));
        assert_eq!(track.bottom(), fitting.bottom() - bar, "room for the bar");
        assert_eq!(
            track.bottom() - master.bottom(),
            raised,
            "the faders line up"
        );

        // Too short for the strips: the wheel over the master strip scrolls them all
        // down, the master level with the others in every frame on the way.
        h.set_size(vec2(1440.0, 560.0));
        h.run();
        let level = |h: &Harness<'_, App>| {
            let (track, master) = (meter(h, "Track 1 level"), meter(h, "Master level"));
            assert_eq!(
                track.bottom() - master.bottom(),
                raised,
                "level with the others"
            );
            track.bottom()
        };
        let top = level(&h);
        h.hover_at(h.get_by_label("Master EQ settings").rect().center());
        h.run();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..12 {
            h.step();
            level(&h);
        }
        h.run();
        assert!(level(&h) < top, "scrolled down");
        // A master control scrolled into view from the bottom, as a tour's step or the
        // keyboard's focus asks: all of them go back up.
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        // The wheel's smooth scroll takes more frames than the window's settling allows.
        for _ in 0..12 {
            h.step();
        }
        let bottom = level(&h);
        h.hover_at(pos2(1.0, 1.0));
        h.get_by_label("Master EQ settings").scroll_to_me();
        for _ in 0..4 {
            h.step();
            level(&h);
        }
        assert!(level(&h) > bottom, "scrolled back up");
        let eq = h.get_by_label("Master EQ settings").rect();
        assert!(h.ctx.content_rect().contains_rect(eq), "{eq:?} in sight");
    }

    #[test]
    fn the_add_return_menu_opens_under_its_button_clear_of_the_master_strip() {
        let (app, _engine) = mixing_app();
        let mut h = mixer_window(app);
        let button = h.get_by_role_and_label(Role::Button, "Add return").rect();
        h.get_by_role_and_label(Role::Button, "Add return").click();
        h.run();
        // The EQ's curve sits 8 points inside the master strip's edge.
        let master = h.get_by_label("Master EQ settings").rect().left() - 8.0;
        for item in ["Reverb", "Delay"] {
            let rect = h.get_by_role_and_label(Role::Button, item).rect();
            assert!(rect.top() >= button.bottom(), "{item} under the button");
            assert!(rect.right() < master, "{item} clear of the master strip");
        }
    }

    #[test]
    fn removing_either_of_two_alike_returns_names_the_one_clicked() {
        let (app, _engine) = mixing_app();
        let mut h = mixer_window(app);
        for _ in 0..2 {
            h.get_by_role_and_label(Role::Button, "Add return").click();
            h.run();
            h.get_by_role_and_label(Role::Button, "Reverb").click();
            h.run();
        }
        let two = h.state().project.clone();
        assert_eq!(two.returns().count(), 4);
        for name in ["Reverb 2", "Reverb 3"] {
            h.get_by_role_and_label(Role::Button, &format!("Remove {name}"))
                .click();
            h.run();
            h.get_by_label("Edit").click();
            h.run();
            h.get_by_label(&format!("Undo Remove {name}")).click();
            h.run();
            assert_eq!(h.state().project, two, "{name} back");
        }
    }

    #[test]
    fn every_control_of_the_master_strip_is_heard_and_undone() {
        use Gesture::{Click, Drag};
        let mut controls = vec![
            (
                None,
                Role::Button,
                "Master EQ",
                Click,
                "Switch the master EQ off",
            ),
            (
                None,
                Role::Button,
                "Master compressor",
                Click,
                "Switch the master compressor off",
            ),
            (
                None,
                Role::Slider,
                "Limiter ceiling",
                Drag(0.0, 30.0),
                "Change the limiter ceiling",
            ),
            (
                None,
                Role::Slider,
                "Master gain",
                Drag(0.0, 30.0),
                "Change the master gain",
            ),
        ];
        controls.extend(eq_settings("Master EQ settings", "Change master EQ"));
        let step = "Change master compressor";
        controls.extend(compressor_settings("Master compressor settings", step));
        works_and_undoes(&controls);
    }

    #[test]
    fn the_delay_time_set_in_ms_is_heard_and_undone() {
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        let in_notes = h.state().project.clone();
        h.get_by_label("Delay time in ms").click();
        h.run();
        // A dotted sixteenth at 120 BPM is 187.5 ms.
        let time = |h: &Harness<'_, App>| h.state().project.returns().delay.params.time;
        assert_eq!(
            time(&h),
            DelayTime::Ms(188.0),
            "the echo stays where it was"
        );
        let in_ms = h.state().project.clone();
        let field = h
            .get_by_role_and_label(Role::SpinButton, "Delay time")
            .rect();
        drag(&mut h, field.center(), field.center() + vec2(40.0, 0.0));
        let DelayTime::Ms(ms) = time(&h) else {
            panic!("a time in ms")
        };
        assert!(ms > 188.0, "{ms} ms");
        let project = h.state().project.clone();
        let heard = heard_settled(h.state_mut(), &mut engine);
        assert!(same_sound(&heard, &heard_in_turn(&[&project])));
        for undone in [in_ms, in_notes] {
            h.get_by_label("Edit").click();
            h.run();
            h.get_by_label("Undo Change the delay").click();
            h.run();
            assert_eq!(h.state().project, undone);
        }
    }

    #[test]
    fn the_mixers_meters_show_each_strips_level_its_gain_reduction_and_clips() {
        use egui_kittest::kittest::NodeT;
        let (mut app, mut engine) = mixing_app();
        // Track 2 far up, so it clips.
        app.project.track_mut(1).unwrap().gain_db = 12.0;
        app.send_mix();
        let mut h = mixer_window(app);
        let meter = |h: &Harness<'_, App>, name: &str| {
            let node = h.get_by_role_and_label(Role::Meter, name);
            node.accesskit_node().numeric_value().unwrap()
        };
        let levels = [
            "Track 1 level",
            "Track 2 level",
            "Reverb level",
            "Delay level",
            "Master level",
        ];
        let reductions = [
            "Track 1 gain reduction",
            "Master gain reduction",
            "Limiter gain reduction",
        ];
        for name in levels {
            assert_eq!(meter(&h, name), -60.0, "{name} before playing");
        }
        for name in reductions {
            assert_eq!(meter(&h, name), 0.0, "{name} before playing");
        }
        h.state_mut().audio.as_mut().unwrap().play();
        // Past the delay's first echo.
        for _ in 0..6 {
            render(&mut engine, 2_400);
            h.run();
        }
        for name in levels {
            assert!(meter(&h, name) > -40.0, "{name}: {}", meter(&h, name));
        }
        for name in reductions {
            assert!(meter(&h, name) < -1.0, "{name}: {}", meter(&h, name));
        }
        let clip = |h: &Harness<'_, App>, name: &str| {
            let node = h.get_by_role_and_label(Role::Button, name);
            node.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
        };
        assert!(clip(&h, "Track 2 clip"));
        assert!(!clip(&h, "Track 1 clip"));
        // The light stays on once the level falls, until clicked.
        h.state_mut().audio.as_mut().unwrap().stop();
        for _ in 0..4 {
            render(&mut engine, 4_800);
            h.run();
        }
        assert!(clip(&h, "Track 2 clip"));
        h.get_by_label("Track 2 clip").click();
        h.run();
        assert!(!clip(&h, "Track 2 clip"));
    }

    #[test]
    fn the_mixer_shows_the_spectrum_of_the_strip_whose_eq_is_shown_while_in_sight() {
        use synth_core::engine::Tap;
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        let tap = |h: &Harness<'_, App>| h.state().audio.as_ref().unwrap().tap();
        let play = |h: &mut Harness<'_, App>, engine: &mut Engine| {
            for _ in 0..4 {
                render(engine, 2_400);
                h.run();
            }
        };
        assert_eq!(tap(&h), Some(Tap::Track(0)), "the selected track's");
        h.state_mut().audio.as_mut().unwrap().play();
        play(&mut h, &mut engine);
        // A strip's EQ settings open, its own.
        h.get_by_label("Master EQ settings").click();
        h.run();
        assert_eq!(tap(&h), Some(Tap::Master));
        play(&mut h, &mut engine);
        h.get_by_label("Master EQ settings").click();
        h.run();
        h.get_by_label("Track 2 EQ settings").click();
        h.run();
        assert_eq!(tap(&h), Some(Tap::Track(1)));
        play(&mut h, &mut engine);
        // Out of sight, none.
        h.state_mut().dock = DockState::new(vec![Tab::Arrange]);
        h.run();
        assert_eq!(tap(&h), None);
    }

    /// The loudest sample waiting in a spectrum queue, which it empties; 0 without one.
    fn loudest_tapped(queue: Option<&mut rtrb::Consumer<f32>>) -> f32 {
        let mut loudest = 0.0_f32;
        if let Some(queue) = queue {
            while let Ok(s) = queue.pop() {
                loudest = loudest.max(s.abs());
            }
        }
        loudest
    }

    #[test]
    fn a_new_tap_takes_nothing_the_engine_sent_before_it_took_the_tap() {
        use synth_core::engine::Tap;
        let (mut app, mut engine) = mixing_app();
        let audio = app.audio.as_mut().unwrap();
        audio.set_tap(Some(Tap::Track(0)));
        audio.play();
        render(&mut engine, 2_400);
        loudest_tapped(audio.spectrum());
        render(&mut engine, 2_400);
        assert!(loudest_tapped(audio.spectrum()) > 0.01, "track 0 sounds");
        // Track 0's sound waits in the queue as another tap goes, as from a buffer the
        // engine began with the old tap; place 5 holds no track, so it is silent.
        render(&mut engine, 2_400);
        audio.set_tap(Some(Tap::Track(5)));
        assert_eq!(loudest_tapped(audio.spectrum()), 0.0, "not taken yet");
        render(&mut engine, 2_400);
        assert_eq!(loudest_tapped(audio.spectrum()), 0.0, "taken");
        render(&mut engine, 2_400);
        let audio = app.audio.as_mut().unwrap();
        assert!(audio.spectrum().is_some_and(|q| q.slots() == 2_400));
    }

    #[test]
    fn the_tap_follows_its_track_as_the_engine_does_so_one_sent_again_reaches_it() {
        use synth_core::engine::Tap;
        let (mut app, mut engine) = mixing_app();
        let mut moved = app.project.clone();
        assert!(moved.move_track(0, 1));
        let mut removed = moved.clone();
        removed.remove_track(1).unwrap();
        let [moved, removed] = [moved, removed].map(|p| Arc::new(p.compile(48_000.0)));
        let audio = app.audio.as_mut().unwrap();
        audio.set_tap(Some(Tap::Track(0)));
        assert!(audio.move_track(0, 1, moved));
        assert_eq!(audio.tap(), Some(Tap::Track(1)), "moved with its track");
        render(&mut engine, 32);
        // Its track gone, the engine's tap is off, so tapping place 1 again is sent.
        assert!(audio.remove_track(1, removed));
        render(&mut engine, 32);
        audio.set_tap(Some(Tap::Track(1)));
        render(&mut engine, 32);
        loudest_tapped(audio.spectrum());
        render(&mut engine, 32);
        assert_eq!(audio.spectrum().map(|q| q.slots()), Some(32));
    }

    #[test]
    fn the_mixers_spectrum_follows_its_track_as_it_moves_and_forgets_it_once_it_goes() {
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        h.state_mut().audio.as_mut().unwrap().play();
        for _ in 0..4 {
            render(&mut engine, 2_400);
            h.run();
        }
        assert!(h.state().mixer.spectrum_shown());
        // The selected track, tapped, moves and comes back: its spectrum stays.
        for (from, to) in [(0, 1), (1, 0)] {
            let app = h.state_mut();
            assert!(app.project.move_track(from, to));
            app.selected = to;
            app.move_track(from, to);
            h.step();
            assert!(h.state().mixer.spectrum_shown(), "moved to {to}");
        }
        // Track 1's EQ settings open, then a step moves it: they close, as the popup is
        // named by its place, which now holds Track 2, and the selection, which goes with
        // Track 1, is shown instead.
        use synth_core::engine::Tap;
        let app = h.state_mut();
        assert!(app.project.move_track(0, 1));
        app.selected = 1;
        app.move_track(0, 1);
        h.run();
        let tap = |h: &Harness<'_, App>| h.state().audio.as_ref().unwrap().tap();
        for (step, key, place) in [("undo", Key::Z, 0), ("redo", Key::Y, 1)] {
            h.get_by_label("Track 1 EQ settings").click();
            h.run();
            assert_eq!(tap(&h), Some(Tap::Track(1 - place)), "before {step}");
            h.key_press_modifiers(Modifiers::COMMAND, key);
            h.run();
            assert_eq!(h.state().project.tracks()[place].name, "Track 1");
            assert_eq!(tap(&h), Some(Tap::Track(place)), "{step}");
        }
        // Back where it began, sounding.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        for _ in 0..2 {
            render(&mut engine, 2_400);
            h.run();
        }
        assert!(h.state().mixer.spectrum_shown());
        // It goes: the track now selected in its place doesn't show its sound.
        let app = h.state_mut();
        app.project.remove_track(0).unwrap();
        app.remove_track(0);
        assert_eq!(h.state().selected, 0);
        h.step();
        assert!(!h.state().mixer.spectrum_shown(), "removed");
    }

    #[test]
    fn a_new_output_forgets_the_old_ones_spectrum_and_taps_its_own() {
        use synth_core::engine::Tap;
        let (app, mut engine) = mixing_app();
        let mut h = mixer_window(app);
        h.state_mut().audio.as_mut().unwrap().play();
        for _ in 0..4 {
            render(&mut engine, 2_400);
            h.run();
        }
        assert!(h.state().mixer.spectrum_shown());
        // Back at the start, so the new output plays the notes from their starts.
        let audio = h.state_mut().audio.as_mut().unwrap();
        audio.stop();
        audio.seek(0);
        render(&mut engine, 32);
        h.state_mut().restart_audio();
        assert!(!h.state().mixer.spectrum_shown(), "forgotten");
        let mut engine = last_engine();
        h.state_mut().audio.as_mut().unwrap().play();
        for _ in 0..4 {
            render(&mut engine, 2_400);
            h.run();
        }
        let audio = h.state().audio.as_ref().unwrap();
        assert_eq!(audio.tap(), Some(Tap::Track(0)));
        assert!(h.state().mixer.spectrum_shown(), "the new output's");
    }

    /// The Mixer's strip of the track named `name`: the track list names it too, and the
    /// strip is to its right.
    fn strip_header(h: &Harness<'_, App>, name: &str) -> eframe::egui::Rect {
        h.get_all_by_role_and_label(Role::Button, name)
            .map(|node| node.rect())
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("a strip")
    }

    #[test]
    fn a_strip_whose_track_name_is_cleared_is_named_for_its_place() {
        let (mut app, _engine) = mixing_app();
        app.project.track_mut(1).unwrap().name = String::new();
        let h = mixer_window(app);
        // Its header and its controls take the stand-in, so every one keeps a name.
        strip_header(&h, "Track 2");
        h.get_by_label("Track 2 EQ settings");
        h.get_by_label("Track 2 mute");
    }

    #[test]
    fn clicking_a_strip_selects_its_track_everywhere_without_an_undo_step() {
        let (app, _engine) = mixing_app();
        let mut h = mixer_window(app);
        let strip = strip_header(&h, "Track 2");
        h.hover_at(strip.center());
        h.step();
        h.drag_at(strip.center());
        h.step();
        h.drop_at(strip.center());
        h.run();
        assert_eq!(h.state().selected, 1);
        assert_eq!(h.state().history.undo_name(), None);
    }

    #[test]
    fn while_an_instrument_file_dialog_waits_nothing_selects_another_track() {
        let (app, _engine) = mixing_app();
        let mut h = mixer_window(app);
        h.state_mut().dock = Layout::Mix.dock();
        h.run();
        let _choice = h.state_mut().editor.hold_open_dialog();
        h.run();
        // The mix stays live.
        h.get_all_by_label("Track 2 mute").next().unwrap().click();
        h.run();
        assert!(h.state().project.tracks()[1].mute);
        // The Mixer's strip says why it waits, and stays unselected.
        let strip = strip_header(&h, "Track 2");
        assert!(explains(&mut h, strip, INSTRUMENT_DIALOG_OPEN));
        h.hover_at(strip.center());
        h.step();
        h.drag_at(strip.center());
        h.step();
        h.drop_at(strip.center());
        h.run();
        assert_eq!(h.state().selected, 0, "the Mixer");
        let lane = in_lane(&h, 1, PPQ / 2);
        click_at(&mut h, lane);
        assert_eq!(h.state().selected, 0, "Arrange");
        // A step could take the selected track away.
        for action in [Action::Undo, Action::Redo] {
            assert_eq!(h.state().availability(action), Err(INSTRUMENT_DIALOG_OPEN));
        }
    }

    #[test]
    fn view_layout_mix_puts_the_mixer_above_arrange_and_the_view_menu_hides_it() {
        let mut h = window(no_audio());
        assert!(
            h.query_by_label("Track 1 EQ").is_none(),
            "behind the Piano roll in Compose"
        );
        h.get_by_label("View").click();
        h.run();
        h.get_by_label("Layout").click();
        h.run();
        h.get_by_label("Mix").click();
        h.run();
        assert_eq!(panes(h.state()), panes_of(Layout::Mix));
        let mixer = h.get_by_role_and_label(Role::Button, "Track 1 EQ").rect();
        let arrange = h.get_by_role_and_label(Role::Button, "Arrange").rect();
        assert!(mixer.bottom() < arrange.top(), "the Mixer above Arrange");
        view_menu(&mut h, Role::CheckBox, "Mixer");
        assert!(!dock::is_open(&h.state().dock, Tab::Mixer));
        assert!(h.query_by_label("Track 1 EQ").is_none());
        view_menu(&mut h, Role::CheckBox, "Mixer");
        assert!(dock::is_open(&h.state().dock, Tab::Mixer));
    }

    /// Rests the pointer on `rect`, long enough for a tooltip to show, coming from
    /// elsewhere as [`actions::rest_on`] does.
    fn rest_at(h: &mut Harness<'_, App>, rect: eframe::egui::Rect) {
        h.hover_at(Pos2::ZERO);
        h.step();
        h.hover_at(rect.center());
        h.run_steps(40);
    }

    /// Whether resting on `rect` shows a tooltip titled `title`.
    fn explains(h: &mut Harness<'_, App>, rect: eframe::egui::Rect, title: &str) -> bool {
        let before = h.query_all_by_label(title).count();
        rest_at(h, rect);
        h.query_all_by_label(title).count() > before
    }

    #[test]
    fn the_master_strips_rows_line_up_with_the_tracks() {
        let (app, _engine) = mixing_app();
        let h = mixer_window(app);
        let top = |name| h.get_by_role_and_label(Role::Button, name).rect().top();
        assert_eq!(top("Master EQ"), top("Track 1 EQ"));
        assert_eq!(top("Master compressor"), top("Track 1 compressor"));
    }

    #[test]
    fn every_mixer_control_and_meter_is_named_and_every_control_explained() {
        let (app, _engine) = mixing_app();
        let mut h = mixer_window(app);
        let header = strip_header(&h, "Track 1");
        assert!(explains(&mut h, header, "Track 1"));
        // Each control's role and name, and the title of its tooltip.
        let controls = [
            (Role::Button, "Track 1 rotary speaker", "Rotary"),
            (Role::RadioButton, "Track 1 rotary speaker slow", "Slow"),
            (Role::RadioButton, "Track 1 rotary speaker fast", "Fast"),
            (Role::Button, "Track 1 EQ", "EQ"),
            (Role::Button, "Track 1 EQ settings", "EQ settings"),
            (Role::Button, "Track 1 compressor", "Compressor"),
            (
                Role::Button,
                "Track 1 compressor settings",
                "Compressor settings",
            ),
            (Role::Slider, "Track 1 reverb send", "Reverb"),
            (Role::Slider, "Track 1 delay send", "Delay"),
            (Role::Slider, "Track 1 pan", "Pan"),
            (Role::Button, "Track 1 mute", "Mute"),
            (Role::Button, "Track 1 solo", "Solo"),
            (Role::Slider, "Track 1 gain", "Gain"),
            (Role::Button, "Track 1 clip", "Clip"),
            (Role::Slider, "Reverb size", "Size"),
            (Role::Slider, "Reverb decay", "Decay"),
            (Role::Slider, "Reverb damping", "Damping"),
            (Role::Slider, "Reverb pre-delay", "Pre-delay"),
            (Role::Slider, "Reverb width", "Width"),
            (Role::Slider, "Reverb level", "Level"),
            (Role::RadioButton, "Delay time as a note value", "Note"),
            (Role::RadioButton, "Delay time in ms", "ms"),
            (Role::ComboBox, "Delay time", "Time"),
            (Role::Slider, "Delay feedback", "Feedback"),
            (Role::Slider, "Delay high cut", "High cut"),
            (Role::Switch, "Delay ping-pong", "Ping-pong"),
            (Role::Slider, "Delay level", "Level"),
            (Role::Button, "Add return", "Add return"),
            (Role::Button, "Master EQ", "EQ"),
            (Role::Button, "Master compressor", "Compressor"),
            (Role::Slider, "Limiter ceiling", "Ceiling"),
            (Role::Slider, "Master gain", "Gain"),
            (Role::Button, "Master clip", "Clip"),
        ];
        for (role, name, title) in controls {
            let rect = h.get_by_role_and_label(role, name).rect();
            assert!(explains(&mut h, rect, title), "{name} has a tooltip");
        }
        let eq = [
            "Low cut frequency",
            "Low shelf frequency",
            "Low shelf gain",
            "Peak frequency",
            "Peak gain",
            "Peak Q",
            "High shelf frequency",
            "High shelf gain",
        ];
        let compressor = [
            "Threshold",
            "Ratio",
            "Knee",
            "Attack",
            "Release",
            "Make-up gain",
        ];
        h.get_by_label("Track 1 EQ settings").click();
        h.run();
        let low_cut = h.get_by_role_and_label(Role::CheckBox, "Low cut").rect();
        assert!(
            explains(&mut h, low_cut, "Low cut"),
            "Low cut has a tooltip"
        );
        for (popup, names) in [
            ("Track 1 EQ settings", &eq[..]),
            ("Track 1 compressor settings", &compressor[..]),
        ] {
            if h.query_by_role_and_label(Role::Slider, names[0]).is_none() {
                // The open popup may cover the button: Escape closes it first.
                h.key_press(Key::Escape);
                h.run();
                h.get_by_label(popup).click();
                h.run();
            }
            for name in names {
                // Each is named by its caption, which its tooltip repeats.
                let rect = h.get_by_role_and_label(Role::Slider, name).rect();
                assert!(explains(&mut h, rect, name), "{name} has a tooltip");
            }
        }
        for name in [
            "Track 1 level",
            "Track 1 gain reduction",
            "Reverb level",
            "Delay level",
            "Master level",
            "Master gain reduction",
            "Limiter gain reduction",
        ] {
            h.get_by_role_and_label(Role::Meter, name);
        }
    }

    /// An edit in the Sound view, for [`sound_edits_are_heard_and_undone`]: its name, how
    /// the test makes it, the undo step it makes, and whether it changes the sound (a split
    /// doesn't: both halves keep the zone's sound).
    struct SoundEdit {
        name: &'static str,
        make: Edit,
        step: &'static str,
        heard: bool,
    }

    /// An edit that changes the sound.
    fn audible(
        name: &'static str,
        step: &'static str,
        make: impl Fn(&mut Harness<'_, App>) + 'static,
    ) -> SoundEdit {
        SoundEdit {
            name,
            make: Box::new(make),
            step,
            heard: true,
        }
    }

    /// A split, which leaves the sound as it was.
    fn split(
        name: &'static str,
        step: &'static str,
        make: impl Fn(&mut Harness<'_, App>) + 'static,
    ) -> SoundEdit {
        SoundEdit {
            heard: false,
            ..audible(name, step, make)
        }
    }

    /// Makes each of `edits` in the Sound view of a song of `notes` played by `inst`, each
    /// on an output of its own: the edit changes the song and, unless it is a split, what
    /// the engine plays, which is what an output given the whole song plays; and one
    /// Edit → Undo, named for the edit, takes it back, in the song and in the engine.
    fn sound_edits_are_heard_and_undone(inst: Instrument, notes: &[Note], edits: Vec<SoundEdit>) {
        let mut before = Project::default();
        let track = before.track_mut(0).unwrap();
        track.instrument = Arc::new(inst);
        for &note in notes {
            track.add_note(note);
        }
        let base = heard_in_turn(&[&before]);
        for edit in edits {
            let name = edit.name;
            let mut app = offline_app(None);
            let mut engine = last_engine();
            app.project = before.clone();
            app.project_replaced();
            finish_bakes(&mut app);
            let mut h = sound_window_of(app);
            (edit.make)(&mut h);
            h.run();
            let edited = h.state().project.clone();
            assert_ne!(edited, before, "{name} changes the song");
            let heard = heard_settled(h.state_mut(), &mut engine);
            let changed = !same_sound(&heard, &base);
            assert_eq!(changed, edit.heard, "{name} changes the sound: {changed}");
            assert!(
                same_sound(&heard, &heard_in_turn(&[&edited])),
                "the engine gets what {name} changed"
            );
            h.get_by_label("Edit").click();
            h.run();
            h.get_by_label(&format!("Undo {}", edit.step)).click();
            h.run();
            assert_eq!(h.state().project, before, "{name} undone");
            let heard = heard_settled(h.state_mut(), &mut engine);
            assert!(
                same_sound(&heard, &heard_in_turn(&[&edited, &before])),
                "the engine plays {name} undone"
            );
        }
    }

    /// Clicks the control of `role` named `name`.
    fn click_control(role: Role, name: &'static str) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            h.get_by_role_and_label(role, name).click();
            h.run();
        }
    }

    /// Clicks the control of `role` named `name`, then the entry `item` of its menu.
    fn choose_in(
        role: Role,
        name: &'static str,
        item: &'static str,
    ) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            h.get_by_role_and_label(role, name).click();
            h.run();
            h.get_by_label(item).click();
            h.run();
        }
    }

    /// Scrolls to the control of `role` named `name`, then drags it by `(dx, dy)` from its
    /// middle.
    fn drag_control(
        role: Role,
        name: &'static str,
        (dx, dy): (f32, f32),
    ) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            h.get_by_role_and_label(role, name).scroll_to_me();
            h.run();
            let centre = h.get_by_role_and_label(role, name).rect().center();
            drag(h, centre, centre + vec2(dx, dy));
        }
    }

    /// Scrolls to the field of `role` named `name`, clicks it, types `text` into it and
    /// presses Enter.
    fn type_into(
        role: Role,
        name: &'static str,
        text: &'static str,
    ) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            h.get_by_role_and_label(role, name).scroll_to_me();
            h.run();
            h.get_by_role_and_label(role, name).click();
            h.run();
            h.get_by_role_and_label(role, name).type_text(text);
            h.run();
            h.key_press(Key::Enter);
            h.run();
        }
    }

    /// Scrolls to the curve editor labelled `label`, then drags it from the curve's point
    /// `from` to `to`.
    fn drag_curve(
        label: &'static str,
        from: (f32, f32),
        to: (f32, f32),
    ) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            h.get_by_role_and_label(Role::Canvas, label).scroll_to_me();
            h.run();
            let (a, b) = (
                screen_pos(&h.ctx, label, from),
                screen_pos(&h.ctx, label, to),
            );
            drag(h, a, b);
        }
    }

    /// A place on screen, worked out from the window as it is.
    type Aim = fn(&Harness<'_, App>) -> Pos2;

    /// Drags from `from` to `to`.
    fn drag_between(from: Aim, to: Aim) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            let (a, b) = (from(h), to(h));
            drag(h, a, b);
        }
    }

    fn double_click_on(at: Aim) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            let pos = at(h);
            double_click_at(h, pos);
        }
    }

    /// Right-clicks `at`, then clicks the entry `item` of the menu it opens.
    fn menu_at(at: Aim, item: &'static str) -> impl Fn(&mut Harness<'_, App>) {
        move |h: &mut Harness<'_, App>| {
            let pos = at(h);
            h.hover_at(pos);
            h.run();
            for pressed in [true, false] {
                h.input_mut().events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            h.run();
            h.get_by_label(item).click();
            h.run();
        }
    }

    /// The first zone's sound of the first track, which the Sound view shows.
    fn shown_sound<'h>(h: &'h Harness<'_, App>) -> &'h Sound {
        &h.state().project.tracks()[0].instrument.zones()[0].sound
    }

    /// Where ratio `ratio` at gain `gain` is on the Partials plot.
    fn on_partials(h: &Harness<'_, App>, ratio: f32, gain: f32) -> Pos2 {
        let plot = h.get_by_role_and_label(Role::Canvas, "Partials").rect();
        partials_editor::plot_pos(plot, shown_sound(h).partials.as_ref(), ratio, gain)
    }

    /// The top of partial `i`'s bar.
    fn partial_top(h: &Harness<'_, App>, i: usize) -> Pos2 {
        let partial = shown_sound(h).partials.as_ref().unwrap().partials()[i];
        on_partials(h, partial.ratio, partial.gain)
    }

    /// Where `hz` at gain `gain` is on the Noise plot.
    fn on_noise(h: &Harness<'_, App>, hz: f32, gain: f32) -> Pos2 {
        let plot = h.get_by_role_and_label(Role::Canvas, "Noise bands").rect();
        noise_bands::plot_pos(plot, hz, gain)
    }

    /// Noise band `i`'s handle.
    fn band_handle(h: &Harness<'_, App>, i: usize) -> Pos2 {
        let band = &shown_sound(h).noise.as_ref().unwrap().bands()[i];
        on_noise(h, band.filter.cutoff_hz, band.gain)
    }

    /// The zone map's keys, and its area.
    fn zone_map_axis(h: &Harness<'_, App>) -> (KeyAxis, eframe::egui::Rect) {
        let area = h.get_by_role_and_label(Role::Canvas, "Zone map").rect();
        let inst = &h.state().project.tracks()[0].instrument;
        (KeyAxis::new(inst, area.left(), area.right()), area)
    }

    /// Where key `key` starts on the zone map, at velocity `v`.
    fn key_edge(h: &Harness<'_, App>, key: u8, v: f32) -> Pos2 {
        let (axis, area) = zone_map_axis(h);
        pos2(axis.x(key), velocity_y(area, v))
    }

    /// The middle of key `key` on the zone map, at velocity `v`.
    fn key_middle(h: &Harness<'_, App>, key: u8, v: f32) -> Pos2 {
        let (axis, area) = zone_map_axis(h);
        pos2(axis.centre(key), velocity_y(area, v))
    }

    /// Two notes on either side of the middle key, the second starting halfway through
    /// the first.
    const TWO_NOTES: [Note; 2] = [
        Note {
            start: 0,
            len: PPQ,
            key: 52,
            vel: NEW_NOTE_VEL,
        },
        Note {
            start: PPQ / 2,
            len: PPQ / 2,
            key: 76,
            vel: NEW_NOTE_VEL,
        },
    ];

    #[test]
    fn switching_partials_noise_and_the_tone_filter_on_is_heard_and_undone() {
        let on = |name| click_control(Role::Switch, name);
        sound_edits_are_heard_and_undone(
            Instrument::init(),
            &TWO_NOTES,
            vec![
                audible("Partials on", "Add partials", on("Partials")),
                audible("Noise on", "Add noise", on("Noise")),
                audible(
                    "Tone filter on",
                    "Switch the tone filter on",
                    on("Tone filter"),
                ),
            ],
        );
    }

    /// Init with two partials, an octave up falling to a second stage 6 dB down and
    /// beating 3 times a second, and a twelfth up, and two noise bands, a band-pass at
    /// 2 kHz and a high-pass at 6 kHz.
    fn with_partials_and_noise() -> Instrument {
        let mut inst = Instrument::init();
        let sound = &mut inst.zone_mut(0).unwrap().sound;
        let mut partials = partials_editor::default_partials();
        let octave = Partial {
            knee: Some(6.0),
            decay2: Some(4.0),
            beat: Some(Beat {
                hz: 3.0,
                depth: 0.5,
                decay: 2.0,
                phase: 0.0,
            }),
            ..partials.partials()[0]
        };
        partials.set(0, octave).unwrap();
        let twelfth = Partial {
            ratio: 3.0,
            gain: 0.125,
            attack: 0.0,
            decay: 1.0,
            knee: None,
            decay2: None,
            beat: None,
        };
        partials.push(twelfth).unwrap();
        sound.partials = Some(partials);
        let mut noise = noise_bands::default_noise();
        let filter = NoiseFilter {
            mode: FilterMode::HighPass,
            cutoff_hz: 6_000.0,
            q: 1.0,
        };
        noise.push_band(NoiseBand::new(filter, 0.5)).unwrap();
        sound.noise = Some(noise);
        inst
    }

    #[test]
    fn partials_and_noise_bands_are_heard_and_undone() {
        let field = |name| type_into(Role::SpinButton, name, "0.25");
        sound_edits_are_heard_and_undone(
            with_partials_and_noise(),
            &TWO_NOTES,
            vec![
                audible(
                    "A double-click on the partials",
                    "Add partial",
                    double_click_on(|h| on_partials(h, 5.0, 0.1)),
                ),
                audible(
                    "Dragging a partial",
                    "Edit partial",
                    drag_between(|h| partial_top(h, 0), |h| on_partials(h, 2.5, 0.5)),
                ),
                audible(
                    "Partial ratio",
                    "Edit partial",
                    type_into(Role::SpinButton, "Partial ratio", "2.5"),
                ),
                audible(
                    "Partial level",
                    "Edit partial",
                    type_into(Role::SpinButton, "Partial level", "-6"),
                ),
                audible("Partial attack", "Edit partial", field("Partial attack")),
                audible("Partial decay", "Edit partial", field("Partial decay")),
                audible("Partial knee", "Edit partial", field("Partial knee")),
                audible("Partial decay 2", "Edit partial", field("Partial decay 2")),
                audible("Partial beat", "Edit partial", field("Partial beat")),
                audible(
                    "Partial beat level",
                    "Edit partial",
                    type_into(Role::SpinButton, "Partial beat level", "-20"),
                ),
                audible(
                    "Partial beat decay",
                    "Edit partial",
                    field("Partial beat decay"),
                ),
                audible(
                    "Partial beat phase",
                    "Edit partial",
                    type_into(Role::SpinButton, "Partial beat phase", "90"),
                ),
                audible(
                    "Deleting a partial",
                    "Delete partial",
                    menu_at(|h| partial_top(h, 1), "Delete partial"),
                ),
                audible(
                    "Partials level",
                    "Edit partials level",
                    drag_curve("Partials level envelope", (0.1, 1.0), (0.1, 0.5)),
                ),
                audible(
                    "Partials off",
                    "Remove partials",
                    click_control(Role::Switch, "Partials"),
                ),
                audible(
                    "A double-click on the noise",
                    "Add noise band",
                    double_click_on(|h| on_noise(h, 300.0, 0.3)),
                ),
                audible(
                    "Dragging a noise band",
                    "Edit noise band",
                    drag_between(|h| band_handle(h, 0), |h| on_noise(h, 800.0, 0.3)),
                ),
                audible(
                    "A noise band's filter",
                    "Edit noise band",
                    menu_at(|h| band_handle(h, 1), "Band-pass"),
                ),
                audible(
                    "Deleting a noise band",
                    "Delete noise band",
                    menu_at(|h| band_handle(h, 1), "Delete band"),
                ),
                audible(
                    "Noise level",
                    "Edit noise level",
                    drag_curve("Noise level envelope", (0.1, 0.3), (0.1, 0.9)),
                ),
                audible(
                    "Noise off",
                    "Remove noise",
                    click_control(Role::Switch, "Noise"),
                ),
            ],
        );
    }

    #[test]
    fn one_turn_of_the_wheel_on_a_noise_band_is_one_undo_step() {
        let mut app = no_audio();
        app.project.track_mut(0).unwrap().instrument = Arc::new(with_partials_and_noise());
        app.project_replaced();
        finish_bakes(&mut app);
        let mut h = sound_window_of(app);
        let before = h.state().project.clone();
        let pos = band_handle(&h, 0);
        h.hover_at(pos);
        h.run();
        // Smooth scrolling spreads the turn over many frames, until it settles.
        for _ in 0..3 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, 100.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            });
        }
        h.run_steps(60);
        let q = |h: &Harness<'_, App>| shown_sound(h).noise.as_ref().unwrap().bands()[0].filter.q;
        assert!(q(&h) > 2.0, "the turn raised Q to {}", q(&h));
        assert_eq!(h.state().history.undo_name(), Some("Edit noise band"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(q(&h), 1.0, "one Undo takes the whole turn back");
        assert_eq!(h.state().project, before);
        assert_eq!(h.state().history.undo_name(), None, "in one step");
    }

    /// Init through a low-pass tone filter with its envelope on, as two unison copies
    /// detuned and spread apart.
    fn filtered_and_doubled() -> Instrument {
        let mut inst = Instrument::init();
        let fall = Curve::new(
            vec![Point::new(0.0, 1.0), Point::new(0.5, 0.0)],
            vec![Interp::Linear],
        )
        .unwrap();
        inst.filter = Some(ToneFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 2_000.0,
            resonance: 0.2,
            key_track: 0.5,
            velocity_octaves: 0.0,
            envelope: Some((Envelope::new(fall, None).unwrap(), 2.0)),
        });
        inst.voice.unison = 2;
        inst.voice.detune_cents = 10.0;
        inst.voice.spread = 0.5;
        inst
    }

    #[test]
    fn every_instrument_setting_is_heard_and_undone() {
        let up = |name, step| audible(name, step, drag_control(Role::Slider, name, (0.0, -30.0)));
        let left = |role, name| drag_control(role, name, (-30.0, 0.0));
        sound_edits_are_heard_and_undone(
            filtered_and_doubled(),
            &TWO_NOTES,
            vec![
                audible(
                    "Tone filter off",
                    "Switch the tone filter off",
                    click_control(Role::Switch, "Tone filter"),
                ),
                audible(
                    "Tone filter type",
                    "Change the filter type",
                    choose_in(Role::ComboBox, "Tone filter type", "High-pass"),
                ),
                up("Cutoff", "Change the filter cutoff"),
                up("Resonance", "Change the filter resonance"),
                up("Key track", "Change the filter key tracking"),
                up("Velocity", "Change the filter velocity"),
                audible(
                    "Filter envelope off",
                    "Switch the filter envelope off",
                    click_control(Role::Switch, "Tone filter envelope"),
                ),
                audible(
                    "Filter envelope",
                    "Edit the filter envelope",
                    drag_curve("Filter envelope", (0.5, 0.0), (0.25, 0.0)),
                ),
                up("Env depth", "Change the filter envelope depth"),
                audible(
                    "Unison",
                    "Change unison",
                    click_control(Role::RadioButton, "Unison 3"),
                ),
                up("Detune", "Change detune"),
                up("Spread", "Change stereo spread"),
                up("Key pan", "Change key-to-pan"),
                up("Vel curve", "Change the velocity curve"),
                up("Variation", "Change variation"),
                audible(
                    "Instrument gain",
                    "Change instrument gain",
                    left(Role::Slider, "Instrument gain"),
                ),
                audible(
                    "Instrument gain in dB",
                    "Change instrument gain",
                    left(Role::SpinButton, "Instrument gain in dB"),
                ),
            ],
        );
    }

    #[test]
    fn every_lfo_setting_is_heard_and_undone() {
        let mut inst = filtered_and_doubled();
        inst.voice.lfos[0] = Some(synth_core::lfo::Lfo::default());
        let up = |name, step| audible(name, step, drag_control(Role::Slider, name, (0.0, -30.0)));
        // Below the voice's controls, scrolled to.
        let click_in = |role, name: &'static str, step| {
            let make = move |h: &mut Harness<'_, App>| {
                h.get_by_role_and_label(role, name).scroll_to_me();
                h.run();
                click_control(role, name)(h);
            };
            audible(name, step, make)
        };
        let click = |name, step| click_in(Role::RadioButton, name, step);
        let choose = |name: &'static str, item: &'static str, step| {
            let make = move |h: &mut Harness<'_, App>| {
                h.get_by_role_and_label(Role::ComboBox, name).scroll_to_me();
                h.run();
                choose_in(Role::ComboBox, name, item)(h);
            };
            audible(name, step, make)
        };
        sound_edits_are_heard_and_undone(
            inst,
            &TWO_NOTES,
            vec![
                click_in(Role::Switch, "LFO on", "Switch an LFO off"),
                choose("LFO target", "Volume", "Change an LFO's target"),
                choose("LFO shape", "Square", "Change an LFO's shape"),
                up("LFO rate", "Change an LFO's rate"),
                click("LFO rate as a note value", "Change an LFO's rate"),
                up("LFO depth", "Change an LFO's depth"),
                up("Fade in", "Change an LFO's fade-in"),
                click("LFO follows the beat", "Make an LFO follow the beat"),
            ],
        );
    }

    /// Init swelling in over half a second, played legato.
    fn swelling_legato() -> Instrument {
        let mut inst = Instrument::init();
        let swell = Curve::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(0.5, 1.0),
                Point::new(0.7, 0.0),
            ],
            vec![Interp::Linear; 2],
        )
        .unwrap();
        let sustain = Some(synth_core::envelope::Sustain::Point(1));
        inst.zone_mut(0).unwrap().sound.amp = Envelope::new(swell, sustain).unwrap();
        inst.voice.legato = true;
        inst
    }

    #[test]
    fn legato_glide_and_attack_are_heard_and_undone() {
        let up = |name, step| audible(name, step, drag_control(Role::Slider, name, (0.0, -30.0)));
        sound_edits_are_heard_and_undone(
            swelling_legato(),
            &TWO_NOTES,
            vec![
                audible(
                    "Legato off",
                    "Switch legato off",
                    click_control(Role::Switch, "Legato"),
                ),
                up("Glide", "Change glide"),
                up("Attack", "Change attack"),
            ],
        );
    }

    /// Two zones side by side: Init's sound up to D#4, and above it the same at half the
    /// level, rooted at E4; both through a tone filter that follows the key from the root,
    /// so where the root is is heard.
    fn two_zones() -> Instrument {
        let low = Zone {
            keys: (0, 63),
            ..Zone::everywhere(Sound::init())
        };
        let mut high = Zone {
            keys: (64, 127),
            root: 64,
            ..Zone::everywhere(Sound::init())
        };
        high.sound.tone_gain = 0.5;
        let mut inst = Instrument::from_zones("Two zones", vec![low, high]).unwrap();
        inst.filter = Some(ToneFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 1_000.0,
            resonance: 0.2,
            key_track: 1.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        inst
    }

    #[test]
    fn the_track_a_removal_selects_shows_its_first_zone() {
        let mut app = no_audio();
        app.project.track_mut(0).unwrap().instrument = Arc::new(two_zones());
        app.project
            .add_track(Track::new("Track 2", two_zones()))
            .unwrap();
        app.project_replaced();
        app.dock = DockState::new(vec![Tab::Sound]);
        let mut h = window(app);
        // Track 2 selected, its second zone shown.
        let second_zone_of_track_2 = |h: &mut Harness<'static, App>| {
            h.state_mut().selected = 1;
            h.run();
            let high = key_middle(h, 100, 0.5);
            click_at(h, high);
            assert_eq!(h.state().editor.zone(), 1);
        };
        second_zone_of_track_2(&mut h);
        // Without an audio output, every track is sent again.
        h.get_by_label("Delete track").click();
        h.run();
        assert_eq!(h.state().selected, 0);
        assert_eq!(h.state().editor.zone(), 0, "deleted");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        second_zone_of_track_2(&mut h);
        h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
        h.run();
        assert_eq!(h.state().selected, 0);
        assert_eq!(h.state().editor.zone(), 0, "deleted again by Redo");
    }

    #[test]
    fn every_zone_edit_is_heard_and_undone() {
        // C4 and, halfway through it, D4 in the low zone; F4 in the high one.
        let notes = [
            Note::new(0, PPQ, 60),
            Note::new(PPQ / 2, PPQ / 2, 62),
            Note::new(0, PPQ, 65),
        ];
        let field = |name, text| type_into(Role::TextInput, name, text);
        sound_edits_are_heard_and_undone(
            two_zones(),
            &notes,
            vec![
                split(
                    "Split key",
                    "Split zone at a key",
                    click_control(Role::Button, "Split key"),
                ),
                split(
                    "Split velocity",
                    "Split zone at a velocity",
                    click_control(Role::Button, "Split velocity"),
                ),
                split(
                    "A split from the map",
                    "Split zone at a key",
                    menu_at(|h| key_middle(h, 40, 0.5), "Split at E2"),
                ),
                audible(
                    "Merge",
                    "Merge zones",
                    choose_in(Role::Button, "Merge", "Merge with the zone on the right"),
                ),
                audible(
                    "Dragging a key edge",
                    "Change zone keys",
                    drag_between(|h| key_edge(h, 64, 0.5), |h| key_edge(h, 68, 0.5)),
                ),
                audible(
                    "Dragging a velocity edge",
                    "Change zone velocities",
                    drag_between(|h| key_middle(h, 30, 1.0), |h| key_middle(h, 30, 0.5)),
                ),
                audible("Keys", "Change zone keys", field("Keys", "C-1–C4")),
                audible("Root", "Set root key", field("Root", "C5")),
                audible(
                    "Velocity",
                    "Change zone velocities",
                    field("Velocity", "0–60"),
                ),
                audible(
                    "Fixed pitch",
                    "Switch fixed pitch on",
                    click_control(Role::Switch, "Fixed pitch"),
                ),
                audible(
                    "Choke",
                    "Set choke group",
                    choose_in(Role::ComboBox, "Choke", "1"),
                ),
            ],
        );
    }

    // -----------------------------------------------------------------------------------
    // The Library

    /// The centre of the Library's row or card for the instrument named `name`, scrolled
    /// into view: the recorded instruments above the presets can push them out of sight.
    fn entry_at(h: &mut Harness<'_, App>, name: &str) -> Pos2 {
        h.get_by_role_and_label(Role::Button, name).scroll_to_me();
        h.run();
        h.get_by_role_and_label(Role::Button, name).rect().center()
    }

    /// The built-in instrument named `name`.
    fn built_in(name: &str) -> Instrument {
        let found = presets::built_in().into_iter().find(|p| p.name == name);
        found.expect("a built-in instrument")
    }

    /// What key 48 played on track 0 sounds like for a fifth of a second, after which its
    /// release is left to die away.
    fn note_on_track(app: &mut App, engine: &mut Engine) -> Vec<f32> {
        let audio = app.audio.as_mut().expect("an offline output");
        audio.note_on(0, 48, AUDITION_VELOCITY);
        let heard = render(engine, 9_600);
        let audio = app.audio.as_mut().expect("an offline output");
        audio.note_off(48);
        render(engine, 96_000);
        heard
    }

    /// What [`note_on_track`] hears on a new output whose track 0 plays `inst`.
    fn note_of(inst: &Instrument) -> Vec<f32> {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        app.project.track_mut(0).unwrap().instrument = Arc::new(inst.clone());
        app.send_everything();
        finish_bakes(&mut app);
        note_on_track(&mut app, &mut engine)
    }

    #[test]
    fn a_layout_kept_from_before_the_library_opens_without_it_and_the_view_menu_adds_it() {
        let mut storage = Memory::default();
        let before = DockState::new(vec![Tab::Arrange, Tab::PianoRoll]);
        eframe::set_value(&mut storage, dock::STORAGE_KEY, &before);
        let mut h = window(App::new(no_output, NO_PORTS, Some(&storage), None));
        assert_eq!(panes(h.state()), [vec![Tab::Arrange, Tab::PianoRoll]]);
        view_menu(&mut h, Role::CheckBox, "Library");
        assert_eq!(
            panes(h.state()),
            [vec![Tab::Arrange, Tab::PianoRoll, Tab::Library]]
        );
        h.get_by_label("Search instruments");
    }

    #[test]
    fn pick_from_library_brings_the_library_forward_with_its_search_ready() {
        let mut h = sound_window();
        h.get_by_label("Pick from Library").click();
        h.run();
        assert!(dock::in_sight(&h.state().dock, Tab::Library));
        assert!(h.get_by_label("Search instruments").is_focused());
    }

    #[test]
    fn favourites_survive_a_restart() {
        let mut h = window(no_audio());
        // The Library's list runs past the pane: its Classic synth rows are under the fold.
        h.get_by_label("Favourite Organ").scroll_to_me();
        h.run();
        h.get_by_label("Favourite Organ").click();
        h.run();
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);

        let mut h = window(App::new(no_output, NO_PORTS, Some(&storage), None));
        h.get_by_role_and_label(Role::Button, "Favourites").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Organ");
        assert!(
            h.query_by_role_and_label(Role::Button, "Chip square")
                .is_none(),
            "only the favourite is listed"
        );
    }

    #[test]
    fn double_clicking_an_instrument_gives_the_track_its_own_copy_in_one_step_undo_takes_back() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window(app);
        let before = h.state().project.clone();
        let organ_entry = entry_at(&mut h, "Organ");
        double_click_at(&mut h, organ_entry);
        let organ = built_in("Organ");
        let track = &h.state().project.tracks()[0];
        assert_eq!(*track.instrument, organ);
        assert_eq!(track.instrument.category, Category::Synth);
        // Its own copy: an edit to it leaves the Library's alone.
        let library = h.state_mut().library.read(0).unwrap();
        assert!(!Arc::ptr_eq(
            &h.state().project.tracks()[0].instrument,
            &library
        ));
        assert_eq!(h.state().history.undo_name(), Some("Use Organ"));
        // The click before the double-click tried it: once the preview has ended, the
        // track plays the organ.
        render(&mut engine, 144_000);
        let audio = h.state().audio.as_ref().expect("an offline output");
        assert!(!audio.shared.is_previewing());
        let heard = note_on_track(h.state_mut(), &mut engine);
        assert!(
            same_sound(&heard, &note_of(&organ)),
            "the engine plays the organ"
        );

        h.get_by_label("Edit").click();
        h.run();
        h.get_by_label("Undo Use Organ").click();
        h.run();
        assert_eq!(h.state().project, before);
        let heard = note_on_track(h.state_mut(), &mut engine);
        assert!(
            same_sound(&heard, &note_of(&Instrument::init())),
            "and Init again"
        );
    }

    #[test]
    fn dragging_an_instrument_onto_a_track_gives_that_track_a_copy() {
        let mut h = window_with_tracks(no_audio(), &[&[], &[]]);
        let names = |h: &Harness<'_, App>| -> Vec<String> {
            let tracks = h.state().project.tracks();
            tracks.iter().map(|t| t.instrument.name.clone()).collect()
        };
        // Onto the second track's row in the track list.
        let row = h.get_by_label("Track 2").rect().center();
        let kick = entry_at(&mut h, "Kick");
        drag(&mut h, kick, row);
        assert_eq!(names(&h), ["Init", "Kick"]);
        assert_eq!(h.state().history.undo_name(), Some("Use Kick"));
        // Onto the first track's header in Arrange.
        let headers = h.get_by_label("Track headers").rect();
        let header = pos2(headers.center().x, headers.top() + 10.0);
        let snare = entry_at(&mut h, "Snare");
        drag(&mut h, snare, header);
        assert_eq!(names(&h), ["Snare", "Kick"]);
        h.get_by_label("Edit").click();
        h.run();
        h.get_by_label("Undo Use Snare").click();
        h.run();
        assert_eq!(
            names(&h),
            ["Init", "Kick"],
            "each drop is a step of its own"
        );
        // Onto the first track's lane in Arrange, where its notes are.
        let lanes = h.get_by_role_and_label(Role::Canvas, "Arrange").rect();
        let lane = pos2(lanes.center().x, header.y);
        let hat = entry_at(&mut h, "Hi-hat");
        drag(&mut h, hat, lane);
        assert_eq!(names(&h), ["Hi-hat", "Kick"]);
    }

    #[test]
    fn trying_an_instrument_plays_its_phrase_from_the_preview_slot_and_changes_no_track() {
        let app = offline_app(None);
        let mut engine = last_engine();
        let mut h = window(app);
        let before = h.state().project.clone();
        entry_at(&mut h, "Snare");
        h.get_by_role_and_label(Role::Button, "Snare").click();
        h.run();
        let heard = render(&mut engine, 48_000);
        // The same phrase, alone in an engine's preview slot.
        let entry = h.state().library.find("Snare").unwrap();
        let (snare, phrase) = h.state_mut().library.preview(entry, 48_000.0).unwrap();
        let (mut alone, mut tx, _retired) = Engine::with_queues(48_000.0, Arc::default());
        let baked = Arc::new(InstrumentBaker::new().bake(&snare));
        let preview = [
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: baked,
            },
            Command::Preview(Some(phrase)),
        ];
        for command in preview {
            tx.push(command).unwrap();
        }
        let expected = render(&mut alone, 48_000);
        assert!(heard.iter().any(|&s| s.abs() > 0.01), "it plays");
        assert!(
            same_sound(&heard, &expected),
            "the phrase, from the preview slot"
        );
        assert_eq!(
            h.state().project,
            before,
            "no track's instrument or notes change"
        );
        assert_eq!(h.state().history.undo_name(), None, "nothing to undo");
        // While it plays, its row says so, and Stop stops it.
        h.run();
        h.get_by_role_and_label(Role::Button, "Stop").click();
        h.run();
        render(&mut engine, 48_000);
        let audio = h.state().audio.as_ref().expect("an offline output");
        assert!(!audio.shared.is_previewing());
    }

    /// An offline app whose first track plays the recorded kit, Drums, in a song of 4/4
    /// then 3/4 from bar 2, its bakes in, its dock the Drum grid then the Piano roll, and
    /// no history yet; with the kit and the output's engine.
    fn drums_app() -> (App, Arc<synth_core::instrument::Instrument>, Engine) {
        let mut app = offline_app(None);
        let engine = last_engine();
        let kit = app
            .library
            .read(app.library.find("Drums").unwrap())
            .unwrap();
        app.project.track_mut(0).unwrap().instrument = Arc::clone(&kit);
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert!(app.project.set_time_signature(BAR, three_four));
        app.send_everything();
        finish_bakes(&mut app);
        app.history.clear(&app.project);
        app.dock = DockState::new(vec![Tab::DrumGrid, Tab::PianoRoll]);
        (app, kit, engine)
    }

    #[test]
    fn a_beat_written_in_the_drum_grid_shows_in_the_piano_roll_and_each_hit_undoes() {
        let (mut app, _, mut engine) = drums_app();
        // The Piano roll shows the kit's keys: key 40 at its top edge.
        app.roll.top = 40.0;
        let mut h = window(app);
        // Kick on 1 and 3 and snare on 2 and 4 in the 4/4 bar; kick on 1 and snare on 2
        // and 3 in the 3/4 bar.
        let beat = [
            ("Kick", 1, 1),
            ("Snare", 1, 5),
            ("Kick", 1, 9),
            ("Snare", 1, 13),
            ("Kick", 2, 1),
            ("Snare", 2, 5),
            ("Snare", 2, 9),
        ];
        for (drum, bar, step) in beat {
            h.get_by_label(&format!("{drum}, bar {bar}, step {step}"))
                .click();
            h.run();
            assert_eq!(h.state().history.undo_name(), Some("Add hit"));
        }
        let hits = [
            (0, 36),
            (PPQ, 38),
            (2 * PPQ, 36),
            (3 * PPQ, 38),
            (BAR, 36),
            (BAR + PPQ, 38),
            (BAR + 2 * PPQ, 38),
        ];
        let written = hits.map(|(start, key)| Note {
            start,
            len: PPQ / 4,
            key,
            vel: drum_grid::NORMAL,
        });
        assert_eq!(notes(&h), written);
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(
            heard(app, &mut engine),
            expected,
            "the engine plays the beat"
        );
        // The Piano roll has each hit where it was written: pointed at, it is the note
        // there.
        h.get_by_role_and_label(Role::Button, "Piano roll").click();
        h.run();
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        for (i, note) in written.iter().enumerate() {
            let x = roll.left() + (note.start + note.len / 2) as f32 * 0.1;
            let y = roll.top() + (40.0 - f32::from(note.key) - 0.5) * 14.0;
            h.hover_at(pos2(x, y));
            h.run();
            assert_eq!(h.state().roll.hovered, Some(i), "{note:?}");
        }
        for undone in (0..written.len()).rev() {
            assert_eq!(h.state().history.undo_name(), Some("Add hit"));
            h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
            h.run();
            assert_eq!(notes(&h), written[..undone]);
        }
        assert_eq!(h.state().history.undo_name(), None, "a step each");
        // The kit's last hits ring on past `heard`'s pause.
        render(&mut engine, 96_000);
        let app = h.state_mut();
        let expected = heard_fresh(&app.project);
        assert_eq!(heard(app, &mut engine), expected, "undone, the beat goes");
    }

    #[test]
    fn a_drum_grid_rows_name_plays_its_drum_from_the_preview_slot_and_changes_no_track() {
        let (app, kit, mut engine) = drums_app();
        let mut h = window(app);
        let before = h.state().project.clone();
        h.get_by_role_and_label(Role::Button, "Snare").click();
        h.run();
        let heard = render(&mut engine, 24_000);
        // One snare hit, alone in an engine's preview slot.
        let hit = library::PhraseNote {
            start: 0.0,
            len: library::EIGHTH / 2.0,
            key: 38,
            vel: drum_grid::NORMAL,
        };
        let (mut alone, mut tx, _retired) = Engine::with_queues(48_000.0, Arc::default());
        let preview = [
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: Arc::new(InstrumentBaker::new().bake(&kit)),
            },
            Command::Preview(Some(library::events(&[hit], 48_000.0))),
        ];
        for command in preview {
            tx.push(command).unwrap();
        }
        let expected = render(&mut alone, 24_000);
        assert!(heard.iter().any(|&s| s.abs() > 0.01), "it plays");
        assert!(
            same_sound(&heard, &expected),
            "a snare, from the preview slot"
        );
        assert_eq!(h.state().project, before, "no track changes");
        assert_eq!(h.state().history.undo_name(), None, "nothing to undo");
    }

    #[test]
    fn use_gives_the_selected_track_the_instrument_picked() {
        let mut h = window(no_audio());
        // Classic synth's Bass, named apart from the Bass category for screen readers.
        let bass = "Bass (Classic synth)";
        entry_at(&mut h, bass);
        h.get_by_role_and_label(Role::Button, bass).click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Use on Track 1")
            .click();
        h.run();
        assert_eq!(*h.state().project.tracks()[0].instrument, built_in("Bass"));
        assert_eq!(h.state().history.undo_name(), Some("Use Bass"));
    }

    #[test]
    fn my_instruments_are_the_files_saved_in_the_data_folders_my_instruments() {
        let data = std::env::temp_dir().join(format!("synth-library-{}", std::process::id()));
        let folder = data.join(library::MY_INSTRUMENTS);
        std::fs::create_dir_all(&folder).unwrap();
        let mut warm = built_in("Bass");
        warm.name = "Warm bass".to_owned();
        presets::save(&folder.join("warm.json"), &warm).unwrap();
        std::fs::write(folder.join("broken.json"), "{}").unwrap();
        let app = App::new(no_output, NO_PORTS, None, Some(data.clone()));
        // A file that doesn't open gives no instrument; one that does gives its own.
        let library = &app.library;
        assert!(library.saved(&folder.join("broken.json")).is_none());
        let warm_read = library.saved(&folder.join("warm.json"));
        assert_eq!(warm_read.map(|i| &**i), Some(&warm));
        let mut h = window(app);
        h.get_by_role_and_label(Role::Button, "My instruments");
        let entry = entry_at(&mut h, "Warm bass");
        double_click_at(&mut h, entry);
        assert_eq!(*h.state().project.tracks()[0].instrument, warm);
        std::fs::remove_dir_all(data).unwrap();
    }

    // The start screen (MVP design §2.12).

    /// The control (not its caption) labelled `label` lowest in the window: on the start
    /// screen, where the transport bar has one of the same name too.
    fn on_sheet<'t>(h: &'t Harness<'_, App>, label: &'t str) -> egui_kittest::Node<'t> {
        use egui_kittest::kittest::NodeT;
        (h.get_all_by_label(label))
            .filter(|n| n.accesskit_node().role() != Role::Label)
            .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap_or_else(|| panic!("no {label}"))
    }

    /// The control labelled `label` level with the one labelled `beside`.
    fn level_with<'t>(
        h: &'t Harness<'_, App>,
        label: &'t str,
        beside: &str,
    ) -> egui_kittest::Node<'t> {
        let y = h.get_by_label(beside).rect().center().y;
        (h.get_all_by_label(label))
            .min_by(|a, b| {
                let off = |n: &egui_kittest::Node<'_>| (n.rect().center().y - y).abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap_or_else(|| panic!("no {label}"))
    }

    fn open_start_screen(h: &mut Harness<'_, App>) {
        h.get_by_label("File").click();
        h.run();
        // The File menu's entry, above Arrange's button on the empty song.
        let top = |n: &egui_kittest::Node<'_>| n.rect().top();
        let entry = h
            .get_all_by_label("Start screen")
            .min_by(|a, b| top(a).total_cmp(&top(b)));
        entry.unwrap().click();
        h.run();
        assert!(h.state().start.is_open());
    }

    #[test]
    fn each_template_opens_with_its_tracks_and_instruments_in_the_songs_settings() {
        use Category::{Bass, Drums, Guitars, Keys, Mine, Strings, Woodwinds};
        // Each template's tracks: name, instrument and its category.
        type Tracks = &'static [(&'static str, &'static str, Category)];
        let templates: [(&str, Tracks); 5] = [
            ("Empty", &[("Track 1", "Init", Mine)]),
            ("Piano solo", &[("Piano", "Grand piano", Keys)]),
            (
                "Classical trio",
                &[
                    ("Piano", "Grand piano", Keys),
                    ("Violin", "Violin", Strings),
                    ("Flute", "Flute", Woodwinds),
                ],
            ),
            (
                "Folk band",
                &[
                    ("Flute", "Flute", Woodwinds),
                    ("Guitar", "Acoustic guitar", Guitars),
                    ("Bass", "Electric bass", Bass),
                    ("Drums", "Drums", Drums),
                ],
            ),
            (
                "Band",
                &[
                    ("Piano", "Grand piano", Keys),
                    ("Guitar", "Acoustic guitar", Guitars),
                    ("Bass", "Electric bass", Bass),
                    ("Drums", "Drums", Drums),
                ],
            ),
        ];
        let mut h = launched(no_audio());
        assert!(h.state().start.is_open(), "it shows at launch");
        // The new song at 90 BPM in 3/4, 12 bars long.
        for (field, value) in [("Tempo", "90"), ("Length", "12")] {
            on_sheet(&h, field).click();
            h.run();
            on_sheet(&h, field).type_text(value);
            h.run();
            h.key_press(Key::Enter);
            h.run();
        }
        on_sheet(&h, "Time signature").click();
        h.run();
        h.get_by_label("3/4").click();
        h.run();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        for (i, (template, tracks)) in templates.into_iter().enumerate() {
            if i > 0 {
                open_start_screen(&mut h);
            }
            h.get_by_label(template).click();
            h.run();
            h.get_by_label("Create").click();
            h.run();
            assert!(!h.state().start.is_open(), "{template}");
            let song = &h.state().project;
            let made: Vec<_> = (song.tracks().iter())
                .map(|t| {
                    (
                        t.name.as_str(),
                        t.instrument.name.as_str(),
                        t.instrument.category,
                    )
                })
                .collect();
            assert_eq!(made, tracks, "{template}");
            let colours: Vec<u8> = song.tracks().iter().map(|t| t.colour).collect();
            assert_eq!(colours, (0..tracks.len() as u8).collect::<Vec<_>>());
            assert_eq!(
                (
                    song.tempo().at(0).bpm,
                    song.meter().at(0).signature,
                    song.length()
                ),
                (90.0, three_four, 12 * three_four.bar()),
                "{template}"
            );
            h.get_by_label("Untitled");
        }
        // The parts are balanced, with reverb on all but the bass.
        let band = &h.state().project.tracks();
        assert!(band.iter().all(|t| t.gain_db < 0.0));
        let reverb: Vec<bool> = band.iter().map(|t| t.sends_db[0] > -60.0).collect();
        assert_eq!(reverb, [true, true, false, true]);
    }

    #[test]
    fn opening_a_template_or_demo_with_unsaved_changes_asks_first() {
        let mut h = launched(no_audio());
        h.get_by_label("Close").click();
        h.run();
        assert!(!h.state().start.is_open());
        h.state_mut()
            .project
            .track_mut(0)
            .unwrap()
            .add_note(Note::new(0, PPQ, 60));
        h.run();
        let edited = h.state().project.clone();
        open_start_screen(&mut h);
        h.get_by_label("Band").click();
        h.run();
        h.get_by_label("Create").click();
        h.run();
        h.get_by_label("Save the changes to “Untitled”?");
        h.get_by_role_and_label(Role::Button, "Cancel").click();
        h.run();
        assert_eq!(h.state().project, edited);
        assert!(h.state().start.is_open(), "the start screen waits");

        h.get_by_label("Canon in D").click();
        h.run();
        h.get_by_label("Save the changes to “Untitled”?");
        h.get_by_role_and_label(Role::Button, "Don't save").click();
        h.run();
        let canon =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/canon-in-d.synth.json");
        assert_eq!(h.state().project, project_file_load(&canon));
        assert!(!h.state().start.is_open());
        // A demo opens as a new song under its own name, so nothing is lost yet.
        h.get_by_label("Canon in D");
    }

    /// The explanation's card, as a screen reader reads it, if it shows.
    fn explanation_card(h: &Harness<'_, App>) -> Option<String> {
        use egui_kittest::kittest::NodeT;
        let card = h.query_by_role(Role::Note)?;
        Some(card.accesskit_node().label().unwrap_or_default())
    }

    /// Whether the explanation shows: its sections, its roles and its card.
    fn explained(h: &Harness<'_, App>) -> [bool; 3] {
        [
            h.query_by_role_and_label(Role::Button, "Intro, bars 1–8")
                .is_some(),
            h.query_by_role_and_label(Role::Label, "Piano: harmony and melody")
                .is_some(),
            explanation_card(h).is_some(),
        ]
    }

    #[test]
    fn a_demo_explains_itself_in_arrange_and_its_card_follows_the_playhead_or_a_pick() {
        let mut app = offline_app(None);
        app.files.answer_dialogs_in_tests();
        let mut h = launched(app);
        let mut engine = last_engine();
        h.get_by_label("Band demo").click();
        h.run();
        let sections = [
            "Intro, bars 1–8",
            "Verse, bars 9–16",
            "Chorus, bars 17–24",
            "Ending, bar 25",
        ];
        for section in sections {
            h.get_by_role_and_label(Role::Button, section);
        }
        for role in [
            "Piano: harmony and melody",
            "Guitar: harmony",
            "Bass: bass",
            "Drums: rhythm",
        ] {
            h.get_by_role_and_label(Role::Label, role);
        }
        let card = explanation_card(&h).unwrap();
        assert!(
            card.starts_with("Intro, bars 1–8. Four chords go round"),
            "{card}"
        );
        assert!(
            card.ends_with("bar by bar: Am · F · C · G · Am · F · C · G"),
            "{card}"
        );
        // The playhead moving into the verse brings its card.
        let tempo = h.state().project.tempo().map(48_000.0);
        h.state_mut()
            .audio
            .as_mut()
            .unwrap()
            .seek(tempo.sample(8 * BAR));
        render(&mut engine, 32);
        h.run();
        let card = explanation_card(&h).unwrap();
        assert!(card.starts_with("Verse, bars 9–16. The verse is"), "{card}");
        // A click on a section shows its card; so does the keyboard reaching one, which
        // brings the section out of sight into view.
        h.get_by_role_and_label(Role::Button, sections[0]).click();
        h.run();
        assert!(explanation_card(&h).unwrap().starts_with(sections[0]));
        h.get_by_role_and_label(Role::Button, sections[3]).focus();
        h.run();
        let card = explanation_card(&h).unwrap();
        assert!(
            card.starts_with("Ending, bar 25. Everyone plays one long Am"),
            "{card}"
        );
        let ending = h.get_by_role_and_label(Role::Button, sections[3]).rect();
        assert!(ending.width() > 10.0, "in sight: {ending:?}");

        // View → Song explanation hides it all, and shows it again; so does the card's Hide.
        view_menu(&mut h, Role::CheckBox, "Song explanation");
        assert_eq!(explained(&h), [false; 3]);
        view_menu(&mut h, Role::CheckBox, "Song explanation");
        assert_eq!(explained(&h), [true; 3]);
        h.get_by_role_and_label(Role::Button, "Hide").click();
        h.run();
        assert_eq!(explained(&h), [false; 3]);
        // Each demo opened shows its own.
        open_start_screen(&mut h);
        h.get_by_label("Canon in D").click();
        h.run();
        // The engine takes the playhead back to the start.
        render(&mut engine, 32);
        h.run();
        h.get_by_role_and_label(Role::Button, "Ground bass, bars 1–2");
        assert!(
            explanation_card(&h)
                .unwrap()
                .starts_with("Ground bass, bars 1–2.")
        );

        // Saved, the song is the user's own: no explanation, and View says why.
        let dir = std::env::temp_dir().join(format!("synth-explained-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = h.ctx.clone();
        h.state_mut().run(&ctx, Action::SaveAs);
        h.run();
        crate::file_menu::tests::pick_in_dialog(Some(dir.join("mine.synth.json")));
        h.run();
        assert!(dir.join("mine.synth.json").exists());
        assert!(explanation_card(&h).is_none());
        assert!(
            h.query_by_role_and_label(Role::Button, "Ground bass, bars 1–2")
                .is_none()
        );
        assert_eq!(
            h.state().availability(Action::SongExplanation),
            Err("Only the demo songs opened from the start screen have one")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tab_reaches_every_part_of_a_demos_explanation_and_each_shows_a_tooltip() {
        let mut h = large_with(None);
        open_start_screen(&mut h);
        h.get_by_label("Band demo").click();
        h.run();
        // Every section in sight, so the pointer can rest on each.
        h.state_mut().arrange.zoom = 0.005;
        h.run();
        // Each section, each role and the card's text take the focus.
        for (role, name) in [
            (Role::Button, "Ending, bar 25"),
            (Role::Label, "Drums: rhythm"),
        ] {
            h.get_by_role_and_label(role, name).focus();
            h.run();
            assert!(h.get_by_role_and_label(role, name).is_focused(), "{name}");
        }
        h.get_by_role(Role::Note).focus();
        h.run();
        assert!(h.get_by_role(Role::Note).is_focused(), "the card");
        // A role's tooltip says what it means. (The tooltip round passes labels by.)
        h.get_by_role_and_label(Role::Label, "Piano: harmony and melody")
            .hover();
        for _ in 0..90 {
            h.step();
        }
        assert!(h.query_all_by_role(Role::Tooltip).next().is_some());
        tab_round(&mut h, None, "Band demo, explained");
        tooltip_round(&mut h, None, "Band demo, explained");
    }

    fn project_file_load(path: &Path) -> Project {
        crate::project_file::load(path).unwrap()
    }

    #[test]
    fn recent_songs_open_from_the_start_screen() {
        let dir = std::env::temp_dir().join(format!("synth-start-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (song, gone) = (dir.join("song.synth.json"), dir.join("gone.synth.json"));
        let mut saved = Project::default();
        saved.track_mut(0).unwrap().add_note(Note::new(0, PPQ, 64));
        crate::project_file::save(&song, &saved).unwrap();
        let mut storage = Memory::default();
        eframe::set_value(&mut storage, file_menu::STORAGE_KEY, &vec![gone, song]);
        let mut h = launched(App::new(no_output, NO_PORTS, Some(&storage), None));
        // A song no longer there: opening it changes nothing.
        h.get_by_label("gone").click();
        h.run();
        assert_eq!(h.state().project, Project::default());
        assert!(h.state().start.is_open());
        h.get_by_label("song").click();
        h.run();
        assert_eq!(h.state().project, saved);
        assert!(!h.state().start.is_open());
        assert_eq!(h.state().files.recent()[0], dir.join("song.synth.json"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_start_screen_offers_every_copy_left_unsaved_but_not_a_running_ones() {
        // A child process started meanwhile would keep the ended runs' locks (crash tests).
        let _spawning = crate::crash::tests::SPAWNING.lock();
        let dir = std::env::temp_dir().join(format!("synth-start-copies-{}", std::process::id()));
        let data = dir.join("data");
        let song = dir.join("song.synth.json");
        std::fs::create_dir_all(&dir).unwrap();
        crate::project_file::save(&song, &Project::default()).unwrap();
        let edited = |key| {
            let mut p = Project::default();
            p.track_mut(0).unwrap().add_note(Note::new(0, PPQ, key));
            p
        };
        let copy = |key, path: Option<&Path>| {
            let mut run = crate::autosave::Autosave::new(Some(data.clone()));
            run.tick(0.0, &edited(key), path, true);
            run.tick(crate::autosave::INTERVAL, &edited(key), path, true);
            run
        };
        // Two runs ended unsaved; a third still runs.
        drop(copy(60, Some(&song)));
        drop(copy(62, None));
        let running = copy(64, None);
        let mut h = launched(App::new(no_output, NO_PORTS, None, Some(data.clone())));
        assert_eq!(h.get_all_by_label("Discard").count(), 2);
        level_with(&h, "Discard", "Recovered: Untitled").click();
        h.run();
        assert_eq!(h.get_all_by_label("Discard").count(), 1);
        let left = crate::autosave::Autosave::new(Some(data.clone())).left_over();
        assert_eq!(left.len(), 1, "the discarded copy is gone");

        level_with(&h, "Open", "Recovered: song").click();
        h.run();
        assert_eq!(h.state().project, edited(60));
        assert!(!h.state().start.is_open());
        // It belongs to its file, which it changes.
        h.get_by_label("song *");
        // The running copy is untouched, and the recovered one is this run's now.
        assert_eq!(running.copy(), Some((edited(64), None)));
        assert!(
            crate::autosave::Autosave::new(Some(data))
                .left_over()
                .is_empty()
        );
        drop(running);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_start_screen_control_is_reached_by_keyboard_and_escape_closes_it() {
        use egui_kittest::kittest::NodeT;
        let mut h = launched(no_audio());
        let controls = [
            "Close",
            "Empty",
            "Piano solo",
            "Classical trio",
            "Folk band",
            "Band",
            "Tempo",
            "Time signature",
            "Length",
            "Create",
            "Canon in D",
            "The Lantern Road",
            "Band demo",
            "Open…",
            "First notes",
            "Shape a sound",
            "Build a song",
            "Mix and export",
            "Play in from a MIDI keyboard",
        ];
        let mut reached = BTreeSet::new();
        for _ in 0..200 {
            h.key_press(Key::Tab);
            h.run();
            let focused = h.query_all_by(|node| node.is_focused());
            reached.extend(focused.filter_map(|node| node.accesskit_node().label()));
            if controls.iter().all(|c| reached.contains(*c)) {
                break;
            }
        }
        let missed: Vec<_> = controls.iter().filter(|c| !reached.contains(**c)).collect();
        assert!(missed.is_empty(), "not reached: {missed:?}");
        // Enter on a template's card chooses it.
        h.get_by_label("Folk band").focus();
        h.run();
        h.key_press(Key::Enter);
        h.run();
        let toggled = h.get_by_label("Folk band").accesskit_node().toggled();
        assert_eq!(toggled, Some(egui::accesskit::Toggled::True));
        h.key_press(Key::Escape);
        h.run();
        assert!(!h.state().start.is_open());
    }

    const EMPTY_ROLL: &str = "Click to add a note, or press 2 for the draw tool";
    const EMPTY_SONG: &str = "This song has no notes yet.";

    #[test]
    fn an_empty_piano_roll_says_how_to_add_a_note_and_a_click_on_its_hint_adds_one() {
        let mut h = window(no_audio());
        let hint = h.get_by_label(EMPTY_ROLL).rect().center();
        click_at(&mut h, hint);
        assert_eq!(notes(&h).len(), 1, "the click went through the hint");
        assert!(h.query_by_label(EMPTY_ROLL).is_none());
        assert!(h.query_by_label_contains(EMPTY_SONG).is_none());
    }

    #[test]
    fn an_empty_song_suggests_the_start_screen_until_any_track_has_notes() {
        let mut h = window(no_audio());
        h.get_by_label_contains(EMPTY_SONG);
        h.get_by_role_and_label(Role::Button, "Start screen")
            .click();
        // The status bar's hint for the lanes under the pointer goes as the sheet covers
        // them, a few frames on.
        h.run_steps(8);
        assert!(h.state().start.is_open());
        h.key_press(Key::Escape);
        h.run();
        // Notes in a track other than the selected one: the song isn't empty, but the
        // Piano roll, showing the selected track, still is.
        let app = h.state_mut();
        app.project
            .add_track(Track::new("Bass", Instrument::init()));
        let note = Note::new(0, PPQ, 48);
        app.project
            .track_mut(1)
            .unwrap()
            .add_notes(&[note])
            .unwrap();
        h.run();
        assert!(h.query_by_label_contains(EMPTY_SONG).is_none());
        h.get_by_label(EMPTY_ROLL);
    }

    #[test]
    fn an_empty_songs_hint_sits_below_its_one_lane_where_there_is_room() {
        let mut app = no_audio();
        app.start.close();
        // Taller than `large`, whose Arrange the Time lane's three rows leave too short.
        let h = sized(app, vec2(1440.0, 1440.0));
        let hint = h.get_by_label_contains(EMPTY_SONG).rect();
        let lanes = h.get_by_role_and_label(Role::Canvas, "Arrange").rect();
        let headers = h
            .get_by_role_and_label(Role::Canvas, "Track headers")
            .rect();
        // One track: a lane as tall as Arrange gives one, and the Master row under it, with
        // room to spare below them.
        let lane_bottom = lanes.top() + 2.0 * 72.0;
        assert!(headers.bottom() > lane_bottom + 88.0);
        // Its backdrop reaches 10 px past the text.
        assert!(
            hint.top() - 10.0 > lane_bottom,
            "{hint:?} sits below the lane"
        );
    }

    #[test]
    fn sound_says_how_to_add_partials_or_noise_while_they_are_off() {
        let mut h = sound_window_of(no_audio());
        let partials = "Partials are off. Double-click here to add one, or switch Partials on.";
        let noise = "Noise is off. Double-click here to add a band, or switch Noise on.";
        let at = h.get_by_label(partials).rect().center();
        double_click_at(&mut h, at);
        let added = shown_sound(&h).partials.is_some();
        assert!(added, "the double-click went through the hint");
        assert!(h.query_by_label(partials).is_none());
        h.get_by_label(noise);
    }

    #[test]
    fn the_shortcut_overview_lists_every_shortcut_and_opens_from_its_keys_or_help() {
        let mut h = window(no_audio());
        h.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
        h.run();
        let ctx = h.ctx.clone();
        let shortcuts = Action::ALL.iter().filter(|a| !a.keys().is_empty());
        for action in shortcuts {
            let keys: Vec<_> = action
                .keys()
                .iter()
                .map(|k| actions::keys_text(&ctx, k))
                .collect();
            h.get_by_label(&format!("{}: {}", action.label(), keys.join(", ")));
        }
        h.get_by_label("Play C4–C5: A–K");
        h.get_by_label("Octave down, up: Z, X");
        // At its full width, each name is painted whole, inside what clips it: none runs
        // under its keys. The window is tall enough that nothing scrolls out of view.
        let mut app = no_audio();
        app.start.close();
        app.shortcuts = true;
        let tall = sized(app, vec2(1280.0, 1200.0));
        let names: Vec<_> = (Action::ALL.iter())
            .filter(|a| !a.keys().is_empty())
            .map(|a| a.label())
            .collect();
        for label in names {
            let mut painted = (tall.output().shapes.iter())
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some((c.clip_rect, t)),
                    _ => None,
                })
                .peekable();
            assert!(painted.peek().is_some(), "{label} isn't painted");
            for (clip, text) in painted {
                let drawn = text.visual_bounding_rect();
                assert!(
                    clip.expand(0.5).contains_rect(drawn),
                    "{label}: {drawn:?} in {clip:?}"
                );
            }
        }
        h.key_press(Key::Escape);
        h.run();
        assert!(!h.state().shortcuts);
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("Shortcut overview").click();
        h.run();
        assert!(h.state().shortcuts);
        h.get_by_label("Close").click();
        h.run();
        assert!(!h.state().shortcuts);
    }

    // -----------------------------------------------------------------------------------
    // Guided tours

    /// Starts the tour named `name` from the Help menu.
    fn start_tour(h: &mut Harness<'_, App>, name: &str) {
        h.get_by_label("Help").click();
        h.run();
        h.get_by_role_and_label(Role::Button, name).click();
        h.run();
    }

    /// The tour under way and its step, both counted from 0.
    fn tour_at(h: &Harness<'_, App>) -> Option<(usize, usize)> {
        h.state().tours.at().map(|(course, step)| match course {
            Course::Tour(tour) => (tour, step),
            Course::Lesson(_) => panic!("a lesson is under way"),
        })
    }

    fn shows(h: &Harness<'_, App>, tab: Tab) -> bool {
        dock::in_sight(&h.state().dock, tab)
    }

    /// Clicks the tour card's button `label`.
    fn card_button(h: &mut Harness<'_, App>, label: &str) {
        h.get_by_role_and_label(Role::Button, label).click();
        h.run();
    }

    /// Step `step` of tour `tour` is done: the card says so, and waits for Next, which
    /// moves on.
    fn tour_done(h: &mut Harness<'_, App>, tour: usize, step: usize) {
        assert_eq!(tour_at(h), Some((tour, step)), "it waits for Next");
        assert_eq!(h.state().tours.step_done(), Some(tours::DONE));
        h.get_by_label(tours::DONE);
        // Moving on takes a few frames to settle: the next step's card finds its place,
        // the status bar's hint with it.
        h.get_by_role_and_label(Role::Button, "Next").click();
        h.run_steps(8);
    }

    /// The whole window for `app` at 1440×900, where Sound and the Mixer have room, with
    /// the start screen if it is open.
    fn large(app: App) -> Harness<'static, App> {
        sized(app, vec2(1440.0, 900.0))
    }

    /// The whole window for `app` at `size`, with the start screen if it is open.
    fn sized(app: App, size: egui::Vec2) -> Harness<'static, App> {
        let mut h = Harness::builder()
            .with_size(size)
            // A step passed takes a few frames to settle: the next one begins, its tab
            // comes forward, and the card moves to its target.
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h
    }

    /// Clicks where `tick` falls in the Piano roll, `rows` rows of 14 points down from its
    /// top, as a new app shows it: 0.1 points per tick.
    fn click_in_roll(h: &mut Harness<'_, App>, tick: u32, rows: f32) {
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        let at = pos2(
            roll.left() + tick as f32 * 0.1,
            roll.top() + (rows + 0.5) * 14.0,
        );
        click_at(h, at);
    }

    #[test]
    fn first_notes_moves_on_as_each_step_is_done_and_not_before() {
        let mut h = window(offline_app(None));
        start_tour(&mut h, "First notes");
        assert_eq!(tour_at(&h), Some((0, 0)));
        h.get_by_label("Step 1 of 5");
        h.get_by_label("Play a few keys");
        assert!(shows(&h, Tab::PianoRoll));
        // 1: a key played.
        h.key_press(Key::A);
        h.run();
        tour_done(&mut h, 0, 0);
        h.get_by_label("Done once your note appears");
        // 2: a note written; picking the draw tool isn't enough.
        h.key_press(Key::Num2);
        h.run();
        assert_eq!(tour_at(&h), Some((0, 1)));
        // Right of the card, which sits under the draw tool.
        assert_eq!(h.state().tours.step_done(), None);
        click_in_roll(&mut h, 4 * PPQ, 2.0);
        tour_done(&mut h, 0, 1);
        // 3: two more.
        click_in_roll(&mut h, PPQ, 4.0);
        assert_eq!(tour_at(&h), Some((0, 2)));
        click_in_roll(&mut h, 2 * PPQ, 6.0);
        tour_done(&mut h, 0, 2);
        // 4: the song plays.
        h.key_press(Key::Space);
        h.run();
        tour_done(&mut h, 0, 3);
        // 5: Loop on, then Next ends the tour, all its steps passed.
        h.key_press_modifiers(Modifiers::COMMAND, Key::L);
        h.run();
        tour_done(&mut h, 0, 4);
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(0), 5);
    }

    #[test]
    fn shape_a_sound_moves_on_as_each_step_is_done_and_not_before() {
        let mut app = no_audio();
        app.start.close();
        let mut h = large(app);
        start_tour(&mut h, "Shape a sound");
        assert!(shows(&h, Tab::Sound), "the step's tab comes forward");
        assert_eq!(tour_at(&h), Some((1, 0)));
        // Sound gets the whole dock, room for every section without scrolling.
        h.state_mut().dock = DockState::new(vec![Tab::Sound]);
        h.run();
        // 1: a key played.
        h.key_press(Key::A);
        h.run();
        tour_done(&mut h, 1, 0);
        // 2: the wave turned into harmonics.
        h.get_by_role_and_label(Role::RadioButton, "Harmonics")
            .click();
        h.run();
        tour_done(&mut h, 1, 1);
        // 3: a harmonic raised.
        let bars = "Harmonics keyframe 1";
        let (from, to) = (
            bar_pos(&h.ctx, bars, 2, -40.0),
            bar_pos(&h.ctx, bars, 2, -20.0),
        );
        drag(&mut h, from, to);
        tour_done(&mut h, 1, 2);
        // 4: a key played again.
        h.key_press(Key::S);
        h.run();
        tour_done(&mut h, 1, 3);
        // 5: the amp envelope's peak moved later.
        drag_curve("Amp envelope", (0.005, 1.0), (0.05, 1.0))(&mut h);
        tour_done(&mut h, 1, 4);
        // 6: the tone filter on, then Next ends the tour.
        h.get_by_role_and_label(Role::Switch, "Tone filter").click();
        h.run();
        tour_done(&mut h, 1, 5);
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(1), 6);
    }

    #[test]
    fn build_a_song_moves_on_as_each_step_is_done_and_not_before() {
        let dir = std::env::temp_dir().join(format!("synth-tour-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = offline_app(None);
        app.files.answer_dialogs_in_tests();
        app.start.close();
        let mut h = large(app);
        start_tour(&mut h, "Build a song");
        // 1: a track added.
        h.get_by_label("Add track").click();
        h.run();
        tour_done(&mut h, 2, 0);
        // 2: an instrument used for it; trying one isn't enough.
        entry_at(&mut h, "Organ");
        h.get_by_role_and_label(Role::Button, "Organ").click();
        h.run();
        assert_eq!(tour_at(&h), Some((2, 1)));
        h.get_by_role_and_label(Role::Button, "Use on Track 2")
            .click();
        h.run();
        tour_done(&mut h, 2, 1);
        // 3: four notes in the first bar.
        assert!(shows(&h, Tab::PianoRoll));
        for (beat, row) in [(0, 2.0), (1, 4.0), (2, 6.0)] {
            click_in_roll(&mut h, beat * PPQ + PPQ / 4, row);
        }
        assert_eq!(tour_at(&h), Some((2, 2)));
        click_in_roll(&mut h, 3 * PPQ + PPQ / 4, 8.0);
        tour_done(&mut h, 2, 2);
        // 4: the first bar selected in Arrange.
        assert!(shows(&h, Tab::Arrange));
        let (from, to) = (in_lane(&h, 1, PPQ / 4), in_lane(&h, 1, BAR - PPQ / 4));
        drag(&mut h, from, to);
        tour_done(&mut h, 2, 3);
        // 5: duplicated.
        h.get_by_role_and_label(Role::Button, "Duplicate").click();
        h.run();
        assert_eq!(track_notes(&h, 1).len(), 8);
        tour_done(&mut h, 2, 4);
        // 6: played.
        h.key_press(Key::Space);
        h.run();
        tour_done(&mut h, 2, 5);
        // 7: saved, which ends the tour.
        h.key_press_modifiers(Modifiers::COMMAND, Key::S);
        h.run();
        assert_eq!(tour_at(&h), Some((2, 6)), "not until the file is written");
        crate::file_menu::tests::pick_in_dialog(Some(dir.join("song")));
        h.run();
        tour_done(&mut h, 2, 6);
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(2), 7);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mix_and_export_starts_from_the_start_screen_and_moves_on_as_each_step_is_done() {
        let dir = std::env::temp_dir().join(format!("synth-tour-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = offline_app(None);
        app.files.answer_dialogs_in_tests();
        let mut h = large(app);
        h.get_by_role_and_label(Role::Button, "Mix and export")
            .click();
        h.run();
        assert!(!h.state().start.is_open());
        assert_eq!(h.state().project.tracks().len(), 5, "Canon in D");
        assert_eq!(tour_at(&h), Some((3, 0)));
        // 1: played.
        h.key_press(Key::Space);
        h.run();
        tour_done(&mut h, 3, 0);
        // 2 to 4: a fader, a pan and a reverb send, each in the Mixer.
        assert!(shows(&h, Tab::Mixer), "the step's tab comes forward");
        // As the step suggests, the Mixer gets more room.
        h.state_mut().dock = Layout::Mix.dock();
        h.run();
        drag_control(Role::Slider, "Violin gain", (0.0, -30.0))(&mut h);
        tour_done(&mut h, 3, 1);
        drag_control(Role::Slider, "Violin pan", (0.0, -30.0))(&mut h);
        tour_done(&mut h, 3, 2);
        drag_control(Role::Slider, "Violin reverb send", (0.0, -30.0))(&mut h);
        tour_done(&mut h, 3, 3);
        // 5: the song exported, in any format. Two bars of the song export quickly.
        for track in 0..5 {
            let track = h.state_mut().project.track_mut(track).unwrap();
            let late: Vec<usize> = (0..track.notes().len())
                .filter(|&i| track.notes()[i].end() > 2 * BAR)
                .collect();
            track.remove_notes(&late);
        }
        h.key_press_modifiers(Modifiers::COMMAND, Key::E);
        h.run();
        crate::file_menu::tests::pick_in_dialog(Some(dir.join("canon.ogg")));
        for _ in 0..2_000 {
            h.run();
            if h.state().tours.step_done().is_some() {
                break;
            }
            assert_eq!(tour_at(&h), Some((3, 4)), "not until the file is written");
            std::thread::sleep(Duration::from_millis(10));
        }
        tour_done(&mut h, 3, 4);
        assert_eq!(tour_at(&h), None);
        assert!(dir.join("canon.ogg").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_card_resized_by_a_step_passing_unprompted_asks_for_a_frame_to_place_it_again() {
        plug(&[]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let _engine = last_engine();
        finish_bakes(&mut app);
        let mut h = window(app);
        start_tour(&mut h, "Play in from a MIDI keyboard");
        let card = tours::Tours::shown(&h.ctx).0.expect("the card shows");
        // A keyboard plugged in is found in a frame painted for the load readout alone,
        // with nothing else to repaint for: the step passes, and the card, resized, is
        // drawn where its old size put it.
        plug(&["Keys:Keys MIDI 1"]);
        let ctx = h.ctx.clone();
        let later = Instant::now() + Duration::from_secs(2);
        h.state_mut().midi.refresh(&MidiInput::All, &ctx, later);
        h.step();
        assert_eq!(h.state().tours.step_done(), Some(tours::DONE));
        let resized = tours::Tours::shown(&h.ctx).0.unwrap();
        assert_ne!(resized.size(), card.size());
        // It asks for another frame at once, which places it by its new size, clear of
        // the spotlight, where it stays.
        let repaint = h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        assert_eq!(repaint, Duration::ZERO, "it asks for a frame");
        h.step();
        let (placed, hole) = tours::Tours::shown(&h.ctx);
        let (placed, hole) = (placed.unwrap(), hole.expect("a spotlight"));
        assert_eq!(placed.size(), resized.size());
        assert!(!placed.intersects(hole), "{placed:?} clear of {hole:?}");
        h.run();
        assert_eq!(tours::Tours::shown(&h.ctx).0, Some(placed));
    }

    #[test]
    fn play_in_from_a_midi_keyboard_moves_on_as_each_step_is_done_and_not_before() {
        plug(&[]);
        let mut app = App::new(offline_output, TEST_PORTS, None, None);
        let mut engine = last_engine();
        app.settings.count_in = false;
        finish_bakes(&mut app);
        let mut h = window(app);
        start_tour(&mut h, "Play in from a MIDI keyboard");
        assert_eq!(tour_at(&h), Some((4, 0)), "no keyboard yet");
        // 1: a keyboard plugged in; the app looks for them every second.
        plug(&["Keys:Keys MIDI 1"]);
        let ctx = h.ctx.clone();
        let later = Instant::now() + Duration::from_secs(2);
        h.state_mut().midi.refresh(&MidiInput::All, &ctx, later);
        h.run();
        tour_done(&mut h, 4, 0);
        assert!(shows(&h, Tab::PianoRoll));
        // 2: a key played on it.
        keys(&[0x90, 60, 100]);
        h.run();
        tour_done(&mut h, 4, 1);
        keys(&[0x80, 60, 0]);
        // 3: a take recorded, once it stops.
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 4_800);
        keys(&[0x90, 64, 100]);
        render(&mut engine, 6_000);
        keys(&[0x80, 64, 0]);
        render(&mut engine, 600);
        h.run();
        assert_eq!(tour_at(&h), Some((4, 2)), "not while it records");
        h.key_press_modifiers(Modifiers::COMMAND, Key::R);
        h.run();
        render(&mut engine, 600);
        h.run();
        tour_done(&mut h, 4, 2);
        // 4: played back.
        h.key_press(Key::Space);
        h.run();
        tour_done(&mut h, 4, 3);
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(4), 4);
    }

    #[test]
    fn first_notes_three_notes_written_early_do_its_next_step() {
        let mut h = window(offline_app(None));
        start_tour(&mut h, "First notes");
        card_button(&mut h, "Skip");
        // Three notes while Pick the draw tool waits for Next.
        h.key_press(Key::Num2);
        h.run();
        // Right of the card, which sits under the draw tool.
        for (tick, rows) in [(4 * PPQ, 2.0), (4 * PPQ, 4.0), (4 * PPQ, 6.0)] {
            click_in_roll(&mut h, tick, rows);
        }
        tour_done(&mut h, 0, 1);
        // Write two more notes: three are there, so it's done as it begins.
        assert_eq!(tour_at(&h), Some((0, 2)));
        assert_eq!(h.state().tours.step_done(), Some(tours::DONE));
    }

    #[test]
    fn a_faders_arrow_keys_do_the_step_once_the_fader_lets_go_of_the_focus() {
        let mut h = canon_at_default_size(no_audio());
        start_tour(&mut h, "Mix and export");
        card_button(&mut h, "Skip");
        h.state_mut().dock = Layout::Mix.dock();
        h.run();
        let gain = h.state().project.tracks()[0].gain_db;
        h.get_by_label("Violin gain").focus();
        h.run();
        h.key_press(Key::ArrowDown);
        h.run();
        assert!(h.state().project.tracks()[0].gain_db < gain, "turned down");
        assert_eq!(
            h.state().tours.step_done(),
            None,
            "not while the fader has the keys"
        );
        h.key_press(Key::Escape);
        h.run();
        assert_eq!(h.state().tours.step_done(), Some(tours::DONE));
    }

    #[test]
    fn a_file_menu_step_offers_only_its_own_commands() {
        let mut h = window(no_audio());
        start_tour(&mut h, "Build a song");
        for _ in 0..6 {
            card_button(&mut h, "Skip");
        }
        assert_eq!(tour_at(&h), Some((2, 6)), "Save it");
        h.get_by_label("File").click();
        h.run();
        use egui_kittest::kittest::NodeT;
        let enabled = |h: &Harness<'_, App>, name: &str| {
            !h.get_by_role_and_label(Role::Button, name)
                .accesskit_node()
                .is_disabled()
        };
        assert!(enabled(&h, "Save"));
        assert!(enabled(&h, "Save as…"));
        for other in ["New", "Open…", "Export audio…", "Settings…", "Quit"] {
            assert!(!enabled(&h, other), "{other}");
        }
        // The File menu's Start screen, above the empty song's button.
        let top = |n: &egui_kittest::Node<'_>| n.rect().top();
        let entry = (h.get_all_by_label("Start screen")).min_by(|a, b| top(a).total_cmp(&top(b)));
        assert!(
            entry.unwrap().accesskit_node().is_disabled(),
            "Start screen"
        );
    }

    #[test]
    fn back_skip_and_exit_move_through_a_tour_and_a_steps_closed_tab_opens() {
        use egui_kittest::kittest::NodeT;
        let mut app = no_audio();
        dock::close(&mut app.dock, Tab::Mixer);
        // The Mixer's steps scroll its first strip into view, over a few frames.
        let mut h = canon_at_default_size(app);
        start_tour(&mut h, "Mix and export");
        assert_eq!(tour_at(&h), Some((3, 0)));
        let back = h.get_by_role_and_label(Role::Button, "Back");
        assert!(back.accesskit_node().is_disabled(), "nothing comes before");
        card_button(&mut h, "Skip");
        assert_eq!(tour_at(&h), Some((3, 1)));
        assert!(shows(&h, Tab::Mixer), "the Mixer opens for its step");
        card_button(&mut h, "Back");
        assert_eq!(tour_at(&h), Some((3, 0)));
        for _ in 0..3 {
            card_button(&mut h, "Skip");
        }
        assert_eq!(tour_at(&h), Some((3, 3)));
        card_button(&mut h, "Exit");
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(3), 3, "how far it got is kept");
        // Skipping the last step ends a tour.
        start_tour(&mut h, "Play in from a MIDI keyboard");
        for _ in 0..4 {
            card_button(&mut h, "Skip");
        }
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().tours.done(4), 4);
    }

    #[test]
    fn tour_progress_survives_a_restart() {
        let mut h = window(no_audio());
        start_tour(&mut h, "Build a song");
        card_button(&mut h, "Skip");
        card_button(&mut h, "Skip");
        card_button(&mut h, "Exit");
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        let restarted = App::new(no_output, NO_PORTS, Some(&storage), None);
        assert_eq!(restarted.tours.done(2), 2);
        assert_eq!(restarted.tours.done(0), 0);
    }

    #[test]
    fn a_tour_asks_about_unsaved_changes_first_and_cancelling_gives_it_up() {
        let mut h = window(no_audio());
        let answer = |h: &mut Harness<'_, App>, answer: &str| {
            h.get_by_label("Save the changes to “Untitled”?");
            h.get_by_role_and_label(Role::Button, answer).click();
            h.run();
        };
        h.get_by_label("Add track").click();
        h.run();
        start_tour(&mut h, "First notes");
        answer(&mut h, "Cancel");
        assert_eq!(tour_at(&h), None);
        assert_eq!(h.state().project.tracks().len(), 2, "the song stays");
        // The next New doesn't bring back the tour given up on.
        h.key_press_modifiers(Modifiers::COMMAND, Key::N);
        h.run();
        answer(&mut h, "Don't save");
        assert_eq!(tour_at(&h), None);
        // Answered Don't save, the tour begins on its own new song.
        h.get_by_label("Add track").click();
        h.run();
        start_tour(&mut h, "First notes");
        assert_eq!(tour_at(&h), None, "not before the answer");
        answer(&mut h, "Don't save");
        assert_eq!(tour_at(&h), Some((0, 0)));
        assert_eq!(h.state().project.tracks().len(), 1);
    }

    // -----------------------------------------------------------------------------------
    // Lessons

    /// `app`, its Learn tab listing the test lesson, `lessons::tests::sample`.
    fn with_lesson(mut app: App) -> App {
        app.tours.lessons = vec![lessons::tests::sample()];
        app
    }

    /// The lesson under way and its step, both counted from 0.
    fn lesson_at(h: &Harness<'_, App>) -> Option<(usize, usize)> {
        h.state().tours.at().map(|(course, step)| match course {
            Course::Lesson(lesson) => (lesson, step),
            Course::Tour(_) => panic!("a tour is under way"),
        })
    }

    /// Starts the test lesson from the Learn tab.
    fn start_lesson(h: &mut Harness<'_, App>) {
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .click();
        h.run();
    }

    /// `frames` of the test lesson's step `step`'s example `example`, from the preview slot
    /// of an engine of its own.
    fn example_alone(app: &App, step: usize, example: usize, frames: usize) -> Vec<f32> {
        let (lessons::Kind::Explain { examples } | lessons::Kind::Question { examples, .. }) =
            &app.tours.lessons[0].steps[step].kind
        else {
            panic!("step {step} has no examples");
        };
        let song = (examples[example].song)();
        let (mut alone, mut tx, _retired) = Engine::with_queues(48_000.0, Arc::default());
        let inst = Arc::new(InstrumentBaker::new().bake(&song.tracks()[0].instrument));
        let events = song.compile(48_000.0).events(0).into();
        for command in [
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst,
            },
            Command::Preview(Some(events)),
        ] {
            tx.push(command).unwrap();
        }
        render(&mut alone, frames)
    }

    fn previewing(h: &Harness<'_, App>) -> bool {
        let audio = h.state().audio.as_ref().expect("an offline output");
        audio.shared.is_previewing()
    }

    /// An example's song with its whole mix away from the defaults: notes on Init through
    /// a gain, a pan, a low cut and a peak, a compressor working and both sends; a longer
    /// reverb and a dotted-eighth delay with feedback, each back at its own level; and a
    /// master turned up through its own EQ and compressor into a low limiter. Its sound
    /// has noise and varies from note to note, so each note's seed is heard.
    fn mixed_song() -> Project {
        use synth_core::effects::{CompressorParams, LimiterParams, Peak};
        use synth_core::mix::{CompressorSettings, MasterBus, Returns};
        let mut song = Project::default();
        let track = song.track_mut(0).unwrap();
        let mut sound = Sound::init();
        let filter = NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 2_000.0,
            q: 1.0,
        };
        sound.noise = Some(NoiseLayer::single(sound.amp.clone(), filter));
        let mut breathy = Instrument::new("Breathy", sound);
        breathy.voice.variation = 0.8;
        track.instrument = Arc::new(breathy);
        for (i, key) in [60, 64, 67, 72].into_iter().enumerate() {
            track.add_note(Note::new(i as u32 * PPQ, PPQ / 2, key));
        }
        (track.gain_db, track.pan) = (3.0, -0.4);
        track.eq.low_cut = LowCut {
            on: true,
            freq_hz: 200.0,
        };
        track.eq.peak = Peak {
            freq_hz: 1_200.0,
            gain_db: 8.0,
            q: 3.0,
        };
        let compressor = CompressorSettings {
            on: true,
            params: CompressorParams {
                threshold_db: -24.0,
                ratio: 6.0,
                ..CompressorParams::default()
            },
        };
        track.compressor = compressor;
        track.sends_db = [-4.0, -8.0];
        let mut returns = Returns::default();
        returns.reverb.params.decay_s = 2.5;
        returns.reverb.level_db = -2.0;
        returns.delay.params.time = DelayTime::Note(0.1875);
        returns.delay.params.feedback = 0.4;
        returns.delay.level_db = -5.0;
        assert!(song.set_returns(returns));
        let mut master = MasterBus {
            compressor,
            limiter: LimiterParams { ceiling_db: -4.0 },
            ..MasterBus::default()
        };
        master.eq.high_shelf.gain_db = -6.0;
        assert!(song.set_master_bus(master));
        song.set_master_gain_db(6.0);
        song
    }

    /// The example `mixed_song`, mixed or not.
    fn mixed_example(mixed: bool) -> lessons::Example {
        lessons::Example {
            label: "mixed",
            song: mixed_song,
            mixed,
        }
    }

    /// Three seconds of `engine`, by when `mixed_song`'s notes and their release are over.
    fn whole_phrase(app: &App, engine: &mut Engine) -> Vec<f32> {
        let heard = render(engine, 3 * 48_000);
        let audio = app.audio.as_ref().expect("an offline output");
        assert!(!audio.shared.is_previewing(), "the phrase is over");
        heard
    }

    /// `frames` frames of `engine` from the example Listen just started, in the export's
    /// buffers ([`crate::export::CHUNK_FRAMES`]) from its start. The engine cuts its blocks
    /// at buffer edges too, and a voice ramps its envelopes and partials block by block, so
    /// only in the export's buffers does an example play sample for sample as its export.
    fn listened_as_exported(engine: &mut Engine, frames: usize) -> Vec<f32> {
        let mut heard = Vec::with_capacity(2 * frames);
        while heard.len() < 2 * frames {
            let chunk = crate::export::CHUNK_FRAMES.min(frames - heard.len() / 2);
            heard.extend(render(engine, chunk));
        }
        heard
    }

    /// Listens to `example` and checks that it plays, past the limiter's look-ahead and in
    /// the export's buffers, exactly what its export renders; returns the export.
    fn listen_as_exported(
        app: &mut App,
        engine: &mut Engine,
        example: &lessons::Example,
    ) -> Vec<f32> {
        app.listen(example);
        let mut file = std::io::Cursor::new(Vec::new());
        let song = (example.song)();
        crate::export::render(&song, &mut file, Format::Wav, &Default::default()).unwrap();
        let exported = hound::WavReader::new(file.get_ref().as_slice()).unwrap();
        let exported: Vec<f32> = (exported.into_samples::<f32>())
            .map(Result::unwrap)
            .collect();
        assert!(exported.iter().any(|&s| s.abs() > 0.1), "it sounds");
        let late = 2 * engine.latency();
        let heard = listened_as_exported(engine, (late + exported.len()) / 2);
        assert!(heard[..late].iter().all(|&s| s == 0.0));
        let differ = (heard[late..].iter().zip(&exported)).position(|(a, b)| a != b);
        assert_eq!(differ, None, "it plays what its export renders");
        exported
    }

    #[test]
    fn a_mixed_example_plays_as_its_export_renders_it() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        render(&mut engine, 4800);
        // Notes played before it don't change its noise or variation.
        app.listen(&mixed_example(false));
        whole_phrase(&app, &mut engine);
        let exported = listen_as_exported(&mut app, &mut engine, &mixed_example(true));
        // The export runs until its reverb and echoes have died away.
        assert!(
            exported.len() > 2 * 3 * 48_000,
            "{} samples",
            exported.len()
        );
    }

    /// T17.1's accented groove on the Kit: 2 bars at 120 BPM, its track at −6 dB.
    fn accented_kit() -> Project {
        let rows = [
            (36, "X.......X.x....."),
            (38, "....X..x....X..x"),
            (42, "x.x.x.x.x.x.x.x."),
        ];
        let mut track = crate::start::DRUMS.track(Arc::new(crate::start::DRUMS.instrument()));
        track.gain_db = -6.0;
        for (key, steps) in rows {
            for (i, c) in steps.repeat(2).chars().enumerate() {
                let vel = match c {
                    'x' => 0.7,
                    'X' => 0.95,
                    _ => continue,
                };
                let start = i as u32 * (PPQ / 4);
                let len = PPQ / 4;
                track
                    .add_note(Note {
                        start,
                        len,
                        key,
                        vel,
                    })
                    .unwrap();
            }
        }
        let mut song = Project::default();
        *song.track_mut(0).unwrap() = track;
        assert!(song.set_tempo(0, 120.0) && song.set_length(2 * BAR));
        song
    }

    #[test]
    fn an_accented_groove_on_the_kit_plays_as_its_export_renders_it() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        render(&mut engine, 4800);
        let example = lessons::Example {
            label: "accented",
            song: accented_kit,
            mixed: true,
        };
        listen_as_exported(&mut app, &mut engine, &example);
    }

    #[test]
    fn an_example_not_mixed_plays_at_the_centre_as_before_whatever_its_mix() {
        let mut app = offline_app(None);
        let mut engine = last_engine();
        render(&mut engine, 4800);
        app.listen(&mixed_example(false));
        let heard = whole_phrase(&app, &mut engine);
        // Its notes alone from the preview slot, at the centre through a plain master.
        let song = mixed_song();
        let (mut alone, mut tx, _retired) = Engine::with_queues(48_000.0, Arc::default());
        let inst = Arc::new(InstrumentBaker::new().bake(&song.tracks()[0].instrument));
        let events = song.compile(48_000.0).events(0).into();
        for command in [
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst,
            },
            Command::Preview(Some(events)),
        ] {
            tx.push(command).unwrap();
        }
        let expected = render(&mut alone, 3 * 48_000);
        assert!(expected.iter().any(|&s| s.abs() > 0.1));
        assert!(heard == expected, "bit for bit");
    }

    #[test]
    fn a_wrong_answer_after_the_right_one_says_why_and_the_step_stays_done() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "The first");
        assert!(h.state().tours.step_done().is_some());
        h.get_by_label("Listen again: the first is the brighter one.");
        assert!(h.query_by_label("Skip").is_none());
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 2)));
    }

    #[test]
    fn a_lesson_runs_each_kind_of_step_to_its_end_through_a_wrong_answer() {
        let mut app = with_lesson(offline_app(None));
        let mut engine = last_engine();
        app.start.close();
        // At the size the window opens at, the Piano roll's grid has room for C4 to A4
        // under the chord helper.
        let mut h = sized(app, DEFAULT_WINDOW);
        // A change not saved: the lesson asks about it first.
        h.get_by_label("Add track").click();
        h.run();
        start_lesson(&mut h);
        assert_eq!(lesson_at(&h), None, "not before the answer");
        h.get_by_role_and_label(Role::Button, "Don't save").click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        let tempo = h.state().project.tempo().at(0).bpm;
        assert_eq!(tempo, 90.0, "on its own song");
        assert_eq!(h.state().project.tracks().len(), 1);
        // 1, explain: Listen plays its example from the preview slot, past the song.
        h.get_by_label("Two kinds of chord");
        h.get_by_role_and_label(Role::Button, "Listen: C minor")
            .click();
        h.run();
        let heard = render(&mut engine, 24_000);
        assert!(heard.iter().any(|&s| s.abs() > 0.01), "it plays");
        let alone = example_alone(h.state(), 0, 1, 24_000);
        assert!(same_sound(&heard, &alone), "C minor, from the preview slot");
        // Next moves on, and stops the example a bar long.
        h.get_by_role_and_label(Role::Button, "Next").click();
        h.run();
        render(&mut engine, 48_000);
        assert!(!previewing(&h), "leaving its step stops the example");
        // 2, a question: a wrong answer says what to try and stays; the right one moves on.
        assert_eq!(lesson_at(&h), Some((0, 1)));
        h.get_by_role_and_label(Role::Button, "The first").click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 1)));
        h.get_by_label("Listen again: the first is the brighter one.");
        h.get_by_role_and_label(Role::Button, "The second").click();
        h.run();
        h.get_by_label(
            "Right. Its middle note is a semitone lower, which makes it minor and darker.",
        );
        assert_eq!(lesson_at(&h), Some((0, 1)), "it waits for Next");
        card_button(&mut h, "Next");
        // 3, do: the Piano roll comes forward, and the card says what to try until the
        // theory core names the notes C major.
        assert_eq!(lesson_at(&h), Some((0, 2)));
        assert!(shows(&h, Tab::PianoRoll));
        h.get_by_label("Click in the Piano roll to write a note.");
        // A4 in the top row, then G4, E4 and C4 2, 5 and 9 rows down.
        h.state_mut().roll.top = 70.0;
        h.key_press(Key::Num2);
        h.run();
        click_in_roll(&mut h, PPQ / 4, 9.0);
        click_in_roll(&mut h, PPQ / 4, 5.0);
        h.get_by_label("Those notes make no chord yet. Try C, E and G.");
        click_in_roll(&mut h, PPQ / 4, 0.0);
        h.get_by_label("Those notes make Am/C. Try C, E and G.");
        assert_eq!(lesson_at(&h), Some((0, 2)));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        click_in_roll(&mut h, PPQ / 4, 2.0);
        h.get_by_label("C, E and G together: that's C major.");
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 3)));
        // 4, do, by ear and hand: C, E and G played one after another aren't a chord;
        // held down together, they are.
        h.get_by_label("Moves on once C, E and G sound together.");
        for key in [Key::A, Key::D, Key::G] {
            h.key_press(key);
            h.run();
        }
        h.get_by_label("Only G sounded at once. Hold C, E and G down together.");
        assert_eq!(lesson_at(&h), Some((0, 3)));
        for key in [Key::A, Key::D] {
            h.key_down(key);
            h.run();
        }
        h.get_by_label("Only C and E sounded at once. Hold C, E and G down together.");
        h.key_down(Key::G);
        h.run();
        h.get_by_label(tours::DONE);
        for key in [Key::A, Key::D, Key::G] {
            h.key_up(key);
        }
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 3)), "it waits for Next");
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 4)));
        // 5, the recap: its link opens the Learn page, and Finish ends the lesson.
        h.get_by_label("What you learnt");
        h.get_by_role_and_label(Role::Link, "Read more on the Learn page")
            .click();
        h.step();
        let opened = (h.output().platform_output.commands.iter())
            .any(|c| matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == "https://learn.example/major-and-minor"));
        assert!(opened, "the lesson's page opens");
        h.run();
        h.get_by_role_and_label(Role::Button, "Finish").click();
        h.run();
        assert_eq!(lesson_at(&h), None);
        assert_eq!(h.state().tours.lesson_done(0), 5);
    }

    #[test]
    fn lesson_progress_survives_a_restart_and_no_tour_starts_during_it() {
        let mut h = window(with_lesson(no_audio()));
        // From the Help menu, by chapter.
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("Sample chapter").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 2)));
        // Help's tours wait for the lesson to end; only Send feedback… works.
        h.get_by_label("Help").click();
        h.run();
        let enabled = |h: &Harness<'_, App>, name: &str| {
            use egui_kittest::kittest::NodeT;
            !h.get_by_role_and_label(Role::Button, name)
                .accesskit_node()
                .is_disabled()
        };
        assert!(!enabled(&h, "First notes"));
        assert!(!enabled(&h, "About"));
        assert!(enabled(&h, "Send feedback…"));
        h.key_press(Key::Escape);
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 2)));
        card_button(&mut h, "Exit");
        let mut storage = Memory::default();
        eframe::App::save(h.state_mut(), &mut storage);
        let restarted = App::new(no_output, NO_PORTS, Some(&storage), None);
        let mut h = launched(with_lesson(restarted));
        assert_eq!(h.state().tours.lesson_done(0), 2);
        // The start screen lists it by chapter, under the tours, and starts it.
        h.get_by_label("Lessons: Sample chapter");
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .scroll_to_me();
        h.run();
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .click();
        h.run();
        assert!(!h.state().start.is_open());
        assert_eq!(
            lesson_at(&h),
            Some((0, 0)),
            "a lesson starts at its first step"
        );
    }

    #[test]
    fn a_click_outside_the_step_does_nothing_and_says_why_and_the_learn_tab_waits() {
        let mut app = with_lesson(offline_app(None));
        let mut engine = last_engine();
        app.start.close();
        let mut h = launched(app);
        start_lesson(&mut h);
        h.get_by_role_and_label(Role::Button, "Listen: C major")
            .click();
        h.run();
        render(&mut engine, 4_800);
        assert!(h.query_by_label(tours::REFUSED_LESSON).is_none());
        // The track list's Add track, dimmed: no track, and the card says why.
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 1);
        h.get_by_label(tours::REFUSED_LESSON);
        // The Learn tab's lesson, under the card's step: it doesn't start again (#254).
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        assert_eq!(
            h.state().previewer,
            Some(Previewer::Listen),
            "the example plays on"
        );
        // A screen reader's click on Add track or on the lesson does nothing either, and
        // reads them as disabled.
        use egui_kittest::kittest::NodeT;
        let add = h.get_by_label("Add track");
        assert!(
            add.accesskit_node().is_disabled(),
            "dimmed for a screen reader"
        );
        add.click_accesskit();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 1);
        let row = h.get_by_role_and_label(Role::Button, "Major and minor");
        assert!(
            row.accesskit_node().is_disabled(),
            "dimmed for a screen reader"
        );
        row.click_accesskit();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        assert_eq!(
            h.state().previewer,
            Some(Previewer::Listen),
            "the same run plays on"
        );
        // Play and Loop, outside the step but always there, work.
        h.get_by_label("Loop").click();
        h.run();
        assert!(h.state().project.loop_range().is_some());
    }

    #[test]
    fn a_midi_keyboard_plays_only_in_a_step_that_plays_notes() {
        plug(&["Keys:Keys MIDI 1"]);
        let mut app = with_lesson(App::new(offline_output, TEST_PORTS, None, None));
        let mut engine = last_engine();
        app.start.close();
        let mut h = window(app);
        start_lesson(&mut h);
        finish_bakes(h.state_mut());
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        // A writing step: a key pressed sounds nothing, lights nothing and says why.
        assert_eq!(lesson_at(&h), Some((0, 2)));
        assert!(h.query_by_label(tours::REFUSED_LESSON).is_none());
        keys(&[0x90, 60, 100]);
        h.run();
        assert!(render(&mut engine, 4_800).iter().all(|&s| s == 0.0));
        assert!(!h.state().holds.is_held(60));
        assert_eq!(h.state().heard.count(), 0);
        h.get_by_label(tours::REFUSED_LESSON);
        keys(&[0x80, 60, 0]);
        card_button(&mut h, "Skip");
        // A playing step: C, E and G held down together, with the pedal, pass it, and sound.
        assert_eq!(lesson_at(&h), Some((0, 3)));
        keys(&[0xB0, 64, 127]);
        for key in [60, 64, 67] {
            keys(&[0x90, key, 100]);
        }
        h.run();
        assert!(render(&mut engine, 4_800).iter().any(|&s| s != 0.0));
        assert!(h.state().holds.is_held(64));
        h.get_by_label(tours::DONE);
        // Moving on to one that plays none lets go of the keys still held, and of the
        // pedal, so they stop.
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 4)));
        h.run();
        assert!(!h.state().holds.is_held(64));
        assert_eq!(h.state().heard.held().count(), 0);
        render(&mut engine, 48_000);
        assert!(render(&mut engine, 4_800).iter().all(|&s| s == 0.0));
        // Once the lesson ends, the keyboard plays again.
        card_button(&mut h, "Exit");
        keys(&[0x90, 60, 100]);
        h.run();
        assert!(h.state().holds.is_held(60));
    }

    #[test]
    fn a_midi_keyboard_follows_a_step_changed_in_the_same_frame() {
        plug(&["Keys:Keys MIDI 1"]);
        let app = with_lesson(App::new(offline_output, TEST_PORTS, None, None));
        let _engine = last_engine();
        let mut h = window(app);
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        card_button(&mut h, "Skip");
        // From a playing step to one that plays none, in one frame: a key pressed before
        // the next is refused.
        assert_eq!(lesson_at(&h), Some((0, 3)));
        let press = |h: &mut Harness<'_, App>, button: &str| {
            h.get_by_role_and_label(Role::Button, button).click();
            h.step();
            keys(&[0x90, 60, 100]);
            let played = h.state().midi.events().collect::<Vec<_>>();
            keys(&[0x80, 60, 0]);
            h.run();
            played
        };
        assert_eq!(press(&mut h, "Skip"), []);
        assert_eq!(lesson_at(&h), Some((0, 4)));
        // And back: it plays at once.
        let played = press(&mut h, "Back");
        assert!(matches!(played[..], [MidiEvent::NoteOn { key: 60, .. }]));
        assert_eq!(lesson_at(&h), Some((0, 3)));
    }

    #[test]
    fn exit_always_ends_the_step_and_the_window_works_again() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        h.get_by_label("Add track").click();
        h.run();
        h.get_by_label(tours::REFUSED_LESSON);
        card_button(&mut h, "Exit");
        assert_eq!(lesson_at(&h), None);
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2, "no longer dimmed");
    }

    #[test]
    fn the_piano_rolls_tool_buttons_work_in_a_writing_step() {
        let mut app = with_lesson(offline_app(None));
        app.start.close();
        // Erase, kept from before the lesson: a click in the grid writes nothing.
        app.roll.tool = Tool::Erase;
        let mut h = sized(app, DEFAULT_WINDOW);
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 2)));
        click_in_roll(&mut h, PPQ / 4, 9.0);
        assert!(h.state().project.tracks()[0].notes().is_empty());
        // The card stands clear of the tools, and their buttons work: Draw clicked, then a
        // click writes a note; Erase clicked; Select by a screen reader.
        let card = tours::Tours::shown(&h.ctx).0.expect("the card shows");
        for tool in ["Select", "Draw", "Erase"] {
            assert!(
                !card.intersects(h.get_by_label(tool).rect()),
                "{tool} covered"
            );
        }
        h.get_by_label("Draw").click();
        h.run();
        assert_eq!(h.state().roll.tool, Tool::Draw);
        click_in_roll(&mut h, PPQ / 4, 9.0);
        assert_eq!(h.state().project.tracks()[0].notes().len(), 1);
        h.get_by_label("Erase").click();
        h.run();
        assert_eq!(h.state().roll.tool, Tool::Erase);
        use egui_kittest::kittest::NodeT;
        let select = h.get_by_label("Select");
        assert!(!select.accesskit_node().is_disabled());
        select.click_accesskit();
        h.run();
        assert_eq!(h.state().roll.tool, Tool::Select);
    }

    #[test]
    fn a_control_outside_the_step_takes_no_focus_and_tab_passes_it_by() {
        let mut app = with_lesson(offline_app(None));
        let mut engine = last_engine();
        app.start.close();
        let mut h = window(app);
        start_lesson(&mut h);
        h.get_by_role_and_label(Role::Button, "Listen: C minor")
            .click();
        h.run();
        // The chord strip can't take the focus, so Space plays the song, not a chord.
        assert!(h.state_mut().project.set_scale(0, Some(C_MAJOR)));
        h.state_mut().roll.chord_helper = true;
        h.run();
        h.get_by_role_and_label(Role::Button, "V G").focus();
        h.run();
        assert!(!h.get_by_role_and_label(Role::Button, "V G").is_focused());
        h.get_by_label(tours::REFUSED_LESSON);
        h.key_press(Key::Space);
        h.run();
        render(&mut engine, 4_800);
        assert_eq!(h.state().previewer, Some(Previewer::Listen));
        assert!(h.state().playing(), "Space plays the song");
        // Nor can the track's name: typed or cut, it stays, and Ctrl+Z is the song's Undo.
        let name = h.state().project.tracks()[0].name.clone();
        h.get_by_label("Name").focus();
        h.run();
        h.event(egui::Event::Text("x".to_owned()));
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Cut);
        h.run();
        assert_eq!(h.state().project.tracks()[0].name, name);
        // Tab and Shift+Tab reach only the controls that work: the card's, Play and Loop,
        // and the Help and View menus.
        let mut reached = Vec::new();
        for _ in 0..24 {
            h.key_press(Key::Tab);
            h.run();
            use egui_kittest::kittest::NodeT;
            let focused = h
                .query_by(|n| n.is_focused())
                .map(|n| n.accesskit_node().label());
            reached.push(focused.flatten().unwrap_or_default());
        }
        for name in ["Name", "Add track", "Learn", "V G", "Major and minor"] {
            assert!(!reached.iter().any(|r| r == name), "{name} in {reached:?}");
        }
        for name in ["Listen: C minor", "Next", "Exit", "Loop"] {
            assert!(
                reached.iter().any(|r| r == name),
                "{name} not in {reached:?}"
            );
        }
        assert_eq!(lesson_at(&h), Some((0, 0)));
    }

    #[test]
    fn a_control_with_the_focus_as_a_step_begins_loses_it() {
        let mut h = canon_at_default_size(no_audio());
        start_tour(&mut h, "Mix and export");
        card_button(&mut h, "Skip");
        h.state_mut().dock = Layout::Mix.dock();
        h.run();
        // Turn a track down by the keys, then Skip by a screen reader's click, which
        // leaves the focus where it was.
        h.get_by_label("Violin gain").focus();
        h.run();
        h.key_press(Key::ArrowDown);
        h.run();
        let gain = h.state().project.tracks()[0].gain_db;
        h.get_by_role_and_label(Role::Button, "Skip")
            .click_accesskit();
        h.run();
        assert_eq!(tour_at(&h), Some((3, 2)));
        // The fader, outside the next step, has let go: the arrows turn nothing.
        assert!(!h.get_by_label("Violin gain").is_focused());
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(h.state().project.tracks()[0].gain_db, gain);
    }

    #[test]
    fn a_checklist_step_gives_free_rein_but_no_tour_or_lesson_starts_over_it() {
        let mut app = no_audio();
        let mut lesson = lessons::tests::sample();
        lesson.steps.insert(
            0,
            lessons::Step {
                heading: "Anything goes",
                text: "Do what you like.".to_owned(),
                kind: lessons::Kind::Do {
                    target: None,
                    tab: None,
                    check: |_, _| Err("Not yet.".into()),
                    done: None,
                    open: &[],
                },
            },
        );
        app.tours.lessons = vec![lesson];
        app.start.close();
        let mut h = large(app);
        start_lesson(&mut h);
        assert_eq!(lesson_at(&h), Some((0, 0)));
        // Free rein: the track list works.
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2);
        // The launchers don't.
        use egui_kittest::kittest::NodeT;
        let disabled = |h: &Harness<'_, App>, name: &str| {
            h.get_by_role_and_label(Role::Button, name)
                .accesskit_node()
                .is_disabled()
        };
        assert!(disabled(&h, "Major and minor"), "the Learn tab's row");
        h.get_by_role_and_label(Role::Button, "Major and minor")
            .click();
        h.run();
        h.get_by_label("Help").click();
        h.run();
        assert!(disabled(&h, "First notes"));
        h.key_press(Key::Escape);
        h.run();
        h.get_by_label("File").click();
        h.run();
        // The File menu's entry, above the empty song's button.
        let top = |n: &egui_kittest::Node<'_>| n.rect().top();
        let entry = (h.get_all_by_label("Start screen")).min_by(|a, b| top(a).total_cmp(&top(b)));
        entry.unwrap().click();
        h.run();
        assert!(disabled(&h, "Mix and export"), "the start screen's tour");
        h.get_by_role_and_label(Role::Button, "Mix and export")
            .click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)), "the lesson goes on");
        assert_eq!(h.state().project.tracks().len(), 2, "on its own song");
    }

    /// The Master strip's Loudness readout (T15.3) says, while the song plays, its last
    /// 3 s's loudness and the limiter's largest reduction so far; stopped, the full play's.
    #[test]
    fn the_loudness_readout_follows_the_play_then_holds_the_full_ones() {
        use egui_kittest::kittest::NodeT;
        let mut app = offline_app(None);
        let mut engine = last_engine();
        // A loud bar into the limiter, then a quiet one.
        let track = app.project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR, 48)).unwrap();
        let mut quiet = Note::new(BAR, BAR, 48);
        quiet.vel = 0.2;
        track.add_note(quiet).unwrap();
        assert!(app.project.set_length(2 * BAR));
        app.project.set_master_gain_db(12.0);
        app.send_everything();
        finish_bakes(&mut app);
        app.start.close();
        let mut h = large(app);
        h.state_mut().dock = DockState::new(vec![Tab::Mixer]);
        h.run();
        let readout = |h: &Harness<'_, App>| {
            let node = h.get_by_label_contains("largest limiter reduction");
            node.accesskit_node().value().unwrap_or_default()
        };
        assert_eq!(readout(&h), "Loudness —, largest limiter reduction —");
        h.state_mut().audio.as_mut().unwrap().play();
        // Three of its four seconds, gathered as a frame of the app does.
        let mut frame = |h: &mut Harness<'_, App>, frames| {
            render(&mut engine, frames);
            h.state_mut().audio.as_mut().unwrap().pump();
            h.run();
        };
        frame(&mut h, 144_000);
        assert_eq!(
            readout(&h),
            "Loudness −5.6 LUFS, largest limiter reduction −2.0 dB"
        );
        // To its end: the whole play, the quiet bar's second included.
        frame(&mut h, 48_032);
        assert!(!h.state().playing());
        assert_eq!(
            readout(&h),
            "Loudness −6.6 LUFS, largest limiter reduction −2.0 dB"
        );
    }

    /// A step pointing at the Loudness readout spotlights its rows, inside the Master
    /// strip's Limiter but not its Ceiling knob.
    #[test]
    fn the_loudness_spot_lights_the_loudness_rows_alone() {
        let mut app = App::new(no_output, NO_PORTS, None, None);
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        let mut lesson = lessons::tests::sounds_and_mixes();
        lesson.steps.truncate(1);
        let lessons::Kind::Do { target, tab, .. } = &mut lesson.steps[0].kind else {
            panic!("a do step");
        };
        let loudness = tours::Target::Spot(tours::Spot::Loudness);
        (*target, *tab) = (Some(loudness), Some(Tab::Mixer));
        app.tours.lessons = vec![lesson];
        app.start.close();
        let mut h = large(app);
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Sounds and mixes")
            .click();
        h.run();
        h.state_mut().dock = DockState::new(vec![Tab::Mixer]);
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        let hole = tours::Tours::shown(&h.ctx).1.expect("a spotlight");
        let readout = h
            .get_by_label("Loudness —, largest limiter reduction —")
            .rect();
        assert!(hole.contains_rect(readout), "{hole:?} holds {readout:?}");
        let ceiling = h
            .get_by_role_and_label(Role::Slider, "Limiter ceiling")
            .rect();
        assert!(
            !hole.contains(ceiling.center()),
            "the Ceiling isn't spotlit"
        );
    }

    #[test]
    fn each_sound_and_mix_spot_opens_its_own_controls_and_its_check_says_what_to_change() {
        use egui_kittest::kittest::NodeT;
        let data = std::env::temp_dir().join(format!("synth-spots-{}", std::process::id()));
        let mut app = App::new(no_output, NO_PORTS, None, Some(data.clone()));
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        app.editor.answer_dialogs_in_tests();
        app.tours.lessons = vec![lessons::tests::sounds_and_mixes()];
        app.start.close();
        let mut h = large(app);
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Sounds and mixes")
            .click();
        h.run();
        // Sound gets the whole dock, room for every section; the Mixer joins it.
        h.state_mut().dock = DockState::new(vec![Tab::Sound]);
        h.run();
        // A control in each step's spot: the step spotlights it, and every other step
        // keeps it shut for a screen reader.
        let spots: [(Role, &str); 17] = [
            (Role::Canvas, "Harmonics keyframe 1"),
            (Role::RadioButton, "Keyframe 1"),
            (Role::Canvas, "Morph envelope"),
            (Role::Canvas, "Pitch envelope"),
            (Role::Switch, "Noise"),
            (Role::Switch, "Partials"),
            (Role::Switch, "Tone filter"),
            (Role::Slider, "Detune"),
            (Role::ComboBox, "Category"),
            (Role::Button, "Lead EQ settings"),
            (Role::Button, "Lead compressor settings"),
            (Role::Slider, "Reverb size"),
            (Role::Slider, "Delay feedback"),
            (Role::Slider, "Master gain"),
            (Role::Slider, "Limiter ceiling"),
            (Role::Slider, "Lead gain"),
            (Role::Slider, "Lead pan"),
        ];
        let begun = |h: &mut Harness<'_, App>, step: usize, says: &str| {
            assert_eq!(lesson_at(h), Some((0, step)));
            h.get_by_label(says);
            let (role, name) = spots[step];
            let own = h.get_by_role_and_label(role, name).rect();
            let hole = tours::Tours::shown(&h.ctx).1.expect("a spotlight");
            assert!(hole.contains(own.center()), "{name} spotlit");
            for (i, &(role, other)) in spots.iter().enumerate() {
                // The Limiter is the Master strip's.
                if i == step || (step, i) == (13, 14) {
                    continue;
                }
                if let Some(node) = h.query_by_role_and_label(role, other) {
                    let shut = node.accesskit_node().is_disabled();
                    assert!(shut, "{other} shut in step {}", step + 1);
                }
            }
        };
        let done = |h: &mut Harness<'_, App>| {
            h.get_by_label(tours::DONE);
            card_button(h, "Next");
        };
        let set = |h: &mut Harness<'_, App>, role: Role, name: &str, value: f64| {
            let node = h.get_by_role_and_label(role, name);
            assert!(!node.accesskit_node().is_disabled(), "{name} open");
            node.set_value_accesskit(value);
            h.run();
        };
        let lead = |h: &Harness<'_, App>| h.state().project.tracks()[0].instrument.clone();

        // 1, the harmonic bars: outside them a click does nothing; their zoom works by
        // the mouse, and a drag raises harmonic 3.
        begun(&mut h, 0, "Harmonic 3 is off. Drag its bar up.");
        let refused = |h: &mut Harness<'_, App>, role: Role, name: &str| {
            let card = tours::Tours::shown(&h.ctx).0.expect("the card shows");
            let rect = h.get_by_role_and_label(role, name).rect();
            assert!(!card.intersects(rect), "{name} under the card");
            h.get_by_role_and_label(role, name).click();
            h.run();
            h.get_by_label(tours::REFUSED_LESSON);
        };
        refused(&mut h, Role::Switch, "Tone filter");
        assert!(lead(&h).filter.is_none());
        let bars = "Harmonics keyframe 1";
        let at = bar_pos(&h.ctx, bars, 3, -20.0);
        h.get_by_label("Zoom in on the curve").click();
        h.run();
        assert_ne!(bar_pos(&h.ctx, bars, 3, -20.0), at, "zoomed in");
        h.get_by_label("Fit").click();
        h.run();
        let (from, to) = (
            bar_pos(&h.ctx, bars, 3, -50.0),
            bar_pos(&h.ctx, bars, 3, -6.0),
        );
        drag(&mut h, from, to);
        // The canvases take only the pointer; a screen reader reads them as working.
        let open = |h: &Harness<'_, App>, name: &str| {
            let node = h.get_by_role_and_label(Role::Canvas, name);
            assert!(!node.accesskit_node().is_disabled(), "{name} open");
        };
        open(&h, bars);
        done(&mut h);
        // 2, the keyframes: Curve over the wave editor by the mouse, + by a screen reader.
        let curve = "Keyframe 1 is made of harmonics. Choose Curve over the wave.";
        begun(&mut h, 1, curve);
        h.get_by_role_and_label(Role::RadioButton, "Curve").click();
        h.run();
        h.get_by_label("Click + to add a second keyframe.");
        h.get_by_label("Add keyframe").click_accesskit();
        h.run();
        assert_eq!(shown_sound(&h).waves().len(), 2);
        done(&mut h);
        // 3 and 4, the Morph and Pitch envelopes: a point added by a double-click.
        for (step, name) in [(2, "Morph"), (3, "Pitch")] {
            let envelope = format!("{name} envelope");
            begun(
                &mut h,
                step,
                &format!("Double-click the {envelope} to add a point."),
            );
            let centre = h
                .get_by_role_and_label(Role::Canvas, &envelope)
                .rect()
                .center();
            double_click_at(&mut h, centre);
            open(&h, &envelope);
            done(&mut h);
        }
        // 5, Noise: on by the mouse; Follows amp off by a screen reader.
        begun(&mut h, 4, "Noise is off. Switch Noise on.");
        h.get_by_role_and_label(Role::Switch, "Noise").click();
        h.run();
        h.get_by_role_and_label(Role::Switch, "Follows amp")
            .click_accesskit();
        h.run();
        assert!(!shown_sound(&h).noise.as_ref().unwrap().follows_amp);
        done(&mut h);
        // 6, Partials: on by a screen reader; a ratio typed in by one too.
        begun(&mut h, 5, "Partials are off. Switch Partials on.");
        h.get_by_role_and_label(Role::Switch, "Partials")
            .click_accesskit();
        h.run();
        set(&mut h, Role::SpinButton, "Partial ratio", 2.76);
        let partials = shown_sound(&h).partials.clone().unwrap();
        assert_eq!(partials.partials()[0].ratio, 2.76);
        done(&mut h);
        // 7, the tone filter: on, and High-pass from its Type's menu, by the mouse; the
        // Cutoff turned down by a screen reader.
        begun(&mut h, 6, "The Tone filter is off. Switch it on.");
        h.get_by_role_and_label(Role::Switch, "Tone filter").click();
        h.run();
        h.get_by_label("The Cutoff is at 2.0 kHz. Turn it down under 1.0 kHz.");
        h.get_by_label("Tone filter type").click();
        h.run();
        h.get_by_label("High-pass").click();
        h.run();
        assert_eq!(lead(&h).filter.as_ref().unwrap().mode, FilterMode::HighPass);
        set(&mut h, Role::Slider, "Cutoff", 800.0);
        done(&mut h);
        // 8, the voice: Unison 3 by the mouse; Detune and Legato by a screen reader.
        begun(&mut h, 7, "The Unison is at 1. Set it to 3.");
        h.get_by_label("Unison 3").click();
        h.run();
        h.get_by_label("The Detune is at 0 ct. Turn it up over 10 ct.");
        h.get_by_role_and_label(Role::Switch, "Legato")
            .click_accesskit();
        h.run();
        assert!(lead(&h).voice.legato);
        set(&mut h, Role::Slider, "Detune", 12.0);
        done(&mut h);
        // 9, the name: Category from its menu by the mouse; Save as… by a screen reader,
        // into My instruments.
        begun(
            &mut h,
            8,
            "Save your sound into My instruments with Save as….",
        );
        h.get_by_role_and_label(Role::ComboBox, "Category").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Keys").click();
        h.run();
        assert_eq!(lead(&h).category, Category::Keys);
        h.get_by_role_and_label(Role::Button, "Save as…")
            .click_accesskit();
        h.run();
        let mine = data.join(library::MY_INSTRUMENTS);
        crate::file_menu::tests::pick_in_dialog(Some(mine.join("Plain.json")));
        h.run();
        assert_eq!(h.state().saved.as_ref().unwrap().name, "Plain");
        done(&mut h);

        // 10, each strip's EQ: the Mixer comes forward; outside the step a click does
        // nothing. The Bass's EQ opens by the mouse, and a screen reader sets its Low cut.
        begun(
            &mut h,
            9,
            "The Bass EQ's Low cut is off. Click its EQ and tick Low cut.",
        );
        assert!(shows(&h, Tab::Mixer));
        refused(&mut h, Role::Button, "Master EQ");
        assert!(h.state().project.master_bus().eq.on);
        h.get_by_role_and_label(Role::Button, "Bass EQ settings")
            .click();
        h.run();
        h.get_by_role_and_label(Role::CheckBox, "Low cut")
            .click_accesskit();
        h.run();
        h.get_by_label("The Bass Low cut is at 80 Hz. Turn it up over 150 Hz.");
        set(&mut h, Role::Slider, "Low cut frequency", 200.0);
        h.key_press(Key::Escape);
        h.run();
        done(&mut h);
        // 11, the compressor: on by the mouse; its settings by a screen reader.
        begun(&mut h, 10, "The Lead compressor is off. Switch it on.");
        h.get_by_role_and_label(Role::Button, "Lead compressor")
            .click();
        h.run();
        h.get_by_label("The Lead's Threshold is at −18.0 dB. Turn it down under −30.0 dB.");
        h.get_by_role_and_label(Role::Button, "Lead compressor settings")
            .click_accesskit();
        h.run();
        set(&mut h, Role::Slider, "Threshold", -36.0);
        h.key_press(Key::Escape);
        h.run();
        done(&mut h);
        // 12, the Reverb: Decay dragged up by the mouse; Size by a screen reader.
        begun(
            &mut h,
            11,
            "The Reverb's Size is at 50 %. Turn it up over 80 %.",
        );
        let decay = h.get_by_role_and_label(Role::Slider, "Reverb decay").rect();
        drag(&mut h, decay.center(), decay.center() - vec2(0.0, 30.0));
        assert!(h.state().project.returns().reverb.params.decay_s > 1.8);
        set(&mut h, Role::Slider, "Reverb size", 0.9);
        done(&mut h);
        // 13, the Delay: a quarter note from its Time's menu by the mouse; Ping-pong by a
        // screen reader.
        begun(
            &mut h,
            12,
            "The Delay's Time is a dotted 1/8. Pick 1/4 from its menu.",
        );
        h.get_by_role_and_label(Role::Switch, "Delay ping-pong")
            .click_accesskit();
        h.run();
        assert!(h.state().project.returns().delay.params.ping_pong);
        h.get_by_role_and_label(Role::ComboBox, "Delay time")
            .click();
        h.run();
        h.get_by_label("1/4").click();
        h.run();
        done(&mut h);
        // 14, the Master strip: its EQ off by the mouse; its gain by a screen reader.
        begun(
            &mut h,
            13,
            "The Master gain is at 0.0 dB. Turn it down under −3.0 dB.",
        );
        h.get_by_role_and_label(Role::Button, "Master EQ").click();
        h.run();
        assert!(!h.state().project.master_bus().eq.on);
        set(&mut h, Role::Slider, "Master gain", -6.0);
        done(&mut h);
        // 15, the Limiter: its Ceiling dragged up by the mouse, then down by a screen
        // reader.
        begun(
            &mut h,
            14,
            "The Limiter's Ceiling is at −1.0 dB. Turn it down under −3.0 dB.",
        );
        let ceiling = h
            .get_by_role_and_label(Role::Slider, "Limiter ceiling")
            .rect();
        drag(&mut h, ceiling.center(), ceiling.center() - vec2(0.0, 20.0));
        assert!(h.state().project.master_bus().limiter.ceiling_db > -1.0);
        set(&mut h, Role::Slider, "Limiter ceiling", -4.0);
        done(&mut h);
        // 16 and 17, every strip's fader and pan, not only the first's: the Bass's by the
        // mouse, the Drums' by a screen reader, while the other strips' pans and faders
        // stay shut.
        let drag_down = |h: &mut Harness<'_, App>, name: &str, by: f32| {
            let control = h.get_by_role_and_label(Role::Slider, name).rect();
            drag(h, control.center(), control.center() + vec2(0.0, by));
        };
        let track = |h: &Harness<'_, App>, i: usize| h.state().project.tracks()[i].clone();
        begun(
            &mut h,
            15,
            "The Bass gain is at 0.0 dB. Turn it down under −3.0 dB.",
        );
        for shut in ["Bass pan", "Drums pan"] {
            let node = h.get_by_role_and_label(Role::Slider, shut);
            assert!(node.accesskit_node().is_disabled(), "{shut} shut");
        }
        drag_down(&mut h, "Bass gain", 60.0);
        assert!(track(&h, 1).gain_db < 0.0, "the Bass's fader moved");
        set(&mut h, Role::Slider, "Drums gain", -6.0);
        set(&mut h, Role::Slider, "Bass gain", -6.0);
        done(&mut h);
        begun(&mut h, 16, "The Bass pan is at 0 %. Turn it up over 30 %.");
        for shut in ["Bass gain", "Drums gain"] {
            let node = h.get_by_role_and_label(Role::Slider, shut);
            assert!(node.accesskit_node().is_disabled(), "{shut} shut");
        }
        drag_down(&mut h, "Bass pan", -40.0);
        assert!(track(&h, 1).pan > 0.0, "the Bass's pan moved");
        set(&mut h, Role::Slider, "Drums pan", 0.5);
        set(&mut h, Role::Slider, "Bass pan", 0.5);
        h.get_by_label(tours::DONE);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_tours_animated_scroll_to_the_master_strip_moves_every_strip_with_it() {
        let mut app = no_audio();
        let mut lesson = lessons::tests::sounds_and_mixes();
        let limiter = lesson.steps.iter().position(|s| s.heading == "Limiter");
        lesson.steps.drain(..limiter.expect("a limiter step"));
        app.tours.lessons = vec![lesson];
        app.start.close();
        // Frames a 60th of a second apart, so the tour's scroll animates over several.
        let mut h = Harness::builder()
            .with_size(vec2(1440.0, 900.0))
            .with_step_dt(1.0 / 60.0)
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Sounds and mixes")
            .click();
        h.run();
        h.state_mut().dock = DockState::new(vec![Tab::Mixer]);
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        // The master's meter ends higher than a track's, over its limiter's reduction.
        let meter = |h: &Harness<'_, App>, name: &str| {
            h.get_by_role_and_label(Role::Meter, name).rect().bottom()
        };
        let raised = meter(&h, "Lead level") - meter(&h, "Master level");
        // Too short for the Limiter: the step scrolls to it, as tours do, animated; the
        // master strip stays level with the others in every frame on the way.
        // The Lead's EQ, at the strips' top, moves only as they scroll.
        let eq = |h: &Harness<'_, App>| h.get_by_label("Lead EQ settings").rect().top();
        let start = eq(&h);
        h.set_size(vec2(1440.0, 330.0));
        let (mut moving, mut last) = (0, start);
        for _ in 0..60 {
            h.step();
            let lead = meter(&h, "Lead level");
            assert_eq!(lead - meter(&h, "Master level"), raised, "level");
            moving += usize::from(eq(&h) != last);
            last = eq(&h);
        }
        assert!(last < start, "the strips scrolled");
        assert!(
            moving > 1,
            "over more than one frame, as tours scroll: {moving}"
        );
        let ceiling = h
            .get_by_role_and_label(Role::Slider, "Limiter ceiling")
            .rect();
        assert!(
            h.ctx.content_rect().contains_rect(ceiling),
            "{ceiling:?} in sight"
        );
    }

    #[test]
    fn in_a_narrow_mixer_a_later_strip_scrolled_to_stays_and_works_in_its_step() {
        use egui_kittest::kittest::NodeT;
        let mut app = no_audio();
        let mut lesson = lessons::tests::sounds_and_mixes();
        // From the faders' step on.
        let faders = lesson.steps.iter().position(|s| s.heading == "Faders");
        lesson.steps.drain(..faders.expect("a faders step"));
        app.tours.lessons = vec![lesson];
        app.start.close();
        let mut h = large(app);
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Sounds and mixes")
            .click();
        h.run();
        // The Mixer alone, in a window too narrow for every strip.
        const WIDTH: f32 = 520.0;
        h.state_mut().dock = DockState::new(vec![Tab::Mixer]);
        h.set_size(vec2(WIDTH, 900.0));
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        // The pane's left edge, just left of the first strip's fader.
        let lead = h.get_by_role_and_label(Role::Slider, "Lead gain").rect();
        let pane = lead.left() - 30.0;
        let in_sight = |h: &Harness<'_, App>, name: &str| {
            let rect = h.get_by_role_and_label(Role::Slider, name).rect();
            rect.left() >= pane && rect.right() <= WIDTH
        };
        assert!(in_sight(&h, "Lead gain"), "the step shows the first strip");
        assert!(
            !in_sight(&h, "Drums gain"),
            "the Mixer is too narrow for every strip"
        );
        // The wheel over the Lead's fader, a control of the step, scrolls the Mixer along
        // to the Drums strip, which stays there frame after frame.
        h.hover_at(lead.center());
        h.run();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-200.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.run();
        assert!(h.query_by_label(tours::REFUSED_LESSON).is_none());
        for _ in 0..8 {
            h.step();
        }
        h.run();
        assert!(in_sight(&h, "Drums gain"), "the Drums strip stays in sight");
        assert!(!in_sight(&h, "Lead gain"));
        // Its fader works, by the mouse.
        let drums = h.get_by_role_and_label(Role::Slider, "Drums gain").rect();
        drag(&mut h, drums.center(), drums.center() + vec2(0.0, 60.0));
        assert!(
            h.state().project.tracks()[2].gain_db < 0.0,
            "the Drums' fader moved"
        );
        assert!(in_sight(&h, "Drums gain"));
        let node = h.get_by_role_and_label(Role::Slider, "Drums gain");
        assert!(!node.accesskit_node().is_disabled());
    }

    #[test]
    fn the_computer_keyboard_plays_only_for_a_step_that_plays_notes() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        // An explanation: A plays nothing, and the card says why.
        h.key_press(Key::A);
        h.run();
        assert_eq!(h.state().heard.count(), 0);
        h.get_by_label(tours::REFUSED_LESSON);
        // Play C major, at the key strip: A plays C.
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        card_button(&mut h, "Skip");
        assert_eq!(lesson_at(&h), Some((0, 3)));
        h.key_press(Key::A);
        h.run();
        assert_eq!(h.state().heard.count(), 1);
    }

    #[test]
    fn a_control_under_an_open_menu_stays_dimmed_for_a_screen_reader() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        h.get_by_label("Help").click();
        h.run();
        // The base layer's controls the Help menu covers.
        use egui_kittest::kittest::NodeT;
        let mut menu = h.get_by_label("Send feedback…");
        while menu.accesskit_node().role() != Role::Menu {
            menu = menu.parent().expect("in a menu");
        }
        let menu = menu.accesskit_node().locate().0;
        let in_menu = |n: &egui_kittest::Node<'_>| {
            let mut n = n.parent();
            while let Some(at) = n {
                if at.accesskit_node().locate().0 == menu {
                    return true;
                }
                n = at.parent();
            }
            false
        };
        let focusable = || {
            h.query_all_by(|n| {
                n.data().supports_action(egui::accesskit::Action::Focus) && n.label().is_some()
            })
        };
        let area =
            (focusable().filter(in_menu)).fold(egui::Rect::NOTHING, |r, n| r.union(n.rect()));
        let covered: Vec<_> = focusable()
            .filter(|n| area.contains(n.rect().center()) && !in_menu(n))
            .map(|n| (n.accesskit_node().locate().0, n.accesskit_node().label()))
            .collect();
        assert!(!covered.is_empty(), "something under the menu");
        for (id, name) in covered {
            let node = h.get_by(move |n| n.locate().0 == id);
            assert!(node.accesskit_node().is_disabled(), "{name:?} dimmed");
            node.focus();
            h.run();
            assert!(
                !h.get_by(move |n| n.locate().0 == id).is_focused(),
                "{name:?} takes no focus"
            );
        }
        assert_eq!(lesson_at(&h), Some((0, 0)));
    }

    #[test]
    fn a_screen_reader_scrolls_nothing_outside_the_step() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        // Asked of the Learn tab's heading's text, which takes no action, the scroll is
        // refused.
        use egui_kittest::kittest::NodeT;
        let row = h
            .get_by_role_and_label(Role::Button, "Major and minor")
            .rect();
        let text = (h.query_all_by_role(Role::TextRun))
            .find(|n| n.rect().left() >= row.left() && n.rect().bottom() <= row.top())
            .map(|n| n.accesskit_node().locate().0)
            .expect("the Learn tab's heading");
        h.get_by(move |n| n.locate().0 == text).scroll_down();
        h.run();
        h.get_by_label(tours::REFUSED_LESSON);
        // Asked of an instrument further down, the Library stays put.
        h.state_mut().dock = DockState::new(vec![Tab::Library]);
        h.run();
        let organ = |h: &Harness<'_, App>| h.get_by_label("Organ").rect();
        let at = organ(&h);
        for _ in 0..3 {
            h.get_by_label("Organ").scroll_down();
            h.run();
        }
        assert_eq!(organ(&h), at);
    }

    #[test]
    fn a_turn_of_the_wheel_outside_the_step_does_nothing_and_says_why() {
        let mut h = window(with_lesson(no_audio()));
        start_lesson(&mut h);
        // No pointer moved since the lesson began: the wheel is where the pointer was, on
        // the Learn tab.
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.run();
        h.get_by_label(tours::REFUSED_LESSON);
    }

    #[test]
    fn a_new_steps_target_works_in_the_first_frame_after_next() {
        let mut app = with_lesson(no_audio());
        app.start.close();
        let mut h = sized(app, DEFAULT_WINDOW);
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        h.state_mut().roll.top = 70.0;
        h.key_press(Key::Num2);
        h.run();
        card_button(&mut h, "The second");
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        let at = pos2(roll.left() + 30.0, roll.top() + 9.5 * 14.0);
        h.hover_at(at);
        h.run();
        // Next, then at once a click in the grid, the next step's target.
        h.get_by_role_and_label(Role::Button, "Next").click();
        h.step();
        assert_eq!(lesson_at(&h), Some((0, 2)));
        press_and_release(&mut h, at);
        h.step();
        h.run();
        assert_eq!(track_notes(&h, 0).len(), 1, "the note is written");
        assert!(h.query_by_label(tours::REFUSED_LESSON).is_none());
    }

    #[test]
    fn a_drag_does_the_step_only_once_let_go_and_the_step_waits_for_next() {
        let mut app = with_lesson(no_audio());
        app.start.close();
        let mut h = sized(app, DEFAULT_WINDOW);
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        // C4 and E4, then A4: Am/C. A4 dragged down to G4 makes C major as it passes.
        h.state_mut().roll.top = 70.0;
        h.key_press(Key::Num2);
        h.run();
        for rows in [9.0, 5.0, 0.0] {
            click_in_roll(&mut h, PPQ / 4, rows);
        }
        h.get_by_label("Those notes make Am/C. Try C, E and G.");
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
        // The middle of the note, clear of its right edge, which would resize it.
        let view = h.state().roll.clone();
        let x = roll.left() + (f64::from(PPQ / 4 + PPQ / 8) - view.left) as f32 * view.zoom;
        let at = |rows: f32| pos2(x, roll.top() + (rows + 0.5) * 14.0);
        h.hover_at(at(0.0));
        h.step();
        h.drag_at(at(0.0));
        h.step();
        for i in 1..=8 {
            h.hover_at(at(2.0 * i as f32 / 8.0));
            h.step();
        }
        for _ in 0..4 {
            h.step();
        }
        let keys: Vec<u8> = track_notes(&h, 0).iter().map(|n| n.key).collect();
        assert!(keys.contains(&67), "G4 under the pointer: {keys:?}");
        assert_eq!(h.state().tours.step_done(), None, "not while held");
        h.drop_at(at(2.0));
        h.run();
        assert_eq!(
            h.state().tours.step_done(),
            Some("C, E and G together: that's C major.")
        );
        // Done, it waits for Next however long.
        for _ in 0..5 {
            h.step();
        }
        assert_eq!(lesson_at(&h), Some((0, 2)));
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 3)));
    }

    #[test]
    fn a_step_done_before_it_begins_says_so_and_waits_for_next() {
        let mut app = with_lesson(no_audio());
        app.start.close();
        let mut h = sized(app, DEFAULT_WINDOW);
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        h.state_mut().roll.top = 70.0;
        h.key_press(Key::Num2);
        h.run();
        for rows in [9.0, 5.0, 2.0] {
            click_in_roll(&mut h, PPQ / 4, rows);
        }
        card_button(&mut h, "Next");
        assert_eq!(lesson_at(&h), Some((0, 3)));
        // Back to it, the chord already there: done at once, not skipped.
        card_button(&mut h, "Back");
        assert_eq!(lesson_at(&h), Some((0, 2)));
        h.get_by_label("C, E and G together: that's C major.");
        for _ in 0..5 {
            h.step();
        }
        assert_eq!(lesson_at(&h), Some((0, 2)), "it waits for Next");
    }

    #[test]
    fn the_start_screen_help_and_the_learn_tab_list_first_music_with_its_progress() {
        let mut h = launched(no_audio());
        h.get_by_label("Lessons: First music");
        h.get_by_role_and_label(Role::Button, "Close").click();
        h.run();
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("First music").click();
        h.run();
        h.get_by_role_and_label(Role::Button, "Beat and tempo")
            .click();
        h.run();
        assert_eq!(lesson_at(&h), Some((0, 0)));
        card_button(&mut h, "Next");
        card_button(&mut h, "Exit");
        h.get_by_role_and_label(Role::Button, "Learn").click();
        h.run();
        h.get_by_label("First music");
        let names: Vec<&str> = h.state().tours.lessons.iter().map(|l| l.name).collect();
        assert_eq!(
            names.len(),
            53,
            "First music's ten, Songwriting's twelve, Making sounds' twelve, Mixing's seven, \
             then Further's twelve"
        );
        assert_eq!(names.last(), Some(&LAST_LESSON));
        for name in names {
            h.get_by_role_and_label(Role::Button, name);
        }
        h.get_by_label("Songwriting");
        h.get_by_label("Making sounds");
        h.get_by_label("Mixing");
        h.get_by_label("Further");
        assert_eq!(h.state().tours.lesson_done(0), 1, "how far it got");
    }

    /// Tier 1's lessons, each driven to its end (beta design §6.8).
    mod first_music;

    /// Tier 2's lessons, each driven to its end (beta design §6.8).
    mod songwriting;

    /// Tier 3's Making sounds lessons, each driven to its end (v0.3 design §4).
    mod making_sounds;

    /// Tier 3's Mixing lessons, each driven to its end (v0.3 design §4).
    mod mixing;

    /// Tier 4's lessons, each driven to its end (v0.5 design §5).
    mod further;

    /// The last lesson the Learn tab, the start screen and Help list.
    const LAST_LESSON: &str = "A tune with all of it";

    /// The Microsoft Store's screenshots, rendered into `docs/screenshots/` by hand.
    mod screenshots;

    // -----------------------------------------------------------------------------------
    // The keyboard, accessible names and motion (MVP design §2.2, §2.3)

    /// A node in the AccessKit tree, the same from frame to frame.
    type NodeId = egui::accesskit::NodeId;

    /// Each node of `scope`'s layer (the sheet or menu holding the node labelled so), or of the
    /// whole window, that takes the focus or a click: its id, its role and name, and
    /// whether Tab should reach it, as a control that takes the focus and isn't disabled
    /// (WCAG leaves disabled controls out of the order).
    fn controls(h: &Harness<'_, App>, scope: Option<&str>) -> Vec<(NodeId, String, bool)> {
        use egui::accesskit::Action;
        use egui_kittest::kittest::{AccessKitNode, NodeT};
        let takes = |n: &AccessKitNode<'_>| {
            let data = n.data();
            data.supports_action(Action::Focus) || data.supports_action(Action::Click)
        };
        let own = |n: &egui_kittest::Node<'_>| {
            let a = n.accesskit_node();
            let named = a.label().is_some_and(|l| !l.trim().is_empty());
            // A label's text is its value, and egui's scroll bars scroll what they are in.
            let needs_name = !matches!(a.role(), Role::Label | Role::ScrollBar);
            let name = match (named, needs_name) {
                (false, true) => format!("{:?} UNNAMED at {:?}", a.role(), n.rect()),
                _ => format!("{:?} {:?}", a.role(), a.label().unwrap_or_default()),
            };
            let stop = a.data().supports_action(Action::Focus) && !a.is_disabled();
            (a.locate().0, name, stop)
        };
        match scope {
            None => h.query_all_by(takes).map(|n| own(&n)).collect(),
            Some(label) => {
                let mut layer = h.get_by_label(label);
                // A menu sits under its button, in the window's layer.
                while layer.accesskit_node().role() != Role::Menu
                    && let Some(parent) = layer.parent()
                    && parent.parent().is_some()
                {
                    layer = parent;
                }
                layer.query_all_by(takes).map(|n| own(&n)).collect()
            }
        }
    }

    /// The node with the keyboard's focus.
    fn focused_node(h: &Harness<'_, App>) -> Option<NodeId> {
        use egui_kittest::kittest::NodeT;
        let mut focused = h.query_all_by(|n| n.is_focused());
        focused.next().map(|n| n.accesskit_node().locate().0)
    }

    /// Tabs round `h` from its first control back to it, then back again with Shift+Tab:
    /// a round reaches every control of `scope` once and nothing outside it, without
    /// getting stuck, and Shift+Tab goes back the same way. Every control has a name.
    fn tab_round(h: &mut Harness<'_, App>, scope: Option<&str>, view: &str) {
        let controls = controls(h, scope);
        let unnamed: Vec<_> = (controls.iter())
            .filter(|c| c.1.contains("UNNAMED"))
            .map(|c| &c.1)
            .collect();
        assert!(unnamed.is_empty(), "{view}: {unnamed:?}");
        let stops: BTreeMap<NodeId, &String> = (controls.iter())
            .filter(|c| c.2)
            .map(|c| (c.0, &c.1))
            .collect();
        let press = |h: &mut Harness<'_, App>, modifiers| {
            h.key_press_modifiers(modifiers, Key::Tab);
            h.run();
            focused_node(h).unwrap_or_else(|| panic!("{view}: the focus went"))
        };
        let first = press(h, Modifiers::NONE);
        let mut round = vec![first];
        loop {
            let next = press(h, Modifiers::NONE);
            if next == first {
                break;
            }
            round.push(next);
            let name = stops.get(&next).map_or("a node", |n| n.as_str());
            assert!(round.len() <= stops.len() + 1, "{view}: stuck at {name}");
        }
        let reached: BTreeSet<NodeId> = round.iter().copied().collect();
        assert_eq!(
            reached.len(),
            round.len(),
            "{view}: a control twice in a round"
        );
        let missed: Vec<_> = (stops.iter())
            .filter(|(id, _)| !reached.contains(id))
            .map(|(_, name)| name)
            .collect();
        assert!(missed.is_empty(), "{view}: not reached: {missed:?}");
        let outside = reached.iter().filter(|id| !stops.contains_key(id)).count();
        assert_eq!(outside, 0, "{view}: Tab reached what it shouldn't");
        let back: Vec<_> = (0..round.len())
            .map(|_| press(h, Modifiers::SHIFT))
            .collect();
        let mut expected: Vec<_> = round[1..].iter().rev().copied().collect();
        expected.push(first);
        assert_eq!(back, expected, "{view}: Shift+Tab goes back another way");
    }

    /// The window at 1440×900, the start screen closed, showing `tabs` alone if given.
    fn large_with(tabs: Option<Vec<Tab>>) -> Harness<'static, App> {
        let mut app = no_audio();
        app.start.close();
        if let Some(tabs) = tabs {
            app.dock = DockState::new(tabs);
        }
        large(app)
    }

    #[test]
    fn tab_and_shift_tab_reach_every_control_of_each_view_once_a_round_and_all_are_named() {
        // The transport bar, the track list, the Library's rows, Arrange and the Piano roll.
        tab_round(&mut large_with(None), None, "Compose");
        tab_round(
            &mut large_with(Some(vec![Tab::Library])),
            None,
            "Library cards",
        );
        tab_round(&mut mixer_window(no_audio()), None, "Mixer");
        let mut h = sound_window();
        for switch in ["Partials", "Noise", "Tone filter"] {
            h.get_by_role_and_label(Role::Switch, switch).click();
            h.run();
        }
        tab_round(&mut h, None, "Sound");
        tab_round(&mut learn_window(), None, "Learn");
    }

    #[test]
    fn tab_and_shift_tab_reach_every_item_of_an_open_menu_settings_and_the_tour_card() {
        for menu in ["File", "Edit", "View", "Help"] {
            let mut h = large_with(None);
            h.get_by_label(menu).click();
            h.run();
            tab_round(&mut h, None, menu);
        }
        let mut h = large_with(None);
        open_settings(&mut h);
        tab_round(&mut h, None, "Settings");
        let mut h = large_with(None);
        start_tour(&mut h, "First notes");
        h.get_by_role_and_label(Role::Button, "Skip");
        tab_round(&mut h, None, "Tour card");
        // A lesson's question, with its Listen and answer buttons, and its recap's link.
        let mut h = learn_window();
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        tab_round(&mut h, None, "Lesson question");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        card_button(&mut h, "Skip");
        card_button(&mut h, "Skip");
        tab_round(&mut h, None, "Lesson recap");
    }

    #[test]
    fn tab_and_shift_tab_stay_in_each_sheet_and_reach_its_every_control() {
        tab_round(&mut large(no_audio()), Some("Create"), "Start screen");
        let mut h = large_with(None);
        h.state_mut().shortcuts = true;
        h.run();
        tab_round(&mut h, Some("Close"), "Shortcut overview");
        let mut h = large_with(None);
        h.get_by_label("Add track").click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::N);
        h.run();
        tab_round(&mut h, Some("Don't save"), "Unsaved changes");
        tab_round(&mut feedback_sheet(), Some("Cancel"), "Send feedback");
        tab_round(&mut crash_sheet(), Some("Don't send"), "Crash report");
    }

    /// The window with Help → Send feedback… open, a message written.
    fn feedback_sheet() -> Harness<'static, App> {
        let mut h = large_with(None);
        h.state_mut().feedback.open();
        h.run();
        write_in(&mut h, Role::MultilineTextInput, "Message", "Hello");
        h
    }

    /// The window as it launches after a crash.
    fn crash_sheet() -> Harness<'static, App> {
        let mut app = no_audio();
        app.start.close();
        let report = report::Report::crash("thread 'main' panicked: boom", "0: main\n");
        app.crash_sheet = CrashSheet::new(vec![(PathBuf::from("crash.json"), report)]);
        large(app)
    }

    /// The controls with no tooltip of their own, by role and name, each with its reason.
    const NO_TOOLTIP: [(&str, &str); 14] = [
        // egui lets you select a label's text, so a label takes clicks.
        ("Label \"\"", "text, not a control"),
        (
            "ScrollBar \"\"",
            "egui's scroll bar: the app has no hold on it",
        ),
        (
            "Splitter \"Resize panel\"",
            "egui's side panel edge: the app has no hold on it; its cursor shows it resizes",
        ),
        (
            "Splitter \"Resize panes\"",
            "egui_dock's edge between panes: the app has no hold on it; its cursor shows \
             it resizes",
        ),
        (
            "Button \"Close tab\"",
            "egui_dock's × on a tab, which it gives the app no hold on",
        ),
        (
            "Button \"Close window\"",
            "egui's × on a window such as Settings, which it gives the app no hold on",
        ),
        (
            "TitleBar \"Settings\"",
            "egui's title bar of the Settings window, which moves it",
        ),
        // egui hides tooltips while a menu of the same layer is open.
        (
            "Button \"Layout\"",
            "View's submenu: it opens as soon as it is hovered, showing what it holds",
        ),
        ("Button \"Transpose\"", "Edit's submenu: as Layout"),
        (
            "Button \"First music\"",
            "Help's submenu of lessons: as Layout",
        ),
        (
            "Button \"Songwriting\"",
            "Help's submenu of lessons: as Layout",
        ),
        (
            "Button \"Making sounds\"",
            "Help's submenu of lessons: as Layout",
        ),
        ("Button \"Mixing\"", "Help's submenu of lessons: as Layout"),
        ("Button \"Further\"", "Help's submenu of lessons: as Layout"),
    ];

    /// Rests the pointer on each control of `scope`, as [`controls`] finds them, and
    /// checks a tooltip opens under it once the delay is over (MVP design §2.3); a canvas
    /// says how to use it on the right of the status bar instead (design §9). The
    /// controls in [`NO_TOOLTIP`] are passed by.
    fn tooltip_round(h: &mut Harness<'_, App>, scope: Option<&str>, view: &str) {
        use egui_kittest::kittest::NodeT;
        let tip = |n: egui_kittest::Node<'_>| n.query_all_by_role(Role::Tooltip).next().is_some();
        let mut missing = Vec::new();
        for (id, name, _) in controls(h, scope) {
            if NO_TOOLTIP.iter().any(|(exempt, _)| *exempt == name) {
                continue;
            }
            // From a spot holding nothing, as a pointer coming to rest on it would.
            h.hover_at(pos2(0.0, h.ctx.content_rect().bottom() - 1.0));
            h.run();
            h.get_by(move |n| n.locate().0 == id).scroll_to_me();
            h.run();
            let node = h.get_by(move |n| n.locate().0 == id);
            let role = node.accesskit_node().role();
            let at = node.rect();
            node.hover();
            let start = h.ctx.input(|i| i.time);
            let mut shown = false;
            // Twice the delay, at the harness's quarter- or sixtieth-second steps.
            while !shown && h.ctx.input(|i| i.time) - start < 1.0 {
                h.step();
                shown = match role {
                    Role::Canvas => actions::status_hint_now(&h.ctx)
                        .is_some_and(|hint| h.query_by_label(hint).is_some()),
                    // A slider's value shows the slider's tooltip.
                    Role::SpinButton if h.query_all_by_role(Role::Slider).any(tip) => true,
                    _ => tip(h.get_by(move |n| n.locate().0 == id)),
                };
            }
            if !shown {
                missing.push(format!("{name} at {at:?}"));
            }
        }
        assert!(
            missing.is_empty(),
            "{view}: no tooltip or hint: {missing:#?}"
        );
    }

    #[test]
    fn every_control_of_each_view_shows_a_tooltip_and_every_canvas_a_status_bar_hint() {
        // The menu bar, the transport bar, the track list, the Library's rows, Arrange, the
        // Piano roll and the status bar.
        tooltip_round(&mut large_with(None), None, "Compose");
        let mut library = large_with(Some(vec![Tab::Library]));
        tooltip_round(&mut library, None, "Library cards");
        tooltip_round(&mut mixer_window(no_audio()), None, "Mixer");
        let mut h = large_with(Some(vec![Tab::Sound]));
        for switch in ["Partials", "Noise", "Tone filter"] {
            h.get_by_role_and_label(Role::Switch, switch).click();
            h.run();
        }
        tooltip_round(&mut h, None, "Sound");
        tooltip_round(&mut learn_window(), None, "Learn");
    }

    #[test]
    fn every_control_of_each_sheet_menu_settings_and_the_tour_card_shows_a_tooltip() {
        tooltip_round(&mut large(no_audio()), Some("Create"), "Start screen");
        let mut h = large_with(None);
        h.state_mut().shortcuts = true;
        h.run();
        tooltip_round(&mut h, Some("Close"), "Shortcut overview");
        tooltip_round(&mut feedback_sheet(), Some("Cancel"), "Send feedback");
        tooltip_round(&mut crash_sheet(), Some("Don't send"), "Crash report");
        let menus = [
            ("File", Action::New),
            ("Edit", Action::SelectAll),
            ("View", Action::ResetLayout),
            ("Help", Action::About),
        ];
        for (menu, item) in menus {
            let mut h = large_with(None);
            h.get_by_label(menu).click();
            h.run();
            tooltip_round(&mut h, Some(item.label()), menu);
        }
        let mut h = large_with(None);
        open_settings(&mut h);
        tooltip_round(&mut h, Some("Reduce motion"), "Settings");
        let mut h = large_with(None);
        start_tour(&mut h, "First notes");
        tooltip_round(&mut h, Some("Skip"), "Tour card");
        let mut h = learn_window();
        start_lesson(&mut h);
        card_button(&mut h, "Next");
        tooltip_round(&mut h, Some("Skip"), "Lesson question");
        card_button(&mut h, "The second");
        card_button(&mut h, "Next");
        card_button(&mut h, "Skip");
        card_button(&mut h, "Skip");
        tooltip_round(&mut h, Some("Finish"), "Lesson recap");
    }

    /// The window at 1440×900 showing Learn alone, listing the test lesson.
    fn learn_window() -> Harness<'static, App> {
        let mut app = with_lesson(no_audio());
        app.start.close();
        app.dock = DockState::new(vec![Tab::Learn]);
        large(app)
    }

    #[test]
    fn enter_and_space_press_a_focused_button_each_press_one_undo_step() {
        let mut h = window(no_audio());
        let muted = |h: &Harness<'_, App>| h.state().project.tracks()[0].mute;
        h.get_by_label("Mute").focus();
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert!(muted(&h));
        // Space presses the button rather than playing.
        h.key_press(Key::Space);
        h.run();
        assert!(!muted(&h));
        // Ctrl+Z still undoes, a press at a time.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert!(muted(&h), "the second press is a step of its own");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert!(!muted(&h));
        assert!(h.get_by_label("Mute").is_focused());
    }

    #[test]
    fn the_arrows_turn_a_focused_knob_or_fader_as_one_undo_step_and_leave_the_notes_be() {
        let note = Note::new(0, PPQ, 60);
        let mut app = no_audio();
        app.project.track_mut(0).unwrap().add_note(note);
        app.history.clear(&app.project);
        app.roll.selected = vec![0];
        let mut h = mixer_window(app);
        let track = |h: &Harness<'_, App>| {
            let track = &h.state().project.tracks()[0];
            (track.pan, track.gain_db)
        };
        let (pan, gain) = track(&h);
        let press = |h: &mut Harness<'_, App>, key, times| {
            for _ in 0..times {
                h.key_press(key);
                h.run();
            }
        };
        h.get_by_label("Track 1 pan").focus();
        h.run();
        press(&mut h, Key::ArrowRight, 3);
        assert!(track(&h).0 > pan, "turned up");
        assert!(
            h.get_by_label("Track 1 pan").is_focused(),
            "the focus stays"
        );
        assert_eq!(notes(&h), [note], "no note nudged");
        h.get_by_label("Track 1 gain").focus();
        h.run();
        press(&mut h, Key::ArrowDown, 2);
        let turned = track(&h);
        assert!(turned.1 < gain, "turned down");
        // Each control's turn is one step.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(track(&h), (turned.0, gain));
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
        assert_eq!(track(&h), (pan, gain));
        // Escape gives the arrows back to the notes (Undo forgot the selection).
        h.state_mut().roll.selected = vec![0];
        press(&mut h, Key::Escape, 1);
        press(&mut h, Key::ArrowRight, 1);
        assert_ne!(notes(&h), [note], "nudged");
    }

    #[test]
    fn the_focused_piano_roll_leaves_its_keys_to_the_note_commands_and_enter_draws_nothing() {
        let note = Note::new(0, PPQ, 76);
        let mut h = window_with_notes(no_audio(), &[note]);
        h.state_mut().roll.selected = vec![0];
        h.state_mut().roll.tool = Tool::Draw;
        let empty = in_row_76(&h, 4 * PPQ);
        h.get_by_role_and_label(Role::Canvas, "Piano roll").focus();
        h.hover_at(empty);
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(notes(&h), [note], "no note drawn under the pointer");
        h.key_press(Key::ArrowRight);
        h.run();
        assert!(notes(&h)[0].start > 0, "nudged later");
        let roll = h.get_by_role_and_label(Role::Canvas, "Piano roll");
        assert!(roll.is_focused(), "the arrows leave the focus on the grid");
    }

    #[test]
    fn the_arrows_pick_the_next_or_last_zone_on_a_focused_zone_map() {
        let mut app = no_audio();
        app.project.track_mut(0).unwrap().instrument = Arc::new(two_zones());
        app.project_replaced();
        let mut h = sound_window_of(app);
        h.get_by_role_and_label(Role::Canvas, "Zone map").focus();
        h.run();
        h.key_press(Key::ArrowRight);
        h.run();
        assert_eq!(h.state().editor.zone(), 1);
        h.key_press(Key::ArrowRight);
        h.run();
        assert_eq!(h.state().editor.zone(), 1, "the last zone stays");
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(h.state().editor.zone(), 0);
    }

    #[test]
    fn with_motion_reduced_a_turn_of_the_wheel_scrolls_all_its_way_at_once() {
        let mut h = Harness::new_ui_state(
            |ui, scrolled: &mut Vec<f32>| scrolled.push(ui.input(|i| i.smooth_scroll_delta.y)),
            Vec::new(),
        );
        let mut app = no_audio();
        app.settings.reduce_motion = true;
        let notch = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        // As eframe does, the hook sees a frame's input before egui.
        let ctx = h.ctx.clone();
        h.input_mut().events.push(notch);
        eframe::App::raw_input_hook(&mut app, &ctx, h.input_mut());
        h.step();
        let line = ctx.options(|o| o.input_options.line_scroll_speed);
        assert_eq!(h.state().last().copied(), Some(-line));
    }

    // -----------------------------------------------------------------------------------
    // Layout at the default window size

    /// The whole window for `app` at the size it opens at, [`DEFAULT_WINDOW`], with Canon in D
    /// opened from the start screen.
    fn canon_at_default_size(app: App) -> Harness<'static, App> {
        let mut h = Harness::builder()
            .with_size(DEFAULT_WINDOW)
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        h.get_by_label("Canon in D").click();
        h.run();
        h
    }

    /// The window's controls (buttons, fields, switches and the like), by name, with
    /// where they are.
    fn window_controls(h: &Harness<'_, App>) -> Vec<(String, egui::Rect)> {
        use egui_kittest::kittest::NodeT;
        let roles = [
            Role::Button,
            Role::CheckBox,
            Role::ComboBox,
            Role::RadioButton,
            Role::Slider,
            Role::SpinButton,
            Role::Switch,
            Role::TextInput,
        ];
        h.query_all(
            egui_kittest::kittest::By::new()
                .predicate(move |node| roles.contains(&node.role()) && !node.is_hidden()),
        )
        .map(|node| {
            let name = node.accesskit_node().label().unwrap_or_default();
            (name, node.rect())
        })
        .collect()
    }

    /// The pairs of `controls` that overlap, by name; a control inside another, as a tab's
    /// close button, doesn't count.
    fn overlapping(controls: &[(String, egui::Rect)]) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        for (i, (a, ra)) in controls.iter().enumerate() {
            for (b, rb) in &controls[i + 1..] {
                let both = ra.intersect(*rb);
                let nested = ra.contains_rect(*rb) || rb.contains_rect(*ra);
                if both.is_positive() && both.area() > 4.0 && !nested {
                    pairs.push((a.clone(), b.clone()));
                }
            }
        }
        pairs
    }

    #[test]
    fn no_controls_overlap_or_are_cut_off_in_the_default_layout_at_the_default_size() {
        let mut h = canon_at_default_size(offline_app(None));
        let window = h.ctx.content_rect();
        for tab in Tab::ALL {
            // Each tab in front of the default layout, so no other pane scrolls sideways.
            h.state_mut().dock = dock::DEFAULT.dock();
            dock::open(&mut h.state_mut().dock, tab);
            h.run();
            let pane = (h.state().dock.iter_leaves())
                .find(|(_, leaf)| leaf.tabs.contains(&tab))
                .map(|(_, leaf)| leaf.viewport)
                .expect("the tab is open");
            let all = window_controls(&h);
            let inside: Vec<_> = if tab == Tab::Mixer {
                // The strips scroll in a view beside the master's strip, which hides what
                // of them is past it, under the master's strip too. The master's strip is
                // as tall as the view, and counts wherever it is in the pane, so it may
                // not cover a strip's control in sight.
                let view = h.state().mixer.strips_view();
                let column = egui::Rect::from_x_y_ranges(pane.x_range(), view.y_range());
                let master = |name: &str| name.starts_with("Master ") || name == "Limiter ceiling";
                let shown: Vec<_> = (all.iter())
                    .filter(|(name, rect)| {
                        if master(name) { column } else { view }.contains_rect(*rect)
                    })
                    .cloned()
                    .collect();
                assert!(shown.iter().any(|(name, _)| master(name)), "{shown:?}");
                shown
            } else {
                (all.iter())
                    .filter(|(_, rect)| window.contains_rect(*rect))
                    .cloned()
                    .collect()
            };
            assert_eq!(overlapping(&inside), [], "with {tab:?} in front");
            // Panes scroll down, not across (but the Mixer): a control past a side is cut.
            if tab != Tab::Mixer {
                let cut: Vec<_> = (all.iter())
                    .filter(|(_, r)| pane.y_range().contains(r.center().y))
                    .filter(|(_, r)| r.intersects(pane))
                    .filter(|(_, r)| r.left() < pane.left() || r.right() > pane.right())
                    .map(|(name, _)| name)
                    .collect();
                assert!(cut.is_empty(), "cut off at the side of {tab:?}: {cut:?}");
            }
        }
    }

    #[test]
    fn a_strip_control_the_keyboard_reaches_under_the_master_strip_scrolls_into_sight() {
        let mut h = canon_at_default_size(offline_app(None));
        h.state_mut().dock = dock::DEFAULT.dock();
        dock::open(&mut h.state_mut().dock, Tab::Mixer);
        h.run();
        let in_sight = |h: &Harness<'_, App>, name: &str| {
            let view = h.state().mixer.strips_view();
            view.contains_rect(h.get_by_label(name).rect())
        };
        let (reverb, delay) = ("Continuo reverb send", "Continuo delay send");
        assert!(!in_sight(&h, delay), "under the master's strip at first");
        // A control partly in sight, Continuo's strip's header, stays put. (The track list
        // names it too, left of the strip.)
        let organ = h.get_by_label("Organ EQ settings").rect();
        fn header<'a>(h: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
            (h.get_all_by_role_and_label(Role::Button, "Continuo"))
                .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
                .expect("a strip")
        }
        let right = h.state().mixer.strips_view().right();
        assert!(
            header(&h).rect().x_range().contains(right),
            "partly in sight"
        );
        header(&h).focus();
        h.run_steps(30);
        assert!(header(&h).is_focused());
        assert_eq!(h.get_by_label("Organ EQ settings").rect(), organ);
        // Focused as a screen reader does, then Tab on: to the delay send, now partly in
        // sight beside it, then to the pan below, hidden.
        h.get_by_label(reverb).focus();
        h.run_steps(30);
        assert!(in_sight(&h, reverb));
        let at = h.get_by_label(reverb).rect();
        h.key_press(Key::Tab);
        h.run_steps(30);
        assert!(h.get_by_label(delay).is_focused());
        assert_eq!(
            h.get_by_label(reverb).rect(),
            at,
            "partly in sight, it stays"
        );
        let pan = "Continuo pan";
        assert!(!in_sight(&h, pan));
        h.key_press(Key::Tab);
        h.run_steps(30);
        assert!(h.get_by_label(pan).is_focused());
        assert!(in_sight(&h, pan));
        // Back through the master's strip, the strips stay where they are.
        let organ = h.get_by_label("Organ EQ settings").rect();
        h.get_by_label("Master compressor settings").focus();
        h.run_steps(30);
        h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        h.run_steps(30);
        assert!(h.get_by_label("Master compressor").is_focused());
        assert_eq!(h.get_by_label("Organ EQ settings").rect(), organ);
    }

    #[test]
    fn at_the_default_size_the_piano_roll_shows_an_octave_at_every_assist_level() {
        for level in [Assist::Beginner, Assist::Standard, Assist::Pro] {
            let mut app = offline_app(None);
            app.settings.assist = Some(level);
            app.apply_assist();
            let h = canon_at_default_size(app);
            // Beginner's chord helper shows, in its row under the toolbar.
            let strip = h.query_by_role_and_label(Role::Button, "I D").is_some();
            assert_eq!(strip, level == Assist::Beginner, "{level:?}");
            let grid = h.get_by_role_and_label(Role::Canvas, "Piano roll").rect();
            let rows = grid.height() / 14.0;
            assert!(rows >= 12.0, "{level:?}: {rows} rows");
        }
    }

    #[test]
    fn the_start_screen_fits_its_controls_and_their_text_at_the_default_size() {
        let h = Harness::builder().with_size(DEFAULT_WINDOW).build_ui_state(
            theme::themed(|ui, app: &mut App| app.draw(ui)),
            offline_app(None),
        );
        let width = |text: &str, size: f32| {
            let font = egui::FontId::proportional(size);
            h.ctx.fonts_mut(|f| {
                f.layout_no_wrap(text.to_owned(), font, Color32::WHITE)
                    .size()
                    .x
            })
        };
        let templates = ["Empty", "Piano solo", "Classical trio", "Folk band", "Band"];
        let demos = ["Canon in D", "The Lantern Road", "Band demo"];
        let tours = TOURS.iter().map(|tour| tour.name);
        let names: Vec<&str> = (templates.into_iter().chain(demos).chain(tours))
            .chain(["Create", "Tempo", "Time signature", "Length", "Open…"])
            .collect();
        let sheet: Vec<_> = (window_controls(&h).into_iter())
            .filter(|(name, _)| names.contains(&name.as_str()))
            .collect();
        assert_eq!(overlapping(&sheet), []);
        let window = h.ctx.content_rect();
        let cut: Vec<_> = sheet
            .iter()
            .filter(|(_, r)| !window.contains_rect(*r))
            .collect();
        assert_eq!(cut, [] as [&(String, egui::Rect); 0]);
        // The names and lines drawn in the cards and rows fit the room they are clipped to.
        for name in templates {
            let card = h.get_by_role_and_label(Role::RadioButton, name).rect();
            let room = crate::start::name_room(card.width(), name == "Empty");
            let needed = width(name, theme::TEXT_SIZE);
            assert!(needed <= room, "{name} needs {needed} of {room}");
        }
        for tour in TOURS.iter() {
            let row = h.get_by_role_and_label(Role::Button, tour.name).rect();
            let (name_room, about_room) = crate::start::tour_rooms(row.width());
            let name = width(tour.name, theme::TEXT_SIZE);
            let about = width(tour.about, theme::SMALL_SIZE);
            assert!(
                name <= name_room,
                "{} needs {name} of {name_room}",
                tour.name
            );
            assert!(
                about <= about_room,
                "{} needs {about} of {about_room}",
                tour.about
            );
        }
    }

    /// An app on offline outputs whose start screen offers `copies` copies left unsaved
    /// by ended runs, in a folder of its own to remove after.
    fn with_copies(copies: u8) -> (App, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "synth-start-scroll-{}-{copies}",
            std::process::id()
        ));
        let data = dir.join("data");
        for key in 0..copies {
            let mut song = Project::default();
            (song.track_mut(0).unwrap()).add_note(Note::new(0, PPQ, 60 + key));
            let mut run = crate::autosave::Autosave::new(Some(data.clone()));
            run.tick(0.0, &song, None, true);
            run.tick(crate::autosave::INTERVAL, &song, None, true);
        }
        let mut app = App::new(offline_output, NO_PORTS, None, Some(data));
        app.settings_window = SettingsWindow::answered_by(test_devices, test_offers);
        app.settings.assist.get_or_insert_default();
        finish_bakes(&mut app);
        (app, dir)
    }

    /// Turns the mouse wheel `by` points down over `at`, and lets the scroll settle.
    fn wheel_at(h: &mut Harness<'_, App>, at: egui::Pos2, by: f32) {
        h.hover_at(at);
        h.run();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(30);
    }

    /// The bottom of the start screen's sheet, inside its padding.
    fn sheet_bottom(h: &Harness<'_, App>) -> f32 {
        h.ctx.content_rect().bottom() - crate::start::MARGIN - crate::start::PAD
    }

    /// The tours' and lessons' names, as the start screen lists them.
    fn course_names() -> Vec<&'static str> {
        let lessons = lessons::lessons();
        (TOURS.iter().map(|tour| tour.name))
            .chain(lessons.iter().map(|lesson| lesson.name))
            .collect()
    }

    /// The rect of the start screen's button named `name`.
    fn start_rect(h: &Harness<'_, App>, name: &str) -> egui::Rect {
        h.get_by_role_and_label(Role::Button, name).rect()
    }

    /// How many tour and lesson rows the start screen shows whole: under Demo songs'
    /// heading and above the sheet's bottom.
    fn course_rows_shown(h: &Harness<'_, App>) -> usize {
        let top = start_rect(h, "Canon in D").top();
        let bottom = sheet_bottom(h);
        (course_names().into_iter())
            .filter(|name| {
                let row = start_rect(h, name);
                row.top() >= top - 0.5 && row.bottom() <= bottom + 0.5
            })
            .count()
    }

    /// Scrolls the start screen's course list, over its first tour, to its end.
    fn scroll_courses(h: &mut Harness<'_, App>) {
        let tour = start_rect(h, TOURS[0].name).center();
        wheel_at(h, tour, 4000.0);
    }

    #[test]
    fn the_start_screen_scrolls_only_its_tours_and_lessons_under_a_header_that_stays() {
        let mut h = sized(offline_app(None), DEFAULT_WINDOW);
        let fixed = ["Close", "Create", "Canon in D", "Open…"];
        let at = |h: &Harness<'_, App>| fixed.map(|name| start_rect(h, name));
        let before = at(&h);
        let first = start_rect(&h, TOURS[0].name);
        assert_eq!(course_rows_shown(&h), TOURS.len(), "the tours show whole");
        scroll_courses(&mut h);
        assert_eq!(at(&h), before, "only the tours and lessons moved");
        assert!(start_rect(&h, TOURS[0].name).top() < first.top() - 400.0);
        // The last lesson sits whole at the list's end, over the sheet's bottom.
        let last = start_rect(&h, LAST_LESSON);
        assert!(
            last.top() >= start_rect(&h, "Canon in D").top() && last.bottom() <= sheet_bottom(&h),
            "{last:?}"
        );
        h.get_by_label("Close").click();
        h.run();
        assert!(!h.state().start.is_open());
    }

    #[test]
    fn the_last_lesson_starts_from_the_start_screen_scrolled_to_or_tabbed_to() {
        let last = lessons::lessons().len() - 1;
        let mut h = sized(offline_app(None), DEFAULT_WINDOW);
        scroll_courses(&mut h);
        h.get_by_role_and_label(Role::Button, LAST_LESSON).click();
        h.run();
        assert_eq!(lesson_at(&h), Some((last, 0)));

        // Tab walks into the list, which scrolls each row it reaches into sight.
        let mut h = sized(offline_app(None), DEFAULT_WINDOW);
        let hidden = start_rect(&h, LAST_LESSON);
        assert!(
            hidden.top() > sheet_bottom(&h),
            "{hidden:?} starts out of sight"
        );
        for _ in 0..80 {
            if h.get_by_role_and_label(Role::Button, LAST_LESSON)
                .is_focused()
            {
                break;
            }
            h.key_press(Key::Tab);
            h.run_steps(30);
        }
        let row = h.get_by_role_and_label(Role::Button, LAST_LESSON);
        assert!(row.is_focused(), "Tab reaches the last lesson");
        let shown = row.rect();
        assert!(
            shown.top() >= start_rect(&h, "Canon in D").top() && shown.bottom() <= sheet_bottom(&h),
            "{shown:?}"
        );
        assert_eq!(at_rest(&h, "Close"), start_rect(&h, "Close"));
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(lesson_at(&h), Some((last, 0)));
        // While it runs, the start screen's tours and lessons can't start another.
        use egui_kittest::kittest::NodeT;
        h.state_mut().start.open();
        h.run();
        for name in [TOURS[0].name, "Beat and tempo", LAST_LESSON] {
            let row = h.get_by_role_and_label(Role::Button, name);
            assert!(row.accesskit_node().is_disabled(), "{name}");
        }
    }

    #[test]
    fn a_focused_lesson_keeps_the_focus_and_shows_as_the_window_resizes() {
        let mut h = sized(offline_app(None), DEFAULT_WINDOW);
        let name = "Building energy";
        let focused =
            |h: &Harness<'_, App>| h.get_by_role_and_label(Role::Button, name).is_focused();
        for _ in 0..80 {
            if focused(&h) {
                break;
            }
            h.key_press(Key::Tab);
            h.run_steps(30);
        }
        assert!(focused(&h), "Tab reaches {name}");
        // At 800 by 600 the body scrolls in place of the list, and back again: the row
        // stays focused and in sight across both changes.
        for size in [vec2(800.0, 600.0), DEFAULT_WINDOW] {
            h.set_size(size);
            h.run_steps(30);
            assert!(focused(&h), "{name} keeps the focus at {size:?}");
            let row = start_rect(&h, name);
            let close = at_rest(&h, "Close");
            assert!(
                row.top() >= close.bottom() && row.bottom() <= sheet_bottom(&h),
                "{row:?} in sight at {size:?}"
            );
        }
    }

    /// Where the header's close button stays: the sheet's top right, under its padding.
    fn at_rest(h: &Harness<'_, App>, name: &str) -> egui::Rect {
        let rect = start_rect(h, name);
        let top = crate::start::MARGIN + crate::start::PAD;
        assert!((rect.top() - top).abs() < 1.0, "{name} at {rect:?}");
        rect
    }

    #[test]
    fn in_a_small_window_the_start_screen_scrolls_its_body_under_the_header() {
        // Two copies left unsaved and an 800 by 600 window leave the tours and lessons too
        // little room, so the body under the header scrolls as a whole.
        let _spawning = crate::crash::tests::SPAWNING.lock();
        let (app, dir) = with_copies(2);
        let mut h = sized(app, vec2(800.0, 600.0));
        let close = at_rest(&h, "Close");
        let bottom = sheet_bottom(&h);
        let in_sight = |rect: egui::Rect| rect.top() >= close.bottom() && rect.bottom() <= bottom;
        for discard in h.get_all_by_label("Discard") {
            assert!(in_sight(discard.rect()), "the copies show first");
        }
        assert!(!in_sight(start_rect(&h, LAST_LESSON)));
        let body = start_rect(&h, "Create").center();
        wheel_at(&mut h, body, 4000.0);
        assert_eq!(at_rest(&h, "Close"), close);
        assert!(in_sight(start_rect(&h, LAST_LESSON)), "the end is reached");
        // Every section is reached on the way back up.
        let mut seen: Vec<&str> = Vec::new();
        let sections = [
            "Create",
            "Open…",
            "Canon in D",
            TOURS[0].name,
            "Beat and tempo",
        ];
        // As far as it takes: each lesson added makes the body longer.
        for _ in 0..200 {
            for name in sections {
                if in_sight(start_rect(&h, name)) && !seen.contains(&name) {
                    seen.push(name);
                }
            }
            if seen.len() == sections.len() {
                break;
            }
            let body = h.get_by_label("Close").rect().center() + vec2(-300.0, 200.0);
            wheel_at(&mut h, body, -60.0);
        }
        seen.sort_unstable();
        let mut all = sections.to_vec();
        all.sort_unstable();
        assert_eq!(seen, all);
        h.get_by_label("Close").click();
        h.run();
        assert!(!h.state().start.is_open());
        drop(h);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tour_step_scrolls_its_control_into_view_and_nothing_covers_it() {
        let mut app = no_audio();
        app.settings.reduce_motion = true;
        let mut h = canon_at_default_size(app);
        start_tour(&mut h, "Shape a sound");
        h.key_press(Key::A);
        h.run();
        tour_done(&mut h, 1, 0);
        assert_eq!(tour_at(&h), Some((1, 1)), "on Turn the wave into harmonics");
        // Sound, in the lower pane, is too short to show Waves under the zone map.
        let harmonics = h
            .get_by_role_and_label(Role::RadioButton, "Harmonics")
            .rect();
        let keys = h.get_by_label("Audition keys").rect();
        let tab = h.get_by_role_and_label(Role::Button, "Sound").rect();
        assert!(
            harmonics.top() > tab.bottom() && harmonics.bottom() < keys.top(),
            "{harmonics:?} is between the tab at {tab:?} and the keys at {keys:?}"
        );
        // The wave editor's narrow there: its zoom goes under Curve and Harmonics.
        let zoom = ["Zoom out on the curve", "Zoom in on the curve", "Fit"];
        let covering: Vec<_> = (window_controls(&h).into_iter())
            .filter(|(name, rect)| zoom.contains(&name.as_str()) && rect.intersects(harmonics))
            .collect();
        assert_eq!(covering, []);
    }

    /// The app at 1440 × 900 with one track of 2,048 notes in view, 16 keys × 128 16ths
    /// over 8 bars, the Piano roll zoomed out to show them all; in the Compose layout, or
    /// with `roll_alone`, the Piano roll alone. Also gives the engine.
    fn dense_song(roll_alone: bool) -> (Harness<'static, App>, Engine) {
        let mut app = offline_app(None);
        app.start.close();
        let engine = last_engine();
        let track = app.project.track_mut(0).unwrap();
        for key in 62..78 {
            for i in 0..128 {
                track
                    .add_note(Note::new(i * PPQ / 4, PPQ / 4, key))
                    .unwrap();
            }
        }
        assert!(app.project.set_length(8 * BAR));
        app.project_replaced();
        finish_bakes(&mut app);
        app.roll.zoom = 0.026;
        app.roll.tool = Tool::Select;
        if roll_alone {
            app.dock = DockState::new(vec![Tab::PianoRoll]);
        }
        let mut h = Harness::builder()
            .with_size(vec2(1440.0, 900.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                theme::themed(|ui, app: &mut App| {
                    app.read_keyboard(&ui.ctx().clone());
                    app.draw(ui);
                }),
                app,
            );
        h.run();
        (h, engine)
    }

    /// Times frames with 2,048 notes in view, as the app draws them, in the Compose layout
    /// and with the Piano roll alone: 300 while the song plays and 300 while a note is
    /// dragged. Each frame is egui's pass (the app's drawing) plus tessellation, on a bare
    /// context as the app runs, without the AccessKit tree the test harness builds; the
    /// GPU's drawing is left out. Fails if any frame takes over 16.7 ms. Run on demand in a
    /// release build: `cargo test --release -p synth-app --bin tinkertone
    /// piano_roll_frame_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing: run on demand in a release build"]
    fn piano_roll_frame_time() {
        const BUDGET_MS: f64 = 1000.0 / 60.0;
        let mut worst_of_all: f64 = 0.0;
        for (layout, roll_alone) in [("Compose", false), ("Piano roll alone", true)] {
            let (h, mut engine) = dense_song(roll_alone);
            let canvas = |label| h.query_by_role_and_label(Role::Canvas, label);
            let views: Vec<(&str, egui::Rect)> = ["Piano roll", "Velocity", "Arrange"]
                .into_iter()
                .filter_map(|view| Some((view, canvas(view)?.rect())))
                .collect();
            let roll = views[0].1;
            // Key 70's 65th 16th, at its middle.
            let zoom = h.state().roll.zoom;
            let at = pos2(
                roll.left() + 64.5 * (PPQ / 4) as f32 * zoom,
                roll.top() + (h.state().roll.top - 70.5) * 14.0,
            );
            let mut app = h.into_state();
            let ctx = egui::Context::default();
            let mut show = theme::themed(|ui, app: &mut App| {
                app.read_keyboard(&ui.ctx().clone());
                app.draw(ui);
            });
            let mut time = 0.0;
            let mut tessellating = Vec::new();
            let mut last = None;
            let mut frame = |events: Vec<egui::Event>, app: &mut App| {
                render(&mut engine, 800);
                time += 1.0 / 60.0;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
                    time: Some(time),
                    predicted_dt: 1.0 / 60.0,
                    events,
                    ..Default::default()
                };
                let start = Instant::now();
                let out = ctx.run_ui(input, |ui| show(ui, app));
                let tessellated = Instant::now();
                let shapes = out.shapes.clone();
                std::hint::black_box(ctx.tessellate(out.shapes, out.pixels_per_point));
                tessellating.push(tessellated.elapsed().as_secs_f64() * 1000.0);
                last = Some((shapes, out.pixels_per_point));
                start.elapsed().as_secs_f64() * 1000.0
            };
            app.audio.as_mut().unwrap().play();
            for _ in 0..60 {
                frame(Vec::new(), &mut app);
            }
            let playing: Vec<f64> = (0..300).map(|_| frame(Vec::new(), &mut app)).collect();
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(at)], &mut app);
            frame(vec![press(true)], &mut app);
            let dragging: Vec<f64> = (0..300)
                .map(|i| {
                    let x = 40.0 * (i as f32 / 30.0).sin();
                    let y = 20.0 * (i as f32 / 45.0).cos();
                    frame(vec![egui::Event::PointerMoved(at + vec2(x, y))], &mut app)
                })
                .collect();
            assert_eq!(app.roll.selected.len(), 1, "a note is dragged");
            frame(vec![press(false)], &mut app);
            assert!(app.audio.as_ref().unwrap().shared.is_playing());

            for (what, mut ms) in [("playing", playing), ("dragging a note", dragging)] {
                ms.sort_by(f64::total_cmp);
                let mean = ms.iter().sum::<f64>() / ms.len() as f64;
                let p99 = ms[(ms.len() * 99).div_ceil(100) - 1];
                let worst = ms[ms.len() - 1];
                let over = ms.iter().filter(|&&m| m > BUDGET_MS).count();
                eprintln!(
                    "{layout}, {what}: mean {mean:.2} ms, 99th percentile {p99:.2} ms, worst \
                     {worst:.2} ms, {over} of {} frames over 16.7 ms",
                    ms.len()
                );
                worst_of_all = worst_of_all.max(worst);
            }
            let mean = tessellating.iter().sum::<f64>() / tessellating.len() as f64;
            eprintln!("{layout}: tessellation {mean:.2} ms a frame");

            // The last frame's shapes by view (the one their clip rect's centre is in), each
            // view's tessellated alone.
            let (mut rest, pixels_per_point) = last.unwrap();
            for (view, rect) in views
                .into_iter()
                .chain([("The rest", egui::Rect::EVERYTHING)])
            {
                let (mine, others): (Vec<_>, Vec<_>) = rest
                    .into_iter()
                    .partition(|s| rect.contains(s.clip_rect.center()));
                rest = others;
                let shapes = mine.len();
                let start = Instant::now();
                let primitives = ctx.tessellate(mine, pixels_per_point);
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                let vertices: usize = (primitives.iter())
                    .map(|p| match &p.primitive {
                        egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
                        egui::epaint::Primitive::Callback(_) => 0,
                    })
                    .sum();
                eprintln!(
                    "{layout}, {view}: {shapes} shapes, {vertices} vertices, tessellated in \
                     {ms:.2} ms"
                );
            }
        }
        assert!(
            worst_of_all <= BUDGET_MS,
            "the worst frame took {worst_of_all:.2} ms, over 16.7 ms"
        );
    }
}
