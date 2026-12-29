# TinkerTone

Draw waveforms and time curves from vertices (linear, bezier or hold per segment), build instruments from them, place notes on a piano roll, and mix tracks into songs. A native Rust desktop app. It was called Audio Synth up to version 0.2.0-beta.1; the data folder keeps that name.

- Tutorial: [docs/tutorial.md](docs/tutorial.md)
- Design: [docs/design.md](docs/design.md)
- MVP design: [docs/mvp-design.md](docs/mvp-design.md), with mockups in [docs/mockups/](docs/mockups/)
- Tasks: [docs/tasks.md](docs/tasks.md)

## Prerequisites (Ubuntu)

- Rust 1.98 or newer, Flathub's: `rustup update stable` (`rust-toolchain.toml` pins the exact version; `rust-version` in `Cargo.toml` is the floor, which `cargo +1.98.0 check --workspace --all-targets --locked` checks)
- ALSA, D-Bus and PipeWire development headers (D-Bus asks for real-time audio priority; the app plays through PipeWire where it runs, else ALSA), clang, which builds PipeWire's bindings, and CMake, which builds libopus for Opus export into the app: `sudo apt install libasound2-dev libdbus-1-dev libpipewire-0.3-dev clang pkg-config cmake`

## Run

```sh
cargo run -p synth-app
```

The package is `synth-app`; the program it builds is `tinkertone` (`target/debug/tinkertone`).

MP3 export needs LAME, the MP3 encoder, as a library beside the app: `tools/build-lame.sh` builds it from LAME's 3.100 release and puts it beside the debug and release builds (it needs a C compiler and `make`). Without it, the app runs as ever and lists MP3 as unavailable, and the MP3 tests say they are skipped.

Play notes from the computer keyboard (A W S E D F T G Y H U J K play C up to the next C, Z and X change the octave), pick a sound in the Library (click to hear it, double-click to use it), shape it in the instrument editor, write notes in the piano roll, and press Space to play. The [tutorial](docs/tutorial.md) walks through all of it.

Eleven songs are in `examples/`; the first three are also the start screen's demo songs. Open one with **File → Open…** and press Space:

- `canon-in-d.synth.json`: Pachelbel's Canon in D, for the recorded violin, flute and pipe organ in canon, over a ground bass (Classic synth) and a continuo on the recorded grand piano;
- `the-lantern-road.synth.json`: an original medieval fantasy jig in D Dorian, for the recorded flute and violin (the fiddle), a drone on the recorded pipe organ, a bass (Classic synth), and frame drum, tambourine and tabor on the recorded drum kit;
- `band-demo.synth.json`: an original groove in A minor at 100 BPM, for the recorded grand piano, acoustic guitar, electric bass and drums;
- `sunlit-avenue.synth.json`: an original pop song in G major at 112 BPM, for the recorded flute, grand piano, acoustic guitar, electric bass and drums;
- `iron-engine.synth.json`: an original rock song in E minor at 136 BPM, for the drawbar organ through the rotary speaker (slow, and fast for the organ solo), and the recorded trumpet, acoustic guitar, electric bass and drums;
- `late-set.synth.json`: an original small-hours jazz blues in B♭ at 128 BPM, written straight and swung by the song's swing (8ths at 67 %, a triplet feel), for the recorded harmon-muted trumpet, plucked double bass and drums, and the drawbar organ through the rotary speaker (slow, and fast for the organ's solo);
- `still-water.synth.json`: an original ambient piece in D Lydian at 68 BPM, for the recorded quiet pipe organ, electric piano, cello, flute and bowed double bass;
- `last-stand.synth.json`: an original final showdown in D minor that lifts to E minor, at 150 BPM, for the recorded violin, cello, bowed double bass, trumpet, straight-muted trumpet, pipe organ, grand piano and drums;
- `evening-in-d.synth.json`: an original string trio in D major at 66 BPM, for the recorded violin, cello and bowed double bass;
- `quiet-chorale.synth.json`: an original four-part chorale in G major at 66 BPM, for the recorded quiet pipe organ, with the straight-muted trumpet on the tune in the second verse;
- `effects-tour.synth.json`: a piano phrase heard dry, then through the EQ, the compressor, the reverb and the delay in turn, and loud organ chords held under the limiter's ceiling.

