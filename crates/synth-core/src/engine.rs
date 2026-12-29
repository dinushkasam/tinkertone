//! The real-time engine. It owns the voices, the mix's effects and the transport, renders
//! audio, and talks to the UI thread only through lock-free queues ([`Command`] in,
//! [`Retired`] out) and the atomics in [`Shared`]. A MIDI keyboard's events reach it
//! through a queue of their own ([`MidiEvent`]), so playing doesn't wait for a UI frame.

use std::f32::consts::{FRAC_1_SQRT_2, TAU};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use rtrb::{Consumer, Producer, PushError, RingBuffer};

use crate::automation::{self, EffectParam};
use crate::bake::level_for;
use crate::effects::{
    Compressor, CompressorCoefficients, Delay, DelayCoefficients, DelayParams, Eq, EqCoefficients,
    EqParams, Limiter, LimiterCoefficients, LimiterParams, QUIET_LEVEL, Reverb, ReverbCoefficients,
    ReverbParams, Rotary, RotaryCoefficients, RotaryParams,
};
use crate::instrument::{BakedInstrument, ZoneChoice};
use crate::lfo::{self, Lfo, LfoClock, LfoLines, LfoRate, LfoSync, MAX_LFOS};
use crate::loudness::{Meter, Metered};
use crate::mix::{CompressorSettings, ReturnId, Returns};
use crate::song::{BusEffects, CompiledSong, DEFAULT_BPM, Event, Lines, Note, PPQ, moved_place};
use crate::tempo::TempoMap;
use crate::tones::ToneBanks;
use crate::voice::{TrackLines, Voice};

/// Track slots; a track's slot is its index.
pub const MAX_TRACKS: usize = 16;
/// The slot the Library's previews play from (MVP design §2.11), beside the track slots,
/// so a preview never touches a track.
pub const PREVIEW_SLOT: usize = MAX_TRACKS;
/// Instrument slots: one per track, then the preview slot.
pub const SLOTS: usize = MAX_TRACKS + 1;
/// Voices for each track's song notes.
pub const TRACK_VOICES: usize = 32;
/// Voices for playing notes from the computer keyboard, MIDI keyboards and previews
/// without a mix of their own; a mixed preview has a track's [`TRACK_VOICES`] of its own.
pub const AUDITION_VOICES: usize = 16;
/// Voices where stolen notes fade out.
pub const TAIL_VOICES: usize = 8;
/// The returns: the reverb, fed by each track's send A, the delay, by send B, and up to
/// two more, each a reverb or a delay, by sends of their own.
pub const RETURNS: usize = 4;
/// The reverb's return.
pub const REVERB_BUS: usize = 0;
/// The delay's return.
pub const DELAY_BUS: usize = 1;
/// The engine renders at most this many frames at a time.
pub const BLOCK_LEN: usize = 32;
/// Capacity of the command queue.
pub const COMMAND_CAPACITY: usize = 1024;
/// Capacity of the retired queue. The engine retires at most two objects per command (a
/// mixed preview: the phrase it replaces, and its mix) and the UI drains this queue before
/// every push. While the UI pumps a full queue, the callback can free a slot and take
/// another command, so this keeps room for two queues' worth of commands at two each.
pub const RETIRED_CAPACITY: usize = 4 * COMMAND_CAPACITY;
/// Capacity of the MIDI queue: far more than the events a keyboard sends in a buffer.
pub const MIDI_CAPACITY: usize = 256;
/// Capacity of the queue of notes played while recording; the UI empties it every frame.
pub const PLAYED_CAPACITY: usize = 1024;
/// Capacity of the loudness queue: 100 ms steps for nearly 7 minutes, far more than the
/// UI, emptying it every frame, lets build up.
pub const LOUDNESS_CAPACITY: usize = 4096;
/// Capacity of the spectrum queue: 0.34 s at 48 kHz, room for a few UI frames' samples
/// beside the 4096 its analysis takes.
pub const SPECTRUM_CAPACITY: usize = 16_384;
/// The metronome's click: a sine dying away, higher on a bar's first beat.
const CLICK_SECONDS: f32 = 0.03;
const CLICK_DECAY_SECONDS: f32 = 0.006;
const CLICK_HZ: f32 = 1000.0;
const ACCENT_HZ: f32 = 1500.0;
const CLICK_LEVEL: f32 = 0.3;
/// How long the preview's own mix runs on once nothing comes into its master: ten of the
/// limiter's release times, after which its gain has recovered as far as it goes, so
/// leaving the mix out from then on changes nothing.
const PREVIEW_REST_SECONDS: f32 = 1.0;
/// −1 dBFS: the master's soft clipper leaves samples up to this level alone.
pub const CLIP_KNEE: f32 = 0.891_250_9;
/// How long a gain takes to glide to a new value, so changing it never clicks (MVP design
/// §4.3).
pub const GLIDE_SECONDS: f32 = 0.02;

/// Frequency of MIDI key `key` in Hz: equal temperament with A4 (key 69) at 440 Hz.
pub fn key_freq(key: u8) -> f64 {
    440.0 * ((f64::from(key) - 69.0) / 12.0).exp2()
}

/// The master's soft clipper (design §6): the identity up to [`CLIP_KNEE`], then a tanh
/// curve that meets it with the same value and slope and approaches, but never passes,
/// 1.0.
pub fn soft_clip(x: f32) -> f32 {
    let magnitude = x.abs();
    if magnitude <= CLIP_KNEE {
        return x;
    }
    let room = 1.0 - CLIP_KNEE;
    let bent = CLIP_KNEE + room * ((magnitude - CLIP_KNEE) / room).tanh();
    bent.min(1.0).copysign(x)
}

/// Messages from the UI thread to the engine.
#[derive(Debug)]
pub enum Command {
    /// Puts an instrument in a slot. The instrument it replaces comes back as [`Retired`].
    SetInstrument {
        slot: usize,
        inst: Arc<BakedInstrument>,
    },
    /// Replaces the song. Notes already sounding play on; the song it replaces comes back
    /// as [`Retired`].
    SetSong(Arc<CompiledSong>),
    /// Removes track `track` and replaces the song with `song`, the project without it.
    /// The removed track's notes are released; the tracks after it move down one slot,
    /// sounding notes, instruments and channels (strips and effects) included. The removed
    /// track's instrument stays in the last slot until that slot is set again. The song it
    /// replaces comes back as [`Retired`].
    RemoveTrack {
        track: usize,
        song: Arc<CompiledSong>,
    },
    /// Replaces the song with `song`, whose tempo has changed, as [`Command::SetSong`]
    /// does, keeping the playhead on its tick: it moves to the sample the new tempo gives
    /// the tick the old one put it on, releasing the notes sounding, unless that is where
    /// it already is. Taken in the same buffer as the old song played, so a callback never
    /// plays the new tempo at the old sample.
    Retime(Arc<CompiledSong>),
    /// Moves track `from` to place `to`, the tracks between it shifting one place to make
    /// room, sounding notes, instruments and channels (strips and effects) included; then
    /// replaces the song with `song`, the project in its new order. The song it replaces
    /// comes back as [`Retired`].
    MoveTrack {
        from: usize,
        to: usize,
        song: Arc<CompiledSong>,
    },
    /// Sets or clears the loop, in samples; a loop that doesn't start before it ends is
    /// cleared.
    SetLoop(Option<(u64, u64)>),
    /// Plays the song from the playhead; without a loop, from the start if the playhead is
    /// at or past the song's end.
    Play,
    /// Stops the playhead where it is; sounding song notes are released.
    Stop,
    /// Moves the playhead; sounding song notes are released.
    Seek(u64),
    /// Sets track `track`'s mixer strip. Its gains and sends glide to the new values over
    /// [`GLIDE_SECONDS`], and its EQ and compressor fade to their new settings as long; a
    /// track's first strip takes effect at once.
    SetStrip { track: usize, strip: Strip },
    /// Sets return `bus`'s settings (below [`RETURNS`]), gliding like a strip's, the first
    /// at once. Another return's settings (another [`ReturnId`]) replace the one it had
    /// once that has faded out over [`GLIDE_SECONDS`], starting silent. A return at no
    /// level isn't played. A delay time set as a note value is timed once the buffer's
    /// commands are in, at the tempo at the playhead then.
    SetReturn { bus: usize, params: ReturnParams },
    /// Sets the master's settings. Its gain glides and its effects fade like a strip's,
    /// the first at once.
    SetMaster { params: MasterParams },
    /// Starts an audition note with the instrument in `slot`, held by the app's inputs.
    NoteOn { slot: usize, key: u8, vel: f32 },
    /// Releases the held audition voices playing `key` that the app's inputs hold; a MIDI
    /// keyboard's play on until it lets go.
    NoteOff { key: u8 },
    /// Plays MIDI keyboards' notes with the instrument in `track`'s slot from now on.
    MidiTarget(usize),
    /// Switches the metronome on (true) or off: while the song plays, it clicks every
    /// beat, a bar's first beat higher.
    Metronome(bool),
    /// Records from the playhead (from the start if it is at or past the song's end and
    /// there is no loop), after a bar of clicks if `count_in`: plays the song, and returns
    /// each audition note played as [`Played`] until Stop. Already playing, it records at
    /// once.
    Record { count_in: bool },
    /// Plays a preview (MVP design §2.11): `phrase`'s notes, their starts counted from
    /// the buffer the command arrives in, with the instrument in [`PREVIEW_SLOT`] through
    /// the audition voices, at the centre and past every track. A preview playing stops
    /// first, its notes released; `None` just stops it. The phrase it replaces comes back
    /// as [`Retired`].
    Preview(Option<Arc<[Event]>>),
    /// Plays a preview as [`Command::Preview`] does, through a mix of its own (T15.2):
    /// `mix`'s strip on the preview slot, then its returns and master, apart from the
    /// song's and after the song's master, so a lesson's example sounds as its export
    /// renders it. Its settings take effect at once if the preview's mix has fallen
    /// silent, else they glide and fade as a strip's do. The preview's notes, those still
    /// sounding from the one before included, go through it until a [`Command::Preview`]
    /// with a phrase comes. The mix comes back as [`Retired`] at once.
    MixedPreview {
        phrase: Arc<[Event]>,
        mix: Arc<PreviewMix>,
    },
    /// Sends the sound of the strip `tap` names to the spectrum queue
    /// ([`Engine::spectrum_queue`]) from now on; `None` sends nothing. A tapped track's tap
    /// follows it as tracks move or go ([`Tap::moved`], [`Tap::removed`]). Counted in
    /// [`Shared::taps_taken`].
    Tap(Option<Tap>),
    /// Another song: the loudness queue gets [`Metered::Reset`], after everything the
    /// engine sent of the old one.
    ResetLoudness,
    /// The song's revision, as the app numbers what it sounds like, sent once every
    /// command that makes it so has gone ahead of it. Each command changing the song's
    /// sound (its song, its loop, a track's instrument or strip, a return, the master)
    /// leaves the engine at [`UNSETTLED`] until the next. A full play is of a revision
    /// only if it played all at it, nothing else sounding through the song's master: no
    /// audition note, a plain preview's included ([`Metered::End`]).
    Revision(u64),
}

/// The revision the engine plays from a change to the song's sound until it is told the
/// next ([`Command::Revision`]): no full play is of it.
pub const UNSETTLED: u64 = 0;

/// The strip whose sound goes to the spectrum queue ([`Command::Tap`]), as the mid of its
/// sides: a track's after its EQ, or the master's output, after its clipper and before a
/// mixed preview joins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Track(usize),
    Master,
}

impl Tap {
    /// The tap once track `from` has moved to place `to`: it follows its track.
    pub fn moved(self, from: usize, to: usize) -> Self {
        match self {
            Tap::Track(t) => Tap::Track(moved_place(from, to, t)),
            Tap::Master => Tap::Master,
        }
    }

    /// The tap once track `track` is removed: it follows its track, and a tap of the
    /// track removed is off.
    pub fn removed(self, track: usize) -> Option<Self> {
        match self {
            Tap::Track(t) if t == track => None,
            Tap::Track(t) if t > track => Some(Tap::Track(t - 1)),
            tap => Some(tap),
        }
    }
}

/// A track's mixer strip (MVP design §4.3): the coefficients of its rotary speaker, EQ and
/// compressor, applied to the stereo bus its voices sum into, then the left and right gains of its
/// gain and pan, a constant-power balance (each side −3 dB at the centre, so a centred
/// voice sounds as in the POC), zero when muted or when other tracks are soloed; and its
/// post-fader sends to the returns, as factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub gain_l: f32,
    pub gain_r: f32,
    pub sends: [f32; RETURNS],
    pub rotary: RotaryCoefficients,
    pub eq: EqCoefficients,
    pub compressor: CompressorCoefficients,
    pub settings: EffectSettings,
}

/// An EQ's and a compressor's settings, behind their coefficients: where an automation
/// lane moves one of them, the engine works the coefficients out again from these with
/// the lane's value, block by block (v0.5 design §4).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectSettings {
    pub eq: EqParams,
    pub compressor: CompressorSettings,
}

impl Strip {
    /// A strip with these gains at `sample_rate`, its rotary speaker off, its EQ flat, its
    /// compressor off and its sends silent.
    pub fn new(gain_l: f32, gain_r: f32, sample_rate: f32) -> Self {
        Self {
            gain_l,
            gain_r,
            sends: [0.0; RETURNS],
            rotary: RotaryCoefficients::new(RotaryParams::default(), sample_rate),
            eq: EqCoefficients::new(EqParams::default(), sample_rate),
            compressor: CompressorSettings::default().coefficients(sample_rate),
            settings: EffectSettings::default(),
        }
    }
}

/// A preview's own mix (T15.2): the preview slot's strip, and the returns and master it
/// plays through, apart from the song's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewMix {
    pub strip: Strip,
    /// Each return's, in its order, a delay timed as the engine is to play it.
    pub returns: [ReturnParams; RETURNS],
    pub master: MasterParams,
}

/// A return's settings (MVP design §4.3): its effect's coefficients, and the gain it
/// comes back into the master at, as a factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReturnParams {
    pub gain: f32,
    pub effect: ReturnEffect,
    /// Which return of the song these are: another in its slot replaces the one there,
    /// which fades out, and starts silent.
    pub id: ReturnId,
}

impl ReturnParams {
    /// The same, with a delay time set as a note value timed at `bpm`.
    fn at_tempo(self, bpm: f64, sample_rate: f32) -> Self {
        match self.effect {
            ReturnEffect::Delay(c) => Self {
                effect: ReturnEffect::Delay(c.at_tempo(bpm, sample_rate)),
                ..self
            },
            ReturnEffect::Reverb(_) => self,
        }
    }
}

/// A return's effect: the reverb's or the delay's coefficients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReturnEffect {
    Reverb(ReverbCoefficients),
    Delay(DelayCoefficients),
}

/// The master's settings (MVP design §4.3): its EQ and compressor coefficients, its gain
/// as a factor, and its limiter's coefficients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasterParams {
    pub gain: f32,
    pub eq: EqCoefficients,
    pub compressor: CompressorCoefficients,
    pub limiter: LimiterCoefficients,
    pub settings: EffectSettings,
}

impl MasterParams {
    /// The master at `gain` and `sample_rate`, its EQ flat, its compressor off and its
    /// limiter's ceiling at −1 dBFS.
    pub fn new(gain: f32, sample_rate: f32) -> Self {
        Self {
            gain,
            eq: EqCoefficients::new(EqParams::default(), sample_rate),
            compressor: CompressorSettings::default().coefficients(sample_rate),
            limiter: LimiterCoefficients::new(LimiterParams::default(), sample_rate),
            settings: EffectSettings::default(),
        }
    }
}

/// A note played while recording (MVP design §4.5): its key and velocity, and the song
/// samples it started and ended at. A note the pedal held ends when the pedal lifted; one
/// still held ends where recording stopped, or at the loop's end as the loop wraps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub key: u8,
    pub vel: f32,
    pub start: u64,
    pub end: u64,
}

impl Played {
    /// The note it is in a song timed by `tempo`: its start on the nearest tick, and at
    /// least a tick long.
    pub fn note(&self, tempo: &TempoMap) -> Note {
        self.note_at(|sample| tempo.tick(sample))
    }

    /// The note it is with `tick` giving each sample's tick, unrounded: its start on the
    /// nearest tick, and at least a tick long.
    pub fn note_at(&self, tick: impl Fn(u64) -> f64) -> Note {
        let tick = |sample| tick(sample).round() as u32;
        let start = tick(self.start);
        Note {
            vel: self.vel,
            ..Note::new(start, tick(self.end).saturating_sub(start).max(1), self.key)
        }
    }
}

/// A MIDI keyboard's event (MVP design §4.5). Notes play as auditions on the
/// [`Command::MidiTarget`] track; while the sustain pedal is down, note-offs wait for it
/// to lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    NoteOn {
        key: u8,
        vel: f32,
    },
    NoteOff {
        key: u8,
    },
    /// The sustain pedal went down (true) or up.
    Pedal(bool),
}

impl MidiEvent {
    /// The event a MIDI message holds, on any channel: a note on (one with velocity 0 is a
    /// note off, as MIDI has it), a note off, or the sustain pedal (controller 64, down
    /// from 64). Other messages hold none.
    pub fn parse(message: &[u8]) -> Option<Self> {
        let &[status, data, value] = message else {
            return None;
        };
        if data >= 128 || value >= 128 {
            return None;
        }
        match status & 0xF0 {
            0x90 if value > 0 => Some(MidiEvent::NoteOn {
                key: data,
                vel: f32::from(value) / 127.0,
            }),
            0x80 | 0x90 => Some(MidiEvent::NoteOff { key: data }),
            0xB0 if data == 64 => Some(MidiEvent::Pedal(value >= 64)),
            _ => None,
        }
    }
}

/// Objects the engine let go of. The UI thread drops them, so the audio thread never
/// frees memory.
#[derive(Debug)]
pub enum Retired {
    Instrument(Arc<BakedInstrument>),
    Song(Arc<CompiledSong>),
    /// A preview's phrase.
    Phrase(Arc<[Event]>),
    /// A preview's mix.
    Mix(Arc<PreviewMix>),
}

/// State that the engine and the UI thread both see.
#[derive(Debug, Default)]
pub struct Shared {
    callback_load: AtomicU32,
    active_voices: AtomicU32,
    playhead: AtomicU64,
    playing: AtomicBool,
    /// Counting in or recording.
    recording: AtomicBool,
    /// Left and right peaks of each track, each return and the master.
    track_peaks: [[AtomicU32; 2]; MAX_TRACKS],
    return_peaks: [[AtomicU32; 2]; RETURNS],
    master_peak: [AtomicU32; 2],
    track_reductions: [AtomicU32; MAX_TRACKS],
    master_reduction: AtomicU32,
    limiter_reduction: AtomicU32,
    effects_ringing: AtomicBool,
    /// A preview has notes to start or sounding.
    previewing: AtomicBool,
    /// How many [`Command::Tap`]s the engine has taken.
    taps_taken: AtomicU64,
}

impl Shared {
    /// Time spent rendering the last buffer divided by the buffer's duration.
    pub fn callback_load(&self) -> f32 {
        f32::from_bits(self.callback_load.load(Ordering::Relaxed))
    }

    pub fn set_callback_load(&self, load: f32) {
        self.callback_load.store(load.to_bits(), Ordering::Relaxed);
    }

    /// Voices sounding after the last buffer.
    pub fn active_voices(&self) -> u32 {
        self.active_voices.load(Ordering::Relaxed)
    }

    /// The playhead after the last buffer, in samples.
    pub fn playhead(&self) -> u64 {
        self.playhead.load(Ordering::Relaxed)
    }

    /// Whether the song was playing after the last buffer.
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    /// Whether the engine was counting in or recording after the last buffer. Once it
    /// reads false after recording, every note played has been returned.
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Acquire)
    }

    /// Track `track`'s peak in the last buffer, after its EQ, compressor, gain and pan,
    /// on its louder side; 0 for a track that doesn't exist.
    pub fn track_peak(&self, track: usize) -> f32 {
        let [left, right] = self.track_peaks(track);
        left.max(right)
    }

    /// Track `track`'s left and right peaks in the last buffer, as [`Shared::track_peak`].
    pub fn track_peaks(&self, track: usize) -> [f32; 2] {
        load_pair(self.track_peaks.get(track))
    }

    /// Return `bus`'s left and right peaks in the last buffer, after its level; 0 for a
    /// return that doesn't exist.
    pub fn return_peaks(&self, bus: usize) -> [f32; 2] {
        load_pair(self.return_peaks.get(bus))
    }

    /// The master's peak in the last buffer, after the limiter and before the soft
    /// clipper, on its louder side. It passes [`CLIP_KNEE`] (−1 dBFS) only when the
    /// limiter's ceiling is above it and the clipper bends the output.
    pub fn master_peak(&self) -> f32 {
        let [left, right] = self.master_peaks();
        left.max(right)
    }

    /// The master's left and right peaks in the last buffer, as [`Shared::master_peak`].
    pub fn master_peaks(&self) -> [f32; 2] {
        load_pair(Some(&self.master_peak))
    }

    /// The deepest gain reduction of track `track`'s compressor in the last buffer, in
    /// dB; 0 for a track that doesn't exist.
    pub fn track_gain_reduction_db(&self, track: usize) -> f32 {
        load_f32(self.track_reductions.get(track))
    }

    /// The deepest gain reduction of the master's compressor in the last buffer, in dB.
    pub fn master_gain_reduction_db(&self) -> f32 {
        load_f32(Some(&self.master_reduction))
    }

    /// The deepest gain reduction of the limiter in the last buffer, in dB.
    pub fn limiter_gain_reduction_db(&self) -> f32 {
        load_f32(Some(&self.limiter_reduction))
    }

    /// Whether an effect's tail was still sounding after the last buffer: the rotary
    /// speaker or EQ of a track that can be heard, or the master's EQ, ringing above
    /// −140 dBFS, or a return that hadn't died away.
    pub fn effects_ringing(&self) -> bool {
        self.effects_ringing.load(Ordering::Relaxed)
    }

    /// Whether a preview was playing after the last buffer: it had notes still to start,
    /// or notes sounding, their release included.
    pub fn is_previewing(&self) -> bool {
        self.previewing.load(Ordering::Relaxed)
    }

    /// How many [`Command::Tap`]s the engine has taken. Everything it sent the spectrum
    /// queue before it took the last of them is in the queue once this counts it.
    pub fn taps_taken(&self) -> u64 {
        self.taps_taken.load(Ordering::Acquire)
    }
}

/// The f32 in `atomic`, or 0 if there is none.
fn load_f32(atomic: Option<&AtomicU32>) -> f32 {
    atomic.map_or(0.0, |a| f32::from_bits(a.load(Ordering::Relaxed)))
}

/// The left and right f32s in `atomics`, or 0s if there are none.
fn load_pair(atomics: Option<&[AtomicU32; 2]>) -> [f32; 2] {
    atomics.map_or([0.0; 2], |[l, r]| [load_f32(Some(l)), load_f32(Some(r))])
}

/// Sends a tapped strip's samples to the spectrum queue; what doesn't fit is dropped, so
/// a UI that falls behind never holds the audio thread up.
fn send_tapped(queue: &mut Producer<f32>, sound: impl ExactSizeIterator<Item = f32>) {
    let n = queue.slots().min(sound.len());
    if let Ok(chunk) = queue.write_chunk_uninit(n) {
        chunk.fill_from_iter(sound);
    }
}

