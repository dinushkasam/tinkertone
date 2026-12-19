# Flute: analysis report

Written by `synth-analyze build library/flute.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**39 of 39 zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp B3 | Bb3–C4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B3 | loop | 0 ms | 6 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| mf B3 | Bb3–C4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B3 | loop | 123 ms | 16 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 5 % ✓ | 0.7 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| ff B3 | Bb3–C4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B3 | loop | 76 ms | 16 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp D4 | Db4–Eb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 D4 | loop | 40 ms | 6 | 0 | 3.0 dB ✓ | 0.4 dB ✓ | +0.4 cents ✓ | 0 % ✓ | 2 % ✓ | 0.9 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| mf D4 | Db4–Eb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 D4 | loop | 57 ms | 6 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.5 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff D4 | Db4–Eb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 D4 | loop | 99 ms | 16 | 0 | 2.7 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 1.2 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp F4 | E4–Gb4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 F4 | loop | 51 ms | 4 | 0 | 3.0 dB ✓ | 0.2 dB ✓ | +0.6 cents ✓ | 0 % ✓ | 3 % ✓ | 1.5 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| mf F4 | E4–Gb4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 F4 | loop | 63 ms | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| ff F4 | E4–Gb4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 F4 | loop | 31 ms | 6 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| pp Ab4 | G4–A4 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 Ab4 | loop | 47 ms | 4 | 0 | 2.8 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| mf Ab4 | G4–A4 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 Ab4 | loop | 41 ms | 6 | 0 | 2.4 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| ff Ab4 | G4–A4 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 Ab4 | loop | 21 ms | 4 | 0 | 2.7 dB ✓ | 0.5 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 2 % ✓ | 1.0 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| pp B4 | Bb4–C5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.B3B4 B4 | loop | 22 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | -0.9 cents ✓ | 0 % ✓ | 2 % ✓ | 0.7 dB ✓ | -0.4 dB ✓ | -0.0 dB ✓ |
| mf B4 | Bb4–C5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.B3B4 B4 | loop | 29 ms | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | 1 % ✓ | 2 % ✓ | 1.4 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| ff B4 | Bb4–C5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.B3B4 B4 | loop | 32 ms | 4 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.4 cents ✓ | 0 % ✓ | 2 % ✓ | 0.6 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| pp D5 | Db5–Eb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 D5 | loop | 72 ms | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -0.6 dB ✓ | +0.0 dB ✓ |
| mf D5 | Db5–Eb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 D5 | loop | 42 ms | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 5 % ✓ | 0.6 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff D5 | Db5–Eb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 D5 | loop | 24 ms | 8 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 4 % ✓ | 0.7 dB ✓ | +0.0 dB ✓ | -0.0 dB ✓ |
| pp F5 | E5–Gb5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 F5 | loop | 116 ms | 4 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +1.1 dB ✓ | +0.1 dB ✓ |
| mf F5 | E5–Gb5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 F5 | loop | 51 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 4 % ✓ | 1.2 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| ff F5 | E5–Gb5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 F5 | loop | 17 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 2 % ✓ | 0.4 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| pp Ab5 | G5–A5 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 Ab5 | loop | 36 ms | 4 | 0 | 1.7 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 3 % ✓ | 0.4 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| mf Ab5 | G5–A5 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 Ab5 | loop | 21 ms | 4 | 0 | 2.8 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 3 % ✓ | 0.8 dB ✓ | +1.4 dB ✓ | +0.0 dB ✓ |
| ff Ab5 | G5–A5 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 Ab5 | loop | 32 ms | 4 | 0 | 2.9 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | 0 % ✓ | 3 % ✓ | 0.8 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| pp B5 | Bb5–C6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C5B5 B5 | loop | 29 ms | 4 | 0 | 1.2 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | -2.2 dB ✓ | -0.0 dB ✓ |
| mf B5 | Bb5–C6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C5B5 B5 | loop | 28 ms | 4 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 2 % ✓ | 0.9 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| ff B5 | Bb5–C6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C5B5 B5 | loop | 11 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 3 % ✓ | 0.6 dB ✓ | +1.8 dB ✓ | +0.0 dB ✓ |
| pp D6 | Db6–Eb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 D6 | loop | 111 ms | 4 | 0 | 2.5 dB ✓ | 0.7 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.1 dB ✓ | +0.1 dB ✓ |
| mf D6 | Db6–Eb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 D6 | loop | 40 ms | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| ff D6 | Db6–Eb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 D6 | loop | 21 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 2 % ✓ | 0.4 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| pp F6 | E6–Gb6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 F6 | loop | 68 ms | 4 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| mf F6 | E6–Gb6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 F6 | loop | 21 ms | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 6 % ✓ | 0.7 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| ff F6 | E6–Gb6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 F6 | loop | 12 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 2 % ✓ | 0.7 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| pp Ab6 | G6–A6 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 Ab6 | loop | 121 ms | 4 | 0 | 0.7 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| mf Ab6 | G6–A6 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 Ab6 | loop | 45 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 9 % ✓ | 0.3 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff Ab6 | G6–A6 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 Ab6 | loop | 17 ms | 4 | 0 | 3.0 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 3 % ✓ | 0.8 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp B6 | Bb6–C7 | 0.00–0.45 (checked at 0.25) | Flute.vib.pp.C6B6 B6 | loop | 7 ms | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| mf B6 | Bb6–C7 | 0.30–0.80 (checked at 0.55) | Flute.vib.mf.C6B6 B6 | loop | 29 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 3 % ✓ | 0.7 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| ff B6 | Bb6–C7 | 0.65–1.00 (checked at 0.90) | Flute.vib.ff.C6B6 B6 | loop | 12 ms | 4 | 0 | 2.4 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 4 % ✓ | 1.0 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 0.3 dB | 1.0 dB ✓ |
| pp | 2.9 dB | 3.4 dB ✓ |

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp B3 | -28.5 dB | 2.4 dB | -33.2 dB | -12.1 dB | 14.5 dB |
| mf B3 | -27.5 dB | -4.2 dB | -30.0 dB | -17.1 dB | 12.9 dB |
| ff B3 | -28.4 dB | -6.5 dB | -29.8 dB | -14.7 dB | 8.3 dB |
| pp D4 | -28.5 dB | 0.9 dB | -33.2 dB | -12.1 dB | 13.0 dB |
| mf D4 | -30.0 dB | -8.6 dB | -30.0 dB | -17.1 dB | 8.5 dB |
| ff D4 | -28.5 dB | -12.4 dB | -29.8 dB | -14.7 dB | 2.3 dB |
| mf F4 | -31.9 dB | -9.9 dB | -30.0 dB | -17.1 dB | 7.2 dB |
| pp Ab4 | -33.4 dB | -7.0 dB | -33.2 dB | -12.1 dB | 5.0 dB |
| ff B4 | -35.3 dB | -14.7 dB | -29.8 dB | -14.7 dB | 0.1 dB |
| pp D5 | -30.8 dB | -12.6 dB | -33.2 dB | -12.1 dB | 2.4 dB |
| mf D5 | -31.3 dB | -15.3 dB | -30.0 dB | -17.1 dB | 1.8 dB |
| pp F5 | -22.4 dB | -3.1 dB | -33.2 dB | -12.1 dB | 10.8 dB |
| mf F5 | -29.6 dB | -17.1 dB | -30.0 dB | -17.1 dB | 0.3 dB |
| ff F5 | -27.3 dB | -16.3 dB | -29.8 dB | -14.7 dB | 2.5 dB |
| pp Ab5 | -36.1 dB | -11.4 dB | -33.2 dB | -12.1 dB | 0.7 dB |
| ff Ab5 | -26.3 dB | -8.3 dB | -29.8 dB | -14.7 dB | 6.4 dB |
| mf B5 | -29.6 dB | -19.7 dB | -30.0 dB | -17.1 dB | 0.4 dB |
| ff B5 | -25.2 dB | -9.2 dB | -29.8 dB | -14.7 dB | 5.6 dB |
| pp D6 | -24.4 dB | -2.0 dB | -33.2 dB | -12.1 dB | 10.1 dB |
| mf D6 | -25.7 dB | -11.7 dB | -30.0 dB | -17.1 dB | 5.4 dB |
| mf F6 | -21.3 dB | -19.0 dB | -30.0 dB | -17.1 dB | 8.6 dB |
| ff F6 | -26.4 dB | -13.0 dB | -29.8 dB | -14.7 dB | 3.4 dB |
| mf Ab6 | -24.9 dB | -12.5 dB | -30.0 dB | -17.1 dB | 5.1 dB |
| pp B6 | -29.6 dB | -24.1 dB | -33.2 dB | -12.1 dB | 3.6 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp B3 | 1.6 dB | 0.2 dB | +0.1 cents | 1.3 dB |
| mf B3 | 1.3 dB | 0.2 dB | -0.3 cents | 0.6 dB |
| ff B3 | 1.1 dB | 0.2 dB | +0.1 cents | 0.4 dB |
| pp D4 | 1.1 dB | 0.2 dB | +0.4 cents | 1.2 dB |
| mf D4 | 1.0 dB | 0.2 dB | +0.2 cents | 0.6 dB |
| ff D4 | 1.0 dB | 0.2 dB | -0.2 cents | 1.1 dB |
| pp F4 | 0.9 dB | 0.2 dB | +0.5 cents | 0.7 dB |
| mf F4 | 0.9 dB | 0.2 dB | -0.2 cents | 0.6 dB |
| ff F4 | 0.5 dB | 0.0 dB | -0.0 cents | 0.8 dB |
| pp Ab4 | 1.0 dB | 0.2 dB | -0.0 cents | 0.7 dB |
| mf Ab4 | 0.5 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| ff Ab4 | 0.4 dB | 0.1 dB | -0.1 cents | 0.9 dB |
| pp B4 | 0.5 dB | 0.2 dB | -0.0 cents | 0.6 dB |
| mf B4 | 0.4 dB | 0.2 dB | -0.2 cents | 0.5 dB |
| ff B4 | 0.4 dB | 0.1 dB | +0.1 cents | 0.8 dB |
| pp D5 | 0.9 dB | 0.3 dB | -0.2 cents | 0.7 dB |
| mf D5 | 0.5 dB | 0.1 dB | -0.2 cents | 0.7 dB |
| ff D5 | 0.4 dB | 0.1 dB | -0.0 cents | 0.8 dB |
| pp F5 | 1.3 dB | 0.3 dB | +0.0 cents | 0.3 dB |
| mf F5 | 0.5 dB | 0.3 dB | -0.1 cents | 0.3 dB |
| ff F5 | 0.7 dB | 0.1 dB | +0.0 cents | 0.8 dB |
| pp Ab5 | 0.2 dB | 0.0 dB | +0.0 cents | 0.4 dB |
| mf Ab5 | 0.7 dB | 0.1 dB | -0.1 cents | 0.4 dB |
| ff Ab5 | 0.5 dB | 0.1 dB | +0.2 cents | 0.7 dB |
| pp B5 | 0.2 dB | 0.0 dB | -0.0 cents | 0.7 dB |
| mf B5 | 0.3 dB | 0.2 dB | +0.4 cents | 0.8 dB |
| ff B5 | 0.6 dB | 0.2 dB | +0.3 cents | 0.7 dB |
| pp D6 | 1.0 dB | 0.4 dB | +0.4 cents | 0.5 dB |
| mf D6 | 0.4 dB | 0.3 dB | -0.3 cents | 0.9 dB |
| ff D6 | 0.4 dB | 0.1 dB | +0.1 cents | 0.7 dB |
| pp F6 | 0.6 dB | 0.3 dB | +0.1 cents | 0.3 dB |
| mf F6 | 0.7 dB | 0.2 dB | -0.0 cents | 1.2 dB |
| ff F6 | 0.5 dB | 0.3 dB | -0.0 cents | 0.6 dB |
| pp Ab6 | 0.3 dB | 0.0 dB | +0.0 cents | 0.3 dB |
| mf Ab6 | 1.1 dB | 0.2 dB | +0.1 cents | 0.9 dB |
| ff Ab6 | 0.3 dB | 0.1 dB | +0.1 cents | 0.8 dB |
| pp B6 | 1.5 dB | 0.1 dB | -0.0 cents | 0.5 dB |
| mf B6 | 0.3 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| ff B6 | 0.3 dB | 0.1 dB | +0.0 cents | 0.9 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp B3 | 1.00–1.50 s | no vibrato | 0.17 dB, 1.29 cents, 2.50 cents, 1.54 dB | 0.38 dB, 5.66 cents, 5.23 cents, 2.81 dB | ✓ |
| mf B3 | 0.80–1.86 s | 5.08 | 1.21 dB, 11.76 cents, 1.79 cents, 3.46 dB | 2.02 dB, 11.60 cents, 9.17 cents, 4.32 dB | ✗ |
| ff B3 | 1.27–1.78 s | no vibrato | 0.11 dB, 1.37 cents, 7.14 cents, 1.32 dB | 2.14 dB, 11.41 cents, 9.34 cents, 4.40 dB | ✓ |
| pp D4 | 0.72–1.74 s | 4.93 | 0.09 dB, 4.63 cents, 1.34 cents, 1.47 dB | 0.85 dB, 11.11 cents, 8.83 cents, 2.65 dB | ✓ |
| mf D4 | 0.74–1.79 s | 4.92 | 0.69 dB, 2.72 cents, 8.50 cents, 1.62 dB | 1.91 dB, 13.55 cents, 9.91 cents, 2.44 dB | ✓ |
| ff D4 | 0.54–1.63 s | 5.06 | 0.09 dB, 2.13 cents, 3.98 cents, 1.48 dB | 3.00 dB, 16.01 cents, 13.41 cents, 3.72 dB | ✓ |
| pp F4 | 0.39–1.17 s | 4.03 | 0.55 dB, 5.32 cents, 8.74 cents, 1.32 dB | 1.48 dB, 11.85 cents, 8.96 cents, 1.65 dB | ✓ |
| mf F4 | 0.83–1.91 s | 4.97 | 1.69 dB, 7.94 cents, 4.06 cents, 1.66 dB | 2.16 dB, 13.59 cents, 9.91 cents, 1.64 dB | ✗ |
| ff F4 | 0.75–1.76 s | 5.03 | 1.58 dB, 8.61 cents, 2.39 cents, 0.39 dB | 3.88 dB, 11.17 cents, 8.55 cents, 1.23 dB | ✓ |
| pp Ab4 | 0.65–1.66 s | 5.10 | 0.35 dB, 9.38 cents, 2.87 cents, 0.97 dB | 2.17 dB, 10.79 cents, 8.59 cents, 1.82 dB | ✓ |
| mf Ab4 | 1.59–2.10 s | no vibrato | 0.15 dB, 2.39 cents, 3.60 cents, 0.48 dB | 2.24 dB, 14.74 cents, 11.59 cents, 1.17 dB | ✓ |
| ff Ab4 | 0.73–1.53 s | 4.00 | 0.93 dB, 10.60 cents, 10.73 cents, 0.91 dB | 5.57 dB, 20.49 cents, 29.90 cents, 1.66 dB | ✓ |
| pp B4 | 0.85–1.80 s | 4.93 | 1.41 dB, 8.30 cents, 4.17 cents, 1.96 dB | 2.84 dB, 16.30 cents, 11.34 cents, 2.46 dB | ✓ |
| mf B4 | 1.07–2.08 s | 4.95 | 0.86 dB, 6.61 cents, 0.99 cents, 0.31 dB | 2.32 dB, 12.19 cents, 10.54 cents, 1.09 dB | ✓ |
| ff B4 | 0.76–1.91 s | 5.97 | 1.86 dB, 13.30 cents, 0.32 cents, 0.60 dB | 3.18 dB, 21.39 cents, 21.09 cents, 1.15 dB | ✓ |
| pp D5 | 1.13–1.62 s | no vibrato | 0.96 dB, 1.01 cents, 4.42 cents, 1.03 dB | 1.05 dB, 5.29 cents, 4.02 cents, 1.42 dB | ✗ |
| mf D5 | 0.85–1.84 s | 4.94 | 0.34 dB, 3.20 cents, 3.53 cents, 1.22 dB | 2.14 dB, 12.36 cents, 8.74 cents, 1.41 dB | ✓ |
| ff D5 | 0.75–1.91 s | 6.10 | 0.37 dB, 1.42 cents, 4.43 cents, 1.75 dB | 2.51 dB, 19.23 cents, 17.65 cents, 2.22 dB | ✓ |
| pp F5 | 1.57–2.06 s | no vibrato | 0.76 dB, 1.65 cents, 2.39 cents, 2.17 dB | 2.55 dB, 8.90 cents, 10.47 cents, 3.36 dB | ✓ |
| mf F5 | 0.65–1.82 s | 5.92 | 0.68 dB, 2.98 cents, 8.19 cents, 1.07 dB | 1.79 dB, 13.72 cents, 12.03 cents, 2.61 dB | ✓ |
| ff F5 | 0.85–1.85 s | 4.94 | 0.24 dB, 1.49 cents, 5.85 cents, 1.68 dB | 2.36 dB, 16.81 cents, 11.29 cents, 2.66 dB | ✓ |
| pp Ab5 | 0.85–1.91 s | 4.95 | 0.57 dB, 3.44 cents, 0.76 cents, 0.26 dB | 1.90 dB, 7.65 cents, 5.85 cents, 0.89 dB | ✓ |
| mf Ab5 | 1.45–2.02 s | 2.92 | 0.70 dB, 11.78 cents, 2.04 cents, 0.42 dB | 1.82 dB, 13.30 cents, 9.64 cents, 1.28 dB | ✓ |
| ff Ab5 | 0.92–2.03 s | 5.93 | 0.96 dB, 4.30 cents, 2.73 cents, 0.79 dB | 1.32 dB, 20.69 cents, 17.51 cents, 2.21 dB | ✓ |
| pp B5 | 1.29–1.78 s | no vibrato | 0.88 dB, 3.45 cents, 6.61 cents, 0.32 dB | 1.82 dB, 5.68 cents, 6.17 cents, 0.76 dB | ✗ |
| mf B5 | 0.93–2.10 s | 5.93 | 1.42 dB, 7.75 cents, 6.16 cents, 0.40 dB | 1.89 dB, 19.30 cents, 16.94 cents, 0.89 dB | ✓ |
| ff B5 | 0.70–1.82 s | 5.94 | 1.40 dB, 13.21 cents, 7.54 cents, 0.55 dB | 1.72 dB, 26.31 cents, 19.60 cents, 3.67 dB | ✓ |
| pp D6 | 1.42–1.91 s | no vibrato | 0.19 dB, 1.13 cents, 0.84 cents, 1.86 dB | 1.26 dB, 3.85 cents, 3.79 cents, 2.48 dB | ✓ |
| mf D6 | 0.89–1.92 s | 5.01 | 0.77 dB, 3.25 cents, 5.24 cents, 1.22 dB | 3.22 dB, 13.16 cents, 10.19 cents, 1.66 dB | ✓ |
| ff D6 | 1.05–2.04 s | 4.93 | 0.95 dB, 9.49 cents, 5.60 cents, 0.61 dB | 1.95 dB, 19.57 cents, 15.50 cents, 1.12 dB | ✓ |
| pp F6 | 1.24–1.75 s | no vibrato | 0.11 dB, 0.85 cents, 2.18 cents, 0.58 dB | 1.41 dB, 3.67 cents, 3.66 cents, 1.15 dB | ✓ |
| mf F6 | 0.74–1.66 s | 5.10 | 1.48 dB, 6.81 cents, 1.18 cents, 1.72 dB | 2.68 dB, 10.75 cents, 11.07 cents, 2.77 dB | ✓ |
| ff F6 | 1.00–2.01 s | 4.98 | 0.67 dB, 5.44 cents, 1.06 cents, 0.90 dB | 3.14 dB, 19.64 cents, 14.39 cents, 1.70 dB | ✓ |
| pp Ab6 | 1.07–1.57 s | no vibrato | 0.52 dB, 1.13 cents, 1.14 cents, 0.77 dB | 0.57 dB, 5.99 cents, 4.17 cents, 1.28 dB | ✓ |
| mf Ab6 | 0.83–1.85 s | 5.01 | 0.45 dB, 4.08 cents, 1.22 cents, 1.31 dB | 1.12 dB, 11.04 cents, 8.41 cents, 3.20 dB | ✓ |
| ff Ab6 | 0.94–2.13 s | 5.95 | 2.02 dB, 12.34 cents, 1.75 cents, 0.70 dB | 2.93 dB, 18.14 cents, 15.02 cents, 1.77 dB | ✓ |
| pp B6 | 0.73–1.24 s | no vibrato | 0.71 dB, 0.88 cents, 1.45 cents, 1.27 dB | 1.44 dB, 1.43 cents, 1.08 cents, 2.90 dB | ✗ |
| mf B6 | 0.94–2.02 s | 5.07 | 0.59 dB, 6.01 cents, 0.89 cents, 0.87 dB | 3.04 dB, 11.43 cents, 8.77 cents, 1.31 dB | ✓ |
| ff B6 | 0.96–1.97 s | 4.96 | 0.28 dB, 0.67 cents, 1.27 cents, 0.69 dB | 2.28 dB, 8.93 cents, 7.57 cents, 0.82 dB | ✓ |

## Misses

None.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp B3 | B3 (246.9 Hz), tuned +10.5 cents | -22.2 dB | – | 0.01, 0.32, 0.58, 1.00, 1.50, 1.95 s | 5, own level | 19, 52, 6, 94 |
| mf B3 | B3 (246.9 Hz), tuned +4.1 cents | -16.8 dB | – | 0.05, 0.20, 0.34, 0.41, 0.50, 0.61, 0.68, 0.80, 0.87, 0.93, 1.68, 1.78, 1.86, 2.03, 2.10, 2.19 s | 6, own level | 48, 71, 14, 127 |
| ff B3 | B3 (246.9 Hz), tuned -8.3 cents | -16.3 dB | – | 0.07, 0.11, 0.19, 0.33, 0.47, 0.75, 0.82, 0.97, 1.04, 1.18, 1.27, 1.66, 1.72, 1.78, 1.86, 1.99 s | 5 | 49, 63, 15, 117 |
| pp D4 | D4 (293.7 Hz), tuned +15.1 cents | -17.4 dB | – | 0.02, 0.64, 0.72, 1.03, 1.74, 2.21 s | 6 | 27, 71, 6, 129 |
| mf D4 | D4 (293.7 Hz), tuned +8.5 cents | -14.5 dB | – | 0.13, 0.63, 0.74, 0.86, 1.79, 2.37 s | 5, own level | 41, 68, 6, 114 |
| ff D4 | D4 (293.7 Hz), tuned +6.9 cents | -13.4 dB | – | 0.08, 0.13, 0.32, 0.39, 0.54, 0.66, 0.72, 0.79, 0.88, 0.95, 1.47, 1.63, 1.69, 1.83, 2.01, 2.29 s | 4, own level | 55, 64, 13, 122 |
| pp F4 | F4 (349.2 Hz), tuned +7.3 cents | -16.7 dB | – | 0.39, 0.49, 1.17, 2.31 s | 3, own level | 30, 53, 4, 81 |
| mf F4 | F4 (349.2 Hz), tuned +1.1 cents | -11.4 dB | – | 0.48, 0.83, 1.91, 2.51 s | 4, own level | 52, 80, 4, 137 |
| ff F4 | F4 (349.2 Hz), tuned -5.8 cents | -7.3 dB | – | 0.03, 0.41, 0.75, 1.43, 1.76, 2.26 s | 8, own level | 47, 63, 6, 124 |
| pp Ab4 | Ab4 (415.3 Hz), tuned +8.4 cents | -13.4 dB | – | 0.33, 0.65, 1.66, 2.26 s | 6, own level | 48, 64, 4, 125 |
| mf Ab4 | Ab4 (415.3 Hz), tuned +3.5 cents | -7.5 dB | – | 0.21, 0.40, 0.80, 1.59, 2.10, 2.34 s | 7, own level | 46, 91, 6, 156 |
| ff Ab4 | Ab4 (415.3 Hz), tuned -3.8 cents | -3.3 dB | – | 0.53, 0.73, 0.80, 1.53 s | 6, own level | 58, 63, 5, 117 |
| pp B4 | B4 (493.9 Hz), tuned +1.0 cents | -8.3 dB | – | 0.85, 0.91, 1.80, 2.39 s | 7, own level | 45, 75, 4, 131 |
| mf B4 | B4 (493.9 Hz), tuned -9.1 cents | -5.5 dB | – | 1.07, 1.34, 2.08, 2.44 s | 4, own level | 46, 74, 4, 163 |
| ff B4 | B4 (493.9 Hz), tuned -19.2 cents | -5.4 dB | – | 0.04, 0.76, 1.61, 1.91 s | 6 | 57, 100, 5, 141 |
| pp D5 | D5 (587.3 Hz), tuned +5.1 cents | -11.8 dB | – | 1.13, 1.18, 1.62, 2.10 s | 5, own level | 33, 42, 4, 135 |
| mf D5 | D5 (587.3 Hz), tuned -5.7 cents | -8.7 dB | – | 0.19, 0.56, 0.85, 1.84 s | 5, own level | 54, 63, 5, 144 |
| ff D5 | D5 (587.3 Hz), tuned -13.3 cents | -7.5 dB | – | 0.17, 0.30, 0.75, 0.82, 1.02, 1.71, 1.91, 2.00 s | 7, own level | 48, 70, 8, 153 |
| pp F5 | F5 (698.5 Hz), tuned +9.9 cents | -15.9 dB | – | 0.44, 1.57, 2.06, 2.42 s | 7, own level | 55, 56, 4, 174 |
| mf F5 | F5 (698.5 Hz), tuned -0.9 cents | -8.5 dB | – | 0.42, 0.65, 1.00, 1.82 s | 6 | 47, 67, 5, 148 |
| ff F5 | F5 (698.5 Hz), tuned -13.0 cents | -9.7 dB | – | 0.30, 0.85, 1.85, 2.18 s | 6 | 50, 72, 4, 165 |
| pp Ab5 | Ab5 (830.6 Hz), tuned +14.9 cents | -2.9 dB | – | 0.34, 0.85, 1.63, 1.91 s | 4 | 44, 53, 5, 156 |
| mf Ab5 | Ab5 (830.6 Hz), tuned +6.6 cents | -6.0 dB | – | 0.14, 0.96, 1.45, 2.02 s | 5 | 46, 76, 5, 168 |
| ff Ab5 | Ab5 (830.6 Hz), tuned -18.0 cents | -7.4 dB | – | 0.41, 0.92, 0.99, 2.03 s | 4 | 43, 104, 5, 165 |
| pp B5 | B5 (987.8 Hz), tuned +7.3 cents | -2.8 dB | – | 0.34, 1.29, 1.78, 1.89 s | 5, own level | 42, 40, 4, 156 |
| mf B5 | B5 (987.8 Hz), tuned -12.9 cents | -3.8 dB | – | 0.47, 0.93, 1.84, 2.10 s | 6, own level | 50, 96, 5, 186 |
| ff B5 | B5 (987.8 Hz), tuned -29.9 cents | -6.1 dB | – | 0.25, 0.70, 1.68, 1.82 s | 7 | 46, 107, 5, 164 |
| pp D6 | D6 (1174.7 Hz), tuned +6.9 cents | -12.3 dB | – | 0.17, 1.42, 1.91, 2.16 s | 3, own level | 48, 42, 4, 164 |
| mf D6 | D6 (1174.7 Hz), tuned -11.2 cents | -7.3 dB | – | 0.40, 0.89, 1.62, 1.92 s | 5, own level | 56, 73, 5, 169 |
| ff D6 | D6 (1174.7 Hz), tuned -29.6 cents | -3.7 dB | – | 0.66, 1.05, 1.28, 2.04 s | 3 | 50, 98, 5, 175 |
| pp F6 | F6 (1396.9 Hz), tuned -3.3 cents | -4.1 dB | – | 0.88, 1.24, 1.75, 2.16 s | 5 | 45, 40, 4, 135 |
| mf F6 | F6 (1396.9 Hz), tuned -22.5 cents | -7.9 dB | – | 0.20, 0.74, 0.79, 1.66 s | 5 | 53, 61, 5, 147 |
| ff F6 | F6 (1396.9 Hz), tuned -46.1 cents | -4.2 dB | – | 0.19, 0.68, 1.00, 2.01 s | 5, own level | 61, 87, 5, 170 |
| pp Ab6 | Ab6 (1661.2 Hz), tuned -16.5 cents | 0.1 dB | – | 1.07, 1.14, 1.57, 1.71 s | 5, own level | 34, 26, 4, 128 |
| mf Ab6 | Ab6 (1661.2 Hz), tuned -21.4 cents | -5.9 dB | – | 0.18, 0.83, 1.85, 1.98 s | 4, own level | 41, 71, 4, 157 |
| ff Ab6 | Ab6 (1661.2 Hz), tuned -44.8 cents | 3.2 dB | – | 0.47, 0.94, 1.74, 2.13 s | 5 | 56, 89, 5, 181 |
| pp B6 | B6 (1975.5 Hz), tuned -8.6 cents | -3.5 dB | – | 0.04, 0.73, 1.24, 1.38 s | 3, own level | 27, 16, 4, 109 |
| mf B6 | B6 (1975.5 Hz), tuned -41.3 cents | 7.9 dB | – | 0.04, 0.37, 0.94, 2.02 s | 4, own level | 55, 72, 5, 174 |
| ff B6 | B6 (1975.5 Hz), tuned -39.1 cents | 8.2 dB | – | 0.76, 0.96, 1.46, 1.97 s | 3, own level | 63, 74, 5, 174 |
