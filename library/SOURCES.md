# Recording sources

The instruments in this library are measured from these recordings (MVP design §5), or designed by hand where the notes below say so. The recordings themselves are never committed: `tools/fetch-recordings.sh` downloads the files listed in `tools/recordings.lock` into `recordings/`, which git ignores.

## University of Iowa Musical Instrument Samples

- **By:** the University of Iowa Electronic Music Studios, director Lawrence Fritts. <https://theremin.music.uiowa.edu/MIS.html>
- **Terms:** "Since 1997, these recordings have been freely available on this website and may be downloaded and used for any projects, without restrictions."
- **Used:**
  - Flute: performed by Sonja Feig, recorded in April 2000 in an anechoic chamber. 49 files:
    - scale runs with vibrato at pp (B3–B6), mf and ff (B3–Db7), 11 files (`Flute.vib.{pp,mf,ff}.*.aiff`). <https://theremin.music.uiowa.edu/MISflute.html>
    - single notes with vibrato at ff, B3–Db7 (Iowa has no C7), 38 files (`Flute.vib.ff.*.stereo.aif`). <https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISFlute2012.html>
  - Violin: 70 files.
    - single notes bowed at ff, G3–E7, one file per note: G string to Gb4, D string G4–C6, A string Db6–Ab6, E string A6–E7, 46 files (`Violin.arco.ff.sul*.*.stereo.aif`). Performed by Leonid Iogansen on a Nicolai Tambovsky violin (1998), recorded on 11 December 2011 in an anechoic chamber. <https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISViolin2012.html>
    - bowed scale runs per string at pp and mf, G3–B7, 24 files (`Violin.arco.{pp,mf}.sul*.*.aiff`). Performed by Josue Jean-Francois, recorded in an anechoic chamber. <https://theremin.music.uiowa.edu/MISviolin.html>
  - Acoustic guitar: performed by Brian Penkrot on a Raimundo 118 guitar, recorded on 11 December 2011 in an anechoic chamber; scale runs per string at pp, mf and ff, E2–B5 (B5 only at pp and mf), the mono files, 45 files (`Guitar.{pp,mf,ff}.sul*.*.mono.aif`). <https://theremin.music.uiowa.edu/MISguitar.html>
  - Bb trumpet: performed by Aren Van Houzen on a Bach 180S37 Stradivarius (1987), recorded on 16 May 2003 in an anechoic chamber; scale runs without vibrato at pp and ff (E3–Eb6) and mf (E3–D6), 12 files (`Trumpet.novib.{pp,mf,ff}.*.aiff`). Iowa names the notes at concert pitch. <https://theremin.music.uiowa.edu/MISBbtrumpet.html>
  - Cello: 73 files.
    - single notes bowed at ff, C2–A5, one file per note: C string to Ab2, G string A2–Db3, D string D3–Ab3, A string A3–A5, 45 files (`Cello.arco.ff.sul*.*.stereo.aif`), Iowa's 2014 edits like the flute's and violin's. Iowa's file named F5 sounds at Gb5 and is used as Gb5; its file named Gb5 sounds at G5 and is left out. Performed by Yoo-Jung Chang on a Charles Quenoil cello (1923), recorded on 11 May 2012 in an anechoic chamber. <https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISCello2012.html>
    - bowed scale runs per string at pp and mf, C2–Ab5, 28 files (`Cello.arco.{pp,mf}.sul*.*.aiff`). Performed by Jean Montes on a 1736 Stradivarius cello, recorded on 16 November 2001 in an anechoic chamber. <https://theremin.music.uiowa.edu/MIScello.html>
  - Double bass: performed by Alison Mann on a Wurlitzer upright, recorded on 20 November 2001 in an anechoic chamber; pizzicato scale runs per string at pp, mf and ff, E1–G4, 36 files (`Bass.pizz.{pp,mf,ff}.sul*.*.aiff`). <https://theremin.music.uiowa.edu/MISdoublebass.html>
  - The flute and violin single notes are Iowa's 2014 edits ("MIS Pitches - 2014"), not the raw recordings: normalised to −0.4 dB, high-pass filtered (30–200 Hz, by instrument), mostly denoised with iZotope RX 2, and faded in and out. <https://theremin.music.uiowa.edu/MISPost2012Intro.html>