fn store_pair(atomics: &[AtomicU32; 2], values: [f32; 2]) {
    for (atomic, value) in atomics.iter().zip(values) {
        atomic.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// Left and right gains of audition notes, and of a track until it gets its strip: the
/// centre at 0 dB.
const CENTRE: (f32, f32) = (FRAC_1_SQRT_2, FRAC_1_SQRT_2);

/// A count-in under way before recording: a bar of clicks, its length and beats fixed when
/// Record came, so a time signature or tempo edit while it counts changes neither.
#[derive(Clone, Copy, Debug)]
struct CountIn {
    /// How many samples of it have played.
    into: u64,
    /// Its length, in whole samples.
    len: u64,
    /// A beat's length in samples, unrounded, and how many beats the bar has.
    beat: f64,
    beats: u8,
}

/// `N` copies of `item`, built on the heap rather than moved there from the stack.
fn boxed<T: Clone, const N: usize>(item: T) -> Box<[T; N]> {
    let Ok(array) = vec![item; N].into_boxed_slice().try_into() else {
        unreachable!("a vector of N items")
    };
    array
}

pub struct Engine {
    sample_rate: f32,
    commands: Consumer<Command>,
    retired: Producer<Retired>,
    shared: Arc<Shared>,
    /// Each track's instrument, then the preview's.
    slots: [Option<Arc<BakedInstrument>>; SLOTS],
    // The voice pools are boxed: each voice holds the oscillators of 64 partials, which
    // would make the engine too big to move around on the stack.
    audition: Box<[Voice; AUDITION_VOICES]>,
    /// Song notes; track `t` plays with the instrument in slot `t`.
    tracks: Box<[[Voice; TRACK_VOICES]; MAX_TRACKS]>,
    /// Stolen notes, fading out.
    tails: Box<[Voice; TAIL_VOICES]>,
    /// The tone oscillators every voice borrows from, for zones with tones.
    tone_banks: ToneBanks,
    /// Each track's channel: its EQ, compressor, gains and sends.
    channels: Box<[Channel; MAX_TRACKS]>,
    /// The returns: the reverb, the delay, and two that are either.
    returns: [Return; RETURNS],
    /// The master's EQ, compressor, gain and limiter.
    master: Master,
    /// The preview's own mix, for a preview that has one.
    preview_mixer: PreviewMixer,
    /// Whether the mix goes through the master and its clipper: stems leave them out.
    master_on: bool,
    /// The one track whose song notes take voices, for its stem; `None`: every track's.
    voiced: Option<usize>,
    /// How many samples a gain glides for.
    glide_len: u32,
    /// Each track's peak so far in this buffer, and each return's.
    peaks: [[f32; 2]; MAX_TRACKS],
    return_peaks: [[f32; 2]; RETURNS],
    /// Each track's deepest compressor gain reduction so far in this buffer, in dB; then
    /// the master compressor's and the limiter's.
    reductions: [f32; MAX_TRACKS],
    master_reduction: f32,
    limiter_reduction: f32,
    song: Option<Arc<CompiledSong>>,
    /// Per track, the next of the song's events to start.
    cursors: [usize; MAX_TRACKS],
    playing: bool,
    /// In samples. Events before it are past: started, or skipped by a seek or a song
    /// swap. None at or after it has started.
    playhead: u64,
    loop_range: Option<(u64, u64)>,
    /// The tempo at the playhead, which a delay time set as a note value follows.
    bpm: f64,
    /// Where the playhead goes on from the block the tempo was last followed for: where it
    /// is next unless a seek, a loop's wrap or a new song moved it. `None` after a retimed
    /// song, whose tempo there may be new though the playhead stayed.
    followed_to: Option<u64>,
    /// The engine's own clock, which LFOs following the beat follow while the song is
    /// stopped: the seconds and quarter notes rendered, at the tempo at the playhead.
    free_clock: LfoClock,
    /// Returns' settings that came in this buffer, to be timed at the tempo at the playhead
    /// once every command is in.
    new_returns: [Option<ReturnParams>; RETURNS],
    notes_started: u64,
    /// A MIDI keyboard's events; empty until [`Engine::midi_queue`] gives it a queue.
    midi: Consumer<MidiEvent>,
    /// The track whose instrument MIDI keyboards play.
    midi_target: usize,
    /// Whether the sustain pedal is down.
    pedal: bool,
    /// The keys (bit `k` for key `k`) let go of while the pedal is down, which it holds.
    pedal_keys: u128,
    /// Whether the metronome clicks while the song plays.
    metronome: bool,
    /// While a count-in plays before recording.
    count_in: Option<CountIn>,
    /// Whether auditions played are stamped and returned.
    recording: bool,
    /// While recording, each key's note since it was struck: its velocity and start.
    takes: [Option<(f32, u64)>; 128],
    /// Where the notes played while recording go back to the UI.
    played: Producer<Played>,
    /// The preview's phrase, its next note to start, and how many samples of it have
    /// played.
    phrase: Option<Arc<[Event]>>,
    phrase_cursor: usize,
    phrase_at: u64,
    /// The phrase's notes started so far, which seed a mixed preview's noise and
    /// variation as its export's would: as track 0's in an engine of its own.
    phrase_notes: u64,
    /// The output's loudness while the song plays, and where it goes; none until
    /// [`Engine::loudness_queue`] gives it a queue.
    meter: Meter,
    metered: Option<Producer<Metered>>,
    /// The limiter's deepest gain reduction in the meter's step under way, dB.
    step_limiter: f32,
    /// Something didn't fit in the queue since the play under way began.
    meter_lost: bool,
    /// A [`Metered::Reset`] is due, which didn't fit in the queue yet.
    reset_owed: bool,
    /// The strip whose sound goes to `spectrum`, if any.
    tap: Option<Tap>,
    spectrum: Producer<f32>,
    /// The song's revision as the app last said, or [`UNSETTLED`] since a change to its
    /// sound ([`Command::Revision`]).
    revision: u64,
    /// The revision the play under way has played all at, if it has: none once the
    /// revision or the song's sound changes during it, or an audition note (a plain
    /// preview's included) sounds in it, or if it began while a change was still gliding
    /// in.
    pass_revision: Option<u64>,
    /// Samples until a change to the song's sound has glided in.
    settling: u32,
    /// Scratch for one block: a group of voices' stereo bus, then the mix.
    bus_l: [f32; BLOCK_LEN],
    bus_r: [f32; BLOCK_LEN],
    left: [f32; BLOCK_LEN],
    right: [f32; BLOCK_LEN],
    /// What the sends feed each return in one block, left and right.
    return_buses: [[[f32; BLOCK_LEN]; 2]; RETURNS],
}

impl Engine {
    /// An engine at `sample_rate`, its effects built for it (all their memory included)
    /// and off: flat EQs, the compressors off, the sends silent and the limiter at
    /// −1 dBFS.
    pub fn new(
        sample_rate: f32,
        commands: Consumer<Command>,
        retired: Producer<Retired>,
        shared: Arc<Shared>,
    ) -> Self {
        let master = MasterParams::new(1.0, sample_rate);
        let returns = Returns::default().params(DEFAULT_BPM, sample_rate);
        Self {
            sample_rate,
            commands,
            retired,
            shared,
            slots: std::array::from_fn(|_| None),
            audition: boxed(Voice::OFF),
            tracks: boxed([Voice::OFF; TRACK_VOICES]),
            tails: boxed(Voice::OFF),
            tone_banks: ToneBanks::new(sample_rate),
            channels: boxed(Channel::new(sample_rate)),
            returns: returns.map(|params| Return::new(&params, sample_rate)),
            master: Master::new(&master, sample_rate),
            preview_mixer: PreviewMixer::new(sample_rate),
            master_on: true,
            voiced: None,
            glide_len: (GLIDE_SECONDS * sample_rate).round() as u32,
            peaks: [[0.0; 2]; MAX_TRACKS],
            return_peaks: [[0.0; 2]; RETURNS],
            reductions: [0.0; MAX_TRACKS],
            master_reduction: 0.0,
            limiter_reduction: 0.0,
            song: None,
            cursors: [0; MAX_TRACKS],
            playing: false,
            playhead: 0,
            loop_range: None,
            bpm: DEFAULT_BPM,
            followed_to: Some(0),
            free_clock: LfoClock {
                seconds: 0.0,
                quarters: 0.0,
                bpm: DEFAULT_BPM,
            },
            new_returns: [None; RETURNS],
            notes_started: 0,
            // A queue nobody can push into, until a MIDI keyboard gets one.
            midi: RingBuffer::new(1).1,
            midi_target: 0,
            pedal: false,
            pedal_keys: 0,
            metronome: false,
            count_in: None,
            recording: false,
            takes: [None; 128],
            // A queue nobody reads, until the UI asks for one.
            played: RingBuffer::new(1).0,
            phrase: None,
            phrase_cursor: 0,
            phrase_at: 0,
            phrase_notes: 0,
            meter: Meter::new(sample_rate),
            metered: None,
            step_limiter: 0.0,
            meter_lost: false,
            reset_owed: false,
            tap: None,
            // A queue nobody reads, until the UI asks for one.
            spectrum: RingBuffer::new(1).0,
            revision: UNSETTLED,
            pass_revision: None,
            settling: 0,
            bus_l: [0.0; BLOCK_LEN],
            bus_r: [0.0; BLOCK_LEN],
            left: [0.0; BLOCK_LEN],
            right: [0.0; BLOCK_LEN],
            return_buses: [[[0.0; BLOCK_LEN]; 2]; RETURNS],
        }
    }

    /// An engine with both its queues: push [`Command`]s into the producer, and drop what
    /// comes out of the [`Retired`] consumer.
    pub fn with_queues(
        sample_rate: f32,
        shared: Arc<Shared>,
    ) -> (Self, Producer<Command>, Consumer<Retired>) {
        let (command_tx, command_rx) = RingBuffer::new(COMMAND_CAPACITY);
        let (retired_tx, retired_rx) = RingBuffer::new(RETIRED_CAPACITY);
        (
            Self::new(sample_rate, command_rx, retired_tx, shared),
            command_tx,
            retired_rx,
        )
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// How many samples late the output comes: the limiter's look-ahead, if the master is
    /// on.
    pub fn latency(&self) -> usize {
        if self.master_on {
            self.master.limiter.latency()
        } else {
            0
        }
    }

    /// Leaves the master and its clipper out from now on: the output is the sum of the
    /// tracks and returns, as the master would have got it.
    pub fn leave_out_master(&mut self) {
        self.master_on = false;
    }

    /// Plays only `track`'s song notes from now on, for its stem. The other tracks' notes
    /// still count as started, so each of `track`'s notes gets the noise it has in the
    /// whole mix (its seed is the count of notes started before it).
    pub fn voice_only(&mut self, track: usize) {
        self.voiced = Some(track);
    }

    /// A queue for MIDI keyboards' events, which the engine plays at the start of each
    /// buffer. Call it before the engine renders: it replaces any queue given before.
    pub fn midi_queue(&mut self) -> Producer<MidiEvent> {
        let (tx, rx) = RingBuffer::new(MIDI_CAPACITY);
        self.midi = rx;
        tx
    }

    /// A queue of the notes played while recording, for the UI to read. Call it before the
    /// engine renders: it replaces any queue given before.
    pub fn played_queue(&mut self) -> Consumer<Played> {
        let (tx, rx) = RingBuffer::new(PLAYED_CAPACITY);
        self.played = tx;
        rx
    }

    /// A queue of the tapped strip's sound ([`Command::Tap`]), one sample a frame, for the
    /// UI's spectrum. Call it before the engine renders: it replaces any queue given
    /// before.
    pub fn spectrum_queue(&mut self) -> Consumer<f32> {
        let (tx, rx) = RingBuffer::new(SPECTRUM_CAPACITY);
        self.spectrum = tx;
        rx
    }

    /// A queue of the output's loudness while the song plays ([`Metered`]), for the UI to
    /// gate. Call it before the engine renders: it replaces any queue given before.
    pub fn loudness_queue(&mut self) -> Consumer<Metered> {
        self.loudness_queue_of(LOUDNESS_CAPACITY)
    }

    /// [`Engine::loudness_queue`] with room for `capacity` events, so a test can fill it
    /// without minutes of audio.
    pub fn loudness_queue_of(&mut self, capacity: usize) -> Consumer<Metered> {
        let (tx, rx) = RingBuffer::new(capacity);
        self.metered = Some(tx);
        rx
    }

    /// Applies queued commands, then renders interleaved stereo frames into `out` (a
    /// trailing half frame is left alone).
    ///
    /// Blocks are cut at every note-on, a preview's included, at the loop end and, without
    /// a loop, at the song's end, so all of them land on their exact sample (design §6).
    ///
    /// Real-time safe: no allocation, deallocation, locks or I/O.
    pub fn process(&mut self, out: &mut [f32]) {
        self.apply_commands();
        // What follows from the commands, worked out once they are all in, so commands
        // that go together never act on each other's halves.
        self.follow_tempo(0);
        self.apply_midi();
        let (frames, _) = out.as_chunks_mut::<2>();
        let mut done = 0;
        let mut master_peak = [0.0_f32; 2];
        while done < frames.len() {
            // A count-in's last sample: recording starts.
            if self.count_in.is_some_and(|c| c.into >= c.len) {
                self.count_in = None;
                self.start_recording();
            }
            if self.playing {
                self.wrap_at_loop_end();
                self.stop_at_song_end();
                if self.playing {
                    self.start_due_notes();
                }
            }
            self.start_due_preview_notes();
            let mut len = self.block_len(frames.len() - done);
            if let Some(c) = self.count_in {
                len = len.min((c.len - c.into) as usize);
            }
            self.follow_tempo(len);
            self.settling = self.settling.saturating_sub(len as u32);
            self.mix_block(len);
            self.add_clicks(len);
            if self.master_on {
                self.master_block(len);
            }
            let previewed = self.preview_block(len);
            let block = frames[done..done + len].iter_mut();
            for (frame, (&l, &r)) in block.zip(self.left.iter().zip(&self.right)) {
                master_peak = [master_peak[0].max(l.abs()), master_peak[1].max(r.abs())];
                *frame = if self.master_on {
                    [soft_clip(l), soft_clip(r)]
                } else {
                    [l, r]
                };
            }
            if self.tap == Some(Tap::Master) {
                let mid = frames[done..done + len].iter().map(|[l, r]| 0.5 * (l + r));
                send_tapped(&mut self.spectrum, mid);
            }
            if self.playing && self.metered.is_some() {
                for &frame in &frames[done..done + len] {
                    if let Some(energy) = self.meter.push(frame) {
                        let limiter_db = std::mem::take(&mut self.step_limiter);
                        self.send_metered(Metered::Step { energy, limiter_db });
                    }
                }
            }
            if previewed {
                // The preview's own mix joins after the song's master, its meters and the
                // loudness meter, so none of them takes it for the song's.
                let song = self.left.iter().zip(&self.right);
                let mixer = &self.preview_mixer;
                let preview = mixer.left.iter().zip(&mixer.right);
                let block = frames[done..done + len].iter_mut();
                for (frame, ((&l, &r), (&pl, &pr))) in block.zip(song.zip(preview)) {
                    let (l, r) = (l + pl, r + pr);
                    *frame = if self.master_on {
                        [soft_clip(l), soft_clip(r)]
                    } else {
                        [l, r]
                    };
                }
            }
            if self.playing {
                self.advance(len as u64);
            } else if let Some(c) = &mut self.count_in {
                c.into += len as u64;
            }
            self.advance_preview(len as u64);
            self.free_clock = LfoClock {
                bpm: self.bpm,
                ..self.free_clock
            }
            .after(len as f64 / f64::from(self.sample_rate));
            done += len;
        }
        let mut mixed = (self.preview_mixer.voices.iter()).chain(self.preview_mixer.tails.iter());
        let active = self
            .audition
            .iter()
            .chain(self.tracks.iter().flatten())
            .chain(self.tails.iter())
            .chain(mixed.clone())
            .filter(|v| !v.is_off())
            .count();
        self.shared
            .active_voices
            .store(active as u32, Ordering::Relaxed);
        self.shared.playhead.store(self.playhead, Ordering::Relaxed);
        self.shared.playing.store(self.playing, Ordering::Relaxed);
        let previewing = self.phrase_left()
            || (self.audition.iter().chain(self.tails.iter()))
                .any(|v| v.slot == PREVIEW_SLOT && !v.song && !v.is_off())
            || mixed.any(|v| !v.is_off());
        self.shared.previewing.store(previewing, Ordering::Relaxed);
        for (shared, peaks) in self.shared.track_peaks.iter().zip(&mut self.peaks) {
            store_pair(shared, std::mem::take(peaks));
        }
        let return_peaks = self.shared.return_peaks.iter();
        for (shared, peaks) in return_peaks.zip(&mut self.return_peaks) {
            store_pair(shared, std::mem::take(peaks));
        }
        store_pair(&self.shared.master_peak, master_peak);
        let reductions = self.shared.track_reductions.iter();
        for (shared, reduction) in reductions.zip(&mut self.reductions) {
            shared.store(reduction.to_bits(), Ordering::Relaxed);
            *reduction = 0.0;
        }
        let master = std::mem::take(&mut self.master_reduction);
        let limiter = std::mem::take(&mut self.limiter_reduction);
        self.shared
            .master_reduction
            .store(master.to_bits(), Ordering::Relaxed);
        self.shared
            .limiter_reduction
            .store(limiter.to_bits(), Ordering::Relaxed);
        let ringing = (self.channels.iter())
            .any(|c| c.is_heard() && !(c.rotary.is_silent() && c.eq.is_silent()))
            || self.returns.iter().any(|r| !r.is_silent())
            || !self.master.eq.is_silent();
        self.shared
            .effects_ringing
            .store(ringing, Ordering::Relaxed);
        // Last, so the notes returned before it are there for whoever reads it.
        let recording = self.recording || self.count_in.is_some();
        self.shared.recording.store(recording, Ordering::Release);
    }

    /// Renders one block of every voice into `left` and `right`: audition notes at the
    /// centre; each track's notes, with their fading tails, through its channel, which
    /// also feeds the returns; then the returns.
    fn mix_block(&mut self, len: usize) {
        self.tone_banks.next_block();
        let clock = (self.sample_rate, self.lfo_clock(len));
        // Where automation is read: the block's start and the next block's, and their
        // ticks, once for every track.
        let ends = self.automation_ends(len);
        let (left, right) = (&mut self.left[..len], &mut self.right[..len]);
        left.fill(0.0);
        right.fill(0.0);
        let (bus_l, bus_r) = (&mut self.bus_l[..len], &mut self.bus_r[..len]);
        for side in self.return_buses.iter_mut().flatten() {
            side.fill(0.0);
        }

        let audition = self.audition.iter_mut();
        let audition_tails = self.tails.iter_mut().filter(|v| !v.song);
        let mut sounding = false;
        for voice in audition.chain(audition_tails).filter(|v| !v.is_off()) {
            if !sounding {
                bus_l.fill(0.0);
                bus_r.fill(0.0);
                sounding = true;
            }
            let inst = self.slots.get(voice.slot).and_then(Option::as_deref);
            voice.render(
                inst,
                (clock.0, clock.1, &mut self.tone_banks, &TrackLines::NONE),
                bus_l,
                bus_r,
            );
        }
        if sounding {
            add_at(CENTRE, bus_l, bus_r, left, right);
            // A key played or a plain preview goes through the song's master, its limiter
            // and the loudness meter: heard, over −140 dBFS as a tail is, the pass under
            // way is no longer the song alone. A voice held silent (an Amp sustaining at
            // 0) leaves it be.
            if bus_l
                .iter()
                .chain(bus_r.iter())
                .any(|s| s.abs() > QUIET_LEVEL)
            {
                self.pass_revision = None;
            }
        }

        let mut fed = [false; RETURNS];
        for (track, pool) in self.tracks.iter_mut().enumerate() {
            let inst = self.slots[track].as_deref();
            let tails = self.tails.iter_mut().filter(|v| v.song && v.slot == track);
            // Automation, in place of the fader and the knobs: the line from the block's
            // start toward the next block's.
            let line = (self.song.as_ref().zip(ends)).map_or([Lines::NONE; 2], |(song, ends)| {
                ends.map(|(sample, tick)| song.automation(track, sample, tick))
            });
            let channel = &mut self.channels[track];
            let glide_len = self.glide_len;
            let octaves =
                (channel.brightness).block(line.map(|l| l.octaves), len as u32, glide_len);
            let lfos = inst.map_or(&[None; MAX_LFOS], |inst| &inst.voice.lfos);
            let read = LfoRead {
                song: self.song.as_deref().zip(ends),
                track,
                clock: clock.1,
                playing: self.playing,
                len,
                sample_rate: self.sample_rate,
                glide_len,
            };
            let moved = TrackLines {
                octaves,
                lfos: channel.lfo_lines(lfos, &line, &read),
            };
            let mut sounding = false;
            for voice in pool.iter_mut().chain(tails).filter(|v| !v.is_off()) {
                if !sounding {
                    bus_l.fill(0.0);
                    bus_r.fill(0.0);
                    sounding = true;
                }
                let block = (clock.0, clock.1, &mut self.tone_banks, &moved);
                voice.render(inst, block, bus_l, bus_r);
            }
            let channel = &mut self.channels[track];
            channel.begin(&line[0], self.glide_len);
            channel.automate(&line[0], &line[1], len as u32, self.sample_rate);
            if !sounding {
                if channel.is_silent() {
                    // Nothing to hear: its level and sends glide on, so its next note
                    // starts where they are.
                    channel.skip(&line[1], len as u32);
                    if self.tap == Some(Tap::Track(track)) {
                        // Silence, so the spectrum falls rather than holding its last.
                        send_tapped(&mut self.spectrum, std::iter::repeat_n(0.0, len));
                    }
                    continue;
                }
                // Its EQ rings on, or its compressor's gain reduction releases.
                bus_l.fill(0.0);
                bus_r.fill(0.0);
            }
            channel.rotary.process(bus_l, bus_r);
            channel.eq.process(bus_l, bus_r);
            if self.tap == Some(Tap::Track(track)) {
                let mid = bus_l.iter().zip(bus_r.iter()).map(|(l, r)| 0.5 * (l + r));
                send_tapped(&mut self.spectrum, mid);
            }
            channel.compressor.process(bus_l, bus_r);
            let reduction = channel.compressor.gain_reduction_db();
            self.reductions[track] = self.reductions[track].max(reduction);
            channel
                .level
                .apply(line.map(|l| l.gains), self.glide_len, bus_l, bus_r);
            let (buses, fed) = (&mut self.return_buses, &mut fed);
            let lines = [&line[0], &line[1]];
            let peaks =
                channel.mix_into(lines, self.glide_len, bus_l, bus_r, left, right, buses, fed);
            let held = &mut self.peaks[track];
            *held = [held[0].max(peaks[0]), held[1].max(peaks[1])];
        }

        let lanes = (self.song.as_ref().zip(ends)).map_or([BusEffects::NONE; 2], |(song, ends)| {
            ends.map(|(sample, tick)| song.bus_effects(sample, tick))
        });
        let buses = &mut self.return_buses;
        let block = (self.glide_len, &lanes, self.sample_rate);
        let peaks = run_returns(&mut self.returns, buses, fed, left, right, block);
        for (held, block) in self.return_peaks.iter_mut().zip(peaks) {
            *held = [held[0].max(block[0]), held[1].max(block[1])];
        }
    }

    /// Renders one block of a preview through its own mix into the preview mixer's `left`
    /// and `right`, as a track's notes go through theirs: its channel, then its returns
    /// and master. Its voices play through it to their end, even once a preview without a
    /// mix follows. Returns whether it did: once the mixer rests, with nothing coming into
    /// it, it is left out, its gains gliding on.
    fn preview_block(&mut self, len: usize) -> bool {
        let clock = (self.sample_rate, self.lfo_clock(len));
        let mixer = &mut self.preview_mixer;
        let (bus_l, bus_r) = (&mut self.bus_l[..len], &mut self.bus_r[..len]);
        let mut sounding = false;
        let inst = self.slots[PREVIEW_SLOT].as_deref();
        let voices = mixer.voices.iter_mut().chain(mixer.tails.iter_mut());
        for voice in voices.filter(|v| !v.is_off()) {
            if !sounding {
                bus_l.fill(0.0);
                bus_r.fill(0.0);
                sounding = true;
            }
            voice.render(
                inst,
                (clock.0, clock.1, &mut self.tone_banks, &TrackLines::NONE),
                bus_l,
                bus_r,
            );
        }
        // No automation: the level's lines stay at 1.
        let line = Lines::NONE;
        mixer.channel.begin(&line, self.glide_len);
        if !sounding && mixer.is_resting() {
            mixer.channel.skip(&line, len as u32);
            for ret in &mut mixer.returns {
                ret.gain.skip(len as u32);
            }
            mixer.master.gain.begin([1.0; 2], self.glide_len);
            mixer.master.gain.skip([1.0; 2], len as u32);
            return false;
        }
        let channel = &mut mixer.channel;
        let (left, right) = (&mut mixer.left[..len], &mut mixer.right[..len]);
        left.fill(0.0);
        right.fill(0.0);
        // The song's returns are done with their buses.
        for side in self.return_buses.iter_mut().flatten() {
            side.fill(0.0);
        }
        let mut fed = [false; RETURNS];
        if sounding || !channel.is_silent() {
            if !sounding {
                bus_l.fill(0.0);
                bus_r.fill(0.0);
            }
            channel.rotary.process(bus_l, bus_r);
            channel.eq.process(bus_l, bus_r);
            channel.compressor.process(bus_l, bus_r);
            channel
                .level
                .apply([line.gains; 2], self.glide_len, bus_l, bus_r);
            let buses = &mut self.return_buses;
            let lines = [&line; 2];
            channel.mix_into(
                lines,
                self.glide_len,
                bus_l,
                bus_r,
                left,
                right,
                buses,
                &mut fed,
            );
        } else {
            channel.skip(&line, len as u32);
        }
        let buses = &mut self.return_buses;
        let block = (self.glide_len, &[BusEffects::NONE; 2], self.sample_rate);
        run_returns(&mut mixer.returns, buses, fed, left, right, block);
        let silent = left.iter().chain(right.iter()).all(|&s| s == 0.0);
        mixer.quiet = if silent {
            mixer.quiet.saturating_add(len as u32)
        } else {
            0
        };
        mixer.master.process([1.0; 2], self.glide_len, left, right);
        true
    }

    /// Puts one block of the mix through the master: its EQ, compressor and gain, then
    /// the limiter.
    fn master_block(&mut self, len: usize) {
        let ends = self.automation_ends(len).zip(self.song.as_ref());
        let line = ends.map_or([1.0; 2], |(ends, song)| {
            ends.map(|(sample, tick)| song.master_gain(sample, tick))
        });
        let [start, end] = ends.map_or([BusEffects::NONE; 2], |(ends, song)| {
            ends.map(|(sample, tick)| song.bus_effects(sample, tick))
        });
        let (left, right) = (&mut self.left[..len], &mut self.right[..len]);
        let master = &mut self.master;
        master.automate(&start.master, &end.master, len as u32, self.sample_rate);
        master.process(line, self.glide_len, left, right);
        let compressor = master.compressor.gain_reduction_db();
        self.master_reduction = self.master_reduction.max(compressor);
        let limiter = master.limiter.gain_reduction_db();
        self.limiter_reduction = self.limiter_reduction.max(limiter);
        self.step_limiter = self.step_limiter.max(limiter);
    }

    /// The song starts playing from the playhead: the meter starts afresh, on a full play
    /// if it is at the song's start, or the loop's.
    fn meter_from_playhead(&mut self) {
        self.meter.restart();
        self.step_limiter = 0.0;
        let start = self.loop_range.map_or(0, |(start, _)| start);
        let full = self.playhead == start;
        self.begin_pass();
        self.send_metered(if full {
            Metered::Start
        } else {
            Metered::Broken
        });
    }

    /// A pass begins: at the revision playing, unless the song is changing or a change
    /// is still gliding in.
    fn begin_pass(&mut self) {
        let settled = self.settling == 0 && self.revision != UNSETTLED;
        self.pass_revision = settled.then_some(self.revision);
    }

    /// The song's sound changes: the pass under way didn't play all of one revision, the
    /// next mustn't begin before the change has glided in, and none is of a revision
    /// until the app says which.
    fn unsettle(&mut self) {
        self.revision = UNSETTLED;
        self.pass_revision = None;
        self.settling = self.glide_len;
    }

    /// The play under way reaches its end: it takes the limiter's reduction in the step
    /// under way, which no step will carry, and the next play starts without it.
    fn end_play(&mut self) {
        let limiter_db = std::mem::take(&mut self.step_limiter);
        let revision = self.pass_revision;
        self.send_metered(Metered::End {
            limiter_db,
            revision,
        });
    }

    /// Sends the [`Metered::Reset`] due, if one is and the queue has room; returns whether
    /// none is still due.
    fn send_reset(&mut self) -> bool {
        if let (true, Some(queue)) = (self.reset_owed, &mut self.metered) {
            if queue.push(Metered::Reset).is_err() {
                return false;
            }
            (self.reset_owed, self.meter_lost) = (false, false);
        }
        true
    }

    /// Sends `metered` to the UI, if it reads the loudness. Once something doesn't fit,
    /// the play under way ends broken.
    fn send_metered(&mut self, metered: Metered) {
        // Nothing goes ahead of a reset due: until it fits, what comes is dropped.
        if !self.send_reset() {
            return;
        }
        let Some(queue) = &mut self.metered else {
            return;
        };
        let metered = match metered {
            Metered::End { .. } if self.meter_lost => Metered::Broken,
            metered => metered,
        };
        self.meter_lost &= matches!(metered, Metered::Step { .. });
        self.meter_lost |= queue.push(metered).is_err();
    }

    fn apply_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::SetInstrument { slot, inst } => {
                    if slot != PREVIEW_SLOT {
                        self.unsettle();
                    }
                    let replaced = match self.slots.get_mut(slot) {
                        Some(entry) => entry.replace(inst),
                        None => Some(inst),
                    };
                    if let Some(old) = replaced {
                        self.retire(Retired::Instrument(old));
                    }
                }
                Command::SetSong(song) => {
                    self.unsettle();
                    self.set_song(song);
                }
                Command::RemoveTrack { track, song } => {
                    self.unsettle();
                    self.remove_track(track);
                    self.set_song(song);
                }
                Command::Retime(song) => {
                    self.unsettle();
                    let at = (self.song.as_ref())
                        .map(|old| old.tempo().rescale(self.playhead, song.tempo()));
                    self.set_song(song);
                    if let Some(at) = at
                        && at != self.playhead
                    {
                        self.seek(at);
                    }
                    // An edit, not playing on: a synced delay crossfades to the new tempo
                    // rather than gliding, even where the playhead's sample stayed.
                    self.followed_to = None;
                }
                Command::MoveTrack { from, to, song } => {
                    self.unsettle();
                    self.move_track(from, to);
                    self.set_song(song);
                }
                Command::SetLoop(range) => {
                    let range = range.filter(|(start, end)| start < end);
                    // Another loop: the pass under way isn't one of it, and what a pass
                    // plays is another revision's.
                    if range != self.loop_range {
                        if self.playing {
                            self.send_metered(Metered::Broken);
                        }
                        self.unsettle();
                    }
                    self.loop_range = range;
                }
                Command::SetStrip { track, strip } => {
                    self.unsettle();
                    if let Some(channel) = self.channels.get_mut(track) {
                        channel.set(&strip, self.glide_len);
                    }
                }
                Command::SetReturn { bus, params } => {
                    self.unsettle();
                    if let Some(entry) = self.new_returns.get_mut(bus) {
                        *entry = Some(params);
                    }
                }
                Command::SetMaster { params } => {
                    self.unsettle();
                    self.master.set(&params, self.glide_len);
                }
                Command::Play => {
                    // Plain playback: a count-in under way gives way to it.
                    self.count_in = None;
                    if self.loop_range.is_none() && self.past_song_end() {
                        self.playhead = 0;
                    }
                    if !self.playing {
                        self.meter_from_playhead();
                    }
                    self.playing = true;
                    self.seek_cursors();
                }
                Command::Stop => {
                    if self.playing {
                        self.send_metered(Metered::Broken);
                    }
                    self.playing = false;
                    self.release_song_notes();
                    self.end_takes(self.playhead);
                    self.recording = false;
                    self.count_in = None;
                }
                Command::Seek(at) => {
                    self.seek(at);
                    if self.playing {
                        self.meter_from_playhead();
                    }
                }
                Command::NoteOn { slot, key, vel } => self.audition_on(slot, key, vel, false),
                Command::NoteOff { key } => self.audition_off(key, false),
                Command::MidiTarget(track) => self.midi_target = track.min(MAX_TRACKS - 1),
                Command::Metronome(on) => self.metronome = on,
                Command::Record {
                    count_in: count_in_wanted,
                } => {
                    if self.playing {
                        self.recording = true;
                    } else {
                        // Where playing would take it, before this buffer's notes are
                        // stamped: the start, past the song's end without a loop, or the
                        // loop's start, at or past its end.
                        match self.loop_range {
                            None if self.past_song_end() => self.playhead = 0,
                            Some((start, end)) if self.playhead >= end => self.playhead = start,
                            _ => {}
                        }
                        match self.count_in_at_playhead() {
                            Some(count_in) if count_in_wanted => self.count_in = Some(count_in),
                            _ => self.start_recording(),
                        }
                    }
                }
                Command::Preview(phrase) => self.preview(phrase, None),
                Command::MixedPreview { phrase, mix } => {
                    self.preview(Some(phrase), Some(&mix));
                    self.retire(Retired::Mix(mix));
                }
                Command::ResetLoudness => {
                    self.reset_owed = true;
                    self.send_reset();
                }
                Command::Revision(revision) => {
                    if revision != self.revision {
                        self.revision = revision;
                        self.pass_revision = None;
                    }
                }
                Command::Tap(tap) => {
                    self.tap = tap;
                    // Release: what went to the queue before goes ahead of the count.
                    self.shared.taps_taken.fetch_add(1, Ordering::Release);
                }
            }
        }
    }

    /// Plays a MIDI keyboard's events: its notes as auditions on the target track, their
    /// note-offs held while the pedal is down.
    fn apply_midi(&mut self) {
        while let Ok(event) = self.midi.pop() {
            match event {
                MidiEvent::NoteOn { key, vel } => {
                    // A key struck again is held by the key, not the pedal.
                    self.pedal_keys &= !key_bit(key);
                    self.audition_on(self.midi_target, key, vel, true);
                }
                MidiEvent::NoteOff { key } if self.pedal => self.pedal_keys |= key_bit(key),
                MidiEvent::NoteOff { key } => self.audition_off(key, true),
                MidiEvent::Pedal(down) => {
                    self.pedal = down;
                    if !down {
                        let mut keys = std::mem::take(&mut self.pedal_keys);
                        while keys != 0 {
                            self.audition_off(keys.trailing_zeros() as u8, true);
                            keys &= keys - 1;
                        }
                    }
                }
            }
        }
    }

    /// Starts an audition note with the instrument in track slot `slot`, held by a MIDI
    /// keyboard (`midi`) or the app's inputs, choking its groups on the track; while
    /// recording, its take starts too, ending the key's last one. The preview slot plays
    /// only previews.
    fn audition_on(&mut self, slot: usize, key: u8, vel: f32, midi: bool) {
        if self.recording && vel > 0.0 {
            self.end_take(key, self.playhead);
            if let Some(take) = self.takes.get_mut(usize::from(key)) {
                *take = Some((vel, self.playhead));
            }
        }
        if let Some(inst) = self.slots[..MAX_TRACKS].get(slot).and_then(Option::as_ref)
            && let Some(voice) = start_note(
                &mut *self.audition,
                &mut *self.tails,
                inst,
                (slot, key, vel),
                midi,
                (&mut self.notes_started, None),
                self.sample_rate,
            )
        {
            voice.midi = midi;
            let (note, groups) = (voice.started, voice.choke_groups(inst));
            choke(
                &mut self.tracks[slot],
                &mut *self.audition,
                inst,
                (slot, note),
                groups,
            );
        }
    }

    /// Releases the held audition voices playing `key` that a MIDI keyboard (`midi`) or
    /// the app's inputs hold; the other's play on, and so do a preview's. A legato voice
    /// lets go of the key: if it was playing it, it goes back to the newest key still held,
    /// and with none it releases, unless a note starts at this very sample and joins it.
    /// The key's take ends once neither holds it.
    fn audition_off(&mut self, key: u8, midi: bool) {
        let held = |v: &Voice| v.key == key && v.slot != PREVIEW_SLOT && v.is_held();
        let ours = |v: &&mut Voice| v.slot != PREVIEW_SLOT && v.is_held() && v.midi == midi;
        for voice in self.audition.iter_mut().filter(ours) {
            let inst = self.slots.get(voice.slot).and_then(Option::as_deref);
            match inst {
                Some(inst) if inst.voice.legato => {
                    if !voice.let_go_of(key) {
                        continue;
                    }
                    match voice.newest_held() {
                        None => voice.let_go_now(),
                        Some((back, vel)) if back != voice.key => {
                            match playable(inst, back, vel, self.sample_rate) {
                                Some((vel, choice)) => {
                                    voice.join((back, vel), inst, choice, self.sample_rate);
                                }
                                None => voice.release(Some(inst)),
                            }
                        }
                        Some(_) => {}
                    }
                }
                _ if voice.key == key => voice.release(inst),
                _ => {}
            }
        }
        if !self.audition.iter().any(held) {
            self.end_take(key, self.playhead);
        }
    }

    /// Stops the preview playing, releasing its notes, and plays `phrase` from its start,
    /// if there is one: through `mix`, or else at the centre.
    fn preview(&mut self, phrase: Option<Arc<[Event]>>, mix: Option<&PreviewMix>) {
        let inst = self.slots[PREVIEW_SLOT].as_deref();
        let audition = self.audition.iter_mut().filter(|v| v.slot == PREVIEW_SLOT);
        for voice in audition.chain(self.preview_mixer.voices.iter_mut()) {
            voice.release(inst);
        }
        if phrase.is_some() {
            match mix {
                Some(mix) => self.preview_mixer.set(mix, self.glide_len),
                None => self.preview_mixer.on = false,
            }
        }
        if let Some(old) = std::mem::replace(&mut self.phrase, phrase) {
            self.retire(Retired::Phrase(old));
        }
        self.phrase_cursor = 0;
        self.phrase_at = 0;
        self.phrase_notes = 0;
    }

    /// Whether the preview has notes still to start.
    fn phrase_left(&self) -> bool {
        (self.phrase.as_deref()).is_some_and(|phrase| self.phrase_cursor < phrase.len())
    }

    /// Starts every note of the preview due now, with the instrument in the preview slot,
    /// each letting go of its key after its hold and choking its groups among the
    /// preview's notes: on the audition voices or, through a mix of its own, on the
    /// mixer's, as its export plays them on a track's.
    fn start_due_preview_notes(&mut self) {
        let Some(phrase) = &self.phrase else {
            return;
        };
        while let Some(event) = phrase.get(self.phrase_cursor)
            && event.at <= self.phrase_at
        {
            self.phrase_cursor += 1;
            let Some(inst) = &self.slots[PREVIEW_SLOT] else {
                continue;
            };
            // A mixed preview plays as its export: on track 0 of an engine of its own.
            let mixer = &mut self.preview_mixer;
            let (pool, tails, seed): (&mut [Voice], &mut [Voice], _) = if mixer.on {
                let seed = Some((0, &mut self.phrase_notes));
                (&mut *mixer.voices, &mut *mixer.tails, seed)
            } else {
                (&mut *self.audition, &mut *self.tails, None)
            };
            if let Some(voice) = start_note(
                pool,
                tails,
                inst,
                (PREVIEW_SLOT, event.key, event.vel),
                false,
                (&mut self.notes_started, seed),
                self.sample_rate,
            ) {
                voice.let_go_after(event.hold);
                let (note, groups) = (voice.started, voice.choke_groups(inst));
                choke(&mut [], pool, inst, (PREVIEW_SLOT, note), groups);
            }
        }
    }

    /// Moves the preview on by a rendered block of `len` frames; its notes count down
    /// their hold.
    fn advance_preview(&mut self, len: u64) {
        if self.phrase.is_none() {
            return;
        }
        self.phrase_at = self.phrase_at.saturating_add(len);
        let inst = self.slots[PREVIEW_SLOT].as_deref();
        let audition = self.audition.iter_mut().filter(|v| v.slot == PREVIEW_SLOT);
        for voice in audition.chain(self.preview_mixer.voices.iter_mut()) {
            voice.count_down(len, inst);
        }
    }

    /// Starts every song note due at the playhead, each choking its groups on its track.
    fn start_due_notes(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        for (track, cursor) in self.cursors.iter_mut().enumerate() {
            let events = song.events(track);
            // Cursors never point before the playhead; `<=` keeps that so even if not.
            while let Some(event) = events.get(*cursor)
                && event.at <= self.playhead
            {
                *cursor += 1;
                let Some(inst) = &self.slots[track] else {
                    continue;
                };
                if self.voiced.is_some_and(|voiced| voiced != track) {
                    // Counted as `start_note` would, without a voice.
                    if playable(inst, event.key, event.vel, self.sample_rate).is_some() {
                        self.notes_started += 1;
                    }
                    continue;
                }
                if let Some(voice) = start_note(
                    &mut self.tracks[track],
                    &mut *self.tails,
                    inst,
                    (track, event.key, event.vel),
                    false,
                    (&mut self.notes_started, None),
                    self.sample_rate,
                ) {
                    voice.hold_for(event.hold);
                    let (note, groups) = (voice.started, voice.choke_groups(inst));
                    choke(
                        &mut self.tracks[track],
                        &mut *self.audition,
                        inst,
                        (track, note),
                        groups,
                    );
                }
            }
        }
    }

    /// The next block's length: at most `remaining` and [`BLOCK_LEN`] frames, ending at the
    /// preview's next note-on and, while playing, at the next song note-on, tempo change or
    /// automation knot, the loop end or, without a loop, the song's end.
    fn block_len(&self, remaining: usize) -> usize {
        let mut len = remaining.min(BLOCK_LEN) as u64;
        if let Some(event) = (self.phrase.as_deref()).and_then(|p| p.get(self.phrase_cursor)) {
            len = len.min(event.at - self.phrase_at);
        }
        if !self.playing {
            return len as usize;
        }
        if let Some(song) = &self.song {
            for (track, &cursor) in self.cursors.iter().enumerate() {
                if let Some(event) = song.events(track).get(cursor) {
                    len = len.min(event.at - self.playhead);
                }
            }
            let next = [
                song.tempo().next_change(self.playhead),
                song.next_knot(self.playhead),
            ];
            for at in next.into_iter().flatten() {
                len = len.min(at - self.playhead);
            }
        }
        if let Some((_, end)) = self.loop_range
            && self.playhead < end
        {
            len = len.min(end - self.playhead);
        }
        if self.loop_range.is_none()
            && let Some(song) = &self.song
            && self.playhead < song.end()
        {
            len = len.min(song.end() - self.playhead);
        }
        len as usize
    }

    /// Moves the playhead on by a rendered block of `len` frames; song notes count down
    /// their hold.
    fn advance(&mut self, len: u64) {
        // Saturating: a seek can put the playhead anywhere, the end of time included.
        self.playhead = self.playhead.saturating_add(len);
        for (pool, inst) in self.tracks.iter_mut().zip(&self.slots) {
            for voice in pool {
                voice.count_down(len, inst.as_deref());
            }
        }
    }

    /// At or past the loop end (played up to it, sought onto or past it, or the loop
    /// moved behind it), every song note is released and the playhead jumps to the loop
    /// start.
    fn wrap_at_loop_end(&mut self) {
        if let Some((start, end)) = self.loop_range
            && self.playhead >= end
        {
            // A note held over the loop's end is recorded up to it.
            self.end_takes(end.min(self.playhead));
            self.release_song_notes();
            self.playhead = start;
            self.seek_cursors();
            // The pass under way ends and the next begins; the meter's step under way
            // goes with neither.
            self.end_play();
            self.meter.cut();
            self.begin_pass();
            self.send_metered(Metered::Start);
        }
    }

    /// Without a loop, playing stops at the song's end: its notes are released, and the
    /// playhead stays there. Recording goes on past it.
    fn stop_at_song_end(&mut self) {
        if self.loop_range.is_none() && self.past_song_end() && !self.recording {
            self.playing = false;
            self.release_song_notes();
            self.end_play();
        }
    }

    /// Plays the song from the playhead, recording.
    fn start_recording(&mut self) {
        self.recording = true;
        if !self.playing {
            self.meter_from_playhead();
        }
        self.playing = true;
        self.seek_cursors();
    }

    /// Ends key `key`'s take at sample `end`, returning the note played; the UI empties
    /// the queue every frame, so a full one drops it.
    fn end_take(&mut self, key: u8, end: u64) {
        if let Some((vel, start)) = self.takes.get_mut(usize::from(key)).and_then(Option::take) {
            let _ = self.played.push(Played {
                key,
                vel,
                start,
                end: end.max(start),
            });
        }
    }

    /// Ends every take at sample `end`.
    fn end_takes(&mut self, end: u64) {
        for key in 0..=127 {
            self.end_take(key, end);
        }
    }

    /// A count-in from the playhead: a bar of the time signature there, at the tempo there,
    /// fixed now, so an edit while it counts changes neither; none for a bar of no samples.
    fn count_in_at_playhead(&self) -> Option<CountIn> {
        let song = self.song.as_ref()?;
        let (tempo, signature) = (song.tempo(), song.signature_at(self.playhead).signature);
        let len = tempo.length_at(signature.bar(), self.playhead).round() as u64;
        (len > 0).then(|| CountIn {
            into: 0,
            len,
            beat: tempo.length_at(signature.beat(), self.playhead),
            beats: signature.beats,
        })
    }

    /// Adds the metronome's clicks to the block of `len` frames: through a count-in, in the
    /// time signature and at the tempo at the playhead, and on every beat while the
    /// metronome is on and the song plays, through the song's time signatures and tempo.
    fn add_clicks(&mut self, len: usize) {
        let Some(song) = &self.song else {
            return;
        };
        if self.count_in.is_none() && !(self.metronome && self.playing) {
            return;
        }
        let tempo = song.tempo();
        let click_len = f64::from(CLICK_SECONDS * self.sample_rate);
        for (i, (left, right)) in self.left[..len]
            .iter_mut()
            .zip(&mut self.right[..len])
            .enumerate()
        {
            // How far into its beat the sample is, which beat of its bar's signature that
            // is counting from the bar's change, and how many beats that signature has.
            let (into_beat, n, beats) = match self.count_in {
                Some(c) => {
                    let at = (c.into + i as u64) as f64;
                    let n = (at / c.beat).floor();
                    (at - n * c.beat, n, c.beats)
                }
                None => {
                    let at = self.playhead + i as u64;
                    let change = song.signature_at(at);
                    let (from, beat) = (f64::from(change.tick), f64::from(change.signature.beat()));
                    let n = ((tempo.tick(at) - from).max(0.0) / beat).floor();
                    let into = at as f64 - tempo.exact_sample(from + n * beat);
                    (into, n, change.signature.beats)
                }
            };
            // A signature change counts from its bar's rounded sample, which can come a
            // fraction before its first beat's unrounded one: that beat hasn't begun.
            if !(0.0..click_len).contains(&into_beat) {
                continue;
            }
            let hz = if n % f64::from(beats) == 0.0 {
                ACCENT_HZ
            } else {
                CLICK_HZ
            };
            let t = into_beat as f32 / self.sample_rate;
            let click = CLICK_LEVEL * (TAU * hz * t).sin() * (-t / CLICK_DECAY_SECONDS).exp();
            *left += click * FRAC_1_SQRT_2;
            *right += click * FRAC_1_SQRT_2;
        }
    }

    /// A delay time set as a note value follows the tempo at the playhead, and a return set
    /// in this buffer is timed at it. Under a ramp while playing on from the last block, a
    /// delay glides through the block of `len` frames to the tempo at its end; after a
    /// seek, a loop's wrap, a new song that moved the playhead or a retimed song, it
    /// crossfades.
    fn follow_tempo(&mut self, len: usize) {
        let on = self.followed_to == Some(self.playhead);
        let len = if self.playing { len as u64 } else { 0 };
        self.followed_to = Some(self.playhead.saturating_add(len));
        let (bpm, ramp) = (self.song.as_ref()).map_or((self.bpm, false), |song| {
            let tempo = song.tempo();
            let ramp = self.playing && on && tempo.ramps(self.playhead);
            let at = if ramp {
                self.playhead + len
            } else {
                self.playhead
            };
            (tempo.bpm(at), ramp)
        });
        for (ret, params) in self.returns.iter_mut().zip(&mut self.new_returns) {
            match params.take() {
                Some(params) => {
                    ret.set(&params.at_tempo(bpm, self.sample_rate), self.glide_len);
                }
                None if bpm != self.bpm => ret.set_tempo(bpm, self.sample_rate, ramp),
                None => {}
            }
        }
        self.bpm = bpm;
    }

    /// Where LFOs that follow the beat are at the block of `len` frames about to render:
    /// the song's position while it plays, otherwise the engine's own clock.
    fn lfo_clock(&self, len: usize) -> LfoClock {
        match &self.song {
            Some(song) if self.playing => {
                let tempo = song.tempo();
                let seconds = self.playhead as f64 / f64::from(self.sample_rate);
                let quarters = |at| tempo.tick(at) / f64::from(PPQ);
                let start = quarters(self.playhead);
                // Under a ramp, the block's mean tempo, so it ends on the song's position.
                let bpm = if tempo.ramps(self.playhead) && len > 0 {
                    let block = len as f64 / f64::from(self.sample_rate);
                    60.0 * (quarters(self.playhead + len as u64) - start) / block
                } else {
                    self.bpm
                };
                LfoClock {
                    seconds,
                    quarters: start,
                    bpm,
                }
            }
            _ => LfoClock {
                bpm: self.bpm,
                ..self.free_clock
            },
        }
    }

    /// Where automation is read for a block of `len` samples: its start and the next
    /// block's (the playhead's while stopped), and their ticks; `None` without a song.
    fn automation_ends(&self, len: usize) -> Option<[(u64, f64); 2]> {
        let next = self.playhead.saturating_add(len as u64);
        let end = if self.playing { next } else { self.playhead };
        (self.song.as_ref()).map(|song| {
            let tempo = song.tempo();
            [
                (self.playhead, tempo.tick(self.playhead)),
                (end, tempo.tick(end)),
            ]
        })
    }

    /// Whether the playhead is at or past the song's end.
    fn past_song_end(&self) -> bool {
        self.song
            .as_ref()
            .is_some_and(|song| self.playhead >= song.end())
    }

    /// Swaps in `song`: notes already sounding play on, and the cursors find their place.
    fn set_song(&mut self, song: Arc<CompiledSong>) {
        if let Some(old) = self.song.replace(song) {
            self.retire(Retired::Song(old));
        }
        self.seek_cursors();
    }

    /// Moves the playhead to `at`, releasing the song's notes and ending the takes.
    fn seek(&mut self, at: u64) {
        self.end_takes(self.playhead);
        self.playhead = at;
        self.release_song_notes();
        self.seek_cursors();
    }

    /// Moves the tracks after `track` down one slot, sounding notes, instruments and
    /// channels included, and releases the notes of `track`, which ends up in the last
    /// track slot, its effects' tails ringing on there at the level it had: the song after
    /// it has no track there, whose automation would take the level elsewhere. The preview
    /// slot stays as it is.
    fn remove_track(&mut self, track: usize) {
        let last = MAX_TRACKS - 1;
        if track > last {
            return;
        }
        self.tracks[track..].rotate_left(1);
        self.slots[track..MAX_TRACKS].rotate_left(1);
        self.channels[track..].rotate_left(1);
        self.channels[last].freeze(self.glide_len);
        // Voices name the slot of their instrument.
        for (slot, pool) in self.tracks.iter_mut().enumerate().skip(track) {
            for voice in pool {
                voice.slot = slot;
            }
        }
        let moved = |slot: usize| match slot {
            s if s == track => last,
            s if s > track && s <= last => s - 1,
            s => s,
        };
        for voice in self.audition.iter_mut().chain(self.tails.iter_mut()) {
            voice.slot = moved(voice.slot);
        }
        self.midi_target = moved(self.midi_target);
        self.tap = self.tap.and_then(|tap| tap.removed(track));
        let inst = self.slots[last].as_deref();
        for voice in &mut self.tracks[last] {
            voice.release(inst);
        }
    }

    /// Moves track `from` to place `to`, the tracks between shifting a place, sounding
    /// notes, instruments and channels included.
    fn move_track(&mut self, from: usize, to: usize) {
        if from >= MAX_TRACKS || to >= MAX_TRACKS || from == to {
            return;
        }
        if from < to {
            self.tracks[from..=to].rotate_left(1);
            self.slots[from..=to].rotate_left(1);
            self.channels[from..=to].rotate_left(1);
        } else {
            self.tracks[to..=from].rotate_right(1);
            self.slots[to..=from].rotate_right(1);
            self.channels[to..=from].rotate_right(1);
        }
        // Voices name the slot of their instrument.
        for (slot, pool) in self.tracks.iter_mut().enumerate() {
            for voice in pool {
                voice.slot = slot;
            }
        }
        for voice in self.audition.iter_mut().chain(self.tails.iter_mut()) {
            voice.slot = moved_place(from, to, voice.slot);
        }
        self.midi_target = moved_place(from, to, self.midi_target);
        self.tap = self.tap.map(|tap| tap.moved(from, to));
    }

    /// Points each track's cursor at its first event at or after the playhead. The delay
    /// is timed to the tempo there once the buffer's commands are all in
    /// ([`Engine::follow_tempo`]), not by each song or seek on the way.
    fn seek_cursors(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        for (track, cursor) in self.cursors.iter_mut().enumerate() {
            *cursor = song.events(track).partition_point(|e| e.at < self.playhead);
        }
    }

    fn release_song_notes(&mut self) {
        for (pool, inst) in self.tracks.iter_mut().zip(&self.slots) {
            for voice in pool {
                voice.release(inst.as_deref());
            }
        }
    }

    fn retire(&mut self, item: Retired) {
        if let Err(PushError::Full(item)) = self.retired.push(item) {
            // Unreachable while the UI drains the queue before each push (see
            // RETIRED_CAPACITY). Leaking beats freeing memory on the audio thread.
            std::mem::forget(item);
        }
    }
}

