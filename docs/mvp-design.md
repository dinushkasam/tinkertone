# Audio Synth MVP — Design

Status: approved for the MVP (2026-11-28). Work items: [tasks.md](tasks.md), milestones M4–M8.

This builds on the POC design ([design.md](design.md)), which stays the reference for what exists today; each MVP task updates that document as its feature lands. The milestones in §9 are broken down into tasks in [tasks.md](tasks.md).

## 1. Goal

The MVP turns the proof of concept into an app for making music, smoothly:

1. **An interface that is beautiful and easy to learn:** tabs you can arrange, icons and tooltips everywhere, guided tours, undo for every edit.
2. **Composing tools:** an arrangement view, editing many notes at once, velocity, time signatures, loop points and a song length, MIDI keyboards and MIDI files.
3. **Instruments close to real life** (grand piano, violin, flute, acoustic guitar and a drum kit), made by measuring real recordings, and still editable like any drawn sound.
4. **A mixer with effects:** EQ and compression per track, a shared reverb and delay, a master limiter.

### Decisions

These add to the POC's D1–D4.

| # | Topic | Decision |
|---|---|---|
| D5 | Layout | One window. Its main area is tabbed and dockable (Arrange, Piano roll, Sound, Mixer, Library); the transport bar, track list and status bar stay fixed. Layouts are remembered. |
| D6 | Realism | Analysis and resynthesis: real recordings are measured and fitted into our editable model. No sample playback; physical modelling comes later. This brings sample analysis forward from alpha/beta and revises D3. |
| D7 | Recordings | The University of Iowa Musical Instrument Samples ("used for any projects, without restrictions") and Versilian's VCSL and VSCO 2 CE (CC0). A script downloads them; only the instruments made from them are committed, with credits. |
| D8 | Keyframes | A wave keyframe is either a drawn curve or a harmonic spectrum. Analysis writes spectra, and each form converts to the other. |
| D9 | Model | Tracks keep their notes and instrument as shared copy-on-write data, so undo snapshots are cheap. Files carry a version, and older files are upgraded when opened. |
| D10 | Mixing | A fixed chain per track (EQ, compressor, two sends) and on the master (EQ, compressor, limiter, then the POC's soft clipper); two shared returns (reverb, delay). No plugin hosting. |
| D11 | Time | One tempo and one time signature per song, and an explicit song length. |
| D12 | Look | Inter for text, a monospace for numbers, Material Symbols for icons; dark and light themes. |

### MVP exit criteria

1. **Instruments:** each of the five instrument sets meets its measured targets (§5.3) at every analysed key and velocity, and you approve it by ear, solo and in a mix.
2. **Ease:**
   - every control has a tooltip;
   - every project edit can be undone;
   - a layout you arrange is still there after a restart;
   - someone new to the app finishes the "First notes" tour without help.
3. **Performance:** in a release build, the re-voiced demo songs and a 16-track test song with every effect on play without dropouts at the device's default buffer size, with callback load under 50 %. The piano roll stays at 60 fps with 2,000 notes in view.
4. **Compatibility:** POC projects and preset files open, upgraded. With effects off they sound as they did in the POC: a null test against the POC render leaves less than −60 dBFS up to the song's end, where playback now stops on the exact sample (T5.1).
5. **Determinism:** save, reload and export twice, and the two WAV files are byte-identical, effects included.

*Signed off on 2026-12-03* ([#90](https://github.com/dinushkasam/audio-synth/issues/90)): you approved the five instruments by ear, solo and in a mix, and the demo songs; 257 of the 287 analysed zones meet every target, and you accepted the other 30 as the MVP's known limits ([#172](https://github.com/dinushkasam/audio-synth/issues/172)); someone new finished First notes without help; you approved the final look; the other criteria are met by the exit check's tests and benchmarks.

### Out of scope for the MVP

- **Stretch goal, if time allows:** automation of track volume and pan.
- **Not in the MVP:**
  - tempo and time-signature changes within a song;
  - physical modelling and sample playback;
  - recording audio from a microphone;
  - plugin formats and hosting;
  - a web build;
  - notation.

## 2. Interface

### 2.1 Layout

```
+------------------------------------------------------------------------------------------+
| File Edit View Help  Canon in D*  [>] [#] (o)  64 BPM 4/4  Loop 5.1-9.1       Master ||| |
+-----------------+------------------------------------------------------+-----------------+
| Tracks          | [Arrange] [Piano roll] [Sound] [Mixer]               | Library         |
| # Violin    M S | +--------------------------------------------------+ | [search      ]  |
| # Flute     M S | | Arrange: a lane per track, notes in its colour   | | Keys            |
| # Organ     M S | +--------------------------------------------------+ |   Grand piano > |
| # Continuo  M S | | Piano roll: the selected track                   | | Strings         |
| # Ground    M S | | velocity lane                                    | |   Violin      > |
| [+ Track]       | +--------------------------------------------------+ | ...             |
+-----------------+------------------------------------------------------+-----------------+
| Default Audio Device · 48 kHz · load 3 % · voices 12 · A-K play C4-C5         tip text   |
+------------------------------------------------------------------------------------------+
```

- **Fixed areas:** the transport bar at the top, the track list on the left and the status bar at the bottom. The status bar takes the device, load, voices and keyboard octave out of the transport bar, which today wraps at 1100 px.
- **Dock area** (`egui_dock`): Arrange, Piano roll, Sound, Mixer and Library are tabs.
  - Drag a tab onto another area to split it; drag it back to merge.
  - Closing a tab hides it, and the View menu shows it again. Each tab exists once.
- **Ready-made layouts** (View → Layout):
  - *Compose*: Arrange above Piano roll, with Library on the right;
  - *Sound design*: Sound above Piano roll;
  - *Mix*: Mixer above Arrange.

  Reset layout restores Compose. Mix joins the Layout menu with the Mixer (T6.7).
- **Remembered between sessions:** the layout, panel sizes, theme, UI scale, recent files, devices and tour progress (eframe's persistence, and `egui_dock`'s `serde` feature for the layout).
- **Moving between views:**
  - double-click a lane in Arrange to open that track in Piano roll;
  - double-click a track's instrument to open it in Sound;
  - selecting a track anywhere selects it everywhere.

### 2.2 Visual design

The look is calm and modern: content first, colour from the tracks, and one accent colour for what is active. T4.2 renders mockups of every main view in both themes for your approval before the views are built; the values below are the starting point.

| Token | Value |
|---|---|
| Text | Inter (OFL), 13 px; headings 15 px semibold; small 11 px |
| Numbers | JetBrains Mono (OFL), 12 px, so changing readouts don't jitter |
| Icons | Material Symbols (Apache-2.0) via `egui_material_icons`; 20 px in toolbars, 16 px inline |
| Spacing | 4 px grid; 12 px panel padding; 24 px control height; 32 px tab height |
| Corners | 8 px panels, 6 px controls, 4 px chips |
| Dark theme | background #121418, panels #1A1D23, raised #22262E, borders #2E333D, text #E8EAED, muted #9AA0A9, accent #5B9DFF |
| Light theme | background #F6F7F9, panels #FFFFFF, raised #F0F2F5, borders #DADDE3, text #1C1F24, muted #5F6670, accent #2F6FEB |
| States | success #3DDC97, warning #F5B94A, error #FF6B6B; warning and error text in the light theme #916108 and #C62828 |
| Track colours | 12, given out in turn: blue #3B82F6, green #22C55E, amber #F59E0B, red #EF4444, violet #8B5CF6, cyan #06B6D4, orange #F97316, pink #EC4899, lime #84CC16, slate #64748B, yellow #EAB308, indigo #6366F1 |
| Selection | the accent blended into the panel, 55 % in the dark theme and 65 % in the light one: the accent at full strength behind text fails contrast |
| Motion | 150 ms ease-out for hover, tab and panel changes; none with "Reduce motion" on |

Meters run green, then yellow from −12 dB and red from −3 dB. They hold a peak line for 1.5 s and have a clip light that stays on until clicked.

- **Where it lives:** the tokens are in `crates/synth-app/src/theme.rs`. A test keeps text and muted text at 4.5:1 or more in both themes, with every accent, on the background, panels, raised controls, faint fills, hovered controls and a picked row, and text on the selection and on the accent's tint. It holds warning and error text to the same on the first four, and the accent, as text (a tour card's name), on the panels; another keeps `text_on`'s white or black at 4.5:1 on any fill.
  - *Settled in T8.5:* the state colours read at under 3:1 on the light theme's surfaces, so warning and error text there take deeper shades of their hues, #916108 and #C62828 (4.8:1 and 5.0:1 on raised controls), as do Record's icon and an armed track's dot; meters and the clip light keep the state colours in both themes. A pressed or focused control keeps the hovered fill, so a focused menu entry's muted shortcut keeps 4.5:1. A picked row, such as the selected track or the Library's picked instrument, blends 14 % of the accent into the panel, so its muted text keeps 4.5:1 with the pink accent. Text on a tint of the accent is in the text colour, not the accent; text and icons on a full colour, such as Create, Play, an on chip or a held key in the key strip, are white or black, whichever reads better. Disabled controls are left out of the contrast checks, as WCAG allows.
  - *Settled in T8.5:* with Reduce motion on, a turn of the mouse wheel also scrolls all its way at once: egui would ease it in over about 0.1 s. Everything else egui animates follows the motion time, and the app animates nothing of its own (page turns are instant and the tour's spotlight stands still).
- **Icons:** Material Symbols has no metronome, so the metronome uses `timer`.
- **Mockups:** every view in both themes is in [mockups/](mockups/), drawn with this theme and sample data (`cargo test -p synth-app mockups -- --ignored` renders them):
  - `compose`: the shell in the Compose layout, with a tooltip;
  - `arrange`, `piano-roll`, `sound`, `mixer`, `library`: each view;
  - `start`: the start screen;
  - `tour`: a step of a guided tour.

  The mockups show the look approved in T4.2, and the app differs where later tasks decided otherwise (T8.5's polish lists them).

### 2.3 Actions, tooltips and shortcuts

Every command is defined once, in an action registry, with:
- its id, label and icon;
- its tooltip and default shortcut;
- a check that says whether it is available and, if not, why.

Buttons, menus, shortcuts, tooltips, the shortcut overview and the guided tours all read the registry, so they never disagree.

- **Tooltips** appear after 500 ms.
  - The first line has the label and shortcut ("Play / Stop · Space"), with one line of help below.
  - A disabled control says why it is disabled ("A song keeps at least one track").
  - Curve editors show live readouts while you hover or drag ("0.25 s · 0.80"), and the Piano roll names the note under the pointer, or the key a moved note will land on ("C#4").
  - Canvases (the Piano roll, its keys and ruler, the curve editors) get no help tooltip, which would cover the work; the status bar says how to use the one under the pointer, as in the mockups.
- **Icon buttons** keep their text label as their accessible name, for screen readers and UI tests.
- **Letters stay free for the computer-keyboard piano**, so commands use Ctrl, or keys the piano doesn't use:

| Command | Keys |
|---|---|
| Play / Stop | Space |
| Record | Ctrl+R |
| Metronome | Ctrl+M |
| Loop on or off; loop start or end at the playhead | Ctrl+L; Ctrl+[ and Ctrl+] |
| Undo / Redo | Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y |
| Cut, Copy, Paste, Duplicate, Select all | Ctrl+X, Ctrl+C, Ctrl+V, Ctrl+D, Ctrl+A |
| Delete | Delete, Backspace |
| Nudge by the snap step; transpose a semitone; transpose an octave | ← →; ↑ ↓; Ctrl+↑ ↓ |
| Tools: select, draw, erase | 1, 2, 3 |
| New, Open, Save, Save as, Export WAV | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+E |
| Shortcut overview | Ctrl+/ |

*Settled in T8.5:* Tab and Shift+Tab reach every control, ringed in the accent while focused; Enter or Space presses it, and the arrows turn a focused knob or fader. A focused control keeps Space, Enter and the arrows; the other shortcuts and the computer-keyboard piano still work, and Escape takes the focus away, giving the arrows back to the notes. The Piano roll's grid and Arrange's lanes take the focus and leave all keys to the window's commands. The zone map, Partials and Noise plots take it, and the arrows pick a zone, partial or band. The rulers, key strips, velocity lane, Arrange's headers, curve editors and harmonic bars stay the pointer's: Tab passes them by. Arrow turns of one knob or fader are one undo step; each press of a focused button is its own.

*Settled in T8.3:* the shortcut overview is a sheet like the start screen's, opened with Ctrl+/ or from the Help menu and closed with Escape or its ×. Each command's shortcuts come in the registry with the group the overview lists them under (Playback, Edit, Notes, Tools, File, View), and the window runs the shortcuts of every command in the registry's list of all commands, so a new command with a shortcut works and shows in the overview with no other edit. The overview ends with the computer-keyboard piano's keys, A–K and Z/X, for the octave the status bar names.

### 2.4 Transport bar

- **Menus:**
  - *File:* New, Open…, Open recent, Save, Save as…, Import MIDI…, Export MIDI…, Export WAV…, Start screen, Settings…, Quit;
  - *Edit:* Undo and Redo (naming the step), Cut, Copy, Paste, Duplicate, Delete, Select all, Quantize, Transpose;
  - *View:* each tab, the ready-made layouts, Reset layout, zoom in and out;
  - *Help:* the guided tours, the shortcut overview, the tutorial, About (with the recordings' credits).
- **Project name**, with `*` while it has unsaved changes. *Settled in T8.5:* as the mockup draws it, after a divider, in the heading font, with ` *` in the muted colour ("Canon in D *").
- **Playback:** Play/Stop, Record (with a menu beside it for an optional one-bar count-in and for quantising what it records) and Metronome.
- **Time:**
  - tempo;
  - time signature: 2/4, 3/4, 4/4, 5/4, 6/8, 7/8, 9/8 or 12/8;
  - Loop on or off, with start and end fields (bar.beat);
  - song length in bars;
  - snap: bar, beat, 1/8, 1/16, 1/32, 1/8T, 1/16T or off.
- **Master:** gain, and a meter that also shows the limiter's gain reduction.

### 2.5 Track list

- **Each row:** a colour chip (click to change it), the name, the instrument (click to find another in the Library), M, S, a record arm and a meter.
- **+ Track** adds a track and opens the Library to pick its instrument.
- **A row's menu:** rename, duplicate, colour, delete.
- **Reordering:** drag rows. The engine moves sounding notes with their tracks, as it already does when a track is deleted.

### 2.6 Arrange

- A lane per track shows that track's notes, drawn small in its colour, under a ruler with the loop, the end marker and the playhead.
- **Editing sections:**
  - drag across lanes to select a time range, snapped to bars, on the tracks it covers;
  - then Cut, Copy, Paste, Duplicate (which places the copy right after the range) or Delete;
  - Insert bars and Delete bars shift everything after them.
- **Navigating:** click a lane to select its track; double-click to open that point in Piano roll. Zoom and scroll work as in the piano roll.

### 2.7 Piano roll

- **Tools:** select (box-select, with Shift to add), draw (click to add, drag to set the length) and erase. Ctrl-drag copies; Alt still ignores the snap while dragging, as in the POC.
- **Many notes at once:** selected notes move, resize, transpose, quantize to the snap and change velocity together.
- **Velocity lane** below the notes: one bar per note. Drag a bar, or draw a line across several.
- **Ghost notes:** other tracks' notes, drawn faintly so harmonies line up (on or off).
- **Scale helper:**
  - pick a key and scale: major, minor, the church modes, pentatonic or blues;
  - rows outside the scale are shaded;
  - optionally, new and moved notes snap to the scale.
- **Triplet grid:** grid lines follow a triplet snap.

### 2.8 Loop points and song length

- **The loop:**
  - drag either edge on any ruler on its own, drag inside the loop to move it, or drag on an empty stretch of ruler to draw a new one;
  - right-click the ruler for Set loop start and Set loop end;
  - type into the transport fields;
  - Ctrl+[ and Ctrl+] set the start and end at the playhead.
- **The song length:** an end marker on the rulers, dragged or typed in bars.
  - Playback stops there unless looping, and export renders up to it plus the tails.
  - Timelines scroll a little past the end.
  - A note added or moved past the end moves the marker to the end of that note's bar.

### 2.9 Sound

- **Header:** the instrument's name and category, Open… and Save as… for instrument files, and Pick from Library.
- **Zone map:** the keyboard runs across and velocity runs up; each zone is a block.
  - Click a zone to edit it.
  - Split a zone at a key or at a velocity, merge neighbours, and drag a zone's edges. Where two velocity layers overlap, they crossfade.
  - Set a zone's root key, fixed pitch (for drums) and choke group.
  - Instruments made by hand start with one zone.
- **The selected zone**, in sections that fold away:
  - *Waves:* the keyframe strip with thumbnails, and the morph envelope. The editor shows either a curve (drawn) or harmonic bars (a spectrum); a keyframe converts either way.
  - *Partials:* overtones with their own frequency ratio, level and decay time (or two: a knee and a second decay), and a beat (a second sine just above, with its own level, decay and phase), drawn as bars over the harmonic grid.
  - *Noise:* up to eight filter bands (gains up to 16, each with a level envelope of its own if it needs one), the level envelope, and whether the amp scales it (Follows amp) or it plays at its own level.
  - *Envelopes:* amp and pitch.
- **Curve editors** (waves and envelopes) zoom and scroll as the piano roll does: Ctrl+wheel zooms around the pointer, and the wheel and Shift+wheel scroll. Fit shows the whole curve again. Analysed curves have up to about 230 points a cycle, too dense to edit without zooming.
- **The whole instrument:**
  - tone filter: type, cutoff, resonance, key tracking, velocity amount and envelope;
  - voice: unison 1–3, detune, stereo spread, key-to-pan width, velocity curve, per-hit variation, legato with its glide, and attack;
  - gain.
- **Audition:** a key strip at the bottom plays the zone being edited.

### 2.10 Mixer

- **A strip per track:**
  - name and colour;
  - EQ, with a small response curve, and compressor, with a gain-reduction meter; each can be bypassed;
  - sends to Reverb and Delay;
  - pan, and a fader (−60 to +12 dB) with meter;
  - M and S.
- **Return strips:**
  - Reverb: size, decay, damping, pre-delay and width;
  - Delay: time (in note values or ms), feedback, high cut and ping-pong.
- **Master strip:** EQ, compressor, limiter ceiling, fader, and a meter that shows the limiter's gain reduction.

### 2.11 Library

- **Categories:** Keys, Strings, Woodwinds, Guitars, Drums, Classic synth (the nine POC presets), and My instruments (the ones you saved).
  - *Settled in T7.7:* My instruments are the instrument files in a `My instruments` folder of the app's data folder, where Sound's Open… and Save as… start. Saving a sound is then all it takes to add it, with no second "save to Library" command, and the files stay ordinary instrument files you can copy or share. An instrument made by hand, or a file naming no category, has the category Mine; the Sound header's category chip changes it.
  - *Settled in T7.7:* the Library's embedded instruments are listed in one registry (`library::EMBEDDED`, a line each); the Presets menu is gone, Pick from Library taking its place.
- **Finding:** search by name; star favourites, kept with the settings.
- **Trying:** click to hear a short phrase suited to the instrument, played through the audition voices from a preview slot beside the 16 track slots. *Settled in T7.7:* the engine plays the phrase itself (`Command::Preview`), so its notes keep time whatever the frame rate; the instrument is baked on the UI thread, as an edit is.
- **Using:** double-click an instrument, or drag it onto a track (its row in the track list, its lane in Arrange or its Mixer strip). As in the POC, the track gets its own copy, as one undo step. *Settled in T7.7:* a Use button beside the instrument tried last does the same for the selected track, so using one needs no mouse.

### 2.12 Start screen and guided tours

- **Start screen**, on launch and from the File menu:
  - New song, with tempo, time signature and length;
  - templates: Empty, Piano solo, Classical trio (piano, violin, flute), Folk band (flute, guitar, bass, drums), Band (piano, guitar, bass, drums);
  - the demo songs, recent projects and the tours.
  - *Settled in T8.1:* the templates' tracks take the Library's recorded Grand piano, Violin, Flute, Acoustic guitar and Drums, and Classic synth's Bass, each track named for its part, with its gain and reverb send set. A template opens as a new, untitled song, and a demo song as a new song under its own name (T8.5), with no file of its own, so Save asks where; the demo songs are built into the app.
  - *Settled in T8.4:* the demo songs are Canon in D, The Lantern Road and a band demo, saved by the app (version 2, gzipped) and built in. Each track has its own copy of a Library instrument, as Use instrument gives. The recorded instruments take the parts they can play: the Canon's violin, flute and continuo (Grand piano), the Lantern Road's flute and fiddle (Violin), and its frame drum, tambourine and tabor on the recorded Drums (low tom 45, closed hi-hat 42, snare 38). There is no recorded organ or bass, so the organ, the drone and the basses keep Classic synth's Organ and Bass; no part needed transposing. The band demo (100 BPM, A minor, 25 bars) has the Grand piano, Acoustic guitar, Classic synth Bass and Drums. Every track sends to the shared reverb except the band's bass; the Canon's and the Lantern Road's basses send little, and the drone less, as a held tone fills the reverb. The balance is measured, not heard: each re-voiced track is as loud against the others as its POC track was (LUFS, its reverb included), and each song is about −20 LUFS, as loud as the band demo can be with 3 dB of headroom under the clipper.
- **Guided tours** run on top of the real app.
  - The window is dimmed except one control, and a card says what to do.
  - A step completes when the app sees it done: a note exists, the loop is on, a file was exported.
  - Cards have Back, Skip and Exit. A tour switches tabs when a step needs another one.
  - Tours: *First notes* (play keys, write three notes, play them), *Shape a sound*, *Build a song* (tracks, instruments, duplicating a section in Arrange), *Mix and export*, and *Play in from a MIDI keyboard*.
  - Each step is data: its target (an action, or a named spot in the UI), its text and its completion check. Widgets that tours point at report their position each frame under a stable name.
  - *Settled in T8.2:* each tour runs on its own new song, replacing the open one as New does and asking first about unsaved changes: an empty, untitled song with one Init track, or for *Mix and export* a copy of the demo song Canon in D. Cancelling the question gives the tour up. A tour always starts at its first step; the progress kept, and shown on the start screen and in the Help menu, is the most steps passed in each tour, done or skipped. *Settled in T8.5:* a step whose control is scrolled out of sight, as Sound's are in a short pane, scrolls it into view.
- **Empty states:** an empty piano roll says "Click to add a note, or press 2 for the draw tool"; an empty song suggests a template.
  - *Settled in T8.3:* a hint sits centred in the empty area, in the muted colour, and takes no clicks, so clicking an empty piano roll still adds a note. An empty song is one with no notes in any track; Arrange says so and has a Start screen button, below the lanes where there is room (T8.5). Sound's Partials and Noise plots say how to add one while switched off, and the Library says how to star an instrument when Favourites lists none. The Mixer, the track list and the zone map are never empty, so they have none.

### 2.13 Safety

- **Undo and redo** cover every project edit: notes, tracks, instruments, mix, effects, tempo, time signature, loop and length.
  - Selection, zoom, scroll and playback are not undoable.
  - A whole drag or slider move is one step.
  - Edit → Undo names the step, for example "Undo Move 4 notes".
  - The history keeps 200 steps.
- **Unsaved changes:** New, Open, opening a template and quitting ask Save, Don't save or Cancel.
- **Autosave:** every 60 s while there are unsaved changes, to the app's data folder. After a crash, the start screen offers the recovered copy. *Settled in T8.1:* each run keeps its copy in a folder of its own, locked while the run has a copy there, so two runs at once never write, offer or delete each other's copy, and the start screen offers every copy left over.

### 2.14 Settings

- **Audio:** output device, buffer size and sample rate, from what the device offers. Changing the device restarts the audio stream and sends the instruments again. They are re-baked only for a rate above 96 kHz (§4.2). A chosen device that is missing gives way to the default one, with a notice.
- **MIDI:** the input device, and the computer-keyboard piano on or off.
- **Look:** theme, accent colour (Blue, Violet, Pink, Orange or Green), UI scale and Reduce motion.

## 3. Model and files

### 3.1 Project

```rust
pub struct Project {
    bpm: f64,                         // 20–300
    time_signature: TimeSignature,
    length: u32,                      // ticks, a whole number of bars, at least 1
    loop_range: Option<(u32, u32)>,
    scale: Option<Scale>,             // the piano roll's scale helper
    master: MasterBus,                // gain, EQ, compressor, limiter
    returns: [ReturnBus; 2],          // reverb, delay
    tracks: Vec<Track>,               // 1..=16
}
pub struct TimeSignature { pub beats: u8, pub unit: u8 } // 1..=16 beats of 2, 4, 8 or 16
pub struct Track {
    pub name: String,
    pub colour: u8,                   // index into the track palette
    pub instrument: Arc<Instrument>,  // copy-on-write
    notes: Arc<Vec<Note>>,            // copy-on-write; sorted as in POC §7
    pub gain_db: f32, pub pan: f32, pub mute: bool, pub solo: bool,
    pub eq: Eq, pub compressor: Compressor,
    pub sends_db: [f32; 2],           // to the reverb and delay returns
}
```

- A bar is `beats × 4 × PPQ / unit` ticks. Bar numbers, the grid, snapping, the default loop and the end marker follow it.
- The length grows to the end of the bar of any note placed past it.

### 3.2 Instrument

```rust
pub struct Instrument {
    pub name: String,
    pub category: Category,           // Keys, Strings, Woodwinds, Guitars, Drums, Synth, Mine
    zones: Vec<Zone>,                 // 1..=128; no overlaps, except velocity crossfades
    pub filter: Option<ToneFilter>,
    pub voice: VoiceSettings,
    pub gain: f32,
}
pub struct Zone {
    pub keys: (u8, u8),               // inclusive
    pub velocities: (f32, f32),       // inclusive; neighbours may overlap to crossfade
    pub root: u8,                     // the key the zone was measured at
    pub fixed_pitch: bool,            // drums: every key in the range plays at `root`
    pub choke: Option<u8>,            // a new note in the group fades the others
    pub sound: Sound,
}
pub struct Sound {                    // the POC instrument's body, per zone
    waves: Vec<Wave>,                 // 1..=16 keyframes (8 until #162)
    pub morph: Envelope, pub amp: Envelope, pub pitch: Envelope,
    pub tone_gain: f32,
    pub tone_level: Option<Envelope>, // the keyframes' own level under the amp (#162)
    pub partials: Option<Partials>,
    pub noise: Option<NoiseLayer>,
    pub boost: f32,                   // 1..=4, the whole sound above its amp (#162)
    pub fine_tables: bool,            // a table per count of harmonics under 32 (#162)
}
pub enum Wave { Curve(Curve), Harmonics(Harmonics) }
pub struct Harmonics { amps: Vec<f32>, phases: Vec<f32> }     // 1..=512 harmonics
pub struct Partials { pub level: Envelope, partials: Vec<Partial> } // 1..=64
pub struct Partial { pub ratio: f32, pub gain: f32, pub attack: f32, pub decay: f32, // decay: s to −60 dB
    pub knee: Option<f32>, pub decay2: Option<f32>,  // optional second stage: from knee dB below the peak, s to −60 dB
    pub beat: Option<Beat> }                         // optional second sine just above
pub struct Beat { pub hz: f32, pub depth: f32, pub decay: f32, pub phase: f32 } // Hz above (at most 50), 0..=1 of the gain, s to −60 dB, degrees ahead
pub struct NoiseLayer { pub level: Envelope, bands: Vec<NoiseBand>, pub follows_amp: bool } // 1..=8 bands (3 until #162)
pub struct NoiseBand { pub filter: NoiseFilter, pub gain: f32, pub level: Option<Envelope> } // gain 0..=16; level: the band's own
pub struct ToneFilter {
    pub mode: FilterMode, pub cutoff_hz: f32, pub resonance: f32,
    pub key_track: f32,               // 0 fixed .. 1 follows the note
    pub velocity_octaves: f32,        // cutoff shift at full velocity
    pub envelope: Option<(Envelope, f32)>, // and its depth in octaves
}
pub struct VoiceSettings {
    pub unison: u8, pub detune_cents: f32, pub spread: f32,
    pub key_pan: f32,                 // lowest key left, highest right, scaled
    pub velocity_curve: f32,          // exponent from velocity to level
    pub variation: f32,               // per-hit randomness
    pub legato: bool, pub glide: f32, // one note at a time; joined notes slide to their pitch
    pub attack: f32,                  // the onset's time at full velocity; 0 as recorded
}
```

Each voice now computes:

```
out(t) = curve(velocity) · gain · amp(t) · ( filter( tone_gain · osc(phase, morph(t)) + partials_level(t) · partials(t) ) + noise_level(t) · Σᵢ bandᵢ(noiseᵢ) )
```

The tone filter shapes the keyframes and partials; the noise has its own bands and is not filtered again. Each band filters its own noise source, so the bands' powers add, as analysis fits them ([analysis spike](analysis-spike.md), finding 5).

Noise may instead play at its own level (`follows_amp` off, M8): it is added after the amp, `curve(velocity) · gain · noise_level(t) · Σᵢ bandᵢ(noiseᵢ)`, so a pick's, bow's or hammer's noise can be louder against the tone at the attack than the amp allows. Files leave `follows_amp` out when it is on, as every noise was before.

- **Spectral keyframes:**
  - A `Harmonics` keyframe bakes directly by inverse FFT, with no curve fitting, and its harmonic bars can be edited.
  - Analysis writes keyframes whose harmonics share one set of phases. Morphing between them then moves each harmonic's level smoothly, which is a spectral morph for harmonic sounds.
  - A curve converts to harmonics with the FFT the bake already does, keeping harmonics 1–512.
  - Harmonics convert to a curve by sampling the wave and fitting vertices (Ramer–Douglas–Peucker simplification, then bezier fitting), with the fewest points that keep the spectrum within 0.5 dB.
  - The morph stays a linear blend of the two keyframes' tables, so the POC's sounds play as before and the morph costs nothing more. A fast-darkening release gets its keyframes densely instead: where the budget allows, neighbouring keyframes differ by at most 12 dB in any overtone within 40 dB of the strongest, which keeps the linear morph within about 2 dB of a morph in dB ([analysis spike](analysis-spike.md), finding 8).
- **Partials** cover what a repeating wave can't: overtones at non-integer ratios (stretched piano strings, drum modes) and overtones that each decay at their own speed. `ratio` is relative to the note's frequency, or to the root key's for fixed-pitch zones. Since M8 (#138) a partial may fall in two stages: after `knee` dB it falls 60 dB every `decay2` seconds, as a piano string's prompt sound gives way to its aftersound. Both are given or neither; a partial without them plays and saves as before. Since #162 a partial may beat: `beat` is a second sine `hz` above it, at `depth` times its level, starting `phase` degrees ahead and falling 60 dB every `decay` seconds of its own, as a piano's unison strings and a guitar string's two ways of swinging beat; a sound has up to 64 partials (was 32).
- **Velocity crossfade:** zones never overlap, except that velocity layers over the same keys may overlap in velocity, as long as neither starts softer and ends louder than the other (that would crossfade into the inner layer and jump back out). A note in the overlap blends the two by its place in it, so a voice plays at most two zones.
- **Choke groups** let a closed hi-hat cut off an open one.
- **Per-hit variation** shifts each note's level, pitch and brightness by small random amounts: up to ±2 dB, ±10 cents and ±0.5 octave of tone filter cutoff, times `variation`. It is seeded by the note's sequence number, like the noise, so renders stay deterministic and repeated drum hits don't sound mechanical.

### 3.3 Copy-on-write and undo

- **Cheap snapshots:** tracks keep their instrument and notes in `Arc`s, and an edit clones only what it changes (`Arc::make_mut`). A snapshot of the project costs a few pointers per track, so undo keeps whole snapshots: before each edit, the current project goes on the undo stack.
- **Unsaved marker:** it still compares the project with its saved snapshot, and the comparison short-cuts on shared pointers.
- **After undo or redo,** the app compares old and new snapshots by pointer, and re-sends only the tracks, instruments and song that changed.

### 3.4 Files and upgrades

- **Projects** stay `.synth.json`.
  - New files carry `"format": "audio-synth/project"` and `"version": 2`; the POC's `"audio-synth-poc/project"` is still read.
  - A version 1 file is upgraded when opened:
    - 4/4 time;
    - the length runs to the end of the bar with the last note, and at least 4 bars;
    - effects off: flat EQ, compressor bypassed, sends silent;
    - colours given out in turn;
    - each instrument becomes one zone covering every key and velocity, with its curves unchanged and its noise filter as a single band.
  - Saving always writes version 2. Its fields arrive task by task (T4.5 has the time signature, length, scale, colours and zones), each later one with a default, so files saved along the way keep opening: a noise layer saved with one filter opens as one band (T6.5).
- **Instrument files** carry `"format": "audio-synth/instrument"` and `"version": 2`. POC preset files, which have no format field, open as version 1 and are upgraded the same way.
  - *Settled in T3.3 (#141):* songs and instrument files saved by the app are compact JSON on one line, gzipped, keeping their names (`.synth.json` for songs). Opening reads a file as gzip when it starts with gzip's two bytes (`1f 8b`), and as plain JSON otherwise, so indented files from before, compact plain files and gzipped files all open. The built-in files in `library/` and `presets/`, and the effects tour in `examples/`, stay plain JSON; the demo songs are saved by the app since T8.4. A song still holds its own copy of each track's instrument, not a reference to the Library's, so it never changes when that instrument is rebuilt and opens on any copy of the app.
- **Numbers:**
  - Saving writes every number exactly, as in the POC, so a saved file opens equal.
  - Analysis rounds what it writes to 6 significant digits. That keeps library files small, and such numbers still read back and save unchanged.
- **The library:** analysed instruments live in `library/` as instrument files and are embedded in the app, within a 25 MB budget for all of them.
- **Settings and autosaves** live in eframe's storage folder (`~/.local/share/<app id>/` on Linux).

## 4. Engine

### 4.1 Voices

- **Choosing zones:** at note-on, a 128-entry table baked from the zone map lists each key's zones by velocity, and the velocity picks one zone, or two to crossfade.
- **A voice:**
  1. renders its zones' tone (keyframes and partials) and applies the tone filter;
  2. adds the noise bands, scaled by the amp with the tone, or after the amp where the noise plays at its own level; such a voice ends once both its amp and its noise level have;
  3. places the result in stereo. Unison copies only the keyframe oscillator, up to three copies: two detuned by ±detune/2, three by −detune, 0 and +detune, spread across the stereo field by ±spread around the voice; partials and noise play once. At detune 0 a note plays one copy, since copies tuned alike would only cancel or add level. Key-to-pan places the whole voice. Placement keeps the power constant and adds a centred voice to both sides at unity, as before.
- *Settled in T6.5 (#146):* legato is per instrument, in its voice settings (saved with it, and so in songs; left out of files while off), so the Library's violin and flute bring it along. With it on, the instrument plays one note at a time, and a note that touches the last one (starting on the tick it ends, as the Piano roll writes a melody) or overlaps it carries the voice on with no new attack and no release, gliding to its pitch over the glide (0.05 s by default, 0 for an instant change); a note in another zone crossfades from the old zone into the new one's sustain using the voice's two zones. Notes after a gap start afresh, and everything renders as before with legato off. The computer keyboard and MIDI keyboards follow the same rule, and letting go of the newer of two held keys goes back to the older. Beside it, an attack setting plays each zone's onset (to within 3 dB of its held level) in the attack time at full velocity, up to five times as long at the softest, never slower than recorded, every envelope of the zone sped up with it; the Library's flute and violin take legato and an attack of 0.05 s, as their recorded onsets (0.23 s and 0.6 s to half level) dragged behind quick melodies.
  - A note on the key already playing starts afresh, and the note before lets go, so a repeated note is heard.
- **Partials** run as recursive oscillators: each is a rotating complex phasor (four multiplies and two adds a sample, renormalised each block) with its own exponential decay, or two. Each partial's level is worked out once a block; the second stage costs a compare there. A beating partial's level is complex (its own plus its beat's phasor, worked out once a block), which costs two multiplies more a sample, and only zones with a beat pay it. Partials more than 90 dB below the voice's loudest are skipped.
  - The worst case for one piano track, 32 voices each crossfading two zones of 64 partials, is about 197 million oscillator steps a second.
  - The oscillators are laid out so the compiler vectorises them, and T6.8's benchmarks hold the budget.
- **Polyphony:** 32 voices per track (16 in the POC), 16 for auditions and 8 fade-out tails.
- **Sustain pedal:** while the pedal is down, note-offs from a MIDI keyboard wait until it lifts. Recording turns pedal-held notes into longer notes, so songs never store the pedal.
- **Choke:** a note-on in a choke group fades the same track's voices in that group over 5 ms.
- **Fixed-pitch zones** play at their root key's frequency, whichever key starts them.

### 4.2 Baking

- **Zone-aware tables:**
  - A zone keeps only the band-limited levels its keys can reach, at sample rates up to 96 kHz. The levels come from its key range, widened by its pitch envelope's range.
  - Those rates cover the 48 kHz export and nearly every device. A device running faster makes the app re-bake for its rate.
  - Each level's table is only as long as its harmonics need: at least 64 samples per cycle of its top harmonic, at most 2048. That keeps a shortened table's render within −60 dB of the full table's (the residual's RMS against the full render's peak). The 32 first planned measured −56.8 dB (peak −46.4 dB); 64 measures −68.9 dB (peak −58.4 dB), and 128 would measure −81.0 dB (peak −70.4 dB). The worst peak at 64 comes from a wave whose energy sits at its level's top harmonic, such as a lone sine at level 9, in a 64-sample table.
  - A middle-range zone (B3–C♯4) then needs 32.0 KB a keyframe, 39 % of the 82 KB a POC keyframe takes, and a treble zone around C7 7.4 KB, 9 %.
- **Background baking:** loading a project or a library instrument bakes on a worker thread, and the track keeps its previous sound until the bake arrives. Editing a keyframe still bakes just that keyframe at once (about 1 ms), so drags stay live.
- **Shared cache:** baked keyframes are cached by their content and the levels kept, so the same wave in zones of one range, or on several tracks, is baked and stored once.
- **Budget:** 64 MB of tables for a 16-track project of library instruments; a full piano bakes in under 1 s in a release build.

### 4.3 Mixing and effects

```mermaid
flowchart LR
  V[Voices] --> T[Track EQ and compressor]
  T --> F[Gain, pan, mute and solo]
  F --> M[Master sum]
  F -->|send A| R[Reverb return]
  F -->|send B| D[Delay return]
  R --> M
  D --> M
  M --> X[Master EQ, compressor and gain]
  X --> L[Limiter]
  L --> C[Soft clipper]
  C --> O((Device or WAV))
```

- **Stereo tracks:** tracks are stereo from the voices on. Pan on a stereo track is a constant-power balance that gives the POC's result for a centred voice.
- **EQ:** low cut (12 dB/octave), low shelf, one peak and high shelf. It is built from TPT state-variable filters, like the POC's noise filter, so settings glide without clicks.
- **Compressor:** a peak detector with attack and release, plus threshold, ratio (1:1 to 20:1), soft knee and make-up gain. Its gain reduction reaches the meters through atomics.
- **Reverb:** an 8-line feedback delay network with damping in the loop, plus pre-delay, size, decay time and width.
- **Delay:** stereo, with feedback, a high cut in the feedback path, ping-pong, and a time in note values (following the tempo) or ms.
- **Limiter:** a look-ahead peak limiter (2 ms) with its ceiling at −1 dBFS by default. It sits before the POC's soft clipper, which stays as the last safety. Export makes up for the look-ahead's delay, so files still start on the beat.
- **Sends:** post-fader, from −60 dB (off) to +12 dB, each return with its own level.
- **Smoothing:** every gain, pan, send and effect setting glides to a new value over 20 ms, so slider drags never click. Gains and pans have glided since T6.1; in the POC, mix changes stepped once per buffer.
- **Denormals:** feedback paths flush values below 1e-20 to zero, so reverb and delay tails can't hit the CPU's slow path for tiny numbers. Voices do the same: their filters' states, and partials, which count as silent below it. Our crates forbid `unsafe`, which rules out switching the CPU to flush-to-zero directly.
- **Memory:** all effect memory, including delay lines of up to 2 s at 192 kHz, is allocated when the engine is built, so the audio thread still never allocates.

### 4.4 Time

- **Bars:** they come from the time signature (§3.1). The metronome clicks every beat and accents the first.
- **Song end:** playback stops at the end of the song unless looping. A compiled song carries that end, and the beat and bar lengths the metronome follows.
- **Count-in:** recording with count-in plays one bar of clicks before the playhead starts.

### 4.5 MIDI input and recording

- **MIDI keyboards** (`midir`, through ALSA) feed a second lock-free queue straight into the engine: note on and off with velocity, and the sustain pedal. Playing therefore doesn't wait for a UI frame.
  - These notes play on the track set by `MidiTarget`: the armed track while recording, and the selected track otherwise.
  - The UI gets a copy of each event to light the keys.
- **Recording:**
  - The engine stamps each played note with the samples it started and ended at, and returns it through a third queue.
  - When recording stops, the UI turns these into notes on the armed track, optionally quantised to the snap, as one undo step.
  - Record arms the selected track if none is armed. The arm belongs to the window, so it is neither saved nor undone. While recording, the arm and its track stay, and Undo, Redo, the tempo and the audio output wait, so nothing can lose the take's notes or move them.
  - The computer keyboard and the key strip record the same way.
- **MIDI files** (`midly`):
  - Import maps each channel of each MIDI track to a track, up to 16, and lists any it had to leave out. Channel 10 becomes the drum kit (until M7, the built-in kick, snare and hi-hat, a track for each that plays); other channels get the nearest library instrument for their General MIDI program. A part whose instrument name is a library instrument's gets that one, so exported songs come back with their instruments. The first tempo and time signature are used.
  - Export writes notes, tempo and time signature, each track's name and its instrument's, with drums on channel 10.

### 4.6 Messages

Changes to the POC's commands (design §8):

```rust
SetStrip { track: usize, strip: Strip },    // replaces SetTrackMix: gains, pan, sends, EQ, compressor
SetReturn { bus: usize, params: ReturnParams },
SetMaster { params: MasterParams },         // replaces SetMasterGain
MoveTrack { from: usize, to: usize, song: Arc<CompiledSong> }, // reorder, like RemoveTrack
MidiTarget(usize),                          // the track that MIDI keyboard notes play on
Metronome(bool),
Record { count_in: bool },
```

`Strip`, `ReturnParams` and `MasterParams` are small `Copy` values. The UI precomputes filter coefficients, so the audio thread does no trigonometry.

### 4.7 Real-time and performance

- **Thread priority:** on Linux the app plays through cpal's native PipeWire host wherever PipeWire runs, so the engine's callback runs in a real-time thread, and through ALSA otherwise; cpal's `realtime-dbus` feature asks RtKit for the priority (design §8, §14).
- **Benchmarks** (`cargo bench`, release builds), each with a budget per 512-frame buffer:
  - 32 piano voices, each crossfading two zones of 64 beating partials, with unison at 3 and the pedal down;
  - 16 tracks with every effect on;
  - the re-voiced demo songs.
- **Target:** the worst buffer uses under 50 % of its time on the development machine.

## 5. Instruments from recordings

### 5.1 Pipeline

```mermaid
flowchart LR
  A[Recording of one note] --> B[Track pitch over time]
  B --> C[Measure each overtone over time]
  C --> D[Separate tone from noise]
  D --> E[Fit keyframes, envelopes, noise, partials]
  E --> F[Render the same note]
  F --> G{Close to the recording?}
  G -- no --> E
  G -- yes --> H[Save as a key and velocity zone]
```

### 5.2 Steps

1. **Read** AIFF and WAV files (`symphonia`) at their own sample rate, and mix to mono for measuring. Stereo width is not fitted (T7.1): the engine's only stereo settings are per instrument (key-to-pan and unison spread), so each manifest sets them in its `voice` settings.
2. **Cut** recordings of chromatic runs into single notes by onset detection; the Iowa guitar and older Iowa files hold several notes each. Each note is named from the file name and its detected pitch. Settled in T7.1: a note starts at a quiet gap, where the pitch moves to another key and stays there 0.15 s (a slurred run), or where the level rises 9 dB within 40 ms (a note tongued or bowed again). A file named for one key is one note, kept only if it sounds at that key. Settled in T7.2: a run whose quiet gaps part exactly as many notes as its keys is one note per key in turn, so a note played a quarter-tone sharp keeps its key.
3. **Pitch:** f0 for every 10 ms frame (YIN, refined from the overtones), the vibrato's rate and depth, and the pitch envelope.
   - A wobble counts as vibrato from ±5 cents; shallower ones are too irregular to have a rate.
   - The pitch envelope follows the measured pitch while the note is within 30 dB of its peak, median-filtered over 50 ms (30 ms since T7.3). In quieter frames the readings scatter by tens of cents, so it holds the last pitch there (analysis spike, findings 6 and 7). Settled in T7.2: a reading more than 300 cents from the note's pitch (a squeak, the note cracking to an overtone) counts as no pitch, so the frame is measured at the note's own pitch.
   - Changed in T7.3: the median filter spans 30 ms, which still drops a single-frame misreading: over 50 ms it took a fifth off a 10 Hz vibrato's depth (the Iowa violin's ff G6 played 23 % shallow, past the 20 % target). And the overtones the pitch is refined from are read through frames of 8 periods but at least 20 ms (two hops): from about E5 up 8 periods are shorter (3 ms at E7), and their peaks scattered in a soft note's bow noise by tens of cents from frame to frame, which the pitch envelope copied as a vibrato the player didn't play (the violin's pp E6 an 8 Hz one, pp E7 5 cents flat).
   - Settled in T7.2: a *tuned* instrument (manifest `tune`) plays in tune, as sample libraries do: each zone's pitch envelope is shifted so its sustain's median pitch sits on its root key, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. Otherwise the player's intonation is copied (the Iowa flute's upper register is up to 46 cents sharp at ff, which beats in layer crossfades).
4. **Overtones:** a short-time spectrum per frame. Each overtone's peak is tracked near its expected frequency and refined by interpolation. For strings, the stretch coefficient B is fitted from fₙ = n·f₀·√(1 + B·n²). Settled in T7.1: every note's stretch is fitted, from its 12 loudest frames, by least squares on (fₙ / n)² against n², starting from 4 overtones and doubling them each round so the higher ones are searched where the last fit puts them; a stretch that moves no overtone by 1 cent counts as none. Unpitched notes (drums) are measured at their modes instead: the strongest spectral peaks just after the strike, each tracked over time. Settled in T7.3: a frame spans 8 periods but at least 20 ms, since 8 periods of a high note (3 ms at E7) read its pitch through the bow noise only to tens of cents.
5. **Noise:** the noise is measured in the middle of each gap between overtones, through a window 16 periods long (for unpitched notes, in third-octave bands clear of the modes). Its spectral shape is fitted to up to three bands, and its level over time to the noise envelope. Settled in T7.2, for pitched notes: under each overtone the noise is taken as the gaps' either side, halfway in dB, so no band peaks hidden under an overtone; the bands' gains are held low enough (gain and level both stop at 1) for the level to reach the noise of 90 % of the sustain's frames, the loudest few stopping short; and where the breath before a note's tone is louder than tone and noise can play, the amp is raised there to its level. Settled in T7.3: the share of frames reached is chosen per note (50–100 %), and the bands are fitted both point by point and with each octave weighing the same, as the measure compares them, keeping whichever plays the note's noise closest by octave; a bowed note's noise under its fundamental, alone in its octave, is 10–17 dB louder than in the gaps above. Changed in #162: up to eight bands, the fewest that come within 0.1 dB of the best, with gains up to 16 (+24 dB), so a pick's or bow's noise louder than its tone plays at its level; a drum's bands may each have a level of their own, so its noise darkens as it rings.
6. **Fit:**
   - *Harmonic sounds:* up to 8 keyframes, as `Harmonics` with shared phases, and the morph envelope through them. For sustained notes, 3–4 meet the overtone target (analysis spike). Changed in T7.2: the keyframes are the set whose linear morph, blended as the engine scales each keyframe (its wave peaking at 1), follows the note best (found exactly, by dynamic programming), which also keeps a fast-darkening release densely keyed; each keyframe's spectrum is then set, overtone by overtone, where the frames it is morphed into come closest in dB, rather than copied from one frame (a vibrato's shimmer sways around any one frame, and the linear blend lifts weaker overtones).
   - *Stretched or inharmonic sounds:* the strongest overtones become `Partials` (ratio, level, attack, decay, and a knee and second decay where two stages fit better), and the rest go into keyframes. Settled in T7.1: overtones 5 cents or more off their harmonic places make a note stretched. A partial can only rise once and decay, so each is fitted against the one dying away slowest, and the partials' level envelope follows that one's share of the note. Changed in M8 (#138): each partial's fall is fitted as one straight line in dB or two meeting at a knee, and keeps two only where they come closer by 0.2 dB RMS; a drum's modes likewise. Since #162 a partial or a drum's mode may also beat, where that comes closer by 0.2 dB too (design §4).
   - *Envelopes:* the measured loudness and pitch, simplified to a few points (Ramer–Douglas–Peucker). Changed in T7.1: the points are joined by straight segments, not smoothed with beziers, and a point is dropped only if the line the engine draws stays within 0.5 dB of every level it skips (1 cent for pitch). The error is then measured on exactly what plays; the spike thinned levels in dB, and the engine's straight lines in plain amplitude then bulged above fast falls (M4 review).
   - *Sustain and release:* each envelope loops over the steady part of the note, over whole vibrato cycles so the pitch and the spectrum join up. Note-off fades the note from its level at the loop's end to silence over the manifest's `release`, steadily in dB; the pitch and morph hold their values at the loop's end (changed in T7.2 and T7.3's rework, 2026-12-01: until then the recorded release after the loop followed note-off, which is the player bowing or blowing on and then the next note's start in a scale run, or the room, and played as a plateau and a sharp cut). A note then lasts as long as its key, and a short press plays the attack and goes straight to the release. (The spike's instruments played their whole recording whatever the key did.) Settled in T7.1:
     - the steady part is within 6 dB of the peak; the loop ends where it ends, where the player let go, and spans as many whole vibrato cycles as fit in 1.2 s (0.5 s without vibrato), its ends moved to where pitch, slope, level and spectrum match best;
     - over the loop's last vibrato cycle each envelope is ramped to its value at the loop's start (changed in T7.2: levels by a ramp in dB, the pitch by a smooth step that also matches the start's slope; changed in T7.3: the slope, taken over a frame either side of each end, is matched over the last 4 frames only, since matched over the whole cycle it bent the cycle by up to 0.15 of the slopes' difference per frame, 9 cents for the violin's ff Bb5), so at the wrap it continues with the same value and slope and keeps its own rise and fall; fading into the values one loop earlier, as T7.1 did, flattened an irregular vibrato and put the level out of step by several dB; both ends are keyframes with one spectrum;
     - a note that dies away by itself (falling faster than 3 dB/s while held, or taking over 0.7 s to fall 20 dB once it leaves its steady part) rings instead: the whole decay while the key is down, a 0.15 s fade when it is let go. Unpitched notes play once, whatever the key does.
   - *Zones:* one per analysed note, covering the keys up to halfway to its neighbours. Velocity zones come from the pp, mf and ff (or `vl1`–`vl3`) recordings and crossfade. Settled in T7.1: with a zone spacing, roots fall every so many semitones from the lowest key recorded, each layer taking its recording nearest the root, and every layer shares the roots' keys, as the zone map requires; the outermost zones reach half the spacing beyond their roots; where a layer lacks a recording, its neighbours reach over its velocities. Changed in T7.5: each zone is fitted with its loudest point at full level, and then scaled so that, played at its layer's velocity through the velocity curve, it stands against the other zones of its layer as its recording does against theirs (Balance, §5.3); each layer plays a set step under the next louder one at the same velocity, on top of the velocity curve (its recordings' step, or 6 dB where they don't show the instrument's dynamics), and the top layer's median zone peaks at −10 dBFS at velocity 0.9, near the presets (Levels, §5.3). T7.1 left every zone at full level and the layers' loudness to the velocity curve alone, for Iowa's normalised 2012 notes, so a register or layer recorded 15 dB softer played as loud as the rest (the flute, guitar and drums use no normalised notes).
7. **Compare:** render each analysed note with our engine at the recording's key, velocity and sample rate, and measure it (§5.3).
   - A zone that misses its target is refitted with more keyframes or partials (settled in T7.1: 6 then 8 keyframes, twice the partials then 64 since #162, keeping the closest fit), each fit tried without beats and then with them; since #162 then 16 keyframes, and for a note high enough that the octave tables drop overtones below half the sample rate, fine tables.
   - If it still misses, the report shows which measure fails, pointing at the engine feature that is missing.
   - A sustain loop's join is measured on a render held through three wraps: it is seamless when no wrap changes the level, pitch, the pitch's turn or the overtones more than the loop does by itself from frame to frame (design §4).

### 5.3 Measures and targets

Measured over each note, or its first 3 s for long notes. A looping note is measured only up to its loop's end, where its render is let go: its release is a fade designed to the manifest's `release`, not fitted to the recording (since T7.2 and T7.3's rework, 2026-12-01). The targets for sustained instruments were set by the [analysis spike](analysis-spike.md) (T4.1). Decaying and inharmonic sounds get theirs the same way once partials exist (T6.4).

*Settled in #162:* a zone whose ceiling (its recording resynthesised outside the engine, design §4) misses a target too is held to the ceiling's value for that measure: no fit within the engine's model is known to come closer, so that is the target it can be held to. Its report marks the measure * and lists it, with the limit, under *Held to the ceiling*.

*Rebuilt with #162 (2026-12-03):* 257 of the 287 analysed zones meet every target, up from 180: the flute all 39, the violin 47 of 48, the guitar 41 of 44, the piano 107 of 126 and the drums 23 of 30 (2 of them held to their ceiling). The 30 others name their limits in their reports; design §4 lists them.
You accepted the 30 as the MVP's known limits at its sign-off; #172 keeps them for later.

| Measure | Target |
|---|---|
| Overtone levels: mean difference, frame by frame, over overtones within 40 dB of the strongest | ≤ 3 dB for sustained notes; for decaying pitched ones, below |
| Loudness over time: mean difference over frames within 40 dB of the peak | ≤ 1 dB |
| Pitch: the median over the recording's sustain, from the first frame both have a pitch (since T7.3; vibrato too) | within 2 cents |
| Vibrato, where the recording's wobble is at least ±5 cents | rate within 10 %, depth within 20 % |
| Noise band levels: mean difference by octave, over the bands where the recording's or the render's noise is within 30 dB of the recording's loudest (the recording's counted at that floor where it is under it), the recording's noise averaged over its sustain and the render's over the frames of its own that are also the recording's (since #162) | within 2 dB, with three bands (up to eight since #162); for decaying pitched notes, below |
| Balance: how much louder or quieter a zone plays against the median zone of its layer than its recording does against it, at its layer's velocity through the velocity curve | within ±1 dB (T7.5, below) |
| Levels: the top layer's median zone's peak at velocity 0.9 (−10 dBFS), and each layer's step under the next louder one at the same velocity, as played against as set | within ±1 dB (T7.5, below) |
| Listening | your approval, solo and in a mix |

A report for each instrument lists every zone's measures and flags the misses.

**Noise beyond the recording** (T7.1 rework, 2026-12-01). You agreed the targets on 2026-12-01; this changes which octaves the noise measure compares, not the targets. Until now the measure compared only the octaves where the recording's noise is within 30 dB of its loudest, so noise a render added where the recording has almost none went unseen, and the fit, judged the same way, was free to add it. The Steinway's mf B♭0 (A0 at velocity 0.6) played white noise above 350 Hz from two high-pass bands, rising every octave to 16 kHz, and still met its noise target (3.9 dB). Now every octave where the recording's or the render's noise is within 30 dB of the recording's loudest is compared, the recording's counted at that floor where it is under it, so added hiss is an error. The band fit counts it too: a point more than 40 dB under the spectrum's strongest, past its highest or below its lowest point within that and in the octaves the measure compares, counts as 40 dB under the strongest, and only where the bands play louder. Weak points between (a drum's third-octave band that its modes leave no bins of) stay free: counting them too cost the kit one more zone (the cymbal bell's fff F3, its noise 1.9 → 3.0 dB).

- mf B♭0, its first 0.6 s by octave (2, 4, 8 and 16 kHz), dB of the whole sound: the recording −37.3, −65.7, −70.0, −72.1; the render before −14.4, −11.7, −8.0, −7.3; now −30.4, −42.2, −53.1, −72.7 (its bands are three low-passes, at 374 Hz, 903 Hz and 1.4 kHz). Its noise measures 7.5 dB: the hammer's burst plays short, as on the other piano zones that miss.
- Without the hiss, the pitch tracker reads the render of mf B♭0 a fifth sharp where it has no noise, so its overtones now measure 11.0 dB (4.2 dB with the old bands): the hiss had hidden that.
- The hi-hats and cymbals keep their high noise: the open hi-hat, a closed one and the crash play the same by octave as before.
- Zones meeting every target, before and after: flute 31 and 31 of 39, drums 19 and 17 of 30 (v2 C3 at 2.0 dB and pp E♭3 at 2.1 now just miss the noise), guitar 21 and 22 of 44, violin 31 and 31 of 48, piano 37 and 40 of 126. Zones with a high-pass band: piano 16 → 6, guitar 21 → 16, violin 19 → 20, flute 31 and drums 15 as before.

**A loop's release** (T7.2 and T7.3's rework, 2026-12-01). Letting go of a looping note now fades it from its level at the loop's end over the manifest's `release` (the violin's 0.3 s, the flute's 0.2 s; yours to tune by ear), 60 dB steadily and then to silence, rather than playing the recording on past the loop. Notes held 0.6 s at velocity 0.6, dry, dB under the held level 10, 50, 100, 200, 300 and 500 ms after letting go (silent: under −140 dBFS):

| Note | Before | Now |
|---|---|---|
| Violin G3 | −2.2, −3.2, −3.9, −9.0, −13.2, −13.5 (rang 2.8 s) | −3.4, −11.6, −21.5, −42.0, silent, silent |
| Violin A4 | 0.0, −0.2, −0.2, −0.1, −0.7, −1.4 (cut at 880 ms) | +0.1, −7.8, −17.8, −37.8, −72.0, silent |
| Violin F♯6 | −1.0, −6.3, −20.6, −23.7, −28.2, silent | −1.8, −10.3, −20.5, −40.4, −74.4, silent |
| Flute C4 | −0.1, −0.1, −1.8, −4.2, −17.1, silent | +0.6, −11.6, −27.2, −67.9, silent, silent |
| Flute G4 | +2.1, −0.5, −3.0, −1.4, −8.5, silent | −1.5, −13.2, −28.8, −70.4, silent, silent |
| Flute A6 | −1.4, −3.3, −12.0, −42.9, silent, silent | −2.7, −14.3, −29.9, −71.1, silent, silent |

- Zones meeting every target, before and after: violin 31 and 31 of 48, flute 31 and 33 of 39 (pp D4 and mf D4 now meet: they missed over the recording's remainder after the loop, which the check no longer compares).
- At 0.6 s the violin's mf G3 is still in the near-silence (about −56 dB) before its scale-run note starts at 1.04 s, so its row fades from that; the lead-in itself is older than this change.

**Balance and levels** (set in T7.5; you agreed on 2026-12-01). Every other measure matches each note's overall level to its recording's before comparing, so a zone 10 dB too quiet, or a soft layer as loud as a loud one, met every target (T7.4's guitar had eight zones 10–65 dB too quiet this way, from a fitting bug).

- *Balance* takes each zone's level offset (the median over its measured frames, as the loudness measure takes it), less what its layer's velocity loses through the velocity curve, against the median zone of its layer (a kit's pieces each on their own). The target is ±1 dB, as for loudness over time. Fitted with each zone at full level, as before T7.5, the flute had 34 of 39 zones out (its low register too loud, by up to 14.6 dB at pp B3, its top too quiet, by up to 15.5 dB at ff B6), the guitar 38 of 43 (−17.9 dB at pp G4 to +15.3 dB at ff B♭3) and the drums 27 of 30 (−13.6 dB for the softest closed hi-hat to +13.7 dB for the snare's v7). The median, not the loudest, is the reference so one outlier doesn't shift every zone's figure.
- *Why within a layer.* T7.5 first balanced every zone against the instrument's median zone, across layers, and scaled every zone down from the one needing the most. That took the recordings' layer levels for the instrument's dynamics, which they are not in two of the five sets: VCSL's piano files are normalised (pp, mf and ff peak within 2 dB of each other), and the Iowa violin's ff notes come from a later session than its pp and mf runs (17.6 dB over mf, where the flute's ff is 4.0 dB over its mf). The instruments came out 10–50 dB quieter than the presets and unequal, and the piano didn't respond to velocity (table below).
- *Levels.* Each layer now plays under the next louder one, at the same velocity and on top of the velocity curve, by its recordings' step where they show the instrument's dynamics (`recorded_dynamics`: the flute, guitar and drums, less what the velocity curve already gives, never less than 0) or by the manifest's step (`layer_step_db`, 6 dB: the violin and piano), and the top layer's median zone peaks at −10 dBFS at velocity 0.9, near the presets (a kit's pieces each at their own level in the mix: kick and snare 0 dB, toms −2, crash −3, hi-hats and ride −6). The target: the top layer's peak and each layer's step as played within ±1 dB of what was set. Met by the violin, piano, guitar and drums; the flute's steps miss by 1.1 and 1.2 dB (mf 0.3 dB set, 1.4 played; pp 2.9 and 4.1), as each key's step differs and the median of the steps played isn't the median of those set.
- *Capped zones.* A zone too quiet at full amp for its level keeps its amp at 1, and the zone under it in the next softer layer plays no louder at the same velocity, so velocity still makes a note louder; each report lists them with their ceilings, and those more than 1 dB short miss their balance: the guitar's ff B♭3 (−3.8 dBFS, 4.1 dB short), 5 of the piano's (ff E2 at −10.0 dBFS, 3.9 dB short and out; mf D1, ff A♭3, ff B♭4 and ff B♭5 under 1 dB short), the flute 3 (ff A♭6, mf and ff B6) and the snare's v7 (0.1 dB short). The engine plays the keyframes at the amp times a fixed share, so the amp at 1 is their ceiling; a level envelope for the keyframes separate from the amp would let these zones reach their level (an engine change, for your decision). Meanwhile each zone with partials and keyframes takes whichever of three ways of carrying them in the amp misses least against its targets, the level it falls short of counted against the balance target (design §4): the guitar's top layer, its higher strings too quiet at amp 1 on the keyframes, peaked at −18.2 dBFS with 15 zones capped before, and the piano had 21 capped, its B♭0 38–42 dB short. The zones that took the partials to reach their level miss their overtones on 8 more guitar zones (3.2–5.8 dB) and their noise on 3, and 6 more of the piano's targets on 5 zones (overtones, level and noise), each less far past its target, relative to it, than the level they reach.

Peaks on G4 (the kit's snare) at velocities 0.3, 0.6 and 0.9, dBFS, the presets for reference (main and the first balance over 0.5 s; now over 2 s, as a bowed or blown note swells for over a second):

| Instrument | main | first balance (T7.5) | now |
|---|---|---|---|
| Presets | about −21, −15, −10 | the same | −21.4 to −17.0, −15.4 to −11.0, −11.9 to −7.4 |
| Drums | −20.7, −18.1, −7.0 | −37.8, −24.8, −13.8 | −30.0, −19.1, −10.0 |
| Flute | −20.1, −16.0, −14.9 | −41.7, −31.5, −26.4 | −28.4, −16.9, −7.7 |
| Violin | −62.5, −21.5, −17.5 | −77.1, −33.5, −22.3 | −27.1, −15.2, −9.6 |
| Acoustic guitar | −12.1, −10.6, −3.1 | −60.9, −48.8, −36.9 | −34.0, −20.4, −9.8 |
| Grand piano | (not on main) | −58.6, −58.5, −58.4 | −30.9, −20.1, −10.5 |

The Library's test holds every instrument to −16 to −6 dBFS at 0.9 and at least 3 dB louder at each step. Your listening decides whether ±1 dB, the recordings' own steps and 6 dB elsewhere are right.

**Drums** (unpitched; set in T7.6; you agreed on 2026-12-01). A kit plays at fixed pitch, so pitch and vibrato aren't measured; the overtones are each piece's modes (its 16 strongest), and the measures cover only the frames 10 dB over the recording's own background (the median level of its last 0.3 s), which the instrument doesn't play: VCSL's soft hits stand only 30–40 dB over their room. The evidence, per measure: what the engine reaches, the ceiling (the measured modes and noise played back directly, as the spike did), and a second recorded hit of the same piece at the same dynamic measured against the first.

| Measure | Target | Engine | Ceiling | Second hit |
|---|---|---|---|---|
| Mode levels | ≤ 4 dB | kick, snare, toms 2.5–3.6 dB; hi-hats and cymbals 1.7–5.8 | 1.5–2.8 dB; 1.3–6.8 | 0.9–3.9 dB; hi-hats 4.1–7.1 |
| Loudness over time | ≤ 1 dB | 0.2–0.8 dB | 0.4–2.3 dB | 0.1–1.3 dB (open hi-hat 5.7) |
| Noise band levels | within 2 dB, with three bands (up to eight since #162) | 0.4–3.1 dB | 0.6–10.1 dB | 0.6–2.9 dB (open hi-hat 4.7) |

- The kick, snare and toms meet every target but one soft snare's noise (2.4 dB). The hi-hats and cymbals miss where their modes are many and close, beating and sunk in their noise (mode levels 4.3–5.8 dB on six hi-hat and crash zones), and where three noise bands under one level can't follow their noise (2.4–3.1 dB on seven zones). The ceiling misses there too, but for the open hi-hat's modes (2.1 dB), whose two recorded hits differ by 7.1 dB; two hits of the same closed hi-hat differ by 4.1–5.8 dB. 19 of the kit's 30 zones meet every target.
- A drum's strike changes faster than the 100 ms windows that measure its modes and noise, so the ceiling, which plays those measurements back, is smeared twice; the fit undoes the smearing, so it can come closer than the ceiling.

**Decaying pitched notes** (plucked and struck strings: guitar and piano; set in T7.4, refreshed in T7.5; you agreed on 2026-12-01). The evidence is the Iowa guitar's 44 zones and the VCSL Steinway's 126 (`library/reports/guitar.md`, `library/reports/piano.md`): what the engine reaches and the ceiling (the measured overtones and noise played back directly), as median, 90th percentile and largest over the zones.

| Measure | Target | Engine: guitar; piano | Ceiling: guitar; piano |
|---|---|---|---|
| Overtone levels | ≤ 3 dB, as for sustained notes | 1.9, 4.2, 5.8 dB; 3.1, 4.8, 14.9 dB | 0.3, 0.8, 2.0 dB; 0.3, 1.7, 2.9 dB |
| Loudness over time | ≤ 1 dB (unchanged) | 0.3, 0.7, 0.8 dB; 0.5, 0.9, 2.6 dB | 0.2, 0.4, 0.4 dB; 0.2, 0.7, 1.2 dB |
| Pitch | within 2 cents (unchanged) | 0.2, 0.4, 2.6 cents; 0.2, 0.6, 4.5 cents | 0.1, 0.4, 1.7 cents; 0.1, 0.6, 2.6 cents |
| Noise band levels | within 4 dB, with three bands (up to eight since #162) | 3.0, 5.8, 12.3 dB; 2.7, 5.2, 14.4 dB | 1.9, 3.1, 6.0 dB; 1.9, 3.6, 6.5 dB |

Refreshed after the levels (above): the measures depend a little on a render's absolute level, as a frame under −80 dBFS reads no pitch, so a zone whose amp moved by tens of dB measures differently (the piano's pp B♭6 measured 15.0 dB on its overtones at full level, 11.4 dB at −52.6 dB under the first balance and 14.9 at −31.0 dB now).

- Overtones: the ceiling is within 2 dB on 9 zones in 10 (all the guitar's, 118 of the piano's 126), so the sustained notes' 3 dB holds. The piano's engine misses on 69 zones, each naming its limit: the partials' shape (one attack and one decay each) on 57, the keyframes' tuning (they play a stretched string's weaker overtones at their harmonic places) on 7, the band-limited tables on 3 and the keyframes' morph on 2. The guitar's misses on 11, 9 naming the keyframes' tuning; 8 of them are zones that took the partials carrier to reach their level. Since M8 a partial may fall in two stages (#138), kept where two lines follow its fall closer than one: the piano's misses naming the partials' shape fell from 57 to 29, its zones meeting every target rose from 45 to 69 (two that met them now miss their overtones, pp C4 by 1.3 dB and pp G♭1 by 0.1 dB), and its overtone error's median and 90th percentile fell from 3.1 and 4.9 dB to 2.7 and 4.2; the guitar's shape misses fell from 2 to 1 and its zones meeting every target rose from 25 to 27; the drums' six stay.
- *In the checks:* `check::DECAYING_OVERTONES_DB` and `check::DECAYING_NOISE_DB` hold decaying pitched notes to these targets; unpitched notes keep the drums'.
- *Over the background* (T7.4, as for the drums): a pitched note whose recording plays on past its sustain into the room is measured only over the frames 10 dB over that background (the median level of its last 0.3 s). Seven soft guitar zones stand only 23–39 dB over their room (pp G4 22.7, pp Bb4 24.8, pp Db3 and pp Db5 27.9, mf E3 28.8, mf Db3 32.0, ff Db4 39.2 dB), so measuring 40 dB down counted frames up to 11 dB under the room, which the instrument doesn't play. With the rule the guitar's overtone misses fall from 13 to 4 (pp Db3 4.7 → 2.7 dB, pp Bb4 8.2 → 1.7, pp Db5 9.0 → 3.2, pp G3 7.5 → 2.6, pp G4 3.3 → 1.1) and pp E2's level miss goes (1.4 → 0.5 dB). On the flute it moves three pp zones' overtones 1.0–1.4 dB closer (all still meet); the drums are unchanged.
- Noise: the ceiling itself is at 1.9 dB on a typical zone (the spike's sustained notes were at 0.8–1.0 dB, set to 2), because a pluck's or a hammer's noise is a short burst that the 16-period windows smear over the note; 4 dB keeps the spike's margin of twice the ceiling. The engine misses it on 10 guitar zones and 29 piano zones, mostly because it scales the noise by the amp and stops band gains at 1 (noise with its own level is #139), so an attack's noise louder than the tone (gains up to 30 wanted) plays short (8 of the guitar's 10, 23 of the piano's 29); the rest need more than three bands. Since M8 a zone's noise may play at its own level (#139), fitted both ways and kept where it misses less: the guitar's noise misses fell from 9 to 6 and the piano's from 28 to 21, those naming the noise level from 7 to 4 and 23 to 12.
- Pitch: the engine misses on one guitar zone (mf B♭3, 2.6 cents) and four piano zones: three from C7 up (mf C7 2.0 cents, ff C7 2.8, ff A♭7 3.9) and pp B♭0 (−4.5 cents, its ceiling +2.3: the measure reads this note's pitch no closer). ff C7 plays an overtone among the first 12, which the pitch is read from, at its harmonic place in the keyframes, 143 cents under its own, and its ceiling misses too. pp B♭0, held 61.7 dB down under its capped ff zone before the carrier choice counted the level, read no pitch then.

### 5.4 The five sets

| Instrument | Source | Zones | Velocity layers | Main engine features |
|---|---|---|---|---|
| Flute | Iowa flute: scale runs at pp, mf and ff, plus single notes from 2012 | every 3 semitones over its range | pp, mf, ff | keyframes, noise bands, vibrato |
| Violin | Iowa violin: single arco notes at ff from 2012 (G3–E7), older scale runs at pp and mf | every 3 semitones | pp, mf, ff | keyframes, vibrato, bow noise |
| Acoustic guitar | Iowa guitar: scale runs per string at pp, mf and ff (E2–B5) | every 3 semitones | pp, mf, ff | partials with their own decays, keyframes, pick noise |
| Grand piano | VCSL Steinway B: 42 single notes, A#0–G#7, in three velocity layers | every 2 semitones, as recorded | three | partials (stretched), keyframes, unison, key-to-pan |
| Drum kit | VCSL bass drums, snares, toms, hi-hat and cymbals | one per piece, on the General MIDI drum keys, fixed pitch | its layers (up to six) | partials (drum modes), noise bands, choke groups, variation |

- **Iowa's** instruments were recorded in an anechoic chamber, except the piano. VCSL's were recorded "mid-close" in a neutral space. Our reverb supplies the room.
- **VSCO 2 CE** (CC0) is the fallback for any range or dynamic these sets lack.

### 5.5 Tooling

- **`crates/synth-analysis`:** the steps above as a library, and the `synth-analyze` command. For example, `synth-analyze build library/violin.json` writes `library/violin.instrument.json` and the report `library/reports/violin.md`. `synth-analyze check song.synth.json` opens a song or an instrument file with the app's own loader and prints a summary (T7.1, #141).
- **Manifests** (JSON) say, per instrument (format in design §4, "Instruments from recordings"):
  - its sources: file patterns, and how to read the key and velocity from file names (`{layer}`, `{key}`, `{range}` in the pattern, or a key and layer per source);
  - the zone spacing and how velocity layers map (each layer's name, aliases and velocities);
  - its own settings, such as how many partials to fit.
- **`tools/fetch-recordings.sh`** downloads the sources listed in `tools/recordings.lock` (URL and SHA-256) into `recordings/`, which git ignores. Nothing from that folder is committed.
- **Credits:** `library/SOURCES.md` credits each source and states its licence, and the app's About box shows it.

### 5.6 The spike (T4.1)

The spike checks, before any engine work, how close analysis can get and what it needs.

- **Notes:** a flute A4 at mf and a violin A4 at ff, from Iowa.
- **Tool:** the first pieces of `crates/synth-analysis` (reading, pitch, overtone tracking, envelopes), kept and grown in T7.1.
- **Two renders per note,** each compared with the recording by the measures in §5.3:
  1. *What the POC engine can do:* keyframes from the measured overtones, sampled into drawn curves, plus the measured amp and pitch envelopes and one noise band;
  2. *The ceiling:* the measured overtones played back directly (additive resynthesis, outside the engine). This shows what spectral keyframes, zones and noise bands could reach.
- **Delivers:**
  - a report with both sets of measures;
  - the targets in §5.3 for sustained instruments;
  - the keyframe count and zone spacing those targets need, and the number of noise bands;
  - WAV pairs for you to compare.

  Targets for decaying and inharmonic sounds (guitar, piano, drums) are set the same way once partials exist (T6.4).
- **Done when:** you have heard the pairs, the targets are agreed, and this document is updated.
- **Result** (2026-11-28, [analysis-spike.md](analysis-spike.md)):
  - the held A4s sounded like the recordings to you;
  - the targets above are set;
  - up to 8 keyframes per zone, zones every 3 semitones and three noise bands stand.

  Its findings added two items: T6.3 morphs fast-darkening releases faithfully, and T6.5 gives each noise band its own source. Your listening added a third: T7.1 fits sustain loops and releases.

## 6. Repository and dependencies

```
audio-synth-poc/
  crates/synth-core/      + zones, partials, effects, stereo tracks, recording support
  crates/synth-app/       + docking shell, views, tours, settings, MIDI devices and files
  crates/synth-analysis/  analysis library and the synth-analyze command
  library/                analysed instruments, their manifests, reports and SOURCES.md
  recordings/             downloaded recordings (git-ignored)
  tools/                  fetch-recordings.sh, recordings.lock
  docs/                   design.md, mvp-design.md, tasks.md, tutorial.md, mockups/
```

New dependencies, checked on crates.io on 2026-11-28:

| Crate | Version | Licence | Use |
|---|---|---|---|
| `egui_dock` | 0.22 | MIT | dockable tabs; supports egui 0.37 |
| `egui_material_icons` | 0.9 | MIT (font Apache-2.0) | icons; supports egui 0.37 |
| `midir` | 0.11 | MIT | MIDI keyboards |
| `midly` | 0.5 | Unlicense | MIDI files |
| `flate2` | 1.1 (its default pure Rust backend; already in the build through other crates) | MIT or Apache-2.0 | gzipped song and instrument files |
| `symphonia` | 0.6 (`aiff`, `wav`) | MPL-2.0 | reading recordings, in the analysis crate only |

- **Fonts:** Inter and JetBrains Mono (OFL-1.1).
- **Existing crates:**
  - cpal gains its `realtime-dbus` feature;
  - eframe gains its `persistence` feature;
  - serde gains its `rc` feature, for the copy-on-write `Arc`s in the model.
- **Rejected:** `egui-phosphor` is still on egui 0.36.

## 7. Verification

- **Unit and property tests:**
  - *the model:* zones never overlap except in velocity crossfades; version 1 files upgrade correctly; copy-on-write edits leave older snapshots intact;
  - *the DSP:* EQ responses at their set frequencies; the compressor's gain curve; reverb decay times within 10 %; the limiter never exceeds its ceiling; smoothing reaches its target;
  - *analysis on synthetic signals* with known overtones, stretch and noise, which it must recover within tight tolerances.
- **Render tests:**
  - the POC demo songs, upgraded with effects off, cancel against their POC renders to below −60 dBFS;
  - exports are deterministic with effects on;
  - edge cases of partials and zones.
- **UI tests** (kittest):
  - each view's interactions;
  - the action registry: every action has a label, a tooltip and a reachable shortcut;
  - undo for each kind of edit;
  - tours: each step completes on the expected action.
- **Mockups:** rendered images of every view in both themes, for your approval.
- **Benchmarks:** as in §4.7.
- **Your checks:** you listen to every instrument set.

## 8. Risks

| Risk | Mitigation |
|---|---|
| Analysed instruments fall short of the real ones | A spike first (T4.1) on flute and violin: their held A4s met the targets and sounded like the recordings. Other keys need zones (T6.2), and short notes need sustain loops and releases (T7.1). Measures per zone point at the missing feature, and the piano comes last, once the engine is proven. |
| CPU: partials, unison, effects, 32 voices a track | Budgets and benchmarks per feature (§4.7); silent partials and voices are skipped |
| Memory and loading time of large instruments | Zone-aware tables, a shared cache and background baking (§4.2) |
| egui crates lagging new egui releases | Versions are pinned. The chosen crates support egui 0.37 today, and the icons are a font that can be swapped. |
| Docking makes the app harder to learn | Ready-made layouts, Reset layout, and tours that switch tabs themselves |
| Licences | Only Iowa (any use) and CC0 sources, credits shipped, raw recordings never committed |
| Larger files | Compact numbers; a 25 MB library budget |

## 9. Milestones

| Milestone | Tasks |
|---|---|
| M4 Foundation | T4.1 analysis spike (flute and violin) · T4.2 visual design and mockups · T4.3 docking shell, status bar, layouts and persistence · T4.4 action registry, tooltips, icons and shortcuts · T4.5 model v2 and file upgrades · T4.6 undo and redo · T4.7 unsaved-changes prompts, autosave and recent files · T4.8 settings and device choice |
| M5 Composing | T5.1 song length and loop points · T5.2 time signatures and triplet snaps · T5.3 piano roll tools and editing many notes · T5.4 velocity lane · T5.5 Arrange view and track reordering · T5.6 scale helper and ghost notes · T5.7 MIDI keyboard input · T5.8 recording with metronome and count-in · T5.9 MIDI file import and export |
| M6 Sound engine | T6.1 stereo tracks and smoothing · T6.2 zones, zone-aware and background baking · T6.3 spectral keyframes · T6.4 partials · T6.5 tone filter, noise bands, unison, variation and choke groups · T6.6 effects and returns · T6.7 Sound and Mixer views · T6.8 benchmarks and 32-voice polyphony |
| M7 Real instruments | T7.1 analysis crate and command · T7.2 flute · T7.3 violin · T7.4 acoustic guitar · T7.5 grand piano · T7.6 drum kit · T7.7 Library view |
| M8 Guidance and polish | T8.1 start screen and templates · T8.2 guided tours · T8.3 empty states and shortcut overview · T8.4 demo songs re-voiced, plus a band demo · T8.5 accessibility and polish · T8.6 MVP exit check |

- **The spike came first** (§5.6): its measurements set the targets in §5.3 and left the order of M6 as it was.
- **Each milestone ends with a code review**, as in the POC.

## 10. Later

*Moved to the beta on 2026-12-03* ([beta-design.md](beta-design.md)): automation of volume and pan, and tempo and time-signature changes.

- **Automation**, unless it fits as the stretch goal.
- **Tempo and time-signature changes** within a song.
- **Physical modelling**, starting with a plucked string.
- **Sample playback** and recording audio.
- **Plugin formats and hosting**, and a web build.
- **Notation.**
- **Spectral morphing of inharmonic partials.**