## Versilian Community Sample Library (VCSL)

- **By:** Sam Gossner, Versilian Studios LLC. <https://github.com/sgossner/VCSL>
- **Terms:** Creative Commons CC0 1.0 Universal (public domain): "you can do whatever you want with these sounds (even make commercial software), no royalties, no credit, no special terms." <https://creativecommons.org/publicdomain/zero/1.0/>
- **Used** (files pinned to commit c1ea7bc):
  - Grand piano: the Steinway B, held notes without the sustain pedal, 42 notes A#0–G#7 in three velocity layers, 126 files (`Grand Piano, Steinway B/NoSus/JHPiano_NoSus_Close_*_vl{2,3,4}_rr1.wav`). VCSL normalised these, so the layers' levels do not show the dynamics.
  - Drum kit, 51 files:
    - bass drum: Bass Drum 1, four layers with two round robins, 8 files (`BDrumNew_hit_*.wav`).
    - snare: Snare Drum, Modern 1, hits with the snares on, five layers with two round robins, 10 files (`Snare2_HitSN_*.wav`).
    - toms: Tom 1 (high) and Tom 2 (low), stick hits, three layers with two round robins each, 12 files (`TomH_HitS_*.wav`, `TomL_HitS_*.wav`).
    - hi-hat: closed hits in four layers, open hits and pedal closes, with two round robins, 12 files (`HiHat_HitC_*.wav`, `HiHat_HitO_*.wav`, `HiHat_Close_*.wav`).
    - cymbals: stick and bell hits on Suspended Cymbal 1 and stick hits on Suspended Cymbal 2, three layers each, 9 files (`susCymb1_hit_stick_*.wav`, `susCymb1_hit_bell_*.wav`, `susCymb2_hit_stick_*.wav`).
  - Pipe organ: sampled by Simon Dalzell of Ivy Audio, winter 2015–16. The loud manual registration (`Man3Open`) on the Rode mic, held notes with their release into the room, 21 notes C1–C6 every 3 semitones, 21 files (`Pipe Organ/Loud/Rode_Man3Open_*.wav`). Its `Info.txt` says: "Bearer is granted right to redistribute this sample set by Versilian Studios LLC. Credit to both original author and Versilian Studios is encouraged." So: organ samples by Simon Dalzell (Ivy Audio) and Versilian Studios.
  - Pipe organ, quiet: the same organ's quiet manual registration (`Man3Quiet`) on the NT5 mic, held notes of about 12 s, 21 notes every 3 semitones, 21 files (`Pipe Organ/Quiet/NT5_Man3Quiet_*_rr1.wav`). VCSL names them C1–C6 by the organ's keys, but they sound an octave higher (C2–C7), so the lock saves each under the key it sounds at. The organ's one `Info.txt`, beside both registrations' folders, names no stop.

## jRhodes3d

- **By:** Jeff Learman, from his 1977 Rhodes Mark I Stage 73. <https://github.com/sfzinstruments/jlearman.jRhodes3d>
- **Credit:** samples are based on jRhodes3d - <https://github.com/sfzinstruments/jlearman.jRhodes3d>
- **Terms:** the samples are under Creative Commons Attribution 4.0 International (CC BY 4.0): "To distribute the samples themselves, such as in an application, software instrument, or as a sample set, the jRhodes samples are licensed under CC BY 4.0." Its licence file is copied in `library/jRhodes3d-LICENSE.md`. <https://creativecommons.org/licenses/by/4.0/>
- **Used** (files pinned to commit 4508215):
  - Electric piano: the mono set, recorded straight from the harp with EQ (a treble boost and a low-mid scoop), 15 notes F1–C7 in up to five velocity layers (all five F1–F4, four at B4 and E5, three from A5), 65 files (`jRhodes3d-mono/A_*.flac`). The instrument is measured from them and resynthesised; no recording is played back.

## Karoryfer Black And Blue Basses