/// Key `key`'s bit in a set of keys; none for a key past MIDI's 127.
fn key_bit(key: u8) -> u128 {
    1_u128.checked_shl(u32::from(key)).unwrap_or(0)
}

/// The note on `key` at `vel` with `inst`, if it can sound: with its velocity clamped to
/// 0..=1 and the zones it plays. Its key must exist, its velocity be above zero and in a
/// zone, and the frequency a chosen zone plays it at have a table level below half the
/// sample rate.
fn playable(
    inst: &BakedInstrument,
    key: u8,
    vel: f32,
    sample_rate: f32,
) -> Option<(f32, ZoneChoice)> {
    let audible = vel.is_finite() && vel > 0.0;
    if key > 127 || !audible {
        return None;
    }
    let vel = vel.clamp(0.0, 1.0);
    let choice = inst.choose(key, vel)?;
    let sounds = choice.zones().iter().any(|&(zone, _)| {
        inst.zones()
            .get(zone)
            .is_some_and(|zone| level_for(zone.freq(key) as f32, sample_rate).is_some())
    });
    sounds.then_some((vel, choice))
}

/// Starts a note on a voice of `pool`, taking a free one or stealing, and counts it in
/// `notes_started`; returns the voice. Its noise and variation are seeded from its slot
/// and that count, or else from `seed`'s slot and count, which it counts in too. A
/// stolen voice fades out in `tails`. A note that
/// cannot sound takes no voice from one that does (see [`playable`]). With a legato
/// instrument, a note joins the newest voice on its slot whose key is down or was let go
/// at this very sample, from a MIDI keyboard (`midi`) or not, rather than starting afresh;
/// on that voice's own key it starts afresh, so a repeated note is heard, and the voice
/// lets go.
fn start_note<'a>(
    pool: &'a mut [Voice],
    tails: &mut [Voice],
    inst: &BakedInstrument,
    (slot, key, vel): (usize, u8, f32),
    midi: bool,
    (notes_started, seed): (&mut u64, Option<(usize, &mut u64)>),
    sample_rate: f32,
) -> Option<&'a mut Voice> {
    let (vel, choice) = playable(inst, key, vel, sample_rate)?;
    *notes_started += 1;
    let seed = match seed {
        Some((seed_slot, count)) => {
            *count += 1;
            (seed_slot, *count)
        }
        None => (slot, *notes_started),
    };
    if inst.voice.legato
        && let Some(i) = (0..pool.len())
            .filter(|&i| pool[i].can_join(slot, midi))
            .max_by_key(|&i| pool[i].started)
    {
        if pool[i].key == key {
            pool[i].release(Some(inst));
        } else {
            let voice = &mut pool[i];
            voice.join((key, vel), inst, choice, sample_rate);
            return Some(voice);
        }
    }
    let index = match pool.iter().position(Voice::is_off) {
        Some(free) => free,
        None => {
            let stolen = voice_to_steal(pool);
            fade_out_in(tails, &pool[stolen]);
            stolen
        }
    };
    let voice = &mut pool[index];
    voice.start((slot, key, vel), *notes_started, seed, inst, choice);
    Some(voice)
}

/// Chokes for note `note` just started on `slot` (MVP design §4.1): every other voice on
/// the slot, among its track's song notes in `track` and the auditions, that plays a zone
/// in one of `groups` fades out over 5 ms, as a stolen voice does, and is freed.
fn choke(
    track: &mut [Voice],
    audition: &mut [Voice],
    inst: &BakedInstrument,
    (slot, note): (usize, u64),
    groups: [Option<u8>; 2],
) {
    if groups == [None; 2] {
        return;
    }
    let auditions = audition.iter_mut().filter(|v| v.slot == slot);
    for voice in track.iter_mut().chain(auditions) {
        if !voice.is_off() && voice.started != note && voice.in_choke_groups(inst, groups) {
            voice.fade_out();
        }
    }
}

/// Adds the stereo bus `bus_l`, `bus_r` to `left` and `right` at fixed `(gain_l, gain_r)`.
fn add_at(
    (gain_l, gain_r): (f32, f32),
    bus_l: &[f32],
    bus_r: &[f32],
    left: &mut [f32],
    right: &mut [f32],
) {
    let bus = bus_l.iter().zip(bus_r);
    for ((&bl, &br), (l, r)) in bus.zip(left.iter_mut().zip(right.iter_mut())) {
        *l += gain_l * bl;
        *r += gain_r * br;
    }
}

/// A track's channel (MVP design §4.3): its rotary speaker, EQ and compressor, then its
/// level and post-fader sends, each its strip's gains times its automation's, gliding to
/// new values ([`Level`]).
#[derive(Clone, Debug)]
struct Channel {
    rotary: Rotary,
    eq: Eq,
    compressor: Compressor,
    level: Level<2>,
    sends: [Level<1>; RETURNS],
    brightness: Offset,
    /// Each LFO's depth and rate while a line sets them, as places along their knobs'
    /// travel: the depth gliding over jumps, the rate not (its phase runs on).
    depths: [Follow; MAX_LFOS],
    rates: [Follow; MAX_LFOS],
    /// Where each LFO following the beat is, while its rate follows a line.
    beats: [BeatPhase; MAX_LFOS],
    /// Its effects' lanes, block by block.
    lanes: EffectLanes<{ EffectParam::TRACK }>,
    /// The strip it was last set to: its effects' settings without the lanes.
    base: Strip,
    /// Whether it has had no strip yet: the first one takes effect at once.
    fresh: bool,
}

impl Channel {
    /// A channel at `sample_rate` with its effects off, at the centre at 0 dB.
    fn new(sample_rate: f32) -> Self {
        let strip = Strip::new(CENTRE.0, CENTRE.1, sample_rate);
        Self {
            rotary: Rotary::new(sample_rate, strip.rotary),
            eq: Eq::new(sample_rate, strip.eq),
            compressor: Compressor::new(sample_rate, strip.compressor),
            level: Level::new([strip.gain_l, strip.gain_r]),
            sends: [Level::new([0.0]); RETURNS],
            brightness: Offset::NEW,
            depths: [Follow::NEW; MAX_LFOS],
            rates: [Follow::NEW; MAX_LFOS],
            beats: [BeatPhase::NEW; MAX_LFOS],
            lanes: EffectLanes::NEW,
            base: strip,
            fresh: true,
        }
    }

    /// Glides and fades to `strip` over `glide_len` samples; the first strip takes effect
    /// at once.
    fn set(&mut self, strip: &Strip, glide_len: u32) {
        let gains = [strip.gain_l, strip.gain_r];
        self.level.set_strip(gains, glide_len, self.fresh);
        for (send, &gain) in self.sends.iter_mut().zip(&strip.sends) {
            send.set_strip([gain], glide_len, self.fresh);
        }
        self.brightness.thaw(glide_len);
        for follow in self.depths.iter_mut().chain(&mut self.rates) {
            follow.thaw(glide_len);
        }
        self.base = *strip;
        self.rotary.set(strip.rotary);
        self.eq.set(strip.eq);
        self.compressor.set(strip.compressor);
        if self.fresh {
            self.rotary.reset();
            self.eq.reset();
            self.compressor.reset();
            self.fresh = false;
        }
    }

    /// Whether silence through it would come out silent and leave its effects as they
    /// are.
    fn is_silent(&self) -> bool {
        self.rotary.is_silent() && self.eq.is_silent() && self.compressor.is_silent()
    }

    /// Whether its gains let anything through: not muted or silenced by another's solo.
    fn is_heard(&self) -> bool {
        self.level.is_heard()
    }

    /// Starts a block whose automation's lines start at `start` ([`Level::begin`]).
    fn begin(&mut self, start: &Lines, glide_len: u32) {
        self.level.begin(start.gains, glide_len);
        for (send, &gain) in self.sends.iter_mut().zip(&start.sends) {
            send.begin([gain], glide_len);
        }
    }

    /// Moves its effects along their lanes through a block of `samples` samples whose
    /// lines run from `start` to `end` ([`EffectLanes`]): the EQ's and the compressor's
    /// coefficients worked out again at the block's end from the strip's settings with the
    /// lanes' values, and the rotary speaker turning toward its lane's speed.
    fn automate(&mut self, start: &Lines, end: &Lines, samples: u32, sample_rate: f32) {
        let (s, e) = (&start.effects, &end.effects);
        let value = |p: EffectParam| e[p.index()].map(|v| p.from_line(v));
        let (base, lanes) = (&self.base, &self.lanes);
        let step = lanes.step(EQ_LANES, s, e);
        follow_eq(
            &mut self.eq,
            step,
            base.eq,
            base.settings.eq,
            value,
            samples,
            sample_rate,
        );
        let step = lanes.step(COMPRESSOR_LANES, s, e);
        let settings = base.settings.compressor;
        follow_compressor(
            &mut self.compressor,
            step,
            base.compressor,
            settings,
            value,
            samples,
            sample_rate,
        );
        let rotary = EffectParam::RotarySpeed.index();
        let speed = e[rotary].or(s[rotary]);
        match lanes.step(rotary..rotary + 1, s, e) {
            LaneStep::Still => {}
            LaneStep::Release => self.rotary.follow(None),
            LaneStep::Take => self.rotary.take(speed.unwrap_or(0.0)),
            _ => self.rotary.follow(speed),
        }
        self.lanes.finish(e);
    }

