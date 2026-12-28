//! Audio output: the engine runs inside the device's callback; [`Audio`] is the UI
//! thread's end of the connection. [`Output`] is the device, sample rate and buffer size
//! the settings chose (MVP design §2.14).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, DeviceId, ErrorKind, FromSample, Host, I24, Sample, SampleFormat,
    SizedSample, Stream, StreamConfig, SupportedBufferSize, SupportedStreamConfigRange, U24,
};
use rtrb::{Consumer, Producer, PushError};
use serde::{Deserialize, Serialize};
use synth_core::engine::{
    Command, Engine, MAX_TRACKS, MasterParams, MidiEvent, Played, PreviewMix, RETURNS, Retired,
    ReturnParams, SLOTS, Shared, Strip, Tap,
};
use synth_core::instrument::BakedInstrument;
use synth_core::loudness::{Metered, Tracker};
use synth_core::song::{CompiledSong, Event};

/// The engine renders the device's buffers in chunks of at most this many frames.
const CHUNK_FRAMES: usize = 512;
/// The sample rates the settings offer, where the device runs them.
const SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
/// The buffer sizes the settings offer, in frames, where the device takes them.
const BUFFERS: [u32; 8] = [32, 64, 128, 256, 512, 1024, 2048, 4096];
/// How long a stream opened with a buffer size set has to ask for its third buffer
/// ([`StreamHealth::starts`]); a device's buffer is shorter than this.
const START_TIMEOUT: Duration = Duration::from_millis(500);

/// An output device, as the settings list and keep it. Two are the same device when
/// their IDs are: a name can change, as ALSA's default output names the server behind it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutputDevice {
    /// cpal's ID, such as `alsa:hw:CARD=0,DEV=0`: names repeat, IDs don't.
    pub id: String,
    pub name: String,
}

impl PartialEq for OutputDevice {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for OutputDevice {}

/// The output the settings chose. `None` is the default: the system's device, or the
/// device's own sample rate and buffer size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    pub device: Option<OutputDevice>,
    pub sample_rate: Option<u32>,
    /// Frames per buffer.
    pub buffer: Option<u32>,
}

/// The sample rates and buffer sizes a device offers, from [`SAMPLE_RATES`] and
/// [`BUFFERS`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub sample_rates: Vec<u32>,
    pub buffers: Vec<u32>,
}

/// The host that plays. On Linux it is PipeWire's own where PipeWire runs: the engine's
/// callback then runs in a real-time thread. ALSA is the fallback, and the only host of a
/// build without the `pipewire` feature, which runs where PipeWire's library is missing.
/// Elsewhere the system's host plays (MVP design §4.7).
pub fn host() -> Host {
    #[cfg(target_os = "linux")]
    {
        #[cfg(feature = "pipewire")]
        if let Ok(host) = cpal::host_from_id(cpal::HostId::PipeWire) {
            return host;
        }
        cpal::host_from_id(cpal::HostId::Alsa).expect("ALSA's host always opens")
    }
    #[cfg(not(target_os = "linux"))]
    cpal::default_host()
}

/// The devices PipeWire's host makes of the system's default output, which follow it as
/// it changes: Settings' System default stands for them.
const PIPEWIRE_DEFAULTS: [&str; 2] = ["pipewire:output_default", "pipewire:sink_default"];

/// The output devices of the [`host`] there are now, each once, but for its default.
pub fn devices() -> Vec<OutputDevice> {
    let Ok(devices) = host().output_devices() else {
        return Vec::new();
    };
    let mut list: Vec<OutputDevice> = Vec::new();
    for device in devices {
        let Ok(id) = device.id().map(|id| id.to_string()) else {
            continue;
        };
        if !PIPEWIRE_DEFAULTS.contains(&id.as_str()) && !list.iter().any(|listed| listed.id == id) {
            list.push(OutputDevice {
                id,
                name: device_name(&device),
            });
        }
    }
    list
}

/// What `device` (none: the system's default device) offers, in the channel count and
/// sample format it plays by default. A device that can't be asked offers nothing.
pub fn offers(device: Option<&OutputDevice>) -> Offers {
    let host = host();
    let device = match device {
        Some(device) => find(&host, &device.id),
        None => host.default_output_device(),
    };
    let Some(device) = device else {
        return Offers::default();
    };
    let Ok(default) = device.default_output_config() else {
        return Offers::default();
    };
    offered(&ranges(
        &device,
        default.channels(),
        default.sample_format(),
    ))
}

/// The sample rates and buffer sizes a device with configurations `ranges` offers.
fn offered(ranges: &[SupportedStreamConfigRange]) -> Offers {
    Offers {
        sample_rates: SAMPLE_RATES
            .into_iter()
            .filter(|&rate| ranges.iter().any(|r| runs_at(r, rate)))
            .collect(),
        buffers: BUFFERS
            .into_iter()
            .filter(|&frames| ranges.iter().any(|r| takes(r, frames)))
            .collect(),
    }
}

fn find(host: &Host, id: &str) -> Option<Device> {
    host.device_by_id(&id.parse::<DeviceId>().ok()?)
}