- **By:** Karoryfer Samples. <https://github.com/sfzinstruments/karoryfer.black-and-blue-basses>
- **Terms:** Creative Commons CC0 1.0 Universal (public domain), as the repository's `license` file gives it; Karoryfer's shop page: "Open source, released under CC-0 license." <https://creativecommons.org/publicdomain/zero/1.0/>
- **Used** (files pinned to commit 6e7d674):
  - Electric bass: "darkblack", a Washburn AB-95 played with the fingers on the neck pickup, recorded direct; single notes on every key B0–E4 (42 notes) at p, mp, mf and f, the first of four round robins, 168 files (`Samples/darkblack/reg/darkblack_*_{p,mp,mf,f}_rr1.wav`). Karoryfer names each note an octave above its pitch (`darkblack_a2_*` sounds A1, 55 Hz), so the lock saves each under the key it sounds at.

## Karoryfer Meatbass

- **By:** Karoryfer Samples: a 1958 Otto Rubner double bass, tuned in fifths (CGDA), "played and mapped by Drogomir Smolken, recorded by Ludwik Zamenhof". <https://github.com/sfzinstruments/karoryfer.meatbass>
- **Terms:** Creative Commons CC0 1.0 Universal (public domain), as the repository's `LICENSE` file gives it (commit ac9e859, "Swap to CC0"). Its readme says: "This instrument is open source, and you can do whatever you want with it" and "Royalty-free for all commercial and non-commercial use. Copyright 2016 Karoryfer Lecolds." <https://creativecommons.org/publicdomain/zero/1.0/>
- **Used** (files pinned to commit ac9e859):
  - Double bass, bowed: arco with the down bow, the first of two round robins, 17 notes A0–A4 every 3 semitones at the softest, middle and loudest of five layers, 51 files (`Samples/arco/*_{vl1,vl3,vl5}_down.wav`). Karoryfer writes keys in lower case (`a0`), so the lock saves each as `meatbass_A0_vl1.wav`.

## VS Chamber Orchestra 2: Community Edition (VSCO 2 CE)

- **By:** Versilian Studios: recorded by Sam Gossner and Simon Dalzell, cut by Elan Hickler (Soundemote). <https://github.com/sgossner/VSCO-2-CE>, <http://vis.versilstudios.net/vsco-community.html>
- **Terms:** Creative Commons CC0 1.0 Universal (public domain), as the repository's `LICENSE` file gives it. Its `Readme.txt` says: "You are permitted to use these samples for ANY purpose. We ask that you do not sell the samples directly", and asks for "credit to Versilian Studios/Sam Gossner, and/or Ivy Audio/Simon Dalzell where applicable, and link to the VSCO: CE homepage." <https://creativecommons.org/publicdomain/zero/1.0/>
- **Used** (files pinned to commit 6dd651d, the `SFZ` branch):
  - Trumpet, harmon mute: sustained notes at concert pitch, 8 notes Bb3–A5 (Bb3, C4, Eb4, Ab4, Bb4, D5, F5, A5) in two velocity layers, round robin 1, 16 files (`Brass/Trumpet/harmonM-sus/*_{v1,v3}_rr1.wav`).
  - Trumpet, straight mute: the same, 8 notes Bb3–A5 (Bb3, C4, D4, G4, Bb4, D5, F5, A5), 16 files (`Brass/Trumpet/straightM-sus/*_{v1,v3}_rr1.wav`).
  - VSCO names each note an octave under its pitch (`*_A#2_*` sounds Bb3), so the lock saves each under the key it sounds at.

## Designed, not recorded

- The Drums' bass drum on B1 (`designed/bass-drum.json`, #49) comes from no recording: a sine falling from 147 Hz to 50 Hz, with a click of high-passed noise. It is part of TinkerTone, under its licence.
- The Drawbar organ (`designed/drawbar-organ.instrument.json`, #86) comes from no recording: a tonewheel organ's nine drawbars as harmonics 1, 3, 2, 4, 6, 8, 10, 12 and 16 of the 16′ tone, each step 3 dB, as Stefan Vorkoetter's *The Science of Hammond Organ Drawbar Registration* gives it (https://www.stefanv.com/electronics/hammond_drawbar_science.html). It plays 80 8605 004, the Tibia (Theatre) 16′ in Hammond's own manual, *Drawbars & Percussion* (https://hammondorganco.com/wp-content/uploads/2015/06/03-DRAWBARS-PERCUSSION-corrected.pdf). It is part of TinkerTone, under its licence.