    /// Moves its level and sends on `samples` samples, over which its automation's lines
    /// end at `end`, and its rotary speaker turns on.
    fn skip(&mut self, end: &Lines, samples: u32) {
        self.rotary.skip(samples);
        self.level.skip(end.gains, samples);
        for (send, &gain) in self.sends.iter_mut().zip(&end.sends) {
            send.skip([gain], samples);
        }
    }

    /// What the track's lanes do to its instrument's `lfos` over the block `read` reads,
    /// their lines running from `line[0]` toward `line[1]` (T25.6): a rate line's rate in
    /// Hz; for an LFO following the beat, its position, the song's where the playhead has
    /// jumped and its own run on by the line's rate where it hasn't, so a changing rate
    /// never steps the phase; and what a depth line adds to the depth, gliding over jumps.
    fn lfo_lines(
        &mut self,
        lfos: &[Option<Lfo>; MAX_LFOS],
        line: &[Lines; 2],
        read: &LfoRead<'_>,
    ) -> LfoLines {
        let mut out = LfoLines::NONE;
        let len = read.len as u32;
        for (n, lfo) in lfos.iter().enumerate() {
            let Some(lfo) = lfo else {
                self.beats[n].at = None;
                continue;
            };
            // The depth, as a place, so a new target or knob leaves it where the line has
            // it: the line's where it has one, the knob's where it hasn't, gliding between
            // the two as a lane comes or goes; without a line, and settled, the knob's own.
            let knob = lfo::depth_place(lfo.depth, lfo.target);
            let lines = line.map(|l| l.lfo_depths[n]);
            let depth = &mut self.depths[n];
            let lined = lines.iter().any(Option::is_some);
            out.depth[n] = if lined || depth.is_moving() || depth.lined {
                let places = lines.map(|p| p.unwrap_or(knob));
                let places = depth.block(places, len, read.glide_len);
                depth.lined = lined;
                Some(places.map(|p| lfo::depth_at(p, lfo.target)))
            } else {
                depth.settle(knob);
                None
            };
            // The rate: the line's, or where a removed track's left it; without either,
            // the knob's, with nothing to add.
            let rate = &mut self.rates[n];
            let places = match (line[0].lfo_rates[n], line[1].lfo_rates[n]) {
                _ if rate.frozen => rate.block([0.0; 2], len, 0),
                (Some(from), Some(to)) => {
                    rate.lined = true;
                    rate.block([from, to], len, 0)
                }
                _ => {
                    rate.settle(lfo::rate_place(lfo.rate));
                    self.beats[n].at = None;
                    continue;
                }
            };
            out.hz[n] = Some(places.map(|p| lfo::rate_at(p, lfo.rate).hz(read.clock.bpm)));
            if lfo.sync == LfoSync::Beat {
                let hz = matches!(lfo.rate, LfoRate::Hz(_));
                out.cycles[n] = Some(self.beats[n].block(hz, places, read, n));
            }
        }
        out
    }

    /// Holds its level and sends where they are, for a channel whose track is gone
    /// ([`Level::freeze`]).
    fn freeze(&mut self, glide_len: u32) {
        self.brightness.freeze(glide_len);
        for follow in self.depths.iter_mut().chain(&mut self.rates) {
            follow.freeze(glide_len);
        }
        self.lanes.freeze();
        self.level.freeze(glide_len);
        for send in &mut self.sends {
            send.freeze(glide_len);
        }
    }

    /// Adds the stereo bus `bus_l`, `bus_r`, already through its level, to `left` and
    /// `right`, then through each send that isn't silent into its return's bus in
    /// `returns`, marking it `fed`; the sends following their lines, from `line[0]` toward
    /// `line[1]`, and gliding, a sample at a time. Returns the block's left and right
    /// peaks.
    #[allow(clippy::too_many_arguments)]
    fn mix_into(
        &mut self,
        line: [&Lines; 2],
        glide_len: u32,
        bus_l: &[f32],
        bus_r: &[f32],
        left: &mut [f32],
        right: &mut [f32],
        returns: &mut [[[f32; BLOCK_LEN]; 2]; RETURNS],
        fed: &mut [bool; RETURNS],
    ) -> [f32; 2] {
        let [mut peak_l, mut peak_r] = [0.0_f32; 2];
        let bus = bus_l.iter().zip(bus_r.iter());
        for ((&bl, &br), (l, r)) in bus.zip(left.iter_mut().zip(right.iter_mut())) {
            *l += bl;
            *r += br;
            peak_l = peak_l.max(bl.abs());
            peak_r = peak_r.max(br.abs());
        }
        let len = bus_l.len() as u32;
        let step = 1.0 / len as f32;
        let sends = self.sends.iter_mut().zip(returns).zip(fed).enumerate();
        for (bus, ((send, [ret_l, ret_r]), fed)) in sends {
            let ends = line.map(|l| [l.sends[bus]]);
            if send.is_still(ends[0], ends[1]) && send.strip[0] * ends[0][0] == 0.0 {
                send.skip(ends[1], len);
                continue;
            }
            *fed = true;
            let bus = bus_l.iter().zip(bus_r.iter());
            for (i, ((&bl, &br), (l, r))) in
                bus.zip(ret_l.iter_mut().zip(ret_r.iter_mut())).enumerate()
            {
                let [gain] = send.at(i, ends, step, glide_len);
                *l += gain * bl;
                *r += gain * br;
            }
            send.skip(ends[1], len);
        }
        [peak_l, peak_r]
    }
}

/// Runs each of `returns` that was `fed`, or still rings, on its bus in `buses`, adding
/// what comes back at its level to `left` and `right`; one that wasn't is skipped, its
/// level gliding on, and so is one at no level ([`Return::is_resting`]). Each then
/// settles ([`Return::settle`]), taking the settings waiting once its level has faded out
/// over `glide_len`. First each follows its effect's lanes in `lanes`, at the block's
/// start and end, at `sample_rate` ([`Return::automate`]). Returns each one's left and
/// right peaks in the block.
fn run_returns(
    returns: &mut [Return; RETURNS],
    buses: &mut [[[f32; BLOCK_LEN]; 2]; RETURNS],
    fed: [bool; RETURNS],
    left: &mut [f32],
    right: &mut [f32],
    (glide_len, lanes, sample_rate): (u32, &[BusEffects; 2], f32),
) -> [[f32; 2]; RETURNS] {
    let len = left.len();
    let mut peaks = [[0.0_f32; 2]; RETURNS];
    let returns = returns.iter_mut().zip(buses).enumerate();
    for ((n, (ret, [ret_l, ret_r])), (fed, [peak_l, peak_r])) in
        returns.zip(fed.into_iter().zip(&mut peaks))
    {
        let [start, end] = lanes.map(|l| l.returns[n]);
        ret.automate(&start, &end, len as u32, sample_rate);
        if (!fed && ret.is_silent()) || ret.is_resting() {
            ret.gain.skip(len as u32);
            ret.input.skip(len as u32);
            ret.settle(glide_len);
            continue;
        }
        let (ret_l, ret_r) = (&mut ret_l[..len], &mut ret_r[..len]);
        ret.take_input(ret_l, ret_r);
        ret.process(ret_l, ret_r);
        let wet = ret_l.iter().zip(ret_r.iter());
        for ((&wl, &wr), (l, r)) in wet.zip(left.iter_mut().zip(right.iter_mut())) {
            let gain = ret.gain.next_sample();
            let (wl, wr) = (gain * wl, gain * wr);
            *peak_l = peak_l.max(wl.abs());
            *peak_r = peak_r.max(wr.abs());
            *l += wl;
            *r += wr;
        }
        ret.settle(glide_len);
    }
    peaks
}

/// A return (MVP design §4.3): its effect, and the gain it comes back at. It holds both
/// effects, each with its memory for the longest settings, so it can become either
/// without allocating on the audio thread; the one it doesn't play is left alone. The
/// reverb, with its coefficients for eight lines, is boxed to keep the return small.
#[derive(Clone, Debug)]
struct Return {
    reverb: Box<Reverb>,
    delay: Delay,
    /// Whether it plays the delay, not the reverb.
    is_delay: bool,
    /// Which return of the song it plays.
    id: ReturnId,
    gain: Glide,
    /// Whether it has had no settings for its effect yet: the first take effect at once.
    fresh: bool,
    /// Settings for another return, waiting while this one's level fades out.
    pending: Option<ReturnParams>,
    /// Its effect's lanes, block by block, and each effect's settings as last given, which
    /// a setting no lane moves keeps.
    lanes: EffectLanes<{ EffectParam::COUNT - EffectParam::TRACK }>,
    reverb_base: ReverbCoefficients,
    delay_base: DelayCoefficients,
    /// What it takes of its bus: when another return takes the slot, or it comes back
    /// from no level, it glides in from nothing, as a send turned up does, so a return
    /// moved up by a removal, its sends already up, doesn't start its echoes with a step.
    input: Glide,
}

impl Return {
    /// A return at `sample_rate` playing `params`' effect.
    fn new(params: &ReturnParams, sample_rate: f32) -> Self {
        let reverb = || ReverbCoefficients::new(ReverbParams::default(), sample_rate);
        let delay = || DelayCoefficients::new(DelayParams::default(), DEFAULT_BPM, sample_rate);
        let (reverb, delay) = match params.effect {
            ReturnEffect::Reverb(c) => (c, delay()),
            ReturnEffect::Delay(c) => (reverb(), c),
        };
        Self {
            lanes: EffectLanes::NEW,
            reverb_base: reverb,
            delay_base: delay,
            reverb: Box::new(Reverb::new(sample_rate, reverb)),
            delay: Delay::new(sample_rate, delay),
            is_delay: matches!(params.effect, ReturnEffect::Delay(_)),
            id: params.id,
            gain: Glide::new(params.gain),
            fresh: true,
            pending: None,
            input: Glide::new(1.0),
        }
    }

    /// Whether it rests at no level with nothing waiting: nothing it played would be
    /// heard, so it isn't played, and [`Return::settle`] has cleared its effect.
    fn is_resting(&self) -> bool {
        self.gain.is_zero() && self.pending.is_none()
    }

    /// Scales a block of its bus by what it takes in. One fading out for another return
    /// takes nothing: the bus is already the other's, a removal having moved the next
    /// return's sends into the slot, and only its own tail is to be heard.
    fn take_input(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.pending.is_some_and(|params| !params.id.is(self.id)) {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        if self.input.remaining == 0 {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let gain = self.input.next_sample();
            *l *= gain;
            *r *= gain;
        }
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.is_delay {
            self.delay.process(left, right);
        } else {
            self.reverb.process(left, right);
        }
    }

    fn is_silent(&self) -> bool {
        if self.is_delay {
            self.delay.is_silent()
        } else {
            self.reverb.is_silent()
        }
    }

    /// Glides and fades to `params` over `glide_len` samples, the first at once. Another
    /// return's settings (another [`ReturnId`], whichever its effect) wait while the one
    /// heard fades out over `glide_len`, as a removed one must, its echoes not stopping
    /// dead; then it starts silent, its input gliding in ([`Return::settle`]). So does
    /// a return coming back from no level.
    fn set(&mut self, params: &ReturnParams, glide_len: u32) {
        let is_delay = matches!(params.effect, ReturnEffect::Delay(_));
        let replaced = !params.id.is(self.id) || is_delay != self.is_delay;
        if replaced && !self.fresh && !self.gain.is_zero() && !self.is_silent() {
            self.pending = Some(*params);
            self.gain.set(0.0, glide_len);
            return;
        }
        self.pending = None;
        let waking = self.gain.is_zero() && params.gain != 0.0;
        if (replaced || waking) && !self.fresh {
            self.input = Glide {
                fresh: false,
                ..Glide::new(0.0)
            };
            self.input.set(1.0, glide_len);
        }
        if replaced {
            self.id = params.id;
            self.is_delay = is_delay;
            self.fresh = true;
            // Another return: it takes its lanes at once, as it starts silent.
            self.lanes = EffectLanes::NEW;
        }
        match params.effect {
            ReturnEffect::Reverb(c) => {
                self.reverb_base = c;
                self.reverb.set(c);
                if self.fresh {
                    self.reverb.reset();
                }
            }
            ReturnEffect::Delay(c) => {
                self.delay_base = c;
                self.delay.set(c);
                if self.fresh {
                    self.delay.reset();
                }
            }
        }
        self.gain.set(params.gain, glide_len);
        self.fresh = false;
    }

    /// Moves its effect along its lanes through a block of `samples` samples whose lanes
    /// run from `start` to `end` ([`EffectLanes`]): the reverb's decay time, damping and
    /// width, or the delay's feedback and high cut, the settings no lane moves as last
    /// given. While another return's settings wait, the one fading out is left as it is.
    fn automate(
        &mut self,
        start: &[Option<f32>; EffectParam::COUNT - EffectParam::TRACK],
        end: &[Option<f32>; EffectParam::COUNT - EffectParam::TRACK],
        samples: u32,
        sample_rate: f32,
    ) {
        if self.pending.is_some() {
            return;
        }
        let lane = |i: usize| end[i].map(|v| EffectParam::ALL[EffectParam::TRACK + i].from_line(v));
        let (reverb, delay) = (EffectParam::REVERB.len(), EffectParam::DELAY.len());
        if self.is_delay {
            let step = self.lanes.step(reverb..reverb + delay, start, end);
            let (base, lanes) = (&self.delay_base, [lane(reverb), lane(reverb + 1)]);
            match step {
                LaneStep::Still => {}
                LaneStep::Take => self.delay.take(base, lanes, sample_rate),
                LaneStep::Release => self
                    .delay
                    .follow(base, [None; 2], sample_rate, samples, true),
                _ => (self.delay).follow(base, lanes, sample_rate, samples, step == LaneStep::Jump),
            }
        } else {
            let step = self.lanes.step(0..reverb, start, end);
            let (base, lanes) = (&self.reverb_base, [lane(0), lane(1), lane(2)]);
            match step {
                LaneStep::Still => {}
                LaneStep::Take => self.reverb.take(base, lanes, sample_rate),
                LaneStep::Release => {
                    self.reverb
                        .follow(base, [None; 3], sample_rate, samples, true)
                }
                _ => {
                    (self.reverb).follow(base, lanes, sample_rate, samples, step == LaneStep::Jump)
                }
            }
        }
        self.lanes.finish(end);
    }

    /// After a block: once its level has faded to nothing, the settings waiting take
    /// effect, or else its effect forgets what it held, so a return used again later
    /// starts silent rather than with the tail of the one removed.
    fn settle(&mut self, glide_len: u32) {
        if !self.gain.is_zero() {
            return;
        }
        if let Some(params) = self.pending.take() {
            self.set(&params, glide_len);
        } else if !self.is_silent() {
            if self.is_delay {
                self.delay.reset();
            } else {
                self.reverb.reset();
            }
        }
    }

    /// Times a delay set as a note value at `bpm`, a waiting one's too: under a `ramp`, a
    /// playing delay glides to it, otherwise it crossfades.
    fn set_tempo(&mut self, bpm: f64, sample_rate: f32, ramp: bool) {
        if let Some(params) = &mut self.pending {
            *params = params.at_tempo(bpm, sample_rate);
        }
        if self.is_delay {
            if ramp {
                self.delay.glide_tempo(bpm, sample_rate);
            } else {
                self.delay.set_tempo(bpm, sample_rate);
            }
        }
    }
}

/// The master (MVP design §4.3): its EQ, compressor and gain, then the limiter. Its gain
/// is its fader's times its volume line's (T25.6), as a track's level is ([`Level`]).
#[derive(Clone, Debug)]
struct Master {
    eq: Eq,
    compressor: Compressor,
    gain: Level<2>,
    limiter: Limiter,
    /// Its effects' lanes, block by block, and the settings it was last given.
    lanes: EffectLanes<{ EffectParam::MASTER }>,
    base: MasterParams,
    /// Whether it has had no settings yet: the first take effect at once.
    fresh: bool,
}

impl Master {
    fn new(params: &MasterParams, sample_rate: f32) -> Self {
        Self {
            eq: Eq::new(sample_rate, params.eq),
            compressor: Compressor::new(sample_rate, params.compressor),
            gain: Level::new([params.gain; 2]),
            limiter: Limiter::new(sample_rate, params.limiter),
            lanes: EffectLanes::NEW,
            base: *params,
            fresh: true,
        }
    }

    /// Moves its EQ and compressor along their lanes through a block of `samples`
    /// samples whose lanes run from `start` to `end`, as a track's channel does.
    fn automate(
        &mut self,
        start: &[Option<f32>; EffectParam::MASTER],
        end: &[Option<f32>; EffectParam::MASTER],
        samples: u32,
        sample_rate: f32,
    ) {
        let value = |p: EffectParam| end[p.index()].map(|v| p.from_line(v));
        let (base, lanes) = (&self.base, &self.lanes);
        let step = lanes.step(EQ_LANES, start, end);
        follow_eq(
            &mut self.eq,
            step,
            base.eq,
            base.settings.eq,
            value,
            samples,
            sample_rate,
        );
        let step = lanes.step(COMPRESSOR_LANES, start, end);
        let settings = base.settings.compressor;
        follow_compressor(
            &mut self.compressor,
            step,
            base.compressor,
            settings,
            value,
            samples,
            sample_rate,
        );
        self.lanes.finish(end);
    }

    /// Glides and fades to `params` over `glide_len` samples, the first at once.
    fn set(&mut self, params: &MasterParams, glide_len: u32) {
        self.base = *params;
        self.gain.set_strip([params.gain; 2], glide_len, self.fresh);
        self.eq.set(params.eq);
        self.compressor.set(params.compressor);
        self.limiter.set(params.limiter);
        if self.fresh {
            self.eq.reset();
            self.compressor.reset();
            self.limiter.reset();
            self.fresh = false;
        }
    }

    /// Puts a block through its EQ, compressor and gain, its volume line running from
    /// `line[0]` toward `line[1]` (1 without one), then the limiter.
    fn process(&mut self, line: [f32; 2], glide_len: u32, left: &mut [f32], right: &mut [f32]) {
        self.eq.process(left, right);
        self.compressor.process(left, right);
        self.gain.begin([line[0]; 2], glide_len);
        self.gain
            .apply(line.map(|g| [g; 2]), glide_len, left, right);
        self.limiter.process(left, right);
    }
}

/// The preview's own mix (T15.2): voices for the preview slot, then a channel, returns
/// and a master apart from the song's, all built for the engine's rate.
#[derive(Clone, Debug)]
struct PreviewMixer {
    /// A mixed preview's notes, as many as a track's, so it steals as its export does,
    /// and the stolen ones fading out; the keyboards' notes never take them.
    voices: Box<[Voice; TRACK_VOICES]>,
    tails: Box<[Voice; TAIL_VOICES]>,
    channel: Channel,
    returns: [Return; RETURNS],
    master: Master,
    /// Whether the preview's next notes go through it; otherwise they play at the centre,
    /// into the song's master.
    on: bool,
    /// Samples since anything last came into its master, up to `rest`.
    quiet: u32,
    rest: u32,
    /// Its output for one block.
    left: [f32; BLOCK_LEN],
    right: [f32; BLOCK_LEN],
}

impl PreviewMixer {
    /// A mixer at `sample_rate` with its effects off, resting.
    fn new(sample_rate: f32) -> Self {
        let returns = Returns::default().params(DEFAULT_BPM, sample_rate);
        let rest = (PREVIEW_REST_SECONDS * sample_rate).round() as u32;
        Self {
            voices: boxed(Voice::OFF),
            tails: boxed(Voice::OFF),
            channel: Channel::new(sample_rate),
            returns: returns.map(|params| Return::new(&params, sample_rate)),
            master: Master::new(&MasterParams::new(1.0, sample_rate), sample_rate),
            on: false,
            quiet: rest,
            rest,
            left: [0.0; BLOCK_LEN],
            right: [0.0; BLOCK_LEN],
        }
    }

    /// Whether it has fallen silent: nothing has come into its master for
    /// [`PREVIEW_REST_SECONDS`], and no part of it rings or holds a gain reduction, so it
    /// would give silence and stay as it is.
    fn is_resting(&self) -> bool {
        self.quiet >= self.rest
            && self.channel.is_silent()
            && self.returns.iter().all(|r| r.is_silent())
            && self.master.eq.is_silent()
            && self.master.compressor.is_silent()
    }

    /// Plays the next preview through `mix`: at once, as a new mix would, if it rests,
    /// else gliding and fading to it over `glide_len` samples.
    fn set(&mut self, mix: &PreviewMix, glide_len: u32) {
        let glide_len = if self.is_resting() {
            self.channel.fresh = true;
            self.master.fresh = true;
            for ret in &mut self.returns {
                ret.fresh = true;
            }
            0
        } else {
            glide_len
        };
        self.channel.set(&mix.strip, glide_len);
        for (ret, params) in self.returns.iter_mut().zip(&mix.returns) {
            ret.set(params, glide_len);
        }
        self.master.set(&mix.master, glide_len);
        self.on = true;
    }
}

/// The voice to steal from a full pool: the oldest released one, or else the oldest.
fn voice_to_steal(voices: &[Voice]) -> usize {
    voices
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| (!v.is_released(), v.started))
        .map_or(0, |(index, _)| index)
}

/// Fades a copy of a stolen voice out in a free tail, or in place of the tail that is
/// closest to silence.
fn fade_out_in(tails: &mut [Voice], stolen: &Voice) {
    let slot = tails.iter().position(Voice::is_off).unwrap_or_else(|| {
        tails
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.fade().total_cmp(&b.fade()))
            .map_or(0, |(i, _)| i)
    });
    if let Some(tail) = tails.get_mut(slot) {
        tail.clone_from(stolen);
        tail.fade_out();
    }
}

/// A track's level, left and right: its strip's gains times its automation's, its lines'
/// (both 1 without automation), the lines ramped in a straight line through each block,
/// exact on its first sample. Where the product jumps between blocks (a new strip, or lines
/// that jump: a seek, the loop's wrap, a new song), it glides in a straight line from
/// where it was to the new product over [`GLIDE_SECONDS`], so a tail still sounding never
/// steps. Only the product glides: where automation takes over from the fader, or hands
/// back to it, the strip and the lines change together, and equal values hold still. The
/// first strip, and the first lines in the engine's first block, take effect at once, so
/// an export starts on them.
#[derive(Clone, Copy, Debug)]
struct Level<const N: usize> {
    strip: [f32; N],
    /// The lines' gains where the last block ended.
    line: [f32; N],
    /// While a jump glides: the level it glides from, and how many samples are left.
    from: [f32; N],
    left: u32,
    /// Whether it has had no lines yet.
    fresh: bool,
}

impl<const N: usize> Level<N> {
    const fn new(strip: [f32; N]) -> Self {
        Self {
            strip,
            line: [1.0; N],
            from: strip,
            left: 0,
            fresh: true,
        }
    }

    /// The level the next sample would have: the strip's times the lines', or on the way
    /// there.
    fn gains(&self, glide_len: u32) -> [f32; N] {
        let target: [f32; N] = std::array::from_fn(|side| self.strip[side] * self.line[side]);
        if self.left == 0 {
            return target;
        }
        let share = self.left as f32 / glide_len as f32;
        std::array::from_fn(|side| target[side] + (self.from[side] - target[side]) * share)
    }

    /// Glides to `strip` over `glide_len` samples from the next block on, or takes it `at_once`.
    fn set_strip(&mut self, strip: [f32; N], glide_len: u32, at_once: bool) {
        if at_once || glide_len == 0 {
            self.strip = strip;
            self.left = 0;
        } else if strip != self.strip {
            self.from = self.gains(glide_len);
            self.left = glide_len;
            self.strip = strip;
        }
    }

    /// Starts a block whose lines start at `start`: lines that don't start where the last
    /// block's ended have jumped, and the level glides to them over `glide_len` samples.
    fn begin(&mut self, start: [f32; N], glide_len: u32) {
        if self.fresh {
            (self.line, self.fresh) = (start, false);
        } else if start != self.line {
            // A strip set for this block has started a glide from the level as it was;
            // the lines' jump keeps it, so the two make one glide.
            self.from = self.gains(glide_len);
            self.left = glide_len;
            self.line = start;
        }
    }

    /// Whether the block, whose lines run from `start` to `end`, holds one level
    /// throughout: nothing glides and the lines stand still.
    fn is_still(&self, start: [f32; N], end: [f32; N]) -> bool {
        self.left == 0 && start == end
    }

    /// The level at sample `i` of a block whose lines run from `start` toward `end`, `step`
    /// its length's reciprocal.
    fn at(&self, i: usize, [start, end]: [[f32; N]; 2], step: f32, glide_len: u32) -> [f32; N] {
        let along = i as f32 * step;
        let mut gains: [f32; N] = std::array::from_fn(|side| {
            self.strip[side] * (start[side] + (end[side] - start[side]) * along)
        });
        let left = self.left.saturating_sub(i as u32);
        if left > 0 {
            let share = left as f32 / glide_len as f32;
            gains =
                std::array::from_fn(|side| gains[side] + (self.from[side] - gains[side]) * share);
        }
        gains
    }

    /// Moves on a block of `samples` samples, whose lines end at `end`.
    fn skip(&mut self, end: [f32; N], samples: u32) {
        self.line = end;
        self.left = self.left.saturating_sub(samples);
    }

    /// Whether it lets anything through: the strip isn't silent, or it is still gliding.
    fn is_heard(&self) -> bool {
        self.left > 0 || self.strip != [0.0; N]
    }

    /// Holds the level where it is, on its own, for a channel whose track is gone: what
    /// lines come after it count for nothing, and nothing glides.
    fn freeze(&mut self, glide_len: u32) {
        self.strip = self.gains(glide_len);
        (self.line, self.left) = ([1.0; N], 0);
    }
}

impl Level<2> {
    /// Puts the stereo bus `bus_l`, `bus_r` through the level, over a block whose lines run
    /// from `start` toward `end`, where the next block starts.
    fn apply(&mut self, line: [[f32; 2]; 2], glide_len: u32, bus_l: &mut [f32], bus_r: &mut [f32]) {
        let len = bus_l.len() as u32;
        if self.is_still(line[0], line[1]) {
            let gains = [0, 1].map(|side| self.strip[side] * line[0][side]);
            for (l, r) in bus_l.iter_mut().zip(bus_r.iter_mut()) {
                *l *= gains[0];
                *r *= gains[1];
            }
        } else {
            let step = 1.0 / len as f32;
            for (i, (l, r)) in bus_l.iter_mut().zip(bus_r.iter_mut()).enumerate() {
                let gains = self.at(i, line, step, glide_len);
                *l *= gains[0];
                *r *= gains[1];
            }
        }
        self.skip(line[1], len);
    }
}

/// Where an LFO following the beat is, in cycles, while its rate follows a line (T25.6),
/// and the sample its last block ended on while playing.
#[derive(Clone, Copy, Debug)]
struct BeatPhase {
    cycles: f64,
    at: Option<u64>,
}

impl BeatPhase {
    const NEW: Self = Self {
        cycles: 0.0,
        at: None,
    };

    /// Its position at the start and end of the block `read` reads, its rate line (of an
    /// LFO in Hz, or in Tempo) at `places` there: the song's position where playback has
    /// jumped (a seek, the loop's wrap, play starting), and on from where it was, by the
    /// line's mean rate, where it hasn't, and while stopped.
    fn block(&mut self, hz: bool, places: [f32; 2], read: &LfoRead<'_>, n: usize) -> [f64; 2] {
        let seconds = read.len as f64 / f64::from(read.sample_rate);
        let along = match read.song {
            Some((song, [(start, tick), _])) if read.playing && self.at != Some(start) => {
                song.lfo_cycles(read.track, n, hz, start, tick)
            }
            _ => None,
        };
        let from = along.unwrap_or(self.cycles);
        let span = match read.song {
            _ if hz => seconds,
            Some((_, [(_, a), (_, b)])) if read.playing => (b - a) / f64::from(PPQ),
            _ => seconds * read.clock.bpm / 60.0,
        };
        let rate = 0.5
            * places
                .map(|p| automation::rate_of(p, hz))
                .iter()
                .sum::<f64>();
        let to = from + rate * span;
        self.cycles = to;
        self.at = match read.song {
            Some((_, [_, (end, _)])) if read.playing => Some(end),
            _ => None,
        };
        [from, to]
    }
}

/// What [`Channel::lfo_lines`] reads a block by: the song and where its automation is read
/// (the block's start and the next's, and their ticks), the track, the LFO clock, whether
/// the song plays, and the block's length.
struct LfoRead<'a> {
    song: Option<(&'a CompiledSong, [(u64, f64); 2])>,
    track: usize,
    clock: LfoClock,
    playing: bool,
    len: usize,
    sample_rate: f32,
    glide_len: u32,
}

