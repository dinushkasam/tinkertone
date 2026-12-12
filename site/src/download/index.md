# Download

<p id="version">These links always give the newest version.</p>

| System | Package |
|---|---|
| Linux (x86-64), glibc 2.39 or newer | [tinkertone-linux-x86_64.tar.gz](/download/tinkertone-linux-x86_64.tar.gz) |
| Linux (x86-64), any distribution with Flatpak | [tinkertone-linux-x86_64.flatpak](/download/tinkertone-linux-x86_64.flatpak) |
| macOS (Apple silicon) | [tinkertone-macos-arm64.tar.gz](/download/tinkertone-macos-arm64.tar.gz) |
| Windows (x86-64) | [tinkertone-windows-x86_64.zip](/download/tinkertone-windows-x86_64.zip) |

The packages aren't signed yet. Versions up to 0.2.0-beta.1 were called Audio Synth, and their files keep that name.

## Linux

The tar.gz runs on Ubuntu 24.04, Debian 13, Fedora 40 and later. It needs ALSA and D-Bus (`libasound2`, `libdbus-1-3`). Unpack it and run `tinkertone`.

On older systems, use the Flatpak:

```sh
flatpak install --user tinkertone-*-linux-x86_64.flatpak
flatpak run io.github.dinushkasam.TinkerTone
```

Up to version 0.2.1-beta the Flatpak's app ID was `io.github.dinushkasam.AudioSynth`. The new one installs beside it as a new app, with settings of its own.

## macOS

Unpack the package. Before the first run, clear the download's quarantine:

```sh
xattr -dr com.apple.quarantine tinkertone-*-macos-arm64
```

## Windows

Unpack the zip and run `TinkerTone.exe`. SmartScreen may ask first: choose **More info**, then **Run anyway**.

<script>
fetch("/latest.json")
  .then((r) => (r.ok ? r.json() : Promise.reject()))
  .then((latest) => {
    document.getElementById("version").textContent =
      "The newest version is " + latest.version + ". These links always give the newest version.";
  })
  .catch(() => {});
</script>
