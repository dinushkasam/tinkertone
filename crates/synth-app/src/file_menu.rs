//! The File menu (design §9, §10; MVP design §2.13): New, Open…, Open recent, Save and
//! Save as… for project files, MIDI import and export, audio and stem export and Quit; the question
//! about unsaved changes before New, Open, Import MIDI, the start screen's songs and
//! quitting; autosave, and the copies it left to recover; the project's name with a `*`
//! while it has unsaved changes, and the window title.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Context, FontSelection, Id, Modal, ProgressBar, RichText, Ui, ViewportCommand,
};
use synth_core::song::Project;

use crate::actions::{self, Action, Availability, DIALOG_OPEN, INSTRUMENT_DIALOG_OPEN};
use crate::autosave::{self, Autosave, LeftOver};
use crate::export::{Export, Exported, Format};
use crate::midi_file;
use crate::project_file::{self, EXTENSION};
use crate::{start, theme};

/// The export format chosen last's key in eframe's storage.
pub const FORMAT_KEY: &str = "export format";
/// Songs File → Open recent keeps.
pub const RECENT: usize = 10;
/// The recent songs' key in eframe's storage.
pub const STORAGE_KEY: &str = "recent songs";
/// Why the File menu's commands wait while it asks something.
const ASKING: &str = "Waiting for an answer to the open question";
/// The name of a song with no file and no name of its own.
const UNTITLED: &str = "Untitled";

/// The File menu's own state.
pub struct FileMenu {
    /// Where the project was last opened or saved: Save writes there.
    path: Option<PathBuf>,
    /// The song's name while it has no file: a demo song's, or "Untitled".
    untitled: &'static str,
    /// The project as last opened or saved, to tell whether it changed since.
    saved: Project,
    /// The open file dialog, and where its choice arrives (`None` if cancelled). It runs
    /// on its own thread, so the window keeps drawing meanwhile.
    dialog: Option<(Dialog, Receiver<Option<PathBuf>>)>,
    /// Shows file dialogs; tests answer them instead.
    picker: fn(Picking) -> Receiver<Option<PathBuf>>,
    /// The export running, if any: the mix or the stems.
    export: Option<Export>,
    /// The export format chosen last: the save dialog lists it first.
    format: Format,
    /// Whether MP3 can be exported: LAME's library loaded, or why not.
    mp3: Result<(), String>,
    /// Exports of the mix finished so far, as Export audio… writes them; stems' don't count.
    exports: u64,
    /// The last exported mix's integrated loudness, LUFS.
    export_loudness: Option<f64>,
    /// The export under way is of a song since replaced: it counts for nothing when it ends.
    export_stale: bool,
    /// The outcome of the last file operation.
    message: Option<Result<String, String>>,
    /// The window title as last set.
    title: String,
    /// A command waiting for the answer to "Save the changes?".
    asking: Option<Pending>,
    /// The command to carry on with once Save as… has saved, when saving was the answer.
    after_save_as: Option<Pending>,
    /// The song as it was when the user agreed to replace it, while Open… or Import MIDI…
    /// picks a file: a change made meanwhile is asked about before the file replaces it.
    replacing: Option<Project>,
    /// The user agreed to quit: the window may close.
    may_quit: bool,
    /// The songs last opened or saved, the newest first.
    recent: Vec<PathBuf>,
    autosave: Autosave,
    /// The copies runs left unsaved, until each is recovered or discarded.
    left_over: Vec<LeftOver>,
}

#[derive(Clone, Copy)]
pub enum Dialog {
    Open,
    SaveAs,
    ImportMidi,
    ExportMidi,
    ExportAudio,
    /// Picks the folder for the stems.
    ExportStems,
}

/// A file dialog to show.
pub struct Picking {
    pub dialog: Dialog,
    /// The folder it starts in.
    pub folder: Option<PathBuf>,
    /// The name it suggests, for a save.
    pub file_name: String,
    /// The file types it shows, each a name and its extensions; the first is chosen.
    pub filters: Vec<(String, Vec<&'static str>)>,
    /// Repainted once the choice is made.
    pub ctx: Context,
}

/// Shows a file dialog on its own thread, and returns where its choice arrives.
pub fn show_dialog(picking: Picking) -> Receiver<Option<PathBuf>> {
    let (send, receive) = mpsc::channel();
    let Picking {
        dialog,
        folder,
        file_name,
        filters,
        ctx,
    } = picking;
    std::thread::spawn(move || {
        let mut picker = rfd::FileDialog::new();
        for (kind, extensions) in filters {
            let extensions: Vec<&str> = (extensions.iter())
                .map(|extension| extension.trim_start_matches('.'))
                .collect();
            picker = picker.add_filter(&kind, &extensions);
        }
        if let Some(folder) = folder {
            picker = picker.set_directory(folder);
        }
        let path = match dialog {
            Dialog::Open | Dialog::ImportMidi => picker.pick_file(),
            Dialog::ExportStems => picker.pick_folder(),
            Dialog::SaveAs | Dialog::ExportMidi | Dialog::ExportAudio => {
                picker.set_file_name(file_name).save_file()
            }
        };
        // Fails only if the app closed meanwhile.
        let _ = send.send(path);
        ctx.request_repaint();
    });
    receive
}

/// A command that replaces or closes the song, so asks first about unsaved changes.
#[derive(Clone)]
pub enum Pending {
    /// Starts this new song, with no file of its own: New's empty one, a template or a
    /// demo song, which keeps the demo's name.
    New(Box<Project>, Option<&'static str>),
    Open,
    /// Makes a song of a MIDI file.
    ImportMidi,
    /// Opens this file, from File → Open recent, or once Open… picks it.
    OpenFile(PathBuf),
    /// Makes a song of this MIDI file, once Import MIDI… picks it.
    ImportFile(PathBuf),
    /// Opens the left-over copy at this place in [`FileMenu::left_over`].
    Recover(usize),
    Quit,
}

impl FileMenu {
    /// A menu for `project`, not saved yet. `recent` lists the songs last opened or
    /// saved, and `data` is the app's data folder, for the autosave (none: no autosave).
    /// Copies left there by runs that ended unsaved are offered back.
    pub fn new(project: &Project, recent: Vec<PathBuf>, data: Option<PathBuf>) -> Self {
        let autosave = Autosave::new(data);
        let left_over = autosave.left_over();
        Self {
            path: None,
            untitled: UNTITLED,
            saved: project.clone(),
            dialog: None,
            picker: show_dialog,
            export: None,
            format: Format::default(),
            mp3: crate::export::lame().map(drop).map_err(str::to_owned),
            exports: 0,
            export_loudness: None,
            export_stale: false,
            message: None,
            title: String::new(),
            asking: None,
            after_save_as: None,
            replacing: None,
            may_quit: false,
            recent,
            autosave,
            left_over,
        }
    }

    /// Exports of the mix finished so far, as Export audio… writes them; stems' don't count.
    pub fn exports(&self) -> u64 {
        self.exports
    }

    /// The last exported mix's integrated loudness, LUFS.
    pub fn export_loudness(&self) -> Option<f64> {
        self.export_loudness
    }

    /// Another song came: the last exported mix's loudness was the old song's, and so is
    /// the export under way, which ends with its message but counts neither as an export
    /// nor for its loudness.
    pub fn song_replaced(&mut self) {
        self.export_loudness = None;
        self.export_stale = self.export.is_some();
    }

    /// The export format chosen last.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Lists `format` first in the export dialog, as the one chosen last.
    pub fn set_format(&mut self, format: Format) {
        self.format = format;
    }

    /// Answers file dialogs as a test says, rather than showing them.
    #[cfg(test)]
    pub fn answer_dialogs_in_tests(&mut self) {
        self.picker = tests::test_picker;
    }