/// A setting a line sets, as a place along its knob's travel (an LFO's depth or rate),
/// followed block by block. Where the line jumps between blocks (a seek, the loop's wrap,
/// a new song, a lane added or taken away) it glides from where it was over the glide's
/// length. A removed track's is frozen where it was. The first line takes effect at once.
#[derive(Clone, Copy, Debug)]
struct Follow {
    /// The line where the last block ended.
    line: f32,
    /// While a jump glides: how far from the line it started, and the samples left.
    jump: f32,
    left: u32,
    fresh: bool,
    /// Held where it was, for a channel whose track is gone: the lines that come count for
    /// nothing.
    frozen: bool,
    /// Whether its last block followed a line: where the line goes, it glides to the
    /// knob's.
    lined: bool,
}

impl Follow {
    const NEW: Self = Self {
        line: 0.0,
        jump: 0.0,
        left: 0,
        fresh: true,
        frozen: false,
        lined: false,
    };

    /// The glide's share at `i` samples into what is left of it.
    fn glide_at(&self, i: u32, glide_len: u32) -> f32 {
        self.jump * self.left.saturating_sub(i) as f32 / glide_len.max(1) as f32
    }

    /// Whether it glides or is frozen, rather than resting where its line is.
    fn is_moving(&self) -> bool {
        self.left > 0 || self.frozen
    }

    /// Its value at the start and end of a block of `len` samples whose line runs from
    /// `start` to `end`, gliding over a jump for `glide_len` samples.
    fn block(&mut self, [start, end]: [f32; 2], len: u32, glide_len: u32) -> [f32; 2] {
        if self.frozen {
            return [self.line; 2];
        }
        if self.fresh || glide_len == 0 {
            (self.line, self.fresh, self.left) = (start, false, 0);
        } else if start != self.line {
            self.jump = self.line + self.glide_at(0, glide_len) - start;
            self.left = glide_len;
        }
        let ends = [
            start + self.glide_at(0, glide_len),
            end + self.glide_at(len, glide_len),
        ];
        self.line = end;
        self.left = self.left.saturating_sub(len);
        ends
    }

    /// Rests at `value` without a glide: where the knob has it while no line does.
    fn settle(&mut self, value: f32) {
        (self.line, self.left, self.fresh, self.lined) = (value, 0, false, false);
    }

    /// A new track's strip: what a removed one left glides to the new track's own.
    fn thaw(&mut self, glide_len: u32) {
        if self.frozen {
            (self.frozen, self.jump, self.left) = (false, 0.0, glide_len);
        }
    }

    /// Holds it where it is, for a channel whose track is gone, while a line sets it or it
    /// glides; resting at the knob's, it is left to the knob.
    fn freeze(&mut self, glide_len: u32) {
        if !self.fresh && (self.lined || self.left > 0) {
            (self.line, self.left) = (self.line + self.glide_at(0, glide_len), 0);
            self.frozen = true;
        }
    }
}

/// What a line adds to a track's setting, followed block by block, plus what a removed
/// track left (`base`): its brightness, in octaves on its voices' cutoffs, or what a depth
/// line adds to an LFO's depth. Where the line jumps between blocks (a seek, the loop's
/// wrap, a new song, a lane added or taken away), the offset glides from where it was over
/// [`GLIDE_SECONDS`], as a level does, so the setting never steps. The first line takes
/// effect at once.
#[derive(Clone, Copy, Debug)]
struct Offset {
    base: f32,
    /// The line where the last block ended.
    line: f32,
    /// While a jump glides: how far from the line it started, and the samples left.
    jump: f32,
    left: u32,
    fresh: bool,
}

impl Offset {
    const NEW: Self = Self {
        base: 0.0,
        line: 0.0,
        jump: 0.0,
        left: 0,
        fresh: true,
    };

    /// The offset at `i` samples into the glide's remainder.
    fn glide_at(&self, i: u32, glide_len: u32) -> f32 {
        self.jump * self.left.saturating_sub(i) as f32 / glide_len.max(1) as f32
    }

    /// The offsets at the start and end of a block of `len` samples whose line runs from
    /// `start` to `end`.
    fn block(&mut self, [start, end]: [f32; 2], len: u32, glide_len: u32) -> [f32; 2] {
        if self.fresh {
            (self.line, self.fresh) = (start, false);
        } else if start != self.line {
            self.jump = self.line + self.glide_at(0, glide_len) - start;
            self.left = glide_len;
        }
        let ends = [
            self.base + start + self.glide_at(0, glide_len),
            self.base + end + self.glide_at(len, glide_len),
        ];
        self.line = end;
        self.left = self.left.saturating_sub(len);
        ends
    }

    /// Holds the offset where it is, for a channel whose track is gone: later lines count
    /// for nothing.
    fn freeze(&mut self, glide_len: u32) {
        self.base += self.line + self.glide_at(0, glide_len);
        (self.line, self.left) = (0.0, 0);
    }

    /// A new track's strip: what a removed one left glides away.
    fn thaw(&mut self, glide_len: u32) {
        if self.base != 0.0 {
            self.jump = self.glide_at(0, glide_len) + self.base;
            self.left = glide_len;
            self.base = 0.0;
        }
    }
}

/// The EQ's and the compressor's places among an owner's effect lanes, which start with
/// them ([`EffectParam::ALL`]).
const EQ_LANES: std::ops::Range<usize> = 0..EffectParam::EQ.len();
const COMPRESSOR_LANES: std::ops::Range<usize> =
    EffectParam::EQ.len()..EffectParam::EQ.len() + EffectParam::COMPRESSOR.len();

/// Moves an EQ through a block of `samples` samples by `step`: for lanes, to coefficients
/// worked out from `settings` with each lane's `value` (in its own units) at the block's
/// end; without them again, back to `base`.
fn follow_eq(
    eq: &mut Eq,
    step: LaneStep,
    base: EqCoefficients,
    settings: EqParams,
    value: impl Fn(EffectParam) -> Option<f32>,
    samples: u32,
    sample_rate: f32,
) {
    match step {
        LaneStep::Still => {}
        LaneStep::Release => eq.set(base),
        step => {
            let mut params = settings;
            for p in EffectParam::EQ {
                if let Some(v) = value(p) {
                    p.set_eq(&mut params, v);
                }
            }
            let c = EqCoefficients::new(params, sample_rate);
            match step {
                LaneStep::Take => eq.take(c),
                _ => eq.follow(c, samples, step == LaneStep::Jump),
            }
        }
    }
}

/// Moves a compressor through a block as [`follow_eq`] moves an EQ.
fn follow_compressor(
    compressor: &mut Compressor,
    step: LaneStep,
    base: CompressorCoefficients,
    settings: CompressorSettings,
    value: impl Fn(EffectParam) -> Option<f32>,
    samples: u32,
    sample_rate: f32,
) {
    match step {
        LaneStep::Still => {}
        LaneStep::Release => compressor.set(base),
        step => {
            let mut settings = settings;
            for p in EffectParam::COMPRESSOR {
                if let Some(v) = value(p) {
                    p.set_compressor(&mut settings, v);
                }
            }
            let c = settings.coefficients(sample_rate);
            match step {
                LaneStep::Take => compressor.take(c),
                _ => compressor.follow(c, samples, step == LaneStep::Jump),
            }
        }
    }
}

/// What an effect does with its automation lanes in a block ([`EffectLanes::step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum LaneStep {
    /// No lane moves it, nor did one in the block before.
    Still,
    /// Its lanes have gone: it fades back to its setting over [`GLIDE_SECONDS`].
    Release,
    /// Lanes in the engine's first block: it takes them at once, so an export starts on
    /// them.
    Take,
    /// Lanes that don't start where the block before's ended (a seek, the loop's wrap, a
    /// new song, a lane added): it fades to them over [`GLIDE_SECONDS`], as it does to a
    /// changed setting.
    Jump,
    /// It glides along the lanes through the block, to their values at its end, with no
    /// setting's fade to hold it back (v0.5 design §4).
    Follow,
}

/// An owner's effect lanes (a track's, the master's or a return's), block by block: each
/// lane's value where the last block ended, in its line's units, `None` where none moves
/// the setting, so a jump shows. The first lanes, in the engine's first block, take effect
/// at once.
#[derive(Clone, Copy, Debug)]
struct EffectLanes<const N: usize> {
    last: [Option<f32>; N],
    fresh: bool,
}

impl<const N: usize> EffectLanes<N> {
    const NEW: Self = Self {
        last: [None; N],
        fresh: true,
    };

    /// What the effect whose settings are `range` of the lanes does in a block whose
    /// lanes start at `start` and end at `end`.
    fn step(
        &self,
        range: std::ops::Range<usize>,
        start: &[Option<f32>; N],
        end: &[Option<f32>; N],
    ) -> LaneStep {
        let any = |lanes: &[Option<f32>; N]| lanes[range.clone()].iter().any(Option::is_some);
        if !any(start) && !any(end) {
            if any(&self.last) {
                LaneStep::Release
            } else {
                LaneStep::Still
            }
        } else if self.fresh {
            LaneStep::Take
        } else if start[range.clone()] != self.last[range] {
            LaneStep::Jump
        } else {
            LaneStep::Follow
        }
    }

    /// Ends a block whose lanes ended at `end`.
    fn finish(&mut self, end: &[Option<f32>; N]) {
        self.last = *end;
        self.fresh = false;
    }

    /// Forgets the lanes, the effects staying where they are, for a channel whose track is
    /// gone: what lines come after it count for nothing.
    fn freeze(&mut self) {
        self.last = [None; N];
        self.fresh = false;
    }
}

/// A gain that glides in a straight line to each new value, a sample at a time, so changing
/// it never clicks (MVP design §4.3). It lands on each value exactly, and its first value
/// takes effect at once.
#[derive(Clone, Copy, Debug)]
struct Glide {
    value: f32,
    target: f32,
    step: f32,
    /// Samples until `value` reaches `target`.
    remaining: u32,
    /// Whether it still holds the value it was made with.
    fresh: bool,
}

