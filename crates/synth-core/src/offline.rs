//! Rendering without an audio device, for tests and WAV export.

use std::sync::Arc;

use rtrb::{Consumer, Producer};

use crate::engine::{Command, Engine, Retired, Shared};

/// An [`Engine`] driven directly instead of by an audio callback.
pub struct Offline {
    engine: Engine,
    commands: Producer<Command>,
    retired: Consumer<Retired>,
    shared: Arc<Shared>,
}

impl Offline {
    pub fn new(sample_rate: f32) -> Self {
        let shared = Arc::new(Shared::default());
        let (engine, commands, retired) = Engine::with_queues(sample_rate, Arc::clone(&shared));
        Self {
            engine,
            commands,
            retired,
            shared,
        }
    }

    /// Voices sounding after the last render.
    pub fn active_voices(&self) -> u32 {
        self.shared.active_voices()
    }

    /// What the engine shared after the last render: its meters among the rest.
    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    /// Whether an effect's tail was still sounding after the last render.
    pub fn effects_ringing(&self) -> bool {
        self.shared.effects_ringing()
    }

    /// How many samples late the output comes: the limiter's look-ahead.
    pub fn latency(&self) -> usize {
        self.engine.latency()
    }

    /// Leaves the master and its clipper out: see [`Engine::leave_out_master`].
    pub fn leave_out_master(&mut self) {
        self.engine.leave_out_master();
    }

    /// Plays only `track`'s song notes: see [`Engine::voice_only`].
    pub fn voice_only(&mut self, track: usize) {
        self.engine.voice_only(track);
    }

    /// The playhead after the last render, in samples.
    pub fn playhead(&self) -> u64 {
        self.shared.playhead()
    }

    /// Whether the song was playing after the last render.
    pub fn is_playing(&self) -> bool {
        self.shared.is_playing()
    }

    /// Queues a command for the next render.
    ///
    /// # Panics
    /// If the command queue is full: more than [`crate::engine::COMMAND_CAPACITY`]
    /// commands between renders.
    pub fn send(&mut self, command: Command) {
        self.commands.push(command).expect("command queue full");
    }

    /// Renders `frames` interleaved stereo frames.
    pub fn render(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * frames];
        self.render_into(&mut out);
        out
    }

    /// Renders interleaved stereo frames into `out`.
    pub fn render_into(&mut self, out: &mut [f32]) {
        self.engine.process(out);
        while self.retired.pop().is_ok() {}
    }
}
