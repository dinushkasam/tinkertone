//! Crash reports (beta design §5.2): a panic writes one to the data folder, without the
//! user's home folder or name, and the next launch asks whether to send it, unless
//! Settings' Send crash reports is on. Nothing is sent without a yes.

use std::backtrace::Backtrace;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{self, Button, Context, Id, Modal, RichText, ScrollArea, TextEdit, vec2};
use egui_material_icons::icons::ICON_BUG_REPORT;

use crate::report::{self, Outcome, Parcel, Report};
use crate::settings::Settings;
use crate::{actions, start, theme};

/// The folder in the data folder where crash reports wait.
const FOLDER: &str = "Crash reports";
/// The sheet's widest.
const SHEET_WIDTH: f32 = 640.0;

/// The crash reports' folder in the data folder `data`.
pub fn folder(data: &Path) -> PathBuf {
    data.join(FOLDER)
}

/// The argument that makes the app crash at once, after its panic hook is set: a shipped
/// package's crash report, backtrace and all, can be checked on each platform.
pub const TEST_ARG: &str = "--crash-test";

/// Crashes on purpose, with a plain message, for [`TEST_ARG`].
pub fn test_crash() -> ! {
    panic!("A test crash, asked for with --crash-test");
}

/// Makes a panic write a crash report to the Crash reports folder in `data`, then report
/// as it did before. Without a data folder, panics are left as they are.
pub fn install(data: Option<&Path>) {
    let Some(folder) = data.map(folder) else {
        return;
    };
    let private = Private::here();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // A debug build aborts at any allocation in the audio callback (README); allowing it
        // here writes the report first, the abort coming as the panic unwinds. std formats a
        // formatted message (an index out of bounds, `.expect("…")`) before any hook, so in a
        // debug build that one aborts first. Release builds have no guard.
        assert_no_alloc::permit_alloc(|| {
            let thread = std::thread::current();
            let name = thread.name().unwrap_or("<unnamed>");
            let message = format!("thread '{name}' {info}");
            let backtrace = Backtrace::force_capture().to_string();
            if let Err(e) = record(&folder, &private, &message, &backtrace) {
                eprintln!("The crash report couldn't be written: {e}");
            }
            previous(info);
        });
    }));
}

/// Writes a crash report of `message` and `backtrace` to `folder`, `private` taken out of
/// both, deleting the oldest there past [`report::LIMIT`]; its path.
pub fn record(
    folder: &Path,
    private: &Private,
    message: &str,
    backtrace: &str,
) -> Result<PathBuf, String> {
    let report = Report::crash(&private.scrub(message), &private.scrub(backtrace));
    report::new_file(folder, "crash", &report.json()).map(|(path, _)| path)
}

/// What a report leaves out: the user's home folder and user name.
pub struct Private {
    home: Option<String>,
    user: Option<String>,
    /// Whether paths compare without case, as on Windows.
    fold_case: bool,
}

impl Private {
    /// This user's.
    pub fn here() -> Self {
        let user = ["USER", "USERNAME", "LOGNAME"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|user| !user.is_empty()));
        Self::of(
            std::env::home_dir().map(|home| home.to_string_lossy().into_owned()),
            user,
            cfg!(windows),
        )
    }

    /// `home` and `user`'s, a home of a character or none (such as `/`) left out; with
    /// `fold_case`, paths match in any case.
    pub fn of(home: Option<String>, user: Option<String>, fold_case: bool) -> Self {
        let home = home.map(|home| home.trim_end_matches(['/', '\\']).to_owned());
        Self {
            home: home.filter(|home| home.len() > 1),
            user: user.filter(|user| !user.is_empty()),
            fold_case,
        }
    }

    /// `text` with the home folder as `~`, then the user name as `<user>` wherever it is a
    /// whole path component, after a `/` or `\` and up to the next one or the path's end.
    /// The name in ordinary text stays as it is.
    pub fn scrub(&self, text: &str) -> String {
        let separator = |c: Option<char>| matches!(c, Some('/' | '\\'));
        // Where a path component ends.
        let ends = |c: Option<char>| {
            c.is_none_or(|c| {
                matches!(c, '/' | '\\' | ':' | '"' | '\'' | '`' | ')' | ',' | ';')
                    || c.is_whitespace()
            })
        };
        let mut text = match &self.home {
            Some(home) => replace(text, home, "~", self.fold_case, |_, after| ends(after)),
            None => text.to_owned(),
        };
        if let Some(user) = &self.user {
            text = replace(&text, user, "<user>", self.fold_case, |before, after| {
                separator(before) && ends(after)
            });
        }
        text
    }
}