impl Glide {
    const fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.0,
            remaining: 0,
            fresh: true,
        }
    }

    /// Glides from where it is to `target` over `samples` samples. The first value it is
    /// given, and a glide of no samples, take effect at once.
    fn set(&mut self, target: f32, samples: u32) {
        if self.fresh || samples == 0 {
            *self = Self {
                fresh: false,
                ..Self::new(target)
            };
        } else if target != self.target {
            self.target = target;
            self.step = (target - self.value) / samples as f32;
            self.remaining = samples;
        }
    }

    /// The gain for the next sample.
    fn next_sample(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.value = if self.remaining == 0 {
                self.target
            } else {
                self.value + self.step
            };
        }
        self.value
    }

    /// Whether it rests at zero.
    fn is_zero(&self) -> bool {
        self.remaining == 0 && self.value == 0.0
    }

    /// Moves on `samples` samples, as taking them one by one would.
    fn skip(&mut self, samples: u32) {
        if samples >= self.remaining {
            self.value = self.target;
            self.remaining = 0;
        } else {
            self.value += self.step * samples as f32;
            self.remaining -= samples;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `channel`'s lanes do to `lfo` (its first LFO) over a stopped block of 32
    /// samples whose lines are `lines` throughout.
    fn lfo_lines_of(channel: &mut Channel, lfo: Lfo, lines: Lines) -> LfoLines {
        let read = LfoRead {
            song: None,
            track: 0,
            clock: LfoClock {
                seconds: 0.0,
                quarters: 0.0,
                bpm: 120.0,
            },
            playing: false,
            len: 32,
            sample_rate: 48_000.0,
            glide_len: 960,
        };
        channel.lfo_lines(&[Some(lfo), None], &[lines; 2], &read)
    }

    #[test]
    fn a_depth_lane_holds_its_depth_whatever_the_knob_or_the_target() {
        // A depth line at half the travel: 600 cents on the pitch, whether the knob reads
        // 20 or 100 cents; moved to the pan, it is half the pan's most, not 580 of it.
        let mut channel = Channel::new(48_000.0);
        let lines = Lines {
            lfo_depths: [Some(0.5), None],
            ..Lines::NONE
        };
        let pitch = |depth| Lfo {
            depth,
            ..Lfo::default()
        };
        for depth in [20.0, 100.0] {
            let out = lfo_lines_of(&mut channel, pitch(depth), lines);
            assert_eq!(out.depth[0], Some([600.0; 2]), "the knob at {depth} cents");
        }
        let pan = Lfo {
            target: lfo::LfoTarget::Pan,
            depth: 0.2,
            ..Lfo::default()
        };
        assert_eq!(
            lfo_lines_of(&mut channel, pan, lines).depth[0],
            Some([0.5; 2])
        );
        // Without a line, once settled, the knob's own depth, as without a lane.
        let mut fresh = Channel::new(48_000.0);
        assert_eq!(lfo_lines_of(&mut fresh, pan, Lines::NONE).depth[0], None);
    }

    #[test]
    fn a_cleared_depth_lane_glides_to_the_knob_and_a_cleared_rate_freezes_as_the_knob() {
        // A depth line at 600 cents, then gone: the depth glides from 600 cents to the
        // knob's 20 over the 960 samples of the glide, 32 a block, then is the knob's own.
        let mut channel = Channel::new(48_000.0);
        let lines = Lines {
            lfo_rates: [Some(0.25), None],
            lfo_depths: [Some(0.5), None],
            ..Lines::NONE
        };
        let lfo = Lfo::default();
        assert_eq!(
            lfo_lines_of(&mut channel, lfo, lines).depth[0],
            Some([600.0; 2])
        );
        let first = lfo_lines_of(&mut channel, lfo, Lines::NONE).depth[0];
        let step = (600.0 - 20.0) * 32.0 / 960.0;
        let [start, end] = first.expect("a glide");
        assert!(
            (start - 600.0).abs() < 1e-3 && (end - (600.0 - step)).abs() < 1e-3,
            "{first:?}"
        );
        for _ in 1..30 {
            assert!(lfo_lines_of(&mut channel, lfo, Lines::NONE).depth[0].is_some());
        }
        assert_eq!(
            lfo_lines_of(&mut channel, lfo, Lines::NONE).depth[0],
            None,
            "settled"
        );
        // The rate line went with it: removed now, the track's tails keep the knob's rate,
        // with nothing set over it.
        channel.freeze(960);
        assert_eq!(lfo_lines_of(&mut channel, lfo, Lines::NONE).hz[0], None);
    }

    #[test]
    fn a_removed_tracks_tails_keep_their_lfo_lines_rate_and_depth() {
        // Lanes at a quarter of the rate's travel and the depth's; the track goes, so its
        // lines go too, and its tails keep both where they were.
        let mut channel = Channel::new(48_000.0);
        let lines = Lines {
            lfo_rates: [Some(0.25), None],
            lfo_depths: [Some(0.25), None],
            ..Lines::NONE
        };
        let lfo = Lfo::default();
        let set = lfo_lines_of(&mut channel, lfo, lines);
        let hz = lfo::rate_at(0.25, lfo.rate).hz(120.0);
        assert_eq!(set.hz[0], Some([hz; 2]));
        assert_eq!(set.depth[0], Some([300.0; 2]));
        channel.freeze(960);
        let kept = lfo_lines_of(&mut channel, lfo, Lines::NONE);
        assert_eq!((kept.hz[0], kept.depth[0]), (set.hz[0], set.depth[0]));
    }
    use crate::bake::Baker;
    use crate::curve::Curve;
    use crate::effects::{DelayTime, LOOK_AHEAD_SECONDS};
    use crate::instrument::Instrument;
    use crate::song::{BAR, Note, PPQ, Project, TimeSignature, Track};
    use crate::tempo::Tempo;

    fn saw() -> Arc<BakedInstrument> {
        wave(&Curve::saw())
    }

    /// A wave on its own as an instrument, so a note that changes instrument shows.
    fn wave(curve: &Curve) -> Arc<BakedInstrument> {
        Arc::new(BakedInstrument::from_wave(Baker::new().bake_curve(curve)))
    }

    #[test]
    fn a4_is_440_hz_and_octaves_double() {
        assert_eq!(key_freq(69), 440.0);
        assert!((key_freq(81) - 880.0).abs() < 1e-9);
        assert!((key_freq(60) - 261.625_565).abs() < 1e-6);
    }

    #[test]
    fn a_note_that_cannot_sound_steals_no_voice() {
        let (mut engine, mut tx, _rx) = Engine::with_queues(16_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        for key in 40..56 {
            tx.push(Command::NoteOn {
                slot: 0,
                key,
                vel: 1.0,
            })
            .unwrap();
        }
        // A slot without an instrument, a pitch above half of 16 kHz, and a silent note.
        tx.push(Command::NoteOn {
            slot: 5,
            key: 60,
            vel: 1.0,
        })
        .unwrap();
        tx.push(Command::NoteOn {
            slot: 0,
            key: 127,
            vel: 1.0,
        })
        .unwrap();
        tx.push(Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 0.0,
        })
        .unwrap();
        engine.process(&mut [0.0; 64]);
        let keys: Vec<u8> = engine.audition.iter().map(|v| v.key).collect();
        assert_eq!(keys, (40..56).collect::<Vec<u8>>());
        assert!(engine.tails.iter().all(Voice::is_off), "nothing was stolen");
        assert_eq!(engine.shared.active_voices(), 16);
    }

    #[test]
    fn a_seek_to_the_end_of_time_stops_the_playhead_there() {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::Seek(u64::MAX - 10)).unwrap();
        tx.push(Command::Play).unwrap();
        engine.process(&mut [0.0; 2 * 100]);
        assert_eq!(engine.shared.playhead(), u64::MAX);
    }

    #[test]
    fn a_full_pool_steals_the_oldest_released_voice_first() {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        for key in 40..56 {
            tx.push(Command::NoteOn {
                slot: 0,
                key,
                vel: 1.0,
            })
            .unwrap();
        }
        engine.process(&mut [0.0; 64]);
        // 45 is fading out (not yet off) when 90 and 91 arrive.
        tx.push(Command::NoteOff { key: 45 }).unwrap();
        tx.push(Command::NoteOn {
            slot: 0,
            key: 90,
            vel: 1.0,
        })
        .unwrap();
        tx.push(Command::NoteOn {
            slot: 0,
            key: 91,
            vel: 1.0,
        })
        .unwrap();
        engine.process(&mut [0.0; 2]);
        let keys: Vec<u8> = engine.audition.iter().map(|v| v.key).collect();
        // 90 took the released 45; with nothing released left, 91 took the oldest, 40.
        assert!(keys.contains(&90) && keys.contains(&91));
        assert!(!keys.contains(&45) && !keys.contains(&40));
        assert!(keys.contains(&41));
    }

    #[test]
    fn forty_overlapping_notes_keep_thirty_two_sounding_and_the_stolen_fade_out() {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        // A note every 10 ticks (250 samples at 120 BPM), each held for 4 bars.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        for i in 0..40 {
            track
                .add_note(Note::new(i * 10, 4 * BAR, 40 + i as u8))
                .unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        let sounding = |pool: &[Voice]| -> Vec<u8> {
            pool.iter().filter(|v| !v.is_off()).map(|v| v.key).collect()
        };

        // Just after the 33rd note: the oldest note fades in a tail.
        engine.process(&mut [0.0; 2 * (32 * 250 + 10)]);
        assert_eq!(sounding(&*engine.tails), [40]);
        // 5 ms after the last note: 32 sound, the 8 oldest have faded away.
        engine.process(&mut [0.0; 2 * (7 * 250 + 240)]);
        let mut keys = sounding(&engine.tracks[0]);
        keys.sort_unstable();
        assert_eq!(keys, (48..80).collect::<Vec<u8>>());
        assert!(sounding(&*engine.tails).is_empty());
        assert_eq!(engine.shared.active_voices(), 32);
    }

    #[test]
    fn eight_notes_stolen_at_once_all_fade_out_in_the_tails() {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        // 32 notes together fill the pool; 8 more together, 100 ticks on, steal from it.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        for i in 0..40 {
            let start = if i < 32 { 0 } else { 100 };
            track.add_note(Note::new(start, BAR, 40 + i)).unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        // 100 ticks are 2,500 samples at 120 BPM.
        engine.process(&mut [0.0; 2 * 2_510]);
        let mut fading: Vec<u8> = engine
            .tails
            .iter()
            .filter(|v| !v.is_off())
            .map(|v| v.key)
            .collect();
        fading.sort_unstable();
        assert_eq!(fading, (40..48).collect::<Vec<u8>>());
        assert_eq!(engine.shared.active_voices(), 40);
    }

    #[test]
    fn a_fading_voice_whose_zone_an_edit_takes_away_stops_and_frees_its_tail() {
        use crate::instrument::{InstrumentBaker, Sound, Zone};
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        // Two zones, split at C4; the notes play the upper one, the second zone.
        let split = Instrument::from_zones(
            "Split",
            vec![
                Zone {
                    keys: (0, 59),
                    ..Zone::everywhere(Sound::init())
                },
                Zone {
                    keys: (60, 127),
                    ..Zone::everywhere(Sound::init())
                },
            ],
        )
        .unwrap();
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: Arc::new(InstrumentBaker::new().bake(&split)),
        })
        .unwrap();
        for key in 60..77 {
            tx.push(Command::NoteOn {
                slot: 0,
                key,
                vel: 1.0,
            })
            .unwrap();
        }
        engine.process(&mut [0.0; 2]);
        let fading: Vec<u8> = engine
            .tails
            .iter()
            .filter(|v| !v.is_off())
            .map(|v| v.key)
            .collect();
        assert_eq!(
            fading,
            [60],
            "the 17th note stole the first, which fades out"
        );
        // An edit leaves one zone, and so takes the fading voice's zone away.
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        engine.process(&mut [0.0; 2 * 32]);
        assert!(engine.tails.iter().all(Voice::is_off));
        assert!(engine.audition.iter().all(Voice::is_off));
        assert_eq!(engine.shared.active_voices(), 0);
    }

    /// 0.1 s of a song with one long note per track: `notes[t]` is track `t`'s key, or none,
    /// and `mixes[t]` its gains. Returns the left and right channels and the engine.
    fn mixed(notes: &[Option<u8>], mixes: &[(f32, f32)]) -> (Vec<f32>, Vec<f32>, Engine) {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        let mut project = Project::default();
        for (track, key) in notes.iter().enumerate() {
            if track > 0 {
                project
                    .add_track(Track::new("t", Instrument::init()))
                    .unwrap();
            }
            if let Some(key) = key {
                let t = project.track_mut(track).unwrap();
                t.add_note(Note::new(0, 4 * BAR, *key)).unwrap();
            }
            tx.push(Command::SetInstrument {
                slot: track,
                inst: saw(),
            })
            .unwrap();
        }
        for (track, &(gain_l, gain_r)) in mixes.iter().enumerate() {
            let strip = Strip::new(gain_l, gain_r, 48_000.0);
            tx.push(Command::SetStrip { track, strip }).unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        let mut out = vec![0.0; 2 * 4_800];
        engine.process(&mut out);
        let (left, right) = out.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip();
        (left, right, engine)
    }

    #[test]
    fn each_track_plays_through_its_own_gains() {
        // Track 0 hard left, track 1 hard right, track 2 muted.
        let notes = [Some(48), Some(55), Some(62)];
        let (left, right, engine) = mixed(&notes, &[(1.0, 0.0), (0.0, 1.0), (0.0, 0.0)]);
        let (alone_left, _, _) = mixed(&[Some(48)], &[(1.0, 0.0)]);
        let (_, alone_right, _) = mixed(&[None, Some(55)], &[(1.0, 0.0), (0.0, 1.0)]);
        assert!(left.iter().any(|&s| s != 0.0));
        assert!(left == alone_left, "the left channel is track 0 alone");
        assert!(right == alone_right, "the right channel is track 1 alone");
        // Each meter shows its track's sides: track 0 only on the left, track 1 only on
        // the right.
        let [l0, r0] = engine.shared.track_peaks(0);
        let [l1, r1] = engine.shared.track_peaks(1);
        assert!(l0 > 0.1 && r0 == 0.0 && l1 == 0.0 && r1 > 0.1);
        assert_eq!(engine.shared.track_peak(0), l0);
        assert_eq!(engine.shared.track_peaks(2), [0.0; 2], "muted");
        // The master's meter, both sides.
        let [master_l, master_r] = engine.shared.master_peaks();
        assert!(master_l > 0.1 && master_r > 0.1);
    }

    #[test]
    fn removing_a_track_moves_the_later_tracks_with_their_sounding_notes() {
        // Tracks 0 (left), 1 and 2 (right) hold long notes; track 1 has another to come.
        // Track 0 is removed 0.1 s in, and the app sends every track again at its new
        // place. The right channel must match an engine that only ever had tracks 1 and 2.
        let sounds = [Curve::triangle(), Curve::saw(), Curve::square()].map(|c| wave(&c));
        let gains = [(1.0, 0.0), (0.0, 1.0), (0.0, 1.0)];
        let song = |tracks: &[usize]| {
            let mut p = Project::default();
            for (i, &t) in tracks.iter().enumerate() {
                if i > 0 {
                    p.add_track(Track::new("t", Instrument::init())).unwrap();
                }
                let track = p.track_mut(i).unwrap();
                track
                    .add_note(Note::new(0, 4 * BAR, [48, 55, 62][t]))
                    .unwrap();
                if t == 1 {
                    track.add_note(Note::new(PPQ / 2, PPQ, 67)).unwrap();
                }
            }
            Arc::new(p.compile(48_000.0))
        };
        let send_tracks = |tx: &mut Producer<Command>, tracks: &[usize]| {
            for (slot, &t) in tracks.iter().enumerate() {
                let inst = Arc::clone(&sounds[t]);
                tx.push(Command::SetInstrument { slot, inst }).unwrap();
                let (gain_l, gain_r) = gains[t];
                let strip = Strip::new(gain_l, gain_r, 48_000.0);
                tx.push(Command::SetStrip { track: slot, strip }).unwrap();
            }
        };
        let start = |tracks: &[usize]| {
            let (engine, mut tx, rx) = Engine::with_queues(48_000.0, Arc::default());
            send_tracks(&mut tx, tracks);
            tx.push(Command::SetSong(song(tracks))).unwrap();
            tx.push(Command::Play).unwrap();
            (engine, tx, rx)
        };
        let right = |out: &[f32]| {
            out.as_chunks::<2>()
                .0
                .iter()
                .map(|&[_, r]| r)
                .collect::<Vec<_>>()
        };

        let (mut engine, mut tx, _rx) = start(&[0, 1, 2]);
        let mut out = vec![0.0; 2 * 19_200];
        let (before, after) = out.split_at_mut(2 * 4_800);
        engine.process(before);
        tx.push(Command::RemoveTrack {
            track: 0,
            song: song(&[1, 2]),
        })
        .unwrap();
        send_tracks(&mut tx, &[1, 2]);
        engine.process(after);

        let (mut reference, _tx, _rx) = start(&[1, 2]);
        let mut expected = vec![0.0; 2 * 19_200];
        let (before, after) = expected.split_at_mut(2 * 4_800);
        reference.process(before);
        reference.process(after);
        assert!(
            right(&out) == right(&expected),
            "tracks 1 and 2 play on unchanged"
        );

        // The removed note was heard, then released (Init's 0.1 s), and is gone.
        let left = |range: std::ops::Range<usize>| {
            out[2 * range.start..2 * range.end]
                .iter()
                .step_by(2)
                .copied()
                .collect::<Vec<f32>>()
        };
        assert!(left(0..4_800).iter().any(|&s| s != 0.0));
        assert!(left(14_400..19_200).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn moving_a_track_takes_its_sounding_notes_instrument_and_mix_along() {
        // Tracks 0 (left), 1 and 2 (right) hold long notes; track 1 has another to come,
        // and track 0's instrument auditions a note too. Track 0 fills its voices and, at
        // tick 190 (frame 4750), steals one; a block later, with the stolen note still
        // fading out, it moves to the end, and nothing else is sent. Later it steals another
        // voice, one that started before the move. Each channel then sums the same voices in
        // the same order, in the same blocks (a note starts a block), as an engine that had
        // the tracks in their new order from the start, so both must match it exactly.
        let sounds = [Curve::triangle(), Curve::saw(), Curve::square()].map(|c| wave(&c));
        let gains = [(1.0, 0.0), (0.0, 1.0), (0.0, 1.0)];
        let song = |tracks: &[usize]| {
            let mut p = Project::default();
            for (i, &t) in tracks.iter().enumerate() {
                if i > 0 {
                    p.add_track(Track::new("t", Instrument::init())).unwrap();
                }
                let track = p.track_mut(i).unwrap();
                track
                    .add_note(Note::new(0, 4 * BAR, [48, 55, 62][t]))
                    .unwrap();
                if t == 1 {
                    track.add_note(Note::new(PPQ / 2, PPQ, 67)).unwrap();
                }
                if t == 0 {
                    // With the long note, these fill the pool; the next two steal.
                    let last = 60 + TRACK_VOICES as u8 - 1;
                    for key in 60..last {
                        track.add_note(Note::new(100, PPQ, key)).unwrap();
                    }
                    track.add_note(Note::new(190, PPQ, last)).unwrap();
                    track.add_note(Note::new(300, PPQ, last + 1)).unwrap();
                }
            }
            Arc::new(p.compile(48_000.0))
        };
        let start = |tracks: &[usize]| {
            let (engine, mut tx, rx) = Engine::with_queues(48_000.0, Arc::default());
            for (slot, &t) in tracks.iter().enumerate() {
                let inst = Arc::clone(&sounds[t]);
                tx.push(Command::SetInstrument { slot, inst }).unwrap();
                let (gain_l, gain_r) = gains[t];
                let strip = Strip::new(gain_l, gain_r, 48_000.0);
                tx.push(Command::SetStrip { track: slot, strip }).unwrap();
            }
            tx.push(Command::SetSong(song(tracks))).unwrap();
            tx.push(Command::Play).unwrap();
            let slot = tracks.iter().position(|&t| t == 0).unwrap();
            tx.push(Command::NoteOn {
                slot,
                key: 72,
                vel: 0.5,
            })
            .unwrap();
            (engine, tx, rx)
        };

        let (mut engine, mut tx, _rx) = start(&[0, 1, 2]);
        let mut out = vec![0.0; 2 * 19_200];
        let (before, after) = out.split_at_mut(2 * (4_750 + BLOCK_LEN));
        engine.process(before);
        tx.push(Command::MoveTrack {
            from: 0,
            to: 2,
            song: song(&[1, 2, 0]),
        })
        .unwrap();
        engine.process(after);

        let (mut reference, _tx, _rx) = start(&[1, 2, 0]);
        let mut expected = vec![0.0; 2 * 19_200];
        reference.process(&mut expected);
        assert!(out.iter().any(|&s| s != 0.0));
        assert!(out == expected, "every track plays on unchanged");
    }

    #[test]
    fn midi_messages_hold_notes_on_any_channel_and_the_sustain_pedal() {
        let parse = MidiEvent::parse;
        let on = |key, vel: u8| MidiEvent::NoteOn {
            key,
            vel: f32::from(vel) / 127.0,
        };
        assert_eq!(parse(&[0x90, 60, 100]), Some(on(60, 100)));
        assert_eq!(parse(&[0x9F, 61, 127]), Some(on(61, 127)), "channel 16");
        assert_eq!(parse(&[0x93, 62, 0]), Some(MidiEvent::NoteOff { key: 62 }));
        assert_eq!(parse(&[0x85, 63, 40]), Some(MidiEvent::NoteOff { key: 63 }));
        assert_eq!(parse(&[0xB0, 64, 64]), Some(MidiEvent::Pedal(true)));
        assert_eq!(parse(&[0xB2, 64, 63]), Some(MidiEvent::Pedal(false)));
        // Other controllers, other messages, broken ones: nothing.
        for message in [
            &[0xB0, 1, 100][..],
            &[0xE0, 0, 64],
            &[0xC0, 5],
            &[0xFE],
            &[0x90, 128, 100],
            &[0x90, 60, 200],
            &[],
        ] {
            assert_eq!(parse(message), None, "{message:?}");
        }
    }

    /// An engine with a different wave in each of its first two slots.
    fn two_sounds() -> (Engine, Producer<Command>, Consumer<Retired>) {
        let (engine, mut tx, rx) = Engine::with_queues(48_000.0, Arc::default());
        for (slot, curve) in [Curve::saw(), Curve::triangle()].iter().enumerate() {
            tx.push(Command::SetInstrument {
                slot,
                inst: wave(curve),
            })
            .unwrap();
        }
        (engine, tx, rx)
    }

    #[test]
    fn midi_notes_play_on_the_target_track_at_their_velocities() {
        // A soft note then a loud one from a MIDI keyboard on track 1, against the same
        // notes played as auditions on track 1.
        let (mut engine, mut tx, _rx) = two_sounds();
        let mut midi = engine.midi_queue();
        tx.push(Command::MidiTarget(1)).unwrap();
        let (mut reference, mut reference_tx, _rx2) = two_sounds();
        let mut heard = Vec::new();
        for (key, vel) in [(57, 0.25), (69, 1.0)] {
            midi.push(MidiEvent::NoteOn { key, vel }).unwrap();
            let slot = 1;
            reference_tx
                .push(Command::NoteOn { slot, key, vel })
                .unwrap();
            let (mut out, mut expected) = (vec![0.0; 2 * 2_400], vec![0.0; 2 * 2_400]);
            engine.process(&mut out);
            reference.process(&mut expected);
            assert!(out == expected, "key {key} at {vel}");
            heard.push(out);
        }
        let peak = |out: &[f32]| out.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
        // The first note alone, then both: the loud one adds more than the soft one had.
        assert!(peak(&heard[0]) > 0.0);
        assert!(peak(&heard[1]) > 2.0 * peak(&heard[0]));
    }

    /// An engine at 48 kHz with an empty song of `bars` 4/4 bars at `bpm` and a triangle in
    /// slot 0, and every end of its queues.
    struct Recorder {
        engine: Engine,
        tx: Producer<Command>,
        midi: Producer<MidiEvent>,
        played: Consumer<Played>,
        shared: Arc<Shared>,
        _retired: Consumer<Retired>,
    }

    impl Recorder {
        fn new(bpm: f64, bars: u32) -> Self {
            let mut project = Project::default();
            assert!(project.set_tempo(0, bpm));
            assert!(project.set_length(bars * BAR));
            Self::with(&project)
        }

        /// The same with `project`'s song.
        fn with(project: &Project) -> Self {
            let shared = Arc::new(Shared::default());
            let (mut engine, mut tx, retired) = Engine::with_queues(48_000.0, Arc::clone(&shared));
            let midi = engine.midi_queue();
            let played = engine.played_queue();
            tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
                .unwrap();
            tx.push(Command::SetInstrument {
                slot: 0,
                inst: wave(&Curve::triangle()),
            })
            .unwrap();
            Self {
                engine,
                tx,
                midi,
                played,
                shared,
                _retired: retired,
            }
        }

        /// Renders `n` buffers of `frames` frames.
        fn render(&mut self, n: usize, frames: usize) -> Vec<f32> {
            let mut out = vec![0.0; 2 * frames];
            for _ in 0..n {
                self.engine.process(&mut out);
            }
            out
        }

        fn take(&mut self) -> Vec<Played> {
            std::iter::from_fn(|| self.played.pop().ok()).collect()
        }
    }

    #[test]
    fn recording_stamps_each_note_played_with_its_samples_and_so_its_ticks() {
        // At 120 BPM and 48 kHz a tick is 25 samples: buffers of 600 samples are 24 ticks.
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.render(2, 600);
        // C4 from 1200 to 3000 samples; then D4, let go of under the pedal, until it lifts.
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 0.5 })
            .unwrap();
        r.render(3, 600);
        for event in [
            MidiEvent::NoteOff { key: 60 },
            MidiEvent::Pedal(true),
            MidiEvent::NoteOn { key: 62, vel: 1.0 },
        ] {
            r.midi.push(event).unwrap();
        }
        r.render(1, 600);
        r.midi.push(MidiEvent::NoteOff { key: 62 }).unwrap();
        r.render(2, 600);
        r.midi.push(MidiEvent::Pedal(false)).unwrap();
        // E4 from the computer keyboard, still held when recording stops.
        let e4 = Command::NoteOn {
            slot: 0,
            key: 64,
            vel: 0.8,
        };
        r.tx.push(e4).unwrap();
        r.render(1, 600);
        r.tx.push(Command::Stop).unwrap();
        r.render(1, 600);
        assert!(!r.shared.is_recording());
        let played = r.take();
        let at = |key, vel, start, end| Played {
            key,
            vel,
            start,
            end,
        };
        assert_eq!(
            played,
            [
                at(60, 0.5, 1200, 3000),
                at(62, 1.0, 3000, 4800),
                at(64, 0.8, 4800, 5400),
            ]
        );
        let notes: Vec<Note> = played.iter().map(|p| p.note(&at_120())).collect();
        let note = |start, len, key, vel| Note {
            vel,
            ..Note::new(start, len, key)
        };
        assert_eq!(
            notes,
            [
                note(48, 72, 60, 0.5),
                note(120, 72, 62, 1.0),
                note(192, 24, 64, 0.8)
            ]
        );
        // Stopped, nothing more is recorded.
        r.midi
            .push(MidiEvent::NoteOn { key: 65, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        r.midi.push(MidiEvent::NoteOff { key: 65 }).unwrap();
        r.render(1, 600);
        assert!(r.take().is_empty());
    }

    /// The tempo map of a song at 120 BPM, at 48 kHz.
    fn at_120() -> TempoMap {
        Tempo::new(120.0).map(48_000.0)
    }

    /// A song of 4 bars at 240 BPM, then 120 from bar 2: at 48 kHz, bar 1 is 48 000
    /// samples, a beat every 12 000, and then a beat every 24 000.
    fn slowing() -> Project {
        let mut project = Project::default();
        assert!(project.set_tempo(0, 240.0) && project.set_tempo(BAR, 120.0));
        project
    }

    #[test]
    fn recording_maps_the_samples_played_to_ticks_through_the_tempo_changes() {
        let project = slowing();
        let mut r = Recorder::with(&project);
        r.tx.push(Command::Record { count_in: false }).unwrap();
        // To bar 2's second beat, then a beat held.
        r.render(120, 600);
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        r.render(40, 600);
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        r.render(1, 600);
        let played = r.take();
        assert_eq!(
            played.iter().map(|p| (p.start, p.end)).collect::<Vec<_>>(),
            [(72_000, 96_000)]
        );
        let note = played[0].note(&project.tempo().map(48_000.0));
        assert_eq!((note.start, note.len), (BAR + PPQ, PPQ));
    }

    #[test]
    fn swing_leaves_the_metronome_on_the_beat() {
        // In 6/8 the metronome clicks every 8th, so a swung click would move off its beat.
        let render = |swing| {
            let mut project = slowing();
            assert!(project.set_time_signature(0, TimeSignature { beats: 6, unit: 8 }));
            project.set_swing(swing);
            let mut r = Recorder::with(&project);
            r.tx.push(Command::Metronome(true)).unwrap();
            r.tx.push(Command::Play).unwrap();
            r.render(1, 48_000 + 4 * 24_000)
        };
        let straight = render(None);
        assert!(straight.iter().any(|&s| s != 0.0));
        let hard = crate::swing::Swing {
            unit: crate::swing::SwingUnit::Eighths,
            amount: 0.75,
        };
        assert!(render(Some(hard)) == straight);
    }

    #[test]
    fn the_metronome_follows_the_tempo_changes() {
        let mut r = Recorder::with(&slowing());
        r.tx.push(Command::Metronome(true)).unwrap();
        r.tx.push(Command::Play).unwrap();
        let out = r.render(1, 48_000 + 4 * 24_000);
        let sounds = |from: usize| out[2 * from..2 * (from + 100)].iter().any(|&s| s != 0.0);
        for beat in 0..4 {
            assert!(sounds(beat * 12_000), "bar 1, beat {beat}");
            assert!(sounds(48_000 + beat * 24_000), "bar 2, beat {beat}");
            // Where a beat at 240 BPM would have clicked.
            assert!(
                !sounds(48_000 + beat * 24_000 + 12_000),
                "bar 2, half beat {beat}"
            );
        }
    }

    /// At 240 BPM, a beat every 12 000 samples: a bar of 4/4, then 3/4 from bar 2.
    fn turning_to_three_four() -> Project {
        let mut project = Project::default();
        assert!(project.set_tempo(0, 240.0));
        assert!(project.set_time_signature(BAR, TimeSignature { beats: 3, unit: 4 }));
        project
    }

    /// Zero crossings in the left channel's first 10 ms from frame `from`: an accent,
    /// higher, has more.
    fn crossings(out: &[f32], from: usize) -> usize {
        let left = |i: usize| out[2 * i];
        (from..from + 480)
            .filter(|&i| left(i).signum() != left(i + 1).signum())
            .count()
    }

    #[test]
    fn the_metronome_accents_the_first_beat_of_each_bar_through_a_signature_change() {
        let mut r = Recorder::with(&turning_to_three_four());
        r.tx.push(Command::Metronome(true)).unwrap();
        r.tx.push(Command::Play).unwrap();
        let out = r.render(1, 11 * 12_000);
        let plain = crossings(&out, 12_000);
        let accented: Vec<usize> = (0..11)
            .filter(|beat| crossings(&out, beat * 12_000) > plain)
            .collect();
        // Bar 1's 4 beats, then bars of 3.
        assert_eq!(accented, [0, 4, 7, 10]);
    }

    #[test]
    fn a_count_in_on_a_signature_change_counts_a_bar_of_the_signature_there() {
        let mut r = Recorder::with(&turning_to_three_four());
        r.tx.push(Command::Seek(48_000)).unwrap();
        r.tx.push(Command::Record { count_in: true }).unwrap();
        r.render(1, 36_000 + 600);
        assert_eq!(r.shared.playhead(), 48_000 + 600, "a bar of 3 beats");
    }

    #[test]
    fn the_metronome_waits_for_the_unrounded_sample_of_a_signature_change() {
        // At 173 BPM and 48 kHz a 3/4 bar is 49 942.2 samples: bar 2, in 4/4, counts from
        // sample 49 942, a fifth of a sample before its first beat.
        let mut project = Project::default();
        assert!(project.set_tempo(0, 173.0));
        assert!(project.set_time_signature(0, TimeSignature { beats: 3, unit: 4 }));
        assert!(project.set_time_signature(3 * PPQ, TimeSignature::FOUR_FOUR));
        let change = project.tempo().map(48_000.0).sample(3 * PPQ) as usize;
        assert_eq!(change, 49_942);
        let mut r = Recorder::with(&project);
        r.tx.push(Command::Metronome(true)).unwrap();
        r.tx.push(Command::Play).unwrap();
        // The limiter's look-ahead delays what is heard.
        let heard = change + r.engine.latency();
        let out = r.render(1, heard + 2);
        assert_eq!(out[2 * heard], 0.0, "no click before the beat");
        assert_ne!(out[2 * (heard + 1)], 0.0, "the beat's click");
    }

    #[test]
    fn a_return_at_no_level_fed_by_a_send_does_no_work_and_comes_back_when_raised() {
        use crate::mix::ExtraReturn;
        let rate = 48_000.0;
        let mut project = Project::default();
        let mut returns = *project.returns();
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(project.set_returns(returns));
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 8 * PPQ, 57)).unwrap();
        track.extra_sends_db[0] = 0.0;
        let mut params = project.return_params(rate);
        let level = params[2].gain;
        params[2].gain = 0.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let strip = project.tracks()[0].strip(false, rate);
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        for (bus, params) in params.into_iter().enumerate() {
            tx.push(Command::SetReturn { bus, params }).unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(rate))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        let mut out = vec![0.0; 2 * 4_800];
        for _ in 0..10 {
            engine.process(&mut out);
            // Its bus still holds what the send gave it: the reverb never ran over it.
            let [bus, _] = &engine.return_buses[2];
            assert!(bus.iter().any(|&s| s != 0.0), "fed, and left alone");
            assert!(engine.returns[2].is_silent());
        }
        params[2].gain = level;
        tx.push(Command::SetReturn {
            bus: 2,
            params: params[2],
        })
        .unwrap();
        engine.process(&mut out);
        engine.process(&mut out);
        assert!(engine.shared.return_peaks(2)[0] > 0.01, "heard again");
    }

    /// The time the delay return's taps are fading to, in samples.
    fn delay_time(engine: &Engine) -> u32 {
        engine.returns[DELAY_BUS].delay.fading_to()
    }

    #[test]
    fn a_count_in_after_a_tempo_change_counts_a_bar_at_the_tempo_there() {
        // From bar 2, at 120 BPM, a 4/4 bar is 96 000 samples; at bar 1's 240 it was 48 000.
        let mut r = Recorder::with(&slowing());
        r.tx.push(Command::Seek(48_000)).unwrap();
        r.tx.push(Command::Record { count_in: true }).unwrap();
        r.render(1, 96_000 + 600);
        assert_eq!(r.shared.playhead(), 48_000 + 600, "a bar of 96 000 samples");
    }

    #[test]
    fn the_delay_is_timed_again_on_the_very_sample_of_a_tempo_change() {
        // 173 BPM, then 90 from beat 2, which falls on sample 16 647: no 32-sample block
        // boundary. The default delay, a dotted eighth, is 24 000 samples at 90 BPM.
        let mut project = Project::default();
        assert!(project.set_tempo(0, 173.0) && project.set_tempo(PPQ, 90.0));
        let change = project.tempo().map(48_000.0).sample(PPQ) as usize;
        assert_eq!(change, 16_647);
        for (frames, time) in [(change, 12_486), (change + 1, 24_000)] {
            let mut r = Recorder::with(&project);
            r.tx.push(Command::Play).unwrap();
            r.render(1, frames);
            assert_eq!(delay_time(&r.engine), time, "after {frames} samples");
        }
    }

    #[test]
    fn a_return_set_with_a_new_song_is_timed_at_that_songs_tempo() {
        // A held note sends to the delay, a 64th note: 1 500 samples at 120 BPM.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 60)).unwrap();
        track.sends_db[1] = 0.0;
        let mut returns = *project.returns();
        returns.delay.params.time = DelayTime::Note(1.0 / 64.0);
        assert!(project.set_returns(returns));
        let mut r = Recorder::with(&project);
        let strip = project.tracks()[0].strip(false, 48_000.0);
        r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        let send_returns = |r: &mut Recorder, project: &Project| {
            for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
                r.tx.push(Command::SetReturn { bus, params }).unwrap();
            }
        };
        send_returns(&mut r, &project);
        r.tx.push(Command::Play).unwrap();
        r.render(1, 4_800);
        assert_eq!(delay_time(&r.engine), 1_500);
        // A song at 240 BPM replaces it, its delay's feedback changed, in one buffer: the
        // ringing delay fades straight to 750 samples, not first to 1 500.
        assert!(project.set_tempo(0, 240.0));
        returns.delay.params.feedback = 0.5;
        assert!(project.set_returns(returns));
        let song = Arc::new(project.compile(48_000.0));
        r.tx.push(Command::SetSong(song)).unwrap();
        send_returns(&mut r, &project);
        r.render(1, 1);
        assert_eq!(delay_time(&r.engine), 750);
    }

    /// 60 BPM gliding to 120 over bar 1, then 120.
    fn speeding_up() -> Project {
        let mut project = Project::default();
        assert!(project.set_tempo(0, 60.0) && project.set_tempo(BAR, 120.0));
        assert!(project.set_tempo_ramp(0, true));
        project
    }

    #[test]
    fn the_metronome_clicks_each_beat_where_a_ramp_puts_it() {
        let project = speeding_up();
        let map = project.tempo().map(48_000.0);
        let mut r = Recorder::with(&project);
        r.tx.push(Command::Metronome(true)).unwrap();
        r.tx.push(Command::Play).unwrap();
        let latency = r.engine.latency();
        let out = r.render(1, map.sample(6 * PPQ) as usize + latency);
        for beat in 1..6 {
            // The click starts on the first sample after the beat's unrounded one.
            let at = map.exact_sample(f64::from(beat * PPQ)).floor() as usize + latency;
            assert_eq!(out[2 * at], 0.0, "nothing before beat {beat}");
            assert_ne!(out[2 * (at + 1)], 0.0, "beat {beat}");
        }
    }

    #[test]
    fn under_a_ramp_the_delay_is_timed_each_block_at_the_tempo_where_it_ends() {
        // The default delay, a dotted eighth, is 2 160 000 / BPM samples at 48 kHz.
        let project = speeding_up();
        let map = project.tempo().map(48_000.0);
        let mut r = Recorder::with(&project);
        r.tx.push(Command::Play).unwrap();
        for frames in [1_000, 40_000, 100_003] {
            r.render(1, frames - r.shared.playhead() as usize);
            let want = (2_160_000.0 / map.bpm(frames as u64)).round() as u32;
            assert_eq!(delay_time(&r.engine), want, "after {frames} samples");
        }
    }

    #[test]
    fn a_seek_or_a_loops_wrap_inside_a_ramp_crossfades_the_delay_rather_than_gliding() {
        // A held note sends to the delay, a 64th note: from 3 000 samples at 60 BPM to
        // 1 500 at 120, so a jump of a thousand samples moves its tap by a few.
        let mut project = speeding_up();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 60)).unwrap();
        track.sends_db[1] = 0.0;
        let mut returns = *project.returns();
        returns.delay.params.time = DelayTime::Note(1.0 / 64.0);
        assert!(project.set_returns(returns));
        let crossfading = |r: &Recorder| r.engine.returns[DELAY_BUS].delay.is_crossfading();
        let start = |r: &mut Recorder| {
            let strip = project.tracks()[0].strip(false, 48_000.0);
            r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
            for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
                r.tx.push(Command::SetReturn { bus, params }).unwrap();
            }
            r.tx.push(Command::Play).unwrap();
        };
        let mut r = Recorder::with(&project);
        start(&mut r);
        r.render(1, 40_000);
        assert!(!crossfading(&r), "playing on, it glides");
        r.tx.push(Command::Seek(39_000)).unwrap();
        r.render(1, 32);
        assert!(crossfading(&r), "after a seek");
        r.render(1, 2_000);
        assert!(
            !crossfading(&r),
            "the glide picks up once the crossfade lands"
        );
        // Looping from 20 000 to 30 000 samples: on the wrap.
        let mut r = Recorder::with(&project);
        r.tx.push(Command::SetLoop(Some((20_000, 30_000)))).unwrap();
        start(&mut r);
        r.render(1, 29_990);
        assert!(!crossfading(&r), "before the wrap");
        r.render(1, 42);
        assert!(crossfading(&r), "after the wrap");
    }

    #[test]
    fn a_tempo_edit_at_a_ramps_start_crossfades_the_delay_where_the_playhead_stays() {
        // 120 BPM, then from bar 2 a ramp down to 60 at bar 3; a held note rings the
        // delay, a 64th note: 1 500 samples at 120 BPM. Playing to bar 2's first sample,
        // 96 000, the ramp's start is retimed to 118: the playhead stays, and the tap's
        // 25 samples (to 1 525) are an edit, so they crossfade rather than glide.
        let mut project = Project::default();
        assert!(project.set_tempo(BAR, 120.0) && project.set_tempo(2 * BAR, 60.0));
        assert!(project.set_tempo_ramp(BAR, true));
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 60)).unwrap();
        track.sends_db[1] = 0.0;
        let mut returns = *project.returns();
        returns.delay.params.time = DelayTime::Note(1.0 / 64.0);
        assert!(project.set_returns(returns));
        let mut r = Recorder::with(&project);
        let strip = project.tracks()[0].strip(false, 48_000.0);
        r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
            r.tx.push(Command::SetReturn { bus, params }).unwrap();
        }
        r.tx.push(Command::Play).unwrap();
        r.render(1, 96_000);
        let crossfading = |r: &Recorder| r.engine.returns[DELAY_BUS].delay.is_crossfading();
        assert!(!crossfading(&r) && delay_time(&r.engine) == 1_500);
        assert!(project.set_tempo(BAR, 118.0));
        r.tx.push(Command::Retime(Arc::new(project.compile(48_000.0))))
            .unwrap();
        r.render(1, 32);
        assert_eq!(r.shared.playhead(), 96_032, "the playhead stayed");
        assert!(crossfading(&r), "the new time crossfades in");
        assert_eq!(delay_time(&r.engine), 1_525);
    }

    /// A song at 120 BPM whose track 0 has lane `param` from 25 % of its range at tick 0
    /// to 75 % at bar 2, its compressor and rotary speaker on so their lanes are heard.
    fn effect_lane(param: crate::automation::Param) -> Project {
        let range = param.range();
        let at = |share: f32| range.start() + (range.end() - range.start()) * share;
        let mut project = Project::default();
        assert!(project.set_tempo(0, 120.0));
        let track = project.track_mut(0).unwrap();
        track.compressor.on = true;
        track.rotary.on = true;
        assert!(project.set_point(0, param, 0, at(0.25)));
        assert!(project.set_point(0, param, BAR, at(0.75)));
        project
    }

    #[test]
    fn each_track_effect_follows_its_lane_at_its_points_and_after_a_seek() {
        use crate::automation::{EffectParam, Param};
        for e in &EffectParam::ALL[..EffectParam::TRACK] {
            let e = *e;
            let project = effect_lane(Param::Effect(e));
            let song = project.compile(48_000.0);
            let mut r = Recorder::with(&project);
            let strip = project.tracks()[0].strip(false, 48_000.0);
            r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
            r.tx.push(Command::Play).unwrap();
            // Its setting at the playhead is its lane's there, and whether a setting's fade
            // is under way.
            let check = |r: &Recorder, fading: bool, what: &str| {
                let sample = r.shared.playhead();
                let tick = song.tempo().tick(sample);
                let line = song.automation(0, sample, tick).effects[e.index()].unwrap();
                let (channel, track) = (&r.engine.channels[0], &project.tracks()[0]);
                let value = e.from_line(line);
                let at_lane = if e.eq_value(&track.eq).is_some() {
                    let mut eq = track.eq;
                    e.set_eq(&mut eq, value);
                    channel.eq.target() == (EqCoefficients::new(eq, 48_000.0), fading)
                } else if e.compressor_value(&track.compressor).is_some() {
                    let mut compressor = track.compressor;
                    e.set_compressor(&mut compressor, value);
                    channel.compressor.target() == (compressor.coefficients(48_000.0), fading)
                } else {
                    channel.rotary.lane() == Some(line)
                };
                assert!(at_lane, "{e:?} {what}");
                line
            };
            // Its first lane takes effect at once: after the first block, the rotors
            // already turn at its speed.
            r.render(1, 32);
            check(&r, false, "from the first block");
            if e == EffectParam::RotarySpeed {
                assert!(r.engine.channels[0].rotary.turns_at_its_speed());
            }
            r.render(1, 968);
            r.render(3, 1_000);
            check(&r, false, "on its way");
            // On the second point, exactly.
            let point = song.tempo().sample(BAR);
            r.render(1, (point - r.shared.playhead()) as usize);
            let range = Param::Effect(e).range();
            let expected = range.start() + (range.end() - range.start()) * 0.75;
            assert_eq!(check(&r, false, "on its point"), expected);
            // A seek fades to the lane over 20 ms, then follows it again.
            r.tx.push(Command::Seek(point / 2)).unwrap();
            r.render(1, 64);
            if e != EffectParam::RotarySpeed {
                check(&r, true, "fading after a seek");
            }
            r.render(1, 2_000);
            check(&r, false, "after the seek's fade");
            // The lane gone, it fades back to its setting.
            let mut without = project.clone();
            assert!(without.remove_point(0, Param::Effect(e), 0));
            assert!(without.remove_point(0, Param::Effect(e), BAR));
            r.tx.push(Command::SetSong(Arc::new(without.compile(48_000.0))))
                .unwrap();
            r.render(1, 2_000);
            let channel = &r.engine.channels[0];
            let back = match e {
                _ if e.eq_value(&strip.settings.eq).is_some() => {
                    channel.eq.target() == (strip.eq, false)
                }
                _ if e.compressor_value(&strip.settings.compressor).is_some() => {
                    channel.compressor.target() == (strip.compressor, false)
                }
                _ => channel.rotary.lane().is_none(),
            };
            assert!(back, "{e:?} back to its setting");
        }
    }

    #[test]
    fn each_master_and_return_effect_follows_its_lane_at_its_points_and_after_a_seek() {
        use crate::automation::{BusParam, EffectParam};
        use crate::mix::ExtraReturn;
        // Four returns, the third a delay and the fourth a reverb, and the master's
        // compressor on, so each setting has a lane to follow.
        let mut base = Project::default();
        assert!(base.set_tempo(0, 120.0));
        let mut returns = *base.returns();
        assert!(returns.add(ExtraReturn::Delay(returns.delay)));
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(base.set_returns(returns));
        let mut master = *base.master_bus();
        master.compressor.on = true;
        assert!(base.set_master_bus(master));
        let params = BusParam::ALL
            .into_iter()
            .filter(|&p| p != BusParam::MasterGain && base.has_bus_param(p));
        let mut checked = 0;
        for param in params {
            let range = param.range();
            let at = |share: f32| range.start() + (range.end() - range.start()) * share;
            let mut project = base.clone();
            assert!(project.set_bus_point(param, 0, at(0.25)));
            assert!(project.set_bus_point(param, BAR, at(0.75)));
            let song = project.compile(48_000.0);
            let mut r = Recorder::with(&project);
            for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
                r.tx.push(Command::SetReturn { bus, params }).unwrap();
            }
            let master = project.master_params(48_000.0);
            r.tx.push(Command::SetMaster { params: master }).unwrap();
            r.tx.push(Command::Play).unwrap();
            let returns = project.return_params(48_000.0);
            // Its setting at the playhead is its lane's there, and whether a setting's fade
            // is under way.
            let check = |r: &Recorder, fading: bool, what: &str| {
                let sample = r.shared.playhead();
                let tick = song.tempo().tick(sample);
                let lanes = song.bus_effects(sample, tick);
                let (line, ok) = match param {
                    BusParam::Master(e) => {
                        let line = lanes.master[e.index()].unwrap();
                        let (value, settings) = (e.from_line(line), master.settings);
                        let ok = if e.eq_value(&settings.eq).is_some() {
                            let mut eq = settings.eq;
                            e.set_eq(&mut eq, value);
                            let c = EqCoefficients::new(eq, 48_000.0);
                            r.engine.master.eq.target() == (c, fading)
                        } else {
                            let mut compressor = settings.compressor;
                            e.set_compressor(&mut compressor, value);
                            let c = compressor.coefficients(48_000.0);
                            r.engine.master.compressor.target() == (c, fading)
                        };
                        (line, ok)
                    }
                    BusParam::Return(n, e) => {
                        let n = usize::from(n);
                        let line = lanes.returns[n][e.index() - EffectParam::TRACK].unwrap();
                        let value = e.from_line(line);
                        let ret = &r.engine.returns[n];
                        let ok = match returns[n].effect {
                            ReturnEffect::Reverb(c) => {
                                let lanes = EffectParam::REVERB.map(|p| (p == e).then_some(value));
                                let mut expected = Reverb::new(48_000.0, c);
                                expected.take(&c, lanes, 48_000.0);
                                ret.reverb.target() == (expected.target().0, fading)
                            }
                            ReturnEffect::Delay(c) => {
                                let lanes = EffectParam::DELAY.map(|p| (p == e).then_some(value));
                                let mut expected = Delay::new(48_000.0, c);
                                expected.take(&c, lanes, 48_000.0);
                                ret.delay.target() == (expected.target().0, fading)
                            }
                        };
                        (line, ok)
                    }
                    BusParam::MasterGain => unreachable!(),
                };
                assert!(ok, "{param:?} {what}");
                line
            };
            r.render(1, 32);
            check(&r, false, "from the first block");
            r.render(4, 1_000);
            check(&r, false, "on its way");
            let point = song.tempo().sample(BAR);
            r.render(1, (point - r.shared.playhead()) as usize);
            assert_eq!(check(&r, false, "on its point"), at(0.75), "{param:?}");
            r.tx.push(Command::Seek(point / 2)).unwrap();
            r.render(1, 64);
            check(&r, true, "fading after a seek");
            r.render(1, 2_000);
            check(&r, false, "after the seek's fade");
            checked += 1;
        }
        // The master's 13, two reverbs' 3 and two delays' 2.
        assert_eq!(checked, 13 + 2 * 3 + 2 * 2);
    }

    #[test]
    fn an_extra_delay_return_glides_under_a_ramp_as_the_delay_does() {
        use crate::mix::ExtraReturn;
        // Return 3, a delay of a 64th note, which a held note rings: 180 000 / BPM samples.
        let mut project = speeding_up();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 60)).unwrap();
        track.extra_sends_db[0] = 0.0;
        let mut returns = *project.returns();
        let mut delay = returns.delay;
        delay.params.time = DelayTime::Note(1.0 / 64.0);
        assert!(returns.add(ExtraReturn::Delay(delay)));
        assert!(project.set_returns(returns));
        let map = project.tempo().map(48_000.0);
        let mut r = Recorder::with(&project);
        let strip = project.tracks()[0].strip(false, 48_000.0);
        r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
            r.tx.push(Command::SetReturn { bus, params }).unwrap();
        }
        r.tx.push(Command::Play).unwrap();
        let time = |r: &Recorder| r.engine.returns[2].delay.fading_to();
        let crossfading = |r: &Recorder| r.engine.returns[2].delay.is_crossfading();
        for frames in [1_000, 20_000, 40_000] {
            r.render(1, frames - r.shared.playhead() as usize);
            let want = (180_000.0 / map.bpm(frames as u64)).round() as u32;
            assert_eq!(time(&r), want, "after {frames} samples");
            assert!(!crossfading(&r), "playing on, it glides");
        }
        r.tx.push(Command::Seek(30_000)).unwrap();
        r.render(1, 32);
        assert!(crossfading(&r), "after a seek");
    }

    #[test]
    fn a_retimed_song_keeps_the_playhead_on_the_tick_the_engines_own_song_put_it() {
        // Beat 3 at 120 BPM is sample 48 000; at 60 BPM it is 96 000. The engine has
        // played on to it since the app last looked, as a callback may.
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::Play).unwrap();
        r.render(1, 48_000);
        let mut slower = Project::default();
        assert!(slower.set_tempo(0, 60.0));
        let song = Arc::new(slower.compile(48_000.0));
        r.tx.push(Command::Retime(song)).unwrap();
        r.render(1, 600);
        assert_eq!(r.shared.playhead(), 96_000 + 600);
        // A change after the playhead leaves it where it is.
        assert!(slower.set_tempo(3 * BAR, 90.0));
        let song = Arc::new(slower.compile(48_000.0));
        r.tx.push(Command::Retime(song)).unwrap();
        r.render(1, 600);
        assert_eq!(r.shared.playhead(), 96_000 + 1_200);
    }

    #[test]
    fn a_song_and_a_seek_in_one_buffer_time_the_delay_once_where_the_playhead_lands() {
        // 120 BPM, then 90 from bar 2, a note held from bar 2 ringing the delay, a 64th
        // note: 2 000 samples at 90 BPM, 3 000 at 60. At 120, bar 2 starts on 96 000.
        let mut project = Project::default();
        assert!(project.set_tempo(BAR, 90.0));
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(BAR, 3 * BAR, 60)).unwrap();
        track.sends_db[1] = 0.0;
        let mut returns = *project.returns();
        returns.delay.params.time = DelayTime::Note(1.0 / 64.0);
        assert!(project.set_returns(returns));
        let mut r = Recorder::with(&project);
        let strip = project.tracks()[0].strip(false, 48_000.0);
        r.tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        for (bus, params) in project.return_params(48_000.0).into_iter().enumerate() {
            r.tx.push(Command::SetReturn { bus, params }).unwrap();
        }
        r.tx.push(Command::Seek(96_000)).unwrap();
        r.tx.push(Command::Play).unwrap();
        r.render(1, 4_800);
        assert_eq!(delay_time(&r.engine), 2_000);
        // The start slows to 60: bar 2 now starts on 192 000, and the playhead's sample
        // lies in bar 1. The song and the seek that keeps it on its tick come together.
        let old = project.tempo().map(48_000.0);
        assert!(project.set_tempo(0, 60.0));
        let new = project.tempo().map(48_000.0);
        let at = old.rescale(100_800, &new);
        r.tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        r.tx.push(Command::Seek(at)).unwrap();
        r.render(1, 1);
        // Still 90 BPM where it lands: the delay isn't timed at bar 1's 60 on the way.
        assert_eq!(delay_time(&r.engine), 2_000);
    }

    #[test]
    fn a_removed_tracks_tail_rings_out_at_the_level_its_automation_left_it() {
        use crate::automation::Param;
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        // Track 1 holds a note, its gain line at −60 dB; track 2 is empty.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 48)).unwrap();
        assert!(project.set_point(0, Param::Gain, 0, -60.0));
        assert!(
            project
                .add_track(Track::new("Other", Instrument::init()))
                .is_some()
        );
        for (slot, track) in project.tracks().iter().enumerate() {
            tx.push(Command::SetInstrument { slot, inst: saw() })
                .unwrap();
            let strip = track.strip(false, 48_000.0);
            tx.push(Command::SetStrip { track: slot, strip }).unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        let peak = |out: &[f32]| out.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
        let mut held = vec![0.0; 2 * 4_800];
        engine.process(&mut held);
        let before = peak(&held[2 * 2_400..]);
        assert!(before > 0.0);
        // Deleted while it sounds: its release rings on, no louder than it was.
        assert!(project.remove_track(0).is_some());
        let song = Arc::new(project.compile(48_000.0));
        tx.push(Command::RemoveTrack { track: 0, song }).unwrap();
        let mut tail = vec![0.0; 2 * 4_800];
        engine.process(&mut tail);
        assert!(peak(&tail[2 * 2_400..]) > 0.0, "it rings on");
        assert!(peak(&tail) < 1.5 * before, "{} for {before}", peak(&tail));
    }

    #[test]
    fn a_count_in_keeps_the_bar_it_began_with_through_a_signature_edit() {
        // At 120 BPM a 4/4 bar is 96 000 samples. Two beats in, the song turns to 2/4, a
        // bar that would already be over, or to 6/4, one that would run on.
        for beats in [2, 6] {
            let mut r = Recorder::new(120.0, 4);
            r.tx.push(Command::Record { count_in: true }).unwrap();
            r.render(1, 48_000);
            let mut project = Project::default();
            assert!(project.set_length(4 * BAR));
            assert!(project.set_time_signature(0, TimeSignature { beats, unit: 4 }));
            r.tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
                .unwrap();
            r.render(1, 600);
            assert_eq!(r.shared.playhead(), 0, "{beats}/4: still counting in");
            r.render(1, 48_000);
            assert_eq!(
                r.shared.playhead(),
                600,
                "{beats}/4: recording from the bar's end"
            );
            assert!(r.shared.is_playing());
        }
    }

    #[test]
    fn a_count_in_clicks_a_bar_then_the_song_plays_and_records() {
        // At 240 BPM a 4/4 bar is a second: 48 000 samples, a beat every 12 000. MIDI goes to
        // an empty slot, so only the clicks sound.
        let mut r = Recorder::new(240.0, 4);
        r.tx.push(Command::MidiTarget(5)).unwrap();
        r.tx.push(Command::Record { count_in: true }).unwrap();
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        // A buffer ending just short of the bar, then one running on past it.
        let mut bar = r.render(1, 47_000);
        assert_eq!(r.shared.playhead(), 0, "the playhead waits");
        assert!(r.shared.is_recording() && !r.shared.is_playing());
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        bar.extend(r.render(1, 1_600));
        // The song started where the bar ended, recording.
        assert!(r.shared.is_playing());
        assert_eq!(r.shared.playhead(), 600);
        let left = |i: usize| bar[2 * i];
        for beat in 0..4 {
            assert!(
                (1..100).any(|i| left(beat * 12_000 + i) != 0.0),
                "beat {beat}"
            );
            assert!((5_000..11_000).all(|i| left(beat * 12_000 + i) == 0.0));
        }
        // The bar's first click is higher: more zero crossings in its first 10 ms.
        let crossings = |from: usize| {
            (from..from + 480)
                .filter(|&i| left(i).signum() != left(i + 1).signum())
                .count()
        };
        assert!(crossings(0) > crossings(12_000));
        // The note struck in the count-in isn't recorded; one struck after it is.
        r.midi
            .push(MidiEvent::NoteOn { key: 62, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        r.tx.push(Command::Stop).unwrap();
        r.render(1, 600);
        let keys: Vec<u8> = r.take().iter().map(|p| p.key).collect();
        assert_eq!(keys, [62]);
    }

    #[test]
    fn recording_from_past_the_loops_end_starts_at_the_loops_start() {
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::SetLoop(Some((0, 3000)))).unwrap();
        r.tx.push(Command::Seek(5000)).unwrap();
        r.render(1, 600);
        // A note struck with Record, in the same buffer.
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        r.render(1, 600);
        let played: Vec<_> = r.take().iter().map(|p| (p.start, p.end)).collect();
        assert_eq!(played, [(0, 600)]);
    }

    #[test]
    fn record_while_playing_records_at_once_from_where_the_song_is() {
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::Play).unwrap();
        r.render(2, 600);
        // No count-in, and the playhead carries on.
        r.tx.push(Command::Record { count_in: true }).unwrap();
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        assert_eq!(r.shared.playhead(), 1800);
        r.tx.push(Command::Stop).unwrap();
        r.render(1, 600);
        let played: Vec<_> = r.take().iter().map(|p| (p.key, p.start, p.end)).collect();
        assert_eq!(played, [(60, 1200, 1800)]);
    }

    #[test]
    fn a_key_struck_again_under_the_pedal_ends_its_last_note_there() {
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.midi.push(MidiEvent::Pedal(true)).unwrap();
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        r.render(1, 600);
        // Struck again while the pedal holds it, then let go of along with the pedal.
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 0.5 })
            .unwrap();
        r.render(1, 600);
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        r.midi.push(MidiEvent::Pedal(false)).unwrap();
        r.render(1, 600);
        let played: Vec<_> = r.take().iter().map(|p| (p.vel, p.start, p.end)).collect();
        assert_eq!(played, [(1.0, 0, 1200), (0.5, 1200, 1800)]);
    }

    #[test]
    fn a_tap_shorter_than_a_buffer_is_recorded_a_tick_long() {
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.render(1, 600);
        // On and off in one buffer, as a drum pad may send them.
        r.midi
            .push(MidiEvent::NoteOn { key: 36, vel: 1.0 })
            .unwrap();
        r.midi.push(MidiEvent::NoteOff { key: 36 }).unwrap();
        r.render(1, 600);
        let notes: Vec<Note> = r.take().iter().map(|p| p.note(&at_120())).collect();
        let tap = Note {
            vel: 1.0,
            ..Note::new(24, 1, 36)
        };
        assert_eq!(notes, [tap]);
    }

    #[test]
    fn the_metronome_clicks_every_beat_while_the_song_plays_and_only_then() {
        let mut r = Recorder::new(240.0, 4);
        r.tx.push(Command::Metronome(true)).unwrap();
        let stopped = r.render(1, 48_000);
        assert!(stopped.iter().all(|&s| s == 0.0), "stopped");
        r.tx.push(Command::Play).unwrap();
        let bar = r.render(1, 48_000);
        for beat in 0..4 {
            let click = &bar[2 * beat * 12_000..2 * (beat * 12_000 + 100)];
            assert!(click.iter().any(|&s| s != 0.0), "beat {beat}");
        }
        r.tx.push(Command::Metronome(false)).unwrap();
        let off = r.render(1, 48_000);
        assert!(off.iter().all(|&s| s == 0.0), "off");
    }

    #[test]
    fn a_note_held_over_the_loops_end_is_recorded_up_to_it_and_recording_goes_on() {
        let mut r = Recorder::new(120.0, 4);
        r.tx.push(Command::SetLoop(Some((0, 3000)))).unwrap();
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.render(2, 600);
        r.midi
            .push(MidiEvent::NoteOn { key: 60, vel: 1.0 })
            .unwrap();
        r.render(4, 600);
        let ended = Played {
            key: 60,
            vel: 1.0,
            start: 1200,
            end: 3000,
        };
        assert_eq!(r.take(), [ended]);
        // In the next pass, a note struck after the wrap is recorded where it falls.
        r.midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        r.midi
            .push(MidiEvent::NoteOn { key: 62, vel: 1.0 })
            .unwrap();
        r.render(1, 600);
        r.tx.push(Command::Stop).unwrap();
        r.render(1, 600);
        let pass_two = r.take();
        assert_eq!(pass_two.len(), 1);
        assert_eq!((pass_two[0].key, pass_two[0].start), (62, 600));
    }

    #[test]
    fn recording_plays_on_past_the_songs_end() {
        // A one-bar song, a second long at 240 BPM: recording runs two bars.
        let mut r = Recorder::new(240.0, 1);
        r.tx.push(Command::Record { count_in: false }).unwrap();
        r.render(2, 48_000);
        assert!(r.shared.is_playing());
        assert_eq!(r.shared.playhead(), 96_000);
        r.tx.push(Command::Play).unwrap();
        r.tx.push(Command::Stop).unwrap();
        r.render(1, 600);
        // Plain playback still stops at the end.
        r.tx.push(Command::Seek(0)).unwrap();
        r.tx.push(Command::Play).unwrap();
        r.render(2, 48_000);
        assert!(!r.shared.is_playing());
    }

    #[test]
    fn the_midi_target_follows_its_track_when_tracks_move_or_go() {
        // The target, track 1 (the triangle), moves to place 2, then track 0 goes and it
        // comes down to place 1. Before the app can name it again, MIDI notes find it.
        let song = Arc::new(Project::default().compile(48_000.0));
        let (mut engine, mut tx, _rx) = two_sounds();
        let mut midi = engine.midi_queue();
        let (mut reference, mut reference_tx, _rx2) = two_sounds();
        tx.push(Command::MidiTarget(1)).unwrap();
        // A change to the tracks, given the song after it, and the target's place then.
        type Change = fn(Arc<CompiledSong>) -> Command;
        let changes: [(Change, usize); 2] = [
            (
                |song| Command::MoveTrack {
                    from: 1,
                    to: 2,
                    song,
                },
                2,
            ),
            (|song| Command::RemoveTrack { track: 0, song }, 1),
        ];
        for (change, place) in changes {
            tx.push(change(Arc::clone(&song))).unwrap();
            reference_tx.push(change(Arc::clone(&song))).unwrap();
            midi.push(MidiEvent::NoteOn { key: 69, vel: 1.0 }).unwrap();
            let audition = Command::NoteOn {
                slot: place,
                key: 69,
                vel: 1.0,
            };
            reference_tx.push(audition).unwrap();
            let (mut out, mut expected) = (vec![0.0; 2 * 2_400], vec![0.0; 2 * 2_400]);
            engine.process(&mut out);
            reference.process(&mut expected);
            assert!(out.iter().any(|&s| s != 0.0));
            assert!(out == expected, "the target at place {place}");
        }
    }

    #[test]
    fn under_the_pedal_midi_note_offs_wait_until_it_lifts() {
        // Against an engine whose notes are let go of when the pedal lifts.
        let (mut engine, _tx, _rx) = two_sounds();
        let mut midi = engine.midi_queue();
        let (mut reference, mut reference_tx, _rx2) = two_sounds();
        let on = |key| MidiEvent::NoteOn { key, vel: 0.8 };
        let audition = |key| Command::NoteOn {
            slot: 0,
            key,
            vel: 0.8,
        };
        let compare = |engine: &mut Engine, reference: &mut Engine, what: &str| {
            let (mut out, mut expected) = (vec![0.0; 2 * 4_800], vec![0.0; 2 * 4_800]);
            engine.process(&mut out);
            reference.process(&mut expected);
            assert!(out == expected, "{what}");
            out
        };
        // Pressed, let go of under the pedal: still sounding.
        for event in [MidiEvent::Pedal(true), on(60)] {
            midi.push(event).unwrap();
        }
        reference_tx.push(audition(60)).unwrap();
        compare(&mut engine, &mut reference, "pressed");
        midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        let held = compare(&mut engine, &mut reference, "let go of, held");
        assert!(held[held.len() - 2..].iter().any(|&s| s != 0.0));
        // 64 struck again while the pedal holds it is held by its key after the lift.
        for event in [on(64), MidiEvent::NoteOff { key: 64 }, on(64)] {
            midi.push(event).unwrap();
        }
        reference_tx.push(audition(64)).unwrap();
        reference_tx.push(audition(64)).unwrap();
        compare(&mut engine, &mut reference, "64 struck again");
        // The pedal lifts: 60 goes; 64 sounds on until its key lets go.
        midi.push(MidiEvent::Pedal(false)).unwrap();
        reference_tx.push(Command::NoteOff { key: 60 }).unwrap();
        compare(&mut engine, &mut reference, "lifted");
        midi.push(MidiEvent::NoteOff { key: 64 }).unwrap();
        reference_tx.push(Command::NoteOff { key: 64 }).unwrap();
        compare(&mut engine, &mut reference, "64 let go of");
        let silent = compare(&mut engine, &mut reference, "after the release");
        // Past the limiter's look-ahead, which still holds the release's last samples.
        let latency = engine.latency();
        assert!(silent[2 * latency..].iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_key_held_on_a_midi_keyboard_and_in_the_app_sounds_until_both_let_go() {
        let (mut engine, mut tx, _rx) = two_sounds();
        let mut midi = engine.midi_queue();
        let midi_on = MidiEvent::NoteOn { key: 60, vel: 0.8 };
        let app_on = || Command::NoteOn {
            slot: 0,
            key: 60,
            vel: 0.8,
        };
        // A quarter of a second on, long past the release: whether anything still sounds.
        let sounding = |engine: &mut Engine| {
            let mut out = vec![0.0; 2 * 12_000];
            engine.process(&mut out);
            out[out.len() - 2..].iter().any(|&s| s != 0.0)
        };
        // Struck on the MIDI keyboard, then in the app: the MIDI key lets go first.
        midi.push(midi_on).unwrap();
        tx.push(app_on()).unwrap();
        assert!(sounding(&mut engine));
        midi.push(MidiEvent::NoteOff { key: 60 }).unwrap();
        assert!(sounding(&mut engine), "the app still holds it");
        tx.push(Command::NoteOff { key: 60 }).unwrap();
        assert!(!sounding(&mut engine), "both let go");
        // The other way round, under the pedal: the app lets go last, and the pedal still
        // holds the MIDI keyboard's note.
        tx.push(app_on()).unwrap();
        for event in [
            MidiEvent::Pedal(true),
            midi_on,
            MidiEvent::NoteOff { key: 60 },
        ] {
            midi.push(event).unwrap();
        }
        assert!(sounding(&mut engine));
        tx.push(Command::NoteOff { key: 60 }).unwrap();
        assert!(sounding(&mut engine), "the pedal still holds it");
        midi.push(MidiEvent::Pedal(false)).unwrap();
        assert!(!sounding(&mut engine), "the pedal lifted");
    }

    proptest::proptest! {
        #[test]
        fn the_clipper_leaves_samples_up_to_minus_1_dbfs_alone(x in -CLIP_KNEE..=CLIP_KNEE) {
            proptest::prop_assert_eq!(soft_clip(x), x);
        }

        #[test]
        fn the_clipper_never_passes_full_scale(x in -1e6_f32..1e6) {
            proptest::prop_assert!(soft_clip(x).abs() <= 1.0, "{x} → {}", soft_clip(x));
        }
    }

    #[test]
    fn the_clipper_is_continuous_and_never_steeper_than_the_identity() {
        // Steps of 1e-4 across both knees and bends: the output never jumps, never turns
        // back, and moves no further than the input.
        let x = |i: i32| i as f32 * 1e-4;
        for i in -15_000..15_000 {
            let (from, to) = (x(i), x(i + 1));
            let moved = soft_clip(to) - soft_clip(from);
            assert!(
                (0.0..=to - from + 1e-6).contains(&moved),
                "{from} → {to}: {moved}"
            );
        }
    }

    #[test]
    fn the_clipper_meets_the_knee_smoothly_and_holds_any_input_to_full_scale() {
        // At the knee the curve has the identity's value and slope.
        assert_eq!(soft_clip(CLIP_KNEE), CLIP_KNEE);
        for h in [1e-4, 1e-3] {
            assert!((soft_clip(CLIP_KNEE + h) - (CLIP_KNEE + h)).abs() < 1e-6);
        }
        assert!(soft_clip(1.0) > CLIP_KNEE && soft_clip(1.0) < 1.0);
        for x in [10.0, 1e6, f32::MAX, f32::INFINITY] {
            assert_eq!(soft_clip(x), 1.0);
            assert_eq!(soft_clip(-x), -1.0);
        }
    }

    /// Played from its start to its end, the song's 100 ms steps read as loud as its
    /// output, and carry the limiter's reduction; they come between a start and an end.
    #[test]
    fn a_full_play_is_metered_off_the_output_it_plays() {
        use crate::loudness::{self, Metered};
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut metered = engine.loudness_queue();
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        // +24 dB: the limiter works.
        let params = MasterParams::new(16.0, rate);
        tx.push(Command::SetMaster { params }).unwrap();
        // A bar at 125 BPM, 19.2 steps: its end comes 20 ms into a step, the note sounding.
        let mut project = Project::default();
        assert!(project.set_tempo(0, 125.0));
        assert!(project.set_length(BAR));
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR / 2, 48)).unwrap();
        track.add_note(Note::new(BAR / 2, BAR / 2, 55)).unwrap();
        let song = Arc::new(project.compile(rate));
        let end = song.end() as usize;
        assert_eq!(end % 4_800, 960);
        tx.push(Command::SetSong(song)).unwrap();
        tx.push(Command::Play).unwrap();
        let mut out = vec![0.0; 2 * end];
        engine.process(&mut out);
        engine.process(&mut [0.0; 64]);
        assert!(!engine.shared.is_playing());

        let events: Vec<Metered> = std::iter::from_fn(|| metered.pop().ok()).collect();
        assert_eq!(events.first(), Some(&Metered::Start));
        // The reduction in the last 20 ms, which no step carries, comes with the end.
        let Some(&Metered::End {
            limiter_db: last, ..
        }) = events.last()
        else {
            panic!("ends with {:?}", events.last());
        };
        assert!(last > 3.0, "{last} dB");
        let (mut energies, mut limiter) = (Vec::new(), 0.0_f32);
        for event in &events[1..events.len() - 1] {
            let Metered::Step { energy, limiter_db } = *event else {
                panic!("{event:?} within the play");
            };
            energies.push(energy);
            limiter = limiter.max(limiter_db);
        }
        assert_eq!(energies.len(), end / 4_800);
        let frames = out.as_chunks::<2>().0;
        let (read, heard) = (loudness::integrated(&energies), loudness::of(frames, rate));
        assert!((read - heard).abs() < 0.01, "{read} against {heard}");
        assert!(limiter > 3.0, "{limiter} dB");
    }

    /// The loudness reset comes after what the engine sent of the play it stopped.
    #[test]
    fn the_loudness_reset_follows_the_old_songs_play() {
        use crate::loudness::Metered;
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        let mut metered = engine.loudness_queue();
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR, 48)).unwrap();
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        engine.process(&mut [0.0; 2 * 9_600]);
        tx.push(Command::Stop).unwrap();
        tx.push(Command::ResetLoudness).unwrap();
        engine.process(&mut [0.0; 64]);
        let events: Vec<Metered> = std::iter::from_fn(|| metered.pop().ok()).collect();
        assert_eq!(events.first(), Some(&Metered::Start));
        assert_eq!(
            events[events.len() - 2..],
            [Metered::Broken, Metered::Reset]
        );
    }

    /// Each pass of a loop that ends partway through a step ends with the limiter's
    /// reduction in that part, and the next pass's first step starts without it.
    #[test]
    fn a_loop_pass_ends_with_its_own_limiter_reduction() {
        use crate::loudness::Metered;
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut metered = engine.loudness_queue();
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        tx.push(Command::SetMaster {
            params: MasterParams::new(16.0, rate),
        })
        .unwrap();
        // A loop of 300 ticks, 7500 samples: a step, then 56 ms, in which alone a note
        // plays, from tick 200 (sample 5000).
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(200, 100, 48)).unwrap();
        assert!(project.set_loop_range(Some((0, 300))));
        tx.push(Command::SetSong(Arc::new(project.compile(rate))))
            .unwrap();
        tx.push(Command::SetLoop(project.loop_samples(rate)))
            .unwrap();
        tx.push(Command::Play).unwrap();
        engine.process(&mut vec![0.0; 2 * 3 * 7_500 + 64]);

        let events: Vec<Metered> = std::iter::from_fn(|| metered.pop().ok()).collect();
        let ends: Vec<(usize, f32)> = (events.iter().enumerate())
            .filter_map(|(i, e)| match *e {
                Metered::End { limiter_db, .. } => Some((i, limiter_db)),
                _ => None,
            })
            .collect();
        assert_eq!(ends.len(), 3, "{events:?}");
        for (i, end) in ends {
            assert!(end > 3.0, "{end} dB at the loop's end");
            assert_eq!(events[i + 1], Metered::Start);
            if let Some(&Metered::Step { limiter_db, .. }) = events.get(i + 2) {
                assert!(limiter_db < end, "{limiter_db} dB after {end} dB");
            }
        }
    }

    /// Another loop is another revision's: from it, no pass is of the revision told before
    /// until the next is told. A plain preview, which plays through the song's master,
    /// spoils the pass it sounds in, its tail included; passes after it are of the
    /// revision again.
    #[test]
    fn a_new_loop_or_a_plain_preview_leaves_the_pass_of_no_revision() {
        use crate::loudness::Metered;
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut metered = engine.loudness_queue();
        // A loop of 300 ticks, 7500 samples, then one of 240, 6000.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 300, 48)).unwrap();
        assert!(project.set_loop_range(Some((0, 300))));
        for command in [
            Command::SetInstrument {
                slot: 0,
                inst: saw(),
            },
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: saw(),
            },
            Command::SetSong(Arc::new(project.compile(rate))),
            Command::SetLoop(project.loop_samples(rate)),
            Command::Revision(1),
            Command::Play,
        ] {
            tx.push(command).unwrap();
        }
        // The ends of the passes in `buffers` buffers of 750 samples.
        let mut run = |engine: &mut Engine, buffers: usize| {
            for _ in 0..buffers {
                engine.process(&mut [0.0; 2 * 750]);
            }
            let mut ends = Vec::new();
            while let Ok(m) = metered.pop() {
                if let Metered::End { revision, .. } = m {
                    ends.push(revision);
                }
            }
            ends
        };
        assert_eq!(run(&mut engine, 25), [None, Some(1)]);
        // Another loop halfway through the third pass: none of 1 again.
        tx.push(Command::SetLoop(Some((0, 6_000)))).unwrap();
        let ends = run(&mut engine, 40);
        assert!(
            ends.len() >= 4 && ends.iter().all(Option::is_none),
            "{ends:?}"
        );
        // Told 2, the passes after are of it.
        tx.push(Command::Revision(2)).unwrap();
        assert_eq!(run(&mut engine, 40).last(), Some(&Some(2)));
        // A preview of a short note now: the passes it sounds in are of none, then the
        // passes after it are of 2 again.
        tx.push(phrase(0, 750, 60)).unwrap();
        let ends = run(&mut engine, 24);
        assert_eq!(ends.first(), Some(&None), "{ends:?}");
        assert_eq!(ends.last(), Some(&Some(2)), "{ends:?}");
    }

    /// A key held on a sound whose Amp sustains at 0 spoils only the pass its attack and
    /// decay are heard in: held silent, it adds nothing to the passes after, which are of
    /// the revision again.
    #[test]
    fn a_key_held_silent_spoils_only_the_pass_it_was_heard_in() {
        use crate::curve::{Curve, Interp, Point};
        use crate::envelope::{Envelope, Sustain};
        use crate::instrument::{Instrument, InstrumentBaker, Sound};
        use crate::loudness::Metered;
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut metered = engine.loudness_queue();
        // Full level 5 ms in, nothing from 40 ms, sustained there while the key is held.
        let points = [(0.0, 0.0), (0.005, 1.0), (0.04, 0.0), (0.2, 0.0)];
        let curve = Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear; 3],
        )
        .unwrap();
        let mut sound = Sound::init();
        sound.amp = Envelope::new(curve, Some(Sustain::Point(2))).unwrap();
        let pluck = Arc::new(InstrumentBaker::new().bake(&Instrument::new("Pluck", sound)));
        // A loop of 300 ticks, 7500 samples.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 300, 48)).unwrap();
        assert!(project.set_loop_range(Some((0, 300))));
        for command in [
            Command::SetInstrument {
                slot: 0,
                inst: saw(),
            },
            Command::SetInstrument {
                slot: 1,
                inst: pluck,
            },
            Command::SetSong(Arc::new(project.compile(rate))),
            Command::SetLoop(project.loop_samples(rate)),
            Command::Revision(1),
            Command::Play,
        ] {
            tx.push(command).unwrap();
        }
        let mut run = |engine: &mut Engine, buffers: usize| {
            for _ in 0..buffers {
                engine.process(&mut [0.0; 2 * 750]);
            }
            let mut ends = Vec::new();
            while let Ok(m) = metered.pop() {
                if let Metered::End { revision, .. } = m {
                    ends.push(revision);
                }
            }
            ends
        };
        assert_eq!(run(&mut engine, 25), [None, Some(1)]);
        // Struck halfway through the third pass, and held.
        tx.push(Command::NoteOn {
            slot: 1,
            key: 60,
            vel: 1.0,
        })
        .unwrap();
        assert_eq!(run(&mut engine, 30), [None, Some(1), Some(1)]);
        let held = (engine.audition.iter()).filter(|v| v.slot == 1 && !v.is_off());
        assert_eq!(held.count(), 1, "still held");
    }

    /// A pass of the loop ends with the song's revision only if it played all of it: a
    /// change to the sound, or another revision, during it leaves it of none, and so does
    /// a change still gliding in as it begins; the next pass is of the revision then.
    #[test]
    fn a_loop_pass_ends_with_the_revision_it_played_all_of() {
        use crate::loudness::Metered;
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut metered = engine.loudness_queue();
        // A loop of 300 ticks, 7500 samples.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, 300, 48)).unwrap();
        assert!(project.set_loop_range(Some((0, 300))));
        let strip = project.tracks()[0].strip(false, rate);
        for command in [
            Command::SetInstrument {
                slot: 0,
                inst: saw(),
            },
            Command::SetSong(Arc::new(project.compile(rate))),
            Command::SetLoop(project.loop_samples(rate)),
            Command::Revision(1),
            Command::Play,
        ] {
            tx.push(command).unwrap();
        }
        // Each buffer a tenth of a pass; the ends of the passes so far.
        let mut ends = Vec::new();
        let mut run = |engine: &mut Engine, buffers: usize| {
            for _ in 0..buffers {
                engine.process(&mut [0.0; 2 * 750]);
            }
            while let Ok(m) = metered.pop() {
                if let Metered::End { revision, .. } = m {
                    ends.push(revision);
                }
            }
        };
        // The first pass began as the song came in; the second is all of revision 1.
        run(&mut engine, 20);
        // A strip set halfway through the third leaves the fourth of none, until revision
        // 2 comes halfway through it; the fifth is all of 2.
        run(&mut engine, 5);
        tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        run(&mut engine, 10);
        tx.push(Command::Revision(2)).unwrap();
        run(&mut engine, 10);
        // A strip set in the last buffer of the sixth, revision 2 told again after it,
        // still gliding in as the seventh begins; the eighth is of 2 again.
        run(&mut engine, 14);
        tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        tx.push(Command::Revision(2)).unwrap();
        run(&mut engine, 22);
        // Revision 3 alone halfway through the ninth leaves it of none; the tenth is of 3.
        run(&mut engine, 4);
        tx.push(Command::Revision(3)).unwrap();
        run(&mut engine, 20);
        // A strip set halfway through the eleventh, and no revision told after it: the
        // twelfth is of none either.
        tx.push(Command::SetStrip { track: 0, strip }).unwrap();
        run(&mut engine, 21);
        assert_eq!(
            ends,
            [
                None,
                Some(1),
                None,
                None,
                Some(2),
                None,
                None,
                Some(2),
                None,
                Some(3),
                None,
                None
            ]
        );
    }

    /// 0.1 s of a saw audition note through the master set to `params`.
    fn through_master(params: MasterParams) -> (Vec<f32>, Engine) {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        tx.push(Command::SetMaster { params }).unwrap();
        tx.push(Command::NoteOn {
            slot: 0,
            key: 48,
            vel: 1.0,
        })
        .unwrap();
        let mut out = vec![0.0; 2 * 4_800];
        engine.process(&mut out);
        (out, engine)
    }

    #[test]
    fn the_master_gain_scales_the_mix_and_the_limiter_holds_it_before_the_clipper() {
        let gain = |gain| MasterParams::new(gain, 48_000.0);
        let (unity, engine) = through_master(gain(1.0));
        let peak = engine.shared.master_peak();
        assert!(peak > 0.1 && peak < CLIP_KNEE, "peak {peak}");
        assert_eq!(engine.shared.limiter_gain_reduction_db(), 0.0);
        let (half, _) = through_master(gain(0.5));
        let halved = half.iter().zip(&unity).all(|(&h, &u)| h == 0.5 * u);
        assert!(
            halved,
            "below the ceiling the output is the mix times the gain"
        );
        // +24 dB: the limiter holds the mix at its ceiling, −1 dBFS, where the clipper
        // starts, and its meter shows how far it turned the mix down.
        let (loud, engine) = through_master(gain(16.0));
        assert!(engine.shared.master_peak() <= CLIP_KNEE);
        assert!(loud.iter().all(|s| s.abs() <= CLIP_KNEE));
        assert!(engine.shared.limiter_gain_reduction_db() > 3.0);
        // With the ceiling at 0 dBFS the mix passes the knee, and the clipper, still last,
        // bends it; the meter shows the level going into it.
        let open = MasterParams {
            limiter: LimiterCoefficients::new(LimiterParams { ceiling_db: 0.0 }, 48_000.0),
            ..gain(16.0)
        };
        let (bent, engine) = through_master(open);
        let going_in = engine.shared.master_peak();
        assert!(going_in > CLIP_KNEE && going_in <= 1.0, "{going_in}");
        assert!(bent.iter().all(|s| s.abs() <= soft_clip(going_in)));
        assert!(
            bent.iter().any(|s| s.abs() > CLIP_KNEE),
            "bent past the knee"
        );
    }

    /// 0.1 s of a long saw on track 0 from `start` ticks on, in buffers of 1,200 frames,
    /// with `before` sent before the first and `after` before the second.
    fn saw_with(
        start: u32,
        before: impl IntoIterator<Item = Command>,
        after: impl IntoIterator<Item = Command>,
    ) -> Vec<[f32; 2]> {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(start, 4 * BAR, 48)).unwrap();
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: saw(),
        })
        .unwrap();
        for command in before {
            tx.push(command).unwrap();
        }
        tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
            .unwrap();
        tx.push(Command::Play).unwrap();
        let mut out = vec![0.0; 2 * 4_800];
        let (first, rest) = out.split_at_mut(2 * 1_200);
        engine.process(first);
        for command in after {
            tx.push(command).unwrap();
        }
        engine.process(rest);
        out.as_chunks::<2>().0.to_vec()
    }

    fn strip(gain_l: f32, gain_r: f32) -> Command {
        let strip = Strip::new(gain_l, gain_r, 48_000.0);
        Command::SetStrip { track: 0, strip }
    }

    fn master(gain: f32) -> Command {
        let params = MasterParams::new(gain, 48_000.0);
        Command::SetMaster { params }
    }

    #[test]
    fn a_tracks_first_strip_and_the_first_master_gain_take_effect_at_once() {
        let plain = saw_with(0, [strip(0.5, 0.5), master(1.0)], []);
        let quieter = saw_with(0, [strip(0.25, 0.125), master(0.5)], []);
        assert!(plain.iter().flatten().any(|&s| s != 0.0));
        for (q, p) in quieter.iter().zip(&plain) {
            assert_eq!(*q, [0.25 * p[0], 0.125 * p[1]]);
        }
    }

    #[test]
    fn strip_and_master_gains_glide_to_a_new_value_in_a_straight_line_over_20_ms() {
        let set = || [strip(0.5, 0.5), master(1.0)];
        let steady = saw_with(0, set(), []);
        let glide = (GLIDE_SECONDS * 48_000.0).round() as usize;
        // Each change, the share of the steady output each side ends at, and how far along
        // its first frame is: a strip's level and the master's gain each glide as their
        // automation does, from the level the frame would have had (T25.6).
        for (change, ends, first) in [
            (strip(0.25, 0.125), [0.5, 0.25], 0),
            (master(0.5), [0.5, 0.5], 0),
        ] {
            let changed = saw_with(0, set(), [change]);
            for (i, (frame, steady)) in changed.iter().zip(&steady).enumerate() {
                // The glide starts with the second buffer's first frame, and comes out
                // the limiter's look-ahead later.
                let latency = (LOOK_AHEAD_SECONDS * 48_000.0).round() as usize;
                let along =
                    (i + first).saturating_sub(1_200 + latency).min(glide) as f32 / glide as f32;
                for ((&got, &was), &end) in frame.iter().zip(steady).zip(&ends) {
                    let expected = (1.0 + along * (end - 1.0)) * was;
                    if along < 1.0 {
                        assert!((got - expected).abs() < 1e-4, "frame {i}");
                    } else {
                        assert_eq!(got, expected, "frame {i}, after the glide");
                    }
                }
            }
        }
    }

    #[test]
    fn a_strip_changed_while_its_track_is_silent_has_glided_when_its_next_note_starts() {
        // The note starts 0.05 s in; the glide to the second strip lasts 0.02 s.
        let glided = saw_with(PPQ / 10, [strip(1.0, 1.0), strip(0.5, 0.5)], []);
        assert!(glided.iter().flatten().any(|&s| s != 0.0));
        assert!(glided == saw_with(PPQ / 10, [strip(0.5, 0.5)], []));
    }

    /// 0.1 s of [`saw_with`]'s long saw at the master's 0 dB, in buffers of 1,200 frames:
    /// the first playing `first` through a strip at `gains[0]`, the rest `second` through
    /// one at `gains[1]`, the song sent before the strip, as the app sends them.
    fn handed_over(first: &Project, second: &Project, gains: [f32; 2]) -> Vec<[f32; 2]> {
        let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        let inst = saw();
        tx.push(Command::SetInstrument { slot: 0, inst }).unwrap();
        tx.push(master(1.0)).unwrap();
        let mut out = vec![0.0; 2 * 4_800];
        let (head, rest) = out.split_at_mut(2 * 1_200);
        for ((song, gain), buffer) in [first, second].into_iter().zip(gains).zip([head, rest]) {
            let song = Arc::new(song.compile(48_000.0));
            tx.push(Command::SetSong(song)).unwrap();
            tx.push(strip(gain, gain)).unwrap();
            tx.push(Command::Play).unwrap();
            engine.process(buffer);
        }
        out.as_chunks::<2>().0.to_vec()
    }

    #[test]
    fn where_automation_takes_over_from_the_fader_or_hands_back_only_the_level_glides() {
        use crate::automation::Param;
        use crate::mix::db_to_gain;
        let mut plain = Project::default();
        let track = plain.track_mut(0).unwrap();
        track.add_note(Note::new(0, 4 * BAR, 48)).unwrap();
        // The app sends an automated gain's strip at 0 dB, the line giving the level.
        let automated = |db| {
            let mut p = plain.clone();
            assert!(p.set_point(0, Param::Gain, 0, db));
            p
        };
        let steady = handed_over(&plain, &plain, [1.0, 1.0]);
        assert!(steady.iter().flatten().any(|&s| s.abs() > 0.1));
        // At equal values, −12 dB on the fader and on the line, the level holds still
        // whichever way the track is handed over.
        let fader = db_to_gain(-12.0);
        for (first, second, gains) in [
            (&plain, &automated(-12.0), [fader, 1.0]),
            (&automated(-12.0), &plain, [1.0, fader]),
        ] {
            let heard = handed_over(first, second, gains);
            for (i, (frame, steady)) in heard.iter().zip(&steady).enumerate() {
                for (&got, &was) in frame.iter().zip(steady) {
                    assert_eq!(got, fader * was, "frame {i}");
                }
            }
        }
        // To another value, the level glides in a straight line over 20 ms.
        let line = db_to_gain(-24.0);
        let heard = handed_over(&plain, &automated(-24.0), [fader, 1.0]);
        let glide = (GLIDE_SECONDS * 48_000.0).round() as usize;
        let latency = (LOOK_AHEAD_SECONDS * 48_000.0).round() as usize;
        for (i, (frame, steady)) in heard.iter().zip(&steady).enumerate() {
            let along = i.saturating_sub(1_200 + latency).min(glide) as f32 / glide as f32;
            for (&got, &was) in frame.iter().zip(steady) {
                let expected = (fader + along * (line - fader)) * was;
                assert!(
                    (got - expected).abs() < 1e-4,
                    "frame {i}: {got}, not {expected}"
                );
            }
        }
    }

    #[test]
    fn replaced_instruments_come_back_through_the_retired_queue() {
        let (mut engine, mut tx, mut rx) = Engine::with_queues(48_000.0, Arc::default());
        let first = saw();
        tx.push(Command::SetInstrument {
            slot: 3,
            inst: Arc::clone(&first),
        })
        .unwrap();
        tx.push(Command::SetInstrument {
            slot: 3,
            inst: saw(),
        })
        .unwrap();
        tx.push(Command::SetInstrument {
            slot: SLOTS,
            inst: saw(),
        })
        .unwrap();
        engine.process(&mut [0.0; 2]);
        let Ok(Retired::Instrument(back)) = rx.pop() else {
            panic!("expected the replaced instrument")
        };
        assert!(Arc::ptr_eq(&back, &first));
        // An instrument for a slot that does not exist comes straight back.
        assert!(rx.pop().is_ok());
        assert!(rx.pop().is_err());
    }

    /// A phrase of one note.
    fn phrase(at: u64, hold: u64, key: u8) -> Command {
        Command::Preview(Some(Arc::from([Event {
            at,
            hold,
            key,
            vel: 0.8,
        }])))
    }

    #[test]
    fn a_preview_plays_its_phrase_from_the_preview_slot_on_its_samples() {
        // A saw on track 0, a triangle on track 1 and a saw in the preview slot; the
        // phrase's note starts 1000 samples in and lets go 2048 later (whole blocks).
        let (mut engine, mut tx, mut rx) = two_sounds();
        tx.push(Command::SetInstrument {
            slot: PREVIEW_SLOT,
            inst: saw(),
        })
        .unwrap();
        tx.push(phrase(1000, 2048, 60)).unwrap();
        let mut heard = vec![0.0; 2 * 6000];
        engine.process(&mut heard);
        // The same note played on the saw from the keyboard at those samples.
        let (mut reference, mut reference_tx, _rx2) = two_sounds();
        let mut expected = Vec::new();
        for (frames, command) in [
            (
                1000,
                Some(Command::NoteOn {
                    slot: 0,
                    key: 60,
                    vel: 0.8,
                }),
            ),
            (2048, Some(Command::NoteOff { key: 60 })),
            (2952, None),
        ] {
            let mut out = vec![0.0; 2 * frames];
            reference.process(&mut out);
            expected.extend(out);
            if let Some(command) = command {
                reference_tx.push(command).unwrap();
            }
        }
        assert!(
            heard[..2000].iter().all(|&s| s == 0.0),
            "silent until it starts"
        );
        assert!(heard[2000..].iter().any(|&s| s != 0.0));
        assert!(
            heard == expected,
            "the saw's note, started and let go on time"
        );
        assert!(engine.tracks.iter().flatten().all(Voice::is_off));
        // Once its release has died away, the preview is over.
        assert!(engine.shared.is_previewing());
        engine.process(&mut vec![0.0; 2 * 48_000]);
        assert!(!engine.shared.is_previewing());
        // A new phrase sends the last one back.
        tx.push(phrase(0, 100, 60)).unwrap();
        engine.process(&mut [0.0; 2]);
        assert!(engine.shared.is_previewing());
        assert!(matches!(rx.pop(), Ok(Retired::Phrase(_))));
    }

    #[test]
    fn a_preview_plays_on_past_the_keyboard_and_track_moves_until_it_is_stopped() {
        let (mut engine, mut tx, _rx) = two_sounds();
        let preview = saw();
        tx.push(Command::SetInstrument {
            slot: PREVIEW_SLOT,
            inst: Arc::clone(&preview),
        })
        .unwrap();
        tx.push(phrase(0, 48_000, 60)).unwrap();
        // The keyboard strikes and lets go of the same key on track 0, which then moves
        // and goes.
        for command in [
            Command::NoteOn {
                slot: 0,
                key: 60,
                vel: 0.8,
            },
            Command::NoteOff { key: 60 },
            Command::MoveTrack {
                from: 0,
                to: 1,
                song: Arc::new(Project::default().compile(48_000.0)),
            },
            Command::RemoveTrack {
                track: 0,
                song: Arc::new(Project::default().compile(48_000.0)),
            },
        ] {
            tx.push(command).unwrap();
            engine.process(&mut [0.0; 2 * 64]);
        }
        let preview_held = |engine: &Engine| {
            (engine.audition.iter())
                .filter(|v| v.slot == PREVIEW_SLOT && v.is_held())
                .count()
        };
        assert_eq!(preview_held(&engine), 1, "the preview's note still sounds");
        let kept = engine.slots[PREVIEW_SLOT].as_ref();
        assert!(
            kept.is_some_and(|kept| Arc::ptr_eq(kept, &preview)),
            "its instrument stays in its slot"
        );
        tx.push(Command::Preview(None)).unwrap();
        engine.process(&mut [0.0; 2 * 64]);
        assert_eq!(preview_held(&engine), 0, "stopping releases it");
        engine.process(&mut vec![0.0; 2 * 48_000]);
        assert!(!engine.shared.is_previewing());
    }

    /// A preview's mix at 48 kHz with every part away from its default: the strip's gain
    /// and pan, an EQ peak, a compressor working and both sends; a longer reverb and a
    /// dotted-eighth delay; and the master turned up into a low limiter.
    fn mix_on() -> PreviewMix {
        use crate::effects::{CompressorParams, Peak};
        use crate::mix::{CompressorSettings, MasterBus};
        let rate = 48_000.0;
        let mut song = Project::default();
        let track = song.track_mut(0).unwrap();
        (track.gain_db, track.pan) = (-3.0, 0.4);
        track.eq.peak = Peak {
            freq_hz: 900.0,
            gain_db: 9.0,
            q: 2.0,
        };
        track.compressor = CompressorSettings {
            on: true,
            params: CompressorParams {
                threshold_db: -30.0,
                ..CompressorParams::default()
            },
        };
        track.sends_db = [-6.0, -9.0];
        let mut returns = Returns::default();
        returns.reverb.params.decay_s = 2.0;
        returns.delay.params.time = DelayTime::Note(0.1875);
        assert!(song.set_returns(returns));
        let master = MasterBus {
            limiter: LimiterParams { ceiling_db: -6.0 },
            ..MasterBus::default()
        };
        assert!(song.set_master_bus(master));
        song.set_master_gain_db(6.0);
        PreviewMix {
            strip: song.tracks()[0].strip(false, rate),
            returns: song.return_params(rate),
            master: song.master_params(rate),
        }
    }

    /// A phrase of one note from its start, held `hold` samples, through `mix`.
    fn mixed_phrase(hold: u64, key: u8, mix: PreviewMix) -> Command {
        Command::MixedPreview {
            phrase: Arc::from([Event {
                at: 0,
                hold,
                key,
                vel: 0.8,
            }]),
            mix: Arc::new(mix),
        }
    }

    #[test]
    fn a_mixed_preview_once_the_last_has_died_away_plays_as_in_an_engine_of_its_own() {
        let (mut engine, mut tx, mut rx) = Engine::with_queues(48_000.0, Arc::default());
        tx.push(Command::SetInstrument {
            slot: PREVIEW_SLOT,
            inst: saw(),
        })
        .unwrap();
        // The first, louder into its limiter, rings out until its mix rests.
        let louder = PreviewMix {
            master: MasterParams::new(4.0, 48_000.0),
            ..mix_on()
        };
        tx.push(mixed_phrase(4_800, 48, louder)).unwrap();
        let mut chunk = vec![0.0; 2 * 4_800];
        for _ in 0..300 {
            engine.process(&mut chunk);
            if engine.preview_mixer.is_resting() {
                break;
            }
        }
        assert!(engine.preview_mixer.is_resting(), "it died away");
        engine.process(&mut chunk);
        assert!(chunk.iter().all(|&s| s == 0.0), "silent while it rests");
        tx.push(mixed_phrase(9_600, 60, mix_on())).unwrap();
        let mut heard = vec![0.0; 2 * 48_000];
        engine.process(&mut heard);

        let (mut alone, mut alone_tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
        alone_tx
            .push(Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: saw(),
            })
            .unwrap();
        alone_tx.push(mixed_phrase(9_600, 60, mix_on())).unwrap();
        let mut expected = vec![0.0; 2 * 48_000];
        alone.process(&mut expected);
        assert!(expected.iter().any(|&s| s.abs() > 0.1));
        assert!(heard == expected, "it starts afresh, at once");
        let retired = std::iter::from_fn(|| rx.pop().ok());
        let mixes = retired.filter(|r| matches!(r, Retired::Mix(_))).count();
        assert_eq!(mixes, 2, "both mixes came back");
    }

    #[test]
    fn a_mixed_preview_of_more_notes_than_auditions_plays_as_its_export_over_the_keyboards() {
        let rate = 48_000.0;
        // 28 saw notes, one every 100 samples, each held 3,000: all 28 sound at once, more
        // than the auditions' 16 and, with the keyboards' 8, than a track's 32.
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        for i in 0..28 {
            track.add_note(Note::new(4 * i, 120, 40 + i as u8)).unwrap();
        }
        let song = Arc::new(project.compile(rate));
        let mix = mix_on();
        // Its export: track 0 of an engine of its own, through the same mix.
        let (mut export, mut export_tx, _rx) = Engine::with_queues(rate, Arc::default());
        let [reverb, delay, ..] = mix.returns;
        for command in [
            Command::SetInstrument {
                slot: 0,
                inst: saw(),
            },
            Command::SetStrip {
                track: 0,
                strip: mix.strip,
            },
            Command::SetReturn {
                bus: REVERB_BUS,
                params: reverb,
            },
            Command::SetReturn {
                bus: DELAY_BUS,
                params: delay,
            },
            Command::SetMaster { params: mix.master },
            Command::SetSong(Arc::clone(&song)),
            Command::Play,
        ] {
            export_tx.push(command).unwrap();
        }
        let mut expected = vec![0.0; 2 * 48_000];
        export.process(&mut expected);

        // The preview, while the computer keyboard and a MIDI keyboard hold notes on
        // track 0 from 1,000 samples in. Its instrument is silent, so only the voices its
        // notes take could change what is heard.
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let mut midi = engine.midi_queue();
        let silent = Baker::new().bake_samples(&[0.0; crate::bake::TABLE_LEN]);
        for command in [
            Command::SetInstrument {
                slot: 0,
                inst: Arc::new(BakedInstrument::from_wave(silent)),
            },
            Command::SetInstrument {
                slot: PREVIEW_SLOT,
                inst: saw(),
            },
            Command::MixedPreview {
                phrase: song.events(0).into(),
                mix: Arc::new(mix),
            },
        ] {
            tx.push(command).unwrap();
        }
        let mut heard = vec![0.0; 2 * 48_000];
        let (before, after) = heard.split_at_mut(2 * 1_000);
        engine.process(before);
        for key in 60..64 {
            tx.push(Command::NoteOn {
                slot: 0,
                key,
                vel: 1.0,
            })
            .unwrap();
            midi.push(MidiEvent::NoteOn {
                key: key + 10,
                vel: 1.0,
            })
            .unwrap();
        }
        engine.process(after);
        assert!(expected.iter().any(|&s| s.abs() > 0.1));
        assert!(heard == expected, "it plays what its export renders");
        let held = (engine.audition.iter()).filter(|v| v.slot == 0 && v.is_held());
        assert_eq!(held.count(), 8, "the keyboards' notes sound");
    }

    #[test]
    fn two_full_queues_of_mixed_previews_retire_all_they_replace() {
        // Between two drains of the retired queue the engine can take a full command
        // queue and, as the UI pumps, another: here every one a mixed preview replacing a
        // phrase, so each retires two.
        let (mut engine, mut tx, mut rx) = Engine::with_queues(48_000.0, Arc::default());
        let phrase: Arc<[Event]> = Arc::from([]);
        tx.push(Command::Preview(Some(Arc::clone(&phrase))))
            .unwrap();
        engine.process(&mut [0.0; 2]);
        let mix = Arc::new(mix_on());
        for _ in 0..2 {
            for _ in 0..COMMAND_CAPACITY {
                tx.push(Command::MixedPreview {
                    phrase: Arc::clone(&phrase),
                    mix: Arc::clone(&mix),
                })
                .unwrap();
            }
            engine.process(&mut [0.0; 2]);
        }
        let retired = std::iter::from_fn(|| rx.pop().ok()).count();
        assert_eq!(retired, 4 * COMMAND_CAPACITY, "none leaked");
        drop(engine);
        assert_eq!(Arc::strong_count(&mix), 1, "every mix came back");
    }

    #[test]
    fn a_mixed_preview_over_the_song_is_left_out_of_its_meters() {
        use crate::loudness::Metered;
        // A second of a bar-long note on track 0, with a mixed preview over it or not:
        // what comes out, what was metered, and the master's highest peak.
        let play = |preview: bool| {
            let rate = 48_000.0;
            let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
            let mut metered = engine.loudness_queue();
            for slot in [0, PREVIEW_SLOT] {
                tx.push(Command::SetInstrument { slot, inst: saw() })
                    .unwrap();
            }
            let mut project = Project::default();
            let track = project.track_mut(0).unwrap();
            track.add_note(Note::new(0, BAR, 48)).unwrap();
            tx.push(Command::SetSong(Arc::new(project.compile(rate))))
                .unwrap();
            tx.push(Command::Play).unwrap();
            if preview {
                tx.push(mixed_phrase(24_000, 64, mix_on())).unwrap();
            }
            let mut out = vec![0.0; 2 * 48_000];
            let mut peak = 0.0_f32;
            for chunk in out.chunks_mut(2 * 480) {
                engine.process(chunk);
                peak = peak.max(engine.shared.master_peak());
            }
            let metered: Vec<Metered> = std::iter::from_fn(|| metered.pop().ok()).collect();
            (out, metered, peak)
        };
        let (alone, metered, peak) = play(false);
        let (with_preview, metered_with, peak_with) = play(true);
        assert!(with_preview != alone, "the preview is heard");
        assert!(metered.len() > 5, "{metered:?}");
        assert_eq!(metered_with, metered);
        assert_eq!(peak_with, peak);
    }
}
