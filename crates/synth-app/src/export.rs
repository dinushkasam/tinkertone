//! Audio export (design §10): a worker thread renders the song with its own engine, at
//! 48 kHz stereo, and writes it as WAV, MP3, FLAC, OGG Vorbis or Opus ([`Format`]).

use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::num::{NonZeroU8, NonZeroU32};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};

use eframe::egui::Context;
use flac_codec::encode::{FlacSampleWriter, Options};
use hound::{SampleFormat, WavSpec, WavWriter};
use lame::Lame;
use ogg::{PacketWriteEndInfo, PacketWriter};
use opusic_c::{Application, Bitrate, Channels, ErrorCode, SampleRate};
use serde::{Deserialize, Serialize};
use synth_core::engine::Command;
use synth_core::instrument::{BakedInstrument, InstrumentBaker};
use synth_core::loudness::{self, Meter};
use synth_core::offline::Offline;
use synth_core::song::{CompiledSong, Project};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoder, VorbisEncoderBuilder};

use crate::replace_file;

/// The sample rate of exported files.
pub const EXPORT_RATE: u32 = 48_000;
/// Release tails after the song's end are cut after this many seconds.
pub const MAX_TAIL_SECONDS: u64 = 10;
/// Frames rendered at a time: the file ends within this many frames of the tails going
/// silent.
pub(crate) const CHUNK_FRAMES: usize = 4_800;
/// The Ogg stream serial of every OGG and Opus export: fixed, so exports are
/// byte-identical.
const OGG_SERIAL: i32 = 1;
/// An Opus packet's frames: 20 ms, as opusenc's.
const OPUS_FRAME: usize = 960;
/// The largest Opus packet of one frame: its TOC byte and 1275 bytes (RFC 6716 §3.4).
const OPUS_MAX_PACKET: usize = 1276;
/// A 24-bit sample's full scale.
const FULL_SCALE_24: f32 = 8_388_608.0;

/// A file format songs export to; the settings are fixed (beta design §4.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    /// 32-bit float.
    #[default]
    Wav,
    /// 320 kbps, constant, through LAME.
    Mp3,
    /// 24-bit.
    Flac,
    /// Vorbis at quality 6, about 192 kbps.
    Ogg,
    /// Ogg Opus at 160 kbps, variable, through libopus.
    Opus,
}

impl Format {
    pub const ALL: [Self; 5] = [Self::Wav, Self::Mp3, Self::Flac, Self::Ogg, Self::Opus];

    /// The files' extension, with its dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => ".wav",
            Self::Mp3 => ".mp3",
            Self::Flac => ".flac",
            Self::Ogg => ".ogg",
            Self::Opus => ".opus",
        }
    }

    /// The short name, as in "Exporting FLAC…".
    pub fn name(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Mp3 => "MP3",
            Self::Flac => "FLAC",
            Self::Ogg => "OGG Vorbis",
            Self::Opus => "Opus",
        }
    }

    /// The file type, with its settings, as the save dialog lists it.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Wav => "WAV (32-bit float)",
            Self::Mp3 => "MP3 (320 kbps)",
            Self::Flac => "FLAC (24-bit)",
            Self::Ogg => "OGG Vorbis (quality 6)",
            Self::Opus => "Opus (160 kbps)",
        }
    }

    /// The format a file name's extension names, in any case.
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::ALL
            .into_iter()
            .find(|format| format.extension()[1..].eq_ignore_ascii_case(extension))
    }

    /// Starts a file in this format in `out`, for stereo at [`EXPORT_RATE`].
    pub fn writer<W: Write + Seek>(self, out: W) -> Result<Encoder<W>, String> {
        Ok(match self {
            Self::Wav => {
                let spec = WavSpec {
                    channels: 2,
                    sample_rate: EXPORT_RATE,
                    bits_per_sample: 32,
                    sample_format: SampleFormat::Float,
                };
                Encoder::Wav(WavWriter::new(out, spec).map_err(|e| e.to_string())?)
            }
            Self::Mp3 => {
                let lame = lame().map_err(|reason| format!("MP3 is unavailable: {reason}"))?;
                let mut out = out;
                let start = out.stream_position().map_err(|e| e.to_string())?;
                let mp3 = lame::Encoder::new(lame, EXPORT_RATE, 320)?;
                Encoder::Mp3(Mp3 {
                    encoder: mp3,
                    samples: Vec::new(),
                    out,
                    start,
                })
            }
            Self::Flac => {
                let flac = FlacSampleWriter::new(out, Options::default(), EXPORT_RATE, 24, 2, None)
                    .map_err(|e| e.to_string())?;
                Encoder::Flac(Box::new(flac), Vec::new())
            }
            Self::Ogg => {
                let (rate, channels) = (NonZeroU32::new(EXPORT_RATE), NonZeroU8::new(2));
                let (rate, channels) = (rate.unwrap(), channels.unwrap());
                let ogg = VorbisEncoderBuilder::new_with_serial(rate, channels, out, OGG_SERIAL)
                    .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
                        target_quality: 0.6,
                    })
                    .build()
                    .map_err(|e| e.to_string())?;
                Encoder::Ogg(Box::new(ogg), [Vec::new(), Vec::new()])
            }
            Self::Opus => Encoder::Opus(Opus::new(out)?),
        })
    }
}

/// A file being written in one of the [`Format`]s, a chunk of interleaved stereo frames
/// at a time.
pub enum Encoder<W: Write + Seek> {
    Wav(WavWriter<W>),
    /// With a buffer for the samples as 24-bit integers.
    Flac(Box<FlacSampleWriter<W>>, Vec<i32>),
    /// With a buffer per channel.
    Ogg(Box<VorbisEncoder<W>>, [Vec<f32>; 2]),
    Mp3(Mp3<W>),
    Opus(Opus<W>),
}

/// An Ogg Opus file being written (RFC 7845).
pub struct Opus<W: Write> {
    encoder: opusic_c::Encoder,
    ogg: PacketWriter<'static, W>,
    /// Interleaved samples, clamped to full scale, short of a whole frame.
    samples: Vec<f32>,
    /// The encoder's delay, which players skip at the start.
    pre_skip: u64,
    /// The frames given so far.
    frames: u64,
    /// The frames encoded so far, with the padding at the end.
    encoded: u64,
}

impl<W: Write> Opus<W> {
    /// Starts the stream with its two headers, each on a page of its own (RFC 7845 §3).
    fn new(out: W) -> Result<Self, String> {
        let mut encoder =
            opusic_c::Encoder::new(Channels::Stereo, SampleRate::Hz48000, Application::Audio)
                .map_err(opus_error)?;
        encoder
            .set_bitrate(Bitrate::Value(160_000))
            .map_err(opus_error)?;
        // Unconstrained, as opusenc's VBR: libopus constrains it by default.
        encoder.set_vbr_constraint(false).map_err(opus_error)?;
        let pre_skip = encoder.get_look_ahead().map_err(opus_error)?;
        let mut head = b"OpusHead\x01\x02".to_vec();
        head.extend((pre_skip as u16).to_le_bytes());
        head.extend(EXPORT_RATE.to_le_bytes());
        // An output gain of 0 dB; channel mapping family 0, stereo.
        head.extend([0, 0, 0]);
        // libopus's version as the vendor, a constant of the build; no comments.
        let vendor = opusic_c::version();
        let mut tags = b"OpusTags".to_vec();
        tags.extend((vendor.len() as u32).to_le_bytes());
        tags.extend(vendor.as_bytes());
        tags.extend(0_u32.to_le_bytes());
        let mut ogg = PacketWriter::new(out);
        for header in [head, tags] {
            ogg.write_packet(header, OGG_SERIAL as u32, PacketWriteEndInfo::EndPage, 0)
                .map_err(|e| e.to_string())?;
        }
        Ok(Self {
            encoder,
            ogg,
            samples: Vec::new(),
            pre_skip: pre_skip.into(),
            frames: 0,
            encoded: 0,
        })
    }

    /// Encodes the whole frames in `samples`, a packet each. With `end`, the last ends the
    /// stream, its granule position the pre-skip and the frames given, so players trim
    /// the padding (RFC 7845 §4.4).
    fn encode(&mut self, end: bool) -> Result<(), String> {
        let (frames, _) = self.samples.as_chunks::<{ 2 * OPUS_FRAME }>();
        let whole = frames.len();
        let mut packet = [0; OPUS_MAX_PACKET];
        for (i, frame) in frames.iter().enumerate() {
            let size = (self.encoder)
                .encode_float_to_slice(frame, &mut packet)
                .map_err(opus_error)?;
            self.encoded += OPUS_FRAME as u64;
            let (info, granule) = if end && i + 1 == whole {
                (PacketWriteEndInfo::EndStream, self.pre_skip + self.frames)
            } else {
                (PacketWriteEndInfo::NormalPacket, self.encoded)
            };
            (self.ogg)
                .write_packet(packet[..size].to_vec(), OGG_SERIAL as u32, info, granule)
                .map_err(|e| e.to_string())?;
        }
        self.samples.drain(..whole * 2 * OPUS_FRAME);
        Ok(())
    }
}

fn opus_error(error: ErrorCode) -> String {
    error.message().to_owned()
}

/// An MP3 file being written.
pub struct Mp3<W> {
    encoder: lame::Encoder<'static>,
    /// The samples clamped to full scale.
    samples: Vec<f32>,
    out: W,
    /// Where the file starts in `out`: its first frame is for the LAME tag.
    start: u64,
}

/// LAME, loaded once from the app's own folder, by its absolute path (beta design §4.1),
/// or why it could not be. Tests take it from beside the build, where
/// tools/build-lame.sh puts it.
pub fn lame() -> Result<&'static Lame, &'static str> {
    static LAME: OnceLock<Result<Lame, String>> = OnceLock::new();
    let lame = LAME.get_or_init(|| {
        if cfg!(test) {
            return lame::beside_the_build();
        }
        let exe = std::env::current_exe().map_err(|e| format!("the app's folder: {e}"))?;
        Lame::open(exe.parent().unwrap_or(&exe))
    });
    lame.as_ref().map_err(String::as_str)
}

