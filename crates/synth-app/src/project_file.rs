//! Project files on disk (MVP design §3.4): their bytes come from `synth_core::file`,
//! which writes version 2 gzipped (3 for a song using 0.5's features), and reads gzipped
//! or plain files, upgrading the POC's version 1.

use std::io::Write;
use std::path::Path;

use synth_core::file;
use synth_core::song::Project;

use crate::replace_file;

/// Project file names end with this.
pub const EXTENSION: &str = ".synth.json";

pub fn load(path: &Path) -> Result<Project, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    file::project_from_bytes(&bytes)
}

/// Saves `project` to `path`, through a temporary file, so an error leaves an existing
/// file at `path` as it was.
pub fn save(path: &Path, project: &Project) -> Result<(), String> {
    replace_file::write(path, |mut out| {
        out.write_all(&file::project_to_bytes(project))
            .map_err(|e| e.to_string())
    })
}

/// The project's name: its file name without [`EXTENSION`].
pub fn display_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.strip_suffix(EXTENSION).unwrap_or(&name).to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use synth_core::song::{BAR, Note, PPQ, Track};

    use super::*;
    use crate::presets;

    /// A track for every built-in preset, each with notes, and every project setting away
    /// from its default.
    fn song() -> Project {
        let mut p = Project::default();
        assert!(p.set_tempo(0, 133.7) && p.set_tempo(BAR, 96.5));
        p.set_master_gain_db(-3.5);
        assert!(p.set_loop_range(Some((BAR, 3 * BAR))));
        for (i, preset) in presets::built_in().into_iter().enumerate() {
            let t = if i == 0 {
                p.track_mut(0).unwrap()
            } else {
                let added = p
                    .add_track(Track::new(preset.name.clone(), preset))
                    .unwrap();
                p.track_mut(added).unwrap()
            };
            for n in 0..8 {
                let mut note = Note::new(
                    n * PPQ / 2 + i as u32,
                    PPQ / 3,
                    40 + (5 * n + i as u32) as u8,
                );
                note.vel = 0.1 + 0.11 * n as f32;
                t.add_note(note);
            }
            t.gain_db = -1.7 * i as f32;
            t.pan = -0.9 + 0.2 * i as f32;
            t.mute = i % 3 == 1;
            t.solo = i % 4 == 2;
        }
        p
    }

    #[test]
    fn a_failed_save_keeps_the_previous_file() {
        let dir = std::env::temp_dir().join(format!("synth-failed-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("song.synth.json");
        save(&path, &song()).unwrap();
        // Folders in the way of every name its temporary file could take make the next
        // save fail.
        for n in 1..=crate::replace_file::TRIES {
            let suffix = if n == 1 {
                String::new()
            } else {
                format!("-{n}")
            };
            std::fs::create_dir(dir.join(format!("song.synth.json.part{suffix}"))).unwrap();
        }
        assert!(save(&path, &Project::default()).is_err());
        assert_eq!(load(&path).unwrap(), song());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_saved_project_is_gzipped_and_opens_equal_as_do_indented_ones_from_before() {
        let dir = std::env::temp_dir().join(format!("synth-project-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("song.synth.json");
        let p = song();
        save(&path, &p).unwrap();
        assert!(
            std::fs::read(&path).unwrap().starts_with(&[0x1f, 0x8b]),
            "gzipped"
        );
        assert_eq!(load(&path).unwrap(), p);

        // Songs saved before were indented plain JSON.
        let value: Value = serde_json::from_str(&file::project_to_json(&p)).unwrap();
        assert_eq!(value["format"], file::PROJECT_FORMAT);
        assert_eq!(value["version"], 2);
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        assert_eq!(load(&path).unwrap(), p);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_truncated_song_is_refused_with_a_message() {
        let dir = std::env::temp_dir().join(format!("synth-truncated-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("song.synth.json");
        save(&path, &song()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.starts_with("the gzipped file is damaged"), "{error}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_is_named_after_its_file() {
        assert_eq!(display_name(Path::new("/a/song.synth.json")), "song");
        assert_eq!(display_name(Path::new("/a/song.json")), "song.json");
    }
}
