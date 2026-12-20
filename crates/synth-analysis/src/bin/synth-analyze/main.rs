//! `synth-analyze`: measures recordings and fits instruments to them (MVP design §5.5).
//!
//! Commands:
//! - `build MANIFEST [--recordings DIR]`: builds the instrument a manifest describes
//!   (such as `library/flute.json`) from the recordings `tools/fetch-recordings.sh`
//!   downloads (default `recordings/`), writing `library/flute.instrument.json` and the
//!   report `library/reports/flute.md` beside the manifest.
//! - `spike [--recordings DIR] [--out DIR]`: the analysis spike, T4.1 (design §5.6). It
//!   writes its report, WAV files and POC presets (default `recordings/spike/`).
//! - `check FILE`: opens a song or an instrument file, gzipped or plain, with the app's
//!   loader and prints a summary, or the loader's message and fails.
//! - `model MANIFEST... [--recordings DIR] [--out DIR] [--kit DIR]`: the instrument model
//!   spike, T19.4 (#48). For each manifest it fits one model from all its recordings and
//!   tests it against today's zones, printing and writing `model-NAME.md` (default
//!   `recordings/model/`); with `--kit`, it makes the model into instruments and writes
//!   blind listening sets there.

mod check;
mod model;
mod spike;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: synth-analyze build MANIFEST [--recordings DIR]\n       \
                     synth-analyze spike [--recordings DIR] [--out DIR]\n       \
                     synth-analyze check FILE\n       \
                     synth-analyze model MANIFEST... [--recordings DIR] [--out DIR] [--kit DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("synth-analyze: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_owned());
    };
    match command.as_str() {
        "build" => {
            let Some((manifest, flags)) = rest.split_first() else {
                return Err(USAGE.to_owned());
            };
            let mut recordings = PathBuf::from("recordings");
            for (flag, value) in options(flags)? {
                match flag {
                    "--recordings" => recordings = value.into(),
                    _ => return Err(format!("unknown option {flag}\n{USAGE}")),
                }
            }
            let built = synth_analysis::build::build(Path::new(manifest), &recordings)?;
            let met = built
                .fits
                .iter()
                .filter(|f| f.check.misses_against(&f.ceiling).is_empty())
                .count();
            let designed = match built.instrument.zones().len() - built.fits.len() {
                0 => String::new(),
                n => format!(", and {n} designed"),
            };
            eprintln!(
                "Wrote {} ({} zones, {met} meeting every target{designed}) and {}.",
                built.instrument_path.display(),
                built.fits.len(),
                built.report_path.display()
            );
            Ok(())
        }
        "spike" => {
            let mut spike_options = spike::Options {
                recordings: PathBuf::from("recordings"),
                out: PathBuf::from("recordings/spike"),
            };
            for (flag, value) in options(rest)? {
                match flag {
                    "--recordings" => spike_options.recordings = value.into(),
                    "--out" => spike_options.out = value.into(),
                    _ => return Err(format!("unknown option {flag}\n{USAGE}")),
                }
            }
            spike::run(&spike_options)
        }
        "check" => match rest {
            [path] => {
                print!("{}", check::run(Path::new(path))?);
                Ok(())
            }
            _ => Err(USAGE.to_owned()),
        },
        "model" => {
            let flag_at = rest
                .iter()
                .position(|a| a.starts_with("--"))
                .unwrap_or(rest.len());
            let (manifests, flags) = rest.split_at(flag_at);
            if manifests.is_empty() {
                return Err(USAGE.to_owned());
            }
            let mut model_options = model::Options {
                manifests: manifests.iter().map(PathBuf::from).collect(),
                recordings: PathBuf::from("recordings"),
                out: PathBuf::from("recordings/model"),
                kit: None,
            };
            for (flag, value) in options(flags)? {
                match flag {
                    "--recordings" => model_options.recordings = value.into(),
                    "--out" => model_options.out = value.into(),
                    "--kit" => model_options.kit = Some(value.into()),
                    _ => return Err(format!("unknown option {flag}\n{USAGE}")),
                }
            }
            model::run(&model_options)
        }
        _ => Err(USAGE.to_owned()),
    }
}

/// The `--flag value` pairs in `args`.
fn options(args: &[String]) -> Result<Vec<(&str, &str)>, String> {
    args.chunks(2)
        .map(|pair| match pair {
            [flag, value] => Ok((flag.as_str(), value.as_str())),
            [flag] => Err(format!("{flag} needs a value")),
            _ => unreachable!("chunks of two"),
        })
        .collect()
}