impl<W: Write + Seek> Encoder<W> {
    /// Writes `interleaved` stereo frames, -1 to 1 at full scale.
    pub fn write(&mut self, interleaved: &[f32]) -> Result<(), String> {
        // An empty block would end a Vorbis stream.
        if interleaved.is_empty() {
            return Ok(());
        }
        match self {
            Self::Wav(wav) => interleaved
                .iter()
                .try_for_each(|&sample| wav.write_sample(sample))
                .map_err(|e| e.to_string()),
            Self::Flac(flac, samples) => {
                samples.clear();
                samples.extend(interleaved.iter().map(|&sample| {
                    (sample * FULL_SCALE_24)
                        .round()
                        .clamp(-FULL_SCALE_24, FULL_SCALE_24 - 1.0) as i32
                }));
                flac.write(samples).map_err(|e| e.to_string())
            }
            Self::Ogg(ogg, [left, right]) => {
                // Vorbis takes floats past full scale and plays them back clipped or not
                // as each decoder will, so an over-range stem is clipped here, as FLAC's
                // are; a mix never passes the limiter's ceiling, so it is unchanged.
                let frames = interleaved.as_chunks::<2>().0;
                left.clear();
                left.extend(frames.iter().map(|frame| frame[0].clamp(-1.0, 1.0)));
                right.clear();
                right.extend(frames.iter().map(|frame| frame[1].clamp(-1.0, 1.0)));
                ogg.encode_audio_block([&left[..], &right[..]])
                    .map_err(|e| e.to_string())
            }
            Self::Mp3(mp3) => {
                // LAME takes floats past full scale too, and its decoders play them back
                // as loud, so an over-range stem is clipped here, as in the other formats.
                mp3.samples.clear();
                (mp3.samples).extend(interleaved.iter().map(|sample| sample.clamp(-1.0, 1.0)));
                let frames = mp3.encoder.encode(&mp3.samples)?;
                mp3.out.write_all(frames).map_err(|e| e.to_string())
            }
            Self::Opus(opus) => {
                // Opus too takes floats past full scale, so an over-range stem is clipped
                // here, as in the other formats.
                (opus.samples).extend(interleaved.iter().map(|sample| sample.clamp(-1.0, 1.0)));
                opus.frames += (interleaved.len() / 2) as u64;
                opus.encode(false)
            }
        }
    }

    /// Ends the file. Not every encoder flushes `out` (FLAC's, OGG's and Opus's don't):
    /// give it `&mut` a writer and flush that after, so a failed last write fails the
    /// export.
    pub fn finish(self) -> Result<(), String> {
        match self {
            Self::Wav(wav) => wav.finalize().map_err(|e| e.to_string()),
            Self::Flac(flac, _) => flac.finalize().map_err(|e| e.to_string()),
            Self::Ogg(ogg, _) => ogg.finish().map(drop).map_err(|e| e.to_string()),
            Self::Mp3(mut mp3) => {
                let frames = mp3.encoder.flush()?;
                mp3.out.write_all(frames).map_err(|e| e.to_string())?;
                // LAME left the first frame blank for its tag, which tells decoders the
                // stream's length, delay and padding, so they play it back gapless.
                let tag = mp3.encoder.lame_tag();
                let out = &mut mp3.out;
                (out.seek(SeekFrom::Start(mp3.start))
                    .and_then(|_| out.write_all(&tag)))
                .map_err(|e| e.to_string())
            }
            Self::Opus(mut opus) => {
                // Silence as long as the encoder's delay brings the last frames out of it;
                // more, up to a whole frame, fills the last packet.
                let padded = (opus.frames + opus.pre_skip).next_multiple_of(OPUS_FRAME as u64);
                (opus.samples).resize(2 * (padded - opus.encoded) as usize, 0.0);
                opus.encode(true)
            }
        }
    }
}

/// The song's and the track's parts of a stem's name are each cut to this many bytes, so
/// the whole name stays far under the 255 every system allows.
const NAME_PART_BYTES: usize = 80;

/// What every engine playing a project shares: its compiled song, and each track's baked
/// instrument (none for a track without notes, which never sounds).
struct Setup {
    song: Arc<CompiledSong>,
    instruments: Vec<Option<Arc<BakedInstrument>>>,
}

impl Setup {
    fn new(project: &Project) -> Self {
        let mut baker = InstrumentBaker::new();
        let instruments = (project.tracks().iter())
            .map(|track| {
                let notes = !track.notes().is_empty();
                notes.then(|| Arc::new(baker.bake(&track.instrument)))
            })
            .collect();
        Self {
            song: Arc::new(project.compile(EXPORT_RATE as f32)),
            instruments,
        }
    }

    /// Where the song ends, in samples.
    fn end(&self) -> u64 {
        self.song.end()
    }

    /// An engine set to play `project`, of which this is the setup, from bar 1. Tracks
    /// play with their gain, pan, mute, solo and effects, through the returns and the
    /// master; the loop is ignored.
    fn player(&self, project: &Project) -> Offline {
        let sample_rate = EXPORT_RATE as f32;
        let mut offline = Offline::new(sample_rate);
        let any_solo = project.any_solo();
        let tracks = project.tracks().iter().zip(&self.instruments);
        for (slot, (track, inst)) in tracks.enumerate() {
            if let Some(inst) = inst {
                let inst = Arc::clone(inst);
                offline.send(Command::SetInstrument { slot, inst });
            }
            let strip = track.strip(any_solo, sample_rate);
            offline.send(Command::SetStrip { track: slot, strip });
        }
        for (bus, params) in project.return_params(sample_rate).into_iter().enumerate() {
            offline.send(Command::SetReturn { bus, params });
        }
        let params = project.master_params(sample_rate);
        offline.send(Command::SetMaster { params });
        offline.send(Command::SetSong(Arc::clone(&self.song)));
        offline.send(Command::Play);
        offline
    }
}

/// Renders `players` side by side, a chunk at a time, from bar 1 to the song's `end`,
/// then on until every voice and effect tail of all of them is silent (at most
/// [`MAX_TAIL_SECONDS`] more), so their files are all as long. Each one's frames go to
/// `write` with its place in `players`. The limiter's look-ahead (theirs all alike) is
/// made up for: its delay is dropped from the start and rendered at the end, so the
/// files start on the beat. `progress` gets the share of the song rendered so far, from
/// 0 to 1.
fn render_side_by_side(
    players: &mut [Offline],
    end: u64,
    progress: &AtomicU32,
    mut write: impl FnMut(usize, &[f32]) -> Result<(), String>,
) -> Result<(), String> {
    // The first frames out are the look-ahead's: none of the song yet.
    let latency = players.first().map_or(0, Offline::latency);
    let mut late = latency;
    let limit = end + MAX_TAIL_SECONDS * u64::from(EXPORT_RATE);
    let mut buffer = vec![0.0; 2 * CHUNK_FRAMES];
    let mut done = 0;
    while done < limit {
        let frames = (limit - done).min(CHUNK_FRAMES as u64) as usize;
        let dropped = late.min(frames);
        for (i, player) in players.iter_mut().enumerate() {
            let chunk = &mut buffer[..2 * frames];
            player.render_into(chunk);
            write(i, &chunk[2 * dropped..])?;
        }
        late -= dropped;
        done += frames as u64;
        let share = done.min(end) as f32 / end as f32;
        progress.store(share.to_bits(), Ordering::Relaxed);
        let silent = |p: &Offline| p.active_voices() == 0 && !p.effects_ringing();
        if done >= end && players.iter().all(silent) {
            break;
        }
    }
    // What the look-ahead still holds.
    for (i, player) in players.iter_mut().enumerate() {
        let rest = &mut buffer[..2 * (latency - late)];
        player.render_into(rest);
        write(i, rest)?;
    }
    Ok(())
}

/// Renders `project` from bar 1 to its end, then on until every voice and effect tail is
/// silent (at most [`MAX_TAIL_SECONDS`] more), into `out` as a file in `format`, through
/// the returns and the master, as [`render_side_by_side`] does. `progress` gets the share
/// of the song rendered so far, from 0 to 1. Returns the render's integrated loudness,
/// LUFS.
pub fn render<W: Write + Seek>(
    project: &Project,
    mut out: W,
    format: Format,
    progress: &AtomicU32,
) -> Result<f64, String> {
    if project
        .tracks()
        .iter()
        .all(|track| track.notes().is_empty())
    {
        return Err("the song has no notes".to_owned());
    }
    let setup = Setup::new(project);
    let player = setup.player(project);
    let mut file = format.writer(&mut out)?;
    let mut meter = Meter::new(EXPORT_RATE as f32);
    let mut energies = Vec::new();
    render_side_by_side(&mut [player], setup.end(), progress, |_, frames| {
        let (whole, _) = frames.as_chunks::<2>();
        energies.extend(whole.iter().filter_map(|&f| meter.push(f)));
        file.write(frames)
    })?;
    file.finish()?;
    out.flush().map_err(|e| e.to_string())?;
    Ok(loudness::integrated(&energies))
}

/// The tracks Export stems… writes, by their place in the song: those heard, with notes.
pub fn stem_tracks(project: &Project) -> Vec<usize> {
    let any_solo = project.any_solo();
    (project.tracks().iter().enumerate())
        .filter(|(_, t)| !t.mute && (t.solo || !any_solo) && !t.notes().is_empty())
        .map(|(i, _)| i)
        .collect()
}

/// Renders each of `project`'s `tracks` alone into its writer in `outs`, as files in
/// `format`: the track with its EQ, compressor and sends, and its own share of the reverb
/// and the delay, before the master's EQ, compressor, gain and limiter. They are rendered
/// side by side, so all are as long as the longest, and they add up to the mix before
/// the master. `progress` gets the share of the song rendered so far, from 0 to 1.
/// Returns each stem's peak, on its louder side, as rendered: over 1 it is over full
/// scale, which only WAV keeps.
pub fn render_stems<W: Write + Seek>(
    project: &Project,
    tracks: &[usize],
    mut outs: Vec<W>,
    format: Format,
    progress: &AtomicU32,
) -> Result<Vec<f32>, String> {
    if tracks.is_empty() {
        return Err("no track that is heard has notes".to_owned());
    }
    let (setup, mut players) = stem_players(project, tracks);
    let mut files = (outs.iter_mut())
        .map(|out| format.writer(out))
        .collect::<Result<Vec<_>, _>>()?;
    let mut peaks = vec![0.0_f32; tracks.len()];
    render_side_by_side(&mut players, setup.end(), progress, |i, frames| {
        peaks[i] = frames.iter().fold(peaks[i], |peak, s| peak.max(s.abs()));
        files[i].write(frames)
    })?;
    files.into_iter().try_for_each(Encoder::finish)?;
    (outs.iter_mut())
        .try_for_each(Write::flush)
        .map_err(|e| e.to_string())?;
    Ok(peaks)
}

/// What to tell of the stems that peak over full scale, given each stem's label
/// (`03 Bass`) and peak: nothing in WAV, whose floats keep them whole; in the other
/// formats they are clipped, so each is named with its peak.
fn clipping_notice(format: Format, labels: &[String], peaks: &[f32]) -> Option<String> {
    if format == Format::Wav {
        return None;
    }
    let over: Vec<(&String, f32)> = (labels.iter().zip(peaks.iter().copied()))
        .filter(|&(_, peak)| peak > 1.0)
        .collect();
    let db = |peak: f32| format!("{:+.1} dBFS", 20.0 * peak.log10());
    let clipped = match over.as_slice() {
        [] => return None,
        [(label, peak)] => format!("Stem {label} peaks at {} and is clipped", db(*peak)),
        several => {
            let named: Vec<String> = (several.iter())
                .map(|(label, peak)| format!("{label} ({})", db(*peak)))
                .collect();
            let named = named.join(", ");
            format!("Stems {named} peak over full scale and are clipped")
        }
    };
    Some(format!(
        "{clipped}; export stems as WAV to keep them whole."
    ))
}