The Lantern Road, the band demo, Sunlit Avenue and Last Stand play the first recorded kit of 0.5, whose cymbals and hi-hats play their recordings' tones. In the Library's kit only the hi-hats do: its crash and ride rang like bells in songs, so they are 0.4's again, while those four songs keep the kit they were made with. Iron Engine and Late Set keep 0.4's kit, but use the rotary speaker, and Late Set swing, both new in 0.5. So those six songs open in TinkerTone 0.5 and later; the other five still open in 0.4.

`examples/menuet-in-g.mid` is J. S. Bach's Menuet in G (BWV Anh. 114) as a MIDI file, engraved by Allen Garvin for the [Mutopia Project](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=75) and placed in the public domain; bring it in with **File → Import MIDI…**.

Debug builds abort if the audio callback allocates memory; release builds (`--release`) skip that check.

## Update check

At launch, at most once a day, the app reads `https://tinkertone.moonlitmedow.com/latest.json` to learn the newest version. If it is newer, the status bar says so ("Version 0.2.0 is out") with a **Download** link to the download page. Nothing updates by itself.

The check is a plain GET. It carries a User-Agent of `tinkertone/<version>`, and no cookie, account, machine ID or song data. It follows no redirect, so it goes to that address alone. Like any web request, it shows your IP address to the site's host, Cloudflare. If the check fails (offline, say), the app shows nothing and tries again the next day. **File → Settings… → Check for updates** switches it off; off, the app sends nothing. A build from the Microsoft Store or Flathub never checks: its store updates it.

## Feedback and crash reports

Nothing goes without your yes.

- **Help → Send feedback…** sends what you write, your email address if you give one, the app's version and your system (such as `Linux x86_64`). Nothing else: no song and no file.
- **A crash** writes a report to the app's data folder (where it keeps its settings, under `~/.local/share/` on Linux), in `Crash reports/`. It holds the version, your system, the error's message and its backtrace, which says where in the app's code it stopped. In file paths, your home folder becomes `~`, and a folder named just as your user name becomes `<user>`; your name inside a longer folder name, such as `/tmp/alice-project/`, stays. No song is in it. The next launch shows the report and asks: **Send** or **Don't send**. Send also switches on **File → Settings… → Send crash reports**, so later reports go without asking. Switch it off there to be asked again.
- **Where they go:** a POST to `https://tinkertone.moonlitmedow.com/api/report`, with the same User-Agent as the update check. The site's privacy page says how long reports are kept.
- **If sending fails** (offline, or too many reports lately), feedback waits in `Outbox/` in the data folder and a crash report in `Crash reports/`. They go at the next launch; a crash report goes then only while Send crash reports is on. Each folder keeps the newest 20; past that, the oldest is deleted. A report the site refuses is deleted, and the sheet shows the site's reason.

## Song files

The app saves a song (`.synth.json`) as JSON on one line, gzipped; instrument files saved from the Sound tab are saved the same way. It opens gzipped and plain files alike, so older indented songs and the effects tour, which is plain JSON, still open. To check that a song or instrument file opens, and see what it holds:

```sh
cargo run -p synth-analysis --bin synth-analyze -- check song.synth.json
```

It opens the file with the app's own loader and prints the tempo, time signature, length and each track's name, instrument and note count (for an instrument file, its name, category and zones). A file the app would refuse prints the app's message instead, and the command fails. To read the JSON itself, gzipped or plain:

```sh
zcat -f song.synth.json | jq .
```

## Analyse recordings

The MVP builds its instruments from recordings of real ones ([MVP design §5](docs/mvp-design.md)). `tools/fetch-recordings.sh` downloads them into `recordings/` (git-ignored), checked against `tools/recordings.lock`; it needs `curl` and `sha256sum`. All five sets come to about 1.7 GB; a path prefix fetches only some, such as the flute's 57 MB:

```sh
tools/fetch-recordings.sh iowa/Flute
cargo run --release -p synth-analysis --bin synth-analyze -- build library/flute.json
```

