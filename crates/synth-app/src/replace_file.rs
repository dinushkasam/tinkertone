//! Writing files without risking those they replace (design §10).

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// How many names next to a file it tries for one of its own.
pub(crate) const TRIES: u32 = 100;

/// Writes `path` with `write` through a temporary file next to it, renamed over `path`
/// once everything is written. On any error the temporary file is removed and an
/// existing file at `path` is left as it was.
pub fn write(path: &Path, write: impl FnOnce(File) -> Result<(), String>) -> Result<(), String> {
    write_all(&[path.to_owned()], |files| {
        write(files.into_iter().next().expect("one file"))
    })
}

/// Writes `paths` together with `write`, given their files in the same order, each
/// through a temporary file of its own next to it (`.part` added, or `.part-2`… if that
/// name is taken). Once all are written they replace their paths all or none, by
/// [`replace_all`]. On any error the files at `paths` are as they were and what it made
/// is removed; a file it didn't make, such as one already named like its temporary
/// file, is never touched.
pub fn write_all(
    paths: &[PathBuf],
    write: impl FnOnce(Vec<File>) -> Result<(), String>,
) -> Result<(), String> {
    let mut temporaries = Vec::with_capacity(paths.len());
    let mut files = Vec::with_capacity(paths.len());
    let mut written = Ok(());
    for path in paths {
        match create_own(path, "part") {
            Ok((temporary, file)) => {
                temporaries.push(temporary);
                files.push(file);
            }
            Err(e) => {
                written = Err(e.to_string());
                break;
            }
        }
    }
    if let Err(e) = written.and_then(|()| write(files)) {
        remove(&temporaries);
        return Err(e);
    }
    replace_all(paths, &temporaries)
}

/// Renames each of `temporaries` over its path in `paths`, all or none. With more than
/// one, a file at each path is first kept aside under a name of its own ([`keep`]); if
/// a rename fails, those already made are undone, each kept file put back and each new
/// one at a path that had none removed. One alone needs nothing kept, its rename being
/// all or nothing. The temporary files left, and the kept ones not put back, are removed.
fn replace_all(paths: &[PathBuf], temporaries: &[PathBuf]) -> Result<(), String> {
    let mut kept = Vec::with_capacity(paths.len());
    for path in paths.iter().filter(|_| paths.len() > 1) {
        match keep(path) {
            Ok(copy) => kept.push(copy),
            Err(e) => {
                remove(kept.iter().flatten());
                remove(temporaries);
                return Err(e.to_string());
            }
        }
    }
    for (i, (temporary, path)) in temporaries.iter().zip(paths).enumerate() {
        if let Err(e) = std::fs::rename(temporary, path) {
            for (j, done) in paths[..i].iter().enumerate() {
                // A kept file that can't be put back stays under its own name.
                let _ = match kept.get(j).and_then(Option::as_ref) {
                    Some(copy) => std::fs::rename(copy, done),
                    None => std::fs::remove_file(done),
                };
            }
            remove(&temporaries[i..]);
            remove(kept.iter().skip(i).flatten());
            return Err(e.to_string());
        }
    }
    remove(kept.iter().flatten());
    Ok(())
}

/// Keeps the file at `path`, if there is one, aside under a name of its own next to it
/// (`.old` added, or `.old-2`…): a hard link, or a copy where links can't be made. A
/// folder there is left be, as no file can be renamed over it.
fn keep(path: &Path) -> io::Result<Option<PathBuf>> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
        Ok(found) if found.is_dir() => return Ok(None),
        Ok(_) => {}
    }
    for own in own_names(path, "old") {
        match std::fs::hard_link(path, &own) {
            Ok(()) => return Ok(Some(own)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            // Links aren't made here (FAT, exFAT): a copy instead.
            Err(_) => break,
        }
    }
    let (own, mut copy) = create_own(path, "old")?;
    let copied = File::open(path).and_then(|mut old| io::copy(&mut old, &mut copy));
    match copied.and_then(|_| copy.sync_all()) {
        Ok(()) => Ok(Some(own)),
        Err(e) => {
            let _ = std::fs::remove_file(own);
            Err(e)
        }
    }
}

