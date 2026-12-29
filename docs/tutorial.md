# Tutorial

A first tour of TinkerTone: play notes, shape a sound, write a phrase and loop it. Start the app with `cargo run -p synth-app` (it builds the program `tinkertone`; see the [README](../README.md) for the prerequisites).

The first time, the app asks **How much help?** and offers three levels:

- **Beginner**: hints ring notes that may sound wrong, **Snap to scale** keeps new notes in the song's key (its set of notes) once you choose one from **Scale**, the chord helper offers the key's chords, and the demo songs explain themselves;
- **Standard**: hints and the demo songs' explanations, but notes go where you put them and the chord helper waits until you switch it on, leaving the piano roll more room;
- **Pro**: every helper off until you switch it on.

Pick one; × or Escape starts at Standard. **File → Settings…** changes it any time, and each helper keeps its own switch (section 4).

Then the app opens on the **start screen**:

- **New song** starts from a template: **Empty** (one track), **Piano solo**, **Classical trio** (piano, violin and flute), **Folk band** (flute, guitar, bass and drums) or **Band** (piano, guitar, bass and drums). Click a card, set the tempo, time signature and length, and press **Create**. Each track is named for its part, with its instrument, level and reverb ready.
- **Demo songs** opens one of the three demo songs (§10) as a new song under its own name, to play and change. It has no file yet, so **Save** asks where to keep it.
- **Recent** lists the songs you opened or saved last: click one to open it, or **Open…** for another file.
- **Guided tours** lists five short tours, each with how many of its steps you have done: **First notes**, **Shape a sound**, **Build a song**, **Mix and export** and **Play in from a MIDI keyboard**. Click one to start it; the **Help** menu lists them too. Under them, **Lessons: First music** lists the first ten lessons (below).
- If the app closed before a song was saved, a notice at the top offers the copy it kept (§6).

Close it with its × or Escape to start with one empty track. **File → Start screen** brings it back. Tab moves through its controls, and Enter or Space presses the one ringed in the accent.

A guided tour starts on a new song (Mix and export on a copy of Canon in D), asking first about unsaved changes, as New does. The window dims except the control a step is about, scrolling it into view if it is out of sight, and a card beside it says what to press or click. Once you have done what it asks, and let go of the mouse, the card shows a tick and says so, and **Next** moves on when you're ready; **Back** goes to the step before, **Skip** past one you'd rather not do, and **Exit** ends the tour. While a step runs, only its own controls work, with **Play / Stop**, **Loop**, Undo and Redo (Ctrl+Z, Ctrl+Shift+Z) and **Help → Send feedback…**; the rest of the window is dimmed, and trying it says so on the card. **Exit** to explore on your own. A step that needs another tab brings it forward. Sound and the Mixer have more room in **View → Layout → Sound design** and **Mix**.

The **Learn** tab, beside the Library, lists the lessons by chapter, each with how many of its steps you have done; **Help → First music** and the start screen list them too. A lesson runs like a tour, on its own song: some steps explain, with **Listen** buttons that play a short example; some ask you to do something in the song, and the card says what to try until it is done, then that it's done; some ask a question, often by ear: a wrong answer says what to listen for, and the right one why it's right; the last sums up what the lesson covered, with a link, **Read more on the Learn page**, to the lesson's page on [the Learn site](https://tinkertone.moonlitmedow.com/learn/), which explains its ideas with examples to listen to. **Next** moves on from a step you read, and **Finish** ends the lesson. As in a tour, only the step's controls work while it runs, and each step waits for **Next**. **Exit** ends a lesson any time; the Learn tab keeps how far you got.

**First music** takes you from never having written a note to a loop of your own, in ten lessons, each a few minutes long:

1. **Beat and tempo:** feel the beat, then make a song faster and slower with the **Tempo** field.
2. **Bars and counting:** count bars of four and of three, then switch a waltz to 3/4 with the **time signature**.
3. **A first drum beat:** the kick on beats 1 and 3 and the snare on 2 and 4, in the **Drum grid**.
4. **Hi-hats and groove:** eighth-note hi-hats, then accents (Shift-click).
5. **Long and short:** notes of different lengths in the **Piano roll**, with a rest.
6. **High and low:** higher or lower by ear, then an octave, played and written.
7. **Steps and the major scale:** half and whole steps, then C major, played on your keyboard's A to K and written.
8. **A melody from the scale:** a tune of eight notes in C major that ends on C.
9. **Repeat and change:** copy a bar, then change a note or two.
10. **Your first loop:** drums, a tune and a bass note on each bar's root, looped.

They work at every help level; at **Beginner**, Snap to scale keeps the melody of lesson 8 in its key.

**Songwriting** follows, for when you've finished First music:

11. **Minor keys and mood:** turn a melody from A major to A minor.
12. **Major and minor chords:** build C, F and G major and A minor.
13. **The chords of a key:** place I, IV, V and vi from the chord strip.
14. **Progressions:** write I–V–vi–IV over four bars.
15. **Smooth chords:** turn chords into inversions so they move little.
16. **Melody over chords:** put chord notes on the strong beats.

17. **Bass lines:** play each chord's root, then fifths and passing notes.
18. **Drums that fit:** add a fill at the end of each section.
19. **Verse and chorus:** make a chorus that differs from the verse.
20. **Who plays what:** give the band a bass line and a melody, four roles in all.
21. **Building energy:** make the chorus louder, by velocity and by volume.
22. **A whole song:** write a song of 16 bars, two sections and four roles.

Lessons 13 and 15 show the chord helper's row whatever your help level. Lessons 18 to 21 show their sections or roles in Arrange, as the demo songs do (**View → Song explanation**).

The window has four parts:

- **the transport bar** along the top: the File, Edit, View and Help menus, the project's name, the Play / Stop and Loop buttons, tempo, the time signature, the loop's start and end, the song's length, snap, and the master gain and meter. In a narrow window it takes two rows;
- **the track list** on the left: the song's tracks and their mix;
- **the dock** in the middle, holding six tabs:
  - **Arrange**: every track's notes on one timeline;
  - **Piano roll**: the selected track's notes;
  - **Drum grid**: a drum track's hits, a row per drum;
  - **Sound**, the instrument editor: the sound of the selected track;
  - **Mixer**: every track's mix, the effects returns and the master;
  - **Learn**: the lessons, by chapter;
