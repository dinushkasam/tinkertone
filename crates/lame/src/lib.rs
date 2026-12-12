//! LAME, the MP3 encoder (beta design §4.1), loaded at run time from its shared library.
//!
//! LAME is under the GNU LGPL 2.0 or later. The app keeps it a separate library, built by
//! `tools/build-lame.sh` (or `.ps1`) and shipped beside the executable, so a user can put
//! their own build in its place. It is loaded only by its absolute path in a folder the
//! caller gives, never through the system's search path.
//!
//! This is the workspace's one crate that allows `unsafe`: every call into the library is.

use std::ffi::{CStr, c_char, c_int, c_uchar, c_void};
use std::path::Path;
use std::sync::Mutex;

use libloading::Library;

/// The library's file name, as the build scripts and the release packages name it.
#[cfg(target_os = "windows")]
pub const LIBRARY: &str = "libmp3lame.dll";
#[cfg(target_os = "macos")]
pub const LIBRARY: &str = "libmp3lame.0.dylib";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const LIBRARY: &str = "libmp3lame.so.0";

/// LAME's `lame_global_flags *`: one encoder's state.
type Flags = *mut c_void;

/// The functions of `lame.h` the encoder calls.
struct Api {
    init: unsafe extern "C" fn() -> Flags,
    set_num_channels: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_in_samplerate: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_out_samplerate: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_brate: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_quality: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_vbr: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_write_vbr_tag: unsafe extern "C" fn(Flags, c_int) -> c_int,
    set_write_id3tag_automatic: unsafe extern "C" fn(Flags, c_int),
    init_params: unsafe extern "C" fn(Flags) -> c_int,
    encode_interleaved_float:
        unsafe extern "C" fn(Flags, *const f32, c_int, *mut c_uchar, c_int) -> c_int,
    flush: unsafe extern "C" fn(Flags, *mut c_uchar, c_int) -> c_int,
    lametag_frame: unsafe extern "C" fn(Flags, *mut c_uchar, usize) -> usize,
    close: unsafe extern "C" fn(Flags) -> c_int,
    version: unsafe extern "C" fn() -> *const c_char,
}

/// LAME's library, loaded.
pub struct Lame {
    api: Api,
    /// Setting an encoder up fills tables LAME shares between encoders, unguarded: one
    /// encoder at a time is.
    setup: Mutex<()>,
    /// Kept loaded while the functions above are in use; last, so it is dropped last.
    _library: Library,
}

/// The function `name` in `library`.
///
/// # Safety
/// `T` must be the function's type.
unsafe fn get<T: Copy>(library: &Library, name: &str) -> Result<T, String> {
    // SAFETY: the caller vouches for the type.
    let function = unsafe { library.get::<T>(name.as_bytes()) };
    function
        .map(|function| *function)
        .map_err(|e| format!("LAME's library {LIBRARY} has no {name}: {e}"))
}

impl Lame {
    /// Loads [`LIBRARY`] from `folder`, and only from there.
    pub fn open(folder: &Path) -> Result<Self, String> {
        let path = folder.join(LIBRARY);
        if !path.is_file() {
            return Err(format!("LAME's library {LIBRARY} is not beside the app"));
        }
        // SAFETY: loading runs the library's initialisers; LAME has none, and the file is
        // the one the app ships beside itself (or a user's own build of LAME in its place).
        let library = unsafe { Library::new(&path) }
            .map_err(|e| format!("LAME's library {LIBRARY} could not be loaded: {e}"))?;
        // SAFETY: each type is the function's declaration in LAME 3.100's lame.h, whose
        // ABI every LAME since 3.99 keeps; the library stays loaded while they are used.
        let api = unsafe {
            Api {
                init: get(&library, "lame_init")?,
                set_num_channels: get(&library, "lame_set_num_channels")?,
                set_in_samplerate: get(&library, "lame_set_in_samplerate")?,
                set_out_samplerate: get(&library, "lame_set_out_samplerate")?,
                set_brate: get(&library, "lame_set_brate")?,
                set_quality: get(&library, "lame_set_quality")?,
                set_vbr: get(&library, "lame_set_VBR")?,
                set_write_vbr_tag: get(&library, "lame_set_bWriteVbrTag")?,
                set_write_id3tag_automatic: get(&library, "lame_set_write_id3tag_automatic")?,
                init_params: get(&library, "lame_init_params")?,
                encode_interleaved_float: get(
                    &library,
                    "lame_encode_buffer_interleaved_ieee_float",
                )?,
                flush: get(&library, "lame_encode_flush")?,
                lametag_frame: get(&library, "lame_get_lametag_frame")?,
                close: get(&library, "lame_close")?,
                version: get(&library, "get_lame_version")?,
            }
        };
        let lame = Self {
            api,
            setup: Mutex::new(()),
            _library: library,
        };
        // The functions above are 3.99's and later's; an older LAME is refused before any
        // is called but this one, which every LAME has had unchanged.
        supported(&lame.version())?;
        Ok(lame)
    }