/// The device's name, without the empty part ALSA leaves after a comma. PipeWire's
/// default output is the system default.
fn device_name(device: &Device) -> String {
    if device
        .id()
        .is_ok_and(|id| PIPEWIRE_DEFAULTS.contains(&id.to_string().as_str()))
    {
        return "System default".to_owned();
    }
    device.description().map_or_else(
        |_| "unknown device".to_owned(),
        |d| d.name().trim_end_matches([',', ' ']).to_owned(),
    )
}

/// The device's configurations with `channels` channels in `format`.
fn ranges(device: &Device, channels: u16, format: SampleFormat) -> Vec<SupportedStreamConfigRange> {
    device
        .supported_output_configs()
        .map(|configs| {
            configs
                .filter(|c| c.channels() == channels && c.sample_format() == format)
                .collect()
        })
        .unwrap_or_default()
}

fn runs_at(range: &SupportedStreamConfigRange, rate: u32) -> bool {
    (range.min_sample_rate()..=range.max_sample_rate()).contains(&rate)
}

/// Whether `range` takes buffers of `frames`; a device that doesn't say is tried.
fn takes(range: &SupportedStreamConfigRange, frames: u32) -> bool {
    match *range.buffer_size() {
        SupportedBufferSize::Range { min, max } => (min..=max).contains(&frames),
        SupportedBufferSize::Unknown => true,
    }
}

pub struct Audio {
    /// Dropping the stream stops the callback. Tests' connections have none.
    _stream: Option<Stream>,
    commands: Producer<Command>,
    retired: Consumer<Retired>,
    /// Snapshots that did not fit in the command queue, the newest of each kind: an
    /// instrument per slot (the preview's included) and a strip per track, the song (and
    /// whether the engine is to keep the playhead on its tick, for a new tempo), the loop,
    /// each return, the master and the preview: its [`Command::Preview`] or
    /// [`Command::MixedPreview`].
    pending: [Option<Arc<BakedInstrument>>; SLOTS],
    pending_strips: [Option<Strip>; MAX_TRACKS],
    pending_song: Option<Arc<CompiledSong>>,
    pending_retime: bool,
    pending_loop: Option<Option<(u64, u64)>>,
    pending_returns: [Option<ReturnParams>; RETURNS],
    pending_master: Option<MasterParams>,
    pending_preview: Option<Command>,
    pub shared: Arc<Shared>,
    /// What the stream has reported: errors, and a refused real-time priority.
    pub health: Arc<StreamHealth>,
    pub device: String,
    /// The host that plays it, such as PipeWire or ALSA ([`host`]).
    pub host: &'static str,
    pub sample_rate: u32,
    /// Frames per buffer, if set rather than left to the device.
    pub buffer: Option<u32>,
    /// What of the chosen output could not be had, and what plays instead.
    pub notice: Option<String>,
    /// What the device offered when it opened. A device may refuse to open twice, as
    /// ALSA's `hw:` devices do, so it can't be asked again while it plays.
    pub offers: Offers,
    /// The ID of the chosen device playing; none while the system's default plays.
    chosen: Option<String>,
    /// The engine's MIDI queue, until the MIDI inputs take it.
    midi_queue: Option<Producer<MidiEvent>>,
    /// The track MIDI keyboards play, as the engine last heard.
    midi_target: Option<usize>,
    /// The notes played while recording, as the engine returns them.
    played: Consumer<Played>,
    /// Whether the metronome clicks, as the engine last heard.
    metronome: Option<bool>,
    /// The output's loudness while the song plays, as the engine sends it, and gathered.
    metered: Consumer<Metered>,
    pub loudness: Tracker,
    /// The tapped strip's sound, for the Mixer's spectrum ([`Audio::spectrum`]), the tap
    /// as the engine last heard, how many taps were sent, and whether what the queue
    /// holds may be of a tap before the last.
    spectrum: Consumer<f32>,
    tap: Option<Tap>,
    taps_sent: u64,
    stale: bool,
    /// The engine is to reset the loudness queue, with the next song.
    pending_reset: bool,
    /// The song's revision to tell the engine, once every snapshot waiting has gone
    /// ahead of it ([`Command::Revision`]).
    pending_revision: Option<u64>,
    /// The revision told last, unless the song's sound was sent since.
    told: Option<u64>,
}

