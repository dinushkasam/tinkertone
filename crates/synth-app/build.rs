//! Sets `cfg(lame)` for the tests when LAME's library is beside the build.

include!("../lame/probe.rs");

fn main() {
    probe_lame();
}
