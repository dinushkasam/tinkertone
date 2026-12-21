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
//!
//! The instrument model spike's `model` command (T19.4) became the build's model (T19.6,
//! `synth_analysis::model`), which a manifest opts into.

mod check;
mod spike;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: synth-analyze build MANIFEST [--recordings DIR]\n       \
                     synth-analyze spike [--recordings DIR] [--out DIR]\n       \
                     synth-analyze check FILE";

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
            // With the model, every zone played is laid by it, the fitted ones' keys too.
            let played = built.instrument.zones().len();
            let more = match played - built.fits.len() {
                _ if built.modelled.is_some() => format!("; {played} played, from the model"),
                0 => String::new(),
                n => format!(", and {n} designed"),
            };
            eprintln!(
                "Wrote {} ({} zones, {met} meeting every target{more}) and {}.",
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