impl Audio {
    /// Opens the output the settings chose and starts the engine in its callback. A
    /// missing device gives way to the default one, and a rate or buffer size the device
    /// doesn't offer, or a buffer size it refuses or stalls on, to its own;
    /// [`Audio::notice`] says so.
    pub fn start(output: &Output) -> Result<Self, String> {
        let host = host();
        let mut notice = Vec::new();
        let chosen = output.device.as_ref().and_then(|wanted| {
            let found = find(&host, &wanted.id);
            if found.is_none() {
                notice.push(format!(
                    "“{}” is missing: the default device plays",
                    wanted.name
                ));
            }
            found.map(|device| (wanted.id.clone(), device))
        });
        let (chosen, device) = match chosen {
            Some((id, device)) => (Some(id), device),
            None => (
                None,
                host.default_output_device()
                    .ok_or("no audio output device")?,
            ),
        };
        let name = device_name(&device);
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let mut config: StreamConfig = supported.into();
        let ranges = ranges(&device, config.channels, format);
        if let Some(rate) = output.sample_rate {
            if ranges.iter().any(|r| runs_at(r, rate)) {
                config.sample_rate = rate;
            } else {
                let default = config.sample_rate;
                notice.push(format!(
                    "“{name}” doesn't run at {rate} Hz: it runs at {default} Hz"
                ));
            }
        }
        if let Some(frames) = output.buffer {
            let rate = config.sample_rate;
            if ranges.iter().any(|r| runs_at(r, rate) && takes(r, frames)) {
                config.buffer_size = BufferSize::Fixed(frames);
            } else {
                notice.push(format!("“{name}” doesn't take {frames}-frame buffers"));
            }
        }

        let connection = match (connect(&device, config, format), config.buffer_size) {
            // Taken, but the device may stall on it.
            (Ok(connection), BufferSize::Fixed(frames))
                if !connection.health.starts(START_TIMEOUT) =>
            {
                notice.push(format!("“{name}” stalled on {frames}-frame buffers"));
                drop(connection);
                config.buffer_size = BufferSize::Default;
                connect(&device, config, format)?
            }
            (Ok(connection), _) => connection,
            // Listed, but refused when the stream opens.
            (Err(_), BufferSize::Fixed(frames)) => {
                notice.push(format!("“{name}” refused {frames}-frame buffers"));
                config.buffer_size = BufferSize::Default;
                connect(&device, config, format)?
            }
            (Err(e), BufferSize::Default) => return Err(e),
        };

        Ok(Self {
            _stream: Some(connection.stream),
            commands: connection.commands,
            retired: connection.retired,
            midi_queue: Some(connection.midi),
            midi_target: None,
            played: connection.played,
            metronome: None,
            metered: connection.metered,
            loudness: Tracker::default(),
            spectrum: connection.spectrum,
            tap: None,
            taps_sent: 0,
            stale: false,
            pending_reset: false,
            pending_revision: None,
            told: None,
            pending: std::array::from_fn(|_| None),
            pending_strips: [None; MAX_TRACKS],
            pending_song: None,
            pending_retime: false,
            pending_loop: None,
            pending_returns: [None; RETURNS],
            pending_master: None,
            pending_preview: None,
            shared: connection.shared,
            health: connection.health,
            device: name,
            host: host.id().name(),
            sample_rate: config.sample_rate,
            buffer: match config.buffer_size {
                BufferSize::Fixed(frames) => Some(frames),
                BufferSize::Default => None,
            },
            notice: (!notice.is_empty()).then(|| notice.join("; ")),
            offers: offered(&ranges),
            chosen,
        })
    }

    /// Whether this is the output the settings name with `device` (none: the system's
    /// default). A chosen device that was missing left the default playing.
    pub fn plays(&self, device: Option<&OutputDevice>) -> bool {
        self.chosen.as_deref() == device.map(|device| device.id.as_str())
    }

    /// A connection to an engine no device runs, at `sample_rate`: the test renders
    /// with the engine's `process`.
    #[cfg(test)]
    pub fn offline(sample_rate: u32) -> (Self, Engine) {
        let shared = Arc::new(Shared::default());
        let (mut engine, commands, retired) =
            Engine::with_queues(sample_rate as f32, Arc::clone(&shared));
        let midi_queue = Some(engine.midi_queue());
        let played = engine.played_queue();
        let metered = engine.loudness_queue();
        let spectrum = engine.spectrum_queue();
        let audio = Self {
            _stream: None,
            commands,
            retired,
            midi_queue,
            midi_target: None,
            played,
            metronome: None,
            metered,
            loudness: Tracker::default(),
            spectrum,
            tap: None,
            taps_sent: 0,
            stale: false,
            pending_reset: false,
            pending_revision: None,
            told: None,
            pending: std::array::from_fn(|_| None),
            pending_strips: [None; MAX_TRACKS],
            pending_song: None,
            pending_retime: false,
            pending_loop: None,
            pending_returns: [None; RETURNS],
            pending_master: None,
            pending_preview: None,
            shared,
            health: Arc::default(),
            device: "Offline".to_owned(),
            host: "none",
            sample_rate,
            buffer: None,
            notice: None,
            offers: Offers::default(),
            chosen: None,
        };
        (audio, engine)
    }

    /// Hands an instrument to the engine, for a track's slot or the preview slot
    /// ([`synth_core::engine::PREVIEW_SLOT`]). If the
    /// command queue is full, it waits for [`Audio::pump`], replacing any older
    /// instrument waiting for the same slot.
    pub fn set_instrument(&mut self, slot: usize, inst: Arc<BakedInstrument>) {
        if slot < MAX_TRACKS {
            self.sound_changed();
        }
        if let Some(entry) = self.pending.get_mut(slot) {
            *entry = Some(inst);
            self.pump();
        }
    }

