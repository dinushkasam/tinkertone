//! Curves, baking and the real-time synthesis engine of TinkerTone.
//!
//! This crate does no I/O: the app feeds it edits and pulls rendered audio from it.
//! See `docs/design.md` at the repository root.

pub mod automation;
pub mod bake;
pub mod curve;
pub mod effects;
pub mod engine;
pub mod envelope;
pub mod file;
pub mod instrument;
pub mod lfo;
pub mod loudness;
pub mod meter;
pub mod midi_file;
pub mod mix;
mod noise;
pub mod offline;
pub mod partials;
pub mod rdp;
pub mod scales;
pub mod song;
pub mod swing;
pub mod tempo;
pub mod theory;
pub mod tones;
mod voice;
pub mod wave;
