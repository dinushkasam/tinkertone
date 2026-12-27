//! Built-in presets (design §11), the Library's Classic synth instruments, and instrument
//! files (MVP design §3.4), whose bytes come from `synth_core::file`.

use std::path::Path;

use synth_core::file;
use synth_core::instrument::Instrument;

use crate::library;

/// Init followed by the built-in presets: the POC's nine, embedded in the Library as
/// Classic synth.
pub fn built_in() -> Vec<Instrument> {
    std::iter::once(Instrument::init())
        .chain(library::classic_synth())
        .collect()
}

/// Reads an instrument file, gzipped or plain, checking it like any other: version 2 or
/// 3, or a POC preset file, upgraded.
pub fn load(path: &Path) -> Result<Instrument, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    file::instrument_from_bytes(&bytes)
}

/// Writes an instrument file, version 2 (3 if it uses 0.5's features), gzipped.
pub fn save(path: &Path, instrument: &Instrument) -> Result<(), String> {
    std::fs::write(path, file::instrument_to_bytes(instrument)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use synth_core::engine::Command;
    use synth_core::instrument::InstrumentBaker;
    use synth_core::offline::Offline;

    use super::*;

    #[test]
    fn the_built_in_presets_load_in_order() {
        let names: Vec<String> = built_in().into_iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "Init",
                "Organ",
                "Chip square",
                "Piano-ish",
                "Bowed string",
                "Flute",
                "Bass",
                "Kick",
                "Snare",
                "Hi-hat"
            ]
        );
    }

    #[test]
    fn every_preset_renders_finite_dc_free_and_unclipped() {
        for preset in built_in() {
            // The preset alone, before the master's limiter, which would hold a louder one
            // at −1 dBFS: the Library's drums, played louder (#249), come near full scale.
            let mut offline = Offline::new(48_000.0);
            offline.leave_out_master();
            offline.send(Command::SetInstrument {
                slot: 0,
                inst: Arc::new(InstrumentBaker::new().bake(&preset)),
            });
            offline.send(Command::NoteOn {
                slot: 0,
                key: 48,
                vel: 1.0,
            });
            let out = offline.render(96_000);
            let peak = out.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            let mean = out.iter().map(|&s| f64::from(s)).sum::<f64>() / out.len() as f64;
            assert!(out.iter().all(|s| s.is_finite()), "{}", preset.name);
            assert!(mean.abs() < 0.001, "{}: mean {mean}", preset.name);
            // Under full scale, so even a stem of it doesn't clip.
            assert!(peak > 0.05 && peak < 1.0, "{}: peak {peak}", preset.name);
        }
    }

    #[test]
    fn a_saved_preset_loads_back_unchanged_an_old_plain_one_loads_and_bad_files_are_refused() {
        let dir = std::env::temp_dir().join(format!("synth-presets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kick.json");
        let kick = built_in().into_iter().find(|p| p.name == "Kick").unwrap();
        save(&path, &kick).unwrap();
        assert!(
            std::fs::read(&path).unwrap().starts_with(&[0x1f, 0x8b]),
            "gzipped"
        );
        assert_eq!(load(&path).unwrap(), kick);
        // Instrument files saved before were indented plain JSON.
        let value: serde_json::Value =
            serde_json::from_str(&file::instrument_to_json(&kick)).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        assert_eq!(load(&path).unwrap(), kick);

        std::fs::write(&path, r#"{"name": "Broken"}"#).unwrap();
        assert!(load(&path).is_err());
        assert!(load(&dir.join("missing.json")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