    /// Hands the engine `song`, with what must change in the same buffer: `loop_range`, the
    /// loop in the song's samples; `strips`, each track's from the first, where the mix
    /// changes with the song (automation taking over from a fader or handing back); and,
    /// if `retime` (the tempo changed), the playhead keeping its tick. A callback takes all
    /// of it or none of it; if the queue is full, it all waits for [`Audio::pump`], the
    /// newest of each kind.
    pub fn set_song(
        &mut self,
        song: Arc<CompiledSong>,
        loop_range: Option<(u64, u64)>,
        strips: &[Strip],
        retime: bool,
    ) {
        self.sound_changed();
        self.pending_song = Some(song);
        // A song waiting, never sent, leaves the engine on a tempo older still.
        self.pending_retime |= retime;
        self.pending_loop = Some(loop_range);
        for (pending, &strip) in self.pending_strips.iter_mut().zip(strips) {
            *pending = Some(strip);
        }
        self.pump();
    }

    /// Sets or clears the loop, in samples; if the queue is full, the newest waits for
    /// [`Audio::pump`].
    pub fn set_loop(&mut self, range: Option<(u64, u64)>) {
        self.sound_changed();
        self.pending_loop = Some(range);
        self.pump();
    }

    /// Sets track `track`'s mixer strip; if the queue is full, the newest waits for
    /// [`Audio::pump`].
    pub fn set_strip(&mut self, track: usize, strip: Strip) {
        self.sound_changed();
        if let Some(entry) = self.pending_strips.get_mut(track) {
            *entry = Some(strip);
            self.pump();
        }
    }

    /// Sets return `bus`'s settings; if the queue is full, the newest waits for
    /// [`Audio::pump`].
    pub fn set_return(&mut self, bus: usize, params: ReturnParams) {
        self.sound_changed();
        if let Some(entry) = self.pending_returns.get_mut(bus) {
            *entry = Some(params);
            self.pump();
        }
    }

    /// Holds the master's settings for the next song: they go in its write, as the
    /// strips do, so the master's volume line and its fader change together.
    pub fn queue_master(&mut self, params: MasterParams) {
        self.pending_master = Some(params);
    }

    /// Sets the master's settings; if the queue is full, the newest waits for
    /// [`Audio::pump`].
    pub fn set_master(&mut self, params: MasterParams) {
        self.sound_changed();
        self.pending_master = Some(params);
        self.pump();
    }

    /// Removes track `track` in the engine, with `song` the project without it (design
    /// §6). Snapshots still waiting for the queue move with their tracks. Returns `false`,
    /// and changes nothing, if the command queue is full.
    pub fn remove_track(&mut self, track: usize, song: Arc<CompiledSong>) -> bool {
        if track >= MAX_TRACKS || !self.push(Command::RemoveTrack { track, song }) {
            return false;
        }
        self.sound_changed();
        self.pending[track..MAX_TRACKS].rotate_left(1);
        self.pending_strips[track..].rotate_left(1);
        self.pending[MAX_TRACKS - 1] = None;
        self.pending_strips[MAX_TRACKS - 1] = None;
        // The song in the command is newer, and the engine keeps the playhead's tick from
        // the song it had.
        self.pending_song = None;
        self.pending_retime = false;
        // The engine's MIDI target went with its track, the removed one to the last slot:
        // the next frame names the track it should be, even if its place is the same.
        self.midi_target = None;
        // Its tap went with its track too, as this one does.
        self.tap = self.tap.and_then(|tap| tap.removed(track));
        true
    }

    /// Moves track `from` to place `to` in the engine, sounding notes, instruments and
    /// mixes with it, with `song` the project in its new order. Snapshots still waiting for
    /// the queue move with their tracks. Returns `false`, and changes nothing, if the
    /// command queue is full.
    pub fn move_track(&mut self, from: usize, to: usize, song: Arc<CompiledSong>) -> bool {
        if from >= MAX_TRACKS
            || to >= MAX_TRACKS
            || !self.push(Command::MoveTrack { from, to, song })
        {
            return false;
        }
        self.sound_changed();
        if from < to {
            self.pending[from..=to].rotate_left(1);
            self.pending_strips[from..=to].rotate_left(1);
        } else {
            self.pending[to..=from].rotate_right(1);
            self.pending_strips[to..=from].rotate_right(1);
        }
        // The song in the command is newer.
        self.pending_song = None;
        self.pending_retime = false;
        // The engine's tap went with its track, as this one does.
        self.tap = self.tap.map(|tap| tap.moved(from, to));
        true
    }

    /// Plays the song from the playhead; dropped if the command queue is full.
    pub fn play(&mut self) {
        self.push(Command::Play);
    }

    /// Stops the song where it is; dropped if the command queue is full.
    pub fn stop(&mut self) {
        self.push(Command::Stop);
    }

    /// Moves the playhead to sample `at`; dropped if the command queue is full.
    pub fn seek(&mut self, at: u64) {
        self.push(Command::Seek(at));
    }

    /// Starts an audition note; dropped if the command queue is full.
    pub fn note_on(&mut self, slot: usize, key: u8, vel: f32) {
        self.push(Command::NoteOn { slot, key, vel });
    }

    /// Releases an audition note; dropped if the command queue is full.
    pub fn note_off(&mut self, key: u8) {
        self.push(Command::NoteOff { key });
    }

    /// Plays `phrase` with the instrument in the preview slot, through `mix` if it has
    /// one, stopping any preview playing; no phrase just stops it. If the queue is full,
    /// the newest waits for [`Audio::pump`], after the instruments.
    pub fn preview(&mut self, phrase: Option<Arc<[Event]>>, mix: Option<Arc<PreviewMix>>) {
        self.pending_preview = Some(match (phrase, mix) {
            (Some(phrase), Some(mix)) => Command::MixedPreview { phrase, mix },
            (phrase, _) => Command::Preview(phrase),
        });
        self.pump();
    }