    /// The File menu's commands, in order; Open recent follows Open…, and Quit ends it.
    pub const ACTIONS: [Action; 8] = [
        Action::New,
        Action::Open,
        Action::Save,
        Action::SaveAs,
        Action::ImportMidi,
        Action::ExportMidi,
        Action::ExportAudio,
        Action::ExportStems,
    ];

    /// Shows the File menu, built from the registry, with the app's own entries from
    /// `more` (Start screen and Settings…) before Quit, and any question it is asking.
    /// Only the commands `allowed` lets work are enabled: during a tour or lesson step, the
    /// step's own. Returns whether `project` was replaced by a new, opened or recovered one.
    pub fn menu(
        &mut self,
        ui: &mut Ui,
        project: &mut Project,
        locked: bool,
        allowed: impl Fn(Action) -> bool,
        more: impl FnOnce(&mut Ui),
    ) -> bool {
        let ctx = ui.ctx().clone();
        let mut replaced = self.poll(&ctx, project);
        let now = ctx.input(|i| i.time);
        let unsaved = self.unsaved(project);
        self.autosave
            .tick(now, project, self.path.as_deref(), unsaved);
        let menu = ui.menu_button("File", |ui| {
            let gated = |action, availability: Availability| match allowed(action) {
                true => availability,
                false => Err(crate::tours::NOT_NOW),
            };
            for action in Self::ACTIONS {
                if actions::menu_item(ui, action, gated(action, self.availability(action, locked)))
                {
                    replaced |= self.run(&ctx, action, project);
                }
                if action == Action::Open && allowed(Action::OpenRecent) {
                    replaced |= self.recent_menu(ui, project, locked);
                }
            }
            ui.separator();
            more(ui);
            if actions::menu_item(ui, Action::Quit, gated(Action::Quit, Ok(()))) {
                replaced |= self.ask(&ctx, Pending::Quit, project);
            }
        });
        let help = "New, open, save, import and export songs; the start screen, Settings \
                    and Quit.";
        let menu = actions::describe(menu.response, "File", help, Ok(()));
        crate::tours::spot(ui, crate::tours::Spot::FileMenu, menu.rect);
        replaced |= self.question(&ctx, project);
        replaced
    }

    /// File → Open recent: the songs last opened or saved, by name, each with its full
    /// path in its tooltip.
    fn recent_menu(&mut self, ui: &mut Ui, project: &mut Project, locked: bool) -> bool {
        let availability = match self.availability(Action::Open, locked) {
            Ok(()) if self.recent.is_empty() => Err("No songs opened or saved yet"),
            other => other,
        };
        let mut chosen = None;
        ui.add_enabled_ui(availability.is_ok(), |ui| {
            let menu = ui.menu_button(Action::OpenRecent.label(), |ui| {
                for path in &self.recent {
                    let name = project_file::display_name(path);
                    let item = ui.button(&name);
                    let help = path.display().to_string();
                    if actions::describe(item, &name, &help, Ok(())).clicked() {
                        chosen = Some(path.clone());
                    }
                }
            });
            actions::tooltip(menu.response, Action::OpenRecent, availability);
        });
        chosen.is_some_and(|path| self.ask(ui.ctx(), Pending::OpenFile(path), project))
    }

    /// Whether one of [`Self::ACTIONS`] can run now. While the menu asks a question or a
    /// dialog of its own is open, they all wait; while `locked` (an instrument file
    /// dialog is open for the selected track), New, Open… and Import MIDI… wait too.
    pub fn availability(&self, action: Action, locked: bool) -> Availability {
        if self.asking.is_some() {
            return Err(ASKING);
        }
        if self.dialog.is_some() {
            return Err(DIALOG_OPEN);
        }
        match action {
            Action::New | Action::Open | Action::ImportMidi if locked => {
                Err(INSTRUMENT_DIALOG_OPEN)
            }
            Action::ExportAudio | Action::ExportStems if self.export.is_some() => {
                Err("An export is running")
            }
            _ => Ok(()),
        }
    }

    /// Runs one of [`Self::ACTIONS`]; New, Open… and Import MIDI… ask first about unsaved
    /// changes. Returns whether `project` was replaced.
    pub fn run(&mut self, ctx: &Context, action: Action, project: &mut Project) -> bool {
        match action {
            Action::New => return self.ask(ctx, Pending::New(Box::default(), None), project),
            Action::Open => return self.ask(ctx, Pending::Open, project),
            Action::ImportMidi => return self.ask(ctx, Pending::ImportMidi, project),
            Action::Save => match self.path.clone() {
                Some(path) => {
                    self.save(&path, project);
                }
                None => self.start_dialog(ctx, Dialog::SaveAs),
            },
            Action::SaveAs => self.start_dialog(ctx, Dialog::SaveAs),
            Action::ExportMidi => self.start_dialog(ctx, Dialog::ExportMidi),
            Action::ExportAudio => self.start_dialog(ctx, Dialog::ExportAudio),
            Action::ExportStems => self.start_dialog(ctx, Dialog::ExportStems),
            other => unreachable!("{other:?} is not a File command"),
        }
        false
    }

    /// Whether `project` differs from the song as last opened or saved.
    pub fn unsaved(&self, project: &Project) -> bool {
        *project != self.saved
    }

    /// The demo song this is, by name, while it has no file of its own: opened from the
    /// start screen and not saved since. Saved, it is the user's own song.
    pub fn demo(&self) -> Option<&'static str> {
        (self.path.is_none() && self.untitled != UNTITLED).then_some(self.untitled)
    }

    /// The window is about to close: whether it may. With unsaved changes it may not
    /// yet, and the menu asks about them first; the answer then quits, whatever command
    /// the question was for.
    pub fn may_close(&mut self, project: &Project) -> bool {
        if self.may_quit || !self.unsaved(project) {
            return true;
        }
        self.asking = Some(Pending::Quit);
        false
    }

    /// The songs last opened or saved, the newest first, to keep for the next run.
    pub fn recent(&self) -> &[PathBuf] {
        &self.recent
    }

    /// The copies runs left unsaved, the newest first.
    pub fn left_over(&self) -> &[LeftOver] {
        &self.left_over
    }

    /// Deletes the left-over copy at place `i`.
    pub fn discard(&mut self, i: usize) {
        autosave::discard(&self.left_over.remove(i));
    }

    /// Runs `pending` now if no unsaved change would be lost, or else asks first.
    /// Returns whether `project` was replaced.
    pub fn ask(&mut self, ctx: &Context, pending: Pending, project: &mut Project) -> bool {
        if self.unsaved(project) {
            self.asking = Some(pending);
            return false;
        }
        self.proceed(ctx, pending, project)
    }

    /// Runs `pending`, whatever is unsaved. Returns whether `project` was replaced.
    fn proceed(&mut self, ctx: &Context, pending: Pending, project: &mut Project) -> bool {
        match pending {
            Pending::New(new, name) => {
                *project = *new;
                self.saved = project.clone();
                self.path = None;
                self.untitled = name.unwrap_or(UNTITLED);
                self.message = None;
                self.autosave.clear();
                true
            }
            Pending::Open => {
                self.replacing = Some(project.clone());
                self.start_dialog(ctx, Dialog::Open);
                false
            }
            Pending::ImportMidi => {
                self.replacing = Some(project.clone());
                self.start_dialog(ctx, Dialog::ImportMidi);
                false
            }
            Pending::OpenFile(path) => self.open(path, project),
            Pending::ImportFile(path) => self.import_midi(&path, project),
            Pending::Recover(i) => {
                let left = self.left_over.remove(i);
                // This run keeps the copy from now on.
                self.autosave.clear();
                self.autosave.recover(&left);
                // The `*` shows what the copy changed in its file, if the file is there.
                let file = left
                    .path
                    .as_deref()
                    .and_then(|p| project_file::load(p).ok());
                self.path = left.path.filter(|_| file.is_some());
                self.untitled = UNTITLED;
                self.saved = file.unwrap_or_default();
                *project = left.project;
                self.message = Some(Ok("Recovered the autosaved copy".to_owned()));
                true
            }
            Pending::Quit => {
                self.autosave.clear();
                self.may_quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
                false
            }
        }
    }

