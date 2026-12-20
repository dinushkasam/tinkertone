# Trumpet: analysis report

Written by `synth-analyze build library/trumpet.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**32 of 36 zones meet every target**, 10 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp E3 | Eb3–F3 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.E3B3 E3 | loop | 11 ms | 4 | 0 | 1.5 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓* | -0.7 dB ✓ | +0.0 dB ✓ |
| mf E3 | Eb3–F3 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.E3B3 E3 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓* | -0.2 dB ✓ | -0.0 dB ✓ |
| ff E3 | Eb3–F3 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.E3B3 E3 | loop | 5 ms | 4 | 0 | 0.9 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | 1 % ✓ | 50 % ✗ | 2.0 dB ✓ | +1.4 dB ✓ | +0.0 dB ✓ |
| pp G3 | Gb3–Ab3 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.E3B3 G3 | loop | 15 ms | 4 | 0 | 0.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | -0.1 dB ✓ | +0.0 dB ✓ |
| mf G3 | Gb3–Ab3 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.E3B3 G3 | loop | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| ff G3 | Gb3–Ab3 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.E3B3 G3 | loop | 4 ms | 4 | 0 | 0.7 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| pp Bb3 | A3–B3 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.E3B3 Bb3 | loop | 13 ms | 4 | 0 | 0.7 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| mf Bb3 | A3–B3 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.E3B3 Bb3 | loop | 8 ms | 4 | 0 | 0.5 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| ff Bb3 | A3–B3 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.E3B3 Bb3 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.5 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 5.8 dB ✗* | +1.2 dB ✓ | -0.0 dB ✓ |
| pp Db4 | C4–D4 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C4B4 Db4 | loop | 3 ms | 4 | 0 | 0.9 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.3 dB ✓* | +0.8 dB ✓ | +0.0 dB ✓ |
| mf Db4 | C4–D4 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C4B4 Db4 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓* | +1.5 dB ✓ | -0.0 dB ✓ |
| ff Db4 | C4–D4 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C4B4 Db4 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| pp E4 | Eb4–F4 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C4B4 E4 | loop | 5 ms | 4 | 0 | 0.7 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +1.7 dB ✓ | -0.0 dB ✓ |
| mf E4 | Eb4–F4 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C4B4 E4 | loop | 2 ms | 4 | 0 | 0.5 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓* | +0.8 dB ✓ | +0.0 dB ✓ |
| ff E4 | Eb4–F4 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C4B4 E4 | loop | 2 ms | 4 | 0 | 0.5 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp G4 | Gb4–Ab4 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C4B4 G4 | loop | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓* | +1.3 dB ✓ | +0.0 dB ✓ |
| mf G4 | Gb4–Ab4 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C4B4 G4 | loop | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 3.7 dB ✓* | +0.6 dB ✓ | -0.0 dB ✓ |
| ff G4 | Gb4–Ab4 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C4B4 G4 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | -0.8 dB ✓ | -0.0 dB ✓ |
| pp Bb4 | A4–B4 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C4B4 Bb4 | loop | 1 ms | 4 | 0 | 0.7 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓* | +0.0 dB ✓ | -0.0 dB ✓ |
| mf Bb4 | A4–B4 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C4B4 Bb4 | loop | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| ff Bb4 | A4–B4 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C4B4 Bb4 | loop | 2 ms | 4 | 0 | 0.5 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -1.1 dB ✓ | +0.0 dB ✓ |
| pp Db5 | C5–D5 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C5B5 Db5 | loop | 5 ms | 4 | 0 | 1.4 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓* | -1.5 dB ✓ | -0.0 dB ✓ |
| mf Db5 | C5–D5 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C5B5 Db5 | loop | 1 ms | 4 | 0 | 0.5 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| ff Db5 | C5–D5 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C5B5 Db5 | loop | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | -0.8 dB ✓ | -0.0 dB ✓ |
| pp E5 | Eb5–F5 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C5B5 E5 | loop | 22 ms | 4 | 0 | 1.0 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | -0.4 dB ✓ | +0.0 dB ✓ |
| mf E5 | Eb5–F5 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C5B5 E5 | loop | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.9 dB ✗* | -0.6 dB ✓ | +0.0 dB ✓ |
| ff E5 | Eb5–F5 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C5B5 E5 | loop | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | -0.4 dB ✓ | -0.0 dB ✓ |
| pp G5 | Gb5–Ab5 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C5B5 G5 | loop | 6 ms | 4 | 0 | 0.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓* | +1.4 dB ✓ | -0.0 dB ✓ |
| mf G5 | Gb5–Ab5 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C5B5 G5 | loop | 2 ms | 4 | 0 | 0.4 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| ff G5 | Gb5–Ab5 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C5B5 G5 | loop | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -1.2 dB ✓ | -0.0 dB ✓ |
| pp Bb5 | A5–B5 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C5B5 Bb5 | loop | 10 ms | 4 | 0 | 0.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 5 % ✓ | 69 % ✗ | 2.5 dB ✗* | +1.2 dB ✓ | -0.0 dB ✓ |
| mf Bb5 | A5–B5 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C5B5 Bb5 | loop | 6 ms | 4 | 0 | 0.3 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| ff Bb5 | A5–B5 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C5B5 Bb5 | loop | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | -1.1 dB ✓ | -0.0 dB ✓ |
| pp Db6 | C6–D6 | 0.00–0.45 (checked at 0.25) | Trumpet.novib.pp.C6Eb6 Db6 | loop | 8 ms | 4 | 0 | 0.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | -0.2 dB ✓ | -0.0 dB ✓ |
| mf Db6 | C6–D6 | 0.30–0.80 (checked at 0.55) | Trumpet.novib.mf.C6D6 Db6 | loop | 10 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | -1.7 dB ✓ | -0.0 dB ✓ |
| ff Db6 | C6–D6 | 0.65–1.00 (checked at 0.90) | Trumpet.novib.ff.C6Eb6 Db6 | loop | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | -0.3 dB ✓ | +0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.77. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 0.0 dB | 0.0 dB ✓ |
| pp | 2.3 dB | 2.6 dB ✓ |

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp E3 | -24.3 dB | -15.3 dB | -37.7 dB | -28.7 dB | 13.4 dB |
| mf E3 | -31.2 dB | -28.3 dB | -37.5 dB | -34.6 dB | 6.3 dB |
| ff E3 | -24.1 dB | -22.3 dB | -34.2 dB | -30.6 dB | 10.0 dB |
| pp G3 | -31.5 dB | -25.4 dB | -37.7 dB | -28.7 dB | 6.2 dB |
| mf G3 | -29.1 dB | -24.4 dB | -37.5 dB | -34.6 dB | 10.3 dB |
| ff G3 | -28.4 dB | -26.1 dB | -34.2 dB | -30.6 dB | 5.7 dB |
| pp Bb3 | -36.4 dB | -28.2 dB | -37.7 dB | -28.7 dB | 1.3 dB |
| pp Db4 | -36.3 dB | -29.0 dB | -37.7 dB | -28.7 dB | 1.3 dB |
| mf Db4 | -37.6 dB | -34.4 dB | -37.5 dB | -34.6 dB | 0.2 dB |
| ff Db4 | -33.4 dB | -29.2 dB | -34.2 dB | -30.6 dB | 1.4 dB |
| mf E4 | -37.2 dB | -35.7 dB | -37.5 dB | -34.6 dB | 0.2 dB |
| pp G4 | -37.0 dB | -28.8 dB | -37.7 dB | -28.7 dB | 0.7 dB |
| mf G4 | -37.4 dB | -34.8 dB | -37.5 dB | -34.6 dB | 0.1 dB |
| ff G4 | -33.4 dB | -29.0 dB | -34.2 dB | -30.6 dB | 1.6 dB |
| ff Bb4 | -34.0 dB | -30.3 dB | -34.2 dB | -30.6 dB | 0.3 dB |
| pp Db5 | -37.1 dB | -21.2 dB | -37.7 dB | -28.7 dB | 7.6 dB |
| mf Db5 | -38.4 dB | -34.5 dB | -37.5 dB | -34.6 dB | 0.1 dB |
| ff Db5 | -31.8 dB | -29.0 dB | -34.2 dB | -30.6 dB | 2.4 dB |
| pp E5 | -38.3 dB | -27.9 dB | -37.7 dB | -28.7 dB | 0.8 dB |
| mf E5 | -36.9 dB | -34.5 dB | -37.5 dB | -34.6 dB | 0.6 dB |
| mf Bb5 | -37.0 dB | -33.6 dB | -37.5 dB | -34.6 dB | 1.0 dB |
| pp Db6 | -40.0 dB | -28.7 dB | -37.7 dB | -28.7 dB | 0.0 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp E3 | 0.4 dB | 0.3 dB | -0.1 cents | 3.7 dB |
| mf E3 | 0.3 dB | 0.4 dB | -0.1 cents | 3.8 dB |
| ff E3 | 0.2 dB | 0.1 dB | +0.1 cents | 4.6 dB |
| pp G3 | 0.2 dB | 0.2 dB | +0.0 cents | 1.3 dB |
| mf G3 | 0.2 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| ff G3 | 0.1 dB | 0.1 dB | +0.1 cents | 2.1 dB |
| pp Bb3 | 0.1 dB | 0.3 dB | +0.1 cents | 2.2 dB |
| mf Bb3 | 0.2 dB | 0.4 dB | -0.0 cents | 3.1 dB |
| ff Bb3 | 0.1 dB | 0.4 dB | +0.0 cents | 3.7 dB |
| pp Db4 | 0.1 dB | 0.3 dB | +0.1 cents | 5.1 dB |
| mf Db4 | 0.1 dB | 0.4 dB | -0.0 cents | 4.9 dB |
| ff Db4 | 0.2 dB | 0.4 dB | +0.0 cents | 4.1 dB |
| pp E4 | 0.1 dB | 0.2 dB | -0.0 cents | 3.7 dB |
| mf E4 | 0.1 dB | 0.3 dB | +0.0 cents | 3.9 dB |
| ff E4 | 0.1 dB | 0.3 dB | -0.0 cents | 3.2 dB |
| pp G4 | 0.1 dB | 0.1 dB | +0.0 cents | 3.9 dB |
| mf G4 | 0.1 dB | 0.2 dB | -0.1 cents | 3.7 dB |
| ff G4 | 0.1 dB | 0.1 dB | +0.1 cents | 3.9 dB |
| pp Bb4 | 0.1 dB | 0.1 dB | -0.0 cents | 4.6 dB |
| mf Bb4 | 0.1 dB | 0.1 dB | -0.0 cents | 4.5 dB |
| ff Bb4 | 0.1 dB | 0.1 dB | +0.0 cents | 4.3 dB |
| pp Db5 | 0.2 dB | 0.1 dB | -0.0 cents | 4.5 dB |
| mf Db5 | 0.1 dB | 0.0 dB | -0.0 cents | 3.0 dB |
| ff Db5 | 0.1 dB | 0.1 dB | -0.1 cents | 2.8 dB |
| pp E5 | 0.1 dB | 0.1 dB | -0.0 cents | 3.0 dB |
| mf E5 | 0.1 dB | 0.1 dB | -0.0 cents | 2.6 dB |
| ff E5 | 0.1 dB | 0.1 dB | +0.0 cents | 2.4 dB |
| pp G5 | 0.1 dB | 0.1 dB | -0.1 cents | 2.4 dB |
| mf G5 | 0.1 dB | 0.1 dB | -0.1 cents | 1.8 dB |
| ff G5 | 0.1 dB | 0.1 dB | -0.0 cents | 1.7 dB |
| pp Bb5 | 0.1 dB | 0.1 dB | -0.0 cents | 2.5 dB |
| mf Bb5 | 0.1 dB | 0.1 dB | +0.0 cents | 2.3 dB |
| ff Bb5 | 0.1 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| pp Db6 | 0.1 dB | 0.0 dB | -0.0 cents | 2.0 dB |
| mf Db6 | 0.1 dB | 0.0 dB | +0.0 cents | 1.5 dB |
| ff Db6 | 0.1 dB | 0.1 dB | +0.0 cents | 1.8 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp E3 | 2.54–3.03 s | no vibrato | 1.58 dB, 1.75 cents, 1.01 cents, 0.43 dB | 1.45 dB, 2.50 cents, 2.82 cents, 0.82 dB | ✗ |
| mf E3 | 2.91–3.40 s | no vibrato | 1.25 dB, 0.58 cents, 2.39 cents, 0.18 dB | 1.56 dB, 3.47 cents, 3.85 cents, 0.34 dB | ✓ |
| ff E3 | 3.44–3.95 s | no vibrato | 1.23 dB, 1.57 cents, 2.51 cents, 0.33 dB | 1.38 dB, 2.77 cents, 2.69 cents, 0.63 dB | ✓ |
| pp G3 | 3.03–3.52 s | no vibrato | 0.06 dB, 1.44 cents, 1.45 cents, 0.32 dB | 0.56 dB, 2.50 cents, 3.66 cents, 0.33 dB | ✓ |
| mf G3 | 2.52–3.01 s | no vibrato | 0.06 dB, 0.31 cents, 1.38 cents, 0.25 dB | 0.94 dB, 2.58 cents, 2.93 cents, 0.71 dB | ✓ |
| ff G3 | 3.57–4.08 s | no vibrato | 0.77 dB, 0.54 cents, 2.02 cents, 0.16 dB | 0.83 dB, 2.19 cents, 2.36 cents, 0.50 dB | ✓ |
| pp Bb3 | 3.32–3.83 s | no vibrato | 0.57 dB, 2.45 cents, 0.58 cents, 0.17 dB | 1.10 dB, 1.92 cents, 2.51 cents, 0.21 dB | ✗ |
| mf Bb3 | 2.52–3.01 s | no vibrato | 0.84 dB, 0.13 cents, 0.90 cents, 0.08 dB | 1.11 dB, 1.03 cents, 1.63 cents, 0.10 dB | ✓ |
| ff Bb3 | 3.49–4.00 s | no vibrato | 0.59 dB, 1.30 cents, 0.46 cents, 0.10 dB | 0.98 dB, 2.24 cents, 2.61 cents, 0.15 dB | ✓ |
| pp Db4 | 3.44–3.93 s | no vibrato | 0.88 dB, 2.44 cents, 1.56 cents, 0.19 dB | 1.11 dB, 4.44 cents, 4.31 cents, 0.28 dB | ✓ |
| mf Db4 | 2.77–3.28 s | no vibrato | 0.79 dB, 0.24 cents, 1.15 cents, 0.13 dB | 0.90 dB, 1.26 cents, 1.55 cents, 0.16 dB | ✓ |
| ff Db4 | 3.34–3.83 s | no vibrato | 0.73 dB, 0.24 cents, 0.82 cents, 0.29 dB | 1.04 dB, 0.93 cents, 1.57 cents, 0.59 dB | ✓ |
| pp E4 | 3.56–4.07 s | no vibrato | 0.94 dB, 2.81 cents, 0.93 cents, 0.09 dB | 1.03 dB, 2.33 cents, 2.74 cents, 0.21 dB | ✗ |
| mf E4 | 2.86–3.35 s | no vibrato | 0.56 dB, 0.67 cents, 0.05 cents, 0.05 dB | 0.90 dB, 1.02 cents, 1.35 cents, 0.15 dB | ✓ |
| ff E4 | 3.45–3.96 s | no vibrato | 0.38 dB, 0.44 cents, 1.27 cents, 0.16 dB | 0.89 dB, 2.49 cents, 3.06 cents, 0.28 dB | ✓ |
| pp G4 | 3.36–3.86 s | no vibrato | 0.05 dB, 1.14 cents, 1.18 cents, 0.14 dB | 0.49 dB, 2.72 cents, 3.00 cents, 0.35 dB | ✓ |
| mf G4 | 2.99–3.49 s | no vibrato | 0.56 dB, 1.05 cents, 0.85 cents, 0.12 dB | 0.41 dB, 1.78 cents, 2.22 cents, 0.16 dB | ✗ |
| ff G4 | 3.45–3.96 s | no vibrato | 0.14 dB, 1.03 cents, 2.01 cents, 0.22 dB | 0.57 dB, 2.08 cents, 2.99 cents, 0.29 dB | ✓ |
| pp Bb4 | 3.62–4.11 s | no vibrato | 0.54 dB, 0.22 cents, 0.85 cents, 0.19 dB | 0.73 dB, 1.34 cents, 1.81 cents, 0.39 dB | ✓ |
| mf Bb4 | 2.91–3.41 s | no vibrato | 0.53 dB, 1.20 cents, 0.39 cents, 0.14 dB | 0.60 dB, 1.49 cents, 2.04 cents, 0.19 dB | ✓ |
| ff Bb4 | 3.50–3.99 s | no vibrato | 0.15 dB, 0.53 cents, 0.88 cents, 0.12 dB | 0.53 dB, 1.61 cents, 2.52 cents, 0.29 dB | ✓ |
| pp Db5 | 3.70–4.20 s | no vibrato | 0.21 dB, 0.27 cents, 1.04 cents, 0.20 dB | 0.42 dB, 1.22 cents, 1.72 cents, 0.55 dB | ✓ |
| mf Db5 | 3.05–3.56 s | no vibrato | 0.21 dB, 0.22 cents, 0.49 cents, 0.09 dB | 0.39 dB, 0.49 cents, 0.60 cents, 0.16 dB | ✓ |
| ff Db5 | 3.45–3.94 s | no vibrato | 0.24 dB, 0.57 cents, 0.75 cents, 0.24 dB | 0.46 dB, 1.95 cents, 2.20 cents, 0.34 dB | ✓ |
| pp E5 | 3.65–4.14 s | no vibrato | 0.21 dB, 0.62 cents, 1.40 cents, 0.09 dB | 0.59 dB, 3.79 cents, 4.00 cents, 0.23 dB | ✓ |
| mf E5 | 3.16–3.67 s | no vibrato | 0.14 dB, 0.90 cents, 1.46 cents, 0.07 dB | 0.17 dB, 1.31 cents, 0.99 cents, 0.14 dB | ✗ |
| ff E5 | 3.73–4.23 s | no vibrato | 0.04 dB, 0.58 cents, 1.23 cents, 0.17 dB | 0.41 dB, 1.32 cents, 1.74 cents, 0.22 dB | ✓ |
| pp G5 | 3.37–3.87 s | no vibrato | 0.30 dB, 0.15 cents, 0.54 cents, 0.11 dB | 0.62 dB, 1.93 cents, 2.62 cents, 0.14 dB | ✓ |
| mf G5 | 3.00–3.51 s | no vibrato | 0.19 dB, 0.26 cents, 0.31 cents, 0.10 dB | 0.39 dB, 1.36 cents, 2.45 cents, 0.10 dB | ✓ |
| ff G5 | 3.68–4.19 s | no vibrato | 0.27 dB, 0.77 cents, 0.22 cents, 0.17 dB | 0.37 dB, 1.55 cents, 2.11 cents, 0.15 dB | ✗ |
| pp Bb5 | 3.46–3.95 s | no vibrato | 0.24 dB, 0.25 cents, 0.65 cents, 0.15 dB | 0.46 dB, 0.73 cents, 1.21 cents, 0.28 dB | ✓ |
| mf Bb5 | 2.79–3.30 s | no vibrato | 0.22 dB, 0.24 cents, 0.89 cents, 0.08 dB | 0.41 dB, 1.19 cents, 1.68 cents, 0.17 dB | ✓ |
| ff Bb5 | 3.54–4.04 s | no vibrato | 0.04 dB, 0.56 cents, 1.02 cents, 0.08 dB | 0.41 dB, 1.36 cents, 1.97 cents, 0.14 dB | ✓ |
| pp Db6 | 3.41–3.90 s | no vibrato | 0.07 dB, 0.32 cents, 0.20 cents, 0.20 dB | 0.07 dB, 1.22 cents, 1.66 cents, 0.32 dB | ✓ |
| mf Db6 | 3.44–3.95 s | no vibrato | 0.01 dB, 0.47 cents, 1.21 cents, 0.09 dB | 0.07 dB, 1.11 cents, 1.24 cents, 0.10 dB | ✓ |
| ff Db6 | 3.70–4.20 s | no vibrato | 0.10 dB, 0.61 cents, 1.18 cents, 0.12 dB | 0.20 dB, 3.67 cents, 2.70 cents, 0.13 dB | ✓ |

## Misses

- **ff E3** (fits tried: 4 keyframes, 0 partials: 0.9 dB):
  - Vibrato 3.18 Hz ±2.8 cents against the recording's 3.22 Hz ±5.5 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 0.5 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.
- **ff Bb3** (fits tried: 4 keyframes, 0 partials: 0.5 dB):
  - Noise bands 5.8 dB (target 2 dB, ceiling 3.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf E5** (fits tried: 4 keyframes, 0 partials: 0.3 dB):
  - Noise bands 2.9 dB (target 2 dB, ceiling 2.6 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp Bb5** (fits tried: 4 keyframes, 0 partials: 0.7 dB):
  - Vibrato 3.45 Hz ±1.6 cents against the recording's 3.62 Hz ±5.1 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 0.2 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.
  - Noise bands 2.5 dB (target 2 dB, ceiling 2.5 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **pp E3**: Noise bands 2.4 dB (target 2 dB, ceiling 3.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf E3**: Noise bands 2.5 dB (target 2 dB, ceiling 3.8 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp Db4**: Noise bands 2.3 dB (target 2 dB, ceiling 5.1 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf Db4**: Noise bands 2.1 dB (target 2 dB, ceiling 4.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf E4**: Noise bands 2.6 dB (target 2 dB, ceiling 3.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp G4**: Noise bands 2.0 dB (target 2 dB, ceiling 3.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf G4**: Noise bands 3.7 dB (target 2 dB, ceiling 3.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp Bb4**: Noise bands 2.6 dB (target 2 dB, ceiling 4.6 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp Db5**: Noise bands 2.2 dB (target 2 dB, ceiling 4.5 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp G5**: Noise bands 2.1 dB (target 2 dB, ceiling 2.4 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp E3 | E3 (164.8 Hz), tuned +6.9 cents | -14.3 dB | – | 0.57, 2.54, 3.03, 3.51 s | 4, own level | 41, 91, 4, 166 |
| mf E3 | E3 (164.8 Hz), tuned -10.6 cents | -8.1 dB | – | 0.15, 0.83, 2.91, 3.40 s | 5 | 32, 82, 5, 219 |
| ff E3 | E3 (164.8 Hz), tuned -6.6 cents | -7.6 dB | – | 1.44, 2.60, 3.44, 3.95 s | 3, own level | 36, 97, 5, 264 |
| pp G3 | G3 (196.0 Hz), tuned +13.5 cents | -11.0 dB | – | 0.64, 1.70, 3.03, 3.52 s | 5, own level | 38, 89, 5, 238 |
| mf G3 | G3 (196.0 Hz), tuned +5.4 cents | -6.7 dB | – | 0.63, 1.03, 2.52, 3.01 s | 6 | 16, 60, 5, 200 |
| ff G3 | G3 (196.0 Hz), tuned +10.7 cents | -4.1 dB | – | 0.15, 1.05, 3.57, 4.08 s | 7, own level | 25, 91, 5, 307 |
| pp Bb3 | Bb3 (233.1 Hz), tuned +27.4 cents | -7.7 dB | – | 0.33, 1.53, 3.32, 3.83 s | 7, own level | 26, 94, 5, 288 |
| mf Bb3 | Bb3 (233.1 Hz), tuned +21.7 cents | -4.6 dB | – | 0.91, 2.52, 3.01, 3.17 s | 7, own level | 17, 51, 4, 237 |
| ff Bb3 | Bb3 (233.1 Hz), tuned +10.0 cents | -5.3 dB | – | 0.49, 1.65, 3.49, 4.00 s | 5 | 15, 67, 5, 282 |
| pp Db4 | Db4 (277.2 Hz), tuned +13.8 cents | -6.9 dB | – | 0.63, 1.89, 3.44, 3.93 s | 7 | 21, 97, 5, 307 |
| mf Db4 | Db4 (277.2 Hz), tuned +14.5 cents | -4.6 dB | – | 0.18, 0.80, 2.77, 3.28 s | 8, own level | 21, 52, 5, 267 |
| ff Db4 | Db4 (277.2 Hz), tuned -1.0 cents | -4.2 dB | – | 1.06, 3.34, 3.83, 4.04 s | 7, own level | 18, 68, 4, 321 |
| pp E4 | E4 (329.6 Hz), tuned +15.5 cents | -7.1 dB | – | 0.45, 1.97, 3.56, 4.07 s | 5, own level | 31, 78, 5, 326 |
| mf E4 | E4 (329.6 Hz), tuned +9.9 cents | -4.5 dB | – | 0.70, 2.86, 3.35, 3.52 s | 4 | 17, 50, 4, 287 |
| ff E4 | E4 (329.6 Hz), tuned +1.9 cents | -3.5 dB | – | 0.17, 0.65, 3.45, 3.96 s | 3 | 20, 66, 5, 335 |
| pp G4 | G4 (392.0 Hz), tuned +4.3 cents | -7.8 dB | – | 0.32, 1.40, 3.36, 3.86 s | 5, own level | 24, 93, 5, 329 |
| mf G4 | G4 (392.0 Hz), tuned +10.4 cents | -5.1 dB | – | 0.07, 0.37, 2.99, 3.49 s | 6, own level | 17, 64, 5, 285 |
| ff G4 | G4 (392.0 Hz), tuned -7.8 cents | -4.5 dB | – | 0.03, 0.37, 3.45, 3.96 s | 6, own level | 16, 88, 5, 341 |
| pp Bb4 | Bb4 (466.2 Hz), tuned +2.9 cents | -5.2 dB | – | 0.70, 1.28, 3.62, 4.11 s | 6, own level | 29, 66, 5, 349 |
| mf Bb4 | Bb4 (466.2 Hz), tuned +9.3 cents | -3.0 dB | – | 0.36, 1.58, 2.91, 3.41 s | 6 | 31, 63, 5, 293 |
| ff Bb4 | Bb4 (466.2 Hz), tuned -6.4 cents | -4.0 dB | – | 0.84, 2.96, 3.50, 3.99 s | 7 | 18, 87, 5, 350 |
| pp Db5 | Db5 (554.4 Hz), tuned +0.5 cents | -7.2 dB | – | 1.96, 3.22, 3.70, 4.20 s | 5, own level | 38, 72, 5, 367 |
| mf Db5 | Db5 (554.4 Hz), tuned +6.4 cents | -3.8 dB | – | 2.10, 3.05, 3.56, 3.74 s | 5 | 13, 52, 4, 314 |
| ff Db5 | Db5 (554.4 Hz), tuned -2.4 cents | -3.8 dB | – | 0.09, 0.65, 3.45, 3.94 s | 3, own level | 18, 74, 5, 345 |
| pp E5 | E5 (659.3 Hz), tuned -12.2 cents | -3.9 dB | – | 0.09, 1.85, 3.65, 4.14 s | 3 | 31, 63, 5, 369 |
| mf E5 | E5 (659.3 Hz), tuned -16.4 cents | -2.6 dB | – | 0.23, 0.87, 3.16, 3.67 s | 5 | 16, 46, 5, 332 |
| ff E5 | E5 (659.3 Hz), tuned -12.7 cents | -2.9 dB | – | 0.67, 3.73, 4.23, 4.43 s | 7, own level | 18, 71, 4, 379 |
| pp G5 | G5 (784.0 Hz), tuned -10.9 cents | -3.5 dB | – | 0.30, 1.52, 3.37, 3.87 s | 7, own level | 26, 86, 5, 335 |
| mf G5 | G5 (784.0 Hz), tuned -13.2 cents | -1.7 dB | – | 0.12, 0.76, 3.00, 3.51 s | 7, own level | 18, 43, 5, 323 |
| ff G5 | G5 (784.0 Hz), tuned -6.5 cents | -2.2 dB | – | 1.07, 2.23, 3.68, 4.19 s | 6 | 16, 66, 5, 374 |
| pp Bb5 | Bb5 (932.3 Hz), tuned -12.1 cents | -3.8 dB | – | 0.35, 1.53, 3.46, 3.95 s | 7, own level | 24, 59, 5, 351 |
| mf Bb5 | Bb5 (932.3 Hz), tuned +4.3 cents | -2.7 dB | – | 0.07, 0.53, 2.79, 3.30 s | 7 | 16, 42, 5, 296 |
| ff Bb5 | Bb5 (932.3 Hz), tuned -2.6 cents | -2.4 dB | – | 0.53, 3.54, 4.04, 4.21 s | 7 | 26, 64, 4, 349 |
| pp Db6 | Db6 (1108.7 Hz), tuned +10.3 cents | -2.1 dB | – | 0.22, 2.90, 3.41, 3.90 s | 7 | 30, 72, 5, 361 |
| mf Db6 | Db6 (1108.7 Hz), tuned +21.9 cents | 0.0 dB | – | 0.18, 1.14, 3.44, 3.95 s | 7, own level | 20, 52, 5, 355 |
| ff Db6 | Db6 (1108.7 Hz), tuned +8.4 cents | -0.6 dB | – | 0.16, 1.50, 3.70, 4.20 s | 3 | 15, 78, 5, 370 |