    /// LAME's version, such as "3.100".
    pub fn version(&self) -> String {
        // SAFETY: get_lame_version returns a static NUL-terminated string.
        let version = unsafe { CStr::from_ptr((self.api.version)()) };
        version.to_string_lossy().into_owned()
    }
}

/// The oldest LAME the app calls: 3.99 brought `lame_encode_buffer_interleaved_ieee_float`
/// and the signatures [`Lame::open`] takes the functions with.
const OLDEST: (u32, u32) = (3, 99);

/// Whether a LAME of `version` (`get_lame_version`'s, such as "3.100" or "3.99.5") is one
/// the app can call; if not, why.
fn supported(version: &str) -> Result<(), String> {
    let mut parts = version.split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) if (major, minor) >= OLDEST => Ok(()),
        _ => Err(format!(
            "LAME's library {LIBRARY} is LAME {version}; MP3 export needs {}.{} or later",
            OLDEST.0, OLDEST.1
        )),
    }
}

/// For tests: LAME from the nearest folder above the running test that holds it, which is
/// the build's (`target/debug`, or `target/<target>/release`), where tools/build-lame.sh
/// puts it; Cargo keeps test executables a few folders down from there.
pub fn beside_the_build() -> Result<Lame, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = exe
        .ancestors()
        .find(|folder| folder.join(LIBRARY).is_file());
    Lame::open(folder.unwrap_or(&exe))
}

/// An MP3 stream being encoded: constant bitrate, LAME's best quality, stereo, with no ID3
/// tag, and a LAME tag ([`Encoder::lame_tag`]) that tells decoders the encoder's delay and
/// padding, so they play it back gapless.
pub struct Encoder<'a> {
    lame: &'a Lame,
    flags: Flags,
    /// Where LAME writes each call's frames.
    frames: Vec<u8>,
}

// SAFETY: an encoder's state is its own and none of it is tied to a thread; `&mut self`
// keeps it to one thread at a time.
unsafe impl Send for Encoder<'_> {}

impl<'a> Encoder<'a> {
    /// A stereo encoder for `rate` Hz, at `kbps`.
    pub fn new(lame: &'a Lame, rate: u32, kbps: u32) -> Result<Self, String> {
        let api = &lame.api;
        let _setup = lame.setup.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: lame_init takes nothing and returns a new encoder or null.
        let flags = unsafe { (api.init)() };
        if flags.is_null() {
            return Err("LAME could not start an encoder".to_owned());
        }
        // Closed on any error below.
        let encoder = Self {
            lame,
            flags,
            frames: Vec::new(),
        };
        let (rate, kbps) = (rate as c_int, kbps as c_int);
        // SAFETY: `flags` is a live encoder not yet set up, and each setter takes it and a
        // value; `vbr_off` is 0, and quality 0 is LAME's best.
        let set = unsafe {
            [
                (api.set_num_channels)(flags, 2),
                (api.set_in_samplerate)(flags, rate),
                (api.set_out_samplerate)(flags, rate),
                (api.set_vbr)(flags, 0),
                (api.set_brate)(flags, kbps),
                (api.set_quality)(flags, 0),
                (api.set_write_vbr_tag)(flags, 1),
            ]
        };
        // SAFETY: as above; no ID3 tag is written, so nothing can carry a time stamp.
        unsafe { (api.set_write_id3tag_automatic)(flags, 0) };
        // SAFETY: the encoder is set up; this checks the settings and fixes them.
        if set.iter().any(|&result| result < 0) || unsafe { (api.init_params)(flags) } < 0 {
            return Err(format!("LAME refused {kbps} kbps at {rate} Hz"));
        }
        Ok(encoder)
    }

    /// Encodes `interleaved` stereo frames, -1 to 1 at full scale, and returns the MP3
    /// frames ready so far (often none: LAME keeps some input back).
    pub fn encode(&mut self, interleaved: &[f32]) -> Result<&[u8], String> {
        let frames = interleaved.len() / 2;
        // lame.h's bound for the worst case.
        self.frames.resize(frames + frames / 4 + 7200, 0);
        let (count, room) = (c_int::try_from(frames), c_int::try_from(self.frames.len()));
        let (Ok(count), Ok(room)) = (count, room) else {
            return Err("too many frames for LAME at once".to_owned());
        };
        // SAFETY: `interleaved` holds `count` stereo frames, and `self.frames` has `room`
        // bytes, which LAME writes at most.
        let written = unsafe {
            (self.lame.api.encode_interleaved_float)(
                self.flags,
                interleaved.as_ptr(),
                count,
                self.frames.as_mut_ptr(),
                room,
            )
        };
        self.written(written)
    }

