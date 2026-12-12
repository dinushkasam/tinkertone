# TinkerTone Beta — Design

Status: scope approved on 2026-12-03. Exit criteria signed off on 2026-12-12, with v0.2.1-beta ([#202](https://github.com/dinushkasam/audio-synth/issues/202)). Work items: [tasks.md](tasks.md), milestones M9–M14, all closed.

This builds on the MVP ([mvp-design.md](mvp-design.md)). [design.md](design.md) stays the reference for what exists, and each task updates it as its feature lands.

## 1. Goal

The beta opens the app to anyone who wants to make music, from someone who has never written a note to a professional:

1. **More instruments, every one of them on time:** an electric bass, a pipe organ, a cello, a trumpet and an electric piano, measured from recordings as the MVP's five were, and no more late notes (#174).
2. **Songs that change as they play:** tempo and time-signature changes, and each track's volume and pan drawn over time.
3. **Sharing:** MP3, FLAC and OGG files, and each track as a file of its own.
4. **Easy to get, easy to hear back from:** signed packages where we can afford them, a Linux package that runs anywhere, an update check, and feedback and crash reports that reach you.
5. **A place to learn:** 22 lessons that take a complete beginner to writing a whole song, with a chord helper, a drum grid, gentle hints and demo songs that explain themselves, and pages on the web that go deeper.

### Decisions

These add to the MVP's D5–D12.

| # | Topic | Decision |
|---|---|---|
| D13 | Recordings | D7 widened: sources under CC BY are used too, with the credit their licence asks for in `library/SOURCES.md` and the About window. Non-commercial, share-alike and "no redistribution" sources stay out. |
| D14 | Learning | The app teaches by doing: lessons run on the tours' engine, and their checks read the song itself. Pages on the web go deeper, and lessons and pages link to each other. The beta has tiers 1 and 2 (§6.1). Beyond them, the app's part is to be a good tool with the helpers off, not more lessons. |
| D15 | Assist | Three levels in Settings: Beginner, Standard and Pro. Hints, snap to scale and the chord strip start on for beginners and are off for pros. |
| D16 | Time | Tempo and time-signature changes within a song. This revises D11. |
| D17 | Automation | Each track's volume and pan, drawn as lines over time and played by the engine, so exports stay byte-identical. |
| D18 | Exports | MP3, FLAC and OGG Vorbis beside WAV and MIDI, and stems. No AAC: encoding it needs a paid patent licence. Encoders under permissive licences; LAME (LGPL) only as a separate library. |
| D19 | Hosting | Cloudflare: Pages for the Learn pages and the update file, R2 for the downloads, and a Worker for feedback and crash reports. Revised on 2026-12-05: the site has no domain of its own, so Cloudflare can't mail reports; each opens an issue in the repository instead, and the Worker is the site's Pages Functions. |
| D20 | Signing | Per platform, once you approve its cost. Unsigned packages stay available meanwhile. |

### Beta exit criteria

1. **Instruments:** the ten recorded sets meet their measured targets (MVP design §5.3), or are held to their ceiling as zones have been since #170. You approve the five new ones by ear, solo and in a mix. No plucked or struck zone takes more than 25 ms from its key to within 20 dB of its peak (20 ms until T9.1, see §2.1).
2. **Time and automation:** a song changes tempo, time signature, volume and pan as it plays, and MIDI files bring their tempo and time-signature changes in and take them out.
3. **Sharing:** a song exports to MP3, FLAC and OGG, and as stems that add up to the mix before the master.
4. **Getting the app:**
   - the Linux app starts and plays with or without PipeWire's library;
   - the app tells you when a newer release is out;
   - the packages are signed on the platforms you approved;
   - a feedback message and an opt-in crash report reach you.
5. **Learning:** a test drives each of the 22 lessons to its end; beginners finish tier 1 without help; you approve every lesson and its page.
6. **As in the MVP:**
   - callback load stays under 50 % in every benchmark, including the new instruments and a song with tempo changes and automation;
   - MVP songs open and render as before (null test);
   - saving, reopening and exporting twice gives byte-identical files in every format.

### Out of scope for the beta

- **Dropped for now (2026-12-03):** a singing voice and choirs.
- **Lessons of tiers 3 and 4** (§6.1).
- **Instruments:** a double bass, a Hammond-style organ, a muted trumpet.
- **Exports:** AAC and Opus.
- **Time:** tempo ramps, and automation of anything but volume and pan.
- **As in the MVP:** physical modelling, sample playback, recording audio, plugins, a web build and notation.

## 2. Instruments

### 2.1 Notes that speak on time (#174)

- **The fault:** most of the guitar's notes take 50–180 ms to come within 20 dB of their peak (#174's table). A few do it in 12–15 ms, so the engine starts notes on time and the delay lies in the fitted zones.
- **First, the cause:** either the cut, where a note cut from a run before its pluck keeps the lead-in, or the fit, where the amp rises slowly over the first frames. The fix goes in the analysis, wherever the cause is, and the guitar is rebuilt.
- **Then every instrument:** a test plays every zone that rings or plays once and measures its onset, from its key to within 20 dB of its peak. *Settled in T9.1:* looping zones are left out of the test, since they keep their recorded swell (below); the report measures them too.
  - Plucked and struck zones must speak within 25 ms: the guitar, piano and drums now, and the bass and electric piano to come. *Settled in T9.1:* the plan said 20 ms. Cut at their onsets, every guitar zone but one speaks within 14 ms. The soft E♭5's fingertip touches the string 16 ms before its pluck, 17 dB under its peak, and the fit's 10 ms frames average that touch to 28 dB under, so it speaks in 23 ms. 25 ms still catches a lead-in, which delayed notes by 50–186 ms.
  - Bowed and blown zones keep their recorded swell, which `attack` already shortens (#146).
- **The report** lists each zone's onset.

### 2.2 The five new sets

| Instrument | Category | Recordings | Licence | Notes recorded | Layers | Built like |
|---|---|---|---|---|---|---|
| Electric bass | Bass (new) | Karoryfer Black And Blue Basses, "darkblack": a Washburn AB-95 played with the fingers, recorded direct | CC0 | every semitone, B0–E4 | 4 (p, mp, mf, f) | the guitar: ringing, its strongest overtones partials |
| Pipe organ | Keys | VCSL Pipe Organ (Ivy Audio): the loud manual (`Man3Open`) | CC0 | every 3 semitones, C1–C6 | 1 | the flute: looping, harmonic |
| Cello | Strings | Iowa cello: the older scale runs at pp and mf, and 2012's single notes at ff | Iowa | every semitone, C2–A5 | 3 | the violin: looping, tuned, legato, each layer on the string of 2012's note |
| Trumpet | Brass (new) | Iowa B♭ trumpet, without vibrato | Iowa | every semitone, E3–E♭6 | 3 (pp, mf, ff) | the flute: looping, legato |
| Electric piano | Keys | jRhodes3d, a 1977 Rhodes Mark I Stage 73: its mono set | CC BY 4.0 | 15 notes, F1–C7 | 3–5 | the piano: ringing, with partials |

- **Credits:** each source goes in `tools/recordings.lock` and `library/SOURCES.md`.
  - jRhodes3d asks for this line wherever credits are shown: "samples are from (or based on) jRhodes3d - https://github.com/sfzinstruments/jlearman.jRhodes3d". The About window shows it from `SOURCES.md`, and `library/` keeps a copy of its licence.
  - Its licence changed from CC BY-NC to CC BY 4.0 on 2026-11-22, so the lock pins a commit from then on (`4508215a0ec6` or later).
- **Octaves:** Karoryfer names its notes an octave above where they sound. The lock saves each file under the key it sounds at, so the analysis's check that a note sounds at its named key holds.
- **The organ** sounds the same at any velocity. The velocity curve's range is widened to 0, where every note plays at full level. The Library's level test then takes the organ's one level in place of its steps.
- **Size:** the Library is 7.6 MB of its 25 MB budget, and each new set's size is checked in its task. *Settled in M9:* that 7.6 was in MiB; the budget test counts 25,000,000 bytes, and with the five new sets the instrument files take 12.6 MB of them.
- **The Library's categories** become Keys, Strings, Woodwinds, Brass, Guitars, Bass, Drums, Classic synth and My instruments.

### 2.3 Demos and templates

- The band demo's bass, and the Bass tracks of the Folk band and Band templates, take the electric bass.
- Canon in D's organ and The Lantern Road's drone, both Classic synth's Organ, take the pipe organ.
- Each demo keeps its loudness within 1 LU of today's (about −20 LUFS), and you approve the songs by ear, as in T8.4.
- *Settled in T9.7:*
  - each new instrument plays at the gain that keeps its track as loud alone, its reverb included, as Classic synth's was: the Canon's organ goes from −17.5 to −12.8 dB, the Lantern Road's drone from −20.0 to −24.2 dB, and the band demo's bass from −6.5 to −3.0 dB;
  - the templates' Bass part goes from −6 to −2.5 dB, by the band demo's step;
  - the demos measure −20.3, −20.0 and −20.1 LUFS, against −20.2, −19.9 and −20.4 before. The band demo's guitar, rebuilt in T9.1, now plays 0.7 LU louder at the same gain, still 1.3 LU under the piano, and is left there.

## 3. Time and automation

### 3.1 Tempo changes

- **Model:** a song's tempo becomes a list of changes, the first at the song's start. Each later change takes effect at its tick, as a step; ramps are for later. A song with one tempo saves as it does now.
- **Timing:** a single conversion between ticks and samples, through the list, in synth-core. Everything that turns ticks into time uses it:
  - notes, the loop and the song's end;
  - the metronome, count-in and recording;
  - the delay's note values;
  - automation and export.

  A song with one tempo renders bit-identically to today.
- **Editing:** Arrange gets a Time lane above the tracks. Tempo markers can be added, dragged (with the snap) and deleted there, and the transport shows the tempo at the playhead.
- **MIDI files:** import keeps every tempo change, and export writes them.
- **Undo:** each edit is one step.
- *Settled in T10.1:*
  - **The list:** `synth_core::tempo::Tempo`, the start's tempo and the changes after it, each at a tick inside the song and later than the one before. Files keep `bpm` and add `tempo_changes` only when there are changes, so a song with one tempo saves the same JSON. A change keeps the song from ending before it (`Project::min_length`).
  - **The conversion:** `TempoMap`, built from the list on the UI thread: each change's tick, tempo and unrounded start sample. A tick's sample is its change's start plus its ticks since the change at that tempo, in f64, then rounded; with one tempo that is the old arithmetic exactly, and samples go back to ticks the same way. The compiled song carries the map, so the engine only searches it and allocates nothing.
  - **The engine:** while playing, blocks are cut at each change, and each block starts by reading the tempo at the playhead. When it differs, a delay time set as a note value is timed again (`DelayCoefficients::at_tempo`), crossfading as any new time does, or at once while the delay holds nothing. The delay's settings arrive timed at the start's tempo and are timed to the playhead's as they come, so the app no longer resends the returns on a tempo edit. The metronome clicks each beat on its tick's sample through the map, and a count-in counts a bar at the tempo at the playhead.
  - **The transport's tempo field** shows and sets the tempo in effect at the playhead: the start's, or the change whose sample the playhead has reached, as the engine plays it (not the one the playhead's rounded tick names). While the field is dragged or typed in, it keeps editing the change it began on. It still applies a drag when the drag ends, and a tempo edit still keeps the playhead on its tick, now through both maps; an edit that leaves the playhead's sample where it was (a change at the tempo already playing, or one after the playhead) doesn't seek, so the notes sounding play on.
  - **A marker's tempo:** a click on its marker, or Tab to it and Enter, opens a popup with its Beats per minute field (the transport's field, its drag applying at the end) and, after the start, Delete tempo change. A double-click on the lane, or Add tempo change (Ctrl+T, also on Arrange's toolbar) at the playhead, adds a change on the snap at the tempo already there, which the popup then sets. The start's marker can't be dragged or deleted. A dragged marker stays between its neighbours and moves once, on release. While recording the lane only shows the tempo, and Add tempo change, Insert bars and Delete bars wait, as the tempo field does: a take is timed in samples, which they would move.
  - **Bars:** Insert bars moves the changes at or after its start on (the start's tempo stays at bar 1). Delete bars moves later changes back and turns those inside the bars, their edges included, into one at the cut with the tempo in effect at its end, so the music after the cut keeps its tempo; none is left at the song's new end. A bar edit that moves a change keeps the playhead on its tick, as a tempo edit does. A time signature whose last whole bar comes before a change is refused.
  - **MIDI files:** the first tempo, wherever it is, is the start's (as before), and every later one a change at its tick, the last of several on one tick; changes at or past the song's end are left out. Export writes each change in the first track.
  - **Undo names:** "Add tempo change", "Move tempo change", "Delete tempo change" and "Change tempo".
- *Fixed in the M10 review:* a tempo edit reaches the engine whole: the song and its loop go in one write to the queue, as `Command::Retime`, and the engine itself keeps the playhead on its tick, from the sample its own song gave it (`TempoMap::rescale`), in the buffer it takes the new song. Before, the app sent the song, the loop and a seek one after another, the seek worked out from a playhead it had read, so a callback between them played the new tempo at the old sample and loop, or wrapped first and kept the wrapped place. The engine now works out the tempo at the playhead once its commands are all in, and times the delay, and any return that came with them, there; a song and a seek taken together no longer timed the delay at the tempo the old sample had in the new song first, queueing the right time behind that fade.

### 3.2 Time-signature changes

- **Model:** a list of changes, each at the start of a bar.
- **What follows it:** the bars, the rulers, the snap grid, the metronome's accent and Arrange's bar selection.
- **Editing:** signature markers sit in the same Time lane.
- **MIDI files:** they bring their changes in and take them out.
- *Settled in T10.2:*
  - **The list:** `synth_core::meter::Meter`, the start's time signature and the changes after it, each at a bar counted from 0 and later than the one before. A change keeps its bar number whatever the bars before it do, so its tick follows from them and isn't saved: files keep `time_signature` and add `signature_changes` (`[{"bar":8,"beats":3,"unit":4}]`) only when there are changes, so a song with one signature saves the same JSON. A change keeps the song from ending inside its first bar (`Project::min_length`), and `Meter::max_length` replaces `TimeSignature::max_length`: no edit takes a signature whose last whole bar comes before a tempo change or a note's end (`Project::set_meter`).
  - **Bar counts:** `Meter` counts bars through the changes (`bar`, `bar_tick`, `is_bar_line`, `at`, `at_bar`), with binary searches, and everything that counts bars goes through it: the rulers (each section numbered every power-of-two bars from bar 1), the grid lines, the bar.beat fields, the Length field, the default loop (the first 4 bars), the end flag, Arrange's range and the bar edits. A signature edit keeps the bars of the changes after it and the song's number of bars; notes, tempo changes and the loop keep their ticks, as with one signature.
  - **The snap:** every step counts from the start of the signature in effect, so the Bar and Beat snaps are that signature's bars and beats, and a grid after a 7/8 bar stays on its bar lines. A step that would pass the next change snaps to the change or the step before it, whichever is nearer. Nudge and Duplicate step by the snap where the selection starts.
  - **The engine:** the compiled song carries the `Meter`, and the metronome finds the signature in effect at each sample by binary search (`CompiledSong::signature_at`; a change counts from the sample its bar starts on), counting beats and the accent from the start of that signature. A count-in counts a bar of the signature at the playhead. With one signature the clicks are as before, and renders don't change (exports don't click).
  - **Editing:** the Time lane has two rows, the tempo's above and the time signatures' below. A double-click adds a change at the nearest bar line in the signature already there; a change drags along the bar lines of the signature before it, between its neighbours' bars, landing where it is let go, once, on release; its marker's popup (a click, or Tab and Enter) picks the signature, moves it by its Bar number, and deletes it. Add time signature change (Ctrl+Shift+T, also on Arrange's toolbar) adds one at the bar line nearest the playhead. The transport's time signature menu sets the change in effect at the playhead, found by sample as the tempo is, and keeps to the change it opened on. A signature moves no sample, so its edits don't seek and work while recording.
  - **Bars:** Insert bars inserts as many bars as the range covers in the signature before them, and moves the changes at or after its start on (the start's signature stays at bar 1). Delete bars moves later changes back and turns those inside the bars, their edges included, into one at the cut with the signature in effect at its end, as for the tempo.
  - **MIDI files:** the first time signature, wherever it is, is the start's, and each later one a change from the bar line at or after its tick, the last of several on one bar; those a song can't have, and those from the song's end on, are left out. Export writes each change at its tick in the first track.
  - **Undo names:** "Add time signature change", "Move time signature change", "Delete time signature change" and "Change the time signature".
  - **With automation (T10.3):** Insert and Delete bars move and collapse automation points as T10.3 does, by the bars' length in the signature they are in, and `Project::set_meter` refuses a meter whose last whole bar comes before an automation point, as for a note's end or a tempo change; every such check uses the meter's own last whole bar.
  - **Review fixes:** `Meter::check` checks every signature, the start's included, before anything takes a bar's length, so `set_meter` refuses an invalid one rather than leaving a song its loader refuses (or panicking on a zero). The metronome skips the fraction of a sample between a change's rounded bar sample and its first beat's unrounded one, so it never clicks a sample early. A copied range keeps its bar count: pasted or duplicated past a change, it covers as many bars there and stays on the bar lines. Notes resized together each keep at least a snap step of the signature where they start.
- *Fixed in the M10 review:* a count-in's bar is fixed when Record arrives, its length, its beats and their length, so a time signature edit while it counts (which the app allows, as a signature moves no sample) neither ends it at once nor runs it on.

### 3.3 Automation

- **What:** each track's volume and pan.
- **Model:** per track and parameter, points (a tick and a value) joined by straight lines; before the first point and after the last, their values hold. A track without automation saves as it does now.
- **Engine:** the compiled song carries the curves. The engine reads each one at the start and end of every block and ramps between them, as gains glide today, so automation is exact in exports and allocates nothing.
- **Editing:**
  - A lane under a track in Arrange, opened from the track's lane, for volume or pan.
  - Click to add a point; drag one to move it, with the snap; delete it from the keyboard or its menu.
  - While a parameter is automated, its Mixer control follows the line as the song plays. It is locked, and its tooltip says why.
- **Undo:** each edit is one step.
- *Settled in T10.3:*
  - **The model:** `synth_core::automation`. Each track has a `Line` for its gain and one for its pan: points (`Point { tick, value }`), each later than the one before, the gain's in dB within the fader's −60 to +12 and the pan's within −1 to 1. Points lie in the song, at or before its end, which they keep from shrinking (`Project::min_length`), as a fade may end on the song's last tick. `Project::set_point`, `move_point` and `remove_point` are the edits T10.4's lanes make; each clamps a value and refuses a tick past the end. A time signature whose last whole bar comes before a point is refused, as for a tempo change, and so is a track added with a point past the song's last whole bar, so no edit leaves a project its loader refuses.
  - **With the fader:** while a parameter has points its line replaces the fader's value, which stays in the project for when the last point goes; mute and solo still silence the track. `Track::strip` counts an automated gain as 0 dB and an automated pan as both sides at full, and the engine multiplies the strip by the line's level and balance, so a fader edit still glides and T10.4 only needs to lock the control.
  - **Straight in dB, and in ticks:** the gain's line is straight in dB, as the fader is scaled, so a fade sounds even and a line drawn on a dB lane plays as drawn; straight in linear gain, a fade from −60 dB would stay loud and fall away at its very end. Lines are straight in ticks, as Arrange draws them: compiling puts a knot at each tempo change between two points, so the line bends in time only where the tempo changes.
  - **The engine:** the compiled song carries each line in samples (the knots) and every knot's sample in order. At each block's start the engine reads the playhead's value and the next block's, by binary search, and ramps each side's gain between them in a straight line (in gain: over a 32-sample block the curve's bend is far below hearing), after the strip and before the sends, so post-fader sends and meters follow it. It is exact on each block's first sample, and blocks are cut at every knot, so each point's value lands on its own sample. Where the line jumps between blocks (a seek, the loop's wrap, an edit under the playhead, automation added or taken away), the gains glide to it over 20 ms from where they were, as a fader's do, so a tail still sounding never steps; continuous playback keeps the exact ramps. That state sits in each channel's fixed storage, so nothing allocates.
  - **Bars:** Insert bars moves the points at or after its start on; a line crossing the start keeps a point there at its value, so the new bars hold it and both sides keep their levels. Delete bars takes the points inside out and moves later ones back; a line with points both before the cut's end and from its start on gets a point at the start with its value at the end, so what follows keeps its levels (as the tempo does), and the line before the cut leads to it.
  - **Files:** a track holds `"automation": {"gain_db": [{"tick": 3840, "value": -6.0}], "pan": [...]}` only when a line has points, each line only when it has any, so a song without automation saves the same JSON. A point out of order, on another's tick, out of range or past the last whole bar is refused with one plain message naming the parameter, the range and the point; a point past the song's end grows its length, as a note does.
- *Settled in T10.4:*
  - **Opening a lane:** each Arrange header has an automation button at its name's right ("Track 1 automation"; Tab and Enter reach it), whose menu shows the track's Volume lane or Pan lane under it, one at a time, or none, and clears either line. A lane only shows the line: hiding it keeps the points playing. Lanes are kept per track while the app runs, by place, following their tracks when tracks move or go, and close on New and Open and on an undo or redo that changes how many tracks there are; they aren't saved, with the layout or the song, so a song saves the same JSON whichever lanes are open.
  - **A point's value:** by its height, the lane spanning the control's range straight from bottom to top (−60 to +12 dB, as the fader is scaled; −1 left to 1 right). A click adds a point at the height's value on the snap nearest; a drag moves it along the snap and up or down, between its neighbours and in the song, and lands once, on release, so it seeks nothing and sends the engine once. Exactly, from the point's popup: its Volume (dB) or Pan field, dragged or typed, and Delete point.
  - **The keyboard twins:** Add automation point (Ctrl+Shift+A, in the registry) adds a point to the selected track's open lane at the playhead, on the snap, at the line's value there (the fader's before the first point), so nothing audible changes until it is set; without an open lane it says so. Points are focusable buttons named for their place ("Track 1 volume point at 2.1"): Enter opens the popup, ← → move the point a snap step and ↑ ↓ its value by 1 dB or 0.05 of pan (one step, as a knob's turn), and the app's Delete deletes the focused point first, before the selected notes or Arrange's range. A key's edit after the arrows is a step of its own.
  - **The locked Mixer control:** the fader or pan knob shows the line's value at the playhead's unrounded tick, as the engine plays it there, and follows it as the song plays; it is disabled (dimmed) and its tooltip says "It follows the track's volume automation in Arrange. Clear it there to set it here." (or pan). Deleting the last point, or Clear volume automation in the lane's menu, unlocks it at the fader's own value, kept all along.
  - **Undo and the engine:** an automation difference now counts as a change to the song and the mix (`history::changes`), so undo and redo send the engine the restored lines and strips, as every lane edit does; neither seeks, and the engine glides to the line over its 20 ms. Steps are named "Add volume point", "Move pan point", "Change volume point", "Delete pan point" and "Clear volume automation".
  - **Review fixes:** a track's level now glides as one, the strip's gains times the automation's (`engine::Level`), so where automation takes over from the fader or hands back (a first point added, the last deleted or cleared, or the same by undo and redo, for gain or pan) equal values hold still and different ones glide straight between, where before the two factors glided against each other and a −60 dB track briefly rose to about −12 dB. A low lane keeps its value axis: its points' inset is at most a quarter of its height, so with sixteen lanes open a click still maps the right way up. The arrows move a point a whole snap step from where it is, as notes nudge, so a point off the grid isn't pulled back onto it.
- *Fixed in the M10 review:* the song and the strips that hand a track's level between its fader and its automation now reach the engine in one write, so a callback between them can no longer multiply a new line by the old strip (an equal −12 dB handover briefly aimed at −24 dB). A removed track's channel, ringing out in the last slot, holds the level it had: the song after it has no track there, whose lines read as 0 dB, and its tail used to rise to that.

## 4. Sharing

### 4.1 Formats

| Format | Encoder | Licence | Settings |
|---|---|---|---|
| MP3 | LAME 3.100, as a separate library (*settled in T11.1*: rusty_mp3, pure Rust, was compared with it by ear and by measure, below) | LGPL 2.0 or later | 320 kbps |
| FLAC | flac-codec (pure Rust) | MIT or Apache-2.0 | 24-bit |
| OGG Vorbis | vorbis_rs (aoTuV, compiled from C) | BSD-3-Clause | quality 6, about 192 kbps |

- **Export audio…** (Ctrl+E) replaces Export WAV…. The save dialog's file type picks the format, and the last one chosen comes first next time. The settings are fixed in the beta.
- **Byte-identical:** every format exports byte-identically twice. Tags carry no time stamps, and Ogg's stream serial is fixed (vorbis_rs's default features make it random).
- **Patents:** MP3's patents expired in 2017 ([Fraunhofer](https://www.audioblog.iis.fraunhofer.com/mp3-software-patents-licenses)); AAC still needs a licence ([Via LA](https://www.via-la.com/licensing-2/aac/aac-faqs)), hence D18.
- *Settled in T11.1:*
  - **The file type:** the dialog lists a file type per format, the one chosen last first, and suggests the song's name with its extension; the name's extension then picks the format, in any case, and a name without one gets the format listed first. rfd returns only the path, not the file type picked, so the extension has to decide. The format chosen is kept with the app's other state, so it comes first after a restart too.
  - **The encoder layer,** which stems write through too: `export::Format` (`Wav`, `Mp3`, `Flac`, `Ogg`) with `extension()`, `name()` and `kind()`; `Format::writer(out)` for any `Write + Seek` gives an `Encoder` that takes interleaved stereo f32 frames at 48 kHz a chunk at a time (`write`) and ends the file (`finish`). The song renders once, and each chunk goes straight to the encoder, so nothing holds the whole song.
  - **FLAC:** each sample rounded to the nearest 24-bit step and clamped to full scale, no dither; flac-codec's default settings.
  - **OGG:** the stream serial is 1, the quality 0.6 (vorbis_rs's scale for quality 6).
  - **Tags:** none are written, so none can carry a time stamp. The only text an encoder adds is libvorbis's vendor string, fixed when it is compiled (it names the SIMD the build uses, such as "BS; LancerMod(SSE2) (based on aoTuV 6.03 (2020))"). So OGG files are byte-identical from one export to the next, but may differ between builds for different processors.
  - **MP3: LAME 3.100, as a separate library.** You chose it after the comparison below (2026-12-05): the three demos rendered to WAV, each encoded at 320 kbps CBR by rusty_mp3 1.2.4 and by LAME (q 0), decoded by symphonia, both gapless (lag 0), and measured against the WAV. The error is the decode's difference from the WAV, against the WAV's power; pre-echo is the error over the 1,152 frames before each detected hit, against the hit's level after it (worst / median).

    | Demo | Encoder | Speed (× real time) | Low-pass | Error | < 250 Hz | 250 Hz–4 kHz | 4–16 kHz | 16–24 kHz | Pre-echo |
    |---|---|---|---|---|---|---|---|---|---|
    | Canon in D | rusty_mp3 | 111× | none | −44.4 dB | −51.5 | −44.4 | −25.9 | −7.1 | no hits |
    | Canon in D | LAME | 26× | 20.25 kHz | −41.0 dB | −49.0 | −42.3 | −29.7 | −3.1 | no hits |
    | The Lantern Road | rusty_mp3 | 108× | none | −40.9 dB | −47.2 | −42.8 | −21.6 | −9.5 | −46.7 / −54.0 (9 hits) |
    | The Lantern Road | LAME | 22× | 20.25 kHz | −38.2 dB | −46.7 | −43.1 | −26.6 | −2.5 | −49.3 / −67.1 (9 hits) |
    | Band demo | rusty_mp3 | 109× | none | −34.2 dB | −43.6 | −34.2 | −15.6 | −11.6 | −29.1 / −46.3 (51 hits) |
    | Band demo | LAME | 20× | 20.25 kHz | −31.7 dB | −48.2 | −43.2 | −25.6 | −3.2 | −25.6 / −45.8 (51 hits) |

    rusty_mp3's total error was lower only through the lows and the 16–24 kHz it keeps, where LAME's low-pass spends nothing; where ears are keen LAME left less: 4–16 kHz by 4–10 dB in all three, and 250 Hz–4 kHz by 9 dB in the band demo. rusty_mp3 was also four months old, and its default build reads environment variables that switch on a path its own code calls broken at 320 kbps.
  - **The library:** LAME's 3.100 release tarball, pinned by SHA-256, built as a shared library (`tools/build-lame.sh` on Linux and macOS, `tools/build-lame.ps1` with Visual Studio on Windows; on the Intel Mac cross-compiled for Apple silicon), shipped beside the app as `libmp3lame.so.0`, `libmp3lame.0.dylib` or `libmp3lame.dll`. The app loads it at run time with `libloading`, by its absolute path in the executable's own folder and nowhere else (never the system's search path, so nothing can stand in for it). Without it, or if it fails to load, the app starts as ever, and the dialog lists MP3 as unavailable with the reason ("MP3 (320 kbps), unavailable: LAME's library libmp3lame.so.0 is not beside the app"); a name ending `.mp3` then says so and writes nothing, and one without an extension gets WAV, listed first in MP3's place. A LAME older than 3.99 is refused the same way, naming its version: the app calls it through 3.99's signatures. About names the LAME loaded. The calls are in `crates/lame`, the one crate allowed `unsafe`.
  - **MP3's settings:** 320 kbps CBR at 48 kHz, joint stereo, LAME's best quality (q 0), the input clamped to full scale as OGG's is, no ID3 tag (so no time stamp), and the LAME (Info) tag written over the first frame once the stream ends, giving the encoder's delay and padding: decoders play it back as long as the WAV render, in line with it. LAME is deterministic, so an export is byte-identical twice.
  - **LAME's licence duties** (LGPL 2.0 or later), in every package: the library beside the app, which a user may replace with their own build; LAME's `COPYING` as `LAME-COPYING.txt`; its source as built, in `LAME-source/`: the 3.100 tarball, the one patch (`lame_init_old` out of the export list, with a note of what and when) and the build scripts; `LAME.md`, saying what it is, what `LAME-source/` holds, the exact options each platform was built with, and how to rebuild or replace it; a LAME section in `THIRD-PARTY-LICENSES.md` and a line in About. The source goes with the binary, so no written offer is needed (*changed in the T11.1 review*: the tarball was a release asset, which a private repository's users can't reach, with an offer naming no address). This adds about 1.5 MB to each package. The release checks each library's processor before packaging, and runs the LAME crate's test against it on Linux and Windows.
  - **Licences:** all BSD-3-Clause, already accepted. cargo-about finds the `COPYING` files of the libvorbis (with aoTuV's line) and libogg that the two C crates bundle, so Xiph's and Aoyumi's copyright lines ship in `THIRD-PARTY-LICENSES.md`. vorbis_rs's own crate carries no licence file, so `tools/about.toml` takes its repository's `LICENSE` (Alejandro González's line) by checksum, in place of the bare template.

### 4.2 Stems

- **Export stems…** writes one file per heard track with notes into a folder, in the chosen format, named `<song> - <nn> <track>`.
- **What each stem holds:** its track alone, with its EQ, compressor and sends (its own share of the reverb and delay). It comes before the master's EQ, compressor and limiter, so the stems add up to the mix before the master.
- **Length:** every stem is as long as the longest.
- *Settled in T11.2:*
  - **Rendering:** one offline render per stem, all side by side a chunk at a time: each plays the whole song through an engine with the master and its clipper left out (`Offline::leave_out_master`), where only its track's notes take voices (`Offline::voice_only`). The others' notes still count as started, since a note's noise is seeded by that count; taking them out of the song gave the snare and hi-hat other noise, 4 dB off the mix. Capturing every track's share of the returns in one pass would need a reverb and a delay per track anyway, as the returns are fed by the sum of the sends. The engine's returns are linear but for silence gates under −140 dBFS, so the stems add up to the mix before the master within float error: −138 dBFS apart in the test, a song with every effect on and the master driving its limiter. Rendering side by side makes every stem as long as the longest without holding a whole song in memory, which is why T11.1's encoders take a chunk at a time.
  - **The menu:** File → Export stems…, after Export audio…, with no shortcut, as the plan gives none. Its tooltip says what a stem holds, that it takes the format Export audio… used last, and that together they make the mix before the master. While either export runs, both wait ("An export is running").
  - **Names:** `nn` is the track's number in the song, so a stem lines up with the Mixer's strip and tracks of the same name differ; muted tracks leave gaps in the numbers. The song's name is the window's (the file's name, a demo's, or "Untitled").
  - **The folder:** stems of the same names already there are replaced all or none, as Export audio… replaces the file it is given: each is written under a temporary name of its own (never a file it didn't make), and once all are written, each old file is kept aside (a hard link, or a copy where the disk takes no links), the new ones renamed in, and on a failed rename those already made undone and the old ones put back. This is safe on Windows, macOS and Linux alike: a rename replaces a file but never a folder, and a hard link or a new file never replaces anything. The copy costs time only on disks without links (FAT, exFAT). Nothing else in the folder is touched.
  - **The tails:** each stem's engine has the 8 tails stolen voices fade out in to itself, where the mix's tracks share them, so stems differ from the mix for 5 ms when tracks steal more than 8 voices between them within 5 ms (design §10, measured). An exact fix would play every track's voices in every stem's engine, so it is left for now (#228).
  - **Progress:** one bar for all the stems, over the song, as they render together. Export has no cancel today, so stems have none either.
  - **Format:** the one Export audio… used last, through T11.1's encoders. Stems come before the master's limiter, so they can peak above full scale, which float WAV keeps; FLAC's 24 bits clip it, and the OGG and MP3 encoders clamp their input to full scale, since a float past it would play back clipped in one app and not in another. They are exported clipped, as the mix's formats would be, and the message names each clipped stem with its peak and suggests WAV ("Stem 03 Bass peaks at +1.2 dBFS and is clipped; export stems as WAV to keep them whole."). Scaling them all down by one gain would keep them adding up, but needs the stems rendered twice to know the peak first.

## 5. Getting the app, and hearing back

### 5.1 Cloudflare

- **Pages** hosts:
  - the Learn pages (§6.8);
  - `latest.json`, for the update check.
- **R2** hosts the downloads:
  - the GitHub repository is private, so its release files need a login;
  - Pages takes files only up to 25 MiB ([limits](https://developers.cloudflare.com/pages/platform/limits/)), and the packages are already 17–23 MB.
- **Releases:** a workflow runs when a release is published, or a pre-release is promoted to a release. It copies the release's packages to R2 and, once the release is the latest, updates `latest.json`.
- **Pages Functions** take feedback and crash reports. They keep each one (D1) and open it as an issue in the repository (D19).
- **Needs from you:** a Cloudflare account. Its API token goes in the repository's secrets, for the workflows that deploy, with a GitHub token that can open issues.
- *Settled in T12.1* (design §12, Site):
  - **No domain:** the site is `https://audio-synth.pages.dev` (until #259, below: now `https://tinkertone.moonlitmedow.com` too). Without a domain, Cloudflare can't send mail, and R2's own `r2.dev` address is rate-limited and meant for development, so the downloads go through a Function on the site's address.
  - **`latest.json` lives in the bucket,** beside the packages, and a Function serves it. Only the Downloads workflow writes it, after the packages, so it never names a version whose packages are missing, and a release needs no new deployment of the site.
  - **Stable links:** `/download/audio-synth-<platform>` (`tinkertone-<platform>` since #259, the old name still answering) redirects to the latest version's package, so the download page and the update notice never go stale. A version's own link serves byte ranges, so a big download can resume.
  - **A test release** is published as a pre-release. `latest.json` follows GitHub's latest release, which is never a pre-release, so a test release's packages reach the bucket at their own links and no one is told. Promoting it to the latest release starts Downloads again by itself (`released`), which updates `latest.json` and the stable links (M12 review: a promotion needed a hand-run of Downloads, easy to forget).
  - **The limit per address** is 10 reports an hour, kept in D1: Workers' rate-limit binding isn't open to Pages Functions, and rate-limit rules need a domain. Senders' addresses are kept apart from the reports, and the first report more than an hour later deletes them.
  - **Reports as issues** (the user's choice on 2026-12-05): a report is kept in D1 first, answered, and then opened as an issue labelled `feedback` or `crash`. A report GitHub doesn't take stays in D1 without an issue number.

- *Settled on 2026-12-10* (#259):
  - **The name is TinkerTone,** written so. The app was Audio Synth until then: the window's title, About, the start screen, the site, the docs and the packages (`tinkertone-<tag>-<platform>`) say TinkerTone, and the program is `tinkertone` (`TinkerTone.exe` on Windows; the Cargo package stays `synth-app`).
  - **The site is `https://tinkertone.moonlitmedow.com`,** a custom domain on the same Pages project. Its Pages address, `https://audio-synth.pages.dev`, keeps answering directly, since v0.2.0-beta.1 checks for updates and sends reports there and follows no redirect.
  - **Kept:** the data folder's name, so settings, favourites, autosaves and reports stay put; the Flatpak's app ID, `io.github.dinushkasam.AudioSynth`, which Flatpak would take for a new app; and the repository, the Pages project, the bucket and the database, which renaming would replace with new, empty ones. The bucket keeps v0.2.0-beta.1's `audio-synth-…` packages, and the download links take both names.

### 5.2 Feedback and crash reports

- **Help → Send feedback…:**
  - you write a message and, if you want an answer, an email address;
  - it goes to the Worker with the app's version and OS;
  - a message that can't be sent is kept and sent at the next launch.
- **Crash reports, opt-in:**
  - a panic writes a report to the data folder: the version, the OS, the panic's message and its backtrace. It holds no song, and no file path with your user name;
  - the next launch asks whether to send it;
  - Settings has Send crash reports, off until you say yes once.
- **Backtraces:** release builds keep line tables, so backtraces name the code. The task measures what that adds to the package.
- *Settled in T12.2:*
  - **Which answers end a report.** The site keeps a report on 201. 400, 413 and 415 say the report itself can never be taken, so it is dropped rather than tried at every launch, and the feedback sheet shows the site's reason, the first line of its answer: a 400 usually means the app's checks and the site's disagree. Anything else (no network, a timeout, 429, a server error, even a 404 before the site is up) keeps it for the next launch. A refused message stays in the sheet to edit.
  - **Feedback is kept before it is sent**, a file each in `Outbox/` in the data folder, written through a `.part` file. A crash or a quit mid-send loses nothing. The app checks what the site checks before Send: a message, an email address with one `@` and no spaces, and 32 KiB in all.
  - **At most 20 kept in each folder**, `Outbox/` and `Crash reports/`. Once a new report is safely written, the folder is listed again and the oldest past 20 are deleted (M12 review: before, a failed write could lose the oldest, and two writers at once could leave 21), and the feedback sheet says so, so a crash at every launch, or a site that never answers, can't fill the disk. A file's name holds the time, the process's ID and a count, so two writers at the same moment, in one process or two, never take one name.
  - **One batch at a time.** The launch's, the feedback sheet's and the crash sheet's sends wait for each other, so the app never sends one file twice at once. Two copies of the app started together may each send one kept report: a duplicate issue, not worth a lock across processes, as with the update check.
  - **Feedback during a lesson.** Beginners in a lesson are the beta's best source of feedback, so Help → Send feedback… works then too. While it is open, the lesson's or tour's card and spotlight wait unseen, and they come back where they were when it closes.
  - **What a yes means.** Send on the crash sheet sends the report and switches on Send crash reports, so later reports go at the next launch without asking. The sheet says so. Don't send deletes the report. Closing the sheet keeps it, and the next launch asks again. A crash report waits in `Crash reports/` until it is sent, so with the switch off nothing goes without a yes.
  - **What is taken out:** the home folder becomes `~`, and the user name becomes `<user>` wherever it is a whole path component, at any length, such as `/media/an/song`; on Windows both match in any case, as its paths do. The name in a sentence stays as it is. A report past 32 KiB loses the end of its backtrace first.
  - **The audio thread.** The hook writes the report inside `assert_no_alloc::permit_alloc`, so a debug build's allocation guard doesn't stop it. In debug builds, a panic on the audio thread with a formatted message (an index out of bounds, `.expect("…")`) aborts in the allocation guard before the hook runs, as std formats the message first. Release builds have no guard and always write the report. Letting a panicking thread allocate would take a second crate with `unsafe` code, which the workspace forbids, for a case only developers meet.
  - **Line tables for our own crates only:** `debug = "line-tables-only"` in the release profile, and `debug = false` for the libraries (`[profile.release.package."*"]`). A backtrace names our files and lines; a library's frames keep their names. On Linux, line tables for everything took the release binary from 75.0 to 239.2 MB (25.0 to 60.2 MB gzipped), and the tar.gz carries two builds. Our crates' alone take it to 105.5 MB: +30.5 MB, or +7.1 MB gzipped per build, so about +14 MB on the tar.gz. Stripping would take them out again. On Linux they stay in the binary, and the Flatpak keeps them (`no-debuginfo`). On macOS the release workflow puts them in a dSYM (`split-debuginfo = "packed"`), and on Windows they are in the PDB. Each package carries its file beside the app, where backtraces look for it. A Linux release build's report was checked by hand (`main.rs:77:18` and `crash.rs:43:29` named). macOS and Windows wait for a release run.
  - **No `--remap-path-prefix`.** The release runners' paths, such as `/home/runner/.cargo/registry/…`, name no one. A report from a build at home has its home folder taken out like any other path.
  - **A test crash:** `--crash-test` makes the app panic just after the hook is set, so each package's report and backtrace can be checked by hand, as the done-when asks. It is in design.md only, not in the user docs.

### 5.3 Update check

- **When:** at launch, at most once a day, the app reads `latest.json`.
- **What you see:** a newer version shows a quiet notice in the status bar, with a link to its download page. Settings can switch the check off.
- **No automatic updates.**
- *Settled in T12.3:*
  - **A failed check counts for the day.** The time is kept when the check starts, so an offline launch, a 404 or a bad file waits a day like a good answer. The site is asked at most once a day, and a broken `latest.json` can't make every launch ask again. A clock set back makes a check due.
  - **What a check sends:** a plain GET of `https://tinkertone.moonlitmedow.com/latest.json` (`https://audio-synth.pages.dev/latest.json` up to 0.2.0-beta.1), with a User-Agent of `tinkertone/<version>` (`audio-synth/<version>` then), and no cookie, account, machine ID or song; the site sees the IP address, as any website does. It follows no redirect, so it goes to no other host, and reads at most 64 KiB. It gives up after 10 s. Off in Settings, nothing is sent. The README and the switch's tooltip say so. Two copies of the app started together may both check: one extra GET, not worth a lock across processes.
  - **The notice:** "Version 0.2.0 is out", then a Download link to `https://tinkertone.moonlitmedow.com/download/`, at the end of the status bar's left side, in its plain text: no colour, no dialog. It stays for the session. A failed check shows nothing.
  - **Versions** compare by semver precedence (`semver`'s `cmp_precedence`), so `0.2.0-beta.1` comes before `0.2.0`; a version that isn't semver shows nothing. The app's version is its `CARGO_PKG_VERSION`, the workspace's `version`. The release workflow fails at once unless the tag is `v` and that version, so a release built at the wrong version can't announce itself forever.
  - **HTTP** is `ureq` over rustls, with ring's crypto and webpki-roots' certificate authorities. webpki-roots is under CDLA-Permissive-2.0, a permissive licence now accepted in `tools/about.toml`. rustls 0.23.48 deprecates ring's provider, which lacks post-quantum key exchange; the default, aws-lc-rs, is a much larger C library to build. The Linux release binary grows from 72.1 to 74.8 MB: 2.2 MB more stripped, and 1.1 MB more gzipped, as in the tar.gz.

### 5.4 Linux

- **A Flatpak bundle** beside the tar.gz. It brings its own runtime, so it runs whatever the system's glibc or PipeWire. It is given:
  - the PipeWire socket;
  - the ALSA devices, for MIDI;
  - the network, for the update check and feedback;
  - RtKit, for real-time priority.
- **The tar.gz without PipeWire's library:** today the app doesn't start where `libpipewire-0.3` is missing, since it is linked at load time. It should play through ALSA there instead. The task settles how: by loading PipeWire at run time if cpal allows it, or by a second, ALSA-only build in the package.
- *Settled in T12.4:*
  - **A second, ALSA-only build.** cpal can't load PipeWire at run time: its `pipewire` feature links `libpipewire-0.3` through `pipewire-sys`. The tar.gz carries `synth-app-pipewire` and `synth-app-alsa` (synth-app built without its default `pipewire` feature), and `synth-app` becomes a shell script that starts the first where `ldd` finds the library and the second otherwise. The second build takes the tar.gz from 29 to 53 MB. Both builds still need glibc 2.39; the Flatpak is for older systems.
  - **The Flatpak is made from the package's own files** on the Freedesktop 26.08 runtime (Flathub's newest; it installs with Ubuntu 22.04's Flatpak 1.12), not built from source in the SDK, so it is the same app as the tar.gz. App ID `io.github.dinushkasam.AudioSynth`.
  - **PulseAudio's socket too:** where PipeWire doesn't run, as on Ubuntu 22.04's desktop, the runtime's ALSA plays through PulseAudio. **Every device** (`--device=all`): Flatpak has no grant for ALSA's devices alone.
  - **No RtKit:** RtKit refuses threads named from inside Flatpak's PID namespace, so the grant would do nothing. The Flatpak plays at normal priority and says "No real-time priority" in the status bar; the tar.gz keeps real-time priority (design §8). *Accepted on 2026-12-05* (#234): the README says so, and the desktop portal's Realtime interface stays for later.

### 5.5 Signing

- **macOS:** with an Apple Developer ID, the app becomes an `.app` bundle, signed and notarized, so it opens without the quarantine step.
- **Windows:** a code-signing certificate, so SmartScreen doesn't warn.
- **Cost:** each platform starts with you approving its cost (D20).
- *Settled on 2026-12-05:* the beta ships unsigned on every platform. The README tells users how to open the packages (macOS's quarantine, Windows's SmartScreen); signing can start per platform later, as D20 says.

### 5.6 Licences

Since v0.1.0, the release packages carry `THIRD-PARTY-LICENSES.md` (README, Releases).
- New crates show up in it by themselves.
- A crate under a licence that `tools/about.toml` doesn't accept fails the release, so it gets looked at first.

## 6. Learning

### 6.1 Tiers

| Tier | Level | Lessons | In the beta |
|---|---|---|---|
| 1. First music | 0 → 20 | 10 | yes |
| 2. Songwriting | 20 → 45 | 12 | yes |
| 3. Production: sound design, mixing, loudness, arranging | 45 → 70 | 10 | later |
| 4. Further: inversions, sevenths, modes, key changes, counterpoint, swing | 70 → 90 | 12 | later |

- **Beyond tier 4** lie years of practice, listening and feedback. There, the app's job is to be a good tool with the helpers off (D14, D15).
- **For scale:**
  - Ableton's [Learning Music](https://learningmusic.ableton.com/) has 56 lessons, and ends at "Where to go from here";
  - [musictheory.net](https://www.musictheory.net/lessons) has 39 introductory and intermediate lessons.

### 6.2 Lessons

- **The Learn tab** (dockable, and listed on the start screen and in the Help menu) shows the chapters and their lessons, each with its progress.
- **A lesson is data**, like a tour (`tours.rs`), made of four kinds of step:
  - *explain:* a short text, with Listen buttons that play little example songs;
  - *do:* a task in the real app, ending when the app sees it done. Where it has a control, the control is spotlit, as in a tour;
  - *question:* a choice of answers, often by ear ("Which of these is minor?");
  - *recap:* what the lesson covered, with a link to its Learn page.
- **Checks read the song**, through the theory core (§6.3): "these three notes make C major", "the kick is on beats 1 and 3", "every note is in A minor". A step not yet done, or a wrong answer, says what to try.
- **A lesson starts on its own built-in song**, as a tour does, asking first about unsaved changes.
- **Progress** is kept as the tours' is: the most steps passed in each lesson.
- **Text:**
  - plain words, with every term explained where it first appears;
  - sharps and flats written # and b, since the app's fonts have no ♯ or ♭.

*Settled in T13.2:*

- *Real and test-only:* no lesson ships before M14. The engine is proven on a lesson that lives in the tests (`lessons::tests::sample`, a step of each kind), and `lessons::lessons()` returns none, so the Learn tab says "No lessons yet…" and points to the guided tours, while the start screen and the Help menu list no lessons. T14.1 and T14.2 add theirs to `lessons()`.
- *The engine:* lessons run on the tours' (`tours.rs`), which now runs a `Course`, a tour or a lesson, one at a time: starting either, once its song is in, ends the one under way. What they share: the step's target, its spotlight, the tab brought forward, the card with its placement, Back and Exit, Tab through the card's buttons and their tooltips, the check against `Seen`, and the progress kept by name (the lessons' under their own storage key). What lessons add: a step's kind, Listen buttons, answers and the Learn page's link on the card, a check that says what to try, and Next and Finish in place of Skip where a step ends by reading. Steps without a control have no target, and their card sits in the lower right corner without dimming the window.
- *The check API:* `fn(&Seen, &Seen) -> Result<(), Cow<'static, str>>`, of what the app sees now and saw as the step began, as a tour's is: the song, the selected track, the notes played, Plays counted, and the rest of `Seen`. The notes played (`Heard`) are the last 64 from the computer keyboard, the key strips and MIDI keyboards, each with its key and its start and end in note events, with a count of all, so a check can tell "you played a C major chord" (held together) from the same notes one after another, and "you played the scale" from the keys in order. It reads notes, written or played, through the theory core, and its `Err` is what to try ("Those notes make Am/C. Try C, E and G.", "Only G sounded at once. Hold C, E and G down together."), shown as the card's hint until it passes. A wrong answer's line is written with it.
- *Listen examples:* small songs of one track, built by a function as a template is (or read from `examples/` as the demos are), played from the engine's preview slot as the Library's previews are: the track's notes, timed by the song's tempo, with its instrument, past the song open. A new Listen or a Library preview replaces one; leaving its step, or starting the lesson again, stops it, its notes released. An example of several instruments needs more preview slots, so the examples stay one instrument each, which a test checks; a band is heard in the lesson's own song instead.
- *The Learn tab* sits beside the Library in Compose, and with the other tabs in Sound design and Mix, so every layout holds every tab; the View menu lists it. The start screen lists the lessons under the tours, a heading per chapter ("Lessons: First music"), and the Help menu a submenu per chapter.

*Settled after the beginners' run of v0.2.0-beta.1 (#255, #256):*

- *A step ends when its action is finished, and says so:* its check runs only once an edit is finished (no button held, no field being typed in), so a note dragged over the right row passes only once let go. A step done shows a tick and a line ("Done. Press Next to go on.", or a do step's own `done` line) and waits for Next; a right answer says "Right." and why (each `Answer`'s `why`, written for the right ones too), then waits; a wrong answer tried after it says why it's wrong, and the step stays done. A step already done as it begins does the same rather than being skipped. Tours behave the same, their hints now "Done once…".
- *Only the step's controls work:* its target and the controls it opens, the registry commands acting on them, Play / Stop, Loop, Undo, Redo, Help → Send feedback… (it changes nothing in the song, and a beginner mid-step is the beta's best source of feedback) and the card, whose Exit always works. The rest is dimmed and takes no input, through one gate in egui's input (`tours::Gate`) and the registry's check of each shortcut, and trying it says "During a lesson, only this step's controls work. Exit the lesson to explore on your own." For screen readers they are marked disabled and their actions dropped, scrolling included, even under an open menu or window, and Tab and Shift+Tab pass them by; a control outside the step with the focus as it begins loses it. The computer keyboard and MIDI keyboards play only for a step at a key strip or Record, and a File menu step enables only its commands. No tour or lesson starts while one runs, even during A whole song's checklist. View → Song explanation works too, as lessons point to it. Some steps need more: First notes' draw-tool step opens the grid it draws in; the two tour steps suggesting View → Layout open the View menu; Make the chorus lift opens the track list, Play the chorus harder the grid under its velocity lane, and Turn the chorus up the whole of Arrange. A Whole song's checklist steps, with no target, have free rein.
- *#254:* with the Learn tab dimmed during a lesson, another lesson can't start there while one runs, so the card over its lower rows hides nothing usable.

### 6.3 Theory core

`synth-core::theory`, with no UI, covers:
- pitch classes and intervals;
- scales: the scale helper's ten kinds;
- triads and seventh chords, with their inversions;
- naming a chord from its notes. Where names share notes, as C6 and Am7 do, the bass note decides, and the other names are offered too;
- the chords of a key, with their Roman numerals;
- guessing a song's key from its notes.

Tests check it against tables of known chords and keys.

- *Settled in T13.1:*
  - **The API:** `synth_core::theory`, plain functions over pitch classes (`u8`, 0 is C) and the scale helper's `Scale` and `ScaleKind`: `interval` and `interval_name`; `spell` and `key_name`; `Chord` (root, `Quality`, inversion) with `name`, `numeral` and `keys`, its close voicing; `name_chord`; `key_chords`; `guess_key`, `song_key` and `is_pitched`.
  - **Spelling:** with # and b, and ## and bb for double sharps and flats. A scale's own notes are written on their degrees' letters, so a seven-note key's take its key signature, each letter once (F# in G major, Bb in F major, E# in C# minor), and a blues scale's flattened fifth is a flat fifth (Bb in E blues, Bbb in Eb blues). The signature is the one with the fewest sharps or flats, so Db, Eb, Ab and Bb major, and C#, G# and Bb minor; at six each, the tonic is spelt as the scale menu spells it, so F# major and Eb minor. Pentatonic and blues keys take their major or minor scale's signature, and modes their parent major's (D Dorian has none; F# Lydian's parent is Db major, so it is written Gb Lydian). Of the notes outside the key, the one below the tonic is its leading tone (G# in A minor, C# in D Dorian, F## in G# minor, so G# minor's V is D# and its vii° F##dim); the rest are sharps in a key with sharps and flats in one with flats, and in a key with neither as the scale menu names them (C#, Eb, F#, Ab, Bb). With no key, every note is named as the scale menu names it. The scale menu itself keeps its neutral spelling for now.
  - **The chords named:** major, minor, diminished, augmented, sus4 and sus2 triads; 7, maj7, m7, m7b5, dim7 and mMaj7; and 6 and m6, which share their notes with m7 and m7b5. Symbols are written C, Cm, Cdim, Caug, Csus4, Csus2, C7, Cmaj7, Cm7, Cm7b5, Cdim7, CmMaj7, C6 and Cm6, and over their bass when it isn't the root: C/E. Notes name a chord only when their pitch classes are exactly its tones, in any octaves and doubled any number of times. Anything else (one note, two notes, a power chord, a chord with an added note, a cluster) is no chord: `name_chord` returns nothing, and its callers say "no chord" rather than guess.
  - **The bass decides:** of the chords with the same notes, the one whose root is the lowest note comes first (D F A C over F is F6, over D Dm7), and the others follow over that bass. With no root in the bass, the order is the one above, so sevenths before sixths and sus4 before sus2 (C E G A over E is Am7/E, then C6/E). The symmetric chords (augmented, dim7) are named from their bass.
  - **Roman numerals:** the degree the root is on, upper case for a major third or none and lower case for a minor one, with ° for diminished, + for augmented, ø7 for half-diminished, and the symbol's 7, maj7, 6 or sus: I ii iii IV V vi vii° in a major key, i ii° III iv v VI VII in a minor one, Imaj7 ii7 … viiø7 with sevenths. The inversion isn't in the numeral (the name has it), so I6 is the added sixth. A root outside the key is numbered by the letter it is spelt on, with the sharps or flats that set it apart from the key's note on that letter, so the name and the numeral always agree: in C major Bb is bVII, Eb bIII, F#dim #iv° and D (V of V) II; in A minor G#dim7 is #vii°7 and E major V. A key's chords are stacked in thirds from its seven notes; a pentatonic or blues key takes those of its major or minor scale, and numbers its degrees by it (Bb in E blues is bV).
  - **Guessing a key:** a profile method after Krumhansl–Schmuckler, over the scale helper's 120 keys. Each key gives each pitch class a likelihood: its tonic 4, its fifth (Locrian's diminished fifth) 2, its third 1.5, its other notes 1 and notes outside it 0.05, normalised. The notes' pitch classes count for their length, and the lowest note sounding at the last note's start counts for another tenth of the whole, since songs end at home. The key under which the notes are likeliest wins (ties to the order of the scale menu, then the lowest tonic). Within a set of notes the tonic's weight picks the mode; between a scale and a smaller one inside it, the notes outside the smaller one decide. How sure it is: the guess carries the runner-up and the margin between their mean log-likelihoods per tick of note. The Canon comes out D major by 0.216 over G Lydian, the band demo A minor by 0.103 over C major (without the final bass it would be C major: the song is Am F C G, so the ending is what says A), and the Lantern Road D Dorian by only 0.036 over D minor pentatonic: its drone holds D and A all through, and the tune's E and B, under a tenth of its notes, are what make it Dorian rather than pentatonic.
  - **Percussion:** `song_key` counts only notes that sound at their pitch (`is_pitched`): it leaves out every note on a Drums instrument, notes at velocity 0, and notes whose key and velocity no zone plays, or only a fixed-pitch zone does, as the engine picks zones (a kit's pieces, a loud fixed-pitch layer, a velocity gap). A song with no such notes has no key. Muted tracks count: they are still part of the song.

### 6.4 Drum grid

- **Where:** a tab for drum tracks, meaning a kit or any instrument whose zones play at fixed pitch.
- **Layout:** a row per piece, from the kit's keys, and a column per step: sixteenths unless the snap says otherwise, following each bar's time signature.
- **Editing:** click a step to add or remove a hit, and Shift-click for an accent (a higher velocity). The hits are the track's notes, so the Piano roll and Arrange show them, and every edit can be undone.
- **Hearing:** clicking a row's name plays its piece.

*Settled in T13.3:*

- *Where:* the tab sits beside the Piano roll in every layout, and the View menu lists it. A drum track's instrument is a kit (category Drums), has every zone at fixed pitch, or is a Classic synth Kick, Snare or Hi-hat (known by name and category). For any other track the tab says what the track plays, that it isn't drums, and to select a drum track or give this one Drums from the Library.
- *Rows:* by key, kick at the top: each key a zone plays alone (a zone of one key, or a fixed-pitch zone's root), a Classic synth drum's preview key (36, 38, 42), and every key the track has notes on, so nothing is hidden. Zones have no names, so rows take the General MIDI drum names (Kick, Snare, Closed hi-hat, Pedal hi-hat, Low tom, Open hi-hat, High-mid tom, Crash, Ride, Ride bell for the recorded kit); a Classic synth drum's row takes the instrument's name.
- *Steps:* the snap's step (1/16, 1/8, 1/32, 1/8T, 1/16T or a beat), counted afresh from each bar line in that bar's signature; Bar and Off give 16ths. A bar the step doesn't divide ends in a short step. A hit is a note one step long.
- *Velocities:* 0.7, and 0.95 accented. A step holds the notes starting within it: filled more strongly the louder they are, with a dot when nearer 0.95 than 0.7, and ringed rather than filled when they start off the step. A click removes whatever a step holds; Shift-click accents it, or takes the accent off.
- *Keyboard:* the arrows move between steps across bar lines, Space or Enter toggles, Shift with either accents; the names are buttons, so Space or Enter plays one. A name plays its drum once from the preview slot, as the Library does, past every track.
- *Undo names:* "Add hit", "Add accent", "Remove hit", "Accent hit" and "Remove accent".

### 6.5 Chord helper

- **Naming:** in the Piano roll's toolbar, beside the scale helper, the chord that the selected notes make, by name and Roman numeral.
- **Placing:** a strip of the key's chords (I to vii°). Clicking one plays it. With one picked, a click in the grid places it at the draw tool's length.
- **Inversions:** buttons turn the selected chord to its next or previous inversion.

*Settled in T13.4:*

- *Where:* one row under the Piano roll's toolbar, drawn in one place (`App::chord_helper`) so T13.5's levels can hide it whole: the chord's name, Previous and Next inversion, then the strip. The name sits under the scale helper rather than beside it, so the toolbar stays one row and the helper one piece.
- *Naming:* "C/E · I", the symbol spelt in the strip's key and its numeral there; the other names the same notes go by follow, as the theory core orders them ("or Dm7/F"). "no chord" for notes that make none, "none selected" for no notes. The tooltip explains chords, symbols and numerals.
- *The key:* the song's Scale, or without one the key `theory::song_key` guesses from its notes, captioned "Chords of C major (guessed)". With neither, the strip says "No key yet: choose one from Scale, or add notes for the app to guess it". The user changes it with Scale. Triads only: a sevenths toggle waits for tier 4's lessons.
- *Hearing and picking:* a strip chord is a focusable button ("ii Dm"). A click, or Space, plays it on the selected track's instrument from middle C up for a second, from the preview slot the Library's previews use (a new preview cuts it off), picks it and takes up the Draw tool; a second click puts it back. A picked chord that leaves the strip, when the key changes, is put back.
- *Placing:* with a chord picked, Draw's click (or drag) on an empty cell places it at the snapped position, as long as new notes are, its root on the row clicked or the nearest above with that note (`Chord::keys`), in the selected track, and selects it. Ctrl+Enter places it at the playhead's snap step from middle C up. One undo step, "Place C major".
- *Inversion:* Next and Previous inversion (Ctrl+Shift+↑ ↓) turn the selected notes as the chord they name first: in close position, the new bass the first key above the old one, or going down, within the octave below it. Each note keeps its start, length and velocity, so nothing seeks; a doubled note keeps its octaves above the lowest of its kind. Disabled, with the reason, when nothing is selected, the notes aren't a chord, or the chord would go off the keyboard. One undo step, named for the command.

### 6.6 Hints and assist levels

- **Hints** point things out and never forbid them. Each one can be dismissed for the song. Two things are marked:
  - a note outside the song's key: a ring, with the tooltip "F# isn't in C major. That's fine if you meant it.";
  - a clear clash: a note a semitone from one another track holds, on a strong beat.

  Passing notes and blue notes aren't marked.
- **Assist levels** (D15):
  - *Beginner:* hints, snap to scale and the chord strip on;
  - *Standard:* hints on, snap to scale off;
  - *Pro:* no hints, and the helpers out of the way until switched on.

  The first launch asks which to start at, and Settings changes it.

*Settled in T13.5:*

- *The key:* the chord helper's (`piano_roll::helper_key`): the song's Scale, or the key `theory::song_key` guesses, which the hint then names ("Bb isn't in G major, the key your notes seem to be in. …"). With neither, no note is outside the key.
- *Passing notes:* a note no longer than a beat, not on a strong beat, with an in-key note a step (one or two semitones) from it among the notes starting just before it and among those starting just after it. Either side counts, so neighbour notes (D C# D) aren't marked either.
- *Blue notes:* the flat third, fifth or seventh above the tonic of a key with a major third (major, Lydian, Mixolydian, major pentatonic), once the song plays at least two of the three: playing more than one of them is what makes it a blues, where one alone is more likely a slip.
- *Clashes:* a note starting on a strong beat, a semitone or a minor ninth from a note another track holds there (started then or before). Strong beats are each bar's first beat and, in a bar of four, six, eight or more beats, its middle one, in that bar's signature (`synth_core::meter`); 3/4 and 5/4 have only the first. Only notes that sound at their pitch count (`theory::is_pitched`), so drums neither clash nor are clashed with.
- *Where they show:* the Piano roll, for the shown track: a ring in the warning colour round the note, its hints under its name when pointed at, and a status-bar line on what the ring means. A quiet count sits in the toolbar ("2 hints", muted), a menu listing each hint once with how many notes it marks and a Dismiss button. Not in Arrange or the drum grid.
- *Dismissing:* by what a hint is about, its pitch classes (notes of F# outside the key; clashes of E against F), so it goes from every note it would mark. It is kept in the song (`Project::dismissed_hints`), since it says something about that song and should travel with its file, work for a song not yet saved, and survive Save as…; per song path, a demo or an untitled song would lose it. So it is an edit: one undo step, "Dismiss hint", and Show dismissed hints brings all back in another. A song that dismisses nothing leaves the field out and saves exactly as before.
- *The levels:* Beginner has Hints, Snap to scale, the chord helper and the demo songs' explanations on; Standard Hints and the explanations, with Snap to scale and the chord helper off, since the chord helper's row takes height from the Piano roll's grid; Pro none of them. Each helper keeps its own switch, which the level sets: Snap to scale in the Piano roll's toolbar, and Chord helper, Hints and Song explanation in the View menu, kept off the toolbar so it stays one row. Changing the level in Settings switches them at once; a song opened shows its explanation unless the level is Pro. The switches aren't saved: each launch starts them from the level. Snap to scale, on for beginners, still waits for a Scale.
- *Room for the chord helper (M13 review):* a beginner sees at least an octave of the Piano roll's grid at the default window. Its row can't fit beside the toolbar in Compose's 600-point Piano roll, so the window first opens at 1100×760 rather than 1100×720, and a short Piano roll's velocity lane gives way before the grid, down to 40 points, where it took a third. With Canon in D in Compose, Beginner's grid went from 127 px (9 rows) to 168 px (12), Standard's and Pro's from 165 px (11.8) to 181 px (12.9).
- *The first launch:* a sheet like the start screen's, "How much help?", shown in place of the start screen until a level is chosen, then the start screen: the level decides what the song it opens shows. × or Escape starts at Standard. The level is kept with the settings, so it is asked once, and once more for settings from before T13.5.

### 6.7 Explain this song

- **The three demo songs** explain themselves in Arrange:
  - their sections over the ruler (intro, verse, chorus…);
  - their chords, bar by bar;
  - each track's role beside its name: melody, harmony, bass or rhythm;
  - a card per section saying what is going on ("The bass plays each chord's root, then walks to the next").
- **The explanations are written by hand**, kept with the built-in demos. A test checks each written chord against the theory core's name for that bar.

*Settled in T13.6:*

- *Where they live:* a file beside each demo, `examples/<demo>.explain.json`, built into the app with the song (`start::DEMOS`): each track's roles by its name, then the sections in order, each with its name, its card's text and its bars. A song only carries one while it is the demo as opened: once saved (Save or Save as…) it is the user's own, and it goes; File → Open of the demo's file in `examples/` has none. A tour on a demo shows it too.
- *Chords:* one string per bar; a bar holding several chords shares itself equally between them ("D A Bm F#m", the Canon's chord a beat), and `-` is no chord (one or two notes, such as the Lantern Road's open D and A, or the Canon's ground bass alone), which shows as N.C. Each is written as the theory core names what sounds there. Notes outside the chord that sound with it (a passing note, a drone, a guitar note ringing over the bar line, a harmony line's added note) follow it in brackets, "F(E)", for the test alone. The test reads the written chord back through the theory core's names, checks that its tones all sound there and that the brackets hold exactly the other notes sounding, so they can't make up the chord, and names the chord's own notes with `name_chord`; a `-` has nothing in brackets and all that sounds there is no chord. The lowest of the chord's notes as it starts is its bass, as a bass on the beat is heard: the Lantern Road's bass rocking from C3 down to G2 plays C, not C/G. Where a bar's chords don't all fit, the row shows the first with "…" (or "…" alone), so a blank bar never passes for one without a chord.
- *Roles:* a track may have more than one (the band demo's piano plays the chords, then the tune too): "Harmony, melody".
- *Sections:* named as the music goes: the band demo Intro, Verse, Chorus, Ending (the chorus brings back the intro's chords with the tune at its highest); the Canon Ground bass, The canon, Three voices, Long notes, Ending; the Lantern Road Intro, First tune, Second tune, Together, Ending.
- *Drawing:* a row of sections over the ruler and a row of chords under it, 20 points each; roles under the track names (beside them where the lanes are low), in headers 152 points wide; the card in a column right of the lanes (40 % of Arrange, 180–280 points), as Arrange above the Piano roll is too short to give up its height. The card shows the section the playhead moves into, or the one clicked or reached with Tab since. Sections are buttons, the roles and the card's text take the focus, each named and with a tooltip.
- *Hiding:* View → Song explanation, or Hide on the card; each song opened shows it again.

### 6.8 The lessons

Tier 1, First music:

| # | Lesson | You | The check |
|---|---|---|---|
| 1 | Beat and tempo | listen for the beat, then make the song faster and slower | the tempo changed, and the song played |
| 2 | Bars and counting | hear 4/4 and 3/4, then switch to 3/4 | the time signature is 3/4 |
| 3 | A first drum beat | put the kick on beats 1 and 3, the snare on 2 and 4, in the drum grid | those hits are there |
| 4 | Hi-hats and groove | add eighth-note hi-hats, then accents | eight hats a bar, some accented |
| 5 | Long and short | write notes of different lengths, with a rest | three lengths, and a gap |
| 6 | High and low | find the same note an octave higher | two notes 12 semitones apart |
| 7 | Steps and the major scale | write C major up the keys | the eight notes of C major, rising |
| 8 | A melody from the scale | write eight notes in C major, ending on C | every note in key, the last one a C |
| 9 | Repeat and change | copy a bar, then change a note or two | bar 2 is bar 1 with one or two notes changed |
| 10 | Your first loop | write drums, a melody, and a bass note on each bar's root, looped | the backbeat, a tune in C major, a bar-long bass note on each root, and the loop on |

Tier 2, Songwriting:

| # | Lesson | You | The check |
|---|---|---|---|
| 11 | Minor keys and mood | turn a major melody minor | the melody is in A minor and ends on A |
| 12 | Major and minor chords | build C, F, G and Am | the four chords |
| 13 | The chords of a key | place I, IV, V and vi from the chord strip | the key's chords, by numeral |
| 14 | Progressions | play I–V–vi–IV over four bars | that progression |
| 15 | Smooth chords | choose inversions so the chords move little | no voice moves more than 2 semitones at a change |
| 16 | Melody over chords | put chord notes on the strong beats | most strong-beat notes are chord notes |
| 17 | Bass lines | play roots, then fifths and passing notes | the bass plays each chord's root as it arrives |
| 18 | Drums that fit | add a fill into each new section | a fill in each section's last bar |
| 19 | Verse and chorus | make a chorus that differs from the verse | two sections whose chords or melody differ |
| 20 | Who plays what | give each track a role | melody, harmony, bass and drum tracks |
| 21 | Building energy | raise the velocity and volume into the chorus | the chorus is louder, by velocity or automation |
| 22 | A whole song | write your own song, with a checklist | 16 bars or more, two sections and four roles |

Ear-training questions run through both tiers: higher or lower, major or minor, which progression, and whether the bass follows the chords.

*Settled in T14.1:*

- *The chapter* is "First music", so the start screen reads "Lessons: First music" and the Help menu's submenu "First music". The lessons live in `lessons/first_music.rs`, a module per chapter.
- *No Learn page yet:* a lesson's page is optional (`Lesson::page`), and the recap shows its link only with one. Tier 1's have none until T14.3 gives each lesson its page's address.
- *Songs and examples* are built by functions, as the templates' tracks are (`start::Part`, its instruments read once through `library::built_in`): the Grand piano, the recorded kit and, for lesson 10's bass, the Electric bass. Every example is one track, at 100 BPM unless it is about tempo.
- *Where the notes are:* a lesson's song opens in the Piano roll at bar 1, from half a row above C5 down, at 0.07 points a tick, so its two bars and C4 to C5, where the computer keyboard's A to K play, are in sight even in a beginner's twelve rows at 1100×760 (the grid is 559 points wide there: 1.46 bars at the default zoom, 2.08 at this one, a 16th 16.8 points wide). Lesson 10's bass may go lower. The snap goes to 1/16 as a lesson starts, since lessons 3 and 4 count the Drum grid's steps four to a beat.
- *A song replaced* by New, Open… and the like, rather than by starting a lesson, ends the lesson under way, as Exit does, keeping its progress, and hushes its example.
- *Spotlights:* the transport's Tempo field and Time signature menu, and the Drum grid, are spots of their own (`Spot::Tempo`, `TimeSignature`, `DrumGrid`).
- *The checks, where the table leaves them open:*
  - 1: the start's tempo above what it was as the step began, then below the song's 100, each heard: Play pressed in the step, or the song still playing (`Seen::playing`, added for this).
  - 2: the song is a piano waltz in threes set to 4/4, so picking 3/4 puts its bar lines on the low notes; the check is the start's time signature. Its twelve beats fill three bars of 4/4 exactly, so it ends without silent beats, and four bars of 3/4 once switched.
  - 3 and 4: bar 1 of a one-bar song, looped. The kick exactly on beats 1 and 3 and the snare on 2 and 4; then the closed hi-hat on all eight eighths, and from one to seven of them accented. A hit off the pattern is named, to click away.
  - 5: three lengths among the notes, and a gap of a 16th or more between two notes, after every note before the later one has ended. Silence before the first note doesn't count: a beginner's first note rarely starts on beat 1, so it would pass the step as it began; the step asks for a gap between two notes.
  - 6: two keys played one after the other 12 apart, then two notes 12 apart written (the song's C4 and the C5 the step asks for).
  - 7: C major rising from a C to the C above, first played (`Heard::keys`, added for this: the keys in the order they went down), then written as exactly eight notes, none starting together.
  - 8: eight notes or more, every one in C major, none starting together, the last a C. The song's Scale is C major, so snap to scale (on at Beginner) keeps drawn notes in it and the hints ring any outside it; the lesson works at every level. The step opens Snap to scale, so it can be switched on at any level, as the step says.
  - 9: one or two notes changed, counted as the notes (their key, length and start in the bar) that either bar has and the other lacks. Bar 1's idea ends on the bar line, so Select all and Duplicate copy it to bar 2.
  - 10: two bars, their roots given (C, then F) and explained there. On the Drums track, bar 1's kick on beats 1 and 3 and snare on 2 and 4, as lesson 3 checks them, hi-hats optional; a tune of four notes or more, all in C major, a note outside it named as in lesson 8; a bass note on each root at its bar's start, in any octave, a bar long. Loop comes back over the song's two bars, and the check is all three tracks holding notes with Loop on.
- *A lesson's last Play step* (in both tiers) first reruns the check of the lesson's goal, its last edit step's or the steps' together, and only then asks for Play, so work undone after Next is caught. Only Play, Loop, Undo and Redo work in that step, so only Undo or Redo changed the work, and it says to press either to bring it back, rather than naming a control it refuses; lesson 10's Loop, which works there, keeps its own line.
- *Words:* plain, each term explained where it first appears (beat, tempo, BPM, bar, time signature, kick, snare, hi-hat, eighth note, accent, groove, note length, rest, semitone, sharp (#) and flat (b), octave, step, scale, melody, loop, root); every wrong answer and unmet check says what to listen for or do, naming the beat, note or row.

*Settled in T14.2:*

- *The chapter* is "Songwriting", after First music in the Learn tab, the start screen and Help. The lessons live in `lessons/songwriting.rs` and reuse First music's song builders. Each has its slug, and links no Learn page until its page is written.
- *Each lesson sets the app up* (`lessons::View`): the Piano roll's top key, how many bars fit across, new notes' length, the snap at 1/16, and the chord helper shown where a lesson needs its strip or inversions (13 and 15), at every assist level, as the step says. *Changed in the review of #252:* what it sets goes back once the lesson ends, however it ends, and the chord helper is an overlay while the lesson runs, the user's own switch left as it was.
- *Chords are read as sounding:* at each tick a note starts, the keys sounding then, named by the theory core in any inversion and octave. Lesson 12 accepts the four chords anywhere; 13 the four numerals anywhere; 14 each bar's chord as its first note starts.
- *The checks, where the table leaves them open:*
  - 11: A major and A minor are named parallel keys (one home note), and C major A minor's relative (the same notes). The Scale is set to A minor first, so the hints ring the three sharps, then every note in A minor (natural minor: G# is out, as the lesson teaches) and the last an A. That step first checks the key is still A minor, so an Undo back to A major is caught, and Redo suggested.
  - 12: lowest-to-highest voicings that keep the four chords between C4 and B4 are suggested, since a beginner's Piano roll shows twelve rows: F as C4 F4 A4, G as D4 G4 B4, Am as C4 E4 A4, which also introduces a chord's notes in any order.
  - 15: the voices of two chords are paired lowest to lowest; each moves 2 semitones or fewer, and the chords stay I–V–vi–IV with three notes each.
  - 16: strong beats are beats 1 and 3 of 4/4, as the hints count them (in 3/4 only beat 1, as the step says); a melody note sounding on each of bars 1 to 4's eight, started or held, the higher of two counting, and more than half of them notes of the chord sounding on the Chords track. A strong beat with no chord under it is an unmet check, not a fit.
  - 17: a bass note at each bar's start on the root of the chord the Chords track plays there, in any octave; then four or more notes between the roots, which stay. A bar with no chord the theory core names is an unmet line rather than skipped.
  - 18: a fill is three or more snare or tom hits (the General MIDI snares and toms) in a bar's beats 3 and 4, in each section's last bar (2 and 4), the sections named by the song's explanation. The fill example (snare, then the toms, and a crash on the next bar) depends on the kit's balance, set in #253.
  - 19: the chorus (bars 3 and 4) differs from the verse in two or more melody notes (key, length and place in its two bars), or a chord on the Chords track whose root or quality differs, both sides being named chords (so an inversion, or a deleted chord, doesn't count); the explanation leaves the chords unwritten, as they may change.
  - 20 and 22: roles are read from what each track plays, not from its name, so any track may take any role: rhythm (four or more unpitched notes), harmony (a chord the theory core names), bass (one note at a time, more than half below G3), melody (four or more one at a time, more than half from C4 up).
  - 21: two steps, one for each tool: the chorus's notes 0.1 or more louder in velocity on average, then volume automation 3 dB or more higher at bar 3 than at bar 1, the second step checking the first still holds. The plan's "by velocity or automation" became both, so the lesson teaches each, and a card over Arrange's lanes would otherwise have hidden the automation route.
  - 22: a checklist of three steps without a spotlight, since they use every tab: four roles; two four-bar blocks of pitched notes that differ in two or more notes, the blocks cut at the song's own bars, in its time signature; and the song 16 bars long or more, with something sounding in every bar from 1 to 16, held notes included.
- *Explain this song* in lessons 18 to 21: the lesson's song carries an explanation, as a demo's (sections, chords, roles), while it is the lesson's song.

### 6.9 Learn pages

- **What:** a page per lesson, a glossary and a start page, written in Markdown in `site/` and built with mdBook.
- **Audio examples** are exported by the app from the lessons' example songs, in OGG once T11.1 is done, so they sound like the app.
- **Links:** each page names its lesson (Learn → chapter → lesson), and each lesson links its page.
- **Deploying:** a workflow builds the site and deploys it to Pages on every change to `site/` on main.

*Settled in T14.3:*

- *Tier 1 first:* the start page, the glossary and First music's ten pages. Tier 2's pages come with T14.2's lessons, which wait for the beginners.
- *Addresses:* each lesson has a `slug`, and its page is a folder of its own, `site/src/learn/<slug>/index.md`, at `https://tinkertone.moonlitmedow.com/learn/<slug>/` (`https://audio-synth.pages.dev/learn/<slug>/` before #259), with its examples' files beside it. The glossary is `/learn/glossary.html`, the start page `/learn/`. A test fails when a lesson has no page under its slug, or an explanation's example no file.
- *The app's links waited* until the site was live, since tier 1's beginners would have met a recap link that doesn't open. First music's went on once it was (2026-12-10), while Songwriting's lessons, their pages not yet written, linked none; with tier 2's pages, `lessons::lessons()` sets every lesson's `page` from `address(slug)`.
- *The pages explain the ideas, not the steps,* in the lessons' words and definitions, so a beginner meets one vocabulary; each names its lesson and how to start it, and ends with its words, linked to the glossary. No page links outside the site.
- *Tier 2* (Songwriting's twelve pages) is a part of its own in `SUMMARY.md`, `# Songwriting` between First music and Words, so the Learn panel lists it as a group and its pages link each other, not First music's. Its glossary terms join the one glossary, in its order; Root and Rhythm, which tier 1 defined for a bar and a tune, now say what they mean for a chord and a band's role too, Root linking the page on chords. Every lesson now links its page, so the test needs a page for each.
- *Examples:* each explanation's Listen examples, not the questions' (they would give the answers away): tier 1's 28 OGG files, 2.72 MB, and tier 2's 25, 3.71 MB. Lesson 22 has no Listen examples, so its page has none. An ignored test writes them through Export audio…'s render and encoder (`cargo test -p synth-app learn_examples -- --ignored`), byte for byte the same each run. They play as Export audio… renders the example song, with its track's gain and reverb, where the Listen button plays the track's notes alone from the preview slot.
- *The link check* is a Node script over the built book (`npm run check-links`), offline: each link resolved as a browser would, against its page's `<base>`; files, Functions' paths and anchors, the site's own address counting as the site; no links off the site from the Learn pages, of any scheme; and the start page and every page the contents list built. It takes under a second, so Site runs it after the build.

## 7. Verification

- **Instruments:**
  - each build's report, zone by zone;
  - the onset test (§2.1) and the Library's level test;
  - your listening.
- **Time and automation:**
  - a song with one tempo renders bit-identically to today;
  - a tempo change moves notes to the samples the tempo list gives;
  - automation reaches each point's value exactly at its sample;
  - MIDI round trips keep tempo and signature changes;
  - each edit undoes;
  - `process` still allocates nothing.
- **Sharing:**
  - each format decodes to the WAV render (FLAC exactly; MP3 and OGG within their codec's error);
  - each exports byte-identically twice;
  - the stems add up to the mix before the master, within float error.
- **Getting the app:**
  - the Worker's own tests;
  - the app's tests against a stand-in server;
  - each platform's package, run by hand: the update notice, the Flatpak, and Linux without PipeWire.
- **Learning:**
  - the theory core against its tables;
  - UI tests for the drum grid, the chord helper, the hints and the assist levels;
  - a test per lesson that drives it to its end and checks the help a wrong answer gets;
  - a link check on the site.
- **Each milestone ends with a code review**, as before.

## 8. Risks

| Risk | Mitigation |
|---|---|
| The new recordings don't analyse as well as the MVP's | Each set is built and measured within its task, and its misses name their limits, as in #172 |
| jRhodes3d's licence changed on 2026-11-22 | The lock pins a commit from after the change, and `library/` keeps a copy of the licence |
| Tempo changes touch timing everywhere | One conversion, in synth-core; songs with one tempo stay bit-identical, checked by the null test |
| Automation makes exports differ | The engine plays it, block by block; the UI never does |
| C code in the build (vorbis_rs) | Only the release workflow builds for Windows and macOS, so a draft release runs once the crate is in |
| Young pure-Rust encoders | MP3 first passes a comparison with LAME; otherwise LAME, as a library (T11.1: LAME) |
| Lessons that confuse beginners | Beginners try tier 1 before tier 2 is written |
| Hints that nag | Only out-of-key notes and clear clashes, each dismissible, and none at Pro |
| Lessons breaking as the app changes | A test drives each lesson to its end |
| Costs | Each platform is signed once you approve its cost, and Cloudflare's free tier comes first |
| Privacy | Crash reports are opt-in, feedback is sent only by you, and neither carries a song or a user name |

## 9. Milestones

| Milestone | Tasks |
|---|---|
| M9 Instruments | T9.1 notes that speak on time (#174) · T9.2 electric bass · T9.3 pipe organ · T9.4 cello · T9.5 trumpet · T9.6 electric piano · T9.7 demos and templates take the new instruments |
| M10 Time and automation | T10.1 tempo changes · T10.2 time-signature changes · T10.3 automation in the engine and files · T10.4 automation lanes |
| M11 Sharing | T11.1 MP3, FLAC and OGG export · T11.2 stems |
| M12 Getting the app | T12.1 Cloudflare: site, downloads and the Worker · T12.2 feedback and crash reports · T12.3 update check · T12.4 Linux: a Flatpak, and running without PipeWire · T12.5 signed packages |
| M13 Learning tools | T13.1 theory core · T13.2 lessons engine and Learn tab · T13.3 drum grid · T13.4 chord helper · T13.5 hints and assist levels · T13.6 Explain this song |
| M14 Lessons | T14.1 tier 1 lessons, tried by beginners · T14.2 tier 2 lessons · T14.3 Learn pages · T14.4 beta exit check |

- **Order:**
  - M9 to M12 can run side by side.
  - The drum grid follows time-signature changes (T10.2), and lesson 21 uses automation (T10.4).
  - The Learn pages need the site (T12.1) and OGG export (T11.1).
- **Each milestone ends with a code review.**

## 10. Later

- **A singing voice and choirs**, dropped for now on 2026-12-03. Sung vowels look possible with the engine, but no free recordings cover a choir, and words would need a singing synthesizer.
- **Lessons of tiers 3 and 4** (§6.1).
- **More instruments:**
  - a double bass: Karoryfer's Meatbass for bowed notes (CC0), and Iowa's for plucked ones;
  - a Hammond-style organ, designed by hand (its drawbars are harmonics);
  - the trumpet's mutes (VSCO 2 CE);
  - the pipe organ's quiet registration.
- **Exports and time:** Opus export, automation beyond volume and pan, and tempo ramps.
- **Known limits:** the MVP's 30 zones (#172), M9's 30 (#216), and the noise measure's frames (#168).
- **As in the MVP:** physical modelling, sample playback, recording audio, plugins, a web build and notation.
