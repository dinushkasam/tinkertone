//! Sets `cfg(lame)` for the tests when LAME's library is beside the build, and gives the
//! Windows exe its icon.

include!("../lame/probe.rs");

fn main() {
    probe_lame();
    windows_resources();
}

/// On Windows, links the app's icon (`assets/icon/tinkertone.ico`) into `tinkertone.exe`,
/// for Explorer, the Start menu and shortcuts, with the name Task Manager and the file's
/// properties show. The window's own icon comes from `main::ICON_PNG`.
fn windows_resources() {
    const ICO: &str = "assets/icon/tinkertone.ico";
    println!("cargo::rerun-if-changed={ICO}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon(ICO)
        // Otherwise the package's name, synth-app.
        .set("ProductName", "TinkerTone")
        .set("FileDescription", "TinkerTone")
        .set("OriginalFilename", "TinkerTone.exe")
        .compile_for("tinkertone")
        .expect("the Windows resource compiler (rc.exe) builds the exe's icon");
}