    /// Encodes what LAME kept back, padded to whole frames, and returns the last frames.
    pub fn flush(&mut self) -> Result<&[u8], String> {
        self.frames.resize(7200, 0);
        // SAFETY: `self.frames` has 7,200 bytes, lame.h's bound for a flush.
        let written = unsafe { (self.lame.api.flush)(self.flags, self.frames.as_mut_ptr(), 7200) };
        self.written(written)
    }

    /// The frames LAME says it wrote, or its error.
    fn written(&self, written: c_int) -> Result<&[u8], String> {
        match usize::try_from(written) {
            Ok(written) => Ok(&self.frames[..written]),
            Err(_) => Err(format!("LAME failed to encode (error {written})")),
        }
    }

    /// The LAME tag, once flushed: it goes over the stream's first frame, which LAME left
    /// blank for it, and gives the stream's length, delay and padding.
    pub fn lame_tag(&self) -> Vec<u8> {
        // SAFETY: with no buffer, lame_get_lametag_frame only returns the tag's size.
        let size = unsafe { (self.lame.api.lametag_frame)(self.flags, std::ptr::null_mut(), 0) };
        let mut tag = vec![0; size];
        // SAFETY: `tag` has the `size` bytes LAME asked for.
        let written = unsafe { (self.lame.api.lametag_frame)(self.flags, tag.as_mut_ptr(), size) };
        tag.truncate(written);
        tag
    }
}

impl Drop for Encoder<'_> {
    fn drop(&mut self) {
        // SAFETY: `flags` is this encoder's own, closed once, here.
        unsafe { (self.lame.api.close)(self.flags) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a 440 Hz sine, louder on the left, as an MP3 file: its frames, then its
    /// LAME tag over the first.
    fn encode(lame: &Lame) -> Vec<u8> {
        let sine: Vec<f32> = (0..48_000)
            .flat_map(|i| {
                let s = (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin();
                [0.8 * s, 0.4 * s]
            })
            .collect();
        let mut encoder = Encoder::new(lame, 48_000, 320).unwrap();
        let mut file = Vec::new();
        for chunk in sine.chunks(2 * 4_800) {
            file.extend_from_slice(encoder.encode(chunk).unwrap());
        }
        file.extend_from_slice(encoder.flush().unwrap());
        let tag = encoder.lame_tag();
        file[..tag.len()].copy_from_slice(&tag);
        file
    }

    #[test]
    fn lame_older_than_3_99_or_of_no_version_is_refused_naming_the_version() {
        for version in ["3.100", "3.99", "3.99.5", "4.0"] {
            assert_eq!(supported(version), Ok(()), "{version}");
        }
        for version in ["3.98.4", "3.97", "2.100", "3", "", "LAME"] {
            let refused = supported(version).unwrap_err();
            assert!(
                refused.contains(&format!("is LAME {version};")),
                "{refused}"
            );
            assert!(
                refused.ends_with("MP3 export needs 3.99 or later"),
                "{refused}"
            );
        }
    }

    #[test]
    #[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]
    fn a_second_encodes_byte_identically_twice_with_a_tag_giving_its_exact_length() {
        let lame = beside_the_build().unwrap();
        assert_eq!(lame.version(), "3.100");
        let file = encode(&lame);
        assert!(file == encode(&lame), "byte-identical");
        // MPEG-1 layer III frames at 320 kbps and 48 kHz, with no ID3 tag before them:
        // 960 bytes each.
        assert_eq!(file[..3], [0xFF, 0xFB, 0xE4]);
        assert_eq!(file.len() % 960, 0);
        let audio_frames = file.len() / 960 - 1;
        // The first frame is the tag: "Info" (constant bitrate), then LAME's own fields.
        let tag = &file[..960];
        assert!(tag.windows(4).any(|w| w == b"Info"));
        let lame_at = tag.windows(9).position(|w| w == b"LAME3.100").unwrap();
        let gap = &tag[lame_at + 21..lame_at + 24];
        let delay = (usize::from(gap[0]) << 4) | usize::from(gap[1] >> 4);
        let padding = (usize::from(gap[1] & 0xF) << 8) | usize::from(gap[2]);
        assert_eq!(
            delay + 48_000 + padding,
            audio_frames * 1152,
            "{delay} {padding}"
        );
    }
}
