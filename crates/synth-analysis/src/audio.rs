//! Reading recordings (AIFF, WAV and FLAC, through symphonia) and writing renders (WAV).

use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::path::Path;

use symphonia::core::audio::Channels;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

/// A decoded recording: its sample rate and one buffer per channel, in -1..1.
#[derive(Clone, Debug, PartialEq)]
pub struct Audio {
    pub sample_rate: u32,
    pub channels: Vec<Vec<f32>>,
}

impl Audio {
    /// Frames per channel.
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// The channels averaged into one, for measuring (MVP design §5.2).
    pub fn mono(&self) -> Vec<f32> {
        let Some((first, rest)) = self.channels.split_first() else {
            return Vec::new();
        };
        let mut sum = first.clone();
        for channel in rest {
            for (total, sample) in sum.iter_mut().zip(channel) {
                *total += sample;
            }
        }
        let scale = 1.0 / self.channels.len() as f32;
        for total in &mut sum {
            *total *= scale;
        }
        sum
    }
}

/// Why a recording could not be read or a render written.
#[derive(Debug)]
pub enum AudioError {
    /// The file could not be opened, read or created.
    Io(std::io::Error),
    /// The file is not audio we can decode; the message names the file.
    Decode(String),
    /// The render could not be encoded as WAV; the message names the file.
    Write(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Decode(e) => write!(f, "{e}"),
            Self::Write(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AudioError {}

/// A decode error naming the file it came from.
fn decode_error(path: &Path, what: impl fmt::Display) -> AudioError {
    AudioError::Decode(format!("{}: {what}", path.display()))
}

/// Reads an AIFF or WAV file at its own sample rate.
///
/// Every sample format is converted to `f32` in -1..1, one buffer per channel. A file that
/// cannot be opened is an [`AudioError::Io`]; one that is not decodable audio is an
/// [`AudioError::Decode`].
pub fn read(path: &Path) -> Result<Audio, AudioError> {
    let file = File::open(path).map_err(AudioError::Io)?;
    let stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(OsStr::to_str) {
        hint.with_extension(&extension.to_ascii_lowercase());
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| decode_error(path, e))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| decode_error(path, "no audio track"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(CodecParameters::audio)
        .ok_or_else(|| decode_error(path, "no audio codec parameters"))?;
    let sample_rate = params
        .sample_rate
        .ok_or_else(|| decode_error(path, "no sample rate"))?;
    let mut channels: Vec<Vec<f32>> =
        vec![Vec::new(); params.channels.as_ref().map_or(0, Channels::count)];
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| decode_error(path, e))?;

    // The reader signals the end of the stream with `Ok(None)`.
    let mut planes: Vec<Vec<f32>> = Vec::new();
    while let Some(packet) = format.next_packet().map_err(|e| decode_error(path, e))? {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = decoder.decode(&packet).map_err(|e| decode_error(path, e))?;
        decoded.copy_to_vecs_planar(&mut planes);
        if channels.is_empty() {
            channels.resize(planes.len(), Vec::new());
        }
        if planes.len() != channels.len() {
            return Err(decode_error(
                path,
                format!(
                    "a packet has {} channels, expected {}",
                    planes.len(),
                    channels.len()
                ),
            ));
        }
        for (channel, plane) in channels.iter_mut().zip(&planes) {
            channel.extend_from_slice(plane);
        }
    }

    Ok(Audio {
        sample_rate,
        channels,
    })
}

/// Writes `samples` as a mono 32-bit float WAV file at `sample_rate`.
///
/// A file that cannot be created or written is an [`AudioError::Io`]; any other encoding
/// failure is an [`AudioError::Write`].
pub fn write_wav(path: &Path, sample_rate: u32, samples: &[f32]) -> Result<(), AudioError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let write = || -> Result<(), hound::Error> {
        let mut writer = hound::WavWriter::create(path, spec)?;
        for &sample in samples {
            writer.write_sample(sample)?;
        }
        writer.finalize()
    };
    write().map_err(|e| match e {
        hound::Error::IoError(e) => AudioError::Io(e),
        e => AudioError::Write(format!("{}: {e}", path.display())),
    })
}

/// `signal` through a 4th-order Butterworth high-pass at `cutoff_hz`, run forwards and
/// then backwards so it shifts nothing in time: 8th order in all, 48 dB down an octave
/// under the cutoff and within 0.05 dB from an octave over it. It takes out the rumble
/// some recordings carry under their notes (the Iowa guitar's, mostly under 20 Hz, is
/// louder than its quiet notes).
pub fn high_pass(signal: &[f32], sample_rate: f32, cutoff_hz: f32) -> Vec<f32> {
    butterworth(signal, sample_rate, cutoff_hz, true)
}

/// `signal` through a 4th-order Butterworth low-pass at `cutoff_hz`, forwards and
/// backwards, as [`high_pass`].
pub fn low_pass(signal: &[f32], sample_rate: f32, cutoff_hz: f32) -> Vec<f32> {
    butterworth(signal, sample_rate, cutoff_hz, false)
}

fn butterworth(signal: &[f32], sample_rate: f32, cutoff_hz: f32, high: bool) -> Vec<f32> {
    // The two sections' Q of a 4th-order Butterworth: 1 / (2 cos(π/8)), 1 / (2 cos(3π/8)).
    const QS: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_6];
    let w0 = std::f64::consts::TAU * f64::from(cutoff_hz) / f64::from(sample_rate);
    let (sin, cos) = w0.sin_cos();
    let mut out: Vec<f64> = signal.iter().map(|&s| f64::from(s)).collect();
    for pass in 0..2 {
        for q in QS {
            let alpha = sin / (2.0 * q);
            let a0 = 1.0 + alpha;
            let (b0, b1) = if high {
                (0.5 * (1.0 + cos) / a0, -(1.0 + cos) / a0)
            } else {
                (0.5 * (1.0 - cos) / a0, (1.0 - cos) / a0)
            };
            let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            let mut step = |x: &mut f64| {
                let y = b0 * *x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
                (x2, x1, y2, y1) = (x1, *x, y1, y);
                *x = y;
            };
            if pass == 0 {
                out.iter_mut().for_each(&mut step);
            } else {
                out.iter_mut().rev().for_each(&mut step);
            }
        }
    }
    out.into_iter().map(|s| s as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A file in the temporary directory with a unique name, removed when dropped.
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(name: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let file = format!("synth-analysis-audio-{}-{n}-{name}", std::process::id());
            Self(std::env::temp_dir().join(file))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// The 80-bit IEEE extended float AIFF uses for the sample rate, big-endian.
    fn extended(rate: u32) -> [u8; 10] {
        let mut bytes = [0; 10];
        if rate == 0 {
            return bytes;
        }
        let shift = rate.leading_zeros();
        let exponent = 16383 + 31 - shift as u16;
        let mantissa = u64::from(rate) << (32 + shift);
        bytes[..2].copy_from_slice(&exponent.to_be_bytes());
        bytes[2..].copy_from_slice(&mantissa.to_be_bytes());
        bytes
    }

    /// The bytes of an AIFF file holding interleaved integer `samples` of `bits` bits each.
    fn aiff(sample_rate: u32, bits: u16, channels: u16, samples: &[i32]) -> Vec<u8> {
        let bytes_per_sample = usize::from(bits / 8);
        let mut data = Vec::new();
        for sample in samples {
            data.extend_from_slice(&sample.to_be_bytes()[4 - bytes_per_sample..]);
        }
        if data.len() % 2 == 1 {
            data.push(0);
        }
        let frames = (samples.len() / usize::from(channels)) as u32;

        let mut comm = Vec::new();
        comm.extend_from_slice(&channels.to_be_bytes());
        comm.extend_from_slice(&frames.to_be_bytes());
        comm.extend_from_slice(&bits.to_be_bytes());
        comm.extend_from_slice(&extended(sample_rate));

        let mut ssnd = vec![0; 8]; // offset and block size
        ssnd.extend_from_slice(&data);

        let mut body = b"AIFF".to_vec();
        for (id, chunk) in [(b"COMM", comm), (b"SSND", ssnd)] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(chunk.len() as u32).to_be_bytes());
            body.extend_from_slice(&chunk);
        }
        let mut file = b"FORM".to_vec();
        file.extend_from_slice(&(body.len() as u32).to_be_bytes());
        file.extend_from_slice(&body);
        file
    }

    /// Splits interleaved integer samples into channels scaled to -1..1.
    fn expected(channels: usize, bits: u32, samples: &[i32]) -> Vec<Vec<f32>> {
        let scale = (1u32 << (bits - 1)) as f32;
        (0..channels)
            .map(|c| {
                samples
                    .iter()
                    .skip(c)
                    .step_by(channels)
                    .map(|&s| s as f32 / scale)
                    .collect()
            })
            .collect()
    }

    fn assert_close(actual: &[Vec<f32>], expected: &[Vec<f32>], tolerance: f32) {
        assert_eq!(actual.len(), expected.len(), "channel count");
        for (a, e) in actual.iter().zip(expected) {
            assert_eq!(a.len(), e.len(), "frame count");
            for (x, y) in a.iter().zip(e) {
                assert!((x - y).abs() <= tolerance, "{x} differs from {y}");
            }
        }
    }

    #[test]
    fn a_16_bit_stereo_wav_reads_back_with_its_rate_and_both_channels() {
        let file = TempFile::new("stereo16.wav");
        let samples: [i16; 10] = [0, 16384, -16384, 32767, -32768, 1, 100, -100, 12345, -54];
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(file.path(), spec).unwrap();
        for &s in &samples {
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();

        let audio = read(file.path()).unwrap();
        assert_eq!(audio.sample_rate, 44100);
        assert_eq!(audio.channels.len(), 2);
        assert_eq!(audio.frames(), 5);
        let samples: Vec<i32> = samples.iter().map(|&s| i32::from(s)).collect();
        assert_close(&audio.channels, &expected(2, 16, &samples), 1.0 / 32768.0);
    }

    #[test]
    fn a_16_bit_mono_aiff_reads_at_its_own_rate() {
        let file = TempFile::new("mono16.aif");
        let samples = [0, 1000, -1000, 32767, -32768, 7];
        std::fs::write(file.path(), aiff(22050, 16, 1, &samples)).unwrap();

        let audio = read(file.path()).unwrap();
        assert_eq!(audio.sample_rate, 22050);
        assert_eq!(audio.channels.len(), 1);
        assert_close(&audio.channels, &expected(1, 16, &samples), 1e-7);
    }

    #[test]
    fn a_24_bit_stereo_aiff_reads_at_its_own_rate() {
        let file = TempFile::new("stereo24.aiff");
        let samples = [
            0, 8_388_607, -8_388_608, 1, 4_194_304, -4_194_304, 123_456, -7,
        ];
        std::fs::write(file.path(), aiff(44100, 24, 2, &samples)).unwrap();

        let audio = read(file.path()).unwrap();
        assert_eq!(audio.sample_rate, 44100);
        assert_eq!(audio.channels.len(), 2);
        assert_eq!(audio.frames(), 4);
        assert_close(&audio.channels, &expected(2, 24, &samples), 1e-7);
    }

    #[test]
    fn a_float_wav_written_by_write_wav_reads_back_exactly() {
        let file = TempFile::new("render.wav");
        let samples = [0.0, 1.0, -1.0, 0.5, -0.25, 1e-9, 0.123_456_79];
        write_wav(file.path(), 48000, &samples).unwrap();

        let audio = read(file.path()).unwrap();
        assert_eq!(audio.sample_rate, 48000);
        assert_eq!(audio.channels, vec![samples.to_vec()]);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]

        #[test]
        fn any_mono_float_render_round_trips_exactly(
            samples in prop::collection::vec(-1.0f32..=1.0, 0..2000),
            sample_rate in 8000u32..=192_000,
        ) {
            let file = TempFile::new("prop.wav");
            write_wav(file.path(), sample_rate, &samples).unwrap();
            let audio = read(file.path()).unwrap();
            prop_assert_eq!(audio.sample_rate, sample_rate);
            prop_assert_eq!(audio.channels.len(), 1);
            prop_assert_eq!(&audio.channels[0], &samples);
        }
    }

    #[test]
    fn a_missing_file_is_an_io_error() {
        let file = TempFile::new("missing.aif");
        assert!(matches!(read(file.path()), Err(AudioError::Io(_))));
    }

    #[test]
    fn a_text_file_is_a_decode_error_that_names_the_file() {
        let file = TempFile::new("notes.wav");
        std::fs::write(file.path(), "this is not audio\n").unwrap();
        match read(file.path()) {
            Err(AudioError::Decode(message)) => {
                assert!(message.contains(&file.path().display().to_string()));
            }
            other => panic!("expected a decode error, got {other:?}"),
        }
    }

    #[test]
    fn mono_averages_the_channels() {
        let audio = Audio {
            sample_rate: 44100,
            channels: vec![vec![1.0, 0.5, -1.0], vec![0.0, 0.5, 0.0]],
        };
        assert_eq!(audio.mono(), vec![0.5, 0.5, -0.5]);
    }

    #[test]
    fn mono_of_one_channel_is_that_channel() {
        let audio = Audio {
            sample_rate: 44100,
            channels: vec![vec![0.1, -0.3, 0.7]],
        };
        assert_eq!(audio.mono(), vec![0.1, -0.3, 0.7]);
    }

    #[test]
    fn mono_of_no_channels_is_empty() {
        let audio = Audio {
            sample_rate: 44100,
            channels: Vec::new(),
        };
        assert!(audio.mono().is_empty());
    }

    fn sine(freq: f32, sample_rate: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| (std::f32::consts::TAU * freq * n as f32 / sample_rate).sin())
            .collect()
    }