/// `text` with each `find` (in any case with `fold_case`) that `alone` accepts, given the
/// characters before and after it, as `with`.
fn replace(
    text: &str,
    find: &str,
    with: &str,
    fold_case: bool,
    alone: impl Fn(Option<char>, Option<char>) -> bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let found = matches_at(&text[at..], find, fold_case);
        let before = text[..at].chars().next_back();
        match found {
            Some(len) if alone(before, text[at + len..].chars().next()) => {
                out.push_str(with);
                at += len;
            }
            _ => {
                let c = text[at..].chars().next().expect("not at the end");
                out.push(c);
                at += c.len_utf8();
            }
        }
    }
    out
}

/// The length in `text` of `find` at its start, if it is there (in any case with
/// `fold_case`).
fn matches_at(text: &str, find: &str, fold_case: bool) -> Option<usize> {
    if !fold_case {
        return text.starts_with(find).then_some(find.len());
    }
    let mut len = 0;
    let mut chars = text.chars();
    for wanted in find.chars() {
        let c = chars.next()?;
        if !c.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
        len += c.len_utf8();
    }
    Some(len)
}

/// The crash reports waiting in `folder`, oldest first; a file that isn't one is passed
/// over.
pub fn pending(folder: Option<&Path>) -> Vec<(PathBuf, Report)> {
    let paths = folder.map(report::reports_in).unwrap_or_default();
    (paths.into_iter())
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let report = serde_json::from_str(&text).ok()?;
            Some((path, report))
        })
        .collect()
}

/// A crash report as the sheet shows it: every field it sends.
fn text(report: &Report) -> String {
    let mut text = format!(
        "Version: {}\nOS: {}\n\n{}",
        report.version, report.os, report.message
    );
    if let Some(backtrace) = &report.backtrace {
        text.push_str("\n\n");
        text.push_str(backtrace);
    }
    text
}

/// The next launch's question about the crash reports written since the last: Send, or
/// Don't send.
pub struct CrashSheet {
    reports: Vec<(PathBuf, Report)>,
    /// The reports as the sheet shows them.
    shown: String,
    state: State,
}

enum State {
    Asking,
    Sending(Receiver<Outcome>),
    Done(Outcome),
    Closed,
}

