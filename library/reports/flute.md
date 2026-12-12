# Flute: analysis report

Written by `synth-analyze build library/flute.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**39 of 39 zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp B3 | Bb3–C4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B3 | loop | 6 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.0 dB ✓ |
| mf B3 | Bb3–C4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B3 | loop | 16 | 0 | 2.8 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 6 % ✓ | 0.7 dB ✓ | +0.0 dB ✓ |
| ff B3 | Bb3–C4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B3 | loop | 16 | 0 | 2.7 dB ✓ | 0.4 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.0 dB ✓ |
| pp D4 | Db4–Eb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 D4 | loop | 6 | 0 | 3.0 dB ✓ | 0.4 dB ✓ | +0.6 cents ✓ | 0 % ✓ | 1 % ✓ | 0.9 dB ✓ | +0.0 dB ✓ |
| mf D4 | Db4–Eb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 D4 | loop | 8 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | -0.0 dB ✓ |
| ff D4 | Db4–Eb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 D4 | loop | 16 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 4 % ✓ | 1.2 dB ✓ | +0.0 dB ✓ |
| pp F4 | E4–Gb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 F4 | loop | 4 | 0 | 3.0 dB ✓ | 0.2 dB ✓ | +0.6 cents ✓ | 0 % ✓ | 3 % ✓ | 1.5 dB ✓ | +0.0 dB ✓ |
| mf F4 | E4–Gb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 F4 | loop | 4 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.5 dB ✓ | -0.0 dB ✓ |
| ff F4 | E4–Gb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 F4 | loop | 6 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | -0.0 dB ✓ |
| pp Ab4 | G4–A4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 Ab4 | loop | 4 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 6 % ✓ | 0.5 dB ✓ | +0.0 dB ✓ |
| mf Ab4 | G4–A4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 Ab4 | loop | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 0 % ✓ | 0.7 dB ✓ | -0.0 dB ✓ |
| ff Ab4 | G4–A4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 Ab4 | loop | 4 | 0 | 2.8 dB ✓ | 0.6 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 2 % ✓ | 1.1 dB ✓ | -0.0 dB ✓ |
| pp B4 | Bb4–C5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B4 | loop | 8 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 2 % ✓ | 0.5 dB ✓ | +0.0 dB ✓ |
| mf B4 | Bb4–C5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B4 | loop | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | +0.0 dB ✓ |
| ff B4 | Bb4–C5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B4 | loop | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 2 % ✓ | 0.6 dB ✓ | +0.0 dB ✓ |
| pp D5 | Db5–Eb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 D5 | loop | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -0.0 dB ✓ |
| mf D5 | Db5–Eb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 D5 | loop | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 4 % ✓ | 0.5 dB ✓ | -0.0 dB ✓ |
| ff D5 | Db5–Eb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 D5 | loop | 8 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | -0.4 cents ✓ | 0 % ✓ | 3 % ✓ | 0.5 dB ✓ | +0.0 dB ✓ |
| pp F5 | E5–Gb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 F5 | loop | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +0.0 dB ✓ |
| mf F5 | E5–Gb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 F5 | loop | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 4 % ✓ | 0.9 dB ✓ | -0.0 dB ✓ |
| ff F5 | E5–Gb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 F5 | loop | 4 | 0 | 2.5 dB ✓ | 0.3 dB ✓ | -0.6 cents ✓ | 0 % ✓ | 2 % ✓ | 0.4 dB ✓ | +0.0 dB ✓ |
| pp Ab5 | G5–A5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 Ab5 | loop | 4 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | 0 % ✓ | 6 % ✓ | 0.3 dB ✓ | +0.0 dB ✓ |
| mf Ab5 | G5–A5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 Ab5 | loop | 4 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 3 % ✓ | 0.8 dB ✓ | +0.0 dB ✓ |
| ff Ab5 | G5–A5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 Ab5 | loop | 4 | 0 | 2.9 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | +0.0 dB ✓ |
| pp B5 | Bb5–C6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 B5 | loop | 4 | 0 | 1.2 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | -0.0 dB ✓ |
| mf B5 | Bb5–C6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 B5 | loop | 4 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 2 % ✓ | 0.6 dB ✓ | +0.0 dB ✓ |
| ff B5 | Bb5–C6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 B5 | loop | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | -0.0 dB ✓ |
| pp D6 | Db6–Eb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 D6 | loop | 4 | 0 | 2.5 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.0 dB ✓ |
| mf D6 | Db6–Eb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 D6 | loop | 4 | 0 | 2.2 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 4 % ✓ | 0.4 dB ✓ | +0.0 dB ✓ |
| ff D6 | Db6–Eb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 D6 | loop | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 2 % ✓ | 1.1 dB ✓ | -0.0 dB ✓ |
| pp F6 | E6–Gb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 F6 | loop | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +0.0 dB ✓ |
| mf F6 | E6–Gb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 F6 | loop | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | 0 % ✓ | 5 % ✓ | 0.7 dB ✓ | -0.0 dB ✓ |
| ff F6 | E6–Gb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 F6 | loop | 6 | 0 | 2.5 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | 0 % ✓ | 3 % ✓ | 1.2 dB ✓ | +0.0 dB ✓ |
| pp Ab6 | G6–A6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 Ab6 | loop | 4 | 0 | 0.6 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | -0.0 dB ✓ |
| mf Ab6 | G6–A6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 Ab6 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 9 % ✓ | 0.5 dB ✓ | +0.0 dB ✓ |
| ff Ab6 | G6–A6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 Ab6 | loop | 6 | 0 | 2.9 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | -0.0 dB ✓ |
| pp B6 | Bb6–C7 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 B6 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | -0.0 dB ✓ |
| mf B6 | Bb6–C7 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 B6 | loop | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 3 % ✓ | 0.9 dB ✓ | +0.0 dB ✓ |
| ff B6 | Bb6–C7 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 B6 | loop | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | -0.0 dB ✓ |
| Target | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 0.3 dB | 0.7 dB ✓ |
| pp | 2.9 dB | 4.4 dB ✗ |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp B3 | 1.6 dB | 0.2 dB | +0.1 cents | 1.3 dB |
| mf B3 | 1.3 dB | 0.3 dB | +0.0 cents | 0.6 dB |
| ff B3 | 1.1 dB | 0.2 dB | -0.4 cents | 0.4 dB |
| pp D4 | 1.1 dB | 0.2 dB | +0.4 cents | 1.2 dB |
| mf D4 | 1.1 dB | 0.3 dB | +0.0 cents | 0.6 dB |
| ff D4 | 1.1 dB | 0.3 dB | +0.1 cents | 0.9 dB |
| pp F4 | 0.9 dB | 0.2 dB | +0.5 cents | 0.7 dB |
| mf F4 | 0.8 dB | 1.3 dB | -0.1 cents | 0.6 dB |
| ff F4 | 0.5 dB | 0.1 dB | +0.1 cents | 0.7 dB |
| pp Ab4 | 1.1 dB | 0.2 dB | -0.2 cents | 1.5 dB |
| mf Ab4 | 0.5 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| ff Ab4 | 0.5 dB | 0.2 dB | -0.1 cents | 0.9 dB |
| pp B4 | 0.8 dB | 0.2 dB | -0.1 cents | 0.7 dB |
| mf B4 | 0.4 dB | 0.3 dB | -0.2 cents | 0.7 dB |
| ff B4 | 0.5 dB | 0.1 dB | +0.1 cents | 0.9 dB |
| pp D5 | 0.9 dB | 0.3 dB | -0.2 cents | 0.7 dB |
| mf D5 | 0.5 dB | 0.1 dB | -0.0 cents | 0.6 dB |
| ff D5 | 0.5 dB | 0.2 dB | +0.1 cents | 0.7 dB |
| pp F5 | 1.3 dB | 0.3 dB | +0.0 cents | 0.3 dB |
| mf F5 | 0.5 dB | 0.3 dB | +0.2 cents | 0.3 dB |
| ff F5 | 0.7 dB | 0.2 dB | +0.2 cents | 0.9 dB |
| pp Ab5 | 0.2 dB | 0.0 dB | +0.0 cents | 0.2 dB |
| mf Ab5 | 0.7 dB | 0.1 dB | +0.1 cents | 0.4 dB |
| ff Ab5 | 0.5 dB | 0.2 dB | +0.0 cents | 0.8 dB |
| pp B5 | 0.2 dB | 0.0 dB | -0.0 cents | 0.9 dB |
| mf B5 | 0.3 dB | 0.1 dB | -0.6 cents | 0.9 dB |
| ff B5 | 0.6 dB | 0.2 dB | +0.2 cents | 0.5 dB |
| pp D6 | 1.0 dB | 0.4 dB | +0.4 cents | 0.5 dB |
| mf D6 | 0.5 dB | 0.8 dB | -0.0 cents | 0.9 dB |
| ff D6 | 0.3 dB | 0.1 dB | +0.2 cents | 0.8 dB |
| pp F6 | 0.9 dB | 0.3 dB | +0.1 cents | 0.4 dB |
| mf F6 | 0.7 dB | 0.2 dB | +0.1 cents | 1.4 dB |
| ff F6 | 0.5 dB | 0.3 dB | +0.1 cents | 0.5 dB |
| pp Ab6 | 0.3 dB | 0.0 dB | +0.0 cents | 0.2 dB |
| mf Ab6 | 1.0 dB | 0.3 dB | +0.0 cents | 1.0 dB |
| ff Ab6 | 0.4 dB | 0.1 dB | -0.1 cents | 0.8 dB |
| pp B6 | 1.5 dB | 0.1 dB | -0.0 cents | 0.5 dB |
| mf B6 | 0.4 dB | 0.1 dB | +0.2 cents | 1.3 dB |
| ff B6 | 0.3 dB | 0.1 dB | +0.1 cents | 0.6 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp B3 | 1.00–1.50 s | no vibrato | 0.17 dB, 1.29 cents, 2.50 cents, 1.54 dB | 0.38 dB, 5.66 cents, 5.23 cents, 2.81 dB | ✓ |
| mf B3 | 0.84–1.90 s | 5.07 | 1.29 dB, 10.34 cents, 3.36 cents, 3.35 dB | 2.01 dB, 10.61 cents, 9.76 cents, 4.12 dB | ✓ |
| ff B3 | 1.31–1.82 s | no vibrato | 0.35 dB, 1.27 cents, 7.27 cents, 1.67 dB | 2.02 dB, 12.01 cents, 10.00 cents, 4.33 dB | ✓ |
| pp D4 | 0.72–1.74 s | 4.93 | 0.09 dB, 4.63 cents, 1.34 cents, 1.47 dB | 0.85 dB, 11.11 cents, 8.83 cents, 2.65 dB | ✓ |
| mf D4 | 0.77–1.82 s | 4.92 | 0.86 dB, 2.64 cents, 7.97 cents, 2.14 dB | 2.16 dB, 14.00 cents, 9.69 cents, 2.86 dB | ✓ |
| ff D4 | 0.57–1.66 s | 5.05 | 0.11 dB, 1.95 cents, 2.83 cents, 1.54 dB | 2.93 dB, 16.22 cents, 12.03 cents, 3.90 dB | ✓ |
| pp F4 | 0.39–1.17 s | 4.03 | 0.55 dB, 5.32 cents, 8.74 cents, 1.32 dB | 1.48 dB, 11.85 cents, 8.96 cents, 1.65 dB | ✓ |
| mf F4 | 1.05–2.15 s | 5.05 | 0.85 dB, 6.28 cents, 1.19 cents, 0.96 dB | 1.53 dB, 12.74 cents, 9.74 cents, 1.89 dB | ✓ |
| ff F4 | 0.82–1.83 s | 5.02 | 1.25 dB, 7.00 cents, 2.46 cents, 0.63 dB | 3.89 dB, 10.55 cents, 9.03 cents, 1.60 dB | ✓ |
| pp Ab4 | 0.66–1.66 s | 5.08 | 0.66 dB, 7.64 cents, 4.29 cents, 0.99 dB | 2.02 dB, 9.81 cents, 7.98 cents, 1.76 dB | ✓ |
| mf Ab4 | 0.92–1.97 s | 5.01 | 0.41 dB, 1.54 cents, 6.93 cents, 0.47 dB | 1.87 dB, 10.12 cents, 9.11 cents, 0.96 dB | ✓ |
| ff Ab4 | 0.79–1.59 s | 4.00 | 0.40 dB, 3.35 cents, 11.50 cents, 0.94 dB | 5.44 dB, 17.57 cents, 20.81 cents, 1.70 dB | ✓ |
| pp B4 | 0.90–1.85 s | 4.93 | 1.36 dB, 7.97 cents, 4.10 cents, 4.58 dB | 2.82 dB, 16.14 cents, 11.10 cents, 4.44 dB | ✗ |
| mf B4 | 1.11–2.12 s | 4.93 | 0.99 dB, 6.43 cents, 2.91 cents, 0.45 dB | 2.52 dB, 11.66 cents, 10.23 cents, 1.01 dB | ✓ |
| ff B4 | 0.87–2.02 s | 5.98 | 1.77 dB, 12.65 cents, 0.24 cents, 0.56 dB | 3.35 dB, 21.14 cents, 24.06 cents, 1.20 dB | ✓ |
| pp D5 | 1.13–1.62 s | no vibrato | 0.96 dB, 1.01 cents, 4.42 cents, 1.03 dB | 1.05 dB, 5.29 cents, 4.02 cents, 1.42 dB | ✗ |
| mf D5 | 0.88–1.87 s | 4.93 | 0.23 dB, 3.87 cents, 3.04 cents, 1.16 dB | 2.25 dB, 12.48 cents, 8.91 cents, 1.30 dB | ✓ |
| ff D5 | 0.80–1.95 s | 6.06 | 0.16 dB, 0.29 cents, 6.12 cents, 1.26 dB | 2.20 dB, 20.30 cents, 16.67 cents, 1.89 dB | ✓ |
| pp F5 | 1.57–2.06 s | no vibrato | 0.76 dB, 1.65 cents, 2.39 cents, 2.17 dB | 2.55 dB, 8.90 cents, 10.47 cents, 3.36 dB | ✓ |
| mf F5 | 0.70–1.87 s | 5.92 | 0.21 dB, 2.62 cents, 8.84 cents, 0.96 dB | 1.82 dB, 13.28 cents, 12.05 cents, 2.08 dB | ✓ |
| ff F5 | 0.92–1.92 s | 4.93 | 0.24 dB, 0.12 cents, 4.90 cents, 2.58 dB | 2.42 dB, 17.42 cents, 11.63 cents, 2.74 dB | ✓ |
| pp Ab5 | 0.91–1.96 s | 4.91 | 0.58 dB, 1.92 cents, 1.48 cents, 0.27 dB | 2.05 dB, 7.10 cents, 5.88 cents, 0.86 dB | ✓ |
| mf Ab5 | 1.54–2.11 s | 2.92 | 0.59 dB, 12.10 cents, 0.91 cents, 1.08 dB | 1.82 dB, 12.86 cents, 11.18 cents, 1.33 dB | ✓ |
| ff Ab5 | 0.97–2.08 s | 5.93 | 0.97 dB, 4.89 cents, 2.30 cents, 0.78 dB | 1.53 dB, 20.43 cents, 17.54 cents, 2.51 dB | ✓ |
| pp B5 | 1.34–1.84 s | no vibrato | 0.86 dB, 3.85 cents, 6.48 cents, 0.32 dB | 1.76 dB, 6.22 cents, 6.68 cents, 0.59 dB | ✓ |
| mf B5 | 0.98–2.15 s | 5.92 | 1.57 dB, 7.04 cents, 3.34 cents, 0.51 dB | 1.77 dB, 19.25 cents, 18.60 cents, 0.93 dB | ✓ |
| ff B5 | 0.75–1.87 s | 5.94 | 1.68 dB, 13.66 cents, 7.44 cents, 0.39 dB | 1.71 dB, 26.07 cents, 22.37 cents, 3.57 dB | ✓ |
| pp D6 | 1.42–1.91 s | no vibrato | 0.19 dB, 1.13 cents, 0.84 cents, 1.86 dB | 1.26 dB, 3.85 cents, 3.79 cents, 2.48 dB | ✓ |
| mf D6 | 1.05–2.08 s | 5.01 | 0.42 dB, 1.05 cents, 2.40 cents, 1.16 dB | 3.32 dB, 14.07 cents, 11.23 cents, 1.93 dB | ✓ |
| ff D6 | 1.11–2.10 s | 4.93 | 0.81 dB, 10.05 cents, 4.72 cents, 2.54 dB | 1.93 dB, 18.44 cents, 15.75 cents, 2.07 dB | ✗ |
| pp F6 | 1.28–1.79 s | no vibrato | 0.09 dB, 0.22 cents, 2.05 cents, 0.27 dB | 1.50 dB, 2.95 cents, 3.80 cents, 1.12 dB | ✓ |
| mf F6 | 0.78–1.70 s | 5.09 | 1.78 dB, 6.13 cents, 2.11 cents, 2.18 dB | 2.36 dB, 10.71 cents, 11.30 cents, 2.84 dB | ✓ |
| ff F6 | 1.05–2.06 s | 4.98 | 0.72 dB, 5.64 cents, 2.79 cents, 2.03 dB | 3.01 dB, 21.06 cents, 13.49 cents, 2.26 dB | ✓ |
| pp Ab6 | 1.11–1.62 s | no vibrato | 0.53 dB, 1.22 cents, 1.10 cents, 1.00 dB | 0.55 dB, 5.49 cents, 3.67 cents, 0.56 dB | ✗ |
| mf Ab6 | 0.87–1.90 s | 5.06 | 0.36 dB, 3.82 cents, 1.59 cents, 2.07 dB | 1.24 dB, 10.25 cents, 9.26 cents, 2.29 dB | ✓ |
| ff Ab6 | 0.99–2.18 s | 5.96 | 2.13 dB, 12.65 cents, 2.03 cents, 1.40 dB | 3.09 dB, 17.12 cents, 14.13 cents, 1.46 dB | ✓ |
| pp B6 | 0.73–1.24 s | no vibrato | 0.71 dB, 0.88 cents, 1.45 cents, 1.27 dB | 1.44 dB, 1.43 cents, 1.08 cents, 2.90 dB | ✗ |
| mf B6 | 1.01–2.08 s | 5.01 | 0.61 dB, 6.53 cents, 1.99 cents, 0.85 dB | 3.08 dB, 11.01 cents, 9.90 cents, 1.78 dB | ✓ |
| ff B6 | 1.02–2.02 s | 4.91 | 0.10 dB, 0.36 cents, 0.21 cents, 0.52 dB | 2.27 dB, 9.46 cents, 7.19 cents, 1.15 dB | ✓ |

## Misses

None.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp B3 | B3 (246.9 Hz), tuned +10.5 cents | -23.9 dB | – | 0.01, 0.32, 0.58, 1.00, 1.50, 1.95 s | 5, own level | 19, 52, 6, 94 |
| mf B3 | B3 (246.9 Hz), tuned +3.9 cents | -17.6 dB | – | 0.36, 0.45, 0.51, 0.57, 0.65, 0.72, 0.84, 0.91, 0.97, 1.38, 1.67, 1.72, 1.82, 1.90, 2.06, 2.23 s | 6, own level | 53, 69, 15, 122 |
| ff B3 | B3 (246.9 Hz), tuned -8.4 cents | -17.2 dB | – | 0.11, 0.15, 0.24, 0.37, 0.54, 0.79, 0.86, 1.01, 1.08, 1.23, 1.31, 1.70, 1.77, 1.82, 1.92, 2.04 s | 4, own level | 56, 61, 15, 127 |
| pp D4 | D4 (293.7 Hz), tuned +15.1 cents | -19.1 dB | – | 0.02, 0.64, 0.72, 1.03, 1.74, 2.21 s | 6 | 27, 71, 6, 129 |
| mf D4 | D4 (293.7 Hz), tuned +8.5 cents | -15.0 dB | – | 0.15, 0.68, 0.77, 0.88, 1.79, 1.82, 1.97, 2.39 s | 5, own level | 48, 75, 7, 123 |
| ff D4 | D4 (293.7 Hz), tuned +6.9 cents | -14.1 dB | – | 0.11, 0.16, 0.35, 0.42, 0.57, 0.70, 0.77, 0.82, 0.92, 0.98, 1.50, 1.66, 1.73, 1.86, 2.05, 2.34 s | 4, own level | 57, 62, 13, 126 |
| pp F4 | F4 (349.2 Hz), tuned +7.3 cents | -18.4 dB | – | 0.39, 0.49, 1.17, 2.31 s | 3, own level | 30, 53, 4, 81 |
| mf F4 | F4 (349.2 Hz), tuned +1.1 cents | -12.3 dB | – | 0.64, 1.05, 2.15, 2.69 s | 4 | 68, 80, 4, 144 |
| ff F4 | F4 (349.2 Hz), tuned -5.7 cents | -8.5 dB | – | 0.10, 0.48, 0.82, 1.73, 1.83, 2.34 s | 7, own level | 53, 64, 6, 125 |
| pp Ab4 | Ab4 (415.3 Hz), tuned +8.6 cents | -15.1 dB | – | 0.36, 0.66, 1.66, 2.27 s | 6, own level | 47, 59, 4, 124 |
| mf Ab4 | Ab4 (415.3 Hz), tuned +3.5 cents | -9.7 dB | – | 0.92, 1.62, 1.97, 2.37 s | 4, own level | 44, 79, 4, 151 |
| ff Ab4 | Ab4 (415.3 Hz), tuned -3.9 cents | -4.1 dB | – | 0.60, 0.79, 0.87, 1.59 s | 5 | 65, 68, 5, 109 |
| pp B4 | B4 (493.9 Hz), tuned +1.1 cents | -10.2 dB | – | 0.03, 0.08, 0.82, 0.90, 0.92, 1.85, 2.39, 2.45 s | 7, own level | 50, 76, 7, 135 |
| mf B4 | B4 (493.9 Hz), tuned -9.0 cents | -6.4 dB | – | 1.11, 1.38, 2.12, 2.48 s | 5 | 50, 76, 4, 163 |
| ff B4 | B4 (493.9 Hz), tuned -19.0 cents | -6.1 dB | – | 0.12, 0.87, 1.73, 2.02 s | 5, own level | 64, 104, 5, 144 |
| pp D5 | D5 (587.3 Hz), tuned +5.1 cents | -13.5 dB | – | 1.13, 1.18, 1.62, 2.10 s | 5, own level | 33, 42, 4, 135 |
| mf D5 | D5 (587.3 Hz), tuned -5.6 cents | -9.6 dB | – | 0.22, 0.59, 0.88, 1.87 s | 5, own level | 56, 70, 5, 148 |
| ff D5 | D5 (587.3 Hz), tuned -13.6 cents | -10.0 dB | – | 0.07, 0.21, 0.36, 0.80, 1.41, 1.54, 1.95, 2.04 s | 5, own level | 48, 78, 8, 159 |
| pp F5 | F5 (698.5 Hz), tuned +9.9 cents | -17.6 dB | – | 0.44, 1.57, 2.06, 2.42 s | 7, own level | 55, 56, 4, 174 |
| mf F5 | F5 (698.5 Hz), tuned -0.5 cents | -9.5 dB | – | 0.48, 0.70, 1.04, 1.87 s | 6 | 46, 65, 5, 154 |
| ff F5 | F5 (698.5 Hz), tuned -13.0 cents | -10.5 dB | – | 0.36, 0.92, 1.92, 2.22 s | 5 | 56, 71, 4, 162 |
| pp Ab5 | Ab5 (830.6 Hz), tuned +14.9 cents | -4.6 dB | – | 0.39, 0.91, 1.68, 1.96 s | 4 | 49, 46, 5, 150 |
| mf Ab5 | Ab5 (830.6 Hz), tuned +6.4 cents | -7.0 dB | – | 0.23, 1.05, 1.54, 2.11 s | 6 | 53, 80, 5, 169 |
| ff Ab5 | Ab5 (830.6 Hz), tuned -17.6 cents | -8.1 dB | – | 0.46, 0.97, 1.04, 2.08 s | 4 | 49, 112, 5, 180 |
| pp B5 | B5 (987.8 Hz), tuned +7.3 cents | -4.5 dB | – | 0.39, 1.34, 1.84, 1.94 s | 5, own level | 45, 41, 4, 158 |
| mf B5 | B5 (987.8 Hz), tuned -13.3 cents | -4.6 dB | – | 0.49, 0.98, 2.03, 2.15 s | 6 | 49, 96, 5, 178 |
| ff B5 | B5 (987.8 Hz), tuned -30.0 cents | -6.9 dB | – | 0.30, 0.75, 1.73, 1.87 s | 7, own level | 51, 108, 5, 163 |
| pp D6 | D6 (1174.7 Hz), tuned +6.9 cents | -14.0 dB | – | 0.17, 1.42, 1.91, 2.16 s | 3, own level | 48, 42, 4, 164 |
| mf D6 | D6 (1174.7 Hz), tuned -10.8 cents | -8.3 dB | – | 0.57, 1.05, 1.78, 2.08 s | 5, own level | 71, 74, 5, 179 |
| ff D6 | D6 (1174.7 Hz), tuned -29.2 cents | -4.5 dB | – | 0.71, 1.11, 1.33, 2.10 s | 3, own level | 58, 94, 5, 188 |
| pp F6 | F6 (1396.9 Hz), tuned -3.2 cents | -5.9 dB | – | 0.05, 0.16, 1.28, 1.79 s | 7, own level | 52, 43, 5, 153 |
| mf F6 | F6 (1396.9 Hz), tuned -22.2 cents | -8.7 dB | – | 0.24, 0.78, 0.82, 1.70 s | 4 | 59, 67, 5, 143 |
| ff F6 | F6 (1396.9 Hz), tuned -46.4 cents | -4.9 dB | – | 0.24, 0.78, 1.05, 1.14, 1.97, 2.06 s | 5 | 61, 88, 7, 173 |
| pp Ab6 | Ab6 (1661.2 Hz), tuned -16.6 cents | -1.5 dB | – | 1.11, 1.19, 1.62, 1.68 s | 4, own level | 40, 27, 4, 130 |
| mf Ab6 | Ab6 (1661.2 Hz), tuned -21.5 cents | -6.8 dB | – | 0.23, 0.87, 1.90, 2.00 s | 5, own level | 47, 64, 4, 156 |
| ff Ab6 | Ab6 (1661.2 Hz), tuned -44.9 cents | 2.6 dB | – | 0.14, 0.43, 0.73, 0.99, 1.79, 2.18 s | 5 | 64, 90, 7, 172 |
| pp B6 | B6 (1975.5 Hz), tuned -8.6 cents | -5.2 dB | – | 0.04, 0.73, 1.24, 1.38 s | 3, own level | 27, 16, 4, 109 |
| mf B6 | B6 (1975.5 Hz), tuned -41.5 cents | 7.1 dB | – | 0.17, 0.43, 1.01, 2.08 s | 5, own level | 61, 72, 5, 181 |
| ff B6 | B6 (1975.5 Hz), tuned -38.9 cents | 7.4 dB | – | 0.79, 1.02, 1.51, 2.02 s | 4, own level | 67, 84, 5, 194 |