`build` reads a manifest (`library/flute.json`; the format is in [design §4](docs/design.md)), and writes the instrument beside it (`library/flute.instrument.json`) and its report, every zone measured against its recording (`library/reports/flute.md`). The flute takes about 12 s on the development laptop.

The analysis spike (T4.1) still runs on its own recordings (`tools/fetch-recordings.sh iowa/Flute.vib.mf.B3B4` and `tools/fetch-recordings.sh iowa/Violin.arco.ff.sulD`) with `synth-analyze spike`; it writes a report, WAV files to compare and the fitted POC instruments to `recordings/spike/`. [docs/analysis-spike.md](docs/analysis-spike.md) explains the results.

## Test

```sh
tools/build-lame.sh   # LAME, for MP3 export and its tests; once
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Releases

First set `version` in `[workspace.package]` of `Cargo.toml` to the tag without its `v`, run `cargo build` so `Cargo.lock` follows, and commit both: a tag `v0.2.0` needs `0.2.0`, and a test tag `v0.2.0-beta.1` needs `0.2.0-beta.1`. A version is `X.Y.Z` or `X.Y.Z-pre`; the site refuses build metadata (`0.2.0+build.1`), so the workflow does too. The update check compares the app's version with the newest release's, so the workflow fails at once if the tag and the version differ.

**Actions → Release → Run workflow** (`.github/workflows/release.yml`), given a tag such as `v0.1.0`, builds the app on Linux (x86-64, on Ubuntu 24.04), macOS (Apple silicon) and Windows (x86-64) and publishes a GitHub release with one package for each: `tinkertone-<tag>-linux-x86_64.tar.gz`, `tinkertone-<tag>-macos-arm64.tar.gz` and `tinkertone-<tag>-windows-x86_64.zip`. The Apple silicon app is built on an Intel Mac runner, since GitHub's Apple silicon runners are often unavailable ([runner-images #15291](https://github.com/actions/runner-images/issues/15291)); GitHub retires its Intel Mac runners in fall 2027. Each package holds the app (`tinkertone`, or `TinkerTone.exe`), its licence (`LICENSE`), this README, the songs in `examples/`, the recordings' credits (`SOURCES.md`), the fonts' licences, and `THIRD-PARTY-LICENSES.md`: the licences of the open-source libraries built into the app, which [cargo-about](https://github.com/EmbarkStudios/cargo-about) lists for that platform (`tools/about.toml`, `tools/about.hbs`). One Linux job lists all three platforms' before the builds start, with cargo-about's own Linux binary, and checks the tag against synth-app's version: cargo-about has no Intel Mac binary, so the macOS build would otherwise compile it, at macOS's per-minute rate. A library under a licence `tools/about.toml` doesn't accept, or a wrong tag, fails the release before any build starts, so a new licence gets looked at before it ships. Each package also holds LAME, the MP3 encoder, as a library beside the app, built on each runner from LAME's 3.100 tarball (checked for the package's processor, and tested on Linux and Windows), with its licence (`LAME-COPYING.txt`), its source as built in `LAME-source/` (the 3.100 tarball, the one patch and the build scripts) and `LAME.md`, which says how to rebuild or replace it. The Windows and macOS jobs also run the Opus export test (design §13, Opus tests), the Mac for its own Intel processor. Tick **draft** to look the release over before publishing it.

Release builds keep line tables for the app's own code (`debug = "line-tables-only"`, the libraries left without), so a crash report's backtrace names its files and lines. On Linux they are in the app itself. The macOS package carries them in `tinkertone.dSYM` and the Windows one in `tinkertone.pdb`, each beside the app, where its backtraces look for them.

The packages aren't signed. On macOS, clear the download's quarantine before the first run: `xattr -dr com.apple.quarantine tinkertone-<tag>-macos-arm64`. On Windows, SmartScreen may ask first: **More info → Run anyway**.

On Linux the release also has a Flatpak, `tinkertone-<tag>-linux-x86_64.flatpak`, made from the tar.gz's files, which runs on older systems too: `flatpak install --user tinkertone-<tag>-linux-x86_64.flatpak` (it fetches the Freedesktop runtime from Flathub), then `flatpak run io.github.dinushkasam.TinkerTone` or the app's menu entry. Up to 0.2.1-beta its app ID was `io.github.dinushkasam.AudioSynth`: the new one is a new app to Flatpak, which starts afresh, since a Flatpak keeps its data under its ID (`~/.var/app/<app ID>/`). Remove the old one with `flatpak uninstall io.github.dinushkasam.AudioSynth`, adding `--delete-data` to delete its settings, autosaves and My instruments too; songs saved outside it stay. It plays without real-time priority; where PipeWire runs, the status bar says so. The tar.gz needs glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 and later), ALSA and D-Bus (`libasound2`, `libdbus-1-3`). Its `tinkertone` starts `tinkertone-pipewire`, which plays through PipeWire, where `libpipewire-0.3` is installed, and otherwise `tinkertone-alsa`, built without PipeWire (`cargo build -p synth-app --no-default-features`), which plays through ALSA.

### Store builds

A build for the Microsoft Store or Flathub is made with `TINKERTONE_STORE` set to `microsoft-store` or `flathub`, such as `TINKERTONE_STORE=flathub cargo build --release -p synth-app`; any other value fails the build. Such a build never checks for updates, since its store updates it: Settings says so in place of **Check for updates**, and **Help → About** says where it came from. The release's own packages, the Flatpak among them, are built without it. The release run makes the Microsoft Store's (below); Flathub builds its own from source (Flathub, below).

### The Microsoft Store

Each release run's Windows job also makes the Microsoft Store's package, an MSIX, from a store build of the same commit: `TinkerTone.exe` with its `tinkertone.pdb`, LAME's DLL, and the zip's licences and notices. It isn't in the release, since the Store's users install it from the Store. It is in the run's artifact `microsoft-store-<tag>` (the run's page → **Artifacts**, kept 30 days), a zip of three files:

- `tinkertone-<tag>-microsoft-store.msix`, unsigned, for Partner Center: upload it to the submission's **Packages**. The Store signs it.
- `tinkertone-<tag>-test.msix`, the same package signed with a test certificate the run made, whose subject is the Store's publisher;
- `tinkertone-<tag>-test.cer`, that certificate.

The package's version is the tag's as four numbers, since an MSIX takes four and the Store keeps the last at 0: `vX.Y.Z-beta.N` is `(X+1).Y.(100·Z+N).0` and `vX.Y.Z` is `(X+1).Y.(100·Z+99).0`, so v0.3.0-beta.1 is 1.3.1.0, v0.3.0 is 1.3.99.0 and v0.3.1-beta.2 is 1.3.102.0, each higher than the one before. X+1, as the Store refuses a version starting with 0. Other tags, such as `v0.3.0-rc.1` or a beta numbered 99 or more, have no such version, and the run fails at once.

**To try the test copy** on Windows 10 1809 or later, unzip the artifact and, in PowerShell as administrator, trust the certificate for packages (Trusted People), then install:

```powershell
Import-Certificate -FilePath tinkertone-<tag>-test.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople
Add-AppxPackage tinkertone-<tag>-test.msix
```

TinkerTone is then in the Start menu. It is the Store's build, so it doesn't check for updates. If `Add-AppxPackage` says `Microsoft.VCLibs.140.00.UWPDesktop` is missing, the C runtime the app needs, which the Store installs by itself, run `Add-AppxPackage https://aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx` first. Each run makes its own certificate, so trust each run's. To remove the test copy, before installing from the Store: `Get-AppxPackage DinushkaSamaranayake.TinkerTone | Remove-AppxPackage`; and its certificates: `Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Subject -eq 'CN=3B83B131-9188-4C1D-AD92-631DB5413F91' | Remove-Item`.