/// A new file next to `path`, created only if no file has its name: `path`'s name with
/// `.suffix` added, or else `.suffix-2`, `.suffix-3`…
fn create_own(path: &Path, suffix: &str) -> io::Result<(PathBuf, File)> {
    for own in own_names(path, suffix) {
        match File::create_new(&own) {
            Ok(file) => return Ok((own, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    let taken = format!("every name for a .{suffix} file next to it is taken");
    Err(io::Error::new(io::ErrorKind::AlreadyExists, taken))
}

/// The names [`create_own`] and [`keep`] try, in turn.
fn own_names<'a>(path: &'a Path, suffix: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
    let name = path.file_name().unwrap_or_default();
    (1..=TRIES).map(move |n| {
        let mut own = name.to_os_string();
        own.push(match n {
            1 => format!(".{suffix}"),
            n => format!(".{suffix}-{n}"),
        });
        path.with_file_name(own)
    })
}

/// Removes the files at `paths`, as far as it can.
fn remove<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) {
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_failed_write_leaves_the_old_file_and_a_finished_one_replaces_it() {
        let dir = std::env::temp_dir().join(format!("synth-replace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("song.synth.json");
        std::fs::write(&path, "old").unwrap();

        let half_written = write(&path, |mut file| {
            file.write_all(b"new, but").map_err(|e| e.to_string())?;
            Err("disk full".to_owned())
        });
        assert_eq!(half_written, Err("disk full".to_owned()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        let finished = write(&path, |mut file| {
            file.write_all(b"new").map_err(|e| e.to_string())
        });
        assert_eq!(finished, Ok(()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        // Nothing is left beside it.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_written_together_replace_theirs_only_once_all_are_written() {
        let dir = std::env::temp_dir().join(format!("synth-replace-all-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths = [dir.join("a.wav"), dir.join("b.wav")];
        std::fs::write(&paths[0], "old a").unwrap();
        std::fs::write(dir.join("mine.txt"), "not its own").unwrap();
        let read = |path: &PathBuf| std::fs::read_to_string(path).ok();

        // The first written whole, the second failing: neither replaces anything.
        let failed = write_all(&paths, |files| {
            let [mut a, mut b] = <[File; 2]>::try_from(files).unwrap();
            a.write_all(b"new a").map_err(|e| e.to_string())?;
            b.write_all(b"new, but").map_err(|e| e.to_string())?;
            Err("disk full".to_owned())
        });
        assert_eq!(failed, Err("disk full".to_owned()));
        assert_eq!(read(&paths[0]).as_deref(), Some("old a"));
        assert_eq!(read(&paths[1]), None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no .part left");

        let finished = write_all(&paths, |files| {
            (files.into_iter().zip([b"new a", b"new b"]))
                .try_for_each(|(mut file, text)| file.write_all(text))
                .map_err(|e| e.to_string())
        });
        assert_eq!(finished, Ok(()));
        assert_eq!(read(&paths[0]).as_deref(), Some("new a"));
        assert_eq!(read(&paths[1]).as_deref(), Some("new b"));
        assert_eq!(read(&dir.join("mine.txt")).as_deref(), Some("not its own"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_rename_failing_part_way_puts_back_what_was_replaced() {
        let dir = std::env::temp_dir().join(format!("synth-replace-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // An older a.wav, no c.wav, and a folder named b.wav, which no file can replace;
        // beside them, a file of the user's named as a kept copy would be.
        let paths = ["a.wav", "c.wav", "b.wav"].map(|name| dir.join(name));
        std::fs::write(&paths[0], "old a").unwrap();
        std::fs::create_dir(&paths[2]).unwrap();
        std::fs::write(dir.join("a.wav.old"), "mine").unwrap();
        let failed = write_all(&paths, |files| {
            (files.into_iter().zip([b"new a", b"new c", b"new b"]))
                .try_for_each(|(mut file, text)| file.write_all(text))
                .map_err(|e| e.to_string())
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read_to_string(&paths[0]).unwrap(), "old a");
        assert!(!paths[1].exists(), "the new c.wav taken away");
        assert!(paths[2].is_dir());
        assert_eq!(
            std::fs::read_to_string(dir.join("a.wav.old")).unwrap(),
            "mine"
        );
        let mut left: Vec<_> = (std::fs::read_dir(&dir).unwrap())
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(
            left,
            ["a.wav", "a.wav.old", "b.wav"],
            "nothing of its own left"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_named_as_its_temporary_one_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("synth-replace-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mix.wav");
        let users = dir.join("mix.wav.part");
        std::fs::write(&users, "mine").unwrap();
        let failed = write(&path, |mut file| {
            file.write_all(b"new, but").map_err(|e| e.to_string())?;
            Err("disk full".to_owned())
        });
        assert_eq!(failed, Err("disk full".to_owned()));
        assert_eq!(std::fs::read_to_string(&users).unwrap(), "mine");
        let finished = write(&path, |mut file| {
            file.write_all(b"new").map_err(|e| e.to_string())
        });
        assert_eq!(finished, Ok(()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&users).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
