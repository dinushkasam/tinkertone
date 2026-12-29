# TinkerTone — Tasks

Design: [design.md](design.md) for the POC and what exists, [mvp-design.md](mvp-design.md) for the MVP, [beta-design.md](beta-design.md) for the beta, [v0.3-design.md](v0.3-design.md) for 0.3, [v0.4-design.md](v0.4-design.md) for 0.4, [v0.5-design.md](v0.5-design.md) for 0.5. Each task has a GitHub issue, linked after its name, and each milestone a GitHub milestone. A task's PR ticks its box; "Done when" items only you can check (listening, another app, a sign-off) stay open checkboxes in that PR until you confirm them.

Conventions:

- One branch and pull request per task; the PR says `Closes #<issue>` and ticks the task's box here. It is merged once the checks below pass.
- Commit messages start with the task ID, e.g. `T0.2: curve evaluation`.
- Every task leaves `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passing.
- M0 predates the remote: its tasks went straight to `main`, and its review fixes came in [#1](https://github.com/dinushkasam/audio-synth/pull/1).
- From 0.3 on, the work is in the public repository [`dinushkasam/tinkertone`](https://github.com/dinushkasam/tinkertone) (v0.3-design §6.5). Issue and PR numbers before it refer to the private repository it started from.

## M0 — Hear a drawn wave

Exit: you draw a cycle, hold a key, and hear every edit live; a C7 saw shows no aliasing.

- [x] **T0.1 Workspace** — [#2](https://github.com/dinushkasam/audio-synth/issues/2)
  - Before starting: run `rustup update stable` (egui 0.37 needs Rust 1.95 or newer; local stable is 1.91).
  - Cargo workspace (edition 2024, resolver 3) with `synth-core` (library) and `synth-app` (binary).
  - `rust-toolchain.toml` pins the current stable (1.100.0) with rustfmt and clippy.
  - Lints and shared dependency versions (design §12) live in the root manifest; a dependency is added there when a crate first uses it (cargo warns about unused ones).
  - Done when: `cargo build`, `cargo test` and `cargo clippy --all-targets -- -D warnings` pass, and `cargo run -p synth-app` opens a window titled "Audio Synth POC".
- [x] **T0.2 Curve model and evaluation** (needs T0.1) — [#3](https://github.com/dinushkasam/audio-synth/issues/3)
  - `Curve`, `Point`, `Interp`, `Handle` with serde.
  - `eval(x)` and `sample(n)`; bezier x(s) = x solved by bisection; right-continuous jumps.
  - Done when tests show:
    - each interpolation, jumps and the wrap evaluate correctly;
    - in a property test, random handles always give finite values and a monotonic x(s).
- [x] **T0.3 Curve editing** (needs T0.2) — [#4](https://github.com/dinushkasam/audio-synth/issues/4)
  - Domain type: x range, fixed ends, y range.
  - Insert, remove and move points; set the interpolation (Linear → Bezier keeps the shape); move a handle.
  - Basic shapes: sine, triangle, saw, square.
  - Done when: a property test applies 10 000 random edits and every invariant in design §3 holds after each one.
- [x] **T0.4 Wave baking** (needs T0.2) — [#5](https://github.com/dinushkasam/audio-synth/issues/5)
  - 2048-point FFT bake into 10 band-limited levels, with DC removal, a shared normalisation factor and a guard sample.
  - Harmonic magnitudes 1–32 for display.
  - Done when tests show:
    - mean ≈ 0;
    - no energy above each level's limit;
    - level 0 peaks at 1.0;
    - a sine stays a sine at every level;
    - a flat curve gives silence without NaN.
- [x] **T0.5 Oscillator, voice pool, offline render** (needs T0.4) — [#6](https://github.com/dinushkasam/audio-synth/issues/6)
  - `Engine::process` in blocks of at most 32 samples; f64 phase; table level choice. (The crossfade when a voice's level changes moved to T1.3: pitch is constant per note until the pitch envelope exists, so it could neither run nor be tested here.)
  - A fixed gate envelope (5 ms attack and release) until M1.
  - A 16-voice audition pool that steals the oldest voice (preferring released ones).
  - An `Offline` renderer for tests (and later WAV export).
  - Done when:
    - A4 renders at 440 Hz ± 0.01 Hz;
    - a C7 saw's inharmonic energy is at least 60 dB below the fundamental (a naive table lookup fails this);
    - `process` runs under `assert_no_alloc` in a test.
- [x] **T0.6 Audio output and keyboard audition** (needs T0.5) — [#7](https://github.com/dinushkasam/audio-synth/issues/7)
  - cpal default host, device and config; f32 output, converted for other formats.
  - `Engine` runs in the callback, wrapped in `assert_no_alloc` in debug builds.
  - rtrb command and retired queues; atomics for callback load.
  - Computer-keyboard audition (design §9).
  - Done when: holding A plays a saw at C4 cleanly, Z and X shift the octave, and a debug run shows callback load with no allocation aborts.
- [x] **T0.7 Curve editor widget** (needs T0.3) — [#8](https://github.com/dinushkasam/audio-synth/issues/8)
  - egui widget drawing grid, curve (traced exactly by `Curve::polyline`), points and handles; the interactions in design §9; axes that follow the domain.
  - Returns an egui `Response` whose `changed()` reports edits (the egui convention; `drag_stopped()` marks the end of a drag).
  - Wave mode draws the next cycle faded and shows the shape buttons.
  - Done when:
    - you can draw a sine, a square (Hold) and a saw;
    - no interaction produces an invalid curve;
    - a 64-point curve redraws at 60 fps.
- [x] **T0.8 Live edit loop** (needs T0.4, T0.6, T0.7) — [#9](https://github.com/dinushkasam/audio-synth/issues/9)
  - Each edit is baked and sent with `SetInstrument`.
  - Harmonics bar chart under the editor.
  - Retired `Arc`s are dropped on the UI thread.
  - Done when: dragging a point while holding a key changes the sound without dropouts, and the chart follows the drag.

## M1 — Instrument-like sounds

Exit: you approve 8 presets, and a kick and a piano-ish sound can be built from curves alone.

- [x] **T1.1 Envelopes** (needs M0) — [#10](https://github.com/dinushkasam/audio-synth/issues/10)
  - `Envelope` and `Sustain::{Point, Loop}`; 1 kHz bake.
  - Clock rules from design §4: held, loop, note-off, scaled release with its fallback, one-shot, end.
  - Done when: unit tests cover each rule, including note-off during the attack and a sustain level below 0.001.
- [x] **T1.2 Instrument model and bake** (needs T1.1) — [#11](https://github.com/dinushkasam/audio-synth/issues/11)
  - `Instrument`: 1–8 keyframes, morph, amp, pitch, tone gain, optional noise, gain.
  - Bake to `BakedInstrument`; JSON serde.
  - Done when:
    - a JSON round trip gives an equal instrument;
    - baking an 8-keyframe instrument takes under 8 ms in a release build (fits a 60 fps frame).
- [x] **T1.3 Voice engine with envelopes and morph** (needs T1.2) — [#12](https://github.com/dinushkasam/audio-synth/issues/12)
  - Per-block amp (ramped), pitch (semitones → ratio), morph (keyframe crossfade), velocity and gain.
  - When pitch moves a voice to another table level, crossfade the two levels across that block (moved here from T0.5).
  - One clock per envelope; the voice ends at amp's end, fading over 5 ms if needed.
  - Done when offline tests show:
    - an A4 whose pitch envelope starts at +12 semitones renders 880 Hz at the start;
    - morph 0 → 1 moves the spectrum from keyframe 1 to keyframe 2;
    - the RMS over time follows the amp curve;
    - voices are freed when amp ends.
- [x] **T1.4 Noise layer** (needs T1.3) — [#13](https://github.com/dinushkasam/audio-synth/issues/13)
  - xorshift32 seeded per (track, note sequence number).
  - TPT state-variable filter (low-, band-, high-pass; the band-pass has unity gain at its centre); level envelope; tone gain.
  - Done when:
    - the same seed gives identical output;
    - a 5 kHz high-pass attenuates a 500 Hz band by at least 30 dB;
    - tone gain 0 leaves noise only.
- [x] **T1.5 Instrument editor UI** (needs T1.3, T1.4) — [#14](https://github.com/dinushkasam/audio-synth/issues/14)
  - Keyframe tabs: add, duplicate, delete.
  - Lanes for amp, pitch, morph and noise with domain axes; sustain and loop marking; filter and gain controls.
  - Done when: starting from "Init", you can build a kick in the UI and hear each change live.
- [x] **T1.6 Presets** (needs T1.5) — [#15](https://github.com/dinushkasam/audio-synth/issues/15)
  - The 8 presets in design §11 as JSON in `presets/`, embedded in the binary; a 9th, Flute, was added at the M1 review.
  - Preset picker; import and export of a preset file (rfd).
  - Done when:
    - you approve each preset by ear;
    - a test renders each preset for 2 s at velocity 1 with finite samples, |mean| < 0.001, and peak ≤ 1.0 before the master clipper.

## M2 — One track

Exit: you compose a looped phrase on one track and edit it while it plays.

- [x] **T2.1 Song model** (needs M1) — [#16](https://github.com/dinushkasam/audio-synth/issues/16)
  - `Project`, `Track`, `Note` (960 PPQ).
  - Add, move, resize and delete notes, keeping each track sorted; serde.
  - Done when: unit tests cover each edit and the sort order.
- [x] **T2.2 Song compilation** (needs T2.1) — [#17](https://github.com/dinushkasam/audio-synth/issues/17)
  - Ticks → samples per event in f64; `CompiledSong` with the song end.
  - Done when: tests show exact sample positions at 60, 120 and 173 BPM, at both 44.1 and 48 kHz.
- [x] **T2.3 Sequencer** (needs T2.2) — [#18](https://github.com/dinushkasam/audio-synth/issues/18)
  - Transport commands (play, stop, seek, loop) and per-track cursors.
  - Blocks cut at note-ons and at the loop end; hold countdown per voice.
  - Loop wrap and stop release voices; cursors re-seek on `SetSong`.
  - Done when offline tests show:
    - notes start on their exact sample;
    - loops wrap exactly;
    - swapping in an identical song mid-render gives bit-identical output.
- [x] **T2.4 Piano roll** (needs T2.1) — [#19](https://github.com/dinushkasam/audio-synth/issues/19)
  - Grid with bars and beats; a key strip that auditions.
  - Add, move, resize and delete notes with snap; scroll and zoom.
  - Playhead; ruler seek and loop range.
  - Done when: every piano-roll interaction in design §9 works on a 500-note track at 60 fps.
- [x] **T2.5 Transport bar** (needs T2.3, T2.4) — [#20](https://github.com/dinushkasam/audio-synth/issues/20)
  - Play/stop (Space), BPM, loop toggle, snap; the view follows the playhead.
  - Done when: you can loop 4 bars, edit notes while they play, and hear the changes on the next pass.
- [x] **T2.6 Fade on steal** (needs T2.3) — [#21](https://github.com/dinushkasam/audio-synth/issues/21)
  - A 4-slot tail pool; a stolen voice fades out over 5 ms.
  - Done when: a voice-level test shows a stolen voice reaching silence within 5 ms with a steadily falling gain, and 24 overlapping notes on one track keep 16 sounding.

## M3 — Song

Exit: the POC exit criteria in design §1 hold.

- [x] **T3.1 Tracks and mixer** (needs M2) — [#22](https://github.com/dinushkasam/audio-synth/issues/22)
  - Add, remove and rename tracks (up to 16); a preset picker per track.
  - Gain (dB), pan, mute, solo, sent as `SetTrackMix`; meters.
  - Done when: 4 tracks with different presets play together and every control is audible.
- [x] **T3.2 Master bus** (needs T3.1) — [#23](https://github.com/dinushkasam/audio-synth/issues/23)
  - Master gain, soft clipper, master meter, callback-load display.
  - Done when: tests show the clipper is the identity below −1 dBFS, continuous, and never above 1.0.
- [x] **T3.3 Project files** (needs T3.1) — [#24](https://github.com/dinushkasam/audio-synth/issues/24)
  - New, Open, Save, Save As (rfd); `format` and `version` fields; an unsaved-changes marker.
  - Done when:
    - save then load gives an equal project;
    - opening an unknown version shows an error and keeps the open project.
- [x] **T3.4 WAV export** (needs T3.3) — [#25](https://github.com/dinushkasam/audio-synth/issues/25)
  - A worker thread with its own `Engine` at 48 kHz.
  - 32-bit float stereo, release tails capped at 10 s, a progress bar.
  - Done when: exporting the same project twice gives byte-identical files, and they open in Audacity.
- [x] **T3.5 Demo songs and performance check** (needs T3.4) — [#26](https://github.com/dinushkasam/audio-synth/issues/26)
  - Two demo projects in `examples/`, each with at least 4 tracks:
    - classical: Pachelbel's Canon in D (public domain) — ground bass, continuo, and violin, flute and organ in canon (`canon-in-d.synth.json`);
    - medieval fantasy: "The Lantern Road", an original D Dorian jig — flute, fiddle, drone, bass, frame drum, tambourine and tabor (`the-lantern-road.synth.json`).
  - Done when: they play without dropouts at the default buffer size with callback load under 25 %, and you sign off the POC exit criteria.

## M4 — Foundation

Exit: the app has its new shell, look and shortcuts, every edit can be undone, saving is safe, and the analysis spike has set the realism targets.

- [x] **T4.1 Analysis spike** (needs M3) — [#53](https://github.com/dinushkasam/audio-synth/issues/53)
  - The first pieces of `crates/synth-analysis` (mvp-design §5.6): reading AIFF and WAV (`symphonia`), pitch (YIN), overtone tracking, loudness and pitch envelopes.
  - `tools/fetch-recordings.sh` and `tools/recordings.lock` for two Iowa notes, flute A4 at mf and violin A4 at ff; `recordings/` is git-ignored.
  - Two renders per note:
    - the POC engine, with curve keyframes from the measured overtones, the measured envelopes and one noise band;
    - additive resynthesis of the measured overtones, as the ceiling.
  - The §5.3 measures for both renders, a report, and WAV pairs to compare.
  - Done when: you have heard the pairs, and the §5.3 targets, keyframe count, zone spacing and number of noise bands are agreed and written into mvp-design.
- [x] **T4.2 Visual design and mockups** (needs M3) — [#54](https://github.com/dinushkasam/audio-synth/issues/54)
  - The theme of mvp-design §2.2: Inter and JetBrains Mono embedded, dark and light colours, spacing, corners and motion; Material Symbols icons.
  - Static mock screens drawn with egui (sample data, no behaviour) for the shell and every view in §2: Arrange, Piano roll, Sound, Mixer, Library, the start screen and a tour step. They are rendered headless in both themes into `docs/mockups/`.
  - Done when: you approve the mockups, and the theme applies to the existing app.
- [x] **T4.3 Docking shell** (needs T4.2) — [#55](https://github.com/dinushkasam/audio-synth/issues/55)
  - The transport bar, track list and status bar are fixed; the device, load, voices and keyboard octave move to the status bar.
  - An `egui_dock` area with the existing views as tabs: Piano roll, and Sound (today's instrument editor). Later views join it as they are built.
  - The View menu, ready-made layouts and Reset layout.
  - The layout, panel sizes, theme and UI scale persist (eframe persistence; `egui_dock` with `serde`).
  - Done when: UI tests split, merge, close and reopen tabs and reset the layout, and the layout and theme survive a restart.
- [x] **T4.4 Action registry, tooltips, icons and shortcuts** (needs T4.3) — [#56](https://github.com/dinushkasam/audio-synth/issues/56)
  - The registry of mvp-design §2.3: every command once, with its label, icon, tooltip, shortcut, and an availability check that gives a reason.
  - Built from it:
    - the File, View and Help menus (the Edit menu comes with its first commands in T4.6);
    - icon buttons on the transport bar and track rows;
    - tooltips, with disabled reasons, on every control;
    - the §2.3 shortcuts for the commands that exist.
  - Done when: a test walks the registry, checking that every action has a label, a tooltip, and a shortcut that clashes neither with another action nor with the computer-keyboard piano. UI tests check tooltips and disabled reasons on the controls.
- [x] **T4.5 Model v2 and file upgrades** (needs M3) — [#57](https://github.com/dinushkasam/audio-synth/issues/57)
  - Copy-on-write tracks: instrument and notes in `Arc`s, with serde's `rc` feature (mvp-design §3.3).
  - Version 2 of projects and instruments (§3.1, §3.2, §3.4):
    - projects gain a time signature (4/4 until T5.2), length, track colours and scale;
    - an instrument is a set of zones, each holding a POC sound;
    - later tasks add their own fields with defaults, so files saved during development keep opening.
  - Version 1 projects and preset files upgrade when opened; files save as version 2 under the new format names.
  - Done when: the POC demo songs and presets open upgraded and render bit-identically to before; save then open gives an equal project (proptest); editing a copy leaves the original unchanged.
- [x] **T4.6 Undo and redo** (needs T4.4, T4.5) — [#58](https://github.com/dinushkasam/audio-synth/issues/58)
  - A history of 200 snapshots (mvp-design §2.13, §3.3).
    - A drag or slider move is one step.
    - The Edit menu, with Undo naming the step, and Redo.
    - Shortcuts: Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y.
  - After undo or redo, only the changed tracks, instruments and song are sent again.
  - Done when: UI tests undo and redo every kind of project edit that exists, each drag is one step, and undoing back to the saved state clears the `*`.
- [x] **T4.7 Unsaved changes, autosave and recent files** (needs T4.6) — [#59](https://github.com/dinushkasam/audio-synth/issues/59)
  - Save, Don't save or Cancel before New, Open and quitting.
  - Autosave every 60 s while there are unsaved changes, into eframe's storage folder; after a crash, the recovered copy is offered at launch.
  - File → Open recent, with the last 10 files.
  - Done when: UI tests cover each answer to the prompt, autosave on a simulated clock, recovery after a simulated crash, and the recent list across restarts.
- [x] **T4.8 Settings and device choice** (needs T4.4) — [#60](https://github.com/dinushkasam/audio-synth/issues/60)
  - Settings (mvp-design §2.14):
    - output device, buffer size and sample rate;
    - the computer-keyboard piano on or off;
    - theme, accent, UI scale and Reduce motion.
  - Changing the device restarts the audio stream and sends everything again; a missing device falls back to the default, with a notice.
  - Done when: tests show the settings persist and a stream restart sends the instruments, song and mix again; you switch device or buffer size while the app runs, and it keeps playing.

## M5 — Composing

Exit: you write a multi-track song in 3/4 with triplets, using the Arrange view, many-note edits, velocities and a MIDI keyboard, and import a MIDI file.

- [x] **T5.1 Song length and loop points** (needs T4.6) — [#61](https://github.com/dinushkasam/audio-synth/issues/61)
  - The end marker (mvp-design §2.8):
    - dragged or typed;
    - playback stops at it, and export renders up to it plus the tails;
    - notes placed past it extend it.
  - The loop: each edge dragged on its own, drag to move it, right-click Set loop start and Set loop end, transport fields, and Ctrl+[ and Ctrl+].
  - Done when: UI and engine tests cover every loop interaction, stopping at the end, the export length and the extending end, each change undoable.
- [x] **T5.2 Time signatures and triplet snaps** (needs T5.1) — [#62](https://github.com/dinushkasam/audio-synth/issues/62)
  - Time signatures 2/4, 3/4, 4/4, 5/4, 6/8, 7/8, 9/8 and 12/8 (§2.4). Bars, the ruler, the grid, the default loop and the end marker follow them.
  - Snaps: bar, beat, 1/8, 1/16, 1/32, 1/8T, 1/16T and off. The compiled song carries the beat and bar lengths.
  - Done when: tests check the bar length of every signature, snapping to triplets, and a 3/4 song's loop and end; upgraded POC files stay in 4/4.
- [x] **T5.3 Piano roll tools and editing many notes** (needs T4.6) — [#63](https://github.com/dinushkasam/audio-synth/issues/63)
  - Select, draw and erase tools (keys 1, 2, 3); box-select, Shift to add, Ctrl+A (§2.7).
  - Selected notes move, resize, transpose, quantize and delete together.
    - Ctrl-drag copies.
    - Cut, copy, paste and duplicate.
    - The arrow keys nudge and transpose.
    - Alt still ignores the snap.
  - Done when: UI tests cover each operation on several notes, each as one undo step.
- [x] **T5.4 Velocity lane** (needs T5.3) — [#64](https://github.com/dinushkasam/audio-synth/issues/64)
  - A lane under the notes with a bar per note: drag one, or draw a line across several; selected notes change together.
  - Done when: UI tests set single and ramped velocities, and a render test hears them.
- [x] **T5.5 Arrange view and track reordering** (needs T5.2) — [#65](https://github.com/dinushkasam/audio-synth/issues/65)
  - The Arrange tab (§2.6):
    - lanes with each track's notes, under the ruler, loop, end marker and playhead;
    - range selection across lanes, with cut, copy, paste, duplicate and delete;
    - insert and delete bars;
    - double-click opens Piano roll.
  - Tracks reorder by dragging in the track list; the engine's `MoveTrack` keeps sounding notes with their tracks.
  - Arrange joins Compose, above the Piano roll, and Compose becomes the layout the app starts in and Reset layout restores (mvp-design §2.1).
  - Done when: UI tests cover the range operations across tracks, and an engine test moves a track while notes sound, with every track playing on unchanged.
- [x] **T5.6 Scale helper and ghost notes** (needs T5.3) — [#66](https://github.com/dinushkasam/audio-synth/issues/66)
  - A key and scale picker: major, minor, the church modes, pentatonic and blues. Rows outside the scale are shaded, and notes can optionally snap to it.
  - Other tracks' notes shown faintly, on or off.
  - Done when: tests check scale membership for every scale and that snapping moves notes to the nearest degree, and a render shows ghost notes only from other tracks.
- [x] **T5.7 MIDI keyboard input** (needs T4.8) — [#67](https://github.com/dinushkasam/audio-synth/issues/67)
  - `midir` input; Settings gains the MIDI input device (§2.14).
  - A lock-free MIDI queue into the engine, carrying notes with velocity and the sustain pedal.
  - `MidiTarget` follows the selected track.
  - Keys light on the key strip, and devices may come and go.
  - Done when: engine tests play queued MIDI events at their velocities and hold note-offs under the pedal; you play a USB keyboard and hear velocity and pedal.
- [x] **T5.8 Recording with metronome and count-in** (needs T5.2, T5.7) — [#68](https://github.com/dinushkasam/audio-synth/issues/68)
  - A record arm per track; Record (Ctrl+R) with an optional one-bar count-in; Metronome (Ctrl+M).
  - The engine stamps the notes played and returns them.
    - On stop they join the armed track, optionally quantised, as one undo step.
    - Pedal-held notes lengthen.
    - The computer keyboard records too.
  - Done when: an engine test records MIDI events at known samples offline and gets the right ticks; a UI test makes a recording one undo step; you record a phrase from a MIDI keyboard.
- [x] **T5.9 MIDI file import and export** (needs T5.2) — [#69](https://github.com/dinushkasam/audio-synth/issues/69)
  - Import (`midly`):
    - up to 16 tracks with notes, listing any left out;
    - channel 10 becomes the drums, and other channels get the nearest instrument for their General MIDI program (POC presets until M7);
    - the first tempo and time signature.
  - Export: notes, tempo and time signature, with drums on channel 10.
  - Done when: export then import gives the same notes, tempo and time signature, and a type-1 file of a public-domain piece imports into playable tracks.

## M6 — Sound engine

Exit: zoned instruments with spectral keyframes, partials, a tone filter, unison and effects play within the performance budget, and the Sound and Mixer views edit them.

- [x] **T6.1 Stereo tracks and smoothing** (needs T4.5) — [#70](https://github.com/dinushkasam/audio-synth/issues/70)
  - Stereo voices and track buses. Pan is a constant-power balance that keeps the POC's result for a centred voice (mvp-design §4.3).
  - Gains and pans glide over 20 ms; `SetStrip` and `SetMaster` replace `SetTrackMix` and `SetMasterGain`.
  - The null test stays in the suite as the lasting check that upgraded POC files sound as before, presets included: T4.5 checked that once, by hashes (M4 review).
  - Done when: the POC demo songs and presets null against their POC renders below −60 dBFS; a gain jump ramps over 20 ms without a step; the audio thread still doesn't allocate.
- [x] **T6.2 Zones and baking** (needs T6.1) — [#71](https://github.com/dinushkasam/audio-synth/issues/71)
  - Zone choice (§4.1): the key table, velocity crossfades, root keys and fixed pitch.
  - Baking (§4.2):
    - zone-aware tables up to 96 kHz, each level only as long as it needs, re-baked for faster devices;
    - a cache keyed by content and levels;
    - background baking.
  - Done when:
    - tests check zone choice, crossfade weights and fixed pitch, and that culled tables render like full ones within −60 dB;
    - a 100-zone instrument loads without stalling the UI;
    - memory per zone meets the §4.2 budget.
- [x] **T6.3 Spectral keyframes** (needs T6.2) — [#72](https://github.com/dinushkasam/audio-synth/issues/72)
  - `Wave::Harmonics` (up to 512 harmonics), baked by inverse FFT, with editable harmonic bars (§3.2).
  - Conversion both ways: a curve to harmonics by FFT, and harmonics to a curve by RDP and bezier fitting.
  - A morph that keeps up with a fast-darkening release: either harmonic levels morphed in dB, or keyframes placed densely where the spectrum changes fast. The task picks one (analysis spike, finding 8).
  - Done when:
    - a harmonics keyframe bakes to the same table as the equivalent curve;
    - conversions round-trip within a set spectral error;
    - morphing between keyframes with shared phases moves each harmonic's level smoothly;
    - a note whose upper overtones fade 30 dB faster than its fundamental over 0.2 s keeps them within 3 dB between keyframes.
- [x] **T6.4 Partials** (needs T6.2) — [#73](https://github.com/dinushkasam/audio-synth/issues/73)
  - The partials layer (§3.2, §4.1): up to 32 partials with ratio, gain, attack and decay, and a level envelope.
  - Recursive oscillators renormalised per block; partials below −90 dB are skipped.
  - Done when: tests measure each partial's frequency and decay against its settings, stretched ratios give the expected inharmonic spectrum, and the audio thread doesn't allocate.
- [x] **T6.5 Tone filter, noise bands, unison, variation and choke groups** (needs T6.2) — [#74](https://github.com/dinushkasam/audio-synth/issues/74)
  - The tone filter, with key tracking, velocity and an envelope.
  - Noise bands (1–3), each filtering its own noise source so their powers add (analysis spike, finding 5). A noise layer saved before bands, with one `filter`, opens as one band.
  - Unison (1–3) with detune and spread; key-to-pan; the velocity curve.
  - Seeded per-hit variation, and choke groups (§3.2, §4.1).
  - Done when: a test per feature passes:
    - the cutoff follows key, velocity and envelope;
    - the bands' spectra, adding in power where they overlap;
    - the unison beating rate;
    - pan positions;
    - variation is deterministic and in range;
    - a choke fades the other voices in 5 ms.
- [x] **T6.6 Effects and returns** (needs T6.1) — [#75](https://github.com/dinushkasam/audio-synth/issues/75)
  - Track EQ, compressor and sends.
  - Reverb (feedback delay network) and delay returns.
  - Master EQ, compressor and limiter, with export making up for the look-ahead.
  - Denormals flushed, and all memory allocated up front (§4.3).
  - Done when: DSP tests check:
    - EQ responses, the compressor curve, reverb decay within 10 %, and delay time and feedback;
    - a limiter that never exceeds its ceiling, and exports that start on the beat;
    - deterministic renders with effects.

    You listen to each effect.
- [x] **T6.7 Sound and Mixer views** (needs T6.3, T6.4, T6.5, T6.6) — [#76](https://github.com/dinushkasam/audio-synth/issues/76)
  - Sound (§2.9):
    - the zone map: split at a key or velocity, merge, drag edges, and set the root key, fixed pitch and choke group;
    - sections for waves, partials, noise and envelopes;
    - curve editors that zoom and scroll (§2.9), for the dense curves analysis draws;
    - whole-instrument settings, and the audition strip.
  - Mixer (§2.10): a strip per track, the two returns and the master.
  - The Mix layout (Mixer above Arrange) joins View → Layout (§2.1).
  - Done when: UI tests cover zone editing, zooming and scrolling a curve editor to move one point of a dense analysed wave, and every mixer control, each undoable; you compare the views with the approved mockups.
- [x] **T6.8 Benchmarks and polyphony** (needs T6.4, T6.5, T6.6) — [#77](https://github.com/dinushkasam/audio-synth/issues/77)
  - 32 voices per track and 8 tails; cpal's `realtime-dbus`; `cargo bench` with the §4.7 cases and their budgets.
  - Done when: the worst buffer stays under 50 % of its time in every benchmark on the development machine, with the results in the PR.

## M7 — Real instruments

Exit: the five instrument sets meet their measured targets and you approve them by ear; the Library holds them.

Closed on 2026-12-01: you approved the five instruments by ear and checked the done-when items. The zones that still miss a target are listed in each report (`library/reports/`), and the two engine features those misses name most, a second decay stage for partials ([#138](https://github.com/dinushkasam/audio-synth/issues/138)) and noise at its own level ([#139](https://github.com/dinushkasam/audio-synth/issues/139)), move to M8.

- [x] **T7.1 Analysis crate and command** (needs T4.1, T6.3, T6.4, T6.5) — [#78](https://github.com/dinushkasam/audio-synth/issues/78)
  - The full pipeline of mvp-design §5.2:
    - cutting runs into notes;
    - pitch and vibrato, with the spike's rules for vibrato and quiet frames (§5.2);
    - overtone tracking with the stretch fit;
    - noise bands;
    - fitting keyframes, partials, envelopes, zones and velocity layers;
      - envelopes are thinned with their error measured as the engine draws them: the spike thinned level envelopes in dB while the engine joins points in plain amplitude, so a dropped point could leave a segment about 5 dB off (M4 review);
    - sustain loops over whole vibrato cycles, and the recorded release after note-off, so a note lasts as long as its key;
    - the comparison report.
  - `synth-analyze build <manifest>`, the manifests, `tools/fetch-recordings.sh` for every source with checksums, and `library/SOURCES.md`.
  - Done when:
    - on synthetic signals the analysis recovers known overtones, stretch and noise within tolerances;
    - a manifest builds an instrument and its report;
    - on an analysed instrument, a short key press goes straight to the release and a long one sustains, and you hear no seam in the loop.
- [x] **T7.2 Flute** (needs T7.1) — [#79](https://github.com/dinushkasam/audio-synth/issues/79)
  - Built from the Iowa flute (§5.4).
  - Done when: every zone meets its targets in the report, and you approve the flute solo and in a mix.
- [x] **T7.3 Violin** (needs T7.1) — [#80](https://github.com/dinushkasam/audio-synth/issues/80)
  - Built from the Iowa violin (§5.4).
  - Done when: every zone meets its targets, and you approve the violin solo and in a mix.
- [x] **T7.4 Acoustic guitar** (needs T7.1) — [#81](https://github.com/dinushkasam/audio-synth/issues/81)
  - Built from the Iowa guitar (§5.4).
  - Done when: every zone meets its targets, and you approve the guitar solo and in a mix.
- [x] **T7.5 Grand piano** (needs T7.1) — [#82](https://github.com/dinushkasam/audio-synth/issues/82)
  - Built from the VCSL Steinway B (§5.4).
  - Done when: every zone meets its targets, and you approve the piano solo, in a mix and with the sustain pedal.
- [x] **T7.6 Drum kit** (needs T7.1) — [#83](https://github.com/dinushkasam/audio-synth/issues/83)
  - Built from the VCSL drums (§5.4), on the General MIDI drum keys, with a hi-hat choke group.
  - Done when: every piece meets its targets, and you approve the kit in a groove.
- [x] **T7.7 Library view** (needs T6.7) — [#84](https://github.com/dinushkasam/audio-synth/issues/84)
  - The Library tab (§2.11):
    - categories, search and favourites;
    - previews through the preview slot;
    - use by double-click or drag;
    - My instruments.

    The library instruments are embedded, within 25 MB.
  - Library joins Compose, on the right (§2.1).
  - Done when: UI tests cover search, favourites across restarts, and using an instrument as an undoable copy into the track; a preview plays without touching any track.

## M8 — Guidance and polish

Exit: the MVP exit criteria in mvp-design §1 hold. Signed off on 2026-12-03 ([#90](https://github.com/dinushkasam/audio-synth/issues/90)).

- [x] **T8.1 Start screen and templates** (needs T4.7, T7.7) — [#85](https://github.com/dinushkasam/audio-synth/issues/85)
  - The start screen (§2.12): new song settings, templates, demo songs, recent projects, tours and recovered autosaves. Opening a template asks about unsaved changes, as New does.
  - Two runs of the app at once keep their autosaves apart: each run's copy is its own (or a lock lets one run autosave), so neither deletes or overwrites the other's, and the start screen offers every copy left over (M4 review).
  - Done when: UI tests open each template with its tracks and instruments, opening one with unsaved changes asks first, and the recent and recovery entries work, with two runs' copies kept apart.
- [x] **T8.2 Guided tours** (needs T8.1) — [#86](https://github.com/dinushkasam/audio-synth/issues/86)
  - The tours engine:
    - steps as data, pointing at named UI anchors;
    - the dimmed spotlight with its card;
    - completion checks, tab switching, and progress kept.
  - The five tours of §2.12.
  - Done when: tests drive each tour to completion step by step, and you try "First notes".
- [x] **T8.3 Empty states and shortcut overview** (needs T8.2) — [#87](https://github.com/dinushkasam/audio-synth/issues/87)
  - Hints in empty views, and the shortcut overview (Ctrl+/) built from the action registry.
  - Done when: UI tests show each empty state's hint, and the overview lists every shortcut.
- [x] **T8.4 Demo songs re-voiced, plus a band demo** (needs T7.2, T7.3, T7.4, T7.5, T7.6) — [#88](https://github.com/dinushkasam/audio-synth/issues/88)
  - Canon in D and The Lantern Road with the real instruments and reverb.
  - A new band demo: piano, guitar, bass and drums.
  - All saved as version 2.
  - Done when: you approve the three songs by ear, and the demo test opens and renders each below the clipper.
- [x] **T8.5 Accessibility and polish** (needs T8.3) — [#89](https://github.com/dinushkasam/audio-synth/issues/89)
  - Keyboard navigation with visible focus; contrast in both themes; Reduce motion; accessible names.
  - A polish pass against the mockups.
  - Done when: a test reaches every interactive control by keyboard, text contrast is at least 4.5:1 in both themes, and you approve the final look.
- [x] **T8.6 MVP exit check** (needs T6.8, T8.4, T8.5) — [#90](https://github.com/dinushkasam/audio-synth/issues/90)
  - Every exit criterion is run:
    - benchmarks and listening, for performance;
    - null tests, for compatibility;
    - the determinism check;
    - a first-time user on "First notes";
    - your instrument approvals.
  - Done when: you sign off the MVP exit criteria.

## M9 — Instruments

Exit: every recorded instrument speaks on time, the five new sets meet their measured targets and you approve them by ear, and the demos and templates use them.

Closed on 2026-12-04: you approved the five new instruments, the guitar's notes, the audition strip and the templates' bass by ear, and closed the milestone. Of the new sets' 226 zones, 30 still miss a target without being held to their ceiling. They are accepted as known limits ([#216](https://github.com/dinushkasam/audio-synth/issues/216)), as the MVP's are (#172). Each report in `library/reports/` lists them.

- [x] **T9.1 Notes that speak on time** (needs M8) — [#174](https://github.com/dinushkasam/audio-synth/issues/174)
  - Find why most of the guitar's notes start 50–180 ms late: the cut keeping a lead-in before the pluck, or the fit's amp rising slowly. Fix it in the analysis, then rebuild the guitar.
  - A test plays every zone that rings or plays once (no sustain loop) and measures its onset: the time from its key to within 20 dB of its peak. Each build's report lists every zone's onset, looping ones too.
  - Done when:
    - no plucked or struck zone (guitar, piano, drums) takes more than 25 ms (20 ms in the plan; beta-design §2.1 says why);
    - you hear no drag on the guitar's C4 and A notes.
- [x] **T9.2 Electric bass** (needs T9.1) — [#176](https://github.com/dinushkasam/audio-synth/issues/176)
  - Karoryfer Black And Blue Basses' "darkblack" (CC0): every semitone from B0 to E4, in four layers (p, mp, mf, f), built like the guitar.
  - The lock saves each file under the key it sounds at: Karoryfer names its notes an octave high.
  - A new Library category, Bass.
  - Done when:
    - its onsets meet T9.1's;
    - its zones meet their targets or are held to their ceiling;
    - the Library stays within its 25 MB budget, and the benchmarks within 50 %;
    - you approve it by ear, solo and in a mix.
- [x] **T9.3 Pipe organ** (needs T9.1) — [#177](https://github.com/dinushkasam/audio-synth/issues/177)
  - VCSL Pipe Organ's loud manual (`Man3Open`, CC0): every 3 semitones from C1 to C6, looping and harmonic.
  - It plays at one level whatever the velocity: the velocity curve's range is widened to 0, where every note plays at full level, and the Library's level test takes the organ's one level in place of its steps.
  - Done when:
    - its zones meet their targets or are held to their ceiling;
    - the Library stays within its 25 MB budget, and the benchmarks within 50 %;
    - you approve it by ear, solo and in a mix.
- [x] **T9.4 Cello** (needs T9.1) — [#178](https://github.com/dinushkasam/audio-synth/issues/178)
  - The Iowa cello, built like the violin: the older scale runs at pp and mf, and 2012's single notes at ff, every semitone from C2 to A5, each layer on the string of 2012's note; looping, tuned and legato.
  - Done when:
    - its zones meet their targets or are held to their ceiling;
    - the Library stays within its 25 MB budget, and the benchmarks within 50 %;
    - you approve it by ear, solo and in a mix.
- [x] **T9.5 Trumpet** (needs T9.1) — [#179](https://github.com/dinushkasam/audio-synth/issues/179)
  - The Iowa B♭ trumpet without vibrato, at pp, mf and ff: every semitone from E3 to E♭6, looping and legato.
  - A new Library category, Brass.
  - Done when:
    - its zones meet their targets or are held to their ceiling;
    - the Library stays within its 25 MB budget, and the benchmarks within 50 %;
    - you approve it by ear, solo and in a mix.
- [x] **T9.6 Electric piano** (needs T9.1) — [#180](https://github.com/dinushkasam/audio-synth/issues/180)
  - jRhodes3d's mono set (a 1977 Rhodes Mark I Stage 73, CC BY 4.0), pinned at commit `4508215a0ec6` or later: 15 notes from F1 to C7 in 3–5 layers, ringing, with partials.
  - Its credit line in `library/SOURCES.md`, and so in About; a copy of its licence in `library/`; decision D13 (CC BY sources) recorded in design.md.
  - Done when:
    - its onsets meet T9.1's;
    - its zones meet their targets or are held to their ceiling;
    - the Library stays within its 25 MB budget, and the benchmarks within 50 %;
    - you approve it by ear, solo and in a mix.
- [x] **T9.7 Demos and templates take the new instruments** (needs T9.2, T9.3) — [#181](https://github.com/dinushkasam/audio-synth/issues/181)
  - The band demo's bass, and the Bass tracks of the Folk band and Band templates, take the electric bass.
  - Canon in D's organ and The Lantern Road's drone, both Classic synth's Organ, take the pipe organ. (The plan said "The Lantern Road's organ and drone", but the drone is its only organ part.)
  - Each demo keeps its loudness within 1 LU of today's.
  - Done when:
    - you approve the songs by ear;
    - the demo test opens and renders each below the clipper.

## M10 — Time and automation

Exit: songs change tempo, time signature, volume and pan as they play; each change undoes and saves, and tempo and signature changes go in and out of MIDI files.

Closed on 2026-12-05: you tried the tempo and time-signature changes, the automation lanes and MIDI export, and closed the milestone. The milestone's code review is on [#222](https://github.com/dinushkasam/audio-synth/pull/222#issuecomment-7419252410). Zooming an automation lane in value, for fine edits, is a follow-up ([#224](https://github.com/dinushkasam/audio-synth/issues/224)).

- [x] **T10.1 Tempo changes** (needs M8) — [#182](https://github.com/dinushkasam/audio-synth/issues/182)
  - A song's tempo becomes a list of changes, each a step at its tick; a song with one tempo saves as it does now.
  - One conversion between ticks and samples, in synth-core, for notes, the loop and the song's end, the metronome, count-in and recording, the delay's note values, automation and export.
  - Arrange's new Time lane: add, drag (with the snap) and delete tempo markers. The transport shows the tempo at the playhead.
  - MIDI import keeps every tempo change, and export writes them.
  - Done when:
    - a song with one tempo renders bit-identically to today (the null test);
    - a tempo change moves notes to the samples the list gives;
    - MIDI round trips keep the changes, and each edit undoes.
- [x] **T10.2 Time-signature changes** (needs T10.1) — [#183](https://github.com/dinushkasam/audio-synth/issues/183)
  - Signature changes at bar starts, in the Time lane. The bars, rulers, snap grid, metronome's accent and Arrange's bar selection follow them.
  - MIDI files bring their changes in and take them out.
  - Done when:
    - a song in 4/4 that turns to 3/4 shows, snaps and clicks its bars rightly;
    - MIDI round trips keep the changes, and each edit undoes.
- [x] **T10.3 Automation in the engine and files** (needs T10.1) — [#184](https://github.com/dinushkasam/audio-synth/issues/184)
  - Each track's volume and pan curves: points (a tick and a value) joined by straight lines, saved only where a track has them.
  - The compiled song carries them. The engine reads each at every block's start and end and ramps between, allocating nothing.
  - Done when:
    - automation reaches each point's value exactly at its sample;
    - songs without automation render bit-identically, and exports with it are byte-identical twice;
    - `process` stays allocation-free.
- [x] **T10.4 Automation lanes** (needs T10.3) — [#185](https://github.com/dinushkasam/audio-synth/issues/185)
  - In Arrange, a lane under a track for its volume or pan, opened from the track's lane: click to add a point, drag to move it with the snap, delete it from the keyboard or its menu.
  - While a parameter is automated, its Mixer control follows the line as the song plays, locked, its tooltip saying why.
  - Done when:
    - UI tests add, move and delete points, and undo each;
    - the Mixer shows the automated values as the song plays.

## M11 — Sharing

Exit: songs export to MP3, FLAC and OGG, and as stems, byte-identically twice.

Closed on 2026-12-05: you checked an export in each format and the stems. The milestone's code review is on [#230](https://github.com/dinushkasam/audio-synth/pull/230#issuecomment-7432103829). Two known limits stay open: the stems' shared tails (#228) and, from M10, zooming an automation lane in value (#224).

- [x] **T11.1 MP3, FLAC and OGG export** (needs M8) — [#186](https://github.com/dinushkasam/audio-synth/issues/186)
  - Export audio… (Ctrl+E) in place of Export WAV…: the save dialog's file type picks WAV, MP3 (320 kbps), FLAC (24-bit) or OGG Vorbis (quality 6), and the last one chosen comes first.
  - MP3 through rusty_mp3 once it passes a comparison with LAME on the three demos, by ear and by measure; otherwise LAME as a separate library, with its licence notices.
    - *Settled:* LAME 3.100 as a separate library, chosen after the comparison (beta design §4.1).
  - vorbis_rs without its default features, with a fixed stream serial, so exports stay byte-identical.
  - The Mix and export tour's export step takes any format.
  - A draft release checks the builds on all three platforms, since vorbis_rs compiles C.
  - Done when:
    - each format decodes to the WAV render (FLAC exactly) and exports byte-identically twice;
    - the draft release builds on all three platforms.
- [x] **T11.2 Stems** (needs T11.1) — [#187](https://github.com/dinushkasam/audio-synth/issues/187)
  - Export stems…: a folder with one file per heard track with notes, in the chosen format, named `<song> - <nn> <track>`.
  - Each stem is its track alone, with its EQ, compressor and sends, before the master's EQ, compressor and limiter; every stem is as long as the longest.
  - Done when:
    - the stems add up to the mix before the master, within float error;
    - muted and empty tracks are skipped, and the names are safe on every system.

## M12 — Getting the app

Exit: the Linux app runs with or without PipeWire, the app finds newer releases, the packages are signed on the platforms you approved, and feedback and crash reports reach you.

Closed on 2026-12-12. Feedback messages and forced crashes' reports reached you from Linux, the Flatpak, Windows and macOS. A v0.2.0-beta.1 install showed v0.2.1-beta's update notice once you promoted it. The packages ship unsigned, as decided (T12.5). The milestone's code review is on [#247](https://github.com/dinushkasam/audio-synth/pull/247#issuecomment-7562924492). What changed in its parts since then was reviewed with M14's, on [#291](https://github.com/dinushkasam/audio-synth/pull/291#issuecomment-7650483441).

- [x] **T12.1 Cloudflare: site, downloads and the Worker** (needs M8) — [#188](https://github.com/dinushkasam/audio-synth/issues/188)
  - Needs your Cloudflare account; its API token goes in the repository's secrets.
  - Pages: the site's skeleton and `latest.json`. R2: the packages.
  - A workflow on each published release copies its packages to R2 and updates `latest.json`.
  - A Worker takes feedback and crash reports, keeps each in D1 and opens it as an issue in the repository (D19, revised 2026-12-05: no domain, so no mail).
  - Done when:
    - publishing a test release as a pre-release puts its versioned downloads up while `latest.json` stays as it was, and promoting it to the latest release updates `latest.json` and the stable links;
    - a test report opens an issue in the repo.
  - Done on 2026-12-10. The test pre-release v0.2.0-beta.1's versioned downloads went up while `latest.json` stayed as it was; promoting it updated `latest.json` to 0.2.0-beta.1 and moved the stable links; and a test report opened #248. Promoting it also showed that the download Function's 404 was kept by browsers for up to 4 hours, so a stable link opened before the promotion went on failing after it; every error answer from the site's Functions now says `Cache-Control: no-store` (#188's closing PR).
- [x] **T12.2 Feedback and crash reports** (needs T12.1) — [#189](https://github.com/dinushkasam/audio-synth/issues/189)
  - Help → Send feedback…: a message, an optional email address, and the app's version and OS; kept and sent at the next launch if sending fails.
  - Crash reports, opt-in: a panic writes a report (version, OS, message, backtrace; no song, no user name in paths); the next launch asks to send it; Settings has Send crash reports.
  - Release builds keep line tables, so backtraces name the code; the added size is measured.
  - Done when:
    - a message and a forced crash's report reach you from each platform;
    - nothing is sent without your yes, and a failed send is kept and retried.
  - Built, and tested against stand-in servers (#189's PR). Forced crashes from v0.2.0-beta.1's packages, sent on 2026-12-10, opened issues whose backtraces name files and lines: Linux's tar.gz, both builds (#266, #267), the Flatpak (#269) and Windows (#268, through its PDB). Feedback messages sent from the app arrived from Linux (#271), the Flatpak (#272) and Windows (#273). From v0.2.1-beta's packages, on 2026-12-11 and 12, a message and a forced crash's report came from each platform, macOS included (#283–#290). The Mac's backtrace names files and lines through its dSYM (#280). Done on 2026-12-12 ([#189](https://github.com/dinushkasam/audio-synth/issues/189#issuecomment-7646023179)).
- [x] **T12.3 Update check** (needs T12.1) — [#190](https://github.com/dinushkasam/audio-synth/issues/190)
  - At launch, at most once a day, the app reads `latest.json`; a newer version shows a quiet notice in the status bar, with a link to its download page.
  - Settings switches the check off. No automatic updates.
  - Done when: tests against a stand-in server show the notice for a newer version only, and nothing is fetched while the check is off.
- [x] **T12.4 Linux: a Flatpak, and running without PipeWire** (needs M8) — [#191](https://github.com/dinushkasam/audio-synth/issues/191)
  - A Flatpak bundle from the release workflow, with the PipeWire socket, the ALSA devices (for MIDI), the network and RtKit (RtKit dropped: it can't reach a sandboxed thread, beta design §5.4).
  - The tar.gz starts and plays through ALSA where `libpipewire-0.3` is missing: by loading PipeWire at run time if cpal allows it, or by a second, ALSA-only build in the package.
  - Done when:
    - the Flatpak plays on a distribution older than Ubuntu 24.04;
    - the tar.gz plays on a system without PipeWire's library.
- [x] **T12.5 Signed packages** (needs M8) — [#192](https://github.com/dinushkasam/audio-synth/issues/192)
  - Each platform starts with you approving its cost (D20); the others stay unsigned.
  - macOS: an `.app` bundle, signed with a Developer ID and notarized.
  - Windows: signed with a code-signing certificate.
  - Done when: the approved platforms' packages open without a warning on a machine that never ran the app.
  - *Settled on 2026-12-05:* no platform is approved for the beta, so every package ships unsigned, and the README says how to open them (beta design §5.5).

## M13 — Learning tools

Exit: the theory core, the lessons engine, the drum grid, the chord helper, hints with assist levels and Explain this song work, with tests.

Closed on 2026-12-05: you tried the drum grid, the chord helper, the hints and assist levels, and the demos' explanations, and approved the explanations' texts (#237). The milestone's code review is on [#239](https://github.com/dinushkasam/audio-synth/pull/239#issuecomment-7438158578).

- [x] **T13.1 Theory core** (needs M8) — [#193](https://github.com/dinushkasam/audio-synth/issues/193)
  - `synth-core::theory`: pitch classes and intervals; the scale helper's ten scales; triads and sevenths with their inversions; chord names from notes (the bass decides between names sharing notes, and the others are offered too); the chords of a key with their Roman numerals; a key guessed from notes.
  - Done when:
    - it names every triad and seventh of a reference table, in each inversion;
    - it guesses the keys of the three demos, and of a melody in each of the scale helper's scales.
- [x] **T13.2 Lessons engine and Learn tab** (needs T13.1) — [#194](https://github.com/dinushkasam/audio-synth/issues/194)
  - Lessons as data on the tours' engine: explain steps with Listen examples, do steps checked against the song, questions and recaps. A step not yet done, or a wrong answer, says what to try.
  - Each lesson starts on its own built-in song, asking first about unsaved changes; progress is kept as the tours' is.
  - The Learn tab, the start screen and the Help menu list the lessons.
  - Done when:
    - a test drives a sample lesson with every kind of step to its end, through a wrong answer;
    - progress survives a restart.
- [x] **T13.3 Drum grid** (needs T10.2) — [#195](https://github.com/dinushkasam/audio-synth/issues/195)
  - A tab for drum tracks: a row per piece, from the kit's keys, and a column per step (sixteenths unless the snap says otherwise), following each bar's time signature.
  - Click a step to add or remove a hit, Shift-click for an accent. The hits are the track's notes. Clicking a row's name plays its piece.
  - Done when: UI tests write a beat that the Piano roll shows, in 4/4 and 3/4 bars, and undo each edit.
- [x] **T13.4 Chord helper** (needs T13.1) — [#196](https://github.com/dinushkasam/audio-synth/issues/196)
  - In a row under the Piano roll's toolbar: the selected notes' chord, by name and Roman numeral.
  - A strip of the key's chords (I to vii°): a click plays one, and with one picked, a click in the grid places it at the draw tool's length. Buttons turn the selected chord to its next or previous inversion.
  - Done when: UI tests name selected chords, place each of a key's chords and invert one, and undo each.
- [x] **T13.5 Hints and assist levels** (needs T13.1) — [#197](https://github.com/dinushkasam/audio-synth/issues/197)
  - Hints on notes outside the song's key, and on clear clashes (a semitone from a note another track holds, on a strong beat), each with a tooltip and dismissible for the song. Passing and blue notes aren't marked.
  - Assist levels in Settings (Beginner, Standard, Pro), asked at the first launch.
  - Done when:
    - UI tests show each hint, and none on passing notes;
    - each level switches the helpers as beta-design §6.6 says.
- [x] **T13.6 Explain this song** (needs T13.1) — [#198](https://github.com/dinushkasam/audio-synth/issues/198)
  - For the three demo songs, in Arrange: sections over the ruler, chords bar by bar, each track's role beside its name, and a card per section, written by hand and kept with the demos.
  - Done when:
    - a test checks each written chord against the theory core's name for its bar;
    - you approve the explanations.

## M14 — Lessons

Exit: the beta exit criteria in beta-design §1 hold.

Closed on 2026-12-12. You signed off the beta exit criteria with v0.2.1-beta (#202): its packages started and reported from every platform, beta.1 showed its update notice, and you approved the drums' new levels by ear. The milestone's code review is on [#291](https://github.com/dinushkasam/audio-synth/pull/291#issuecomment-7650483441). It also covered the rename, the release workflow, the drums and the site since M12's review. All 14 of its findings were fixed, and the fixes ship with the next release. The MIDI keyboard gate hasn't been tried with a real keyboard.

- [x] **T14.1 Tier 1 lessons, tried by beginners** (needs T13.2, T13.3) — [#199](https://github.com/dinushkasam/audio-synth/issues/199)
  - Lessons 1–10 of beta-design §6.8, with their example songs and ear-training questions.
  - Beginners try them, and what confused them is fixed before tier 2 is written.
  - Done (2026-12-10): the ten lessons are in the app (`lessons/first_music.rs`) and a test drives each to its end; your two beginners went through tier 1 "with no trouble starting up the basics", and you approved it as "a great product for the beta". UX improvements they suggested go in the next release.
  - Done when:
    - a test drives each lesson to its end;
    - your beginners finish tier 1 without help;
    - you approve each lesson.
- [x] **T14.2 Tier 2 lessons** (needs T14.1, T13.4, T13.5, T13.6, T10.4) — [#200](https://github.com/dinushkasam/audio-synth/issues/200)
  - Lessons 11–22 of beta-design §6.8, with their example songs and ear-training questions.
  - Done when:
    - a test drives each lesson to its end;
    - you approve each lesson.
  - Done: lessons 11–22, in `lessons/songwriting.rs`, each driven to its end by a test, and approved on 2026-12-11.
- [x] **T14.3 Learn pages** (needs T12.1, T11.1, T14.2) — [#201](https://github.com/dinushkasam/audio-synth/issues/201)
  - A page per lesson, a glossary and a start page, in Markdown in `site/`, built with mdBook; audio examples exported by the app, in OGG.
  - Each page names its lesson, and each lesson links its page. A workflow deploys the site on every change to `site/`.
  - Done when:
    - the link check passes;
    - you approve the pages.
  - Done: the start page, the glossary, and a page for each of the 22 lessons, with their examples, every lesson's recap linking its page, and the link check passing. First music's pages were approved on 2026-12-10 ("the site and the example recordings all look and sound great"), Songwriting's on 2026-12-11.
- [x] **T14.4 Beta exit check** (needs every other M9–M14 task) — [#202](https://github.com/dinushkasam/audio-synth/issues/202)
  - Every exit criterion of beta-design §1 is run: listening, benchmarks, null tests, the determinism check, each platform's package, the feedback round trip, and beginners on tier 1.
  - Done when: you sign off the beta exit criteria.
  - Done on 2026-12-12. You signed off the beta exit criteria once v0.2.1-beta's packages had started and reported from each platform, beta.1 had shown its update notice, and the drums' new levels sounded right to you. The evidence is on [#202](https://github.com/dinushkasam/audio-synth/issues/202#issuecomment-7646023649).

## M15 — Production tools

Exit: a lesson can point at every Sound and Mixer control tier 3 uses and check it, play its examples through a mix, and read the song's loudness.

- [x] **T15.1 Spots and checks for sounds and mixes** (needs M14) — [#1](https://github.com/dinushkasam/tinkertone/issues/1)
  - Spots for the Sound tab's keyframes and their kind, the harmonic bars, the Morph and Pitch envelopes, the Noise bands, the Partials, the tone filter, the voice, and the name, Category and Save as…; and for the Mixer's EQ, Compressor, returns, Master strip and Limiter. A spot's own buttons and fields open with it.
  - Check helpers that read waves, harmonics, envelopes, partials, noise, the filter, the voice, EQ, compressors, sends, returns and the limiter, with a message that says what to change: those comparing numbers take a tolerance and say values as their controls show them; the rest find what is missing (a section switched off, a keyframe of the other kind, a track renamed, no sound saved).
  - `Seen` learns of a sound saved into My instruments.
  - Done when:
    - a lesson in the tests points at each new spot, and its checks pass and fail as they should;
    - each new control works with the mouse and a screen reader during its step.
- [x] **T15.2 Listen through a mix** (needs T15.1) — [#2](https://github.com/dinushkasam/tinkertone/issues/2)
  - The preview slot gets a strip of its own (gain, pan, EQ, compressor, sends) and plays through the example's returns and master.
  - Done when: an example with EQ, a compressor, sends, its returns and its master all set away from their defaults plays as its export renders it, within float error, and `process` still allocates nothing.
- [x] **T15.3 Loudness** (needs M14) — [#3](https://github.com/dinushkasam/tinkertone/issues/3)
  - ITU-R BS.1770 loudness in `synth_core`, integrated and short-term; the Master strip's Loudness readout; exports say their loudness; `Seen` holds the last full play's loudness and the Limiter's largest reduction during it, and the last export's loudness (v0.3-design §3).
  - Done when:
    - EBU Tech 3341's test signals read within 0.1 LU;
    - the meter allocates nothing on the audio thread.

## M16 — Making sounds

Exit: chapter 3's twelve lessons and their pages are in, and you approve them.

- [x] **T16.1 Lessons 23–28** (needs T15.1) — [#4](https://github.com/dinushkasam/tinkertone/issues/4)
  - What makes a sound, Draw a wave, Harmonics, Loud and soft over time, A sound that changes, and Brightness: the tone filter (v0.3-design §4).
  - Done when:
    - a test drives each lesson to its end;
    - you approve each lesson.
- [x] **T16.2 Lessons 29–34** (needs T16.1) — [#5](https://github.com/dinushkasam/tinkertone/issues/5)
  - Pitch on the move, Noise: air and hats, Bells and metal, Thick and wide, Keep your sound, and A sound for your song.
  - Done when:
    - a test drives each lesson to its end;
    - you approve each lesson.
- [x] **T16.3 Making sounds' Learn pages** (needs T16.1, T16.2) — [#6](https://github.com/dinushkasam/tinkertone/issues/6)
  - A page per lesson, the new glossary terms, and the app's examples, as tiers 1 and 2's (v0.3-design §5).
  - Done when:
    - the link check passes;
    - you approve the pages.

## M17 — Mixing

Exit: the 0.3 exit criteria in v0.3-design §1 hold.

Closed on 2026-12-18. You signed off the 0.3 exit criteria with v0.3.0 ([#9](https://github.com/dinushkasam/tinkertone/issues/9#issuecomment-7840299790)): 0.3.0-beta.1, installed from the Microsoft Store, played, saved and sent a report; the Linux packages' crash reports were checked again for v0.3.0; and Flathub's submission was deferred (T18.4).

- [x] **T17.1 Lessons 35–41** (needs M15) — [#7](https://github.com/dinushkasam/tinkertone/issues/7)
  - Balance, Left and right, EQ: room for each sound, Compression, Space, Loudness, and Finish and share (v0.3-design §4).
  - Done when:
    - a test drives each lesson to its end;
    - you approve each lesson.
  - *Settled:* the checks as shipped, and the review's fixes to them, are listed under v0.3-design §4's chapter 4; the lessons run in the Mix layout.
- [x] **T17.2 Mixing's Learn pages** (needs T17.1) — [#8](https://github.com/dinushkasam/tinkertone/issues/8)
  - A page per lesson, the new glossary terms, and the app's examples.
  - Done when:
    - the link check passes;
    - you approve the pages.
  - *Settled:* seven pages with 15 examples and 26 glossary words (#30). After the review, the pages say that −14 LUFS is many streaming services' level and a common aim, not every one's, and that an exported file plays in any app that supports its file type; the glossary's Low cut is lesson 37's, not a rule for every mix.
- [x] **T17.3 0.3 exit check** (needs every other M15–M18 task) — [#9](https://github.com/dinushkasam/tinkertone/issues/9)
  - Every exit criterion of v0.3-design §1 is run: the lessons, loudness, both stores, the beta's reports, the benchmarks, the null test and the determinism check.
  - Done when: you sign off the 0.3 exit criteria.
  - Done on 2026-12-18. You signed off the 0.3 exit criteria with v0.3.0. The evidence is on [#9](https://github.com/dinushkasam/tinkertone/issues/9#issuecomment-7840299790).

## M18 — Stores

Exit: TinkerTone installs from the Microsoft Store and from Flathub, or Flathub's refusal is recorded. Flathub's submission was deferred on 2026-12-18 (T18.4), and for 0.3 that recorded deferral meets this exit's Flathub part.

Closed on 2026-12-18, with T18.4 deferred.

- [x] **T18.1 The icon** (needs nothing) — [#10](https://github.com/dinushkasam/tinkertone/issues/10)
  - A few options drawn; you pick one. It goes on the window, the desktop file and the exe, and into both stores' assets.
  - Done when: you approve it, and it shows on each platform.
  - Done with the 0.3 sign-off (2026-12-18). macOS's icon wasn't checked, as no Mac was at hand.
- [x] **T18.2 Store builds** (needs nothing) — [#11](https://github.com/dinushkasam/tinkertone/issues/11)
  - A build made for a store knows it, from how it was built: it skips the update check, and its About says where it came from (v0.3-design §6.4).
  - Done when: tests show that a store build never checks for updates, and other builds still do.
- [x] **T18.3 The Microsoft Store** (needs T18.1, T18.2) — [#12](https://github.com/dinushkasam/tinkertone/issues/12)
  - Needs your Partner Center account, the name TinkerTone reserved, and the package identity it gives.
  - The release run makes the MSIX beside the zip; each tag maps to a Store version; the listing (v0.3-design §6.1).
  - Done when:
    - the test-signed MSIX installs and runs on your Windows;
    - the Store certifies it, and it installs, plays, saves and sends a report from there.
  - Done on 2026-12-18: the Store certified 0.3.0-beta.1, and the app installed from it played, saved and sent a report. v0.3.0's submission is under way.
- [ ] **T18.4 Flathub** (needs T18.1, T18.2) — [#13](https://github.com/dinushkasam/tinkertone/issues/13)
  - The ID `io.github.dinushkasam.TinkerTone`, verified after Flathub accepts it, through your GitHub login, with no domain (v0.3-design §6.2).
  - The MetaInfo file; the ID across both Flatpaks, the desktop entry and the window; a manifest that builds from the published source; the stores' screenshots; a workflow that builds and lints it; then the submission.
  - The submission waits for `v0.3.0`: Flathub takes a new app only as a stable release, so the 0.3 betas go to the site and the Microsoft Store only (v0.3-design §6.2). It waits for T18.5's screenshots too.
  - *Deferred* (2026-12-18): not submitted for 0.3, because of Flathub's Generative AI policy and its development-history requirement (v0.3-design §6.2). The packaging, the screenshots and the Flathub workflow stay.
  - Done when:
    - `flatpak-builder-lint` and a local build pass;
    - Flathub lists `v0.3.0`, and it installs and runs from there; or Flathub's refusal is recorded;
    - for 0.3, the recorded deferral above stands in for the listing or the refusal, so T17.3 doesn't wait on Flathub.
- [x] **T18.5 Flathub screenshots as window captures** (needs T18.1, T18.2) — [#23](https://github.com/dinushkasam/tinkertone/issues/23)
  - Flathub's screenshot guideline asks for real window captures, with the frame, rounded corners and shadow, at most 2000 × 1400, some in the light style; the MetaInfo's four were bare 2560 × 1600 renders, all dark. Since #39 it names six captures in `docs/screenshots/flathub/`, four light and two dark.
  - Capture Compose, the Sound tab, the Mixer and a lesson as real windows on Linux, some light, some dark; point the MetaInfo at them by a commit that holds them; keep the renders for the Microsoft Store.
  - Done when: `flatpak-builder-lint` passes, and the screenshots meet Flathub's guideline, before the `v0.3.0` submission.

## M19 — Cleaner sounds

Exit: each zone's noise is held to its instrument's level, and you approve the rebuilt instruments by ear (T19.1); the two known flaky tests are fixed (T19.2, T19.3); the instrument model's spike is done, and you've chosen B, C or stop (T19.4); the Drums have a bass drum you approve by ear (T19.5); the violin and the flute build with the model, and you approve them by ear (T19.6); the guitar's and the piano's model spike is done, and you've decided (T19.7); a pitched note's noise under its pitch is left out, and you approve the rebuilt instruments by ear (T19.8); every guitar and piano note is fitted as stretched, and you've listened blind and decided (T19.9); every guitar note is made from one model's curves, and you've listened blind and decided (T19.10); the build makes the guitar so, and you approve it by ear (T19.11); every piano note is made from one model's curves, and you've listened blind and decided (T19.12); what distorts the lowest piano notes is found, and you've listened blind and decided (T19.13); the build makes the piano so, and you approve it by ear (T19.14).

0.4's first tasks, agreed from 2026-12-19 to 2026-12-23.

Closed on 2026-12-24, every task done. The milestone's code review is on [#76](https://github.com/dinushkasam/tinkertone/pull/76): nine fixes, and one finding, the noise's timing under the pitch (T19.8), left for 0.4, as fixing it rebuilds every pitched instrument.

- [x] **T19.1 Noise held to the instrument's level** (needs nothing) — [#46](https://github.com/dinushkasam/tinkertone/issues/46)
  - A zone whose recording is noisier than the others of its layer plays its noise at the layer's median level, overall and above 2 kHz, and a held note's noise never leads its tone as it starts. You heard this fix the violin's E5 and F5 and the flute's G5 and A5 (2026-12-19).
  - The checks follow: a zone's noise is checked against the level the build chose, and a new check compares noise and tone as each note starts. The report lists every zone lowered.
  - Rebuilding the cello and organ showed the cap on a note's start ending too soon on low notes; the cap and the check now share one start (#57).
  - Done when: the violin and flute are rebuilt, the other pitched instruments are measured and those with outliers rebuilt, and you approve each rebuilt instrument by ear. Every pitched instrument had outliers and was rebuilt (#51, #57, #58), and you approved all nine (2026-12-20).
- [x] **T19.2 The report tests' port** (needs nothing) — [#45](https://github.com/dinushkasam/tinkertone/issues/45)
  - Two feedback tests and a report test send to a port just freed, which the system can meanwhile give another test's stand-in site. They send to a fixed port below 1024 instead. The update check's test for no site had the same race, and now sends there too.
  - Done when: the three tests send where no stand-in can listen, and pass.
- [x] **T19.3 The project test's float ranges** (needs nothing) — [#47](https://github.com/dinushkasam/tinkertone/issues/47)
  - proptest 1.12's float sampler can trip its own debug assertion on ranges like `0.2..3.0` ([proptest#683](https://github.com/proptest-rs/proptest/issues/683)), and the project round-trip test samples many of that shape. Debug assertions go off in proptest alone until a release carries the fix.
  - Done when: the test passes, and the workaround names the proptest issue it waits on.
- [x] **T19.4 Spike: one model per instrument** (needs T19.1) — [#48](https://github.com/dinushkasam/tinkertone/issues/48)
  - The violin's and the flute's overtones modelled from all their recordings: the body's resonances, fixed in Hz, and the player's overtones by string or register and dynamic. Compared with today's zones after T19.1, as B (the model at today's zones) and C (on every key), by unseen notes, evenness, cost and your blind listening. Their noise, vibrato and onsets stayed today's. All in `synth-analyze model`; the results in `docs/model-spike.md`.
  - Done when: you've listened and chosen B, C or stop. You chose C (2026-12-20).
- [x] **T19.5 A bass drum** (needs nothing) — [#49](https://github.com/dinushkasam/tinkertone/issues/49)
  - A deeper second kick, the "dobb" you chose of five tried (2026-12-20): a sine falling from 147 Hz to 50 Hz, with a click, on B1 (General MIDI's Acoustic Bass Drum) beside today's kick on C2. A kit's manifest may now list pieces designed rather than recorded, each a sound file played over every velocity and levelled as a recorded piece is.
  - Done when: the Drums have it, and you approve it by ear.
- [x] **T19.6 The model in the build** (needs T19.4) — [#56](https://github.com/dinushkasam/tinkertone/issues/56)
  - An opt-in per instrument: its build fits the spike's model from every note its recordings give and lays a zone on every key, each today's zone there moved to the model's overtones (C). The violin and the flute first.
  - First to decide: the zone limit. C's violin needs 144 zones, over the 128 allowed. You chose to raise it to 256 (2026-12-20), so songs holding the new violin won't open in 0.3.
  - Done when: the violin and the flute build with the model, their reports show it, and you approve them by ear. They do (#62), and you approved both by ear, and the zone map's new limit text, on 2026-12-21.
- [x] **T19.7 Spike: the model for the guitar and piano** (needs T19.6) — [#59](https://github.com/dinushkasam/tinkertone/issues/59)
  - You asked for it on 2026-12-20: some piano notes sound played with a different force, and some guitar notes as if plucked and others struck. Their notes ring, so their unevenness lives in each note's level, how bright it starts, how each partial decays and its attack's noise, which T19.4's model, of the sustain's overtones, doesn't reach.
  - Measured from key to key in each dynamic, modelled as smooth curves over the keys from every note the recordings give, and tested as T19.4 was: on the notes the zones don't use, by evenness as played, and by your blind listening against today's. All in `synth-analyze ring`; the results in `docs/ring-spike.md`.
  - Done when: you've listened and decided. Blind, you preferred today's instrument in 9 of 10 sets and heard no gain. The recordings themselves, played as scales, sounded mostly even, and today's instruments jump every 2–3 notes. You chose to give every note of both instruments partials (T19.9), keeping a model making every note open for later (2026-12-21).
- [x] **T19.8 A note's noise under its pitch** (needs T19.1) — [#60](https://github.com/dinushkasam/tinkertone/issues/60)
  - The flute's three highest notes scratch as their release fades, at mf and ff: their noise under 1.5 kHz, below a 2 kHz tone, which hides little below itself. You heard the scratch in that noise alone (2026-12-20). Each pitched note's noise is now fitted and measured only from three quarters of its pitch up, on every pitched instrument, as you chose.
  - Done when: every pitched instrument is rebuilt with it, the flute's top notes no longer scratch, and you approve the rebuilt instruments by ear. All nine were rebuilt (#61). You heard the flute and violin and found the result acceptable (2026-12-20), and approved the other seven by ear (2026-12-21).
- [x] **T19.9 Every guitar and piano note fitted as stretched** (needs T19.7) — [#64](https://github.com/dinushkasam/tinkertone/issues/64)
  - T19.7 found the recordings even, and today's guitar and piano jumping every 2–3 notes, a zone's width. A note the build measures as stretched gets partials, each overtone with its own fall and beating; any other gets keyframes alone, exact harmonics under one shared level envelope. 22 of the piano's 126 zones and 17 of the guitar's 44 have none. Every note of these two is fitted as stretched, whether or not it measures so; the other instruments stay as they are.
  - Done when: both are rebuilt, and you've listened blind against today's and decided. If it brings no gain, a model making every note stays open.
  - The guitar, rebuilt: 41 of its 44 zones meet every target, against 40. Blind, you heard hardly any difference, and the groups of three remain; you chose to keep it, to hear the piano as well, and to try the model making every note next, on the guitar first (T19.10, 2026-12-21).
  - The piano, rebuilt: 110 of its 126 zones meet every target, against 103; only G♯7's mf and ff zones have no partials, their overtones dying within 0.2 s. Blind, you couldn't tell it from today's, and it still changes every 2 keys. You kept it (2026-12-22).
- [x] **T19.10 Spike: every guitar note from one model** (needs T19.9) — [#66](https://github.com/dinushkasam/tinkertone/issues/66)
  - T19.7's model and T19.9's partials left the guitar jumping every three notes, a zone's width, though its recordings are even. Every part of each key's recipe is made from smooth curves over the keys alone, fitted from all the recordings, every key in the same form: its overtones over time, each overtone's fall, the strings' stretch, the noise and the level. The guitar first, as you chose (2026-12-21).
  - Done when: you've listened blind and decided. Over six rounds you chose the made guitar in all five sets five times, and couldn't tell in the other; the groups of three are gone. You chose to put it into the build, then to try the same for the piano (T19.11, T19.12; 2026-12-23). The results are in `docs/made-spike.md`.
- [x] **T19.11 The made guitar in the build** (needs T19.10) — [#68](https://github.com/dinushkasam/tinkertone/issues/68)
  - The build makes the guitar's zones as T19.10's spike does, from smooth curves over the keys alone: a manifest option sets it, as T19.6's did for the violin and flute. Each part gets its tests, and the Library's guitar is rebuilt with it.
  - Done when: the guitar builds made, and you approve it by ear. It builds 135 made zones in 0.87 MB, the spike's last kit's to 2 parts per million, and you approved it, in the app too (2026-12-23).
- [x] **T19.12 Spike: every piano note from one model** (needs T19.11) — [#69](https://github.com/dinushkasam/tinkertone/issues/69)
  - The piano still changes every 2 keys. T19.10's method on it, as T19.11's build makes the guitar, minding what the piano has and the guitar hasn't: one recording every two keys, long rings, and a two-string unison.
  - Done when: you've listened blind and decided. In all three rounds you chose the made piano in all five sets; only today's changes every 2 keys. You heard a tap in the first, which was the made attack noise; shaped like the recordings', it left you the clearest and most even piano so far, which you approved for the Library's build. You chose to find out first what distorts the lowest notes, then to put the made piano into the build (T19.13, T19.14), and to rebuild the guitar with the new attack noise, which was done here and which you approved (2026-12-23). The results are in `docs/piano-made-spike.md`.
- [x] **T19.13 Spike: what distorts the lowest piano notes** (needs T19.12) — [#71](https://github.com/dinushkasam/tinkertone/issues/71)
  - The lowest notes distort, in today's piano and the made one. Two suspects: every partial starts in the same phase at the same instant, which makes a low note's start peaky; and their noise, which carries over 5 kHz what their recordings don't. Starting each partial at a phase of its own would change every instrument with partials.
  - Done when: you've listened blind and decided. It was the made piano's attack noise, 16–18 dB louder than today's from A0 to B1: blind, with it taken off, you heard the lowest notes "crystal clear" in all four sets, and over the whole range you never chose it back. Spreading the partials' phases helped slightly; darkening the noise didn't clearly help. You chose a made piano with no attack noise on any key (T19.14), to leave the made guitar as it is, its noise at most 2.5 dB louder than today's at the median, and to leave the phases as they are (2026-12-24). The results are in `docs/low-notes-spike.md`.
- [x] **T19.14 The made piano in the build** (needs T19.13) — [#72](https://github.com/dinushkasam/tinkertone/issues/72)
  - The piano's manifest sets `made`, as the guitar's does, with no attack noise on any key (T19.13), and the Library's piano is rebuilt with it.
  - Done when: the piano builds made, and you approve it by ear. It builds 255 made zones in 1.12 MB, against today's 126 in 5.20 MB, none with a noise layer (`made_noise` off). Blind against today's piano you chose it in all five sets, and approved it (2026-12-24).

## M20 — More even instruments

Exit: every pitched instrument is measured key to key as played (T20.1); the spikes' decisions are built (T20.7 and those still to come); a pitched note's noise under its pitch is left out of its noise's level too, and you approve every rebuilt instrument by ear (T20.2); a made note's noise is set as it plays, and you've chosen the guitar to keep (T20.3); the spikes are done, and you've decided (T20.4–T20.6).

Planned in v0.4-design §2 (2026-12-24). The spikes' decisions add their build tasks here.

- [x] **T20.1 Measure every instrument key to key** (needs nothing) — [#77](https://github.com/dinushkasam/tinkertone/issues/77)
  - T19.7's measure takes only an instrument as the build fits it. It learns to take any instrument as it plays, modelled or made, so all nine pitched instruments are counted the same way.
  - Done when: every instrument's steps as played are counted, and the table is in v0.4-design §2. All nine are (2026-12-24): the violin and flute, built with the model, step in loudness 5–9 times a layer, as often as the cello; the made guitar and piano don't.
- [x] **T20.2 The noise under the pitch left out of the noise's level** (needs nothing) — [#78](https://github.com/dinushkasam/tinkertone/issues/78)
  - From M19's review (#76): T19.8 left a note's noise under its pitch out of the bands, but not out of the noise's level over time, the power used for a breath before the tone, or the ceiling. One profile from the pitch up serves them all. Every pitched instrument is rebuilt with it, one build at a time.
  - Done when: you approve each rebuilt instrument by ear. Blind against today's, you heard no difference in the organ, trumpet, cello, bass, flute, violin and piano, and approved them (2026-12-24 and 25). The rebuilt electric piano played clicks, its attack noise up to 5 dB louder at C♯4–D♯4 (p), and you found today's closer to its recording, so it keeps today's file; its made spike (T20.4) may replace it. The guitar is rebuilt in T20.3.
- [x] **T20.3 Made notes' noise measured apart from their tone** (needs T20.2) — [#79](https://github.com/dinushkasam/tinkertone/issues/79)
  - T19.13 found T19.7's measure reads mostly a made note's own tone. The noise and the tone are rendered apart instead, for today's zones and the made ones, and the made noise is set by that. The guitar is rebuilt.
  - Done when: you've listened blind and chosen the guitar to keep. Rebuilt with that noise, the guitar's attack was very heavy, and you kept the T19.12 guitar in all five sets. Its noise left out, you chose that in every set, so it plays none (`made_noise` off); rebuilt so, you chose it over the T19.12 guitar in all five sets (2026-12-25). The noise apart stays as the made path's measure for an instrument that plays noise.
- [x] **T20.4 Spike: the electric piano made** (needs T20.1) — [#80](https://github.com/dinushkasam/tinkertone/issues/80)
  - The least even instrument: 4–7 loudness steps you'd hear per layer. Made on every key it would take 365 zones, past the 256 an instrument holds, so the spike tries fewer layers or a zone every two keys. Report: [epiano-made-spike.md](epiano-made-spike.md).
  - Done when: you've listened blind and decided. Blind, you chose made over today's 4–2, all five layers made at the recorded notes over three made on every key 4–2, and no attack noise (2026-12-24 and 25). Built so, it steps 0–3 times a layer in loudness, from 4–7, and you chose it over today's in all seven sets. The made path's fix for swelling overtones changes the piano's 14 lowest made zones, so the piano is rebuilt too.
- [x] **T20.5 Spike: the cello, the pipe organ and the violin made** (needs T20.1) — [#81](https://github.com/dinushkasam/tinkertone/issues/81)
  - Planned as the cello with the model. Widened at your request (2026-12-24): you heard the pipe organ and the cello change sound every 3 notes, then asked for the violin too, whose model leaves it stepping 6–9 times a layer in loudness (T20.1). A held note drawn from curves over the keys on every key, fitted with the instrument's own sustained settings. Report: [held-made-spike.md](held-made-spike.md).
  - Done when: you've listened blind and decided. Made, all three step 0 times a layer in level and loudness, from 2–9; their held notes hold still where the recordings swell. Blind, you chose the made instrument in every set you compared, the organ's 2, the cello's 5 and the violin's 5 (2026-12-25): into the build (T20.7).
- [x] **T20.6 Spike: the electric bass made** (needs T20.1, T20.3, T20.4's fix) — [#98](https://github.com/dinushkasam/tinkertone/issues/98)
  - Added at your request (2026-12-24): it steps 6–10 times a layer in its start. It rings, so the guitar's made path applies; on every key it takes 168 zones. Report: [epiano-made-spike.md](epiano-made-spike.md).
  - Done when: you've listened blind and decided. Blind, you chose made over today's in all six sets, and no attack noise, the only one you found acceptable (2026-12-25). Built so, it steps 0 times a layer in its start, from 6–10, and you chose it over today's in all six sets.
- [x] **T20.7 The held made instruments in the build** (needs T20.5) — [#99](https://github.com/dinushkasam/tinkertone/issues/99)
  - The build makes a looping manifest's zones as T20.5's spike does (`made`); the pipe organ, the cello and the violin set it (the violin instead of the model), and are rebuilt one at a time.
  - Done when: the three build made, measured key to key as played, and you approve each by ear. Built made, none of the three steps in level or loudness from key to key in any layer, from 2–9. The organ's start, noise and held-spectrum counts read 6; in the spike, the measure misread two of its low notes' stretch there. Blind against today's you chose the made violin in all 5 sets, the organ in all 3 and the cello in all 5 (2026-12-25). The Library is 11.5 MB.

## M21 — New instruments

Exit: the bowed and plucked double basses, the trumpet's two mutes, the quiet pipe organ and the drawbar organ are in the Library, built from pinned recordings or a designed file and credited, and you approve each by ear (T21.1–T21.5).

Planned in v0.4-design §3 (2026-12-24). Each recorded one is built after T20.2 lands, so it has that fix.

- [x] **T21.1 The bowed double bass** (needs nothing) — [#82](https://github.com/dinushkasam/tinkertone/issues/82)
  - Karoryfer's Meatbass, arco, CC0 once its `LICENSE` file confirms it; otherwise Iowa's arco stands in. Built as the cello is: sustained, looping, tuned. Its `LICENSE` file gives CC0 (commit ac9e859). Built made from the start, at your choice (2026-12-25): 153 zones, a held note on every key from G♯0 to B♭4, none stepping in level, start or loudness.
  - Done when: you approve it by ear. You approved it (2026-12-26).
- [x] **T21.2 The plucked double bass** (needs T20.1) — [#83](https://github.com/dinushkasam/tinkertone/issues/83)
  - Iowa's pizzicato at pp, mf and ff. Built as the electric bass is, ringing; made from curves over the keys if it steps. Built made from the start, at your choice (2026-12-25), with no attack noise: 117 zones on every key from E♭1 to F4, none stepping in level or loudness. Iowa's pp C4 on the G string is left out: no frame of it can be fitted.
  - Done when: you approve it by ear. You approved it (2026-12-26).
- [x] **T21.3 The trumpet's mutes** (needs nothing) — [#84](https://github.com/dinushkasam/tinkertone/issues/84)
  - VSCO 2 Community Edition's harmon and straight mutes, CC0: two instruments built as the trumpet is. Built made from the start, at your choice (2026-12-25): 54 zones each, a held note on every key from A3 to B5, none stepping in level, start or loudness.
  - Done when: you approve both by ear. You approved both (2026-12-26).
- [x] **T21.4 The quiet pipe organ** (needs nothing) — [#85](https://github.com/dinushkasam/tinkertone/issues/85)
  - VCSL's quiet registration of the Library's organ, built as the loud one is. Built made from the start, at your choice (2026-12-25): 63 zones, a held note on every key from B1 to C♯7, none stepping in level, start or loudness.
  - Done when: you approve it by ear. You approved it (2026-12-26).
- [x] **T21.5 The drawbar organ** (needs nothing) — [#86](https://github.com/dinushkasam/tinkertone/issues/86)
  - Designed by hand: one zone of harmonic keyframes, the nine drawbars as harmonics 1, 3, 2, 4, 6, 8, 10, 12 and 16 of the lowest. A few registrations drawn; you choose one.
  - Done when: you choose its registration and approve it by ear. From five registrations in Hammond's *Drawbars & Percussion*, rendered through the engine and matched in loudness, you chose 80 8605 004, the Tibia (Theatre) 16′, and approved it from that kit (2026-12-24).

## M22 — Release 0.4

Exit: you sign off 0.4's exit criteria (T22.1), and `v0.4.0` installs from the Microsoft Store and the site (T22.2).

Closed on 2026-12-27, every task done: v0.4.0 is on the site and in the Microsoft Store.

- [x] **T22.1 The 0.4 exit check** (needs M20, M21) — [#87](https://github.com/dinushkasam/tinkertone/issues/87)
  - As T17.3 did 0.3's: each of v0.4-design §1's criteria checked.
  - Done when: you sign off the exit criteria.
  - Done on 2026-12-26. You signed off the 0.4 exit criteria with v0.4.0 released and its Store submission in certification; T22.2 finishes criterion 4. The evidence is on [#87](https://github.com/dinushkasam/tinkertone/issues/87#issuecomment-8094291458).
- [x] **T22.2 0.4.0 on the site and the Microsoft Store** (needs T22.1, T22.3) — [#88](https://github.com/dinushkasam/tinkertone/issues/88)
  - The release run, the Store submission, and release notes saying a song carrying 0.4's larger instruments doesn't open in 0.3.
  - Done when: `v0.4.0` installs from both, and plays, saves and sends a report from there.
  - Done on 2026-12-27. v0.4.0 was released on the site on 2026-12-26 and went live in the Microsoft Store on 2026-12-27. Installed from each, it played, saved and sent a report, by your checks ([#88](https://github.com/dinushkasam/tinkertone/issues/88#issuecomment-8102576450)). The release's evidence is on [#88](https://github.com/dinushkasam/tinkertone/issues/88#issuecomment-8094329309).
- [x] **T22.3 Example songs for 0.4** (needs M20, M21) — [#105](https://github.com/dinushkasam/tinkertone/issues/105)
  - Added at your request (2026-12-26), before the release. The three demo songs carried 0.3's instruments, as a song keeps the instruments it was saved with: they're re-voiced with 0.4's, each track kept as loud as it sounded. New example songs show a genre or a feel each with 0.4's instruments: pop, rock, a jazz combo, ambient, epic, a string trio and an organ chorale; the band demo covers band.
  - Done when: you approve each by ear. Blind against the demo songs as they were, you chose the re-voiced ones, all three; and you approved all seven new songs (2026-12-26).

## M23 — Groundwork

Exit: you've decided 0.4's code review's findings, and the ones you approved are fixed (T23.1); the console count, the sheets' header and Export audio's text are fixed (T23.2); the Release and Flathub workflows run on Node 24 (T23.3); 0.5 opens version 3, and saves a song as version 3 only when it needs it (T23.4).

Closed on 2026-12-27, every task done.

Planned in v0.5-design §2 (2026-12-27). Its code is reviewed with M24's (T24.6).

- [x] **T23.1 0.4's code review** (needs nothing) — [#111](https://github.com/dinushkasam/tinkertone/issues/111)
  - v0.4-design §7 asked for a code review at the end of each milestone, and only M19 had one (#76). Since then, M20–M22 changed 14 files of code, 1,595 lines in and 253 out: most of it the build's made path (`ring.rs`, `ring/held.rs`, `build.rs`, `report.rs`), the rest the app's export and Library.
  - Reviewed in slices side by side, with the changed lines' history and the PRs' earlier reviews. Each finding is checked against the code before it's listed.
  - Done when: you've decided each finding, and the ones you approved are fixed.
  - Done on 2026-12-27. The made path was clean. You approved all three findings, and they're fixed: the example songs' headroom test exports with the limiter's ceiling at 0 dB, so a song that reaches the limiter peaks clearly over the clipper's knee rather than on it; `made_noise` is described for held made instruments too; and the Library's overview says its instruments are recorded or designed.
- [x] **T23.2 The console count, the sheets' header and Export audio's text** (needs nothing) — [#112](https://github.com/dinushkasam/tinkertone/issues/112)
  - `synth-analyze build`'s console line counts a zone as meeting every target without checking its onset noise, which the report checks. One check serves both.
  - `start::header` lays a sheet's title and line out at the full width, then places the close button over them. The line wraps before the button instead, in all five sheets.
  - Export audio's description names MP3 too.
  - Done when: a test catches each of the first two (mutation-checked), and you see the sheets' header right in the app.
  - Done on 2026-12-27. `Fit::meets_every_target` serves the console count and the report alike. A sheet lays out its close button first, so the line wraps before it, which you saw right in renders of all five sheets. At your request, the shortcut overview's names now wrap beside their keys instead of being cut ("Add time signature change"). Each fix has a test that fails without it.
- [x] **T23.3 The workflows on Node 24** (needs nothing) — [#113](https://github.com/dinushkasam/tinkertone/issues/113)
  - Release uses `actions/checkout`, `upload-artifact` and `download-artifact` at v4, and Flathub `actions/checkout` at v4; v4 targets Node 20, and GitHub warned about them in 0.4's release run. They're pinned by commit at their current releases, as Site's and Downloads' actions are, after reading each new major version's notes for what changed.
  - Done when: a Flathub run, and a draft Release run on a test tag, are green with no Node 20 warning. The test tag and its draft are then deleted.
  - Done on 2026-12-27 ([#136](https://github.com/dinushkasam/tinkertone/pull/136)). Pinned at checkout v7.0.1, upload-artifact v7.0.2, download-artifact v8.0.2 and flatpak-builder v6.8, all on Node 24. A draft Release run at 0.4.99-beta.1 and two Flathub runs were green with no annotations. The draft, its run and its branch were deleted; a draft makes no tag.
- [x] **T23.4 Version 3 when a song needs it** (needs nothing) — [#114](https://github.com/dinushkasam/tinkertone/issues/114)
  - v0.5-design §6: 0.5 opens versions 1 to 3, and saves a song or an instrument as version 3 only when it uses one of 0.5's features. Each feature adds its own condition as it lands, with a test.
  - Done when: tests show a version-3 song and instrument opening, and a song and an instrument that 0.4 saved opening and saving again byte for byte, as version 2.
  - Done on 2026-12-27. `Project::needs_version_3` and `Instrument::needs_version_3` choose the version written; neither has a condition yet, so every file still saves as version 2. A song and an instrument saved by 0.4's code (`crates/synth-app/testdata/v0.4/`) open and save again byte for byte.

## M24 — Sound tools

Exit: a song takes up to four returns (T24.1); an instrument takes up to two LFOs, and you approve them by ear (T24.2); the rotary speaker plays on any track, and you've chosen its voicing by ear (T24.3); the Mixer shows a live spectrum (T24.4); you've listened to the cymbals spike and decided (T24.5); you approve the cymbals made of their recordings' tones by ear (T24.7); M23's and M24's code is reviewed (T24.6).

Closed on 2026-12-28, every task done.

Planned in v0.5-design §3 (2026-12-27).

- [x] **T24.1 Up to four returns** (needs T23.4) — [#115](https://github.com/dinushkasam/tinkertone/issues/115)
  - The Reverb and the Delay stay returns 1 and 2, as today. Up to two more, each a reverb or a delay, are added and removed in the Mixer, each with its strip and a send on every track. The engine takes four returns (`RETURNS`); in the file, a track's `sends_db` keeps its two numbers, and the sends to the extra returns go in a field of their own, left out when there are none.
  - A song with a third or fourth return saves as version 3.
  - Done when: tests show four returns playing, saving, and exporting whole and as stems; a two-return song that 0.4 saved opens and saves again byte for byte, as version 2; and the bench's case for four reverbs stays under 50 %.
  - Done on 2026-12-28. The Mixer's Add return button adds a reverb or a delay, up to four returns, and each extra one has a bin to remove it; a removed return fades out as itself. The Master strip stays pinned at the right while the other strips scroll. The bench's four reverbs take 23.8 % of the worst buffer, measured with other builds running. You approved the Mixer from renders.
- [x] **T24.2 The LFO** (needs T23.4) — [#116](https://github.com/dinushkasam/tinkertone/issues/116)
  - Up to two per instrument, in its voice settings: a shape (sine, triangle, square, saw, random), a rate in Hz or in note lengths at the song's tempo, a depth, a fade-in, and a target (the pitch, the volume, the tone filter or the pan). Each note starts its own, or all follow the beat. Applied per voice each 32-frame block, as the envelopes are; set in the Sound tab.
  - An instrument with an LFO saves as version 3, and so does a song carrying one.
  - Done when: tests show each target moving as set, and an instrument with an LFO, alone and in a song, saving as version 3 and opening again; the bench's case for 32 voices with two LFOs each stays under 50 %; and you approve the LFO by ear.
  - Done on 2026-12-28. The Sound tab has an LFO section under Voice, with LFO 1 and 2, each targeting the pitch, the volume, the tone filter or the pan. You approved it by ear. On a quiet laptop the bench's case takes 47.1 % of the worst buffer, against 40.2 % with no LFO; the LFOs cost under 1 point of mean while off.
- [x] **T24.3 The rotary speaker** (needs T23.4) — [#117](https://github.com/dinushkasam/tinkertone/issues/117)
  - An effect first in a track's strip, off by default (D35, D40): a horn and a drum split at a crossover, each turning at its own rate, slow or fast, speeding up and slowing down between them, heard as movement in level, pitch and stereo.
  - A track with it on saves as version 3.
  - Done when: tests show both speeds and the change between them, the bench's case stays under 50 %, and you choose its voicing by ear, from a few drawn, on the drawbar organ.
  - Done on 2026-12-28. Each track strip starts with a Rotary section: on or off, and Slow or Fast. You chose voicing A, Classic, by ear; it's fixed once released, since only on and fast are saved. With the rotary on in all 16 tracks, the bench's worst buffer is 21.6 %.
- [x] **T24.4 The spectrum view** (needs nothing) — [#118](https://github.com/dinushkasam/tinkertone/issues/118)
  - While the view is shown, the engine sends the shown strip's sound to the UI through a queue, as it sends the loudness meter's: a track's after its EQ, or the master's. The UI takes its FFT with `realfft`, which synth-core already uses, and draws it behind the EQ curve, 20 Hz to 20 kHz.
  - Done when: a test feeds a sine through a strip and finds the spectrum's peak at its frequency, and you see the view in the app.
  - Done on 2026-12-28. The Mixer shows the spectrum of the strip whose EQ settings are open, or else the selected track's; the master's when its EQ settings are open. Each point is the mean power of a sixth of an octave around it, as you chose over summing. A 440 Hz sine through a track and through the master peaks within a bin of 440 Hz. With the Mixer out of sight the engine sends nothing. You approved the view from renders.
- [x] **T24.5 Spike: the crash and ride cymbals** (needs nothing) — [#107](https://github.com/dinushkasam/tinkertone/issues/107)
  - You hear noise mainly in the crash and the ride (2026-12-26). Then, before T24.7, the kit drew each zone with at most 16 partials, its manifest's limit (the engine allows 64), and the rest as noise in up to eight bands. The crash's overtones missed their target by 0.8–1.2 dB and the hi-hats' by 0.1–1.7 dB (`library/reports/drums.md` as it was then). The ride met every target, and you still heard noise in it, so the report's measures didn't catch what you heard.
  - Measured as played; richer models tried offline: more partials, up to the engine's 64; more noise filters; or a metallic source of dense modes. A blind kit against today's.
  - Done when: you've listened blind and decided. The engine feature it points at, if any, is planned then.
  - Done on 2026-12-27. Report: [cymbals-spike.md](cymbals-spike.md). The noise you hear is the noise layer's colour: it stays bright while the cymbal darkens, and runs above 14.4 kHz, where the recordings have almost nothing; the build report doesn't measure either. Blind, you never found the dense modes (C) noisy, the metallic source (D8) once, and today's kit in all four sets. You chose C, each cymbal playing as one object, with the hi-hats tried too (T24.7).
- [x] **T24.6 M23's and M24's code review** (needs T23.1–T23.4, T24.1–T24.4, T24.7) — [#119](https://github.com/dinushkasam/tinkertone/issues/119)
  - As T23.1 reviews 0.4's code: in slices side by side, with the changed lines' history and the PRs' earlier reviews, each finding checked against the code before it's listed; the version-3 conditions checked for each feature (v0.5-design §6).
  - Done when: you've decided each finding, and the ones you approved are fixed.
  - Done on 2026-12-28. The UI, the workflows and every 0.5 feature's version-3 condition were clean. You approved all five items, and they're fixed: a removed return fades its own tail without its successor's input; the tones analysis keeps a measured zero, and only a group it drops keeps its tonal share in the noise (you re-listened to the zones that moved); v0.5-design's cymbal figures and T24.5's text are dated; the Space and Balance pages know added returns; and a bench case with everything on at once takes 14.8 % of the worst buffer on a quiet laptop.
- [x] **T24.7 The cymbals made of their recordings' tones** (needs T23.4, T24.5) — [#142](https://github.com/dinushkasam/tinkertone/issues/142)
  - From T24.5 (2026-12-27): the crash and the ride made of 500–660 tones picked from their recordings, each third-octave following the recording's level, with noise for what isn't tonal. The engine plays an unpitched zone of up to about 700 tones, as plain decaying sines; the analysis picks each cymbal's modes and fits each one's fall.
  - Each cymbal plays as one object: a new hit takes over its own ringing voice, so a ride in a pattern costs one or two voices. The hi-hats try the same model, blind.
  - The bench gets a case for a ride pattern, and the fewest tones you can't tell from all of them is found blind. If the ride is still too dear, it takes the metallic source (D8).
  - An instrument with tones saves as version 3, and so does a song carrying it. (Planned as "over 64 partials"; the tones became a field of their own.)
  - Done when: the bench's cymbal case stays under 50 %, and you approve the new cymbals (and the hi-hats, if they change) by ear, blind against today's.
  - Done on 2026-12-28. A zone can hold up to 1,024 tones in third-octave groups, played from 32 shared banks, following the pitch and Attack, fading out at half the sample rate. Blind, you heard the recording, all the tones, 256 and 128 as real in every crash, ride and bell set, and today's kit in none; the hi-hats with tones passed too. So each cymbal keeps its 128 most energetic tones, and the hi-hats keep all of theirs. Zones meeting every target fell from 24 to 17 of 30, mostly on the overtone measure. On a quiet laptop the bench's ride case takes 9.3 % of the worst buffer, and 11.7 % with its pitch sweeping.

## M25 — Exports and time

Exit: songs export as Opus (T25.1); a tempo change can glide to the next (T25.2); a song's scale can change at a bar, and everything that reads the key follows it (T25.3); a song can swing (T25.4); automation reaches the sends, the tone filter, the LFOs, the master's volume and the effects (T25.5–T25.7); M25's code is reviewed (T25.8).

Closed on 2026-12-29, every task done.

Planned in v0.5-design §4 (2026-12-27).

- [x] **T25.1 Opus export** (needs nothing) — [#120](https://github.com/dinushkasam/tinkertone/issues/120)
  - The fifth format: an Ogg Opus file at 160 kbps from the 48 kHz render, encoded by libopus built from source into the app, as Vorbis is, so no library ships beside the app. symphonia has no Opus decoder, so the tests decode with libopus. Export audio's description names it.
  - Done when: an Opus export decodes to the WAV render, as the OGG Vorbis export is checked, and exports byte-identically twice; and the three platforms' release builds export it.
  - Done on 2026-12-27. libopus 1.6.1 is built in statically through `opusic-c`, and the Ogg pages are written per RFC 7845. An export decodes to the render's exact length, 21.1 dB above its error, every page's granule position checked; two exports are byte-identical. A draft Release run built it on Linux, macOS and Windows; the export itself runs in the tests on Linux, and the Windows and macOS packages are tried with the release (T27.3).
- [x] **T25.2 Tempo ramps** (needs T23.4, T24.2) — [#121](https://github.com/dinushkasam/tinkertone/issues/121)
  - A tempo change can glide to the next, linear in BPM over the beats between them, its timing exact (the integral of 60/BPM). The engine follows it each block (the metronome, a tempo-synced delay or LFO), the tempo lane draws the slope, and MIDI export writes a step each 16th.
  - A synced delay's tap moves on its own each block under a ramp. Today's 20 ms crossfade for a new delay time (`Delay::set_tempo`) holds later changes until it ends, so it would follow a ramp in steps.
  - A song with a ramp saves as version 3.
  - Done when: tests show notes landing on the integral's samples, playing and exporting alike; a delay's echoes of an impulse, the metronome's clicks and a synced LFO's phase all following a ramp; and the MIDI export's steps.
  - Done on 2026-12-28. A tempo change's popup in Arrange has "Glide to the next tempo", and the row draws the slope. Notes, the metronome, automation, a synced delay and a synced LFO follow the ramp's exact timing, playing and exporting alike; MIDI export writes a step each 16th. You approved it by ear and by eye; the transport's tempo field keeps showing the change's tempo during a ramp.
- [x] **T25.3 Key changes** (needs T23.4) — [#122](https://github.com/dinushkasam/tinkertone/issues/122)
  - Scale changes at bars follow the song's scale, as time-signature changes do. Snap to scale, the roll's shading, the chord helper, the hints, Explain this song and the key guess each read the scale at the bar.
  - A song with a scale change saves as version 3.
  - Done when: tests show each of those reading the scale at its bar.
  - Done on 2026-12-28. A song keeps its scale changes at bars (`Project::set_scale`, `scale_at`), and each of those reads the scale at its bar. Arrange's Time lane has a Scale row, and Ctrl+Shift+K adds a change at the playhead; the Piano roll's ruler names each change.
- [x] **T25.4 Swing** (needs T23.4) — [#123](https://github.com/dinushkasam/tinkertone/issues/123)
  - One setting per song: 8ths or 16ths, and an amount from 50 % (straight) to 75 %. Applied as the song is compiled for playing: each pair is warped so the first takes that share of the pair, and notes in between move in proportion. Export, stems and MIDI export give what you hear; the roll shows the notes where they're written.
  - A song with swing saves as version 3.
  - Done when: tests show the warped times in playback, export and MIDI export, and you hear it in the app.
  - Done on 2026-12-28. A Swing button after the time signature opens a menu: Off, 8ths or 16ths, and an amount. Each pair is warped from its bar line, note starts and ends alike, and the tempo map, automation and metronome stay as written. Export, stems and MIDI export give what you hear; recording stores a note where it would be written.
- [x] **T25.5 Automation: the sends and the tone filter** (needs T23.4, T24.1) — [#124](https://github.com/dinushkasam/tinkertone/issues/124)
  - A lane's target grows from a track's volume and pan to any automatable setting, and the engine moves each by the lane's own path every block, as it moves those two. The effects' 20 ms setting fades, which hold later changes until they end, stay for edits, seeks, and a lane being added or removed. First each send's level, and the tone filter's brightness, an offset in octaves on the track's voices.
  - A song with any of these lanes saves as version 3.
  - Done when: tests show each target at its lane's values, at the lane's points and after a seek, in playback and export.
  - Done on 2026-12-28. A track's automation menu offers a lane for each return's send and one for Brightness, ±4 octaves on its tone filter's cutoff. Each line moves its setting every block, in playback, export and stems, and glides where it jumps. You approved it by ear and by eye, with Clear items only for lanes that have points and Brightness greyed on an instrument with no tone filter.
- [x] **T25.6 Automation: the LFOs and the master's volume** (needs T24.2, T25.5) — [#125](https://github.com/dinushkasam/tinkertone/issues/125)
  - Each LFO's rate and depth on the track, and the master's volume on a lane of its own.
  - Done when: tests show each target at its lane's values, at the lane's points and after a seek, in playback and export.
  - Done on 2026-12-29. A track's menu offers a rate and a depth lane for each LFO, in the LFO's own unit, and a Master row under the tracks holds the master's volume lane. Tests show each at its line's values, at its points and after a seek, in playback and export. You approved it by ear and by eye, with Sound's LFO controls locked to their lanes and a deleted track's ringing notes keeping both lanes' last values.
- [x] **T25.7 Automation: the effects** (needs T24.3, T25.5) — [#126](https://github.com/dinushkasam/tinkertone/issues/126)
  - The settings that can move while playing: the EQ bands, the compressor, the reverb's decay, damping and width, the delay's feedback and high cut, and the rotary speaker's speed. The reverb's size and pre-delay and the delay's time move delay lines, so they stay unautomated.
  - Done when: tests show each at its lane's values, at the lane's points and after a seek, without steps in the sound, and the bench's cases stay under 50 %.
  - Done on 2026-12-29. A track's menu offers a lane for each of its EQ's and compressor's settings and its rotary speaker's speed, and the Master row's menu the master's and each return's. Each moves its effect block by block without steps; tests check all 37 at their lanes' values, at points and after a seek. You approved it by ear and by eye, with the rotary's speed moving smoothly from slow to fast and long lane names wrapped onto two lines. On a quiet laptop the bench's new case, 16 tracks with every effect's lanes moving, takes 20.9 % of the worst buffer, and every other case stays as it was, under 50 %.
- [x] **T25.8 M25's code review** (needs T25.1–T25.7) — [#127](https://github.com/dinushkasam/tinkertone/issues/127)
  - As T23.1 reviews 0.4's code: in slices side by side, with the changed lines' history and the PRs' earlier reviews, each finding checked against the code before it's listed; the version-3 conditions checked for each feature (v0.5-design §6).
  - Done when: you've decided each finding, and the ones you approved are fixed.
  - Done on 2026-12-29. Four reviewers read M25's code side by side: the engine, the model and files, the UI and the docs. The docs and every feature's version-3 condition were clean. You approved all eight findings, and they're fixed: a Master-row lane closes with its return; Swing waits while recording; a file with an empty lane for a missing return is refused instead of crashing the app; effect fields take values in their shown units; the top bar's Master slider locks to its lane; a tempo edit at a ramp's start crossfades a synced delay; swing refuses "not a number"; and the bench measures every return's lanes moving. On a quiet laptop that case takes 22.2 % of the worst buffer.

## M26 — Further

Exit: the twelve tier 4 lessons (42–53) and their Learn pages are in, a test drives each to its end, and you approve each (T26.2–T26.4); M26's code is reviewed (T26.5).

Closed on 2026-12-28, every task done.

Planned in v0.5-design §5 (2026-12-27).

- [x] **T26.1 The lessons' groundwork** (needs nothing) — [#128](https://github.com/dinushkasam/tinkertone/issues/128)
  - The chord helper shows a key's seventh chords at a switch; `theory::key_chords` makes them already.
  - The theory core checks two lines against each other: their motion (contrary, oblique, similar, parallel), and parallel fifths and octaves.
  - Done when: tests show the helper's sevenths and each check (mutation-checked).
  - Done on 2026-12-27. A Sevenths switch beside the chord helper's caption gives C major's Cmaj7, Dm7, Em7, Fmaj7, G7, Am7 and Bm7b5 (Imaj7 to viiø7), and a lesson can point at it (`Spot::Sevenths`). `theory::motions` names each move between two lines, and `theory::parallel_fifths_and_octaves` finds the faults, compound intervals reduced, not across a rest, and not by contrary motion.
- [x] **T26.2 Lessons 42–45: sevenths and inversions** (needs T26.1) — [#129](https://github.com/dinushkasam/tinkertone/issues/129)
  - Seventh chords; the dominant seventh; ii–V–I; inversions and the bass. Each with its Learn page and examples.
  - Done when: a test drives each lesson to its end, and you approve each lesson and its page.
  - Done on 2026-12-28. The Further chapter holds lessons 42–45, each with its Learn page and examples, and you approved each. A test drives each lesson to its end.
- [x] **T26.3 Lessons 46–49: modes and key changes** (needs T25.3) — [#130](https://github.com/dinushkasam/tinkertone/issues/130)
  - Dorian; Mixolydian and Lydian; the lift: up a key; pivot chords. Each with its Learn page and examples.
  - Done when: a test drives each lesson to its end, and you approve each lesson and its page.
  - Done on 2026-12-28. Further holds lessons 46–49, each with its Learn page and examples, and you approved each. A test drives each lesson to its end. Further's lessons start with the Draw tool and give yours back when they end.
- [x] **T26.4 Lessons 50–53: counterpoint and swing** (needs T26.1, T25.3, T25.4) — [#131](https://github.com/dinushkasam/tinkertone/issues/131)
  - Two melodies at once; fifths and octaves; swing; a tune with all of it. Each with its Learn page and examples.
  - Done when: a test drives each lesson to its end, and you approve each lesson and its page.
  - Done on 2026-12-28. Further holds lessons 50–53, each with its Learn page and examples, and you approved each. A test drives each lesson to its end. Lesson 52 is named "Swing feel", as a lesson named "Swing" would share the Swing button's name.
- [x] **T26.5 M26's code review** (needs T26.1–T26.4) — [#132](https://github.com/dinushkasam/tinkertone/issues/132)
  - As T23.1 reviews 0.4's code: in slices side by side, with the changed lines' history and the PRs' earlier reviews, each finding checked against the code before it's listed.
  - Done when: you've decided each finding, and the ones you approved are fixed.
  - Done on 2026-12-28. The groundwork was clean. You approved all six findings, and they're fixed: lesson 45's pedal and the second line of lessons 50, 51 and 53 refuse notes added over the old ones, and four wordings are corrected (a seventh's semitones, the motions table's heading, swing's "about twice", and design.md's count of examples).

## M27 — Release 0.5

Exit: you sign off 0.5's exit criteria (T27.1), and `v0.5.0` installs from the Microsoft Store and the site (T27.3).

Planned in v0.5-design §7 (2026-12-27).

- [x] **T27.1 The 0.5 exit check** (needs M23–M26) — [#133](https://github.com/dinushkasam/tinkertone/issues/133)
  - As T22.1 did 0.4's: each of v0.5-design §1's criteria checked.
  - Done when: you sign off the exit criteria.
  - Done on 2026-12-29. You signed off criteria 1–5 and 7 before the release; T27.3 finishes criterion 6. The evidence is on [#133](https://github.com/dinushkasam/tinkertone/issues/133#issuecomment-8191542835).
- [x] **T27.2 Example songs for 0.5** (needs M24, M25) — [#134](https://github.com/dinushkasam/tinkertone/issues/134)
  - The example songs take 0.5's tools where they fit, as T22.3 gave them 0.4's instruments: the rotary speaker on the drawbar organ songs, and swing in Late Set.
  - Done when: you approve each changed song by ear.
  - Done on 2026-12-29. You approved each changed song by ear. The Band demo, Sunlit Avenue, Last Stand and The Lantern Road (its Tambourine plays the closed hi-hat) play 0.5's Drums, each drum track as loud as before. Iron Engine and Late Set keep 0.4's Drums, as you chose: 0.5's crash and ride rang like bells in them (T27.4). Iron Engine's Organ and Late Set's two organs play through the rotary speaker, slow, a lane switching it to fast for the organ solos; Late Set's notes are written straight under the song's swing at 2/3, playing every note where it did.
- [x] **T27.4 The crash and ride ring less like bells in a song** (needs T24.7) — [#162](https://github.com/dinushkasam/tinkertone/issues/162)
  - Added at your request (2026-12-29), before the release. In Iron Engine and Late Set, 0.5's crash and ride rang like bells and didn't fit the songs (T27.2), so those two kept 0.4's Drums. Iron Engine hits the crash loud over a dense mix; Late Set plays the ride all through. The cymbals' tones are pitched, so a ringing crash or ride can clash with a song's key in a way 0.4's noise-made cymbals can't.
  - Done when: you hear Iron Engine and Late Set with the new Drums blind against 0.4's, and choose; the cymbals' own hits still meet T24.7's measures.
  - Done on 2026-12-29. The 128-tone cap had left whole bands of the songs' crash and ride silent after the strike, so a few mid tones rang on, like a bell. Three candidates brought those bands back. Alone, the closest to the recordings were every tone for the ride, and every tone with the noise kept through the tail for the crash. But in both songs you chose 0.4's Drums blind over every tone-made version. So the Library's crash, ride and ride bell are 0.4's again, byte for byte, and the hi-hats keep their tones; 22 of 30 zones meet every target. The four songs that took the T27.2 Drums keep them.
- [ ] **T27.3 0.5.0 on the site and the Microsoft Store** (needs T27.1, T27.2, T27.4) — [#135](https://github.com/dinushkasam/tinkertone/issues/135)
  - The release run, the Store submission, and release notes saying which songs don't open in 0.4 (v0.5-design §6).
  - Done when: `v0.5.0` installs from both, and plays, saves and sends a report from there.

## After 0.5

Later items are in v0.5-design §12, which keeps 0.4's and the beta's.