impl CrashSheet {
    /// The question about `reports`; with none, no question.
    pub fn new(reports: Vec<(PathBuf, Report)>) -> Self {
        let state = if reports.is_empty() {
            State::Closed
        } else {
            State::Asking
        };
        let shown = (reports.iter())
            .map(|(_, report)| text(report))
            .collect::<Vec<_>>()
            .join("\n\n");
        Self {
            reports,
            shown,
            state,
        }
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.state, State::Closed)
    }

    /// Shows the sheet while it is open. Send switches on `settings`' Send crash reports
    /// and sends the reports to `endpoint`; Don't send deletes them; closing it leaves
    /// them for the next launch to ask about again.
    pub fn show(&mut self, ctx: &Context, settings: &mut Settings, endpoint: Option<&str>) {
        if let State::Sending(outcome) = &self.state {
            match outcome.try_recv() {
                Ok(outcome) => self.state = State::Done(outcome),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.state = State::Done(Outcome::Kept),
            }
        }
        if !self.is_open() {
            return;
        }
        let visuals = ctx.global_style().visuals.clone();
        let p = theme::palette(&visuals);
        let window = ctx.content_rect();
        let width = (window.width() - 2.0 * (start::MARGIN + start::PAD)).min(SHEET_WIDTH);
        let mut send = false;
        let mut discard = false;
        let mut close = false;
        let modal = Modal::new(Id::unique("crash sheet"))
            .backdrop_color(start::scrim(&p, visuals.dark_mode))
            .frame(start::sheet_frame(&p, &visuals))
            .show(ctx, |ui| {
                ui.set_width(width);
                let line = "An error in its code stopped it, and it wrote a report. Send the \
                            report so the error can be fixed?";
                let help = "Closes this without sending. The next launch asks again.";
                let title = "The app closed unexpectedly";
                close = start::header(ui, &p, ICON_BUG_REPORT, title, line, help);
                ui.add_space(16.0);
                match &self.state {
                    State::Asking => {
                        let label = ui.label("What it sends");
                        let shown = &mut self.shown.as_str();
                        ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            let field = TextEdit::multiline(shown)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY);
                            let field = ui.add(field).labelled_by(label.id);
                            let help = "The report as it would be sent, all of it. Select it \
                                        to copy it.";
                            actions::describe(field, "What it sends", help, Ok(()));
                        });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "In file paths, your home folder becomes ~, and a folder named \
                                 just as your user name becomes <user>. Your name inside a \
                                 longer folder name, such as alice-project, stays. No song is \
                                 in it.",
                            )
                            .color(p.muted),
                        );
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            let size = vec2(112.0, theme::CONTROL_HEIGHT + 4.0);
                            let help = "Sends the report to the app's developers, and \
                                        switches on Send crash reports, so later ones go \
                                        without asking.";
                            let button = ui.add(Button::new("Send").min_size(size));
                            send = actions::describe(button, "Send", help, Ok(())).clicked();
                            let help = "Deletes the report without sending it.";
                            let button = ui.add(Button::new("Don't send").min_size(size));
                            discard =
                                actions::describe(button, "Don't send", help, Ok(())).clicked();
                        });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Send also switches on Send crash reports in Settings, so \
                                 later reports go without asking. Settings switches it off.",
                            )
                            .color(p.muted),
                        );
                    }
                    State::Sending(_) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Sending…");
                        });
                    }
                    State::Done(outcome) => {
                        ui.label(outcome.text());
                        ui.add_space(16.0);
                        let size = vec2(112.0, theme::CONTROL_HEIGHT + 4.0);
                        let button = ui.add(Button::new("Done").min_size(size));
                        let help = "Closes this.";
                        close |= actions::describe(button, "Done", help, Ok(())).clicked();
                    }
                    State::Closed => {}
                }
            });
        if send {
            settings.send_crash_reports = true;
            let parcels = (self.reports.drain(..))
                .map(|(path, _)| Parcel::File(path))
                .collect();
            self.state = State::Sending(report::spawn(ctx, endpoint.map(str::to_owned), parcels));
        } else if discard {
            for (path, _) in self.reports.drain(..) {
                let _ = std::fs::remove_file(path);
            }
            self.state = State::Closed;
        } else if close || modal.should_close() {
            self.state = State::Closed;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::process::Command;

    use parking_lot::{Mutex, const_mutex};

    use super::*;
    use crate::report::tests::folder as temp_folder;

    /// Held while a test starts a child process, and by the tests that need a file lock
    /// released when its file closes (the autosave tests). A child holds copies of the
    /// test process's open files from fork until exec, so a lock dropped then stays taken.
    /// `spawn` returns once the child has exec'd.
    pub(crate) static SPAWNING: Mutex<()> = const_mutex(());

    #[test]
    fn the_home_folder_and_user_name_are_taken_out_of_paths() {
        let private = Private::of(
            Some("/home/alice/".to_owned()),
            Some("alice".to_owned()),
            false,
        );
        let text = "at /home/alice/Music/a.json, /home/alice2/b\nby alice, not malice\n\
                    /media/alice/USB and /srv/alice_2/x /mnt/alice: '/tmp/alice'";
        assert_eq!(
            private.scrub(text),
            "at ~/Music/a.json, /home/alice2/b\nby alice, not malice\n\
             /media/<user>/USB and /srv/alice_2/x /mnt/<user>: '/tmp/<user>'"
        );
        // A name of any length, as a path component only.
        let private = Private::of(Some("/home/an".to_owned()), Some("an".to_owned()), false);
        assert_eq!(
            private.scrub("/media/an/song: an error in /home/an/x, an.txt"),
            "/media/<user>/song: an error in ~/x, an.txt"
        );
        // Windows paths, in any case there; elsewhere case counts.
        let windows = Private::of(
            Some("C:\\Users\\Alice".to_owned()),
            Some("Alice".to_owned()),
            true,
        );
        assert_eq!(
            windows.scrub("c:\\users\\alice\\song and D:\\ALICE\\x, Alice said"),
            "~\\song and D:\\<user>\\x, Alice said"
        );
        let linux = Private::of(
            Some("/home/Alice".to_owned()),
            Some("Alice".to_owned()),
            false,
        );
        assert_eq!(linux.scrub("/home/alice/x"), "/home/alice/x");
        // A home of `/` would take every slash.
        let private = Private::of(Some("/".to_owned()), None, false);
        assert_eq!(private.scrub("/a/b"), "/a/b");
    }

    #[test]
    fn a_crash_report_is_written_whole_and_found_at_the_next_launch() {
        let folder = temp_folder("crash-record");
        let private = Private::of(Some("/home/bob".to_owned()), Some("bob".to_owned()), false);
        let path = record(&folder, &private, "boom at /home/bob/x", "0: main\n").unwrap();
        let pending = pending(Some(&folder));
        assert_eq!(pending.len(), 1);
        let (found, report) = &pending[0];
        assert_eq!(*found, path);
        assert_eq!(report.message, "boom at ~/x");
        assert_eq!(report.backtrace.as_deref(), Some("0: main\n"));
        assert_eq!(report.kind, report::Kind::Crash);
        // Nothing half written is left beside it.
        let names: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// Set to a folder, [`crash_child`] installs the hook for that folder and panics as
    /// [`WHERE`] says.
    const CHILD: &str = "SYNTH_APP_CRASH_CHILD";
    /// `audio`: in the audio callback, with a plain message, as `unwrap()` gives; `ui`: on
    /// an ordinary thread, with a formatted message that names the home folder.
    const WHERE: &str = "SYNTH_APP_CRASH_WHERE";

    /// Run by the tests below in a process of its own; does nothing otherwise.
    #[test]
    #[ignore = "run in a process of its own by a test"]
    fn crash_child() {
        let Some(data) = std::env::var_os(CHILD) else {
            return;
        };
        install(Some(Path::new(&data)));
        if std::env::var(WHERE).as_deref() == Ok("audio") {
            // A debug build aborts at any allocation in the audio callback. A formatted
            // message would abort before any hook runs, as std formats it first (design §8).
            assert_no_alloc::assert_no_alloc(|| panic!("the engine stopped"));
        }
        let home = std::env::home_dir().unwrap();
        panic!(
            "can't open {}, nor /media/carol/song, for carol",
            home.join("song.synth.json").display()
        );
    }

    /// Runs [`crash_child`] in a process of its own, panicking `at`, with carol's home in
    /// a folder of its own; the one report it wrote.
    fn crash_in_a_child(at: &str) -> Report {
        let data = temp_folder(&format!("crash-child-{at}"));
        let spawning = SPAWNING.lock();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash::tests::crash_child"])
            .args(["--ignored", "--nocapture", "--test-threads=1"])
            .env(CHILD, &data)
            .env(WHERE, at)
            .env("HOME", data.join("carol-home"))
            .env("USER", "carol")
            .env("USERNAME", "carol")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        drop(spawning);
        let status = child.wait().unwrap();
        assert!(!status.success(), "it panicked");
        let mut pending = pending(Some(&super::folder(&data)));
        assert_eq!(pending.len(), 1, "a report was written");
        pending.remove(0).1
    }

    #[test]
    fn a_panic_writes_a_report_without_the_home_folder_or_user_name() {
        let report = crash_in_a_child("ui");
        assert!(
            report.message.starts_with("thread '")
                && report
                    .message
                    .contains("panicked at crates/synth-app/src/crash.rs:")
                && report
                    .message
                    .ends_with("can't open ~/song.synth.json, nor /media/<user>/song, for carol"),
            "{}",
            report.message
        );
        let backtrace = report.backtrace.as_deref().unwrap();
        assert!(backtrace.contains("crash_child"), "{backtrace}");
        // The name stays only as a word of the message.
        let message = report.message.replace("for carol", "");
        assert!(!backtrace.contains("carol") && !message.contains("carol"));
    }

    #[test]
    fn a_panic_in_the_audio_callback_writes_its_report_before_the_guard_aborts() {
        let report = crash_in_a_child("audio");
        assert!(
            report.message.ends_with("the engine stopped"),
            "{}",
            report.message
        );
    }
}
