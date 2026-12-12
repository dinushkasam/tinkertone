//! Autosave (MVP design §2.13): every 60 s while a song has unsaved changes, a copy goes
//! to the app's data folder, and goes again once the song is saved or its changes given
//! up. A copy found at launch means a run ended before saving, so the start screen offers
//! it back.
//!
//! Each run keeps its copy in a folder of its own, holding a lock on a file there while
//! the copy exists. Two runs at once then never write, offer or delete each other's copy:
//! a copy is left over only once its lock is free, which the system makes it when the run
//! that held it ends, however it ends. One run alone autosaving (a lock on the whole
//! folder) would leave a second run's song unguarded.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use synth_core::song::Project;

use crate::project_file;

/// Seconds from the first unsaved change, or the last copy, to the next copy.
pub const INTERVAL: f64 = 60.0;
/// The folder of the runs' folders, in the data folder.
const RUNS: &str = "autosave";
/// The copy, a project file like any other.
const COPY: &str = "autosave.synth.json";
/// Where the song's own file is, if it has one.
const COPY_OF: &str = "autosave-of.txt";
/// Locked while the run that made the folder is running and has a copy there.
const LOCK: &str = "lock";

/// This run's autosaved copy of the song, kept in a data folder (none: no autosave).
pub struct Autosave {
    /// The folder of the runs' folders.
    runs: Option<PathBuf>,
    /// This run's folder, named for the process and when it started.
    dir: Option<PathBuf>,
    /// The lock on this run's copy, held while there is one.
    lock: Option<File>,
    /// When the next copy is due, while there are unsaved changes.
    due: Option<f64>,
}

/// A copy a run left when it ended before saving.
#[derive(Debug, PartialEq)]
pub struct LeftOver {
    pub project: Project,
    /// The file the song belongs to, if it has one.
    pub path: Option<PathBuf>,
    /// When the copy was made.
    pub saved: Option<SystemTime>,
    /// The run's folder.
    dir: PathBuf,
}

impl Autosave {
    /// Autosave for a run, in the data folder `data` (none: no autosave).
    pub fn new(data: Option<PathBuf>) -> Self {
        let runs = data.map(|data| data.join(RUNS));
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        // Tests start several runs in one process, perhaps within the clock's resolution.
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{started}-{made}", std::process::id());
        Self {
            dir: runs.as_ref().map(|runs| runs.join(name)),
            runs,
            lock: None,
            due: None,
        }
    }

    /// Called every frame, at `now` seconds: while the song is `unsaved`, copies
    /// `project`, and `path`, the file it belongs to, a minute after the first unsaved
    /// change and every minute after; once it is saved again, removes the copy.
    pub fn tick(&mut self, now: f64, project: &Project, path: Option<&Path>, unsaved: bool) {
        if !unsaved {
            self.clear();
            return;
        }
        let due = *self.due.get_or_insert(now + INTERVAL);
        if now >= due {
            self.write(project, path);
            self.due = Some(now + INTERVAL);
        }
    }

    /// Writes the copy as a project file is saved, so a crash while writing leaves the
    /// last copy whole, under this run's lock. A copy that can't be written is reported
    /// and skipped, so the app goes on.
    fn write(&mut self, project: &Project, path: Option<&Path>) {
        let Some(dir) = &self.dir else { return };
        let written = std::fs::create_dir_all(dir)
            .and_then(|()| {
                if self.lock.is_none() {
                    let lock = File::create(dir.join(LOCK))?;
                    // Waits, at most, for a run looking whether this one has ended.
                    lock.lock()?;
                    self.lock = Some(lock);
                }
                match path.and_then(Path::to_str) {
                    Some(path) => std::fs::write(dir.join(COPY_OF), path),
                    // A path that isn't text: the copy comes back untitled.
                    None => remove(&dir.join(COPY_OF)),
                }
            })
            .map_err(|e| e.to_string())
            .and_then(|()| project_file::save(&dir.join(COPY), project));
        if let Err(e) = written {
            eprintln!("autosave: {e}");
        }
    }

