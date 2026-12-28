//! Building instruments from recordings (MVP design §5): measuring recorded notes,
//! fitting each into a zone's sound, checking the fit through the engine, and the
//! `synth-analyze build` pipeline that turns a manifest's recordings into an instrument
//! and its report.
//!
//! The analysis spike (T4.1, design §5.6) used the first of these pieces to compare two
//! renders of a recorded note with the recording: the POC engine playing an instrument
//! fitted from the measurements, and the measured overtones played back directly.

pub mod analysis;
pub mod audio;
pub mod build;
pub mod check;
pub mod envelopes;
pub mod fit;
pub mod manifest;
pub mod measure;
pub mod model;
pub mod noise;
pub mod pitch;
pub mod report;
pub mod resynth;
pub mod ring;
pub mod sound;
pub mod spectrum;
#[cfg(test)]
mod synthetic;
pub mod tones;