    /// "Save the changes?", while a command waits for the answer: Save, Don't save or
    /// Cancel. Escape cancels. Returns whether `project` was replaced.
    fn question(&mut self, ctx: &Context, project: &mut Project) -> bool {
        // While Save as… picks a name for the answer, the question steps aside.
        let Some(pending) = self.asking.clone().filter(|_| self.dialog.is_none()) else {
            return false;
        };
        let name = self.name();
        let mut answer = None;
        // A sheet, as the start screen and the shortcut overview are (#214).
        let visuals = ctx.global_style().visuals.clone();
        let p = theme::palette(&visuals);
        let modal = Modal::new(Id::unique("unsaved changes"))
            .backdrop_color(start::scrim(&p, visuals.dark_mode))
            .frame(start::sheet_frame(&p, &visuals))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Save the changes to “{name}”?"))
                        .font(theme::heading_font()),
                );
                ui.label("If you don't, they're lost.");
                ui.add_space(theme::GRID * 2.0);
                ui.horizontal(|ui| {
                    let choices = [
                        (Answer::Save, "Save", "Saves the song, then carries on."),
                        (
                            Answer::DontSave,
                            "Don't save",
                            "Gives up the changes, then carries on.",
                        ),
                        (Answer::Cancel, "Cancel", "Goes back to the song as it is."),
                    ];
                    for (choice, label, help) in choices {
                        if actions::describe(ui.button(label), label, help, Ok(())).clicked() {
                            answer = Some(choice);
                        }
                    }
                });
            });
        if modal.should_close() {
            answer.get_or_insert(Answer::Cancel);
        }
        let Some(answer) = answer else { return false };
        self.asking = None;
        match answer {
            Answer::Cancel => false,
            Answer::DontSave => self.proceed(ctx, pending, project),
            Answer::Save => match self.path.clone() {
                Some(path) => self.save(&path, project) && self.proceed(ctx, pending, project),
                None => {
                    self.after_save_as = Some(pending);
                    self.start_dialog(ctx, Dialog::SaveAs);
                    false
                }
            },
        }
    }

    /// Shows the project's name, with a `*` while it has unsaved changes, the export's
    /// progress and the last file operation's outcome, and keeps the window title.
    pub fn project_name(&mut self, ui: &mut Ui, project: &Project) {
        let name = self.name();
        let unsaved = self.unsaved(project);
        let shown = if unsaved {
            format!("{name} *")
        } else {
            name.clone()
        };
        // As the mockup: the name in the heading font, its `*` in the muted colour.
        let p = theme::palette(ui.visuals());
        let mut job = LayoutJob::default();
        let part = |text: &str, colour| {
            RichText::new(text)
                .font(theme::heading_font())
                .color(colour)
        };
        part(&name, p.text).append_to(&mut job, ui.style(), FontSelection::Default, Align::Center);
        if unsaved {
            part(" *", p.muted).append_to(
                &mut job,
                ui.style(),
                FontSelection::Default,
                Align::Center,
            );
        }
        let label = ui.label(job);
        if unsaved {
            label.on_hover_text("Unsaved changes");
        }
        if let Some(export) = &self.export {
            let bar = ProgressBar::new(export.progress()).desired_width(120.0);
            let text = match export.stems() {
                None => format!("Exporting {}…", self.format.name()),
                Some(_) => "Exporting stems…".to_owned(),
            };
            ui.add(bar.text(text));
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        match &self.message {
            Some(Ok(done)) => {
                ui.weak(done);
            }
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            None => {}
        }

        let title = format!("{shown} — {}", crate::APP_NAME);
        if title != self.title {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// The project's file name without its extension, or while it has none, its own name.
    fn name(&self) -> String {
        self.path
            .as_deref()
            .map_or_else(|| self.untitled.to_owned(), project_file::display_name)
    }

    /// Remembers `path` as the newest song opened or saved.
    fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(RECENT);
    }

    /// Saves `project` to `path`; true if it was.
    fn save(&mut self, path: &Path, project: &Project) -> bool {
        let shown = path.display();
        let saved = project_file::save(path, project);
        self.message = Some(match &saved {
            Ok(()) => Ok(format!("Saved {shown}")),
            Err(e) => Err(format!("Could not save {shown}: {e}")),
        });
        if saved.is_err() {
            return false;
        }
        self.saved = project.clone();
        self.path = Some(path.to_owned());
        self.remember(path);
        // At once, not at the next frame's tick: a crash in between would offer the older
        // copy as unsaved work, and saving that would overwrite this save.
        self.autosave.clear();
        true
    }

    /// Opens `path` in place of `project`; true if it was. A file that can't be opened
    /// leaves the project as it is.
    fn open(&mut self, path: PathBuf, project: &mut Project) -> bool {
        match project_file::load(&path) {
            Ok(loaded) => {
                *project = loaded;
                self.saved = project.clone();
                self.message = Some(Ok(format!("Opened {}", path.display())));
                self.remember(&path);
                self.path = Some(path);
                self.autosave.clear();
                true
            }
            Err(e) => {
                self.message = Some(Err(format!("Could not open {}: {e}", path.display())));
                false
            }
        }
    }

    /// Makes a song of the MIDI file at `path` in place of `project`; true if it did. The
    /// song has no file yet, so it shows as unsaved. A file that can't be imported leaves
    /// the project as it is.
    fn import_midi(&mut self, path: &Path, project: &mut Project) -> bool {
        let shown = path.display();
        match midi_file::load(path) {
            Ok(imported) => {
                *project = imported.project;
                self.saved = Project::default();
                self.path = None;
                self.untitled = UNTITLED;
                self.autosave.clear();
                let mut done = format!("Imported {shown}");
                if !imported.left_out.is_empty() {
                    let left_out = imported.left_out.join(", ");
                    done += &format!("; left out, past 16 tracks: {left_out}");
                }
                self.message = Some(Ok(done));
                true
            }
            Err(e) => {
                self.message = Some(Err(format!("Could not import {shown}: {e}")));
                false
            }
        }
    }

    /// Writes `project` to `path` as a MIDI file.
    fn export_midi(&mut self, path: &Path, project: &Project) {
        let shown = path.display();
        self.message = Some(match midi_file::save(path, project) {
            Ok(()) => Ok(format!("Exported {shown}")),
            Err(e) => Err(format!("Could not export {shown}: {e}")),
        });
    }

    fn start_dialog(&mut self, ctx: &Context, dialog: Dialog) {
        let folder = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(ToOwned::to_owned);
        let (extension, filters) = match dialog {
            Dialog::Open | Dialog::SaveAs => {
                (EXTENSION, vec![("Project".to_owned(), vec![EXTENSION])])
            }
            Dialog::ImportMidi | Dialog::ExportMidi => (
                midi_file::EXTENSION,
                vec![("MIDI file".to_owned(), vec![midi_file::EXTENSION, ".midi"])],
            ),
            Dialog::ExportAudio => {
                // The format listed first, then the others in their order; one unavailable
                // says why.
                let first = self.listed_first();
                let others = Format::ALL.into_iter().filter(|&f| f != first);
                let filters = std::iter::once(first)
                    .chain(others)
                    .map(|format| {
                        let kind = match self.unavailable(format) {
                            Some(reason) => format!("{}, unavailable: {reason}", format.kind()),
                            None => format.kind().to_owned(),
                        };
                        (kind, vec![format.extension()])
                    })
                    .collect();
                (first.extension(), filters)
            }
            // A folder picker takes no file types, nor a name.
            Dialog::ExportStems => ("", Vec::new()),
        };
        let picking = Picking {
            dialog,
            folder,
            file_name: format!("{}{extension}", self.name()),
            filters,
            ctx: ctx.clone(),
        };
        self.dialog = Some((dialog, (self.picker)(picking)));
    }

    /// Finishes the export and the dialog once they end. Returns whether `project` was
    /// replaced by an opened one.
    pub fn poll(&mut self, ctx: &Context, project: &mut Project) -> bool {
        self.finish_export();
        self.finish_dialog(ctx, project)
    }

    /// Opens, saves, imports or exports the file chosen in the dialog, once the choice
    /// arrives, and after a save that answered the question, carries on with its command.
    /// A file to open or import that the song changed for while it was picked asks about
    /// those changes first. Returns whether `project` was replaced.
    fn finish_dialog(&mut self, ctx: &Context, project: &mut Project) -> bool {
        let Some((dialog, receive)) = &self.dialog else {
            return false;
        };
        let dialog = *dialog;
        let chosen = match receive.try_recv() {
            Ok(chosen) => chosen,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
        };
        self.dialog = None;
        let after_save = self.after_save_as.take();
        let agreed = self.replacing.take();
        let Some(path) = chosen else { return false };
        match dialog {
            Dialog::Open | Dialog::ImportMidi => {
                let pending = match dialog {
                    Dialog::Open => Pending::OpenFile(path),
                    _ => Pending::ImportFile(path),
                };
                if agreed.is_some_and(|agreed| agreed != *project) {
                    self.ask(ctx, pending, project)
                } else {
                    self.proceed(ctx, pending, project)
                }
            }
            Dialog::SaveAs => {
                let saved = self.save(&with_extension(path, EXTENSION), project);
                match after_save {
                    Some(pending) if saved => self.proceed(ctx, pending, project),
                    _ => false,
                }
            }
            Dialog::ExportMidi => {
                // A name typed with the other extension keeps it.
                let path = if path.to_string_lossy().ends_with(".midi") {
                    path
                } else {
                    with_extension(path, midi_file::EXTENSION)
                };
                self.export_midi(&path, project);
                false
            }
            Dialog::ExportAudio => {
                // The typed extension picks the format; without one, the one listed first.
                let (format, path) = match Format::of(&path) {
                    Some(format) => (format, path),
                    None => {
                        let first = self.listed_first();
                        (first, with_extension(path, first.extension()))
                    }
                };
                if let Some(reason) = self.unavailable(format) {
                    let shown = path.display();
                    let why = format!("{} is unavailable: {reason}", format.name());
                    self.message = Some(Err(format!("Could not export {shown}: {why}")));
                    return false;
                }
                self.format = format;
                self.export = Some(Export::start(project.clone(), format, path, ctx));
                self.message = None;
                false
            }
            Dialog::ExportStems => {
                if let Some(reason) = self.unavailable(self.format) {
                    let shown = path.display();
                    let why = format!("{} is unavailable: {reason}", self.format.name());
                    self.message = Some(Err(format!("Could not export stems to {shown}: {why}")));
                    return false;
                }
                self.export = Some(Export::start_stems(
                    project.clone(),
                    self.format,
                    path,
                    &self.name(),
                    ctx,
                ));
                self.message = None;
                false
            }
        }
    }

    /// The format Export audio…'s dialog lists first, which a name without an extension
    /// gets: the one chosen last, or WAV in its place while that one is unavailable.
    fn listed_first(&self) -> Format {
        match self.unavailable(self.format) {
            Some(_) => Format::Wav,
            None => self.format,
        }
    }

    /// Why `format` can't be exported, if it can't: MP3 without LAME's library.
    fn unavailable(&self, format: Format) -> Option<&str> {
        match (format, &self.mp3) {
            (Format::Mp3, Err(reason)) => Some(reason),
            _ => None,
        }
    }

    /// Reports the export's outcome once it has ended.
    fn finish_export(&mut self) {
        let Some(export) = &self.export else { return };
        let Some(result) = export.finished() else {
            return;
        };
        let (path, stems) = (export.path().to_owned(), export.stems());
        self.export_ended(&path, stems, result);
    }

    /// Counts and reports the export to `path` that ended with `result`: the mix's, or
    /// `stems` stems'.
    fn export_ended(
        &mut self,
        path: &Path,
        stems: Option<usize>,
        result: Result<Exported, String>,
    ) {
        let shown = path.display();
        let counts = !std::mem::take(&mut self.export_stale);
        self.exports += u64::from(counts && stems.is_none() && result.is_ok());
        let (done, failed) = match stems {
            None => (format!("{shown}"), format!("{shown}")),
            Some(stems) => (
                format!("{stems} stems to {shown}"),
                format!("stems to {shown}"),
            ),
        };
        self.message = Some(match result {
            Ok(Exported { loudness, notice }) => {
                if counts {
                    self.export_loudness = loudness.or(self.export_loudness);
                }
                let lufs = loudness.map(crate::mixer::lufs_text);
                let mut text = format!("Exported {done}");
                for told in lufs.into_iter().chain(notice) {
                    text = format!("{text}. {told}");
                }
                Ok(text)
            }
            Err(e) => Err(format!("Could not export {failed}: {e}")),
        });
        self.export = None;
    }
}

/// An answer to "Save the changes?".
#[derive(Clone, Copy)]
enum Answer {
    Save,
    DontSave,
    Cancel,
}

/// `path` with a name ending in `extension`: file dialogs leave the name as typed.
pub(crate) fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    let named = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(extension));
    if named {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(extension);
    path.with_file_name(name)
}