/// The engines for `project`'s stems of `tracks`, each playing only its track, before
/// the master, all sharing one setup, which comes with them.
fn stem_players(project: &Project, tracks: &[usize]) -> (Setup, Vec<Offline>) {
    let setup = Setup::new(project);
    let players = (tracks.iter())
        .map(|&track| {
            let mut player = setup.player(project);
            player.leave_out_master();
            player.voice_only(track);
            player
        })
        .collect();
    (setup, players)
}

/// The file name, without its extension, of the stem of track `index` (from 0), named
/// `track`, in the song named `song`: `<song> - <nn> <track>`, `nn` the track's number
/// in the song. Both names are made safe on Windows, macOS and Linux by [`safe_part`];
/// a song name Windows reserves for a device gets a `_` before it. The track's number
/// tells apart tracks of the same name.
pub fn stem_name(song: &str, index: usize, track: &str) -> String {
    let mut song = safe_part(song, "Untitled");
    // Windows reserves these names before any extension, whatever their case.
    let stem = song.split('.').next().unwrap_or_default().trim_end();
    let upper = stem.to_uppercase();
    let numbered = |prefix| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|n: &str| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    };
    let reserved = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&upper.as_str())
        || numbered("COM")
        || numbered("LPT");
    if reserved {
        song.insert(0, '_');
    }
    format!("{song} - {:02} {}", index + 1, safe_part(track, "Track"))
}

/// `name` as part of a file name every system takes: spaces and dots are trimmed from
/// both ends (Windows drops them at the end, and a leading dot hides a file); the
/// characters Windows, macOS or Linux refuse, and control characters, become `_`; it is
/// cut to [`NAME_PART_BYTES`] at a character's edge. Left empty, it is `fallback`.
fn safe_part(name: &str, fallback: &str) -> String {
    let edges = |c: char| c.is_whitespace() || c == '.';
    let refused = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    let replaced: String = (name.trim_matches(edges).chars())
        .map(|c| if refused(c) { '_' } else { c })
        .collect();
    let cut = replaced[..replaced.floor_char_boundary(NAME_PART_BYTES)].trim_end_matches(edges);
    if cut.is_empty() {
        fallback.to_owned()
    } else {
        cut.to_owned()
    }
}

/// What an export that ended well tells.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    /// The mix's integrated loudness, LUFS; stems aren't measured.
    pub loudness: Option<f64>,
    /// A notice to show, of stems clipped.
    pub notice: Option<String>,
}

/// An export running on its own thread: the mix, or the stems.
pub struct Export {
    /// The mix's file, or the stems' folder.
    path: PathBuf,
    /// How many stems it writes; `None` for the mix.
    stems: Option<usize>,
    progress: Arc<AtomicU32>,
    result: Receiver<Result<Exported, String>>,
}

impl Export {
    /// Starts exporting `project` to `path` in `format`, through a temporary file, so an
    /// error leaves an existing file at `path` as it was. `ctx` repaints when the export
    /// ends.
    pub fn start(project: Project, format: Format, path: PathBuf, ctx: &Context) -> Self {
        let file = path.clone();
        Self::spawn(path, None, ctx, move |progress| {
            let mut lufs = None;
            replace_file::write(&file, |out| {
                lufs = Some(render(&project, BufWriter::new(out), format, progress)?);
                Ok(())
            })?;
            Ok(Exported {
                loudness: lufs,
                notice: None,
            })
        })
    }

    /// Starts exporting a stem of each of `project`'s heard tracks with notes into
    /// `folder`, in `format`, named after the song, `song`, by [`stem_name`]. Each goes
    /// through a temporary file, and they replace files of the same names all or none
    /// ([`replace_file::write_all`]); nothing else in the folder is touched. Its outcome
    /// tells of stems clipped in a format other than WAV ([`clipping_notice`]). `ctx`
    /// repaints when the export ends.
    pub fn start_stems(
        project: Project,
        format: Format,
        folder: PathBuf,
        song: &str,
        ctx: &Context,
    ) -> Self {
        let tracks = stem_tracks(&project);
        let paths: Vec<PathBuf> = (tracks.iter())
            .map(|&i| {
                let name = stem_name(song, i, &project.tracks()[i].name);
                folder.join(name + format.extension())
            })
            .collect();
        let labels: Vec<String> = (tracks.iter())
            .map(|&i| format!("{:02} {}", i + 1, project.tracks()[i].name))
            .collect();
        Self::spawn(folder, Some(tracks.len()), ctx, move |progress| {
            let mut peaks = Vec::new();
            replace_file::write_all(&paths, |files| {
                let outs = files.into_iter().map(BufWriter::new).collect();
                peaks = render_stems(&project, &tracks, outs, format, progress)?;
                Ok(())
            })?;
            Ok(Exported {
                loudness: None,
                notice: clipping_notice(format, &labels, &peaks),
            })
        })
    }

    /// Runs `export` on its own thread, giving it the progress to keep.
    fn spawn(
        path: PathBuf,
        stems: Option<usize>,
        ctx: &Context,
        export: impl FnOnce(&AtomicU32) -> Result<Exported, String> + Send + 'static,
    ) -> Self {
        let progress = Arc::new(AtomicU32::new(0));
        let (send, result) = mpsc::channel();
        let (worker_progress, ctx) = (Arc::clone(&progress), ctx.clone());
        std::thread::spawn(move || {
            let written = export(&worker_progress);
            // Fails only if the app closed meanwhile.
            let _ = send.send(written);
            ctx.request_repaint();
        });
        Self {
            path,
            stems,
            progress,
            result,
        }
    }

    /// The mix's file, or the stems' folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How many stems it writes; `None` for the mix.
    pub fn stems(&self) -> Option<usize> {
        self.stems
    }