    fn rms(signal: &[f32]) -> f32 {
        (signal.iter().map(|s| s * s).sum::<f32>() / signal.len() as f32).sqrt()
    }

    #[test]
    fn high_pass_keeps_a_tone_above_its_cutoff_in_level_and_in_time() {
        let tone = sine(120.0, 48_000.0, 48_000);
        let out = high_pass(&tone, 48_000.0, 60.0);
        let middle = 12_000..36_000;
        let change_db = 20.0 * (rms(&out[middle.clone()]) / rms(&tone[middle.clone()])).log10();
        assert!(change_db.abs() < 0.05, "{change_db} dB");
        let shift = middle
            .map(|n| (out[n] - tone[n]).abs())
            .fold(0.0_f32, f32::max);
        assert!(shift < 0.02, "moved by up to {shift}");
    }

    #[test]
    fn high_pass_takes_out_rumble_and_offset_under_its_cutoff() {
        let rumble: Vec<f32> = sine(20.0, 48_000.0, 96_000)
            .iter()
            .map(|s| s + 0.5)
            .collect();
        let out = high_pass(&rumble, 48_000.0, 60.0);
        let left_db = 20.0 * (rms(&out[24_000..72_000]) / rms(&rumble[24_000..72_000])).log10();
        assert!(left_db < -60.0, "{left_db} dB left");
    }
}