    /// Removes the copy: the song was saved, or its changes given up.
    pub fn clear(&mut self) {
        self.due = None;
        let Some(lock) = self.lock.take() else { return };
        let dir = self.dir.as_ref().expect("a lock is in the run's folder");
        // The copy goes while the lock is held, so no other run takes it for left over.
        let _ = remove(&dir.join(COPY));
        let _ = remove(&dir.join(COPY_OF));
        drop(lock);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The copies runs left that ended before saving, the newest first: those whose lock
    /// is free. A copy that can't be read counts as none.
    pub fn left_over(&self) -> Vec<LeftOver> {
        let Some(Ok(runs)) = self.runs.as_ref().map(std::fs::read_dir) else {
            return Vec::new();
        };
        let mut left: Vec<LeftOver> = (runs.flatten())
            .map(|run| run.path())
            .filter(|dir| Some(dir) != self.dir.as_ref())
            .filter_map(|dir| {
                // A run still running holds its lock; one making its folder has no copy yet.
                let lock = File::open(dir.join(LOCK)).ok()?;
                lock.try_lock().ok()?;
                let (project, path) = read(&dir)?;
                let saved = (std::fs::metadata(dir.join(COPY)))
                    .and_then(|m| m.modified())
                    .ok();
                Some(LeftOver {
                    project,
                    path,
                    saved,
                    dir,
                })
            })
            .collect();
        left.sort_by_key(|left| std::cmp::Reverse(left.saved));
        left
    }

    /// Takes over `left`'s copy: this run copies its song at once, then deletes the left
    /// copy, so a crash in between still leaves one.
    pub fn recover(&mut self, left: &LeftOver) {
        self.write(&left.project, left.path.as_deref());
        discard(left);
    }

    /// This run's copy, as [`Autosave::left_over`] reads one.
    #[cfg(test)]
    pub fn copy(&self) -> Option<(Project, Option<PathBuf>)> {
        read(self.dir.as_ref()?)
    }
}

/// The copy in a run's folder `dir`, and the file its song belongs to.
fn read(dir: &Path) -> Option<(Project, Option<PathBuf>)> {
    let project = project_file::load(&dir.join(COPY)).ok()?;
    let path = std::fs::read_to_string(dir.join(COPY_OF))
        .ok()
        .map(PathBuf::from);
    Some((project, path))
}

/// Deletes a left-over copy.
pub fn discard(left: &LeftOver) {
    if let Err(e) = std::fs::remove_dir_all(&left.dir)
        && e.kind() != ErrorKind::NotFound
    {
        eprintln!("autosave: {e}");
    }
}

/// Removes `path`; already gone is fine.
fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use synth_core::song::{Note, PPQ};

    use super::*;

    /// A song with a note at `key`.
    fn song(key: u8) -> Project {
        let mut song = Project::default();
        song.track_mut(0).unwrap().add_note(Note::new(0, PPQ, key));
        song
    }

    /// A run in `data` that has autosaved `project` once.
    fn run_with_copy(data: &Path, project: &Project) -> Autosave {
        let mut run = Autosave::new(Some(data.to_owned()));
        run.tick(0.0, project, None, true);
        run.tick(INTERVAL, project, None, true);
        run
    }

    #[test]
    fn two_runs_at_once_keep_their_copies_apart() {
        // A child process started meanwhile would keep the first run's lock (crash tests).
        let _spawning = crate::crash::tests::SPAWNING.lock();
        let data = std::env::temp_dir().join(format!("synth-runs-{}", std::process::id()));
        let (a, b) = (song(60), song(72));
        let mut first = run_with_copy(&data, &a);
        let mut second = run_with_copy(&data, &b);
        assert_eq!(first.copy(), Some((a.clone(), None)));
        assert_eq!(
            second.copy(),
            Some((b.clone(), None)),
            "neither overwrote the other"
        );
        // While both run, neither copy is left over, so no run offers or deletes it.
        assert!(second.left_over().is_empty());
        assert!(Autosave::new(Some(data.clone())).left_over().is_empty());

        // The first ends without saving: its copy is left over, and the second's isn't.
        drop(first);
        let left = second.left_over();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].project, a);
        // The second saves its song: its own copy goes, the first's stays.
        second.tick(2.0 * INTERVAL, &b, None, false);
        assert!(second.copy().is_none());
        assert_eq!(second.left_over(), left);

        // A third run takes the first's copy over: it is its own now, and no longer left.
        let mut third = Autosave::new(Some(data.clone()));
        third.recover(&left[0]);
        assert_eq!(third.copy(), Some((a.clone(), None)));
        assert!(second.left_over().is_empty());
        drop(third);
        first = Autosave::new(Some(data.clone()));
        let left = first.left_over();
        assert_eq!(left.len(), 1, "the third ended: its copy is left over");
        discard(&left[0]);
        assert!(first.left_over().is_empty());
        std::fs::remove_dir_all(data).unwrap();
    }
}