- **the status bar** along the bottom: the audio device and what plays it (on Linux, PipeWire, or ALSA where PipeWire doesn't run), the callback load, the voices sounding, and which octave the computer keyboard plays. When a newer version of the app is out, it says so ("Version 0.2.0 is out"), with a **Download** link that opens the download page in your browser. Nothing updates by itself.

The dock starts with Arrange above the Piano roll, and the Drum grid, Sound and the Mixer as tabs beside the Piano roll; on the right, the Library, with Learn as a tab beside it. You can rearrange it:

- drag the gap between them to resize;
- drag a tab near the edge of a pane to split it, or into a pane to join it;
- close a tab with its ×.

The **View** menu shows closed tabs again, offers ready-made layouts (**Compose**, the one the app starts in; **Sound design**, with Sound above the Piano roll; and **Mix**, with the Mixer above Arrange) and **Reset layout**, shows or hides a demo song's explanation (**Song explanation**, section 10) and the piano roll's **Chord helper** and **Hints** (section 4), and zooms the whole window (Ctrl+= and Ctrl+−). The layout and zoom are kept for the next time. A layout kept from before Arrange, the Mixer, the Drum grid or Learn existed doesn't show it: **View → Arrange**, **View → Mixer**, **View → Drum grid**, **View → Learn** or **Reset layout** brings it in. **Help** starts the guided tours and the lessons, shows the shortcut overview, opens this tutorial and shows the app's version and credits, among them the recordings the Library's instruments are measured from and their licences.

**File → Settings…** (Ctrl+,) chooses where the sound goes (the output device, listed by what plays it, as the status bar names it; its sample rate; and its buffer size: smaller buffers answer the keys sooner, larger ones are safer from dropouts), which MIDI keyboards play, switches the computer-keyboard piano off or on, sets the **Assist** level (Beginner, Standard or Pro, which switches the helpers at once) and sets the look: the theme, the accent colour, the UI scale and **Reduce motion**. Last, **Check for updates** (on at the start) lets the app ask its website for the newest version at launch, at most once a day; off, it sends nothing. Changes apply at once, even while a song plays, and are kept for the next time. If the device you chose is unplugged, the app plays through the default one and says so in the status bar.

**Help → Send feedback…** writes to the app's developers: your message and, if you want an answer, your email address. The sheet shows what goes with them: the app's version and your system, nothing else. If it can't be sent now, it's kept and goes the next time the app starts. If the app ever closes unexpectedly, the next launch shows the report it wrote, the error's message and its backtrace (where in the app's code it stopped), and asks: **Send** or **Don't send**. Nothing goes without a yes. Saying Send also switches on **Send crash reports** in Settings, so later reports go without asking; switch it off there to be asked again. In the report's file paths, your home folder becomes `~` and a folder named just as your user name `<user>`, but your name inside a longer folder name stays. At most 20 reports of each kind wait to be sent. The site sees your IP address, as any website does, and keeps reports in its database and as issues in a private GitHub repository until deleted by hand: the [privacy page](https://tinkertone.moonlitmedow.com/privacy.html) says more.

Rest the pointer on any control to see what it does and its shortcut; on a greyed-out control, it says why it can't be used now. Over the Piano roll, Arrange and the curve editors, the right of the status bar says what you can do there. A view with nothing in it yet says what to do, in grey text in its middle: an empty Piano roll says "Click to add a note, or press 2 for the draw tool", and a song with no notes suggests starting from a template, with a **Start screen** button. The text goes once there are notes, and clicks go through it. The menus show each command's shortcut, and **Help → Shortcut overview** (Ctrl+/) lists them all, grouped, with the computer-keyboard piano's keys; Escape closes it:

| Command | Keys |
|---|---|
| Play / Stop | Space |
| Record; Metronome | Ctrl+R; Ctrl+M |
| Loop on or off; loop start or end at the playhead | Ctrl+L; Ctrl+[ and Ctrl+] |
| New, Open…, Save, Save as…, Export audio… | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+E |
| Settings… | Ctrl+, |
| Zoom in, Zoom out, Actual size | Ctrl+= (or Ctrl++), Ctrl+−, Ctrl+0 |
| Undo, Redo | Ctrl+Z; Ctrl+Shift+Z or Ctrl+Y |
| Cut, Copy, Paste, Duplicate, Select all | Ctrl+X, Ctrl+C, Ctrl+V, Ctrl+D, Ctrl+A |
| Delete the selected notes (or the selected bars in Arrange), or else the note under the pointer | Delete or Backspace |
| Nudge notes by the snap step; move them a semitone; an octave | ← →; ↑ ↓; Ctrl+↑ ↓ |
| The Piano roll's tools: select, draw, erase | 1, 2, 3 |
| The selected chord's next or previous inversion; place the chord picked at the playhead | Ctrl+Shift+↑ ↓; Ctrl+Enter |
| Shortcut overview | Ctrl+/ |

While you type in a text field, only the shortcuts with Ctrl work, so a space or a Delete goes into the text, and Ctrl+Z takes back typing in the field.

**Edit → Undo** takes back the last change to the song, and names it ("Undo Add note", "Undo Move 4 notes"); **Redo** makes it again. A whole drag, slider move or rename is one step, and the last 200 steps are kept. Selecting, zooming, scrolling and playing aren't changes to the song, so Undo leaves them alone. **New** and **Open…** start a fresh history.

## 1. Play notes from the computer keyboard

Keys are matched by position, so this works on any keyboard layout:

```
 W E   T Y U        black keys: C# D#  F# G# A#
A S D F G H J K     white keys: C D E F G A B C
```

- **A** plays C of the current octave (C4 to start) and **K** the C above it.
- **Z** and **X** move down and up an octave; the status bar shows the range.
- The keys you hold light up on the piano roll's key strip.
- Notes keep playing while you edit the sound, so you hear every change as you make it.

The computer keyboard does nothing while a text field (such as the instrument name) has focus. Click anywhere else to give it back.

### A MIDI keyboard

Plug in a USB MIDI keyboard and play: it plays the selected track's sound, as loud as you strike the keys, and its sustain pedal holds notes until you lift it. Its keys light up on the key strip too.

**Settings → MIDI input** chooses which keyboards play: **All devices** (the start), each one as soon as it is plugged in; one keyboard by its name; or **None**. Below it, the window says which are playing now.

## 2. Pick a sound

Sounds come from the **Library**, on the right of the window (or **View → Library** if you closed it). It lists every instrument by category: Keys, Strings, Woodwinds, Brass, Guitars, Bass, Drums, Classic synth (the nine sounds the app began with: Organ, Chip square, Piano-ish, Bowed string, Flute, Bass, Kick, Snare and Hi-hat) and My instruments (the ones you saved).

- **Click** an instrument to hear it: it plays a short phrase, a few notes in its range, or a drum groove for a drum kit. Its row says *Playing*, with a stop button. Trying never changes your song.
- **Double-click** it to give the selected track its own copy, or **drag** it onto a track: its row in the track list, its lane in Arrange (its name or anywhere along it), or its strip in the Mixer. **Use on …** at the bottom does the same for the instrument you clicked last. Each is one step that **Edit → Undo** takes back.
- **Type in the search field** to find an instrument by name, and click the **star** beside one to make it a favourite. The star button beside the search field lists only your favourites, and they stay starred next time you open the app.
- Folding: click a category's name to fold it away. A wider Library (drag the gap beside it, or drag its tab into a pane of its own) shows a sidebar of categories beside cards.
- **Drums** is a kit recorded from real drums (VCSL), on the General MIDI drum keys: kick on C2, snare D2, toms A2 and C3, closed, pedal and open hi-hat F♯2, G♯2 and A♯2 (a closed or pedal hi-hat cuts an open one short), crash C♯3, ride D♯3 and its bell F3. Harder notes play louder recordings, and no two hits sound quite the same. A beat on it sounds about as loud as a tune on the other instruments. A song saved with v0.2.0-beta.1 or earlier keeps the quieter kit it was saved with: give its drum track **Drums** from the Library again to bring it up.

The sound itself lives in the **Sound** tab, beside the Piano roll: click its tab, or choose **View → Layout → Sound design** to see it above the Piano roll while you work on it. It shows the selected track's instrument. If the pane is too short for all of it, everything above the audition strip scrolls.

Along the top are the track's colour, the instrument's name (click it to rename), its category (click it to choose another), how many zones it has and its track, then three buttons:

- **Open…** and **Save as…** read and write an instrument as a JSON file, so you can keep your own sounds. Both start in the *My instruments* folder of the app's data folder (where it keeps its settings and autosaves, under `~/.local/share/` on Linux), and what you save there appears under **My instruments** in the Library. (Whole songs go through the File menu; see section 6.)
- **Pick from Library** brings the Library forward with its search field ready.

## 3. Shape the sound

An instrument is made of **zones**: each plays its own sound over some keys and velocities. Below the zone map, the **Waves**, **Partials**, **Noise** and **Envelopes** sections edit the sound of the zone you picked; the **Instrument** card on the right sets what all the zones share. Click a section's title (by its chevron) to fold it away and give the others its room; click again to open it.

### The zone map

The map runs the keyboard across (C3 to C8, or wider if the instrument needs it) and velocity up, from soft (pp) to loud (ff). Each zone is a block; where two velocity layers overlap they crossfade, shown hatched, and each zone's root key is dotted. Init and the presets have one zone over every key and velocity.

- **Click** a zone to edit it. Its sound shows below, and the audition strip plays it.
- **Drag its left or right edge** to move its keys. Every velocity layer over those keys moves with it, and a zone touching that edge follows.
- **Drag its top or bottom edge** to move its velocities. Pulling a layer into the next one makes a crossfade.
- **Right-click** a zone to split it exactly where you point (**Split at G4**, **Split at velocity 64**) or merge it with a neighbour.

The bar above the map holds the selected zone's settings:

- **Keys** (such as `G4–A4`), **Root** (the key its sound was made at, such as `G#4`) and **Velocity** (0 to 127, such as `45–95`): type and press Enter;
- **Fixed pitch**: every key plays at the root key, as drums do;
- **Choke** (None, 1–16): a new note in a zone of the group fades the track's other notes in it, as a closed hi-hat cuts an open one;
- **Split key** and **Split velocity** cut the zone in two in the middle; both halves keep its sound, ready to change one;
- **Merge** joins it with the zone on the left or right, or the softer or louder layer; the joined zone keeps this zone's sound.

Zones may leave gaps (a note there doesn't sound), and layers over the same keys may overlap to crossfade, as long as one doesn't reach both softer and louder than the other, but no other overlap is allowed. An edit the rules don't allow is refused, and the field or menu says why.

### Curve editors

Every curve in the view (a keyframe's cycle and every envelope) is edited the same way:

| To | Do |
|---|---|
| add a point | double-click on the curve |
| move a point | drag it |
| bend a curve | drag a bezier handle (the hollow dots) |
| delete a point | right-click it → Delete point (the first and last points always stay) |
| make a segment straight, curved or a step | right-click the segment: Linear, Bezier or Hold |
| snap while dragging | hold Shift |
| zoom in or out around the pointer | Ctrl + wheel (up to 64 times) |
| scroll along while zoomed in | wheel or Shift + wheel |
| see the whole curve again | Fit |

While you hover or drag, a readout by the pointer shows the value there, such as `0.250 s · 0.80`. The wave editor's toolbar has zoom out, the zoom as a percentage, zoom in and **Fit**. A curve analysed from a recording can have hundreds of points: they show as small dots until you zoom in far enough to grab one.

### Waves: keyframes and the morph

A zone's tone comes from up to 16 waveforms, called **keyframes**, shown as small pictures at the left of the Waves section (in two rows past eight). The large editor shows one cycle of the selected keyframe. The note's pitch sets how often this cycle repeats, and its shape sets the tone: smooth shapes sound soft, sharp corners and jumps sound bright.

- **Click** a picture to show that keyframe in the editor.
- **Right-click** it for **Sine**, **Triangle**, **Saw** or **Square**, **Duplicate keyframe** (the easiest start for a variation) and **Delete keyframe**. **+** adds a sine. A zone has 1 to 16 keyframes.
- On its own, a single wave sounds the same from start to end of a note, like an organ or a chip tune. With two or more, the **Morph** envelope below the pictures blends between them over each note: at the bottom you hear keyframe 1, at the top the last one, and in between a mix of the two neighbours. So a note can start bright and turn mellow, the way real instruments change.
- **Level**, in the section's header, sets how loud the keyframes are against the partials and noise (0 for noise only, as in the Hi-hat).
- **Fine tables**, beside it, matter for high notes only. Off, the keyframes keep one table per octave, so a high note plays as few as half the overtones that fit under half the sample rate: from about G6 up, 7 of 14. On, they keep a table for each count of overtones under 32, so the note plays them all. The Library's high violin and piano zones use it.

The presets use keyframes like this:

| Preset | Keyframes | Morph |
|---|---|---|
| Piano-ish | bright → round → near-sine | over 1.5 s, so the note mellows as it decays |
| Bowed string | duller → brighter | over 0.4 s, as the bow bites |
| Flute | breathier → rounder | over 0.3 s |
| Bass | pulse → rounder | over 0.25 s, a plucked attack settling |

The others have one keyframe, so their Morph envelope has no effect.

To try it: pick **Init**, right-click keyframe 1 → **Duplicate keyframe**, then right-click keyframe 2 → **Saw**. In the Morph lane, drag the last point up to the top. Each note now starts as a triangle and turns into a saw.

### Harmonics: a wave as its overtones

A keyframe can also be kept as its harmonics: the level of each overtone, up to the 512th, instead of a drawn cycle. **Curve | Harmonics**, above the editor, shows which it is; choosing the other converts it.

- **Harmonics** shows a bar per harmonic, harmonic 1 at the left. A bar's height is its level in dB against the strongest harmonic: the top is as loud as the strongest, and the bottom (−60 dB) is silent.
- **Drag** across the bars to set their levels; one drag can sweep across several. A click sets one bar. While you hover or drag, a readout by the pointer shows the harmonic and its level, such as `harmonic 3 · -9.5 dB`.
- **Fit** shows harmonics 1 to 64. The **wheel** scrolls along them, up to 512, and **Ctrl + wheel** zooms between 8 harmonics and all 512. The view stays put when you pick another keyframe, so you can compare them.
- **Curve** turns harmonics back into a drawn cycle, with as few points as keep the sound within 0.5 dB, so you can edit it with points again.

To try it: pick **Init**, choose **Harmonics**, and drag the bar of harmonic 2, which a triangle doesn't have, up to about −10 dB. The note gains an overtone an octave up.

### Partials: overtones of their own

Struck strings, bells and drums have overtones that aren't whole harmonics and die away at their own speed. **Partials** adds them; its switch, in the section's header, turns them on (one partial an octave up) or off.

- Each partial is a bar at its **ratio** to the note's pitch (2 is an octave up, 2.76 a little below a twelfth), as high as its level. The grid marks the whole harmonics.
- **Drag** a bar: left and right set its ratio, up and down its level; Shift keeps it to whole harmonics. **Double-click** an empty place to add one there, and **right-click** a bar to delete it.
- **Click** a bar to select it; the fields below set its **Ratio**, **Level**, **Attack** (how long it takes to sound) and **Decay** (how long it takes to die away).
- A piano string's overtones fall fast at first, then slowly: the quick first sound, then the long aftersound. **Knee** gives a partial that second stage: once it has fallen that many dB below its peak, it dies away over **Decay 2** instead. A new knee starts with Decay 2 equal to Decay, so nothing changes until you set Decay 2; a knee of 0 turns the second stage off. The recorded piano, guitar and drums use it where it follows their recordings better.
- A piano's unison strings, and the two ways a guitar string swings, beat: the overtone swells and dips a few times a second. **Beat** adds a second sine that many Hz above the partial (up to 50), so the two beat that many times a second; 0 takes it away. **Beat level** sets how loud the second sine is against the partial (the louder, the deeper the dips), **Beat decay** how long it takes to die away on its own (where it dies sooner than the partial, the beat fades and the partial carries on), and **Beat phase** where the beat starts (180° starts it at a dip). A new beat starts 6 dB under the partial, dying away with it. The recorded piano, guitar and drums use beats where they follow their recordings better.
- A sound has up to 64 partials.
- The **Level** lane shapes all the partials together over each note.

### Noise: breath, bow and hiss

**Noise** adds filtered noise for breath, bow, hammer or drum sounds; its switch, in the section's header, turns it on (one band around 2 kHz) or off. Up to eight **bands** each filter their own noise, drawn as what they let through from 30 Hz to 20 kHz.

- **Drag** a band's handle: left and right set its frequency, up and down its level.
- The **wheel** over a band sets how narrow it is (its Q).
- **Right-click** a band to choose Low-pass, Band-pass or High-pass, to give it its **Own level**, or to delete it. **Double-click** to add a band.
- A band with its own level shows its lane over the Level lane while it is selected: draw it falling and the band fades over the note while the others hold, so the noise changes colour, as a cymbal darkens as it rings.
- The **Level** lane shapes the noise over each note.
- **Follows amp**, above the Level lane, is on for a new noise: the Amp envelope scales the noise with the tone. Switch it off and the noise plays at its own level, for a pick's, bow's or hammer's noise that is louder than the tone at the attack. The note then lasts until both the Amp envelope and the noise's Level have ended.

### Envelopes: how a note moves over time

Each lane is a curve over time, in seconds, edited like any curve.

- **Amp:** loudness, from 0 to 1. **Boost**, at its top right, lifts the whole zone, keyframes, partials and noise, above the Amp, up to +12 dB, for a zone too quiet even with its Amp at 1. The Library's highest flute notes use it, as recorded much louder than the notes around them.
- **Keyframes level**, switched on in the section's header, gives the keyframes a level lane of their own under the Amp, so they can rise and fall apart from the partials, as a piano string's quick first sound and long aftersound do. It starts at full level, so nothing changes until you edit it.
- **Pitch:** in semitones, up to 48 either way. 0 is the note you play, +12 an octave up. Shift snaps to whole semitones. The lane fits its range to the curve, and says it (`Pitch · ±12 st`).
- **Morph** (in Waves) and the **Level** lanes of Partials and Noise work the same way.

What happens while you hold a key is set by a point's right-click menu:

- **Sustain here:** the envelope stops at this point while the key is down, and plays on from it when you let go. The points after it are the release.
- **Loop from here / Loop to here:** the part between two points repeats while the key is down, which is how vibrato is made (see the Bowed string and Flute pitch lanes).
- **No sustain:** the envelope plays through once whatever the key does, as drums do.

A lane shows a little more than its curve's length, so you can double-click past the last point to make the envelope longer.

### The instrument's settings

The **Instrument** card sets what every zone shares. Turn a knob by dragging up or right (Shift moves it finely, a double-click resets it).

- **Tone filter**, switched on and off at the right: shapes the keyframes and partials of every zone (the noise has its own bands). Choose **Low-pass**, **Band-pass** or **High-pass**; the graph shows what it lets through. **Cutoff** sets where it acts, **Resonance** how much it rings there, **Key track** how far the cutoff follows the note, and **Velocity** how far a hard note moves it. Switch its **Envelope** on to move the cutoff over each note: the envelope's lane appears beside the graph, and **Env depth** sets how far it moves, in octaves. Its knobs wait while the filter is off.
- **Voice:** **Unison** plays 1, 2 or 3 copies of the keyframes, which **Detune** tunes apart and **Spread** places apart; with Detune at 0 they play as one. **Key pan** places low keys left and high keys right (or the other way round below 0). **Vel curve** sets how a note's loudness follows its velocity, and **Variation** moves each note's level, pitch and brightness a little at random, so repeated notes don't sound mechanical.
- **Legato**, under the voice knobs: with it on, the instrument plays one note at a time, and a note that starts where the last one ends, or while it still sounds, carries it on: no new attack, no fade between, just a slide to the new pitch. **Glide** sets how long the slide takes (50 ms at first; 0 jumps at once) and waits while Legato is off. A note after a gap starts afresh, and so does the same key played again, so repeated notes are heard. Holding two keys and letting go of the newer one goes back to the older. The Library's flute and violin play legato.
- **Attack:** how long a note takes to swell in at full velocity; a soft note takes up to five times as long. Each zone plays its recorded swell that quickly, its tone and pitch with it, but never slower than recorded. At 0 notes start as recorded. The Library's flute and violin start in 50 ms at full velocity, where their recordings took a quarter of a second or more to reach half their level.
- **Gain:** the instrument's volume, before the track's fader, as a slider or typed in dB.

### The audition strip

The key strip along the bottom lines up with the zone map. The selected zone's keys are lit, keys outside the instrument are dimmed, and the root key is dotted. Press a key to hear the zone being edited, and only it: it plays as hard as the Piano roll's keys do wherever that zone sounds alone there, and otherwise as near to it as the zone allows, outside any crossfade, so a soft layer sounds soft. The Sound tab starts on the zone the Piano roll's keys play at middle C. Drag along to play others. Keys played from the computer or a MIDI keyboard light up on it too.

Every change in the Sound tab is one step for **Edit → Undo**, named for what it did: "Undo Split zone at a key", "Undo Add partial", "Undo Edit noise band", "Undo Change the filter cutoff", "Undo Convert keyframe to harmonics", and so on. A whole drag is one step, and so is a turn of the wheel on a noise band. You hear each change at once, even while a song plays.

## 4. Write notes in the piano roll

The piano roll shows time from left to right (bars and beats) and pitch from bottom to top. The key strip on its left names every C. Above it, three tools say what a click does: **Select** (the arrow, key 1), **Draw** (the pencil, key 2, where you start) and **Erase** (key 3).

| To | Do |
|---|---|
| add a note | with Draw, click an empty cell; the note starts on the snap grid, with the last used length |
| draw a note of any length | with Draw, drag from an empty cell to where the note should end |
| make a note longer or shorter | drag its right edge (the pointer turns into a double arrow). Hold the note as long as you like for a sustained violin or flute note |
| set the length of new notes | click a note: new notes get its length. Resizing a note does the same |
| select notes | click one; Shift-click to add more. With Select, drag a box around them; Ctrl+A selects them all |
| move notes | drag one: the selected notes go with it, in time and pitch, and a label by the pointer names the key it will land on (pointing at a note names its key too). The arrow keys nudge them by the snap step (← →) or move them a semitone (↑ ↓); Ctrl+↑ ↓ moves them an octave |
| copy notes | hold Ctrl as you start dragging them: the copies move. Or Ctrl+C and Ctrl+V, which pastes at the playhead; Ctrl+D puts a copy just after them |
| line notes up on the grid | **Edit → Quantize** moves the selected notes' starts to the nearest snap step |
| move or resize off the grid | hold Alt while dragging |
| delete notes | select them and press Delete or Backspace; or right-click a note, point at it and press Delete, or erase it with Erase |
| set how hard a note plays | drag its bar in the **Velocity** lane under the notes: up is louder, and the number shows its MIDI velocity (1–127). Selected notes change together |
| make notes swell or fade | drag across the Velocity lane from between the bars: the line sets every note under it, or only the selected ones |
| hear a pitch | press the key strip; drag along it to play other keys |
| write in a key | pick it from **Scale** in the toolbar, such as **D major**: the rows outside it are shaded (with **None**, no row is). Switch on **Snap to scale** and new notes, and notes you drag, land on the scale's nearest key (hold Alt to place one off it) |
| see the other tracks' notes | **Ghost notes** (on at first) shows them faintly, in their tracks' colours, behind this track's |
| see notes that may sound wrong | with **View → Hints** on (as Beginner and Standard start), a note outside the song's key, or one a semitone (one key) from a note another track holds on a strong beat (the first beat of the bar, or the middle one of a bar of four), gets an orange ring; point at it to read why ("F# isn't in C major. That's fine if you meant it."). Hints only point things out. Short notes passing between two notes of the key, and the blues' flat third, fifth and seventh, aren't ringed. The toolbar counts the hints (**2 hints**): open it and press **Dismiss** to stop marking one in this song, or **Show dismissed hints** to bring them back. Dismissing is saved with the song, and Undo takes it back |
| name a chord | with **View → Chord helper** on (as Beginner starts), select its notes: the row under the toolbar names it after **Chord**, such as **C/E · I**. A chord is three or more different notes sounding together. Its name is the note it is built on (its root) and its kind (m is minor, dim diminished, 7 adds a seventh), over its lowest note when that isn't the root (C/E is C major with E lowest). The Roman numeral counts which step of the key the root is on: I is the key's home chord, upper case major and lower case minor. When the same notes make more than one chord, the others follow ("or Dm7/F"); notes that make none say **no chord** |
| write with a key's chords | the strip beside it, **Chords of C major**, has the key's seven chords, **I C** to **vii° Bdim**. The key is your **Scale**, or without one the key the app guesses from your notes, marked **(guessed)**: choose a Scale to set it. Click a chord to hear it and pick it; then, with Draw, click in the grid to place it there (its root on the row you click, or the nearest above with that note), as long as new notes are. Ctrl+Enter places it at the playhead. Click the chord again to put it back. From the keyboard, Tab to a chord and press Space |
| turn a chord over (invert it) | select its notes and press **Next inversion** (Ctrl+Shift+↑) or **Previous inversion** (Ctrl+Shift+↓): the lowest note goes to the top, or the highest to the bottom, so C E G becomes E G C, the same chord with another note lowest. The notes keep their timing, and a spread-out chord closes up |
| scroll pitch / scroll time / zoom | mouse wheel / Shift + wheel / Ctrl + wheel |

Each of these is one step for **Edit → Undo**.

The **snap** menu in the transport bar sets the grid: a bar, a beat, 1/8, 1/16 (the default), 1/32, the triplets 1/8T and 1/16T (three notes in the time of two), or off. With a triplet snap, the grid shows triplets.

The **time signature** menu, next to the tempo, sets the beats in a bar where the playhead is (at the start, the whole song's, until you add a change; see *Change the time signature part way*): 2/4, 3/4, 4/4, 5/4, 6/8, 7/8, 9/8 or 12/8. In 6/8 a beat is an eighth note, so bar.beat positions count six to a bar. Your notes stay where they are while the bar lines move, and the song keeps its number of bars.

### Drum beats in the drum grid

For a drum track (one playing **Drums** from the Library, a Classic synth **Kick**, **Snare** or **Hi-hat**, or any instrument whose zones all play at fixed pitch), the **Drum grid** tab beside the Piano roll is the quick way to write a beat. It has a row per drum, named down its left (Kick, Snare, Closed hi-hat…), and a column per step: a 16th note, or the snap's step if you choose 1/8, 1/32, a triplet or a beat. Each bar has as many steps as its time signature gives it, so a 3/4 bar has 12 sixteenths to a 4/4 bar's 16, and its number is above it.

| To | Do |
|---|---|
| add a hit | click an empty step: a note a step long |
| remove a hit | click it again |
| accent a hit | Shift-click it (or Shift-click an empty step for an accented hit); Shift-click again to take the accent off |
| hear a drum | click its name |
| work from the keyboard | Tab to a step, move with the arrows, press Space or Enter to add or remove a hit, Shift+Enter to accent it; Space or Enter on a name plays it |

The hits are ordinary notes, so the Piano roll and Arrange show them, and each click is one step for **Edit → Undo** ("Undo Add hit"). A louder hit is a stronger colour, and an accented one has a dot. Notes written in the Piano roll off the step, or recorded, show as a ring in the step they fall in; a click on it removes them. For a track that isn't drums, the tab says so.

## 5. Play, loop and edit while playing

- **Play / Stop** (the blue button; it shows a square while playing), or Space: plays from the playhead (the orange line). Stop leaves the playhead where it is. Without a loop, playback stops at the song's end; Play from there starts again at bar 1.
- **Move the playhead:** click the ruler above the notes.
- **Tempo:** drag the field or type a value. It shows and sets the tempo where the playhead is, so in a song that changes tempo, move the playhead past a change to set that change's tempo (see *Change the tempo part way*, in section 8). A drag applies when you let go, and the playhead stays on the same beat.
- **Loop** (the button with two arrows in a circle, or Ctrl+L):
  - Switch it on to loop the first 4 bars, or drag along the ruler to loop any range; dragging switches looping on.
  - Drag either end of the loop on the ruler to move just that end, or drag inside the loop to move all of it. Right-click the ruler for **Set loop start** and **Set loop end**, or press Ctrl+[ and Ctrl+] to set them at the playhead.
  - The **Loop start** and **Loop end** fields in the transport bar show the loop as bar.beat: 2.1 is the start of bar 2, and 2.3 its third beat. Drag them, or click and type. Changing them switches looping on.
  - With looping on, playback stays inside the loop: a playhead past the loop's end jumps back to its start.
  - Switching it off keeps the range for next time. **Insert bars** and **Delete bars** move that range along with the music, and **Edit → Undo** brings back the range it had.
- **The song's end:** the flag at the top of the ruler marks where the song ends, and the piano roll is shaded past it. Drag the flag to move the end by whole bars, or type the **Length** in bars in the transport bar. A note placed past the end takes the end to the end of that note's bar, and the end can't move before the last note's bar.
- **Edit while playing:** add, move or delete notes, or change the sound, while the loop plays. Notes ahead of the playhead change in this pass; notes behind it, in the next.
- **Following:** while playing, the piano roll turns the page when the playhead reaches its edge.

### Record what you play

1. **Arm a track:** click the dot at the right of its row in the track list; it turns red. Only one track is armed at a time. (If none is, Record arms the selected one.)
2. **Record** (the red dot in the transport bar, or Ctrl+R): a bar of clicks counts you in, then the song plays from the playhead and records. Play on a MIDI keyboard or the computer keyboard; both play the armed track's sound while you record, and a MIDI keyboard's sustain pedal makes the notes it holds longer.
3. **Stop** with Record again, Play / Stop or Space. The notes you played join the armed track, and **Edit → Undo** ("Undo Record 8 notes") takes the whole take back at once.

- The arrow beside Record holds **Count-in** (on at first) and **Quantize recording**, which starts each recorded note on the nearest snap step.
- **Metronome** (the stopwatch, or Ctrl+M) clicks every beat while the song plays, higher on the first beat of each bar.
- Record with the loop on to play a part over and over: every pass's notes join the track.
- While recording, Undo, the tempo, deleting the armed track and the audio output in Settings wait until you stop, so nothing can lose or move what you play.

## 6. Save, open and export

The **File** menu, at the left of the transport bar, keeps songs in project files (`.synth.json`): every track with its instrument, notes and mix, the tempo, the song's length, the loop and the master gain.

- **Save** writes to the file the project came from; the first time, it asks for a name, like **Save as…**. Songs are saved compressed (gzipped JSON), so even a song with several recorded instruments takes a few megabytes. Instrument files saved from the Sound tab are compressed the same way.
- **Open…** replaces the current project with a file's. A file the app can't read (another kind of file, one cut short, or one from a newer version of the app) is refused with a message, and the current project stays. Songs saved before compression, and uncompressed ones such as `examples/effects-tour.synth.json`, still open. Songs and instrument files saved by the proof of concept open as they were; saving them writes the new file version, which the proof of concept can't open.
- **Open recent** lists the last 10 songs you opened or saved, newest first. Rest the pointer on one to see where it is.
- **New** starts again from one empty track.
- **Export audio…** writes the song as an audio file that plays anywhere. The name's extension picks the kind, and the save dialog's file types list them:
  - **WAV** (`.wav`, 48 kHz, 32-bit float stereo), for audio editors;
  - **MP3** (`.mp3`, 320 kbps), which plays everywhere, through LAME, the library beside the app. If it is missing, the dialog lists MP3 as unavailable and says why;
  - **FLAC** (`.flac`, 24-bit), lossless and smaller;
  - **OGG Vorbis** (`.ogg`, quality 6, about 192 kbps), small, for sharing;
  - **Opus** (`.opus`, 160 kbps), smaller still, for sharing.

  The settings are fixed. The dialog suggests the song's name with the kind you chose last, listed first; a name typed without an extension gets that kind. The file plays the song from bar 1 to its end (the flag on the ruler), ignoring the loop, with every track's mix as you hear it, and lets the last notes and the reverb's and delay's tails ring out until they can't be heard, for up to 10 s. A progress bar shows next to the project's name until it is done. Exporting the same song twice gives the same file, byte for byte.
- **Export stems…** asks for a folder and writes a file there for each track you hear that has notes, to mix the song in another app, in the kind of file you chose last in **Export audio…**. Each file holds its track alone, with its EQ, compressor and sends and its own part of the reverb and the delay, but without the master's EQ, compressor, gain and limiter; played together, they make the mix before the master. Muted tracks, tracks silenced by another's solo, and empty tracks get no file. The files are named `<song> - <number> <track>`, such as `Canon in D - 01 Violin.wav`, the number being the track's place in the song, and all of them are as long as the longest. Characters a computer won't take in a file name become `_`. Without the master's limiter a stem can be louder than full scale: WAV keeps it whole, but in FLAC or OGG it is clipped, and the message after the export names each clipped stem with its peak, so you can export the stems again as WAV. Exporting again replaces the stems of the same names, once the new ones are all written, and leaves the folder's other files alone.
- **Import MIDI…** makes a new song of a MIDI file (`.mid`), from another app or the web: a track for each part, up to 16 (the message after it names any left out), each with the nearest built-in sound, and the drums split into Kick, Snare and Hi-hat tracks. The song takes every tempo change and time signature change in the file; a time signature change in the middle of a bar starts at the next bar. It has no file of its own until you save it.
- **Export MIDI…** writes the song's notes, tempo changes and time signature changes as a MIDI file for other music software, with the drums on channel 10. Importing it again brings back the tracks with their names and built-in sounds; a sound you edited comes back as the nearest built-in one, and the mix and the loop aren't in MIDI files.
- The project's name follows the File menu. A `*` after it means there are changes since the last save. Before **New**, **Open…**, **Open recent**, **Import MIDI…**, a song from the start screen or quitting would lose them, the app asks whether to save them: **Save** (asking for a name first if the song has none), **Don't save**, or **Cancel** to go back.
- While there are unsaved changes, the app keeps a copy of the song every minute. If it closes without saving, after a crash or a power cut, the start screen offers the copy the next time the app starts: **Open** opens it, **Discard** deletes it. Two windows of the app open at once keep a copy each, and neither touches the other's.

## 7. Tracks and the mix

A song can have up to 16 tracks. Each has its own instrument and notes.

- **+**, at the top of the list (Add track), adds a track with the Init sound and selects it.
- Each row shows the track's name and, under it, its instrument's name.
- **Click a track's row** to select it; the whole row lights up. The instrument editor, the piano roll, the computer keyboard and the key strip all work on the selected track. Pick its sound in the **Library** as usual.
- **Drag a track's row** up or down the list to move the track; a line shows where it will go. It keeps its sound, notes and mix, even while the song plays.
- **M** mutes a track. **S** solos it: while any track is soloed, only soloed tracks play. The dot after them arms the track for **Record** ([section 5](#record-what-you-play)).
- **Name, gain, pan:** below the list, for the selected track. Gain runs from −60 to +12 dB; pan from L100 (left) through C (centre) to R100 (right). A track whose name you clear goes by its place, such as "Track 2", greyed, in the list and in Arrange until you name it again.
- **Delete track** removes the selected track (a song keeps at least one).
- The bar under each track is its level meter: green, yellow from −12 dB, red from −3 dB.
- **Master**, in the transport bar, sets the level of the whole mix, −60 to +12 dB. Its meter shows the level going into a soft clipper that keeps the output under full scale: up to −1 dB the sound passes untouched, and above it the peaks are rounded off. If the master meter stays red, turn the master or the loudest tracks down.

### The Mixer

The **Mixer** tab shows the whole mix at once: choose **View → Layout → Mix** to see it above Arrange, or click its tab beside the Piano roll. Every change is one step for **Edit → Undo**, and you hear it at once, even while the song plays.

- **A strip per track**, in its colour, from left to right. Click a strip's name to select its track. Under the name:
  - **EQ:** the curve shows what it does to the lows and highs. Click the curve to set the low cut, the low and high shelves and the peak; the power button switches the EQ off and on, keeping its settings.
  - **Compressor:** **GR** shows how far it is turning the track down right now. Click the row to set the threshold, ratio, knee, attack, release and make-up gain; the power button switches it off and on.
  - **Reverb** and **Delay** knobs send the track to the two shared effects, after its fader; at the bottom (−∞ dB) a send is off.
  - **Pan**, **M** and **S**, as in the track list.
  - **The fader**, −60 to +12 dB, beside the track's meter, a bar for each side. The meter holds a line at the loudest moment for 1.5 s; the small light above it turns red when the level goes over 0 dB, and stays red until you click it. While the track's volume or pan is automated (see *Automate volume and pan*), its fader or pan knob follows the line and is locked.
- **Knobs and faders:** drag up to turn up and down to turn down; hold Shift for fine steps; double-click to go back to the start value (0 dB for a fader).
- **Reverb** and **Delay**, the two return strips, set the shared effects: the reverb's size, decay, damping, pre-delay and width; the delay's time as a note value (**Note**, following the tempo) or in **ms**, its feedback, its high cut and **Ping-pong**, which bounces the echoes between left and right. Each fader sets how loud its effect comes back.
- **Master**, at the right: the EQ and compressor of the whole mix, the **limiter's ceiling** (the loudest the output gets) with how far it is turning the peaks down, and the master fader, the same as in the transport bar. **GR**, beside the meter, shows the limiter at work.

## 8. Arrange the song

**Arrange**, above the Piano roll, shows the whole song: a lane per track, with its notes drawn small in the track's colour, under the same ruler as the Piano roll (the loop, the end flag and the playhead), and between them the **Time lane**, which shows the song's tempo in its top row and its time signatures in its bottom row. The track names and colours run down its left.

| To | Do this |
|---|---|
| select a track | click its lane or its name |
| open a track in the Piano roll | double-click its lane: the Piano roll comes to the front at that beat |
| select bars | drag across the lanes: whole bars, on the tracks you drag over. The toolbar shows the selection, such as "Selection 5.1–9.1 on 2 tracks" |
| copy, cut, paste, duplicate or empty those bars | Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D or Delete (or the Edit menu). Paste goes to the bar the playhead is in, from the selection's first track down; **Duplicate**, also on the toolbar, puts a copy right after the selection |
| make room, or close a gap | **Insert bars** adds as many empty bars as are selected, at the selection's start, in every track; **Delete bars** takes the selected bars out of every track. What comes after moves along, and so do the loop and the song's end |
| move the playhead, set the loop or the end | as on the Piano roll's ruler |
| scroll / zoom | mouse wheel / Ctrl + wheel, or the zoom buttons at the right of the toolbar |

The Edit commands act on the view you used last: after a click in Arrange, Ctrl+C copies its selected bars; after a click in the Piano roll, its selected notes. Each change is one step for **Edit → Undo** ("Undo Paste bars").

### Change the tempo part way

A song can speed up or slow down: the Time lane's top row shows a marker for each tempo, its BPM beside it. The first, at bar 1, is the tempo the song starts at; each later one is a **tempo change**, and the song plays at it from there on.

1. **Add a change:** double-click the Time lane's top row where the new tempo should start, or press **Ctrl+T** (or **Add tempo change** on Arrange's toolbar) to add one where the playhead is. The marker lands on the snap step nearest, at the tempo already playing there, so nothing moves yet.
2. **Set its tempo:** click the marker (or Tab to it and press Enter). A small box opens with its **Beats per minute**: drag it, or click it and type, say, 90, then press Enter. Everything after the change now plays at 90; the notes keep their bars and beats.
3. **Move it:** drag the marker along the lane. It follows the snap (hold Alt to place it anywhere), stays between the markers either side, and moves when you let go.
4. **Delete it:** click the marker and press **Delete tempo change**. The marker at bar 1 can't be moved or deleted, only set.

The **Tempo** field in the transport bar shows the tempo where the playhead is, and typing there sets that marker's tempo too. Each add, move, tempo and delete is one step for **Edit → Undo** ("Undo Move tempo change"). **Insert bars** and **Delete bars** move the changes with the music: bars inserted before a change push it on, and when you delete bars, the music after them keeps its tempo. While you record, tempo changes and bar edits wait until you stop. The metronome, a count-in, a recording, the delay's note values and exports all follow the changes.

### Change the time signature part way

A song can change its bars too, say from 4/4 to 3/4 for a waltz in the middle: the Time lane's middle row shows a marker for each time signature. The first, at bar 1, is the one the song starts in; each later one is a **time signature change**, at the start of a bar.

1. **Add a change:** double-click the middle row near the bar where it should start, or press **Ctrl+Shift+T** (or **Add time signature change** on Arrange's toolbar) to add one at the bar line nearest the playhead. It starts in the signature already there, so no bar moves yet.
2. **Set it:** click the marker (or Tab to it and press Enter) and pick a signature, say 3/4. The bars from there on are 3/4: the ruler counts them, the grid and the Bar and Beat snaps follow them, and the metronome clicks three to a bar, the first higher. Your notes stay where they are while the bar lines move, the changes after it keep their bar numbers, and the song keeps its number of bars.
3. **Move it:** drag the marker along the row. It moves by whole bars of the signature before it, between the markers either side, and moves when you let go. In its box, **Bar** moves it too: type the bar it should start at and press Enter.
4. **Delete it:** click the marker and press **Delete time signature change**. The marker at bar 1 can't be moved or deleted, only set.

The **time signature** menu in the transport bar shows the signature where the playhead is, and choosing there sets that marker's signature. Each add, move, set and delete is one step for **Edit → Undo** ("Undo Move time signature change"). **Insert bars** inserts bars in the signature before them and pushes a change at their start on with the music; **Delete bars** keeps the signature of the music after the cut. A signature change moves no note in time, so you can make one while you record.

### Change the key part way

A song can change key too, say up a step for its last chorus: the Time lane's bottom row shows a marker for each scale. The first, at bar 1, is the song's **Scale**; each later one is a **scale change**, at the start of a bar.

1. **Add a change:** double-click the bottom row near the bar where it should start, or press **Ctrl+Shift+K** to add one at the bar line nearest the playhead. It starts in the scale already there.
2. **Set it:** click the marker (or Tab to it and press Enter) and pick a key and a kind, as in the Piano roll's **Scale** menu, say D major. From there on, the Piano roll shades the rows outside D major, **Snap to scale** keeps notes in it, the hints judge notes by it, and the chord helper offers its chords while the playhead is there.
3. **Move it:** drag the marker along the row, or type its **Bar** in its box. It moves by whole bars, between the markers either side.
4. **Delete it:** click the marker and press **Delete scale change**. The marker at bar 1 can't be moved or deleted, only set.

The **Scale** menu in the Piano roll shows the scale where the playhead is, and choosing there sets that marker's scale. Each add, move, set and delete is one step for **Edit → Undo** ("Undo Move scale change"). **Insert bars** and **Delete bars** move the changes with the music. A song with a scale change saves in a form TinkerTone 0.4 can't open.

### Automate volume and pan

A track's volume or pan can change as the song plays, say a fade-out at the end or a guitar that drifts from left to right: draw it as a line in an **automation lane**.

1. **Open a lane:** click the small line button at the right of the track's name in Arrange (or Tab to it and press Enter) and choose **Volume lane** or **Pan lane**. The lane opens under the track. Its faint line is the fader's or the pan knob's value, what plays until you add a point. **No automation lane** hides it again; its points stay and still play.
2. **Add a point:** click in the lane. The point lands on the snap step nearest (hold Alt to place it anywhere), at the value of the height you clicked: the top of a volume lane is +12 dB and its bottom −60 dB, a pan lane runs from left at the bottom to right at the top. Or press **Ctrl+Shift+A** to add one where the playhead is, to the selected track's open lane, at the value already playing there. Between points the line runs straight; before the first point and after the last, their values hold.
3. **Move it:** drag the point along the lane and up or down. It follows the snap, stays between the points either side, and moves when you let go. From the keyboard, Tab to the point: **← →** move it a snap step and **↑ ↓** change its value, by 1 dB or 5 % of pan.
4. **Set its value exactly:** click the point (or press Enter on it) and drag or type its value.
5. **Delete it:** press **Delete** while the point is focused, or click it and press **Delete point**. **Clear volume automation** (or pan) in the lane's menu deletes them all.

While a track's volume or pan has points, the line sets it: its fader or pan knob in the **Mixer** follows the line as the song plays, and is locked, its tooltip saying why. Delete the last point, or clear the automation, and the control sets it again, where you left it. Each add, move, value and delete is one step for **Edit → Undo** ("Undo Move volume point"), and the song plays the line you undo to at once. **Insert bars** and **Delete bars** move the points with the music.

## 9. Example: a looping flute phrase

1. **In the Library, double-click Flute** (under Classic synth).
2. Set **snap** to 1/8.
3. Click a few notes into bar 1 around C5. Drag the right edge of the last one to the end of bar 2 for a long held note.
4. Switch **Loop** on, then press **Space**.
5. While it loops, try:
   - drag a note to another pitch, or add one, and hear it on the next pass;
   - in the Amp lane, drag the second point right for a softer attack, or left for a harder one;
   - in the Noise section's Level lane, raise the curve for more breath.
6. **Save as…** keeps the sound as an instrument file.

## 10. Demo songs

Three songs show what a finished project looks like, played on the Library's recorded instruments with some Classic synth, through the shared reverb. Open one from the start screen's **Demo songs** (or from `examples/` with **File → Open…**) and press **Space**:

- **Canon in D** (`canon-in-d.synth.json`): Pachelbel's Canon in D. A ground bass repeats every two bars under a continuo on the grand piano; violin, flute and organ enter two bars apart, each playing the same line in canon.
- **The Lantern Road** (`the-lantern-road.synth.json`): an original jig in D Dorian with a medieval fantasy feel. An organ drone and frame drum open it, the flute takes the tune, the fiddle (the recorded violin) answers in the middle section, then both play the tune in harmony. The frame drum, tambourine and tabor are pieces of the recorded drum kit: a low tom, the closed hi-hat and the snare.
- **Band demo** (`band-demo.synth.json`): an original groove in A minor at 100 BPM for grand piano, acoustic guitar, bass and drums. The piano plays chords over the bass, kick and hi-hat for four bars; then the guitar joins, picking each chord's notes in turn, and the snare comes in. In the middle eight bars the piano plays a tune, the guitar strums and the drums move to the ride cymbal; the tune goes on over the opening chords, and the band ends on one chord together.

`examples/` also holds **effects-tour.synth.json**: one piano phrase heard through each effect in turn, two bars (4 s) each at 120 BPM. Bars 1–2 are dry. Bars 3–4 go through a strong EQ (low cut, a 2.5 kHz peak, highs cut), so the piano sounds thin and nasal. In bars 5–6 loud and soft notes alternate through a compressor, which evens them out. Bars 7–8 are short notes sent to the reverb: listen for the hall ringing on between and after them. Bars 9–10 are short notes sent to the delay: each echoes a dotted eighth later, bouncing left and right. Bars 11–12 are loud organ chords driving the limiter, which holds them at −1 dBFS without distorting.

Click through the tracks to see each part in the piano roll, solo one to hear it alone, or change an instrument and hear the song with the new sound. Arrange shows all the parts at once.

Opened from the start screen, each demo song explains itself in Arrange:

- **Sections** run above the ruler (Intro, Verse, Chorus…). Click one, or **Tab** to it, to read about it.
- **Chords** run under the ruler, bar by bar. **N.C.** marks a bar or beat with no chord: one or two notes, such as the Lantern Road's open D and A, don't make one. A chord followed by **…** has more after it in its bar than fit, as in the Canon's four a bar: zoom in with Ctrl+wheel to see them all.
- **Roles** sit under each track's name: melody (the tune), harmony (the chords), bass, or rhythm. Rest the pointer on one to see what it means.
- **The card** on the right says what goes on in a section, in plain words, with its chords. While the song plays it follows the playhead from section to section.

**Hide** on the card, or **View → Song explanation**, hides it all; the same View entry shows it again. Each song you open shows its explanation again. Once you save a demo as your own song (Save or Save as…), it has none: it is yours now, and you may have changed it.

`examples/menuet-in-g.mid` is a MIDI file to try **File → Import MIDI…** on: J. S. Bach's Menuet in G (BWV Anh. 114), engraved by Allen Garvin for the [Mutopia Project](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=75) and placed in the public domain. It comes in as two piano tracks, one for each hand.

## Using the app from the keyboard

- **Tab** moves to the next control and **Shift+Tab** to the one before; the control you are on is ringed in the accent. While a sheet is open (the start screen, the shortcut overview, the question about unsaved changes), Tab stays in it.
- **Enter** or **Space** presses the control you are on: a button, a switch, a card or a row.
- **The arrows** turn a knob or fader you are on, a little each press; one control's turn is one undo step. On the zone map, the Partials plot and the Noise plot, they pick the next or previous zone, partial or band. On an automation point they move it a snap step or change its value, and **Delete** deletes it.
- On the **Piano roll** and **Arrange**, every shortcut works as usual: the arrows nudge and transpose the selected notes and Space plays. On the **Drum grid**, the arrows move between steps and Space or Enter adds or removes a hit (with Shift, accents it).
- **Escape** leaves the control, so the arrows move notes again and Space plays. The other shortcuts and the computer-keyboard piano work all the while.
- **Help → Shortcut overview** (Ctrl+/) lists every shortcut.
- Drawing curves, harmonics and velocities, and the rulers, still need the mouse.
- **Settings → Reduce motion** stops the easing of hover, tab and panel changes, and makes scrolling with the wheel happen at once.

## What comes next

The MVP's remaining work is in [the task list](tasks.md): the sound engine (M6), instruments made from real recordings (M7), and guidance and polish (M8). Ideas beyond it are in [design §15](design.md#15-later-alphabeta).