**Its data:** Windows keeps an MSIX app's AppData partly apart. The Store's app uses the zip's data folder, but on Windows 10 1903 and later, what it saves new (a new autosave, a new instrument in My instruments, a settings file the zip never wrote) goes to a folder of the package's own, which the zip doesn't see and which is removed with the app. Files the zip already saved there it sees, and changes in place. So on a PC that ran the zip, the Store's app starts with the zip's settings, favourites, My instruments and autosaves, and changes to those are shared; on one that didn't, it starts empty and keeps everything apart. Before Windows 10 1903, every write it makes to AppData, changes to the zip's files included, goes to its own folder, so the zip never sees them. Songs saved elsewhere, such as in Documents, open in both as before.

### Flathub

**Not on Flathub yet:** the submission is deferred (2026-12-18, v0.3 design §6.2). Flathub's [Generative AI policy](https://docs.flathub.org/docs/for-app-authors/requirements#generative-ai-policy) bars AI-generated or AI-assisted content from manifests, even when disclosed, and bars AI tools and agents from opening a submission or writing its commit messages, description, comments or replies. AI-written code and documentation must be disclosed, with their extent, and reviewers may reject a submission for it. Flathub also generally turns down apps that have [existed only a short time](https://docs.flathub.org/docs/for-app-authors/requirements#insufficient-development-history). This manifest was written with an AI agent, like most of the app, which was then three weeks old. Until a submission, the Flatpak file on the site is the way to get TinkerTone on Linux, and the manifest here is the Flathub workflow's check that the app builds from source and that the MetaInfo passes Flathub's lint. A submission needs a manifest and a pull request made without AI, replies to the reviewers written without AI, and the app's AI-written parts disclosed.

