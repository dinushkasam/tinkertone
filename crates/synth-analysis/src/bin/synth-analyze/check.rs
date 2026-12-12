//! `synth-analyze check FILE`: opens a song or an instrument file with the app's own
//! loader, `synth_core::file`, and summarises it.

use std::fmt::Write;
use std::path::Path;

use synth_core::file;
use synth_core::instrument::Instrument;
use synth_core::song::Project;

/// The summary of the song or instrument in `path`, or the loader's message.
pub fn run(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match file::project_from_bytes(&bytes) {
        Ok(project) => Ok(song(&project)),
        // Not a song at all: an instrument file, or neither.
        Err(e) if e == "not a TinkerTone song" => match file::instrument_from_bytes(&bytes) {
            Ok(instrument) => Ok(instrument_summary(&instrument)),
            Err(e) if e == "not a TinkerTone instrument" => {
                Err("not a TinkerTone song or instrument".to_owned())
            }
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    }
}

fn song(project: &Project) -> String {
    let meter = project.meter();
    // At one sample a second, the song's end in samples is its length in seconds.
    let seconds = (project.tempo().map(1.0)).exact_sample(f64::from(project.length()));
    let mut tempo = format!("{} BPM", project.tempo().at(0).bpm);
    match project.tempo().changes().count() - 1 {
        0 => {}
        1 => tempo += " and a tempo change",
        n => tempo += &format!(" and {n} tempo changes"),
    }
    let mut signature = meter.at(0).signature.to_string();
    match meter.changes().count() - 1 {
        0 => {}
        1 => signature += " and a time signature change",
        n => signature += &format!(" and {n} time signature changes"),
    }
    let mut out = format!(
        "Song: {tempo}, {signature}, {} bars ({}:{:02})\n",
        meter.bar(project.length()),
        seconds as u32 / 60,
        seconds as u32 % 60,
    );
    for track in project.tracks() {
        let _ = writeln!(
            out,
            "  {}: {}, {} notes",
            track.name,
            track.instrument.name,
            track.notes().len()
        );
    }
    out
}

fn instrument_summary(instrument: &Instrument) -> String {
    let zones = instrument.zones();
    let low = zones.iter().map(|z| z.keys.0).min().unwrap_or(0);
    let high = zones.iter().map(|z| z.keys.1).max().unwrap_or(0);
    let count =
        |has: fn(&synth_core::instrument::Zone) -> bool| zones.iter().filter(|z| has(z)).count();
    format!(
        "Instrument: {} ({:?}), {} zones over keys {low}–{high}, {} with recorded partials, {} with noise\n",
        instrument.name,
        instrument.category,
        zones.len(),
        count(|z| z.sound.partials.is_some()),
        count(|z| z.sound.noise.is_some()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruments_are_told_from_songs_and_a_truncated_file_gives_the_loaders_message() {
        let dir = std::env::temp_dir().join(format!("synth-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file.json");

        std::fs::write(&path, file::instrument_to_bytes(&Instrument::init())).unwrap();
        assert!(run(&path).unwrap().starts_with("Instrument: "));

        let song = file::project_to_bytes(&Project::default());
        std::fs::write(&path, &song).unwrap();
        assert!(run(&path).unwrap().starts_with("Song: "));
        std::fs::write(&path, &song[..song.len() / 2]).unwrap();
        let error = run(&path).unwrap_err();
        assert!(error.starts_with("the gzipped file is damaged"), "{error}");

        std::fs::write(&path, r#"{"format": "another/app", "version": 1}"#).unwrap();
        assert_eq!(
            run(&path),
            Err("not a TinkerTone song or instrument".to_owned())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