    /// The share of the song rendered so far, from 0 to 1.
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed))
    }

    /// The outcome, once the export has ended.
    pub fn finished(&self) -> Option<Result<Exported, String>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the export stopped".to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use synth_core::automation::Param;
    use synth_core::curve::{Curve, Interp, Point};
    use synth_core::effects::{DelayTime, LowCut, Peak, QUIET_LEVEL};
    use synth_core::engine::CLIP_KNEE;
    use synth_core::envelope::{Envelope, Sustain};
    use synth_core::file::{project_from_bytes, project_from_json};
    use synth_core::instrument::{Instrument, Sound};
    use synth_core::mix::ExtraReturn;
    use synth_core::song::{BAR, Note, PPQ, Track};
    use synth_core::swing::{Swing, SwingUnit};

    use super::*;
    use crate::presets;

    fn preset(name: &str) -> Instrument {
        let presets = presets::built_in();
        presets.into_iter().find(|p| p.name == name).unwrap()
    }

    /// Two bars of piano chords over a bass line, with snare and hi-hat noise, looping
    /// over the first bar; the piano's gain and pan automated, the drums' gains taking back
    /// what the Library adds to them.
    fn song() -> Project {
        let mut p = Project::default();
        assert!(p.set_tempo(0, 110.0));
        assert!(p.set_loop_range(Some((0, BAR))));
        *p.track_mut(0).unwrap() = Track::new("Piano", preset("Piano-ish"));
        for (name, sound) in [("Bass", "Bass"), ("Snare", "Snare"), ("Hats", "Hi-hat")] {
            p.add_track(Track::new(name, preset(sound))).unwrap();
        }
        for bar in 0..2 {
            let at = bar * BAR;
            for key in [60, 64, 67] {
                p.track_mut(0)
                    .unwrap()
                    .add_note(Note::new(at, BAR, key + 2 * bar as u8));
            }
            p.track_mut(1).unwrap().add_note(Note::new(at, 2 * PPQ, 36));
            p.track_mut(2)
                .unwrap()
                .add_note(Note::new(at + PPQ, PPQ / 2, 38));
            for eighth in 0..8 {
                p.track_mut(3)
                    .unwrap()
                    .add_note(Note::new(at + eighth * PPQ / 2, PPQ / 4, 42));
            }
        }
        p.track_mut(1).unwrap().pan = -0.3;
        // The mix as before the Library played its drums louder (#249).
        p.track_mut(2).unwrap().gain_db = -7.2;
        p.track_mut(3).unwrap().gain_db = -8.3;
        for (tick, db, pan) in [
            (PPQ / 3, -9.0, -0.6),
            (BAR + 70, 0.0, 0.4),
            (2 * BAR, -4.0, 0.0),
        ] {
            assert!(p.set_point(0, Param::Gain, tick, db));
            assert!(p.set_point(0, Param::Pan, tick, pan));
        }
        p
    }

    fn export(project: &Project) -> Vec<u8> {
        export_as(project, Format::Wav)
    }

    fn export_as(project: &Project, format: Format) -> Vec<u8> {
        let progress = AtomicU32::new(0);
        let mut out = Cursor::new(Vec::new());
        render(project, &mut out, format, &progress).unwrap();
        assert_eq!(f32::from_bits(progress.load(Ordering::Relaxed)), 1.0);
        out.into_inner()
    }

    /// The loudness an export gives is its file's.
    #[test]
    fn an_export_gives_the_loudness_of_its_file() {
        let p = with_every_effect(song());
        let mut out = Cursor::new(Vec::new());
        let given = render(&p, &mut out, Format::Wav, &AtomicU32::new(0)).unwrap();
        let frames = decode(out.into_inner(), Format::Wav);
        let heard = loudness::of(&frames, EXPORT_RATE as f32);
        assert!(given.is_finite() && given < -3.0, "{given}");
        assert!((given - heard).abs() < 0.01, "{given} against {heard}");
    }

    /// A file's frames as a player decodes them, checking that it is stereo at
    /// [`EXPORT_RATE`].
    fn decode(bytes: Vec<u8>, format: Format) -> Vec<[f32; 2]> {
        if format == Format::Opus {
            return decode_opus(bytes);
        }
        use symphonia::core::codecs::audio::AudioDecoderOptions;
        use symphonia::core::formats::probe::Hint;
        use symphonia::core::formats::{FormatOptions, TrackType};
        use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
        use symphonia::core::meta::MetadataOptions;

        let stream = MediaSourceStream::new(
            Box::new(Cursor::new(bytes)),
            MediaSourceStreamOptions::default(),
        );
        let mut hint = Hint::new();
        hint.with_extension(&format.extension()[1..]);
        let options = (FormatOptions::default(), MetadataOptions::default());
        let mut file = symphonia::default::get_probe()
            .probe(&hint, stream, options.0, options.1)
            .unwrap();
        let track = file.default_track(TrackType::Audio).unwrap();
        let params = track.codec_params.as_ref().unwrap().audio().unwrap();
        assert_eq!(params.sample_rate, Some(EXPORT_RATE));
        assert_eq!(params.channels.as_ref().map(|c| c.count()), Some(2));
        let mut decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .unwrap();
        let (mut planes, mut frames): (Vec<Vec<f32>>, Vec<[f32; 2]>) = Default::default();
        while let Some(packet) = file.next_packet().unwrap() {
            decoder
                .decode(&packet)
                .unwrap()
                .copy_to_vecs_planar(&mut planes);
            frames.extend(planes[0].iter().zip(&planes[1]).map(|(&l, &r)| [l, r]));
        }
        frames
    }

    /// An Ogg Opus file's frames as libopus decodes them (symphonia has no Opus decoder):
    /// the pre-skip dropped and the end trimmed at the last page's granule position, as
    /// players do (RFC 7845 §4), checking that it is stereo at [`EXPORT_RATE`] and that
    /// each header ends its page.
    fn decode_opus(bytes: Vec<u8>) -> Vec<[f32; 2]> {
        use opusic_c::Decoder;
        let mut ogg = ogg::PacketReader::new(Cursor::new(bytes));
        let head = ogg.read_packet_expected().unwrap();
        assert_eq!(head.data[..10], *b"OpusHead\x01\x02");
        assert_eq!(head.data[12..16], EXPORT_RATE.to_le_bytes());
        let pre_skip = usize::from(u16::from_le_bytes([head.data[10], head.data[11]]));
        let tags = ogg.read_packet_expected().unwrap();
        assert_eq!(tags.data[..8], *b"OpusTags");
        assert!(head.last_in_page() && tags.last_in_page());
        let mut decoder = Decoder::new(Channels::Stereo, SampleRate::Hz48000).unwrap();
        let (mut frames, mut end, mut pages) = (Vec::new(), None, 0);
        // Room for the most an Opus packet holds, 120 ms.
        let mut decoded = [[0.0; 2]; 5_760];
        while let Some(packet) = ogg.read_packet().unwrap() {
            assert!(end.is_none(), "nothing after the stream's end");
            // Not `decode_float_to_vec`, which counts stereo frames as samples.
            let room = decoded.as_flattened_mut();
            let n = (decoder.decode_float_to_slice(&packet.data, room, false)).unwrap();
            frames.extend_from_slice(&decoded[..n]);
            // Every page before the last is stamped with the frames ended on it and
            // before, pre-skip included, which players seek by (RFC 7845 §4).
            if packet.last_in_page() && !packet.last_in_stream() {
                assert_eq!(packet.absgp_page() as usize, frames.len(), "page granule");
                pages += 1;
            }
            end = packet
                .last_in_stream()
                .then(|| packet.absgp_page() as usize);
        }
        assert!(pages > 0, "audio on more than one page");
        frames.drain(end.unwrap()..);
        frames.drain(..pre_skip);
        frames
    }

    /// The file's spec and its frames.
    fn read(bytes: &[u8]) -> (WavSpec, Vec<[f32; 2]>) {
        let mut reader = hound::WavReader::new(bytes).unwrap();
        let spec = reader.spec();
        let samples: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
        (spec, samples.as_chunks::<2>().0.to_vec())
    }

    fn song_end(p: &Project) -> usize {
        p.compile(EXPORT_RATE as f32).end() as usize
    }

    #[test]
    fn the_export_plays_through_the_master_gain() {
        // A note of Init, far below the clipper, at 0 dB and then at −6 dB.
        let mut p = Project::default();
        let track = p.track_mut(0).unwrap();
        track.add_note(Note::new(0, PPQ, 60)).unwrap();
        let (_, full) = read(&export(&p));
        p.set_master_gain_db(-6.0);
        let gain = p.master_params(EXPORT_RATE as f32).gain;
        let (_, lower) = read(&export(&p));
        assert!(full.iter().flatten().any(|&s| s != 0.0));
        assert_eq!(lower.len(), full.len());
        for (l, f) in lower.iter().flatten().zip(full.iter().flatten()) {
            assert_eq!(*l, gain * f);
        }
    }

    #[test]
    fn exporting_twice_gives_identical_files() {
        let p = song();
        let first = export(&p);
        assert!(first == export(&p), "byte-identical");
        let (spec, frames) = read(&first);
        assert_eq!((spec.channels, spec.sample_rate), (2, EXPORT_RATE));
        assert_eq!(
            (spec.bits_per_sample, spec.sample_format),
            (32, SampleFormat::Float)
        );
        assert!(
            frames
                .iter()
                .flatten()
                .all(|s| s.is_finite() && s.abs() <= 1.0)
        );
    }

    #[test]
    fn each_format_decodes_to_the_wav_render_and_exports_byte_identically_twice() {
        let p = song();
        let (_, wav) = read(&export(&p));
        let power = |frames: &[[f32; 2]]| frames.iter().flatten().map(|s| s * s).sum::<f32>();
        for format in [Format::Flac, Format::Ogg, Format::Opus] {
            let first = export_as(&p, format);
            assert!(first == export_as(&p, format), "{format:?} byte-identical");
            let decoded = decode(first, format);
            assert_eq!(decoded.len(), wav.len(), "{format:?} length");
            if format == Format::Flac {
                // Exactly the render at 24 bits.
                let to_24_bit = |s: f32| (s * FULL_SCALE_24).round() / FULL_SCALE_24;
                let wav_24: Vec<[f32; 2]> = wav.iter().map(|f| f.map(to_24_bit)).collect();
                assert!(decoded == wav_24, "FLAC is the render at 24 bits");
            } else {
                let error: Vec<[f32; 2]> = (decoded.iter().zip(&wav))
                    .map(|(d, w)| [d[0] - w[0], d[1] - w[1]])
                    .collect();
                let snr_db = 10.0 * (power(&wav) / power(&error)).log10();
                // Opus at 160 kbps keeps less of the waveform than Vorbis at quality 6:
                // 21.1 dB against 25.6, and 13 a sample late or early.
                let floor = if format == Format::Opus { 17.0 } else { 20.0 };
                assert!(snr_db > floor, "{format:?} is {snr_db} dB above its error");
            }
        }
    }

    /// The formats whose tests run anywhere: all but MP3, whose need LAME.
    const WITHOUT_LAME: [Format; 4] = [Format::Wav, Format::Flac, Format::Ogg, Format::Opus];

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn mp3_decodes_to_the_wav_render_gaplessly_and_exports_byte_identically_twice() {
        let p = song();
        let (_, wav) = read(&export(&p));
        let first = export_as(&p, Format::Mp3);
        assert!(first == export_as(&p, Format::Mp3), "byte-identical");
        // No ID3 tag: the file starts with its first frame, MPEG-1 layer III at 320 kbps
        // and 48 kHz, which holds the LAME tag ("Info" for constant bitrate).
        assert_eq!(first[..3], [0xFF, 0xFB, 0xE4]);
        assert!(first[..960].windows(9).any(|w| w == b"LAME3.100"));
        assert!(!first.windows(3).any(|w| w == b"ID3" || w == b"TAG"));
        // The tag's delay and padding make the decode exactly the render's length, and
        // in line with it: not a sample early or late.
        let decoded = decode(first, Format::Mp3);
        assert_eq!(decoded.len(), wav.len(), "length");
        let alike = |lag: usize| -> f32 {
            (decoded[lag..].iter().zip(&wav))
                .map(|(d, w)| d[0] * w[0] + d[1] * w[1])
                .sum()
        };
        let best = (0..8).max_by(|&a, &b| alike(a).total_cmp(&alike(b)));
        assert_eq!(best, Some(0), "the decode lines up with the render");
        let early = (1..8).map(|lag| {
            (wav[lag..].iter().zip(&decoded))
                .map(|(w, d)| d[0] * w[0] + d[1] * w[1])
                .sum::<f32>()
        });
        assert!(early.into_iter().all(|e| e < alike(0)), "not early either");
        let power = |frames: &[[f32; 2]]| frames.iter().flatten().map(|s| s * s).sum::<f32>();
        let error: Vec<[f32; 2]> = (decoded.iter().zip(&wav))
            .map(|(d, w)| [d[0] - w[0], d[1] - w[1]])
            .collect();
        let snr_db = 10.0 * (power(&wav) / power(&error)).log10();
        assert!(snr_db > 20.0, "MP3 is {snr_db} dB above its error");
    }

    /// `p` with every effect on: on each track a low cut, a peak, the compressor and both
    /// sends; a delay following the tempo, ping-ponging; and the master's EQ, compressor
    /// and limiter, its gain up to drive the limiter.
    fn with_every_effect(mut p: Project) -> Project {
        for i in 0..p.tracks().len() {
            let track = p.track_mut(i).unwrap();
            track.eq.low_cut = LowCut {
                on: true,
                freq_hz: 60.0,
            };
            (track.eq.peak.freq_hz, track.eq.peak.gain_db) = (2_000.0, 6.0);
            track.compressor.on = true;
            track.compressor.params.threshold_db = -24.0;
            track.sends_db = [-6.0, -9.0];
        }
        let mut returns = *p.returns();
        returns.delay.params.ping_pong = true;
        returns.delay.params.time = DelayTime::Note(0.1875);
        returns.reverb.level_db = -3.0;
        assert!(p.set_returns(returns));
        let mut master = *p.master_bus();
        master.eq.high_shelf.gain_db = 3.0;
        master.compressor.on = true;
        master.compressor.params.ratio = 2.0;
        assert!(p.set_master_bus(master));
        p.set_master_gain_db(9.0);
        p
    }

    /// Sounds from a note's very first sample: a triangle starting at its peak, at once.
    fn pluck() -> Instrument {
        let mut sound = Sound::init();
        let linear = |points: &[(f32, f32)]| {
            let points = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
            Curve::new(points, vec![Interp::Linear; 2]).unwrap()
        };
        *sound.wave_mut(0).unwrap() = linear(&[(0.0, 1.0), (0.5, -1.0), (1.0, 1.0)]).into();
        let amp = linear(&[(0.0, 1.0), (0.1, 1.0), (0.2, 0.0)]);
        sound.amp = Envelope::new(amp, Some(Sustain::Point(1))).unwrap();
        Instrument::new("Pluck", sound)
    }

    #[test]
    fn an_export_with_effects_starts_on_the_beat_rings_on_and_is_identical_twice() {
        // The song a bar later, with a pluck on its first beat.
        let mut plain = song();
        assert!(plain.insert_bars(0, 1));
        let mut pluck = Track::new("Pluck", pluck());
        pluck.add_note(Note::new(BAR, PPQ, 72)).unwrap();
        plain.add_track(pluck).unwrap();
        let p = with_every_effect(plain.clone());
        let first = export(&p);
        assert!(first == export(&p), "byte-identical");
        let (_, frames) = read(&first);
        let onset = p.tempo().map(EXPORT_RATE as f32).sample(BAR) as usize;
        assert!(frames[..onset].iter().flatten().all(|&s| s == 0.0));
        assert!(frames[onset].iter().all(|&s| s != 0.0), "on the beat");
        assert!(frames.iter().flatten().all(|s| s.abs() <= CLIP_KNEE));
        // Without effects the file ends at the song's end, 4.3 s after the notes' releases;
        // with them, the reverb's tail rings on past it, though by then under −120 dBFS.
        let (_, dry) = read(&export(&plain));
        let past_it = &frames[dry.len()..];
        assert!(past_it.iter().flatten().any(|s| s.abs() >= QUIET_LEVEL));
    }

    #[test]
    fn an_export_plays_each_note_where_the_tempo_changes_put_it() {
        // A pluck on bar 3's first beat, after the tempo halves at bar 2.
        let mut p = Project::default();
        let mut pluck = Track::new("Pluck", pluck());
        pluck.add_note(Note::new(2 * BAR, PPQ, 72)).unwrap();
        *p.track_mut(0).unwrap() = pluck;
        assert!(p.set_tempo(BAR, 60.0));
        let (_, frames) = read(&export(&p));
        // At 48 kHz, bar 1 at 120 BPM is 96 000 samples, and bar 2 at 60 is 192 000.
        let onset = 96_000 + 192_000;
        assert!(frames[..onset].iter().flatten().all(|&s| s == 0.0));
        assert!(frames[onset].iter().all(|&s| s != 0.0), "on the beat");
    }

    #[test]
    fn an_export_plays_each_note_where_a_tempo_ramp_puts_it() {
        // A pluck on bar 2's second beat, after 60 BPM glides to 120 over bar 1: 4 · ln 2
        // seconds, then half a second.
        let mut p = Project::default();
        let mut pluck = Track::new("Pluck", pluck());
        pluck.add_note(Note::new(BAR + PPQ, PPQ, 72)).unwrap();
        *p.track_mut(0).unwrap() = pluck;
        assert!(p.set_tempo(0, 60.0) && p.set_tempo(BAR, 120.0));
        assert!(p.set_tempo_ramp(0, true));
        let (_, frames) = read(&export(&p));
        let onset = (48_000.0 * (4.0 * 2_f64.ln() + 0.5)).round() as usize;
        assert!(frames[..onset].iter().flatten().all(|&s| s == 0.0));
        assert!(frames[onset].iter().all(|&s| s != 0.0), "on the beat");
    }

    #[test]
    fn a_swung_song_exports_and_stems_each_note_where_the_swing_puts_it() {
        // A pluck on the first beat's second 8th: at 62.5 % it plays at tick 600, not 480.
        let mut p = Project::default();
        let mut pluck = Track::new("Pluck", pluck());
        pluck.add_note(Note::new(PPQ / 2, PPQ / 2, 72)).unwrap();
        *p.track_mut(0).unwrap() = pluck;
        p.set_swing(Some(Swing {
            unit: SwingUnit::Eighths,
            amount: 0.625,
        }));
        let onset = p.tempo().map(EXPORT_RATE as f32).sample(600) as usize;
        let (_, mix) = read(&export(&p));
        let (_, stem) = read(&export_stems(&p)[0]);
        for (frames, what) in [(mix, "mix"), (stem, "stem")] {
            assert!(
                frames[..onset].iter().flatten().all(|&s| s == 0.0),
                "{what}"
            );
            assert!(
                frames[onset].iter().all(|&s| s != 0.0),
                "{what}: on the swung 8th"
            );
        }
    }

    #[test]
    fn send_and_brightness_lanes_export_and_stem_as_the_settings_they_hold() {
        use synth_core::instrument::{FilterMode, ToneFilter};
        // The piano through a 1.5 kHz low-pass, a third return, sent nothing by the knobs.
        let mut p = song();
        let mut piano = (*p.tracks()[0].instrument).clone();
        piano.filter = Some(ToneFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 1_500.0,
            resonance: 0.2,
            key_track: 0.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        p.track_mut(0).unwrap().instrument = Arc::new(piano);
        let mut returns = *p.returns();
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(p.set_returns(returns));
        // Each lane holds one value from its point at bar 1 on: as the knob set there.
        let mut knobs = p.clone();
        let track = knobs.track_mut(0).unwrap();
        (track.sends_db[1], track.extra_sends_db[0]) = (-6.0, -12.0);
        let mut moved = (*track.instrument).clone();
        moved.filter.as_mut().unwrap().cutoff_hz *= 2_f32.powf(-1.5);
        track.instrument = Arc::new(moved);
        let mut lanes = p.clone();
        for (param, value) in [
            (Param::Send(1), -6.0),
            (Param::Send(2), -12.0),
            (Param::Brightness, -1.5),
        ] {
            assert!(lanes.set_point(0, param, 0, value));
        }
        let decoded = |p: &Project| {
            let mix = read(&export(p)).1;
            let stems = export_stems(p)
                .iter()
                .map(|s| read(s).1)
                .collect::<Vec<_>>();
            (mix, stems)
        };
        let ((mix, stems), (want, want_stems)) = (decoded(&lanes), decoded(&knobs));
        assert!(decoded(&p).0 != want, "the lanes' settings are heard");
        let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            assert_eq!(a.len(), b.len());
            (a.iter().flatten().zip(b.iter().flatten()))
                .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()))
        };
        assert!(apart(&mix, &want) < 1e-4, "the mix: {}", apart(&mix, &want));
        for (i, (stem, want)) in stems.iter().zip(&want_stems).enumerate() {
            assert!(apart(stem, want) < 1e-4, "stem {i}: {}", apart(stem, want));
        }
    }

    #[test]
    fn lfo_lanes_export_and_stem_as_the_knobs_they_hold() {
        use synth_core::lfo::{self, Lfo, LfoRate, LfoSync, LfoTarget};
        // The piano's LFOs: a vibrato in Hz and a tremolo in Tempo following the beat; the
        // lanes hold other rates and depths from the start, played as the knobs set there.
        let mut p = song();
        let mut piano = (*p.tracks()[0].instrument).clone();
        piano.voice.lfos = [
            Some(Lfo::default()),
            Some(Lfo {
                rate: LfoRate::Note(0.25),
                depth: 3.0,
                target: LfoTarget::Volume,
                sync: LfoSync::Beat,
                ..Lfo::default()
            }),
        ];
        p.track_mut(0).unwrap().instrument = Arc::new(piano.clone());
        let set = [(LfoRate::Hz(7.5), 60.0), (LfoRate::Note(0.125), 9.0)];
        let mut knobs = p.clone();
        for (lfo, (rate, depth)) in piano.voice.lfos.iter_mut().zip(set) {
            let lfo = lfo.as_mut().unwrap();
            (lfo.rate, lfo.depth) = (rate, depth);
        }
        knobs.track_mut(0).unwrap().instrument = Arc::new(piano.clone());
        let mut lanes = p.clone();
        for (n, ((rate, depth), lfo)) in set.into_iter().zip(&piano.voice.lfos).enumerate() {
            let target = lfo.unwrap().target;
            let n = n as u8;
            assert!(lanes.set_point(0, Param::LfoRate(n), 0, lfo::rate_place(rate)));
            let place = lfo::depth_place(depth, target);
            assert!(lanes.set_point(0, Param::LfoDepth(n), 0, place));
        }
        let decoded = |p: &Project| {
            let mix = read(&export(p)).1;
            let stems = export_stems(p)
                .iter()
                .map(|s| read(s).1)
                .collect::<Vec<_>>();
            (mix, stems)
        };
        let ((mix, stems), (want, want_stems)) = (decoded(&lanes), decoded(&knobs));
        assert!(decoded(&p).0 != want, "the knobs' settings are heard");
        let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            assert_eq!(a.len(), b.len());
            (a.iter().flatten().zip(b.iter().flatten()))
                .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()))
        };
        assert!(apart(&mix, &want) < 1e-4, "the mix: {}", apart(&mix, &want));
        for (i, (stem, want)) in stems.iter().zip(&want_stems).enumerate() {
            assert!(apart(stem, want) < 1e-4, "stem {i}: {}", apart(stem, want));
        }
    }

    #[test]
    fn a_master_volume_lane_exports_as_the_fader_it_holds_and_leaves_the_stems_alone() {
        use synth_core::automation::BusParam;
        // A line holding −9 dB from the start plays as the fader set there; the stems,
        // before the master, don't change.
        let p = song();
        let mut fader = p.clone();
        fader.set_master_gain_db(-9.0);
        let mut lane = p.clone();
        assert!(lane.set_bus_point(BusParam::MasterGain, 0, -9.0));
        let (mix, want) = (read(&export(&lane)).1, read(&export(&fader)).1);
        assert!(read(&export(&p)).1 != want, "the fader is heard");
        assert_eq!(mix.len(), want.len());
        let apart = (mix.iter().flatten().zip(want.iter().flatten()))
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(apart < 1e-5, "{apart}");
        assert_eq!(export_stems(&lane), export_stems(&p));
    }

    #[test]
    fn swing_off_or_straight_exports_byte_identically() {
        let mut p = song();
        let plain = export(&p);
        let eighths = |amount| {
            Some(Swing {
                unit: SwingUnit::Eighths,
                amount,
            })
        };
        p.set_swing(eighths(0.5));
        assert!(export(&p) == plain, "50 % is straight");
        p.set_swing(eighths(0.66));
        assert!(export(&p) != plain, "66 % moves the off-beat hi-hats");
        p.set_swing(None);
        assert!(export(&p) == plain, "off");
    }

    /// How long `frames` run on after their last sound above −140 dBFS, in seconds.
    fn after_last_sound(frames: &[[f32; 2]]) -> f32 {
        let loud = |frame: &[f32; 2]| frame.iter().any(|s| s.abs() >= QUIET_LEVEL);
        let last = frames.iter().rposition(loud).unwrap();
        (frames.len() - 1 - last) as f32 / EXPORT_RATE as f32
    }

    /// The last beat of a one-bar song.
    const LAST_BEAT: u32 = BAR - PPQ;

    /// A pluck on the last beat of a one-bar song, ending on its end.
    fn one_pluck() -> Project {
        let mut p = Project::default();
        let track = p.track_mut(0).unwrap();
        *track = Track::new("Pluck", pluck());
        track.add_note(Note::new(LAST_BEAT, PPQ, 72)).unwrap();
        assert!(p.set_length(BAR));
        p
    }

    #[test]
    fn an_export_through_a_short_delay_ends_with_its_last_echo() {
        // Echoes every 50 ms, each 9 dB down: under −140 dBFS within a second, while the
        // delay's lines hold 2.7 s.
        let mut p = one_pluck();
        p.track_mut(0).unwrap().sends_db[1] = 0.0;
        let mut returns = *p.returns();
        returns.delay.params.time = DelayTime::Ms(50.0);
        assert!(p.set_returns(returns));
        let (_, frames) = read(&export(&p));
        let after = after_last_sound(&frames);
        assert!(after <= 0.1, "{after} s after the last echo");
    }

    #[test]
    fn a_muted_tracks_ringing_eq_leaves_no_silence_at_the_end() {
        // A muted pluck low down, whose EQ rings at 20 Hz for over 10 s after its note.
        let mut p = one_pluck();
        let mut muted = Track::new("Muted", pluck());
        muted.add_note(Note::new(LAST_BEAT, PPQ, 24)).unwrap();
        muted.mute = true;
        muted.eq.peak = Peak {
            freq_hz: 20.0,
            gain_db: 24.0,
            q: 18.0,
        };
        p.add_track(muted).unwrap();
        let (_, frames) = read(&export(&p));
        let after = after_last_sound(&frames);
        assert!(after <= 0.1, "{after} s after the last sound");
    }

    #[test]
    fn a_heard_tracks_ringing_eq_ends_the_file_soon_after_its_ring() {
        // A 50 Hz notch with Q 10, on a pluck low down: its filters hold nothing exactly
        // only seconds after its ring falls under −140 dBFS. The file ends within a chunk
        // (0.1 s) of the filters falling under it, a few dB behind the ring (measured
        // 0.12 s after the last sound).
        let mut p = one_pluck();
        let mut notched = Track::new("Notched", pluck());
        notched.add_note(Note::new(LAST_BEAT, PPQ, 24)).unwrap();
        notched.eq.peak = Peak {
            freq_hz: 50.0,
            gain_db: -24.0,
            q: 10.0,
        };
        p.add_track(notched).unwrap();
        let (_, frames) = read(&export(&p));
        let after = after_last_sound(&frames);
        assert!(after <= 0.2, "{after} s after the last sound");
    }

    #[test]
    fn the_file_runs_from_bar_1_past_the_loop_to_the_songs_end_and_its_tails() {
        let mut p = song();
        // The chords of bar 2 end on the song's end, and their releases ring past it.
        assert!(p.set_length(2 * BAR));
        let (_, frames) = read(&export(&p));
        let end = song_end(&p);
        // Past the end, until the releases go silent within a chunk.
        assert!(frames.len() > end && frames.len() < end + EXPORT_RATE as usize);
        let at = |tick| p.tempo().map(EXPORT_RATE as f32).sample(tick) as usize;
        let loud =
            |range: std::ops::Range<usize>| frames[range].iter().flatten().any(|s| s.abs() > 0.01);
        assert!(loud(0..at(PPQ)), "the first beat");
        assert!(
            loud(at(BAR + PPQ)..at(2 * BAR)),
            "the second bar, after the loop's end"
        );
        assert_eq!(frames.last(), Some(&[0.0, 0.0]), "the tails have ended");
    }

    #[test]
    fn the_file_runs_to_the_songs_end_however_early_its_last_note() {
        let mut p = song();
        assert!(p.set_length(8 * BAR));
        let (_, frames) = read(&export(&p));
        let end = p.tempo().map(EXPORT_RATE as f32).sample(8 * BAR) as usize;
        assert!(frames.len() >= end, "8 bars, though the notes stop after 2");
    }

    #[test]
    fn tails_are_cut_10_s_after_the_songs_end() {
        let mut p = Project::default();
        let mut pad = Sound::init();
        let points = [(0.0, 0.0), (0.01, 1.0), (30.0, 0.0)];
        let curve = Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear; 2],
        )
        .unwrap();
        pad.amp = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
        p.track_mut(0).unwrap().instrument = Arc::new(Instrument::new("Pad", pad));
        p.track_mut(0).unwrap().add_note(Note::new(0, PPQ, 60));
        let (_, frames) = read(&export(&p));
        let tail = MAX_TAIL_SECONDS as usize * EXPORT_RATE as usize;
        assert_eq!(frames.len(), song_end(&p) + tail);
        assert!(
            frames[frames.len() - 100..]
                .iter()
                .flatten()
                .any(|&s| s != 0.0),
            "still sounding"
        );
    }

    #[test]
    fn a_failed_export_keeps_the_file_it_would_have_replaced() {
        let dir = std::env::temp_dir().join(format!("synth-failed-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mix.wav");
        std::fs::write(&path, "an older mix").unwrap();
        // A song without notes is not exported.
        let ctx = Context::default();
        let export = Export::start(Project::default(), Format::Wav, path.clone(), &ctx);
        let result = loop {
            if let Some(result) = export.finished() {
                break result;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        assert_eq!(result, Err("the song has no notes".to_owned()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "an older mix");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "nothing left beside it"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A file that fills up after `room` bytes, as a disk does.
    struct Filling<W> {
        inner: W,
        room: usize,
    }

    impl<W: Write> Write for Filling<W> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.room = (self.room.checked_sub(bytes.len()))
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::StorageFull, "disk full"))?;
            self.inner.write_all(bytes).map(|()| bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.inner.flush()
        }
    }

    impl<W: Seek> Seek for Filling<W> {
        fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(to)
        }
    }

    #[test]
    fn a_disk_full_on_the_last_write_fails_the_export_and_keeps_the_old_file() {
        disk_full_on_the_last_write(&WITHOUT_LAME, "full-disk");
    }

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn a_disk_full_on_an_mp3s_last_write_fails_it_and_keeps_the_old_file() {
        disk_full_on_the_last_write(&[Format::Mp3], "full-disk-mp3");
    }

    /// In each of `formats`, a disk that fills up on an export's very last write, through
    /// the app's buffered writer and `.part` file, fails it and keeps the older file.
    fn disk_full_on_the_last_write(formats: &[Format], name: &str) {
        let dir = std::env::temp_dir().join(format!("synth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mix");
        let p = song();
        for &format in formats {
            // All an export writes, through the buffer the app uses.
            let mut counted = Filling {
                inner: Cursor::new(Vec::new()),
                room: usize::MAX,
            };
            render(&p, BufWriter::new(&mut counted), format, &AtomicU32::new(0)).unwrap();
            let needed = usize::MAX - counted.room;
            std::fs::write(&path, "an older mix").unwrap();
            let written = replace_file::write(&path, |file| {
                let file = Filling {
                    inner: file,
                    room: needed - 1,
                };
                render(&p, BufWriter::new(file), format, &AtomicU32::new(0)).map(drop)
            });
            assert!(written.is_err(), "{format:?} reports the full disk");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "an older mix");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no .part left");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_example_songs_open_and_play_below_the_clipper() {
        let songs: [&[u8]; 10] = [
            include_bytes!("../../../examples/canon-in-d.synth.json"),
            include_bytes!("../../../examples/the-lantern-road.synth.json"),
            include_bytes!("../../../examples/band-demo.synth.json"),
            include_bytes!("../../../examples/sunlit-avenue.synth.json"),
            include_bytes!("../../../examples/iron-engine.synth.json"),
            include_bytes!("../../../examples/late-set.synth.json"),
            include_bytes!("../../../examples/still-water.synth.json"),
            include_bytes!("../../../examples/last-stand.synth.json"),
            include_bytes!("../../../examples/evening-in-d.synth.json"),
            include_bytes!("../../../examples/quiet-chorale.synth.json"),
        ];
        for bytes in songs {
            let mut project = project_from_bytes(bytes).unwrap();
            assert!(project.tracks().len() >= 2);
            // The limiter's default ceiling is the clipper's knee, so it would hold a mix
            // that is too loud at the knee's exact value. At 0 dB, such a mix goes past it.
            let mut master = *project.master_bus();
            master.limiter.ceiling_db = 0.0;
            assert!(project.set_master_bus(master));
            let (_, frames) = read(&export(&project));
            assert!(frames.len() > song_end(&project));
            // The mix leaves headroom: neither the limiter nor the clipper bends it.
            let peak = frames.iter().flatten().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.1 && peak < CLIP_KNEE, "peak {peak}");
        }
    }

    #[test]
    fn the_effects_tour_opens_and_its_limiter_holds_the_loud_bars_at_the_ceiling() {
        let json = include_str!("../../../examples/effects-tour.synth.json");
        let (_, frames) = read(&export(&project_from_json(json).unwrap()));
        // Its last bars go 6 dB over the limiter's −1 dBFS ceiling, which holds them there.
        let ceiling = 10_f32.powf(-1.0 / 20.0);
        let peak = frames.iter().flatten().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak <= ceiling && peak > 0.95 * ceiling, "peak {peak}");
    }

    /// Init and each POC preset file in turn, by name, a bar each at 160 BPM: C3 for two
    /// beats, then a softer C5 for two. The files, not the Library's Classic synth, which
    /// plays the drums louder (#249).
    fn preset_phrases() -> Project {
        let mut p = Project::default();
        assert!(p.set_tempo(0, 160.0));
        let files = [
            include_str!("../../../presets/organ.json"),
            include_str!("../../../presets/chip-square.json"),
            include_str!("../../../presets/piano-ish.json"),
            include_str!("../../../presets/bowed-string.json"),
            include_str!("../../../presets/flute.json"),
            include_str!("../../../presets/bass.json"),
            include_str!("../../../presets/kick.json"),
            include_str!("../../../presets/snare.json"),
            include_str!("../../../presets/hi-hat.json"),
        ];
        let mut instruments: Vec<Instrument> = std::iter::once(Instrument::init())
            .chain(files.map(|file| synth_core::file::instrument_from_json(file).unwrap()))
            .collect();
        instruments.sort_by(|a, b| a.name.cmp(&b.name));
        for (i, inst) in instruments.into_iter().enumerate() {
            let at = i as u32 * BAR;
            let mut track = Track::new(inst.name.clone(), inst);
            track.add_note(Note::new(at, 2 * PPQ, 48)).unwrap();
            let mut high = Note::new(at + 2 * PPQ, 2 * PPQ, 72);
            high.vel = 0.5;
            track.add_note(high).unwrap();
            if i == 0 {
                *p.track_mut(0).unwrap() = track;
            } else {
                p.add_track(track).unwrap();
            }
        }
        p.fit_length();
        p
    }

    /// A window of a POC export, from `testdata/poc-exports`: 16-bit stereo frames.
    fn poc_window(file: &str) -> Vec<[f32; 2]> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/poc-exports");
        let mut reader = hound::WavReader::open(dir.join(file)).unwrap();
        let samples: Vec<f32> = (reader.samples::<i16>())
            .map(|s| f32::from(s.unwrap()) / 32_767.0)
            .collect();
        samples.as_chunks::<2>().0.to_vec()
    }

    /// MVP design §1, exit criterion 4: upgraded POC files sound as they did in the POC.
    /// The POC (commit bbd2a9d) exported both its demo songs (their POC files kept in
    /// `testdata/poc-projects`) and [`preset_phrases`], kept here as 16-bit files, whose
    /// rounding is near −96 dBFS: the songs' first 2 s, 2 s in the middle and the 2 s
    /// before their end, and the phrases whole. Each export must be as long as the POC's
    /// and null against every window to below −60 dBFS.
    ///
    /// The windows stop at the songs' end: playback has stopped on the end's exact sample
    /// since T5.1, so notes ending there let go up to a block (32 samples) earlier than
    /// in the POC, whose blocks weren't cut at the end.
    #[test]
    fn poc_demo_songs_and_presets_export_as_they_did_in_the_poc() {
        let demo = |json| project_from_json(json).unwrap();
        // Each project, the length of the POC's export in frames, and its windows: the
        // file and the frame it starts at.
        let exports = [
            (
                demo(include_str!(
                    "../testdata/poc-projects/canon-in-d.synth.json"
                )),
                3_432_000,
                [
                    ("canon-in-d-start.wav", 0),
                    ("canon-in-d-middle.wav", 1_920_000),
                    ("canon-in-d-end.wav", 3_324_000),
                ]
                .as_slice(),
            ),
            (
                demo(include_str!(
                    "../testdata/poc-projects/the-lantern-road.synth.json"
                )),
                4_406_400,
                [
                    ("the-lantern-road-start.wav", 0),
                    ("the-lantern-road-middle.wav", 2_880_000),
                    ("the-lantern-road-end.wav", 4_299_789),
                ]
                .as_slice(),
            ),
            (preset_phrases(), 720_000, [("presets.wav", 0)].as_slice()),
        ];
        let limit = 10_f32.powf(-60.0 / 20.0);
        for (project, frames, windows) in exports {
            let (_, ours) = read(&export(&project));
            assert_eq!(ours.len(), frames, "as long as the POC's export");
            for &(file, start) in windows {
                let poc = poc_window(file);
                let residual = (poc.iter().zip(&ours[start..]))
                    .flat_map(|(p, o)| [p[0] - o[0], p[1] - o[1]])
                    .fold(0.0_f32, |m, d| m.max(d.abs()));
                assert!(
                    residual < limit,
                    "{file}: {:.1} dBFS",
                    20.0 * residual.log10()
                );
            }
        }
    }

    /// The stems of `project`'s heard tracks with notes, as files.
    fn export_stems(project: &Project) -> Vec<Vec<u8>> {
        let tracks = stem_tracks(project);
        let mut outs: Vec<Cursor<Vec<u8>>> = tracks.iter().map(|_| Cursor::default()).collect();
        let progress = AtomicU32::new(0);
        let writers = outs.iter_mut().collect();
        render_stems(project, &tracks, writers, Format::Wav, &progress).unwrap();
        assert_eq!(f32::from_bits(progress.load(Ordering::Relaxed)), 1.0);
        outs.into_iter().map(Cursor::into_inner).collect()
    }

    /// `project`'s mix as the master would get it: its tracks and returns summed.
    fn mix_before_master(project: &Project) -> Vec<[f32; 2]> {
        let setup = Setup::new(project);
        let (mut player, end) = (setup.player(project), setup.end());
        player.leave_out_master();
        let mut samples = Vec::new();
        let progress = AtomicU32::new(0);
        render_side_by_side(&mut [player], end, &progress, |_, frames| {
            samples.extend_from_slice(frames);
            Ok(())
        })
        .unwrap();
        samples.as_chunks::<2>().0.to_vec()
    }

    #[test]
    fn the_stems_add_up_to_the_mix_before_the_master_and_are_all_as_long() {
        // Every effect on, the master driving its limiter; a muted track and an empty one.
        let mut p = with_every_effect(song());
        let mut muted = Track::new("Muted", pluck());
        muted.add_note(Note::new(0, PPQ, 72)).unwrap();
        muted.mute = true;
        p.add_track(muted).unwrap();
        p.add_track(Track::new("Empty", pluck())).unwrap();
        let stems: Vec<_> = (export_stems(&p).iter()).map(|b| read(b).1).collect();
        assert_eq!(stems.len(), 4, "the heard tracks with notes");
        let len = stems[0].len();
        assert!(stems.iter().all(|s| s.len() == len), "all as long");
        let loud = |s: &Vec<[f32; 2]>| s.iter().flatten().any(|x| x.abs() > 0.01);
        assert!(stems.iter().all(loud), "each stem sounds");
        let mix = mix_before_master(&p);
        let at = |frames: &[[f32; 2]], i: usize| frames.get(i).copied().unwrap_or([0.0; 2]);
        let mut error = 0.0_f32;
        for i in 0..len.max(mix.len()) {
            for side in 0..2 {
                let sum: f32 = stems.iter().map(|s| at(s, i)[side]).sum();
                error = error.max((sum - at(&mix, i)[side]).abs());
            }
        }
        assert!(error < 1e-6, "{:.1} dBFS apart", 20.0 * error.log10());
    }

    #[test]
    fn returns_3_and_4_are_heard_in_the_export_and_in_every_stem() {
        // Every effect on, and two returns more, a reverb and a short delay, which no
        // track sends to until each in turn has every track's send.
        let mut p = with_every_effect(song());
        let mut returns = *p.returns();
        let mut short = returns.delay;
        short.params.time = DelayTime::Ms(90.0);
        assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
        assert!(returns.add(ExtraReturn::Delay(short)));
        assert!(p.set_returns(returns));
        let (unsent, unsent_stems) = (export(&p), export_stems(&p));
        for bus in [2, 3] {
            let mut sent = p.clone();
            for i in 0..sent.tracks().len() {
                *sent.track_mut(i).unwrap().send_db_mut(bus) = -6.0;
            }
            assert!(export(&sent) != unsent, "return {} in the export", bus + 1);
            let stems = export_stems(&sent);
            assert_eq!(stems.len(), unsent_stems.len());
            for (i, (stem, unsent)) in stems.iter().zip(&unsent_stems).enumerate() {
                assert!(stem != unsent, "return {} in stem {i}", bus + 1);
            }
        }
    }

    #[test]
    fn the_stems_leave_out_the_masters_eq_compressor_gain_and_limiter() {
        let p = song();
        let mut mastered = p.clone();
        let mut master = *mastered.master_bus();
        master.eq.high_shelf.gain_db = 3.0;
        master.compressor.on = true;
        assert!(mastered.set_master_bus(master));
        mastered.set_master_gain_db(9.0);
        assert!(
            export(&p) != export(&mastered),
            "the mix goes through the master"
        );
        assert!(
            export_stems(&p) == export_stems(&mastered),
            "the stems don't"
        );
        // With no look-ahead to make up for, a stem starts on the beat.
        let pluck = one_pluck();
        let (_, frames) = read(&export_stems(&pluck)[0]);
        let onset = pluck.tempo().map(EXPORT_RATE as f32).sample(LAST_BEAT) as usize;
        assert!(frames[..onset].iter().flatten().all(|&s| s == 0.0));
        assert!(frames[onset].iter().all(|&s| s != 0.0), "on the beat");
    }

    #[test]
    fn every_stem_runs_on_until_the_longest_has_ended() {
        // A dry pluck, and one echoing through the delay for seconds after it.
        let mut p = one_pluck();
        let mut echoing = Track::new("Echoing", pluck());
        echoing.add_note(Note::new(LAST_BEAT, PPQ, 72)).unwrap();
        echoing.sends_db[1] = 0.0;
        p.add_track(echoing).unwrap();
        let stems: Vec<_> = (export_stems(&p).iter()).map(|b| read(b).1).collect();
        let [dry, echoes] = [&stems[0], &stems[1]];
        assert!(after_last_sound(dry) > 1.0, "the dry stem ends early");
        assert_eq!(dry.len(), echoes.len());
        let after = after_last_sound(echoes);
        assert!(after <= 0.1, "{after} s after the last echo");
    }

    #[test]
    fn the_stems_share_one_compiled_song_and_one_bake_of_each_instrument() {
        let mut p = song();
        p.add_track(Track::new("Empty", pluck())).unwrap();
        let (setup, players) = stem_players(&p, &[0, 1, 2, 3]);
        // Each engine holds the setup's own, not one of its own.
        let holders = 1 + players.len();
        assert_eq!(Arc::strong_count(&setup.song), holders);
        let baked: Vec<_> = setup.instruments.iter().flatten().collect();
        assert_eq!(baked.len(), 4, "the tracks with notes");
        assert!(baked.iter().all(|inst| Arc::strong_count(inst) == holders));
    }

    /// A six-note chord on a track at +12 dB, over full scale before the master, and a
    /// soft pluck on a second track.
    fn loud_and_quiet() -> Project {
        let mut p = Project::default();
        let loud = p.track_mut(0).unwrap();
        loud.gain_db = 12.0;
        for key in [48, 52, 55, 60, 64, 67] {
            loud.add_note(Note::new(0, BAR, key)).unwrap();
        }
        let mut quiet = Track::new("Quiet", pluck());
        let mut note = Note::new(0, PPQ, 72);
        note.vel = 0.2;
        quiet.add_note(note).unwrap();
        p.add_track(quiet).unwrap();
        p
    }

    #[test]
    fn stems_over_full_scale_are_named_with_their_peaks_unless_in_wav() {
        let p = loud_and_quiet();
        let mut outs = vec![Cursor::new(Vec::new()); 2];
        let writers = outs.iter_mut().collect();
        let progress = AtomicU32::new(0);
        let peaks = render_stems(&p, &[0, 1], writers, Format::Flac, &progress).unwrap();
        assert!(peaks[0] > 1.0 && peaks[1] < 1.0, "{peaks:?}");
        let labels = ["01 Track 1", "02 Quiet"].map(str::to_owned);
        let loud = format!("{:+.1} dBFS", 20.0 * peaks[0].log10());
        let advice = "export stems as WAV to keep them whole.";
        for format in [Format::Mp3, Format::Flac, Format::Ogg, Format::Opus] {
            assert_eq!(
                clipping_notice(format, &labels, &peaks),
                Some(format!(
                    "Stem 01 Track 1 peaks at {loud} and is clipped; {advice}"
                ))
            );
        }
        // As OGG or Opus, the loud stem plays back near full scale, not at its +14 dBFS.
        assert_plays_back_clipped(&p, Format::Ogg);
        assert_plays_back_clipped(&p, Format::Opus);
        assert_eq!(clipping_notice(Format::Wav, &labels, &peaks), None);
        assert_eq!(clipping_notice(Format::Flac, &labels, &[1.0, 0.5]), None);
        assert_eq!(
            clipping_notice(Format::Flac, &labels, &[2.0, 1.5]),
            Some(format!(
                "Stems 01 Track 1 (+6.0 dBFS), 02 Quiet (+3.5 dBFS) peak over full scale and \
                 are clipped; {advice}"
            ))
        );
    }

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn an_mp3_stem_over_full_scale_plays_back_clipped() {
        assert_plays_back_clipped(&loud_and_quiet(), Format::Mp3);
    }

    /// `p`'s first stem, at +14 dBFS, exported in `format`, plays back near full scale.
    fn assert_plays_back_clipped(p: &Project, format: Format) {
        let mut outs = vec![Cursor::new(Vec::new()); 2];
        let writers = outs.iter_mut().collect();
        render_stems(p, &[0, 1], writers, format, &AtomicU32::new(0)).unwrap();
        let decoded = decode(outs.swap_remove(0).into_inner(), format);
        let peak = decoded
            .iter()
            .flatten()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak < 1.5, "the {format:?} stem peaks at {peak}");
    }

    #[test]
    fn a_disk_full_on_a_stems_last_write_fails_the_stems() {
        disk_full_on_a_stems_last_write(&WITHOUT_LAME);
    }

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn a_disk_full_on_an_mp3_stems_last_write_fails_the_stems() {
        disk_full_on_a_stems_last_write(&[Format::Mp3]);
    }

    /// In each of `formats`, a disk that fills up on a stem's very last write fails them.
    fn disk_full_on_a_stems_last_write(formats: &[Format]) {
        let p = loud_and_quiet();
        let disk = |room| Filling {
            inner: Cursor::new(Vec::new()),
            room,
        };
        for &format in formats {
            // All the second stem writes, through the buffer the app uses.
            let mut counted = [disk(usize::MAX), disk(usize::MAX)];
            let writers = counted.iter_mut().map(BufWriter::new).collect();
            render_stems(&p, &[0, 1], writers, format, &AtomicU32::new(0)).unwrap();
            let needed = usize::MAX - counted[1].room;
            let mut full = [disk(usize::MAX), disk(needed - 1)];
            let writers = full.iter_mut().map(BufWriter::new).collect();
            let written = render_stems(&p, &[0, 1], writers, format, &AtomicU32::new(0));
            assert!(written.is_err(), "{format:?} reports the full disk");
        }
    }

    #[test]
    fn stems_are_of_the_heard_tracks_with_notes() {
        let mut p = song();
        p.add_track(Track::new("Empty", pluck())).unwrap();
        p.track_mut(1).unwrap().mute = true;
        assert_eq!(stem_tracks(&p), [0, 2, 3]);
        // Soloed: only those, if they have notes; muted wins over solo.
        for track in [1, 3, 4] {
            p.track_mut(track).unwrap().solo = true;
        }
        assert_eq!(stem_tracks(&p), [3]);
        // None heard: no stems, and nothing to export.
        p.track_mut(3).unwrap().mute = true;
        assert!(stem_tracks(&p).is_empty());
        let out: Vec<Cursor<Vec<u8>>> = Vec::new();
        let progress = AtomicU32::new(0);
        assert_eq!(
            render_stems(&p, &[], out, Format::Wav, &progress),
            Err("no track that is heard has notes".to_owned())
        );
    }

    #[test]
    fn stem_names_are_safe_on_every_system() {
        assert_eq!(stem_name("Band demo", 0, "Piano"), "Band demo - 01 Piano");
        // Characters some system refuses, and control characters.
        assert_eq!(
            stem_name(r#"a/b\c:d*e?f"g<h>i|j"#, 11, "Bass\tline\n"),
            "a_b_c_d_e_f_g_h_i_j - 12 Bass_line"
        );
        // Spaces and dots trimmed: no hidden file, no name Windows would cut.
        assert_eq!(
            stem_name("  .hidden song. ", 2, " Lead. "),
            "hidden song - 03 Lead"
        );
        assert_eq!(stem_name("", 0, " . "), "Untitled - 01 Track");
        // Names Windows keeps for devices, whatever their case or extension.
        for reserved in ["con", "NUL", "Aux.mix", "com1", "LPT9 .x", "COM¹", "CONIN$"] {
            let name = stem_name(reserved, 0, "Piano");
            assert!(name.starts_with('_'), "{name}");
        }
        for fine in ["Console", "COM10", "Auxiliary", "LPT"] {
            let name = stem_name(fine, 0, "Piano");
            assert!(!name.starts_with('_'), "{name}");
        }
        // A track's name never starts the file's, so a device's name is fine there.
        assert_eq!(stem_name("Song", 0, "Aux"), "Song - 01 Aux");
        // Long names are cut at a character's edge, keeping the track's number.
        let long = "é".repeat(100);
        let name = stem_name(&long, 15, &long);
        assert_eq!(name, format!("{0} - 16 {0}", "é".repeat(40)));
        assert!(name.len() + ".flac.part-100".len() <= 255);
        // Tracks of the same name, even but for case, are told apart by their numbers.
        let [a, b] = [(0, "Piano"), (1, "piano")].map(|(i, t)| stem_name("S", i, t));
        assert_ne!(a.to_lowercase(), b.to_lowercase());
    }

    /// Two tracks of 32 held Init notes each, then `more` on each, `apart` ticks apart.
    fn stealing(more: u32, apart: u32) -> Project {
        let mut p = Project::default();
        for t in 0..2 {
            let mut track = Track::new(format!("Track {}", t + 1), Instrument::init());
            for i in 0..32 {
                track
                    .add_note(Note::new(i * 20, 4 * BAR, 40 + i as u8))
                    .unwrap();
            }
            for i in 0..more {
                track
                    .add_note(Note::new(PPQ + i * apart, BAR, 80 + i as u8))
                    .unwrap();
            }
            if t == 0 {
                *p.track_mut(0).unwrap() = track;
            } else {
                p.add_track(track).unwrap();
            }
        }
        p.fit_length();
        p
    }

    /// The known limit (design §10): the mix's tracks share 8 tails for stolen voices to
    /// fade out in, each stem's engine has them to itself.
    #[test]
    fn stems_differ_from_the_mix_only_where_tracks_steal_over_8_voices_within_5_ms() {
        // How far the stems' sum is from the mix before the master, as a share of its
        // peak, and on how many frames.
        let apart = |p: &Project| {
            let stems: Vec<_> = (export_stems(p).iter()).map(|b| read(b).1).collect();
            let mix = mix_before_master(p);
            let peak = mix.iter().flatten().fold(0.0_f32, |m, s| m.max(s.abs()));
            let errors: Vec<f32> = (mix.iter().enumerate())
                .map(|(i, frame)| {
                    let at = |s: &Vec<[f32; 2]>, side: usize| s.get(i).map_or(0.0, |f| f[side]);
                    let sum = |side| stems.iter().map(|s| at(s, side)).sum::<f32>();
                    (sum(0) - frame[0]).abs().max((sum(1) - frame[1]).abs())
                })
                .collect();
            let worst = errors.iter().fold(0.0_f32, |m, &e| m.max(e));
            (worst / peak, errors.iter().filter(|&&e| e > 1e-6).count())
        };
        // Five steals on each track every 4 ticks (2 ms): each fades out before the 9th.
        assert_eq!(apart(&stealing(5, 4)), (0.0, 0));
        // Eight on each at once: the mix cuts up to 8 fades short, for at most their 5 ms
        // (240 frames), and well under the mix's peak.
        let (worst, frames) = apart(&stealing(8, 0));
        assert!(frames <= 240, "{frames} frames apart");
        assert!(
            worst < 0.1,
            "{:.1} dB under the peak",
            -20.0 * worst.log10()
        );
    }

    /// The velocity the drum grid writes, which every drum part plays at.
    const PART_VELOCITY: f32 = crate::widgets::drum_grid::NORMAL;

    /// A two-bar part typical of the drum instrument `inst` at 120 BPM, at
    /// [`PART_VELOCITY`]: a beat of kick on 1 and 3, snare on 2 and 4 and eighth hi-hats for
    /// a kit (each in 16ths, as the drum grid writes them), and that drum's share of it for
    /// a Classic synth drum.
    fn drum_part(inst: &Instrument) -> Vec<Note> {
        use synth_core::instrument::Category;
        let note = |beat: f64, key: u8| Note {
            start: (beat * f64::from(PPQ)) as u32,
            len: PPQ / 4,
            key,
            vel: PART_VELOCITY,
        };
        let kicks = [0.0, 2.0, 4.0, 6.0].map(|b| note(b, 36));
        let snares = [1.0, 3.0, 5.0, 7.0].map(|b| note(b, 38));
        let hats = (0..16).map(|e| note(f64::from(e) / 2.0, 42));
        let mut notes: Vec<Note> = match crate::library::piece_key(inst) {
            _ if inst.category == Category::Drums => {
                kicks.into_iter().chain(snares).chain(hats).collect()
            }
            Some(36) => kicks.to_vec(),
            Some(38) => snares.to_vec(),
            Some(42) => hats.collect(),
            other => panic!("{}: not a drum ({other:?})", inst.name),
        };
        notes.sort_by_key(|n| n.start);
        notes
    }

    /// Each Library drum instrument's typical part, exported alone: its name and its
    /// loudness (LUFS).
    fn drum_part_levels() -> Vec<(String, f64)> {
        let mut library = crate::library::Library::new(Default::default(), None);
        (0..crate::library::EMBEDDED.len())
            .filter_map(|entry| {
                let inst = library.instrument(entry).unwrap();
                if !crate::widgets::drum_grid::is_drums(&inst) {
                    return None;
                }
                let mut p = Project::default();
                assert!(p.set_tempo(0, 120.0));
                let track = p.track_mut(0).unwrap();
                track.instrument = Arc::clone(&inst);
                for note in drum_part(&inst) {
                    track.add_note(note).unwrap();
                }
                assert!(p.set_length(2 * BAR));
                let frames = decode(export(&p), Format::Wav);
                Some((
                    library.label(entry),
                    loudness::of(&frames, EXPORT_RATE as f32),
                ))
            })
            .collect()
    }

    /// The other instruments' typical parts' median as #249 measured it, LUFS. The drums
    /// are held against it, not against a median each new instrument moves: the drawbar
    /// organ, levelled by its peak as every instrument is, moved it 1.2 LU up (T21.5).
    const OTHERS_MEDIAN_LUFS: f64 = -18.8;

    /// #249: each drum instrument's typical part (a beat, or its drum's share of one, at
    /// the drum grid's velocity), exported alone, sounds no louder than the other
    /// instruments' median ([`OTHERS_MEDIAN_LUFS`]) and at most 2.5 LU under it, by
    /// integrated loudness. The kit, Kick and Snare sit 1 LU under, as a beat sits under
    /// the tune, and the Hi-hat 2, so its hits at full velocity stay under full scale; the
    /// half LU past that is the room a later rebuild of a drum may take. Levelled by their
    /// peaks, as the analysis levels every instrument, the drums sounded 3 to 10 LU under.
    #[test]
    fn every_drum_instruments_typical_part_sounds_about_as_loud_as_the_others() {
        let drums = drum_part_levels();
        assert_eq!(drums.len(), 4, "the kit and Classic synth's three drums");
        for (name, lufs) in drums {
            let under = OTHERS_MEDIAN_LUFS - lufs;
            assert!(
                (0.0..=2.5).contains(&under),
                "{name}: {lufs:.1} LUFS, {under:.1} LU under {OTHERS_MEDIAN_LUFS}"
            );
        }
    }
}