/// Whether the last frame told the window to close.
#[cfg(test)]
pub fn told_to_close<State>(h: &egui_kittest::Harness<'_, State>) -> bool {
    h.output().viewport_output[&eframe::egui::ViewportId::ROOT]
        .commands
        .contains(&ViewportCommand::Close)
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;

    use eframe::egui::{Key, Role, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use serde_json::Value;
    use synth_core::mix::SEND_OFF_DB;
    use synth_core::song::{Note, PPQ, Track};

    use super::*;

    struct State {
        menu: FileMenu,
        project: Project,
        replaced: usize,
        /// A preset file dialog is open.
        locked: bool,
    }

    thread_local! {
        /// Where the last file dialog a test's menu showed sends its choice.
        static DIALOG: RefCell<Option<mpsc::Sender<Option<PathBuf>>>> = const { RefCell::new(None) };
        /// The name the last file dialog suggested, and its file types' names in order.
        static PICKED: RefCell<Option<(String, Vec<String>)>> = const { RefCell::new(None) };
    }

    /// Shows no dialog, and keeps where its choice goes, for [`answer_dialog`], and what
    /// it would show.
    pub fn test_picker(picking: Picking) -> Receiver<Option<PathBuf>> {
        let (send, receive) = mpsc::channel();
        DIALOG.with(|dialog| *dialog.borrow_mut() = Some(send));
        let kinds = picking.filters.into_iter().map(|(kind, _)| kind).collect();
        PICKED.with(|picked| *picked.borrow_mut() = Some((picking.file_name, kinds)));
        receive
    }

    /// Picks `path` in the file dialog shown last; the next frame sees it.
    pub fn pick_in_dialog(path: Option<PathBuf>) {
        let send = DIALOG.with(|dialog| dialog.borrow_mut().take());
        send.expect("a dialog was shown").send(path).unwrap();
    }

    /// As if `menu`'s export of the mix, measured at `lufs`, had just ended well, without
    /// exporting.
    pub fn exported(menu: &mut FileMenu, lufs: f64) {
        export_ended(menu, Path::new("song.wav"), None, Some(lufs));
    }

    /// As if `menu`'s export to `path`, of the mix measured at `lufs` or of `stems` stems,
    /// had just ended well, without exporting: it counts and reports as one does.
    pub fn export_ended(menu: &mut FileMenu, path: &Path, stems: Option<usize>, lufs: Option<f64>) {
        let exported = Exported {
            loudness: lufs,
            notice: None,
        };
        menu.export_ended(path, stems, Ok(exported));
    }

    #[test]
    fn only_an_export_of_the_mix_counts_and_gives_its_loudness() {
        let mut menu = FileMenu::new(&Project::default(), Vec::new(), None);
        export_ended(&mut menu, Path::new("song"), Some(4), None);
        assert_eq!((menu.exports(), menu.export_loudness()), (0, None));
        exported(&mut menu, -14.0);
        assert_eq!((menu.exports(), menu.export_loudness()), (1, Some(-14.0)));
        // Stems after it leave the mix's count and loudness.
        export_ended(&mut menu, Path::new("song"), Some(4), None);
        assert_eq!((menu.exports(), menu.export_loudness()), (1, Some(-14.0)));
    }

    #[test]
    fn another_song_forgets_the_last_exports_loudness() {
        let mut menu = FileMenu::new(&Project::default(), Vec::new(), None);
        exported(&mut menu, -14.0);
        assert_eq!(menu.export_loudness(), Some(-14.0));
        menu.song_replaced();
        assert_eq!(menu.export_loudness(), None);
    }

    /// Picks `path` in the file dialog the menu showed last.
    fn answer_dialog(h: &mut Harness<'_, State>, path: Option<PathBuf>) {
        pick_in_dialog(path);
        h.run();
    }

    fn harness() -> Harness<'static, State> {
        harness_with(FileMenu::new(&Project::default(), Vec::new(), None))
    }

    /// The File menu and the project's name, for `menu`, whose dialogs the tests answer.
    fn harness_with(mut menu: FileMenu) -> Harness<'static, State> {
        menu.picker = test_picker;
        let mut harness = Harness::builder()
            .with_size(vec2(700.0, 300.0))
            .build_ui_state(
                crate::theme::themed(|ui, state: &mut State| {
                    ui.horizontal(|ui| {
                        if state
                            .menu
                            .menu(ui, &mut state.project, state.locked, |_| true, |_| {})
                        {
                            state.replaced += 1;
                        }
                        state.menu.project_name(ui, &state.project);
                    });
                }),
                State {
                    menu,
                    project: Project::default(),
                    replaced: 0,
                    locked: false,
                },
            );
        harness.run();
        harness
    }

    /// Opens `dialog` as if from the menu, then picks `path` in it.
    fn choose(h: &mut Harness<'_, State>, dialog: Dialog, path: Option<PathBuf>) {
        let (send, receive) = mpsc::channel();
        h.state_mut().menu.dialog = Some((dialog, receive));
        h.run();
        send.send(path).unwrap();
        h.run();
    }

    fn pick(h: &mut Harness<'_, State>, item: &str) {
        h.get_by_label("File").click();
        h.run();
        h.get_by_label(item).click();
        h.run();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("synth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn add_note(h: &mut Harness<'_, State>, start: u32) {
        let track = h.state_mut().project.track_mut(0).unwrap();
        track.add_note(Note::new(start, PPQ, 60));
        h.run();
    }

    /// Picks `answer` in the question about unsaved changes.
    fn answer(h: &mut Harness<'_, State>, answer: &str) {
        h.get_by_label("Save the changes to “Untitled”?");
        h.get_by_role_and_label(Role::Button, answer).click();
        h.run();
    }

    #[test]
    fn new_and_open_ask_before_unsaved_changes_are_lost() {
        let dir = temp_dir("question");
        let mut h = harness();
        add_note(&mut h, 0);
        let edited = h.state().project.clone();
        pick(&mut h, "New");
        answer(&mut h, "Cancel");
        assert_eq!(h.state().project, edited);
        assert!(
            h.query_by_label("Don't save").is_none(),
            "the question is gone"
        );

        // Save, with no file yet: Save as… names it, then New goes ahead.
        pick(&mut h, "New");
        answer(&mut h, "Save");
        answer_dialog(&mut h, Some(dir.join("first")));
        let first = dir.join("first.synth.json");
        assert_eq!(project_file::load(&first).unwrap(), edited);
        assert_eq!(h.state().project, Project::default());
        // Save as… cancelled: nothing is lost, and New waits.
        add_note(&mut h, 0);
        pick(&mut h, "New");
        answer(&mut h, "Save");
        answer_dialog(&mut h, None);
        assert_eq!(h.state().project, edited);

        // Don't save: the changes go.
        pick(&mut h, "New");
        answer(&mut h, "Don't save");
        assert_eq!(h.state().project, Project::default());
        assert_eq!(h.state().replaced, 2);

        // Save, with a file: it saves there, then Open… shows its dialog.
        choose(&mut h, Dialog::Open, Some(first.clone()));
        add_note(&mut h, PPQ);
        let changed = h.state().project.clone();
        pick(&mut h, "Open…");
        h.get_by_label("Save the changes to “first”?");
        h.get_by_role_and_label(Role::Button, "Save").click();
        h.run();
        assert_eq!(project_file::load(&first).unwrap(), changed);
        answer_dialog(&mut h, None);
        assert_eq!(h.state().project, changed);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_midi_writes_the_song_and_import_midi_makes_an_unsaved_one_of_a_file() {
        let dir = temp_dir("midi");
        let mut h = harness();
        add_note(&mut h, PPQ);
        let edited = h.state().project.clone();
        pick(&mut h, "Export MIDI…");
        answer_dialog(&mut h, Some(dir.join("song")));
        let exported = dir.join("song.mid");
        h.get_by_label(&format!("Exported {}", exported.display()));
        // A name typed with the other extension keeps it.
        pick(&mut h, "Export MIDI…");
        answer_dialog(&mut h, Some(dir.join("other.midi")));
        assert!(dir.join("other.midi").exists());

        // Importing asks first about the unsaved note; then the song is the file's.
        std::fs::write(dir.join("not.mid"), "not MIDI").unwrap();
        pick(&mut h, "Import MIDI…");
        answer(&mut h, "Don't save");
        answer_dialog(&mut h, Some(dir.join("not.mid")));
        assert_eq!(
            h.state().project,
            edited,
            "a file that isn't MIDI changes nothing"
        );
        assert_eq!(h.state().replaced, 0);
        pick(&mut h, "Import MIDI…");
        answer(&mut h, "Don't save");
        answer_dialog(&mut h, Some(exported.clone()));
        assert_eq!(h.state().replaced, 1);
        let notes = h.state().project.tracks()[0].notes().to_vec();
        assert_eq!(
            notes.iter().map(|n| (n.start, n.key)).collect::<Vec<_>>(),
            [(PPQ, 60)]
        );
        h.get_by_label(&format!("Imported {}", exported.display()));
        // It has no file of its own yet.
        h.get_by_label("Untitled *");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_edit_made_while_a_file_is_picked_is_asked_about_before_the_file_replaces_it() {
        let dir = temp_dir("edit-while-picking");
        let mut song = Project::default();
        song.track_mut(0).unwrap().add_note(Note::new(0, PPQ, 72));
        let (file, midi) = (dir.join("song.synth.json"), dir.join("song.mid"));
        project_file::save(&file, &song).unwrap();
        midi_file::save(&midi, &song).unwrap();
        let button = |h: &mut Harness<'_, State>, label| {
            h.get_by_role_and_label(Role::Button, label).click();
            h.run();
        };
        let mut h = harness();
        // Nothing to ask about when Open… starts; then an edit while its dialog is open.
        pick(&mut h, "Open…");
        add_note(&mut h, 0);
        answer_dialog(&mut h, Some(file.clone()));
        button(&mut h, "Don't save");
        assert_eq!(h.state().project, song);
        // Asked as Import MIDI… starts, and nothing changed since: no second question.
        add_note(&mut h, PPQ);
        pick(&mut h, "Import MIDI…");
        button(&mut h, "Don't save");
        answer_dialog(&mut h, Some(midi.clone()));
        assert!(h.query_by_label("Don't save").is_none());
        assert_eq!(h.state().replaced, 2);
        // An edit while it picks: Cancel keeps it.
        pick(&mut h, "Import MIDI…");
        button(&mut h, "Don't save");
        add_note(&mut h, 2 * PPQ);
        let edited = h.state().project.clone();
        answer_dialog(&mut h, Some(midi));
        button(&mut h, "Cancel");
        assert_eq!(h.state().project, edited);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quit_asks_first_about_unsaved_changes() {
        let mut h = harness();
        add_note(&mut h, 0);
        pick(&mut h, "Quit");
        h.get_by_label("Save the changes to “Untitled”?");
        // Escape answers Cancel.
        h.key_press(Key::Escape);
        h.step();
        assert!(!told_to_close(&h));
        h.run();
        assert!(
            h.query_by_label("Don't save").is_none(),
            "the question is gone"
        );
        pick(&mut h, "Quit");
        h.get_by_role_and_label(Role::Button, "Don't save").click();
        h.step();
        assert!(told_to_close(&h));

        let mut h = harness();
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Quit").click();
        h.step();
        assert!(told_to_close(&h), "nothing to lose: no question");
    }

    /// Runs frames at `seconds` on the app's clock, which stays there.
    fn at(h: &mut Harness<'_, State>, seconds: f64) {
        h.input_mut().time = Some(seconds);
        h.run();
    }

    /// The run's autosaved copy, and the file it belongs to.
    fn copy(h: &Harness<'_, State>) -> Option<(Project, Option<PathBuf>)> {
        h.state().menu.autosave.copy()
    }

    #[test]
    fn unsaved_changes_are_autosaved_each_minute_until_saved() {
        let dir = temp_dir("autosave");
        let data = dir.join("data");
        let mut h = harness_with(FileMenu::new(
            &Project::default(),
            Vec::new(),
            Some(data.clone()),
        ));
        at(&mut h, 5.0);
        add_note(&mut h, 0);
        at(&mut h, 64.9);
        assert!(copy(&h).is_none(), "not yet a minute");
        at(&mut h, 65.0);
        assert_eq!(copy(&h), Some((h.state().project.clone(), None)));

        add_note(&mut h, PPQ);
        at(&mut h, 124.9);
        assert_ne!(
            copy(&h).unwrap().0,
            h.state().project,
            "the next copy waits a minute"
        );
        at(&mut h, 125.0);
        assert_eq!(copy(&h).unwrap().0, h.state().project);

        // Saved: the copy goes, and the next change starts a new minute.
        choose(&mut h, Dialog::SaveAs, Some(dir.join("song")));
        assert!(copy(&h).is_none());
        add_note(&mut h, 2 * PPQ);
        at(&mut h, 184.9);
        assert!(copy(&h).is_none());
        at(&mut h, 185.0);
        let song = dir.join("song.synth.json");
        assert_eq!(copy(&h), Some((h.state().project.clone(), Some(song))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_save_removes_the_autosaved_copy_at_once() {
        // A child process started meanwhile would keep the ended run's lock (crash tests).
        let _spawning = crate::crash::tests::SPAWNING.lock();
        let dir = temp_dir("saved-copy");
        let data = dir.join("data");
        let song = dir.join("song.synth.json");
        project_file::save(&song, &Project::default()).unwrap();
        let mut edited = Project::default();
        edited.track_mut(0).unwrap().add_note(Note::new(0, PPQ, 60));
        // A run autosaves the edited song, then ends without saving it.
        let mut autosave = Autosave::new(Some(data.clone()));
        autosave.tick(0.0, &edited, Some(&song), true);
        autosave.tick(crate::autosave::INTERVAL, &edited, Some(&song), true);
        drop(autosave);
        let mut h = harness_with(FileMenu::new(
            &Project::default(),
            Vec::new(),
            Some(data.clone()),
        ));
        let ctx = h.ctx.clone();
        let State { menu, project, .. } = h.state_mut();
        assert!(menu.ask(&ctx, Pending::Recover(0), project));
        h.step();
        // Saved within the frame, as Ctrl+S can be: no frame passes before the check.
        let State { menu, project, .. } = h.state_mut();
        menu.run(&ctx, Action::Save, project);
        assert_eq!(project_file::load(&song).unwrap(), edited);
        let no_copy = |h: &Harness<'_, State>| {
            let left = Autosave::new(Some(data.clone())).left_over();
            copy(h).is_none() && left.is_empty()
        };
        assert!(no_copy(&h), "a crash now finds no copy");
        h.run();
        assert!(no_copy(&h));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_window_title_names_the_song_then_tinkertone() {
        let dir = temp_dir("title");
        let mut h = harness();
        h.run();
        assert_eq!(h.state().menu.title, "Untitled — TinkerTone");
        choose(&mut h, Dialog::SaveAs, Some(dir.join("song")));
        h.run();
        assert_eq!(h.state().menu.title, "song — TinkerTone");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_recent_holds_the_last_10_songs_newest_first() {
        let dir = temp_dir("recent");
        let mut h = harness();
        for name in ["a", "b", "a"] {
            choose(&mut h, Dialog::SaveAs, Some(dir.join(name)));
        }
        let path = |name: &str| dir.join(format!("{name}{EXTENSION}"));
        assert_eq!(h.state().menu.recent(), [path("a"), path("b")]);
        for i in 0..RECENT {
            choose(&mut h, Dialog::SaveAs, Some(dir.join(format!("s{i}"))));
        }
        assert_eq!(h.state().menu.recent().len(), RECENT);
        assert_eq!(h.state().menu.recent()[0], path("s9"));
        assert!(
            !h.state().menu.recent().contains(&path("b")),
            "the oldest went"
        );

        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Open recent").click();
        h.run();
        h.get_by_label("s3").click();
        h.run();
        h.get_by_label("s3");
        assert_eq!(h.state().menu.recent()[0], path("s3"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn opening_an_unknown_version_shows_an_error_and_keeps_the_open_project() {
        let dir = temp_dir("future");
        let path = dir.join("future.synth.json");
        let mut future: Value =
            serde_json::from_str(&synth_core::file::project_to_json(&Project::default())).unwrap();
        future["version"] = 4.into();
        std::fs::write(&path, future.to_string()).unwrap();

        let mut h = harness();
        add_note(&mut h, 0);
        let before = h.state().project.clone();
        choose(&mut h, Dialog::Open, Some(path));
        assert_eq!(h.state().project, before);
        assert_eq!(h.state().replaced, 0);
        h.get_by_label_contains("version 4 is not supported; this app opens versions 1 to 3");
        h.get_by_label("Untitled *");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_clears_the_unsaved_marker_and_open_and_new_replace_the_project() {
        let dir = temp_dir("files");
        let mut h = harness();
        h.get_by_label("Untitled");
        add_note(&mut h, 0);
        h.get_by_label("Untitled *");

        // Save As adds the extension and keeps the path for Save.
        choose(&mut h, Dialog::SaveAs, Some(dir.join("song")));
        let path = dir.join("song.synth.json");
        assert_eq!(project_file::load(&path).unwrap(), h.state().project);
        h.get_by_label("song");
        add_note(&mut h, PPQ);
        h.get_by_label("song *");
        pick(&mut h, "Save");
        h.get_by_label("song");
        let saved = h.state().project.clone();
        assert_eq!(project_file::load(&path).unwrap(), saved);

        pick(&mut h, "New");
        assert_eq!(h.state().project, Project::default());
        assert_eq!(h.state().replaced, 1);
        h.get_by_label("Untitled");

        choose(&mut h, Dialog::Open, Some(path));
        assert_eq!(h.state().project, saved);
        assert_eq!(h.state().replaced, 2);
        h.get_by_label("song");
        // Cancelling a dialog changes nothing.
        choose(&mut h, Dialog::Open, None);
        assert_eq!(h.state().project, saved);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Runs frames until the export has ended; a whole demo song takes a while.
    fn wait_for_export(h: &mut Harness<'_, State>) {
        for _ in 0..60_000 {
            h.run();
            if h.state().menu.export.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the export did not end");
    }

    /// An export under way as another song comes ends with its message, but counts
    /// neither as an export nor for its loudness: they were the old song's.
    #[test]
    fn an_export_of_a_song_since_replaced_counts_for_nothing() {
        let dir = temp_dir("stale");
        let mut h = harness();
        add_note(&mut h, 0);
        choose(&mut h, Dialog::ExportAudio, Some(dir.join("old")));
        assert!(h.state().menu.export.is_some());
        h.state_mut().menu.song_replaced();
        wait_for_export(&mut h);
        h.get_by_label_contains(&format!("Exported {}. ", dir.join("old.wav").display()));
        assert_eq!(h.state().menu.exports(), 0);
        assert_eq!(h.state().menu.export_loudness(), None);
        // The next one counts.
        choose(&mut h, Dialog::ExportAudio, Some(dir.join("new")));
        wait_for_export(&mut h);
        assert_eq!(h.state().menu.exports(), 1);
        assert!(h.state().menu.export_loudness().is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_export_writes_a_file_or_reports_why_not() {
        let dir = temp_dir("export");
        let mut h = harness();
        // An empty song: an error, and no file left behind.
        choose(&mut h, Dialog::ExportAudio, Some(dir.join("empty")));
        wait_for_export(&mut h);
        h.get_by_label_contains("the song has no notes");
        assert!(!dir.join("empty.wav").exists());

        add_note(&mut h, 0);
        choose(&mut h, Dialog::ExportAudio, Some(dir.join("song")));
        wait_for_export(&mut h);
        let mut wav = hound::WavReader::open(dir.join("song.wav")).unwrap();
        assert!(wav.duration() > 0);
        // It says the file's loudness, which the lessons see too.
        let samples: Vec<f32> = wav.samples().map(Result::unwrap).collect();
        let frames = samples.as_chunks::<2>().0;
        let lufs = synth_core::loudness::of(frames, crate::export::EXPORT_RATE as f32);
        assert!(lufs.is_finite());
        let shown = dir.join("song.wav").display().to_string();
        h.get_by_label(&format!("Exported {shown}. −15.5 LUFS"));
        assert_eq!(h.state().menu.export_loudness(), Some(lufs));
        // Exporting doesn't save the project.
        h.get_by_label("Untitled *");
        h.get_by_label("File").click();
        h.run();
        assert!(
            !h.get_by_label("Export audio…")
                .accesskit_node()
                .is_disabled()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_typed_extension_picks_the_format_and_the_dialog_lists_the_last_one_first() {
        let dir = temp_dir("formats");
        let mut h = harness();
        // As where LAME is beside the app; this test exports no MP3.
        h.state_mut().menu.mp3 = Ok(());
        add_note(&mut h, 0);
        let (wav, mp3, flac, ogg, opus) = (
            "WAV (32-bit float)",
            "MP3 (320 kbps)",
            "FLAC (24-bit)",
            "OGG Vorbis (quality 6)",
            "Opus (160 kbps)",
        );
        assert_eq!(
            shown(&mut h),
            (
                "Untitled.wav".to_owned(),
                kinds([wav, mp3, flac, ogg, opus])
            )
        );
        answer_dialog(&mut h, Some(dir.join("song.FLAC")));
        wait_for_export(&mut h);
        h.get_by_label_contains(&format!("Exported {}. ", dir.join("song.FLAC").display()));
        let flac_file = std::fs::read(dir.join("song.FLAC")).unwrap();
        assert_eq!(&flac_file[..4], b"fLaC");
        // FLAC first next time; a name without an extension gets its.
        assert_eq!(
            shown(&mut h),
            (
                "Untitled.flac".to_owned(),
                kinds([flac, wav, mp3, ogg, opus])
            )
        );
        answer_dialog(&mut h, Some(dir.join("mix")));
        wait_for_export(&mut h);
        assert_eq!(&std::fs::read(dir.join("mix.flac")).unwrap()[..4], b"fLaC");
        assert_eq!(shown(&mut h).1[0], flac);
        answer_dialog(&mut h, Some(dir.join("mix.ogg")));
        wait_for_export(&mut h);
        assert_eq!(&std::fs::read(dir.join("mix.ogg")).unwrap()[..4], b"OggS");
        assert_eq!(
            shown(&mut h),
            (
                "Untitled.ogg".to_owned(),
                kinds([ogg, wav, mp3, flac, opus])
            )
        );
        answer_dialog(&mut h, Some(dir.join("mix.Opus")));
        wait_for_export(&mut h);
        let opus_file = std::fs::read(dir.join("mix.Opus")).unwrap();
        assert_eq!(opus_file[28..36], *b"OpusHead");
        assert_eq!(
            shown(&mut h),
            (
                "Untitled.opus".to_owned(),
                kinds([opus, wav, mp3, flac, ogg])
            )
        );
        answer_dialog(&mut h, None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Picks Export audio… and returns the name its dialog suggests, and its file types.
    fn shown(h: &mut Harness<'_, State>) -> (String, Vec<String>) {
        pick(h, "Export audio…");
        PICKED.with(|picked| picked.borrow_mut().take().unwrap())
    }

    fn kinds<const N: usize>(kinds: [&str; N]) -> Vec<String> {
        kinds.map(str::to_owned).to_vec()
    }

    #[test]
    fn without_lame_mp3_is_listed_unavailable_says_why_and_a_bare_name_gets_wav() {
        let dir = temp_dir("mp3");
        let mut h = harness();
        add_note(&mut h, 0);
        let why = "LAME's library libmp3lame.so.0 is not beside the app";
        h.state_mut().menu.mp3 = Err(why.to_owned());
        let unavailable = format!("MP3 (320 kbps), unavailable: {why}");
        assert_eq!(shown(&mut h).1[1], unavailable);
        let mix = dir.join("mix.mp3");
        std::fs::write(&mix, "an older mix").unwrap();
        answer_dialog(&mut h, Some(mix.clone()));
        let shown_mix = mix.display();
        h.get_by_label(&format!(
            "Could not export {shown_mix}: MP3 is unavailable: {why}"
        ));
        assert!(h.state().menu.export.is_none(), "nothing exported");
        assert_eq!(std::fs::read_to_string(&mix).unwrap(), "an older mix");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // WAV stays first, even with MP3 chosen last, and a name without an extension
        // gets it, as the dialog suggested.
        h.state_mut().menu.format = Format::Mp3;
        assert_eq!(shown(&mut h).0, "Untitled.wav");
        answer_dialog(&mut h, Some(dir.join("mix")));
        wait_for_export(&mut h);
        h.get_by_label_contains(&format!("Exported {}. ", dir.join("mix.wav").display()));
        assert!(hound::WavReader::open(dir.join("mix.wav")).is_ok());

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn with_lame_mp3_exports_and_comes_first_next_time() {
        let dir = temp_dir("lame");
        let mut h = harness();
        add_note(&mut h, 0);
        assert_eq!(h.state().menu.mp3, Ok(()), "LAME loads beside the build");
        assert_eq!(shown(&mut h).1[1], "MP3 (320 kbps)");
        let mix = dir.join("mix.mp3");
        answer_dialog(&mut h, Some(mix.clone()));
        wait_for_export(&mut h);
        h.get_by_label_contains(&format!("Exported {}. ", mix.display()));
        assert_eq!(std::fs::read(&mix).unwrap()[..2], [0xFF, 0xFB]);
        assert_eq!(shown(&mut h).0, "Untitled.mp3", "MP3 first next time");
        answer_dialog(&mut h, None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_stems_writes_a_file_per_heard_track_into_the_folder_alike_each_time() {
        let dir = temp_dir("stems");
        let mut h = harness();
        let export = |h: &mut Harness<'_, State>| {
            pick(h, "Export stems…");
            answer_dialog(h, Some(dir.clone()));
            wait_for_export(h);
        };
        // Nothing heard has notes: an error, and nothing written.
        export(&mut h);
        let shown = dir.display();
        h.get_by_label(&format!(
            "Could not export stems to {shown}: no track that is heard has notes"
        ));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        // Two heard tracks with notes, a muted one and an empty one.
        add_note(&mut h, 0);
        let project = &mut h.state_mut().project;
        let instrument = (*project.tracks()[0].instrument).clone();
        for (name, notes, mute) in [("Bass", 1, false), ("Muted", 1, true), ("Empty", 0, false)] {
            let mut track = Track::new(name, instrument.clone());
            for _ in 0..notes {
                track.add_note(Note::new(0, PPQ, 48)).unwrap();
            }
            track.mute = mute;
            project.add_track(track).unwrap();
        }
        // In the folder already: a stem of the same name, and a file of the user's.
        let names = ["Untitled - 01 Track 1.wav", "Untitled - 02 Bass.wav"];
        std::fs::write(dir.join(names[0]), "an older stem").unwrap();
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        let stems = |h: &mut Harness<'_, State>| {
            export(h);
            h.get_by_label(&format!("Exported 2 stems to {shown}"));
            names.map(|name| std::fs::read(dir.join(name)).unwrap())
        };
        let first = stems(&mut h);
        let mut listed: Vec<String> = (std::fs::read_dir(&dir).unwrap())
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        listed.sort();
        assert_eq!(listed, [names[0], names[1], "notes.txt"]);
        assert_eq!(
            std::fs::read_to_string(dir.join("notes.txt")).unwrap(),
            "mine"
        );
        let frames = first.each_ref().map(|wav| {
            let reader = hound::WavReader::new(&wav[..]).unwrap();
            reader.duration()
        });
        assert!(frames[0] > 0 && frames[0] == frames[1], "{frames:?}");
        assert!(stems(&mut h) == first, "byte-identical");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_stems_writes_the_format_chosen_last_and_names_the_stems_it_clips() {
        let dir = temp_dir("stem-format");
        let mut h = harness();
        // Track 1, a chord at +12 dB, peaks over full scale before the master; Quiet
        // doesn't.
        let project = &mut h.state_mut().project;
        let loud = project.track_mut(0).unwrap();
        loud.gain_db = 12.0;
        for key in [48, 52, 55, 60, 64, 67] {
            loud.add_note(Note::new(0, 4 * PPQ, key)).unwrap();
        }
        let mut quiet = Track::new("Quiet", (*loud.instrument).clone());
        let mut note = Note::new(0, PPQ, 72);
        note.vel = 0.2;
        quiet.add_note(note).unwrap();
        project.add_track(quiet).unwrap();
        let names = ["Untitled - 01 Track 1", "Untitled - 02 Quiet"];
        let stems = |h: &mut Harness<'_, State>, mix: &str| {
            // Export audio… picks the format from the name typed.
            choose(h, Dialog::ExportAudio, Some(dir.join(mix)));
            wait_for_export(h);
            pick(h, "Export stems…");
            answer_dialog(h, Some(dir.clone()));
            wait_for_export(h);
        };
        stems(&mut h, "mix.flac");
        for name in names {
            let flac = std::fs::read(dir.join(format!("{name}.flac"))).unwrap();
            assert!(flac.starts_with(b"fLaC"), "{name} is FLAC");
        }
        // One message: the export, then the stem it clipped, with its peak, and the advice.
        let exported = format!(
            "Exported 2 stems to {}. Stem 01 Track 1 peaks at +",
            dir.display()
        );
        h.get_by_label_contains(&exported);
        h.get_by_label_contains(" dBFS and is clipped; export stems as WAV to keep them whole.");
        // As WAV, kept whole: nothing to tell.
        stems(&mut h, "mix.wav");
        for name in names {
            let wav = hound::WavReader::open(dir.join(format!("{name}.wav"))).unwrap();
            assert_eq!(wav.spec().sample_format, hound::SampleFormat::Float);
        }
        h.get_by_label(&format!("Exported 2 stems to {}", dir.display()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_band_demo_saved_opened_again_and_exported_twice_gives_byte_identical_files() {
        let dir = temp_dir("determinism");
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut h = harness();
        choose(
            &mut h,
            Dialog::Open,
            Some(examples.join("band-demo.synth.json")),
        );
        // Recorded instruments, through effects: the reverb's sends.
        let tracks = h.state().project.tracks();
        assert!(tracks.iter().any(|t| t.instrument.name == "Grand piano"));
        assert!(tracks.iter().any(|t| t.sends_db[0] > SEND_OFF_DB));
        let export = |h: &mut Harness<'_, State>, name: &str| {
            choose(h, Dialog::ExportAudio, Some(dir.join(name)));
            wait_for_export(h);
            std::fs::read(dir.join(format!("{name}.wav"))).unwrap()
        };
        let before = export(&mut h, "before");
        choose(&mut h, Dialog::SaveAs, Some(dir.join("band")));
        pick(&mut h, "New");
        choose(&mut h, Dialog::Open, Some(dir.join("band.synth.json")));
        h.get_by_label("band");
        let first = export(&mut h, "first");
        let second = export(&mut h, "second");
        assert!(first == second, "the two exports differ");
        assert!(
            first == before,
            "the export differs from the one before saving"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_waiting_for_its_save_name_is_not_lost_to_new() {
        let dir = temp_dir("pending");
        let mut h = harness();
        add_note(&mut h, 0);
        let edited = h.state().project.clone();
        // Save as… is waiting for a name when New is chosen.
        let (send, receive) = mpsc::channel();
        h.state_mut().menu.dialog = Some((Dialog::SaveAs, receive));
        h.run();
        pick(&mut h, "New");
        assert_eq!(h.state().project, edited);
        send.send(Some(dir.join("song"))).unwrap();
        h.run();
        assert_eq!(
            project_file::load(&dir.join("song.synth.json")).unwrap(),
            edited
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn while_a_dialog_is_open_new_and_open_wait_and_say_why() {
        let mut h = harness();
        h.state_mut().locked = true;
        h.get_by_label("File").click();
        h.run();
        let disabled =
            |h: &Harness<'_, State>, item| h.get_by_label(item).accesskit_node().is_disabled();
        assert!(disabled(&h, "New") && disabled(&h, "Open…"));
        assert!(!disabled(&h, "Save as…"), "saving the project is fine");
        actions::rest_on(&mut h, "Open…");
        h.get_by_label(INSTRUMENT_DIALOG_OPEN);
        // A dialog of the File menu's own holds up every command in it.
        h.state_mut().locked = false;
        let (_send, receive) = mpsc::channel();
        h.state_mut().menu.dialog = Some((Dialog::Open, receive));
        h.run();
        assert!(disabled(&h, "Save as…"));
        actions::rest_on(&mut h, "Save as…");
        h.get_by_label(DIALOG_OPEN);
        h.get_by_label("New").click();
        h.run();
        assert_eq!(h.state().replaced, 0);
    }

    #[test]
    fn names_typed_without_the_extension_get_it() {
        let named = |p: &str, ext| with_extension(PathBuf::from(p), ext);
        assert_eq!(
            named("/a/song", EXTENSION),
            PathBuf::from("/a/song.synth.json")
        );
        assert_eq!(
            named("/a/song.synth.json", EXTENSION),
            PathBuf::from("/a/song.synth.json")
        );
        assert_eq!(
            named("/a/my.song", EXTENSION),
            PathBuf::from("/a/my.song.synth.json")
        );
        let wav = Format::Wav.extension();
        assert_eq!(named("/a/mix", wav), PathBuf::from("/a/mix.wav"));
        assert_eq!(named("/a/mix.wav", wav), PathBuf::from("/a/mix.wav"));
    }
}