    /// The engine's queue for MIDI keyboards' events, the first time it is asked for.
    pub fn take_midi_queue(&mut self) -> Option<Producer<MidiEvent>> {
        self.midi_queue.take()
    }

    /// Plays MIDI keyboards on track `track`. Sent when it changes; if the queue is full,
    /// a later call sends it.
    pub fn set_midi_target(&mut self, track: usize) {
        if self.midi_target != Some(track) && self.push(Command::MidiTarget(track)) {
            self.midi_target = Some(track);
        }
    }

    /// Records from the playhead, after a bar of clicks if `count_in`; false if the
    /// command queue is full. Stop ends it.
    pub fn record(&mut self, count_in: bool) -> bool {
        self.push(Command::Record { count_in })
    }

    /// Switches the metronome on or off. Sent when it changes; if the queue is full, a
    /// later call sends it.
    pub fn set_metronome(&mut self, on: bool) {
        if self.metronome != Some(on) && self.push(Command::Metronome(on)) {
            self.metronome = Some(on);
        }
    }

    /// Sends the sound of the strip `tap` names to [`Audio::spectrum`], or nothing. Sent
    /// when it changes; if the queue is full, a later call sends it.
    pub fn set_tap(&mut self, tap: Option<Tap>) {
        if self.tap != tap && self.push(Command::Tap(tap)) {
            self.tap = tap;
            self.taps_sent += 1;
            self.stale = true;
        }
    }

    /// The tapped strip's sound since the engine took the last tap sent. None while what
    /// came may be of a tap before it: a buffer the engine began with the old tap can
    /// send it after the new one is sent, so it is thrown away until the engine has
    /// taken the new one ([`Shared::taps_taken`]), and once more then.
    pub fn spectrum(&mut self) -> Option<&mut Consumer<f32>> {
        if self.stale {
            // Read first: what came before the engine took the tap is in the queue then.
            self.stale = self.shared.taps_taken() < self.taps_sent;
            while self.spectrum.pop().is_ok() {}
            return None;
        }
        Some(&mut self.spectrum)
    }

    /// The tap the engine last heard.
    #[cfg(test)]
    pub fn tap(&self) -> Option<Tap> {
        self.tap
    }

    /// The notes the engine has returned since the last call, from a recording.
    pub fn played(&mut self) -> impl Iterator<Item = Played> + '_ {
        std::iter::from_fn(|| self.played.pop().ok())
    }

    /// Forgets the loudness played so far, for another song, which [`Audio::set_song`]
    /// sends next. What the engine sends is ignored until its reset, which goes in the
    /// same write as that song, first: the engine takes both before it renders again, so
    /// nothing it plays after the reset is of the old song.
    pub fn forget_plays(&mut self) {
        self.loudness.forget();
        self.pending_reset = true;
    }

    /// Drops what the engine retired, gathers the loudness it sent, and retries snapshots
    /// that did not fit in the queue. Call once per frame. The song, the loop and the
    /// strips go in one write, so the engine takes them in the same buffer.
    pub fn pump(&mut self) {
        while self.retired.pop().is_ok() {}
        // Read first: steps that come after it belong to a play that has begun.
        if !self.shared.is_playing() {
            self.loudness.stopped();
        }
        while let Ok(metered) = self.metered.pop() {
            self.loudness.take(metered);
        }
        for slot in 0..SLOTS {
            let Some(inst) = self.pending[slot].take() else {
                continue;
            };
            if let Err(PushError::Full(Command::SetInstrument { inst, .. })) =
                self.commands.push(Command::SetInstrument { slot, inst })
            {
                self.pending[slot] = Some(inst);
            }
        }
        // A reset waiting goes only with a song (`forget_plays`).
        let reset = self.pending_reset && self.pending_song.is_some();
        // The master goes with a song, as the strips do.
        let master = self.pending_song.is_some() && self.pending_master.is_some();
        let together = usize::from(reset)
            + usize::from(master)
            + usize::from(self.pending_song.is_some())
            + usize::from(self.pending_loop.is_some())
            + self.pending_strips.iter().flatten().count();
        if together > 0
            && let Ok(chunk) = self.commands.write_chunk_uninit(together)
        {
            let song = self.pending_song.take().map(|song| {
                if std::mem::take(&mut self.pending_retime) {
                    Command::Retime(song)
                } else {
                    Command::SetSong(song)
                }
            });
            let reset = reset.then(|| {
                self.pending_reset = false;
                Command::ResetLoudness
            });
            let range = self.pending_loop.take().map(Command::SetLoop);
            let strips =
                (self.pending_strips.iter_mut().enumerate()).filter_map(|(track, strip)| {
                    Some(Command::SetStrip {
                        track,
                        strip: strip.take()?,
                    })
                });
            let master = (master.then(|| self.pending_master.take()).flatten())
                .map(|params| Command::SetMaster { params });
            let commands = reset.into_iter().chain(song).chain(range).chain(strips);
            chunk.fill_from_iter(commands.chain(master));
        }
        for bus in 0..RETURNS {
            let Some(params) = self.pending_returns[bus].take() else {
                continue;
            };
            if self
                .commands
                .push(Command::SetReturn { bus, params })
                .is_err()
            {
                self.pending_returns[bus] = Some(params);
            }
        }
        if let Some(params) = self.pending_master.take()
            && self.commands.push(Command::SetMaster { params }).is_err()
        {
            self.pending_master = Some(params);
        }
        if let Some(preview) = self.pending_preview.take()
            && let Err(PushError::Full(preview)) = self.commands.push(preview)
        {
            self.pending_preview = Some(preview);
        }
        // The revision goes after every change it is of.
        let waiting = (self.pending[..MAX_TRACKS].iter().any(Option::is_some))
            || self.pending_song.is_some()
            || self.pending_loop.is_some()
            || self.pending_strips.iter().any(Option::is_some)
            || self.pending_returns.iter().any(Option::is_some)
            || self.pending_master.is_some()
            || self.pending_preview.is_some();
        if !waiting
            && let Some(revision) = self.pending_revision
            && self.commands.push(Command::Revision(revision)).is_ok()
        {
            self.pending_revision = None;
        }
    }

    /// Tells the engine the song's revision ([`Command::Revision`]), after every change
    /// sent so far, even those still waiting for room in the queue.
    pub fn set_revision(&mut self, revision: u64) {
        self.told = Some(revision);
        self.pending_revision = Some(revision);
        self.pump();
    }

    /// The revision told last ([`Audio::set_revision`]), unless the song's sound was sent
    /// since, which leaves the engine at none until told again.
    pub fn told(&self) -> Option<u64> {
        self.told
    }

    /// The song's sound is being sent: the revision told is no longer what it plays, nor
    /// one still waiting to go.
    fn sound_changed(&mut self) {
        self.told = None;
        self.pending_revision = None;
    }

    /// Queues `command`; returns `false` if the queue is full.
    fn push(&mut self, command: Command) -> bool {
        // The engine's retired queue stays drainable as long as this side empties it
        // before every push (see `RETIRED_CAPACITY`).
        while self.retired.pop().is_ok() {}
        self.commands.push(command).is_ok()
    }
}