The manifest, `tools/flathub/io.github.dinushkasam.TinkerTone.yml`, builds the app from this repository's source, offline, with the crates' list beside it, `cargo-sources.json`; the desktop entry and the MetaInfo (`tools/linux/`) come from the source. The MetaInfo's screenshots are `docs/screenshots/flathub/`, real window captures, as Flathub's quality guidelines ask: the window unmaximized, 1000 points wide and 640 tall below its title bar, at scale 2, under GNOME's default settings, four in the light style and two in the dark. They were taken in a headless GNOME Shell sealed in a bubblewrap sandbox with its own runtime folder, home and system bus: a GNOME Shell that shares your runtime folder takes your session's accessibility bus socket, and removes it when it exits. GNOME's own window screenshot (Alt+Print) leaves out TinkerTone's frame, which winit draws in subsurfaces, so each is matted from two screenshots of the whole screen, over black and over white. The sandbox's stand-in RTKit says yes, as a desktop's RTKit does for the tar.gz, so the status bar doesn't warn of no real-time priority; the Flatpak's does, as RTKit refuses its threads (Linux packages, `docs/design.md`). The MetaInfo names them at a commit rather than a branch, as Flathub asks: the pushed commit that last changed them, now `3ff426f`. When you retake them, push that commit first, then point the six URLs at its full SHA. Not at a release's tag: the MetaInfo changes before the tag exists, and the Flathub workflow's build, which fetches every screenshot, would find none. The renders in `docs/screenshots/` are the Microsoft Store's (`docs/store-listing.md`).

**Flathub** (`.github/workflows/flathub.yml`) builds the manifest from the checkout and runs `flatpak-builder-lint` on the manifest, the MetaInfo and the built repository, on pull requests and pushes that change `tools/flathub/`, `tools/linux/` or the workflow, and from **Actions → Flathub → Run workflow**.

**Each release,** beside the release's own steps below:

1. Before tagging, add the release to the MetaInfo's `<releases>`, newest first: `<release version="0.3.0" date="2027-01-15">` with a line or two on what changed; its screenshots stay at the commit that holds them (above). At a stable release, remove that version's betas: AppStream ranks `0.3.0-beta.1` above `0.3.0`, so the lint fails while both are listed. Then regenerate the crates' list, with Python's `aiohttp` and `tomlkit`:

   ```sh
   curl -fsSLO https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/41c20aa10819cdb2a4f3ca171758a96d1955c018/cargo/flatpak-cargo-generator.py
   python3 flatpak-cargo-generator.py Cargo.lock -o tools/flathub/cargo-sources.json
   ```

2. Once the app is on Flathub: after the release, set the manifest's source to its tag and commit, here and in Flathub's repository for the app, `flathub/io.github.dinushkasam.TinkerTone`:

   ```yaml
         - type: git
           url: https://github.com/dinushkasam/tinkertone.git
           tag: v0.3.0
           commit: <git rev-parse v0.3.0^{commit}>
   ```

   and copy `cargo-sources.json` there with it. Open the change as a pull request in Flathub's repository: Flathub builds it, and merging it publishes the update.

