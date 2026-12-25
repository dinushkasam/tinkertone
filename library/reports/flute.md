# Flute: analysis report

Written by `synth-analyze build library/flute.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**37 of 39 fitted zones meet every target**, 1 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp B3 | Bb3–C4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B3 | loop | 0 ms | 6 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| mf B3 | Bb3–C4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B3 | loop | 123 ms | 16 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | 0 % ✓ | 5 % ✓ | 0.7 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff B3 | Bb3–C4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B3 | loop | 76 ms | 16 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp D4 | Db4–Eb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 D4 | loop | 40 ms | 8 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 2 % ✓ | 1.1 dB ✓ | -0.0 dB ✓ | +0.0 dB ✓ |
| mf D4 | Db4–Eb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 D4 | loop | 55 ms | 8 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.9 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff D4 | Db4–Eb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 D4 | loop | 99 ms | 16 | 0 | 2.8 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | 0 % ✓ | 3 % ✓ | 1.3 dB ✓ | +1.1 dB ✓ | +0.0 dB ✓ |
| pp F4 | E4–Gb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 F4 | loop | 51 ms | 6 | 0 | 2.8 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 1.6 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| mf F4 | E4–Gb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 F4 | loop | 63 ms | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.5 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| ff F4 | E4–Gb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 F4 | loop | 31 ms | 6 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 1.4 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| pp Ab4 | G4–A4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 Ab4 | loop | 47 ms | 4 | 0 | 2.8 dB ✓ | 0.4 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.5 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| mf Ab4 | G4–A4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 Ab4 | loop | 41 ms | 6 | 0 | 2.4 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| ff Ab4 | G4–A4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 Ab4 | loop | 21 ms | 4 | 0 | 2.7 dB ✓ | 0.5 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 2 % ✓ | 1.0 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| pp B4 | Bb4–C5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B4 | loop | 22 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | -0.7 cents ✓ | 0 % ✓ | 2 % ✓ | 0.6 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| mf B4 | Bb4–C5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B4 | loop | 30 ms | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | 1 % ✓ | 2 % ✓ | 0.4 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| ff B4 | Bb4–C5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B4 | loop | 32 ms | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | -0.4 cents ✓ | 0 % ✓ | 3 % ✓ | 1.0 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| pp D5 | Db5–Eb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 D5 | loop | 72 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -1.2 dB ✓ | +0.0 dB ✓ |
| mf D5 | Db5–Eb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 D5 | loop | 42 ms | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 5 % ✓ | 1.1 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| ff D5 | Db5–Eb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 D5 | loop | 24 ms | 8 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 4 % ✓ | 1.1 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| pp F5 | E5–Gb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 F5 | loop | 113 ms | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +1.1 dB ✓ | +0.0 dB ✓ |
| mf F5 | E5–Gb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 F5 | loop | 51 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | 0 % ✓ | 4 % ✓ | 1.4 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| ff F5 | E5–Gb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 F5 | loop | 17 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 2 % ✓ | 1.5 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| pp Ab5 | G5–A5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 Ab5 | loop | 36 ms | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 1.6 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| mf Ab5 | G5–A5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 Ab5 | loop | 21 ms | 4 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 3 % ✓ | 1.7 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| ff Ab5 | G5–A5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 Ab5 | loop | 32 ms | 4 | 0 | 3.0 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | 0 % ✓ | 3 % ✓ | 2.8 dB ✗* | +2.0 dB ✓ | +0.0 dB ✓ |
| pp B5 | Bb5–C6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 B5 | loop | 29 ms | 4 | 0 | 1.2 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| mf B5 | Bb5–C6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 B5 | loop | 28 ms | 4 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 2 % ✓ | 1.8 dB ✓ | -0.6 dB ✓ | -0.0 dB ✓ |
| ff B5 | Bb5–C6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 B5 | loop | 11 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 2.0 dB ✗ | +2.1 dB ✓ | +0.0 dB ✓ |
| pp D6 | Db6–Eb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 D6 | loop | 111 ms | 4 | 0 | 2.5 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓* | +0.6 dB ✓ | +0.0 dB ✓ |
| mf D6 | Db6–Eb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 D6 | loop | 19 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 1.6 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| ff D6 | Db6–Eb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 D6 | loop | 21 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 2 % ✓ | 0.9 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| pp F6 | E6–Gb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 F6 | loop | 68 ms | 4 | 0 | 1.4 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| mf F6 | E6–Gb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 F6 | loop | 25 ms | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 6 % ✓ | 1.6 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| ff F6 | E6–Gb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 F6 | loop | 10 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 2 % ✓ | 0.6 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| pp Ab6 | G6–A6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 Ab6 | loop | 121 ms | 4 | 0 | 0.6 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| mf Ab6 | G6–A6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 Ab6 | loop | 45 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 10 % ✓ | 0.1 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| ff Ab6 | G6–A6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 Ab6 | loop | 18 ms | 4 | 0 | 3.0 dB ✓ | 0.6 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.9 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| pp B6 | Bb6–C7 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 B6 | loop | 3 ms | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| mf B6 | Bb6–C7 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 B6 | loop | 29 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.4 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| ff B6 | Bb6–C7 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 B6 | loop | 12 ms | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 4 % ✓ | 0.7 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 0.3 dB | 0.8 dB ✓ |
| pp | 2.9 dB | 3.6 dB ✓ |

## The model

The instrument plays a zone on every key, 117 in all (T19.6): in each layer, the fitted zone at that key, its overtones moved to one model of the instrument's, by at most 20 dB. Each keeps its recording's noise, vibrato and onset; the tables above are the fitted zones'. The model is fitted from all 114 notes the recordings give, 39 of them in the fitted zones: an overtone's level is the body's at its frequency (a level every sixth of an octave, fixed in Hz), the player's for its number, layer and string or register (Bb3–Db5, D5–Db6, D6–C7), and a level of the note's own.

Notes the fitted zones don't play, each against the fitted zone at its key, the model, and the model fitted without it (unseen), at its key's pitch: medians of the spectrum differences, dB (`spectrum_difference_db`).

| Layer | Group | Notes | Fitted zone | Model | Unseen | Unseen as close or closer |
|---|---|---|---|---|---|---|
| pp | Bb3–Db5 | 10 | 3.1 dB | 2.2 dB | 2.8 dB | 7 of 10 |
| pp | D5–Db6 | 8 | 4.3 dB | 1.7 dB | 1.9 dB | 7 of 8 |
| pp | D6–C7 | 6 | 7.0 dB | 2.0 dB | 3.2 dB | 5 of 6 |
| mf | Bb3–Db5 | 10 | 4.0 dB | 2.3 dB | 2.6 dB | 10 of 10 |
| mf | D5–Db6 | 8 | 3.4 dB | 2.4 dB | 2.6 dB | 5 of 8 |
| mf | D6–C7 | 7 | 3.7 dB | 3.5 dB | 4.3 dB | 4 of 7 |
| ff | Bb3–Db5 | 10 | 4.0 dB | 2.8 dB | 3.0 dB | 8 of 10 |
| ff | D5–Db6 | 8 | 3.4 dB | 2.8 dB | 3.8 dB | 3 of 8 |
| ff | D6–C7 | 6 | 3.0 dB | 1.6 dB | 2.4 dB | 5 of 6 |
| **All** |  | 73 | 3.7 dB | 2.5 dB | 3.0 dB | 54 of 73 |

Scales as played, at each layer's velocity, each note against the next key's: the median and the most, dB, and the steps over 3 dB within a string or register. Short notes (0.3 s) are mostly their onsets; held ones (1.2 s) are measured from 0.4 s.

| Layer | Notes | Fitted zones | The model |
|---|---|---|---|
| pp | short | 0.1, 11.9 dB; 11 over | 1.0, 7.5 dB; 9 over |
| pp | held | 0.1, 9.2 dB; 10 over | 0.9, 6.1 dB; 4 over |
| mf | short | 0.1, 8.7 dB; 10 over | 1.1, 9.0 dB; 4 over |
| mf | held | 0.1, 9.3 dB; 11 over | 1.1, 9.0 dB; 2 over |
| ff | short | 0.1, 6.9 dB; 11 over | 1.1, 7.2 dB; 10 over |
| ff | held | 0.1, 5.5 dB; 9 over | 1.0, 6.8 dB; 2 over |

The overtones each recording counts moved 2.1 dB at the median and 17.1 dB at most; 0 of 852 by the most allowed.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp B3 | -29.1 dB | 2.5 dB | -34.3 dB | -10.9 dB | 13.4 dB |
| mf B3 | -27.3 dB | -3.9 dB | -32.2 dB | -17.5 dB | 13.6 dB |
| ff B3 | -28.5 dB | -6.4 dB | -31.5 dB | -14.9 dB | 8.5 dB |
| pp D4 | -28.9 dB | 0.4 dB | -34.3 dB | -10.9 dB | 11.3 dB |
| mf D4 | -29.8 dB | -8.6 dB | -32.2 dB | -17.5 dB | 8.9 dB |
| ff D4 | -29.3 dB | -12.5 dB | -31.5 dB | -14.9 dB | 2.4 dB |
| pp F4 | -36.1 dB | -8.6 dB | -34.3 dB | -10.9 dB | 2.2 dB |
| mf F4 | -32.2 dB | -9.9 dB | -32.2 dB | -17.5 dB | 7.6 dB |
| pp Ab4 | -34.3 dB | -7.1 dB | -34.3 dB | -10.9 dB | 3.8 dB |
| ff B4 | -35.4 dB | -14.2 dB | -31.5 dB | -14.9 dB | 0.6 dB |
| pp D5 | -31.4 dB | -11.8 dB | -34.3 dB | -10.9 dB | 2.9 dB |
| mf D5 | -32.3 dB | -15.3 dB | -32.2 dB | -17.5 dB | 2.2 dB |
| pp F5 | -23.5 dB | -2.4 dB | -34.3 dB | -10.9 dB | 10.8 dB |
| mf F5 | -29.8 dB | -17.5 dB | -32.2 dB | -17.5 dB | 2.4 dB |
| ff F5 | -28.4 dB | -16.2 dB | -31.5 dB | -14.9 dB | 3.1 dB |
| ff Ab5 | -28.1 dB | -8.4 dB | -31.5 dB | -14.9 dB | 6.4 dB |
| ff B5 | -29.7 dB | -10.0 dB | -31.5 dB | -14.9 dB | 4.9 dB |
| pp D6 | -28.1 dB | -3.1 dB | -34.3 dB | -10.9 dB | 7.8 dB |
| mf D6 | -28.2 dB | -11.7 dB | -32.2 dB | -17.5 dB | 5.9 dB |
| mf F6 | -26.3 dB | -20.7 dB | -32.2 dB | -17.5 dB | 5.9 dB |
| ff F6 | -28.1 dB | -12.8 dB | -31.5 dB | -14.9 dB | 3.4 dB |
| mf Ab6 | -25.7 dB | -12.3 dB | -32.2 dB | -17.5 dB | 6.5 dB |
| pp B6 | -30.2 dB | -23.7 dB | -34.3 dB | -10.9 dB | 4.1 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp B3 | 1.3 dB | 0.2 dB | +0.2 cents | 1.6 dB |
| mf B3 | 1.3 dB | 0.3 dB | -0.0 cents | 0.7 dB |
| ff B3 | 1.1 dB | 0.1 dB | +0.1 cents | 0.3 dB |
| pp D4 | 1.2 dB | 0.2 dB | +0.1 cents | 1.2 dB |
| mf D4 | 0.9 dB | 0.3 dB | -0.0 cents | 0.6 dB |
| ff D4 | 0.9 dB | 0.2 dB | -0.3 cents | 0.8 dB |
| pp F4 | 0.8 dB | 0.2 dB | +0.2 cents | 0.4 dB |
| mf F4 | 0.9 dB | 0.2 dB | -0.1 cents | 0.7 dB |
| ff F4 | 0.5 dB | 0.0 dB | +0.0 cents | 1.1 dB |
| pp Ab4 | 0.8 dB | 0.3 dB | +0.0 cents | 1.0 dB |
| mf Ab4 | 0.5 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| ff Ab4 | 0.4 dB | 0.1 dB | +0.2 cents | 1.1 dB |
| pp B4 | 0.4 dB | 0.3 dB | +0.0 cents | 0.9 dB |
| mf B4 | 0.4 dB | 0.2 dB | -0.2 cents | 1.3 dB |
| ff B4 | 0.4 dB | 0.1 dB | -0.3 cents | 1.1 dB |
| pp D5 | 0.9 dB | 0.3 dB | -0.1 cents | 1.8 dB |
| mf D5 | 0.5 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| ff D5 | 0.4 dB | 0.1 dB | -0.0 cents | 2.1 dB |
| pp F5 | 1.2 dB | 0.3 dB | -0.1 cents | 1.5 dB |
| mf F5 | 0.4 dB | 0.3 dB | +0.0 cents | 1.8 dB |
| ff F5 | 0.6 dB | 0.1 dB | -0.1 cents | 1.5 dB |
| pp Ab5 | 0.2 dB | 0.0 dB | +0.0 cents | 2.3 dB |
| mf Ab5 | 0.6 dB | 0.2 dB | +0.0 cents | 1.9 dB |
| ff Ab5 | 0.4 dB | 0.1 dB | +0.2 cents | 2.3 dB |
| pp B5 | 0.1 dB | 0.0 dB | +0.0 cents | 1.9 dB |
| mf B5 | 0.2 dB | 0.0 dB | -0.0 cents | 1.5 dB |
| ff B5 | 0.4 dB | 0.1 dB | +0.1 cents | 1.7 dB |
| pp D6 | 0.9 dB | 0.4 dB | +0.1 cents | 3.0 dB |
| mf D6 | 0.4 dB | 0.3 dB | +0.0 cents | 2.0 dB |
| ff D6 | 0.3 dB | 0.1 dB | +0.1 cents | 0.9 dB |
| pp F6 | 0.6 dB | 0.3 dB | +0.0 cents | 1.9 dB |
| mf F6 | 0.7 dB | 0.1 dB | +0.1 cents | 1.0 dB |
| ff F6 | 0.5 dB | 0.3 dB | +0.1 cents | 0.5 dB |
| pp Ab6 | 0.5 dB | 0.0 dB | +0.1 cents | 1.9 dB |
| mf Ab6 | 1.1 dB | 0.2 dB | +0.1 cents | 0.7 dB |
| ff Ab6 | 0.3 dB | 0.1 dB | +0.0 cents | 0.4 dB |
| pp B6 | 1.6 dB | 0.0 dB | +0.0 cents | 1.2 dB |
| mf B6 | 0.3 dB | 0.1 dB | +0.1 cents | 0.3 dB |
| ff B6 | 0.2 dB | 0.1 dB | +0.0 cents | 0.2 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp B3 | 1.00–1.50 s | no vibrato | 0.14 dB, 1.03 cents, 2.47 cents, 2.66 dB | 0.34 dB, 5.41 cents, 5.83 cents, 3.01 dB | ✓ |
| mf B3 | 0.80–1.86 s | 5.08 | 1.15 dB, 12.62 cents, 7.05 cents, 3.37 dB | 2.00 dB, 14.24 cents, 11.60 cents, 3.40 dB | ✓ |
| ff B3 | 1.27–1.78 s | no vibrato | 0.08 dB, 1.61 cents, 6.80 cents, 1.55 dB | 2.11 dB, 11.58 cents, 9.32 cents, 4.33 dB | ✓ |
| pp D4 | 0.72–1.74 s | 4.93 | 0.10 dB, 4.35 cents, 1.58 cents, 1.70 dB | 0.83 dB, 11.66 cents, 7.06 cents, 2.97 dB | ✓ |
| mf D4 | 0.74–1.79 s | 4.92 | 0.85 dB, 2.69 cents, 8.10 cents, 1.38 dB | 1.91 dB, 13.43 cents, 10.32 cents, 2.44 dB | ✓ |
| ff D4 | 0.54–1.63 s | 5.06 | 0.08 dB, 2.40 cents, 3.73 cents, 2.11 dB | 2.96 dB, 16.56 cents, 12.47 cents, 3.71 dB | ✓ |
| pp F4 | 0.39–1.17 s | 4.03 | 0.38 dB, 5.72 cents, 7.33 cents, 0.57 dB | 1.51 dB, 10.93 cents, 8.22 cents, 1.18 dB | ✓ |
| mf F4 | 0.83–1.91 s | 4.97 | 1.69 dB, 7.61 cents, 3.92 cents, 1.36 dB | 2.16 dB, 13.40 cents, 9.76 cents, 1.67 dB | ✓ |
| ff F4 | 0.75–1.76 s | 5.03 | 1.57 dB, 8.68 cents, 2.35 cents, 0.25 dB | 3.89 dB, 11.22 cents, 8.63 cents, 1.11 dB | ✓ |
| pp Ab4 | 0.65–1.66 s | 5.10 | 0.39 dB, 9.28 cents, 2.47 cents, 0.85 dB | 2.15 dB, 10.34 cents, 8.35 cents, 1.84 dB | ✓ |
| mf Ab4 | 1.59–2.10 s | no vibrato | 0.15 dB, 2.10 cents, 3.49 cents, 0.38 dB | 2.23 dB, 14.82 cents, 11.23 cents, 0.94 dB | ✓ |
| ff Ab4 | 0.73–1.53 s | 4.00 | 0.92 dB, 10.46 cents, 10.46 cents, 1.14 dB | 5.58 dB, 20.09 cents, 29.17 cents, 1.98 dB | ✓ |
| pp B4 | 0.85–1.80 s | 4.93 | 1.41 dB, 8.36 cents, 3.61 cents, 1.55 dB | 2.86 dB, 16.02 cents, 11.66 cents, 2.62 dB | ✓ |
| mf B4 | 1.07–2.08 s | 4.95 | 0.86 dB, 6.48 cents, 0.67 cents, 0.50 dB | 2.31 dB, 12.24 cents, 11.25 cents, 1.05 dB | ✓ |
| ff B4 | 0.76–1.91 s | 5.97 | 1.86 dB, 13.30 cents, 0.75 cents, 0.67 dB | 3.19 dB, 21.33 cents, 20.65 cents, 1.26 dB | ✓ |
| pp D5 | 1.13–1.62 s | no vibrato | 0.92 dB, 1.13 cents, 3.40 cents, 1.43 dB | 1.01 dB, 5.14 cents, 3.82 cents, 1.84 dB | ✓ |
| mf D5 | 0.85–1.84 s | 4.94 | 0.34 dB, 3.00 cents, 3.27 cents, 1.18 dB | 2.12 dB, 12.53 cents, 9.24 cents, 1.38 dB | ✓ |
| ff D5 | 0.75–1.91 s | 6.10 | 0.39 dB, 1.39 cents, 4.33 cents, 1.35 dB | 2.47 dB, 19.07 cents, 17.18 cents, 1.64 dB | ✓ |
| pp F5 | 1.57–2.06 s | no vibrato | 0.75 dB, 2.24 cents, 3.80 cents, 1.48 dB | 2.66 dB, 7.34 cents, 6.60 cents, 3.02 dB | ✓ |
| mf F5 | 0.65–1.82 s | 5.92 | 0.68 dB, 1.86 cents, 7.12 cents, 1.53 dB | 1.79 dB, 13.55 cents, 12.03 cents, 2.55 dB | ✓ |
| ff F5 | 0.85–1.85 s | 4.94 | 0.24 dB, 0.92 cents, 5.04 cents, 2.00 dB | 2.35 dB, 17.01 cents, 11.12 cents, 3.14 dB | ✓ |
| pp Ab5 | 0.85–1.91 s | 4.95 | 0.56 dB, 3.27 cents, 0.53 cents, 0.21 dB | 1.92 dB, 7.76 cents, 5.05 cents, 1.07 dB | ✓ |
| mf Ab5 | 1.45–2.02 s | 2.92 | 0.71 dB, 11.95 cents, 1.51 cents, 0.52 dB | 1.82 dB, 13.06 cents, 9.63 cents, 1.26 dB | ✓ |
| ff Ab5 | 0.92–2.03 s | 5.93 | 0.97 dB, 4.20 cents, 2.50 cents, 0.48 dB | 1.31 dB, 19.83 cents, 16.16 cents, 2.32 dB | ✓ |
| pp B5 | 1.29–1.78 s | no vibrato | 0.89 dB, 3.37 cents, 6.24 cents, 0.44 dB | 1.84 dB, 5.68 cents, 6.21 cents, 0.41 dB | ✗ |
| mf B5 | 0.93–2.10 s | 5.93 | 1.45 dB, 7.14 cents, 5.98 cents, 0.37 dB | 1.92 dB, 19.38 cents, 17.23 cents, 1.10 dB | ✓ |
| ff B5 | 0.70–1.82 s | 5.94 | 1.38 dB, 13.16 cents, 6.48 cents, 0.33 dB | 1.69 dB, 26.54 cents, 19.02 cents, 3.23 dB | ✓ |
| pp D6 | 1.42–1.91 s | no vibrato | 0.08 dB, 0.47 cents, 0.92 cents, 1.29 dB | 1.25 dB, 3.29 cents, 4.95 cents, 2.79 dB | ✓ |
| mf D6 | 0.89–1.92 s | 5.01 | 0.71 dB, 3.11 cents, 3.79 cents, 1.17 dB | 3.24 dB, 13.52 cents, 10.16 cents, 2.55 dB | ✓ |
| ff D6 | 1.05–2.04 s | 4.93 | 1.02 dB, 9.12 cents, 3.38 cents, 0.83 dB | 1.96 dB, 19.48 cents, 14.52 cents, 1.79 dB | ✓ |
| pp F6 | 1.24–1.75 s | no vibrato | 0.10 dB, 0.71 cents, 1.75 cents, 0.29 dB | 1.42 dB, 3.54 cents, 3.39 cents, 0.91 dB | ✓ |
| mf F6 | 0.74–1.66 s | 5.10 | 1.46 dB, 5.61 cents, 0.70 cents, 1.59 dB | 2.69 dB, 9.88 cents, 10.24 cents, 2.32 dB | ✓ |
| ff F6 | 1.00–2.01 s | 4.98 | 0.66 dB, 5.25 cents, 1.62 cents, 0.93 dB | 3.15 dB, 19.11 cents, 13.54 cents, 2.29 dB | ✓ |
| pp Ab6 | 1.07–1.57 s | no vibrato | 0.55 dB, 1.14 cents, 1.23 cents, 1.30 dB | 0.58 dB, 5.98 cents, 4.16 cents, 1.50 dB | ✓ |
| mf Ab6 | 0.83–1.85 s | 5.01 | 0.37 dB, 3.96 cents, 1.12 cents, 1.81 dB | 1.10 dB, 10.77 cents, 8.95 cents, 3.61 dB | ✓ |
| ff Ab6 | 0.94–2.13 s | 5.95 | 2.06 dB, 12.33 cents, 1.35 cents, 1.23 dB | 2.99 dB, 17.64 cents, 13.78 cents, 2.05 dB | ✓ |
| pp B6 | 0.73–1.24 s | no vibrato | 0.72 dB, 0.81 cents, 1.29 cents, 0.89 dB | 1.40 dB, 1.47 cents, 1.10 cents, 2.35 dB | ✗ |
| mf B6 | 0.94–2.02 s | 5.07 | 0.53 dB, 6.03 cents, 1.22 cents, 1.07 dB | 3.02 dB, 11.23 cents, 8.34 cents, 1.60 dB | ✓ |
| ff B6 | 0.96–1.97 s | 4.96 | 0.28 dB, 0.74 cents, 0.40 cents, 0.90 dB | 2.30 dB, 9.02 cents, 7.84 cents, 1.12 dB | ✓ |

## Misses

- **ff Ab5** (fits tried: 4 keyframes, 0 partials: 3.0 dB):
  - Noise bands 2.8 dB (target 2 dB, ceiling 2.3 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **ff B5** (fits tried: 4 keyframes, 0 partials: 2.2 dB):
  - Noise bands 2.0 dB (target 2 dB, ceiling 1.7 dB): the noise level. The noise follows the amp, having done no better at its own level, and its level goes no higher than 1 nor a band's gain than 16, so noise louder against the tone than that, as a pick's or a bow's scratch at the attack, can't play: where the recording's noise is loudest, the render's is 3.9 dB under it.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **pp D6**: Noise bands 2.7 dB (target 2 dB, ceiling 3.0 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp B3 | B3 (246.9 Hz), tuned +10.5 cents | -22.2 dB | – | 0.01, 0.32, 0.58, 1.00, 1.50, 1.95 s | 5, own level | 19, 52, 6, 93 |
| mf B3 | B3 (246.9 Hz), tuned +4.1 cents | -16.7 dB | – | 0.05, 0.20, 0.34, 0.41, 0.50, 0.61, 0.68, 0.80, 0.87, 0.93, 1.68, 1.78, 1.86, 2.03, 2.10, 2.19 s | 7, own level | 48, 71, 14, 123 |
| ff B3 | B3 (246.9 Hz), tuned -8.3 cents | -16.3 dB | – | 0.07, 0.11, 0.19, 0.33, 0.47, 0.75, 0.82, 0.97, 1.04, 1.18, 1.27, 1.66, 1.72, 1.78, 1.86, 1.99 s | 5 | 49, 63, 15, 119 |
| pp D4 | D4 (293.7 Hz), tuned +15.1 cents | -17.4 dB | – | 0.02, 0.64, 0.72, 0.83, 1.50, 1.74, 2.12, 2.26 s | 7 | 27, 71, 7, 134 |
| mf D4 | D4 (293.7 Hz), tuned +8.5 cents | -14.3 dB | – | 0.08, 0.13, 0.63, 0.74, 0.86, 1.79, 1.95, 2.37 s | 8, own level | 45, 68, 7, 114 |
| ff D4 | D4 (293.7 Hz), tuned +6.9 cents | -13.4 dB | – | 0.08, 0.13, 0.32, 0.39, 0.54, 0.66, 0.72, 0.79, 0.88, 0.95, 1.47, 1.63, 1.69, 1.83, 2.01, 2.29 s | 7, own level | 55, 64, 13, 120 |
| pp F4 | F4 (349.2 Hz), tuned +7.3 cents | -16.9 dB | – | 0.02, 0.39, 0.49, 1.17, 1.47, 2.30 s | 5, own level | 30, 53, 5, 78 |
| mf F4 | F4 (349.2 Hz), tuned +1.1 cents | -11.4 dB | – | 0.48, 0.83, 1.91, 2.51 s | 5, own level | 54, 80, 4, 141 |
| ff F4 | F4 (349.2 Hz), tuned -5.8 cents | -7.3 dB | – | 0.03, 0.41, 0.75, 1.43, 1.76, 2.26 s | 7, own level | 47, 63, 6, 128 |
| pp Ab4 | Ab4 (415.3 Hz), tuned +8.4 cents | -13.4 dB | – | 0.33, 0.65, 1.66, 2.26 s | 7, own level | 48, 64, 4, 125 |
| mf Ab4 | Ab4 (415.3 Hz), tuned +3.5 cents | -7.4 dB | – | 0.21, 0.40, 0.80, 1.59, 2.10, 2.34 s | 7, own level | 46, 91, 6, 156 |
| ff Ab4 | Ab4 (415.3 Hz), tuned -3.8 cents | -3.2 dB | – | 0.53, 0.73, 0.80, 1.53 s | 8, own level | 58, 63, 5, 112 |
| pp B4 | B4 (493.9 Hz), tuned +1.0 cents | -8.3 dB | – | 0.85, 0.91, 1.80, 2.39 s | 7, own level | 45, 75, 4, 136 |
| mf B4 | B4 (493.9 Hz), tuned -9.1 cents | -5.5 dB | – | 1.07, 1.34, 2.08, 2.44 s | 7, own level | 46, 74, 4, 160 |
| ff B4 | B4 (493.9 Hz), tuned -19.2 cents | -5.3 dB | – | 0.04, 0.76, 1.61, 1.91 s | 6, own level | 57, 100, 5, 150 |
| pp D5 | D5 (587.3 Hz), tuned +5.1 cents | -11.8 dB | – | 1.13, 1.18, 1.62, 2.10 s | 6, own level | 34, 42, 4, 138 |
| mf D5 | D5 (587.3 Hz), tuned -5.7 cents | -8.6 dB | – | 0.19, 0.56, 0.85, 1.84 s | 8, own level | 54, 63, 5, 128 |
| ff D5 | D5 (587.3 Hz), tuned -13.3 cents | -7.5 dB | – | 0.17, 0.30, 0.75, 0.82, 1.02, 1.71, 1.91, 2.00 s | 7, own level | 48, 70, 8, 157 |
| pp F5 | F5 (698.5 Hz), tuned +9.9 cents | -15.9 dB | – | 0.44, 1.57, 2.06, 2.42 s | 8, own level | 54, 56, 4, 166 |
| mf F5 | F5 (698.5 Hz), tuned -0.9 cents | -8.5 dB | – | 0.42, 0.65, 1.00, 1.82 s | 4 | 47, 67, 5, 147 |
| ff F5 | F5 (698.5 Hz), tuned -13.0 cents | -9.7 dB | – | 0.30, 0.85, 1.85, 2.18 s | 7, own level | 50, 72, 4, 165 |
| pp Ab5 | Ab5 (830.6 Hz), tuned +14.9 cents | -2.9 dB | – | 0.34, 0.85, 1.63, 1.91 s | 4 | 44, 53, 5, 150 |
| mf Ab5 | Ab5 (830.6 Hz), tuned +6.6 cents | -5.9 dB | – | 0.14, 0.96, 1.45, 2.02 s | 7 | 46, 76, 5, 84 |
| ff Ab5 | Ab5 (830.6 Hz), tuned -18.0 cents | -7.4 dB | – | 0.41, 0.92, 0.99, 2.03 s | 4 | 43, 104, 5, 171 |
| pp B5 | B5 (987.8 Hz), tuned +7.3 cents | -2.8 dB | – | 0.34, 1.29, 1.78, 1.89 s | 6, own level | 42, 40, 4, 144 |
| mf B5 | B5 (987.8 Hz), tuned -12.9 cents | -3.7 dB | – | 0.47, 0.93, 1.84, 2.10 s | 4, own level | 50, 96, 5, 187 |
| ff B5 | B5 (987.8 Hz), tuned -29.9 cents | -6.1 dB | – | 0.25, 0.70, 1.68, 1.82 s | 4 | 46, 107, 5, 163 |
| pp D6 | D6 (1174.7 Hz), tuned +6.9 cents | -12.2 dB | – | 0.17, 1.42, 1.91, 2.16 s | 6 | 47, 42, 4, 155 |
| mf D6 | D6 (1174.7 Hz), tuned -11.2 cents | -7.3 dB | – | 0.40, 0.89, 1.62, 1.92 s | 6, own level | 56, 73, 5, 174 |
| ff D6 | D6 (1174.7 Hz), tuned -29.6 cents | -3.7 dB | – | 0.66, 1.05, 1.28, 2.04 s | 5 | 50, 98, 5, 179 |
| pp F6 | F6 (1396.9 Hz), tuned -3.3 cents | -4.1 dB | – | 0.88, 1.24, 1.75, 2.16 s | 6, own level | 46, 40, 4, 146 |
| mf F6 | F6 (1396.9 Hz), tuned -22.5 cents | -7.8 dB | – | 0.20, 0.74, 0.79, 1.66 s | 7, own level | 52, 61, 5, 141 |
| ff F6 | F6 (1396.9 Hz), tuned -46.1 cents | -4.1 dB | – | 0.19, 0.68, 1.00, 2.01 s | 4, own level | 61, 87, 5, 170 |
| pp Ab6 | Ab6 (1661.2 Hz), tuned -16.5 cents | 0.1 dB | – | 1.07, 1.14, 1.57, 1.71 s | 7, own level | 33, 26, 4, 127 |
| mf Ab6 | Ab6 (1661.2 Hz), tuned -21.4 cents | -5.8 dB | – | 0.18, 0.83, 1.85, 1.98 s | 7, own level | 40, 71, 4, 152 |
| ff Ab6 | Ab6 (1661.2 Hz), tuned -44.8 cents | 3.3 dB | – | 0.47, 0.94, 1.74, 2.13 s | 5, own level | 56, 89, 5, 177 |
| pp B6 | B6 (1975.5 Hz), tuned -8.6 cents | -3.5 dB | – | 0.04, 0.73, 1.24, 1.38 s | 6, own level | 27, 16, 4, 98 |
| mf B6 | B6 (1975.5 Hz), tuned -41.3 cents | 8.0 dB | – | 0.04, 0.37, 0.94, 2.02 s | 5, own level | 55, 72, 5, 153 |
| ff B6 | B6 (1975.5 Hz), tuned -39.1 cents | 8.3 dB | – | 0.76, 0.96, 1.46, 1.97 s | 5, own level | 63, 74, 5, 165 |