/// What a stream has reported, for the status bar and for checking that it starts.
#[derive(Default)]
pub struct StreamHealth {
    /// Errors: device failures and buffers that ran late.
    pub errors: AtomicU32,
    /// Whether the system refused the audio thread real-time priority (MVP design §4.7).
    /// The stream still plays, but busy moments may make it glitch.
    pub realtime_denied: AtomicBool,
    /// Buffers the stream has asked for.
    callbacks: AtomicU32,
}

impl StreamHealth {
    /// Takes note of `err`. It runs on the audio thread, so it only sets atomics.
    fn note(&self, err: &cpal::Error) {
        if err.kind() == ErrorKind::RealtimeDenied {
            self.realtime_denied.store(true, Ordering::Relaxed);
        } else {
            self.errors.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Whether the stream asks for its third buffer within `timeout`; it waits until then.
    /// The first two fill the device's buffer before it starts, so the third shows that
    /// the device takes what it is given. A device may take a buffer size and then stall
    /// on it, without an error: PipeWire's ALSA plugin fills two 32-frame buffers and never
    /// asks for more.
    fn starts(&self, timeout: Duration) -> bool {
        let opened = Instant::now();
        while self.callbacks.load(Ordering::Relaxed) < 3 {
            if opened.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }
}

/// An engine running in a device's callback, and the UI's ends of its queues.
struct Connection {
    stream: Stream,
    commands: Producer<Command>,
    retired: Consumer<Retired>,
    midi: Producer<MidiEvent>,
    played: Consumer<Played>,
    metered: Consumer<Metered>,
    spectrum: Consumer<f32>,
    shared: Arc<Shared>,
    health: Arc<StreamHealth>,
}

/// Starts an engine in a stream on `device` with `config` in `format`, playing.
fn connect(
    device: &Device,
    config: StreamConfig,
    format: SampleFormat,
) -> Result<Connection, String> {
    let shared = Arc::new(Shared::default());
    let health = Arc::new(StreamHealth::default());
    let (mut engine, commands, retired) =
        Engine::with_queues(config.sample_rate as f32, Arc::clone(&shared));
    let midi = engine.midi_queue();
    let played = engine.played_queue();
    let metered = engine.loudness_queue();
    let spectrum = engine.spectrum_queue();
    let parts = (engine, Arc::clone(&shared), Arc::clone(&health));
    let stream = match format {
        SampleFormat::F32 => build::<f32>(device, config, parts),
        SampleFormat::F64 => build::<f64>(device, config, parts),
        SampleFormat::I8 => build::<i8>(device, config, parts),
        SampleFormat::I16 => build::<i16>(device, config, parts),
        SampleFormat::I24 => build::<I24>(device, config, parts),
        SampleFormat::I32 => build::<i32>(device, config, parts),
        SampleFormat::I64 => build::<i64>(device, config, parts),
        SampleFormat::U8 => build::<u8>(device, config, parts),
        SampleFormat::U16 => build::<u16>(device, config, parts),
        SampleFormat::U24 => build::<U24>(device, config, parts),
        SampleFormat::U32 => build::<u32>(device, config, parts),
        SampleFormat::U64 => build::<u64>(device, config, parts),
        // cpal has no sample type for the rest (48-bit and DSD formats).
        other => return Err(format!("unsupported sample format {other}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Connection {
        stream,
        commands,
        retired,
        midi,
        played,
        metered,
        spectrum,
        shared,
        health,
    })
}

/// Builds the output stream for sample type `T`.
fn build<T>(
    device: &Device,
    config: StreamConfig,
    (mut engine, shared, health): (Engine, Arc<Shared>, Arc<StreamHealth>),
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let sample_rate = config.sample_rate as f32;
    let mut stereo = vec![0.0_f32; 2 * CHUNK_FRAMES];
    let counted = Arc::clone(&health);
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let started = Instant::now();
            assert_no_alloc::assert_no_alloc(|| {
                for out in data.chunks_mut(channels * CHUNK_FRAMES) {
                    let chunk = &mut stereo[..2 * (out.len() / channels)];
                    engine.process(chunk);
                    write_frames(out, channels, chunk);
                }
            });
            // An empty buffer has no duration to compare against.
            let frames = data.len() / channels;
            if frames > 0 {
                let duration = frames as f32 / sample_rate;
                shared.set_callback_load(started.elapsed().as_secs_f32() / duration);
            }
            counted.callbacks.fetch_add(1, Ordering::Relaxed);
        },
        // cpal's ALSA host calls this on the audio thread itself (on xruns, and when the
        // system refuses real-time priority), and PipeWire's from its threads, so it only
        // takes note; the status bar reports it.
        move |err| health.note(&err),
        None,
    )
}

/// Writes stereo frames to a device buffer with `channels` channels: mono gets the
/// average, channels beyond the first two get silence.
fn write_frames<T: Sample + FromSample<f32>>(out: &mut [T], channels: usize, stereo: &[f32]) {
    let (frames, _) = stereo.as_chunks::<2>();
    for (frame, &[left, right]) in out.chunks_exact_mut(channels).zip(frames) {
        match frame {
            [mono] => *mono = T::from_sample(0.5 * (left + right)),
            [l, r, rest @ ..] => {
                *l = T::from_sample(left);
                *r = T::from_sample(right);
                rest.fill(T::EQUILIBRIUM);
            }
            [] => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use synth_core::instrument::{Instrument, InstrumentBaker};
    use synth_core::song::{Note, PPQ, Project, Track};

    use super::*;

    #[test]
    fn a_refused_real_time_priority_is_noted_apart_from_stream_errors() {
        let health = StreamHealth::default();
        health.note(&cpal::Error::new(ErrorKind::RealtimeDenied));
        assert!(health.realtime_denied.load(Ordering::Relaxed));
        assert_eq!(health.errors.load(Ordering::Relaxed), 0);
        health.note(&cpal::Error::new(ErrorKind::DeviceBusy));
        assert_eq!(health.errors.load(Ordering::Relaxed), 1);
    }

    /// Where PipeWire runs, its own host plays, so the engine's callback runs in a
    /// real-time thread; where it doesn't, and always in the ALSA-only build, ALSA's.
    /// Settings lists the devices of the host that plays (one of another host would be
    /// missing when chosen), without PipeWire's own entries for the default, which System
    /// default stands for.
    #[cfg(target_os = "linux")]
    #[test]
    fn pipewire_plays_where_it_runs_alsa_elsewhere_and_settings_lists_that_hosts_devices() {
        use cpal::HostId::Alsa;
        // `PIPEWIRE_REMOTE=none` makes it fail to open here, for the fallback.
        #[cfg(feature = "pipewire")]
        let expected = if cpal::host_from_id(cpal::HostId::PipeWire).is_ok() {
            cpal::HostId::PipeWire
        } else {
            Alsa
        };
        #[cfg(not(feature = "pipewire"))]
        let expected = Alsa;
        assert_eq!(host().id(), expected);
        for device in devices() {
            let id: DeviceId = device.id.parse().unwrap();
            assert_eq!(id.host(), expected, "{}", device.id);
            assert!(!id.id().ends_with("_default"), "{}", device.id);
        }
    }

    #[test]
    fn a_stream_starts_with_its_third_buffer_and_stalls_without_it() {
        let health = Arc::new(StreamHealth::default());
        // Its first two buffers only fill the device's, then it asks for no more.
        health.callbacks.store(2, Ordering::Relaxed);
        let opened = Instant::now();
        assert!(!health.starts(Duration::from_millis(50)), "stalled");
        assert!(
            opened.elapsed() >= Duration::from_millis(50),
            "after waiting"
        );
        let device = {
            let health = Arc::clone(&health);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(10));
                health.callbacks.fetch_add(1, Ordering::Relaxed);
            })
        };
        assert!(
            health.starts(Duration::from_secs(10)),
            "the third buffer came"
        );
        device.join().unwrap();
    }

    /// Three tracks, with a note on track `track`, compiled at 48 kHz.
    fn song_on(track: usize) -> Arc<CompiledSong> {
        let mut p = Project::default();
        for _ in 0..2 {
            p.add_track(Track::new("t", Instrument::init())).unwrap();
        }
        p.track_mut(track)
            .unwrap()
            .add_note(Note::new(0, PPQ, 60))
            .unwrap();
        Arc::new(p.compile(48_000.0))
    }

    /// One pass of [`looping`]'s loop, in samples: 300 ticks at 120 BPM.
    const PASS: usize = 7_500;

    /// An output playing a song of one note on track 0 round a loop of [`PASS`] samples,
    /// told revision 1, and its engine, two passes in: the second of revision 1.
    fn looping() -> (Audio, Engine) {
        let (mut audio, mut engine) = Audio::offline(48_000);
        let mut p = Project::default();
        p.track_mut(0)
            .unwrap()
            .add_note(Note::new(0, 300, 60))
            .unwrap();
        assert!(p.set_loop_range(Some((0, 300))));
        let inst = Arc::new(InstrumentBaker::new().bake(&Instrument::init()));
        audio.set_instrument(0, inst);
        let strip = p.tracks()[0].strip(false, 48_000.0);
        audio.set_song(
            Arc::new(p.compile(48_000.0)),
            p.loop_samples(48_000.0),
            &[strip],
            false,
        );
        audio.set_revision(1);
        audio.play();
        passes(&mut audio, &mut engine, 2);
        assert!(audio.loudness.last_of(1).is_some());
        (audio, engine)
    }

    /// `count` passes and a little more, gathered as a frame would.
    fn passes(audio: &mut Audio, engine: &mut Engine, count: usize) {
        engine.process(&mut vec![0.0; 2 * (count * PASS + 64)]);
        audio.pump();
    }

    /// Fills the command queue but for `room` places.
    fn fill(audio: &mut Audio, room: usize) {
        while audio.commands.slots() > room {
            assert!(audio.push(Command::Metronome(false)));
        }
    }

    /// A strip and its revision told while the queue is full wait, in that order: once
    /// the engine has taken the queue, the next settled full pass is of that revision.
    /// A revision never overtakes a song and loop still waiting, even where there is room
    /// for it alone.
    #[test]
    fn a_revision_waiting_for_a_full_queue_follows_what_it_is_of() {
        let (mut audio, mut engine) = looping();
        fill(&mut audio, 0);
        let mut quieter = Project::default().tracks()[0].clone();
        quieter.gain_db = -6.0;
        audio.set_strip(0, quieter.strip(false, 48_000.0));
        audio.set_revision(2);
        assert_eq!(audio.pending_revision, Some(2), "waiting");
        engine.process(&mut [0.0; 64]);
        audio.pump();
        assert_eq!(audio.pending_revision, None);
        passes(&mut audio, &mut engine, 3);
        assert!(audio.loudness.last_of(2).is_some());

        // Room for one: the song and its loop need two, and the revision waits for them.
        fill(&mut audio, 1);
        let mut p = Project::default();
        p.track_mut(0)
            .unwrap()
            .add_note(Note::new(0, 240, 64))
            .unwrap();
        audio.set_song(
            Arc::new(p.compile(48_000.0)),
            Some((0, PASS as u64)),
            &[],
            false,
        );
        audio.set_revision(3);
        assert_eq!(
            audio.pending_revision,
            Some(3),
            "behind the song and its loop"
        );
        assert_eq!(audio.commands.slots(), 1);
        engine.process(&mut [0.0; 64]);
        audio.pump();
        passes(&mut audio, &mut engine, 3);
        assert!(audio.loudness.last_of(3).is_some());
    }

    /// Another loop is a change to the song's sound: a revision told before it, still
    /// waiting for a full queue, never goes after it, so no pass round the new loop is of
    /// the old revision.
    #[test]
    fn a_new_loop_drops_a_revision_still_waiting() {
        let (mut audio, mut engine) = looping();
        fill(&mut audio, 0);
        audio.set_revision(4);
        audio.set_loop(Some((0, 6_000)));
        assert_eq!((audio.told(), audio.pending_revision), (None, None));
        engine.process(&mut [0.0; 64]);
        audio.pump();
        passes(&mut audio, &mut engine, 4);
        assert!(audio.loudness.last().is_some(), "passes round the new loop");
        assert_eq!(audio.loudness.last_of(4), None);
        assert_eq!(audio.loudness.last_of(1), None);
    }

    #[test]
    fn what_waits_for_a_full_queue_moves_with_its_track_and_an_older_song_gives_way() {
        for (from, to) in [(0, 2), (2, 0)] {
            let (mut audio, mut engine) = Audio::offline(48_000);
            while audio.push(Command::Stop) {}
            // The track's instrument, and the song with its note there, wait for the queue.
            let inst = Arc::new(InstrumentBaker::new().bake(&Instrument::init()));
            audio.set_instrument(from, inst);
            audio.set_song(song_on(from), None, &[], false);
            // The engine takes what was queued, then the track moves.
            engine.process(&mut [0.0; 64]);
            assert!(audio.move_track(from, to, song_on(to)));
            audio.pump();
            audio.play();
            let mut out = vec![0.0; 2 * 4_800];
            engine.process(&mut out);
            // Its note sounds in its new place: the instrument went there, the song stood.
            assert!(out.iter().any(|&s| s != 0.0), "{from} to {to}");
        }
    }
}
