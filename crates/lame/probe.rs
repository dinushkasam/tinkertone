// The build-time half of finding LAME, `include!`d by the build scripts of the crates whose
// tests encode MP3 (crates/lame and crates/synth-app).

/// Sets `cfg(lame)` when LAME's library is in the build's folder (`target/debug`, or
/// `target/<target>/release`), where `tools/build-lame.sh` puts it and the tests load it
/// from. Tests that encode MP3 carry
/// `#[cfg_attr(not(lame), ignore = "LAME not found: run tools/build-lame.sh")]`, so without
/// it `cargo test` lists them as ignored, with the reason. With `LAME_REQUIRED` set, as in
/// the release workflow, a missing library fails the build instead.
///
/// The build looks again when the library changes or goes, and when `tools/build-lame.sh`
/// touches `libmp3lame.stamp` beside it, having put it there: watching a file that doesn't
/// exist would make Cargo rebuild the crate every time.
fn probe_lame() {
    use std::path::{Path, PathBuf};

    println!("cargo::rustc-check-cfg=cfg(lame)");
    println!("cargo::rerun-if-env-changed=LAME_REQUIRED");
    let library = match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => "libmp3lame.dll",
        Ok("macos") => "libmp3lame.0.dylib",
        _ => "libmp3lame.so.0",
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    // The build's folder holds `build`, where the build scripts' output goes.
    let build = (out.ancestors())
        .find(|folder| folder.file_name() == Some("build".as_ref()))
        .and_then(Path::parent)
        .expect("OUT_DIR is in the build's `build` folder");
    let path = build.join(library);
    if path.is_file() {
        println!("cargo::rerun-if-changed={}", path.display());
        println!("cargo::rustc-cfg=lame");
        return;
    }
    if std::env::var_os("LAME_REQUIRED").is_some() {
        panic!(
            "LAME_REQUIRED is set, but {} is missing: run tools/build-lame.sh",
            path.display()
        );
    }
    let stamp = build.join("libmp3lame.stamp");
    if !stamp.exists() {
        // Without it Cargo would look again every build; at worst it does.
        let _ = std::fs::write(&stamp, "");
    }
    println!("cargo::rerun-if-changed={}", stamp.display());
}