**The first submission must be a stable release.** Flathub accepts a new app only into its stable repository ([Stable releases](https://docs.flathub.org/docs/for-app-authors/requirements#stable-releases)), so betas go to the site and the Microsoft Store only; once Flathub has accepted the app, later betas can use its beta branch. At submission, a stable release must be the MetaInfo's newest `<release>`: the betas' entries carry `type="development"`, and a stable release's doesn't.

The submission is a pull request to [flathub/flathub](https://github.com/flathub/flathub), from your GitHub account, against its `new-pr` branch, holding your manifest and `cargo-sources.json`, its source set to the release's tag and commit. Flathub checks that `github.com/dinushkasam/tinkertone` exists. Once accepted, Flathub makes the app's repository and invites you to it, with write access; accept within a week, with GitHub's two-factor authentication on. Verification comes after that, not at submission ([Verification](https://docs.flathub.org/docs/for-app-authors/verification)): [log in to Flathub](https://flathub.org/login) with the GitHub account that owns `dinushkasam/tinkertone`, open the **Developer Portal**, choose the app, then **Verification**, and follow its steps. An `io.github.` ID is verified through that login: no domain is needed.

### The site and the downloads

The site, [tinkertone.moonlitmedow.com](https://tinkertone.moonlitmedow.com), is in `site/` and runs on Cloudflare's free plan (design §12, Site): the pages, built with mdBook, and Pages Functions for the downloads, `latest.json` and the app's reports. **Site** (`.github/workflows/site.yml`) tests and deploys it on each push to main that changes `site/`. It answers at its Pages address, `https://audio-synth.pages.dev`, too, directly and with no redirect: versions up to 0.2.0-beta.1, called Audio Synth then, check for updates and send reports there, and follow no redirect. To try it locally, with Node 24: `cd site && npm ci && npm test`, or, with mdBook 0.5.4, `mdbook build && npx wrangler pages dev` to serve it.

When a release is published, **Downloads** (`.github/workflows/downloads.yml`) copies its four packages to the R2 bucket. Then, if it is the repository's latest release, it writes `latest.json`, which the app's update check reads. The download page's links, such as `https://tinkertone.moonlitmedow.com/download/tinkertone-linux-x86_64.tar.gz`, always lead to the latest release's package; each version's package also has its own link, such as `/download/tinkertone-v0.3.0-linux-x86_64.tar.gz`. Releases up to 0.2.0-beta.1 are named `audio-synth-…`: their links keep working, the stable links take either name (`/download/audio-synth-linux-x86_64.tar.gz` too), and each leads to the newest release's package under the name it was released with. Downloads starts by itself once for each way a release becomes public: when a pre-release is published, when a release is published, and when a pre-release is promoted to a release. Release starts it too, when it publishes a release itself rather than a draft. To copy a release again: **Actions → Downloads → Run workflow**, with its tag.

**A test release:** run Release as a draft. On the draft's page, tick **Set as a pre-release** and publish it. A pre-release is never the latest release, so its packages go to their own links and `latest.json` stays as it is: no one is told. To make it the latest later, untick **Set as a pre-release**, tick **Set as the latest release** and save: Downloads runs by itself and writes `latest.json`.

**Reports:** each feedback or crash report the app sends is kept in the D1 database `audio-synth-reports` and opened as an issue in the private repository `dinushkasam/audio-synth` (`REPORTS_REPO` in `site/wrangler.toml`), labelled `feedback` or `crash`, so reports never show in public. If GitHub doesn't take it, for example because the token has run out, the report is still kept, without an issue. To list those, from `site/`:

```sh
npx wrangler d1 execute audio-synth-reports --remote --command "SELECT id, received, kind, version, os, email, message FROM reports WHERE issue IS NULL"
```

#### The first release, step by step

Each step says how to check it. Steps 1 to 8 are once only; 9 to 14 are each release's, and 15 is `v0.3.0`'s alone.

1. **GitHub Actions can run:** fix the account's billing, or raise the Actions budget (**Settings → Billing and plans**). *Check:* no failed payment shows there, and the next workflow you start isn't refused.
2. **A Cloudflare account, with R2 activated.** Sign up on the free plan, then **Storage & databases → R2** and complete its checkout; it costs nothing within the monthly allowance. Without it, the first Site run fails at its first R2 command, before the database and the Pages project are made. *Check:* the R2 page shows **Create bucket** rather than the checkout.
3. **Copy the account ID:** **Account home → ⋯ → Copy account ID**. *Check:* 32 hex characters.
4. **A Cloudflare API token:** **My Profile → API Tokens → Create Token → Create Custom Token**, with three Account permissions: **Cloudflare Pages: Edit**, **Workers R2 Storage: Edit** and **D1: Edit**, for your account only. Nothing else is needed: wrangler reads the account from the `CLOUDFLARE_ACCOUNT_ID` variable, so it never lists accounts, and needs no **Account Settings: Read**. *Check:* the token's summary lists exactly those three.
5. **A GitHub token for the reports, and their labels.** **Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token**. Resource owner: dinushkasam. Repository access: **Only select repositories**, audio-synth. Permissions: **Issues: Read and write** (GitHub adds **Metadata: Read** itself). The issue's label is set only because you can push to the repository; GitHub drops labels silently for those who can't. An expiry of a year, renewed, is safer than none; when it runs out, reports are kept but open no issues: make a new token, update the secret and run Site again. GitHub also deletes a token that goes unused for a year. Then make the labels once, as the deploy has no right to:

   ```sh
   gh label create feedback --repo dinushkasam/audio-synth --force --color 0e8a16 --description "Sent from the app's Send feedback" && gh label create crash --repo dinushkasam/audio-synth --force --color b60205 --description "A crash report sent from the app"
   ```

   *Check:* `gh label list --repo dinushkasam/audio-synth` shows both.
6. **Two secrets, then one variable** (**Settings → Secrets and variables → Actions**): the secrets `CLOUDFLARE_API_TOKEN` and `REPORTS_GITHUB_TOKEN`, then the variable `CLOUDFLARE_ACCOUNT_ID` (an account ID isn't secret). Until the variable is set, Site and Downloads skip their jobs, so they start no runner and cost nothing. To stop reports opening issues later, delete `REPORTS_GITHUB_TOKEN` and run Site: it deletes the site's copy too. *Check:* the Actions secrets and variables pages list them.
7. **Actions → Site → Run workflow,** on main (on another branch its job is skipped). Its first run makes the R2 bucket `audio-synth-downloads`, the D1 database `audio-synth-reports` with its tables, and the Pages project `audio-synth`, then deploys the site. Later runs leave what exists. *Check:* the run is green, [tinkertone.moonlitmedow.com](https://tinkertone.moonlitmedow.com) and [audio-synth.pages.dev](https://audio-synth.pages.dev) both open (the first needs the custom domain set on the Pages project), and `curl -i https://audio-synth.pages.dev/latest.json` answers 404 (no release yet).
8. **A test report, before the costly Release run:**

   ```sh
   curl -i https://tinkertone.moonlitmedow.com/api/report -H 'Content-Type: application/json' --data '{"kind":"feedback","version":"0.1.0","os":"Linux x86_64","message":"A test from the README"}'
   curl -i https://tinkertone.moonlitmedow.com/api/report -H 'Content-Type: text/plain' --data 'not JSON'
   ```

   *Check:* the first answers 201 and opens an issue labelled `feedback`; the second answers 415. Don't go on until both do.
9. **Set the version** on main, as above, for example `0.2.0-beta.1`, in `Cargo.toml` and `Cargo.lock`. *Check:* `cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name == "synth-app") | .version'` prints it.
10. **Actions → Release → Run workflow,** with the tag (`v0.2.0-beta.1`) and **draft** ticked. *Check:* the run is green and the draft has four packages: the Linux tar.gz and Flatpak, the macOS tar.gz and the Windows zip; the run's artifacts have `microsoft-store-<tag>`, with the Store's MSIX, its test copy and the certificate (The Microsoft Store, above).
11. **Publish it as a pre-release:** on the draft's page, tick **Set as a pre-release** and publish. *Check:* a Downloads run starts by itself and is green; `curl -I https://tinkertone.moonlitmedow.com/download/tinkertone-v<version>-linux-x86_64.tar.gz` answers 200; `latest.json` hasn't changed.
12. **Before promoting, check every package's crash report:** run each with `--crash-test`, then start it again: the tar.gz's `./tinkertone` (and `./tinkertone-pipewire` and `./tinkertone-alsa` each), the Flatpak (`flatpak run io.github.dinushkasam.TinkerTone --crash-test`), macOS's `./tinkertone`, Windows' `TinkerTone.exe`, and the Store's test copy, installed as above, inside its package: `$p = Get-AppxPackage DinushkaSamaranayake.TinkerTone; Invoke-CommandInDesktopPackage -PackageFamilyName $p.PackageFamilyName -AppId TinkerTone -Command "$($p.InstallLocation)\TinkerTone.exe" -Args --crash-test`, then start it from the Start menu. *Check:* each next launch's sheet shows a report whose backtrace names `crates/synth-app/src/….rs` files and lines (PR #246, "What the next release run must show").
13. **Promote it:** untick **Set as a pre-release**, tick **Set as the latest release** and save. *Check:* a Downloads run starts by itself and is green; `latest.json` names the new version; `curl -I https://tinkertone.moonlitmedow.com/download/tinkertone-linux-x86_64.tar.gz` redirects to the new version's package; and an older app with the update check (a build of main from before step 9, whose version is lower, its last check over a day old) shows "Version <version> is out"; v0.2.0-beta.1 itself, which checks `audio-synth.pages.dev`, should too. v0.1.0 has no update check.
14. **The Microsoft Store:** in Partner Center, start a new submission for TinkerTone. Unzip the release run's artifact `microsoft-store-<tag>` (step 10; kept 30 days) and upload `tinkertone-<tag>-microsoft-store.msix`, the unsigned one, to the submission's **Packages**. The first submission also needs Partner Center's other required pages, each from [docs/store-listing.md](docs/store-listing.md): **Pricing and availability** (free; the rest as Partner Center sets it), **Properties** (the category, the privacy policy URL, the website and the support contact), **Age ratings** (the questionnaire's answers), **Store listings** (the description, the screenshots and the rest), and **Submission options** (the reason for the restricted capability `runFullTrust`). A later submission starts from the last one, so change only what changed. Then **Submit for certification**. *Check:* every page shows as complete before Partner Center lets you submit; Packages takes the package without errors, x64, its version the tag's (The Microsoft Store, above: `1.3.1.0` for `v0.3.0-beta.1`) and higher than the last submission's; the Store certifies it; and the app installed from the Store starts, plays, and says "From the Microsoft Store" in **Help → About**.
15. **Flathub:** the submission planned for `v0.3.0` is deferred (Flathub, above).

#### The free plan's limits

- **Requests:** the Functions share 100,000 requests a day; past that, they fail until midnight UTC. The pages themselves are free and unlimited. Each update check is one request, a download from the page's link two (the link and the package), and each report one.
- **R2:** 10 GB of storage. v0.1.0's three packages came to 59 MB; since then the tar.gz has grown to 53 MB and the Flatpak has come, so a release takes about 150 MB, and the bucket holds about 60 releases. To delete an old one's packages: `npx wrangler r2 object delete audio-synth-downloads/<name> --remote`. Downloads themselves cost nothing. wrangler uploads files of up to 300 MiB.
- **D1:** 5 GB, and 100,000 rows written a day; a report writes about four.
- **GitHub:** 80 new issues a minute and 500 an hour at most; past that, reports are kept without issues. The limit per address, 10 reports an hour, comes first.

## Licence

TinkerTone is free software under the GNU General Public License, version 3 or later (`LICENSE`). The recordings keep their own licences (`library/SOURCES.md`), the fonts the SIL Open Font License, and LAME, the MP3 encoder, the GNU Lesser General Public License. The GPL doesn't cover the name TinkerTone or its icon.

The source is at [github.com/dinushkasam/tinkertone](https://github.com/dinushkasam/tinkertone). It started from a private repository: issue and PR numbers from before version 0.3 refer to that one.
