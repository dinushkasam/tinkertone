# Violin: analysis report

Written by `synth-analyze build library/violin.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**47 of 48 zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp G3 | Gb3–Ab3 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.G3B3 G3 | loop | 133 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| mf G3 | Gb3–Ab3 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.G3B3 G3 | loop | 30 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff G3 | Gb3–Ab3 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.G3.stereo | loop | 36 ms | 6 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | -0.1 dB ✓ | -0.0 dB ✓ |
| pp Bb3 | A3–B3 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.G3B3 Bb3 | loop | 108 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf Bb3 | A3–B3 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.G3B3 Bb3 | loop | 25 ms | 4 | 0 | 1.0 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| ff Bb3 | A3–B3 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.Bb3.stereo | loop | 17 ms | 4 | 0 | 2.4 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| pp Db4 | C4–D4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.B3Ab4 Db4 | loop | 61 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf Db4 | C4–D4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.B3B4 Db4 | loop | 80 ms | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.7 dB ✓ | -0.0 dB ✓ |
| ff Db4 | C4–D4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.Db4.stereo | loop | 18 ms | 4 | 0 | 1.4 dB ✓ | 0.4 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| pp E4 | Eb4–F4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.B3Ab4 E4 | loop | 87 ms | 4 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| mf E4 | Eb4–F4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.B3B4 E4 | loop | 23 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff E4 | Eb4–F4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.E4.stereo | loop | 11 ms | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| pp G4 | Gb4–Ab4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.D4Bb4 G4 | loop | 121 ms | 4 | 0 | 1.9 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| mf G4 | Gb4–Ab4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.D4A4 G4 | loop | 23 ms | 4 | 0 | 1.2 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| ff G4 | Gb4–Ab4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.G4.stereo | loop | 20 ms | 6 | 0 | 1.3 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| pp Bb4 | A4–B4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.D4Bb4 Bb4 | loop | 99 ms | 4 | 0 | 1.8 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| mf Bb4 | A4–B4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 Bb4 | loop | 21 ms | 4 | 0 | 1.2 dB ✓ | 0.1 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | -0.5 dB ✓ | -0.0 dB ✓ |
| ff Bb4 | A4–B4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Bb4.stereo | loop | 12 ms | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | -0.3 dB ✓ | -0.0 dB ✓ |
| pp Db5 | C5–D5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 Db5 | loop | 165 ms | 4 | 0 | 2.1 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.3 dB ✓ | +0.1 dB ✓ |
| mf Db5 | C5–D5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 Db5 | loop | 31 ms | 4 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| ff Db5 | C5–D5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Db5.stereo | loop | 23 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| pp E5 | Eb5–F5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 E5 | loop | 7 ms | 8 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| mf E5 | Eb5–F5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 E5 | loop | 56 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.2 dB ✓ | +0.0 dB ✓ |
| ff E5 | Eb5–F5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.E5.stereo | loop | 10 ms | 4 | 0 | 2.9 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -0.1 dB ✓ | +0.0 dB ✓ |
| pp G5 | Gb5–Ab5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 G5 | loop | 40 ms | 4 | 0 | 1.4 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| mf G5 | Gb5–Ab5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 G5 | loop | 27 ms | 4 | 0 | 1.4 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| ff G5 | Gb5–Ab5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.G5.stereo | loop | 11 ms | 4 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +2.2 dB ✓ | -0.0 dB ✓ |
| pp Bb5 | A5–B5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.Bb5Db6 Bb5 | loop | 64 ms | 4 | 0 | 2.2 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.2 dB ✓ | +0.1 dB ✓ |
| mf A5 | A5–B5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 A5 | loop | 54 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| ff Bb5 | A5–B5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Bb5.stereo | loop | 16 ms | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.5 cents ✓ | 0 % ✓ | 0 % ✓ | 1.7 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| pp Db6 | C6–D6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 Db6 | loop | 30 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf C6 | C6–D6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.C5C6 C6 | loop | 46 ms | 4 | 0 | 1.4 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.9 dB ✓ | -0.0 dB ✓ |
| ff Db6 | C6–D6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.Db6.stereo | loop | 15 ms | 4 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | 1 % ✓ | 10 % ✓ | 1.1 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| pp E6 | Eb6–F6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 E6 | loop | 238 ms | 16 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +2.1 dB ✓ | +0.2 dB ✓ |
| mf E6 | Eb6–F6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.Db6Ab6 E6 | loop | 88 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| ff E6 | Eb6–F6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.E6.stereo | loop | 26 ms | 8 | 0 | 2.8 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| pp G6 | Gb6–Ab6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 G6 | loop | 20 ms | 6 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +2.6 dB ✓ | +0.2 dB ✓ |
| mf G6 | Gb6–Ab6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.Db6Ab6 G6 | loop | 0 ms | 16 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | -1.3 dB ✓ | +0.5 dB ✓ |
| ff G6 | Gb6–Ab6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.G6.stereo | loop | 18 ms | 16 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | 0 % ✓ | 15 % ✓ | 0.5 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| pp A6 | A6–B6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 A6 | loop | 78 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.2 dB ✓ | +1.5 dB ✓ | -0.0 dB ✓ |
| mf A6 | A6–B6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 A6 | loop | 109 ms | 16 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff Bb6 | A6–B6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.Bb6.stereo | loop | 8 ms | 16 | 0 | 1.3 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +1.5 dB ✓ | -0.0 dB ✓ |
| pp Db7 | C7–D7 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 Db7 | loop | 0 ms | 4 | 0 | 2.2 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -2.0 dB ✓ | -0.0 dB ✓ |
| mf Db7 | C7–D7 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 Db7 | loop | 3 ms | 16 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| ff Db7 | C7–D7 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.Db7.stereo | loop | 39 ms | 16 | 0 | 1.2 dB ✓ | 0.4 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| pp E7 | Eb7–F7 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 E7 | loop | 0 ms | 4 | 0 | 2.7 dB ✓ | 0.6 dB ✓ | -1.2 cents ✓ | 2 % ✓ | 6 % ✓ | 0.9 dB ✓ | -1.1 dB ✓ | +0.1 dB ✓ |
| mf E7 | Eb7–F7 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 E7 | loop | 66 ms | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| ff E7 | Eb7–F7 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.E7.stereo | loop | 0 ms | 8 | 0 | 2.8 dB ✓ | 0.7 dB ✓ | -0.2 cents ✓ | 0 % ✓ | 25 % ✗ | 1.6 dB ✓ | -0.8 dB ✓ | +0.1 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.90. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 6.0 dB | 6.0 dB ✓ |
| pp | 6.0 dB | 6.0 dB ✓ |

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp G3 | -22.0 dB | -9.3 dB | -23.3 dB | -14.9 dB | 5.6 dB |
| mf G3 | -24.1 dB | -17.6 dB | -24.3 dB | -21.9 dB | 4.2 dB |
| ff G3 | -33.0 dB | -13.3 dB | -33.1 dB | -23.2 dB | 10.0 dB |
| pp Bb3 | -27.3 dB | -2.9 dB | -23.3 dB | -14.9 dB | 12.0 dB |
| mf Bb3 | -29.1 dB | -10.1 dB | -24.3 dB | -21.9 dB | 11.7 dB |
| ff Bb3 | -25.2 dB | -14.2 dB | -33.1 dB | -23.2 dB | 9.0 dB |
| pp Db4 | -27.1 dB | -2.9 dB | -23.3 dB | -14.9 dB | 12.0 dB |
| mf Db4 | -34.2 dB | -13.3 dB | -24.3 dB | -21.9 dB | 8.5 dB |
| ff Db4 | -36.3 dB | -13.0 dB | -33.1 dB | -23.2 dB | 10.3 dB |
| pp E4 | -21.1 dB | -5.5 dB | -23.3 dB | -14.9 dB | 9.4 dB |
| mf E4 | -22.3 dB | -10.5 dB | -24.3 dB | -21.9 dB | 11.3 dB |
| ff E4 | -31.7 dB | -18.3 dB | -33.1 dB | -23.2 dB | 4.9 dB |
| pp G4 | -28.9 dB | -8.4 dB | -23.3 dB | -14.9 dB | 6.5 dB |
| ff G4 | -30.1 dB | -18.3 dB | -33.1 dB | -23.2 dB | 4.9 dB |
| mf Bb4 | -30.0 dB | -21.3 dB | -24.3 dB | -21.9 dB | 0.6 dB |
| ff Bb4 | -31.0 dB | -21.8 dB | -33.1 dB | -23.2 dB | 2.1 dB |
| pp Db5 | -23.2 dB | -13.3 dB | -23.3 dB | -14.9 dB | 1.6 dB |
| ff Db5 | -32.9 dB | -21.9 dB | -33.1 dB | -23.2 dB | 1.4 dB |
| pp E5 | -22.2 dB | -14.0 dB | -23.3 dB | -14.9 dB | 1.0 dB |
| mf E5 | -22.4 dB | -22.5 dB | -24.3 dB | -21.9 dB | 1.9 dB |
| ff E5 | -23.2 dB | -22.3 dB | -33.1 dB | -23.2 dB | 9.8 dB |
| pp G5 | -28.0 dB | -14.1 dB | -23.3 dB | -14.9 dB | 0.8 dB |
| pp Bb5 | -16.2 dB | -17.9 dB | -23.3 dB | -14.9 dB | 7.1 dB |
| mf A5 | -22.3 dB | -19.6 dB | -24.3 dB | -21.9 dB | 2.2 dB |
| pp E6 | -16.9 dB | -19.8 dB | -23.3 dB | -14.9 dB | 6.4 dB |
| mf E6 | -21.7 dB | -27.0 dB | -24.3 dB | -21.9 dB | 2.6 dB |
| pp G6 | -16.1 dB | -25.3 dB | -23.3 dB | -14.9 dB | 7.2 dB |
| mf G6 | -12.2 dB | -17.6 dB | -24.3 dB | -21.9 dB | 12.1 dB |
| mf Db7 | -17.6 dB | -19.7 dB | -24.3 dB | -21.9 dB | 6.7 dB |
| pp E7 | -18.5 dB | -23.3 dB | -23.3 dB | -14.9 dB | 4.8 dB |
| mf E7 | -23.2 dB | -26.2 dB | -24.3 dB | -21.9 dB | 1.0 dB |
| ff E7 | -30.2 dB | -33.7 dB | -33.1 dB | -23.2 dB | 2.9 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp G3 | 1.1 dB | 0.2 dB | -0.1 cents | 1.2 dB |
| mf G3 | 0.5 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| ff G3 | 0.3 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| pp Bb3 | 0.9 dB | 0.1 dB | +0.0 cents | 1.3 dB |
| mf Bb3 | 0.5 dB | 0.1 dB | +0.0 cents | 0.9 dB |
| ff Bb3 | 0.5 dB | 0.1 dB | +0.3 cents | 2.1 dB |
| pp Db4 | 1.1 dB | 0.1 dB | +0.0 cents | 1.1 dB |
| mf Db4 | 0.4 dB | 0.2 dB | +0.0 cents | 1.6 dB |
| ff Db4 | 0.3 dB | 0.2 dB | +0.0 cents | 2.5 dB |
| pp E4 | 1.4 dB | 0.1 dB | +0.2 cents | 1.6 dB |
| mf E4 | 0.9 dB | 0.1 dB | -0.1 cents | 1.6 dB |
| ff E4 | 0.4 dB | 0.1 dB | -0.1 cents | 1.9 dB |
| pp G4 | 0.9 dB | 0.1 dB | +0.1 cents | 1.0 dB |
| mf G4 | 0.4 dB | 0.0 dB | +0.0 cents | 1.0 dB |
| ff G4 | 0.3 dB | 0.1 dB | -0.1 cents | 0.5 dB |
| pp Bb4 | 0.6 dB | 0.0 dB | +0.0 cents | 1.3 dB |
| mf Bb4 | 0.2 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| ff Bb4 | 0.3 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| pp Db5 | 1.1 dB | 0.2 dB | -0.0 cents | 0.8 dB |
| mf Db5 | 0.5 dB | 0.1 dB | +0.0 cents | 1.3 dB |
| ff Db5 | 0.2 dB | 0.1 dB | -0.2 cents | 1.4 dB |
| pp E5 | 1.6 dB | 0.2 dB | -0.3 cents | 1.7 dB |
| mf E5 | 0.6 dB | 0.1 dB | +0.1 cents | 1.5 dB |
| ff E5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.2 dB |
| pp G5 | 0.5 dB | 0.1 dB | -0.1 cents | 1.1 dB |
| mf G5 | 0.6 dB | 0.1 dB | +0.1 cents | 0.5 dB |
| ff G5 | 0.2 dB | 0.0 dB | +0.1 cents | 1.5 dB |
| pp Bb5 | 0.9 dB | 0.2 dB | -0.3 cents | 0.7 dB |
| mf A5 | 0.6 dB | 0.1 dB | +0.0 cents | 0.6 dB |
| ff Bb5 | 0.2 dB | 0.1 dB | -0.1 cents | 1.9 dB |
| pp Db6 | 0.5 dB | 0.1 dB | -0.0 cents | 1.1 dB |
| mf C6 | 0.3 dB | 0.1 dB | +0.2 cents | 1.0 dB |
| ff Db6 | 0.3 dB | 0.1 dB | +0.0 cents | 1.2 dB |
| pp E6 | 0.9 dB | 0.3 dB | -0.7 cents | 1.1 dB |
| mf E6 | 0.6 dB | 0.1 dB | -0.1 cents | 2.4 dB |
| ff E6 | 0.3 dB | 0.2 dB | -0.1 cents | 0.5 dB |
| pp G6 | 0.6 dB | 0.2 dB | +0.8 cents | 1.2 dB |
| mf G6 | 0.6 dB | 0.2 dB | +0.3 cents | 0.7 dB |
| ff G6 | 0.3 dB | 0.2 dB | +0.1 cents | 1.6 dB |
| pp A6 | 0.8 dB | 0.2 dB | +0.3 cents | 1.4 dB |
| mf A6 | 0.3 dB | 0.1 dB | -0.0 cents | 1.5 dB |
| ff Bb6 | 0.1 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| pp Db7 | 0.9 dB | 0.4 dB | -0.2 cents | 1.7 dB |
| mf Db7 | 0.3 dB | 0.2 dB | +0.2 cents | 1.9 dB |
| ff Db7 | 0.4 dB | 0.2 dB | +0.2 cents | 1.0 dB |
| pp E7 | 1.1 dB | 0.8 dB | -1.1 cents | 0.8 dB |
| mf E7 | 0.3 dB | 0.3 dB | -0.8 cents | 2.1 dB |
| ff E7 | 0.3 dB | 0.2 dB | -0.1 cents | 2.1 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp G3 | 4.11–4.61 s | no vibrato | 0.15 dB, 0.97 cents, 1.42 cents, 1.10 dB | 0.47 dB, 1.52 cents, 2.36 cents, 2.01 dB | ✓ |
| mf G3 | 3.78–4.27 s | no vibrato | 0.59 dB, 0.65 cents, 2.30 cents, 0.89 dB | 0.61 dB, 1.67 cents, 2.75 cents, 1.21 dB | ✓ |
| ff G3 | 0.74–0.90 s | no vibrato | 0.71 dB, 0.81 cents, 2.56 cents, 0.70 dB | 1.66 dB, 1.89 cents, 2.33 cents, 0.73 dB | ✗ |
| pp Bb3 | 3.99–4.49 s | no vibrato | 0.14 dB, 0.46 cents, 1.47 cents, 1.40 dB | 0.49 dB, 2.39 cents, 2.43 cents, 1.76 dB | ✓ |
| mf Bb3 | 3.78–4.29 s | no vibrato | 0.24 dB, 0.29 cents, 0.74 cents, 1.03 dB | 0.31 dB, 0.84 cents, 1.05 cents, 1.40 dB | ✓ |
| ff Bb3 | 0.75–1.25 s | no vibrato | 1.70 dB, 0.45 cents, 3.73 cents, 1.83 dB | 1.22 dB, 3.31 cents, 3.55 cents, 2.16 dB | ✗ |
| pp Db4 | 4.13–4.62 s | no vibrato | 0.36 dB, 1.29 cents, 2.43 cents, 2.00 dB | 0.64 dB, 2.97 cents, 4.72 cents, 2.12 dB | ✓ |
| mf Db4 | 4.01–4.52 s | no vibrato | 0.51 dB, 0.59 cents, 0.94 cents, 0.77 dB | 0.79 dB, 2.24 cents, 2.76 cents, 0.95 dB | ✓ |
| ff Db4 | 0.93–1.42 s | no vibrato | 0.50 dB, 0.97 cents, 0.92 cents, 0.53 dB | 0.97 dB, 3.02 cents, 3.54 cents, 1.14 dB | ✓ |
| pp E4 | 3.99–4.49 s | no vibrato | 0.45 dB, 5.52 cents, 5.25 cents, 1.89 dB | 0.64 dB, 6.97 cents, 12.00 cents, 2.46 dB | ✓ |
| mf E4 | 3.79–4.29 s | no vibrato | 0.54 dB, 0.96 cents, 0.90 cents, 1.01 dB | 0.99 dB, 5.13 cents, 9.21 cents, 2.15 dB | ✓ |
| ff E4 | 0.75–1.26 s | no vibrato | 0.35 dB, 1.01 cents, 2.55 cents, 0.82 dB | 0.61 dB, 3.56 cents, 4.89 cents, 1.23 dB | ✓ |
| pp G4 | 3.88–4.39 s | no vibrato | 0.04 dB, 1.54 cents, 4.50 cents, 1.58 dB | 0.29 dB, 3.10 cents, 4.71 cents, 2.15 dB | ✓ |
| mf G4 | 2.57–3.08 s | no vibrato | 0.12 dB, 0.97 cents, 0.88 cents, 0.54 dB | 0.24 dB, 1.71 cents, 2.38 cents, 0.97 dB | ✓ |
| ff G4 | 1.13–1.34 s | no vibrato | 0.42 dB, 1.18 cents, 3.17 cents, 0.96 dB | 1.21 dB, 1.69 cents, 2.46 cents, 0.91 dB | ✗ |
| pp Bb4 | 4.17–4.66 s | no vibrato | 0.28 dB, 0.72 cents, 1.60 cents, 1.58 dB | 1.41 dB, 2.87 cents, 3.66 cents, 1.48 dB | ✗ |
| mf Bb4 | 3.06–3.55 s | no vibrato | 0.15 dB, 1.28 cents, 2.80 cents, 0.74 dB | 0.33 dB, 1.80 cents, 3.50 cents, 0.85 dB | ✓ |
| ff Bb4 | 1.15–1.40 s | no vibrato | 1.19 dB, 1.00 cents, 2.26 cents, 0.75 dB | 2.16 dB, 2.80 cents, 3.41 cents, 0.68 dB | ✗ |
| pp Db5 | 4.33–4.82 s | no vibrato | 0.98 dB, 3.53 cents, 2.02 cents, 0.81 dB | 1.12 dB, 4.96 cents, 7.78 cents, 1.37 dB | ✓ |
| mf Db5 | 3.70–4.19 s | no vibrato | 0.10 dB, 0.88 cents, 2.39 cents, 1.04 dB | 0.45 dB, 3.59 cents, 5.09 cents, 1.25 dB | ✓ |
| ff Db5 | 0.81–1.30 s | no vibrato | 0.75 dB, 0.36 cents, 3.03 cents, 0.67 dB | 1.54 dB, 3.47 cents, 4.50 cents, 1.37 dB | ✓ |
| pp E5 | 4.04–4.55 s | no vibrato | 0.22 dB, 5.47 cents, 1.87 cents, 1.05 dB | 2.19 dB, 5.37 cents, 7.45 cents, 1.87 dB | ✗ |
| mf E5 | 3.50–4.00 s | no vibrato | 0.24 dB, 1.52 cents, 3.53 cents, 1.20 dB | 0.96 dB, 2.75 cents, 4.17 cents, 1.81 dB | ✓ |
| ff E5 | 0.90–1.28 s | no vibrato | 0.45 dB, 1.08 cents, 0.74 cents, 0.33 dB | 1.31 dB, 2.88 cents, 3.86 cents, 0.89 dB | ✓ |
| pp G5 | 3.28–3.77 s | no vibrato | 0.31 dB, 4.05 cents, 1.30 cents, 0.81 dB | 0.53 dB, 2.68 cents, 3.86 cents, 1.20 dB | ✗ |
| mf G5 | 4.08–4.57 s | no vibrato | 0.43 dB, 1.29 cents, 3.59 cents, 1.40 dB | 0.67 dB, 3.36 cents, 4.72 cents, 0.86 dB | ✗ |
| ff G5 | 0.76–1.03 s | no vibrato | 0.46 dB, 4.30 cents, 0.97 cents, 0.42 dB | 1.28 dB, 2.11 cents, 2.81 cents, 0.58 dB | ✗ |
| pp Bb5 | 3.96–4.47 s | no vibrato | 0.73 dB, 1.43 cents, 1.95 cents, 0.89 dB | 2.62 dB, 4.72 cents, 8.03 cents, 1.44 dB | ✓ |
| mf A5 | 3.41–3.90 s | no vibrato | 0.21 dB, 3.39 cents, 4.88 cents, 0.81 dB | 0.80 dB, 5.08 cents, 8.13 cents, 1.44 dB | ✓ |
| ff Bb5 | 0.46–1.12 s | 2.02 | 0.90 dB, 1.05 cents, 8.68 cents, 0.13 dB | 4.03 dB, 18.82 cents, 19.86 cents, 0.47 dB | ✓ |
| pp Db6 | 3.32–3.81 s | no vibrato | 0.68 dB, 4.49 cents, 3.33 cents, 0.40 dB | 1.00 dB, 5.52 cents, 7.00 cents, 1.50 dB | ✓ |
| mf C6 | 4.08–4.58 s | no vibrato | 0.20 dB, 0.47 cents, 1.57 cents, 0.36 dB | 0.49 dB, 1.99 cents, 3.54 cents, 0.67 dB | ✓ |
| ff Db6 | 1.16–1.42 s | no vibrato | 2.37 dB, 0.92 cents, 6.29 cents, 0.05 dB | 2.62 dB, 28.21 cents, 38.73 cents, 0.20 dB | ✓ |
| pp E6 | 4.85–5.34 s | no vibrato | 1.10 dB, 15.07 cents, 7.14 cents, 0.82 dB | 2.57 dB, 15.84 cents, 28.19 cents, 1.91 dB | ✓ |
| mf E6 | 4.39–4.88 s | no vibrato | 0.60 dB, 1.99 cents, 1.77 cents, 0.55 dB | 1.06 dB, 2.76 cents, 3.47 cents, 1.20 dB | ✓ |
| ff E6 | 1.43–1.54 s | no vibrato | 0.45 dB, 0.05 cents, 1.66 cents, 0.07 dB | 1.29 dB, 0.93 cents, 1.46 cents, 0.08 dB | ✗ |
| pp G6 | 4.26–4.75 s | no vibrato | 0.34 dB, 0.85 cents, 3.02 cents, 0.36 dB | 4.29 dB, 11.93 cents, 18.42 cents, 0.89 dB | ✓ |
| mf G6 | 4.36–4.87 s | no vibrato | 0.34 dB, 0.73 cents, 0.00 cents, 0.52 dB | 1.12 dB, 3.41 cents, 6.08 cents, 1.11 dB | ✓ |
| ff G6 | 1.77–1.89 s | no vibrato | 3.16 dB, 0.83 cents, 8.43 cents, 0.71 dB | 1.81 dB, 6.89 cents, 8.08 cents, 2.03 dB | ✗ |
| pp A6 | 3.82–4.33 s | no vibrato | 0.46 dB, 3.68 cents, 2.37 cents, 0.84 dB | 2.81 dB, 8.80 cents, 13.80 cents, 0.93 dB | ✓ |
| mf A6 | 1.49–2.00 s | no vibrato | 0.48 dB, 1.07 cents, 1.30 cents, 0.33 dB | 1.07 dB, 4.19 cents, 5.03 cents, 0.65 dB | ✓ |
| ff Bb6 | 2.35–2.85 s | no vibrato | 0.79 dB, 0.33 cents, 0.79 cents, 0.32 dB | 0.82 dB, 4.91 cents, 4.06 cents, 1.94 dB | ✓ |
| pp Db7 | 0.79–1.30 s | no vibrato | 3.20 dB, 5.38 cents, 11.89 cents, 5.77 dB | 5.56 dB, 14.44 cents, 18.82 cents, 1.16 dB | ✗ |
| mf Db7 | 3.23–3.74 s | no vibrato | 1.29 dB, 7.53 cents, 6.15 cents, 0.34 dB | 2.03 dB, 12.81 cents, 16.59 cents, 0.85 dB | ✓ |
| ff Db7 | 0.35–0.52 s | no vibrato | 0.76 dB, 1.58 cents, 0.85 cents, 2.95 dB | 1.34 dB, 4.86 cents, 5.59 cents, 2.77 dB | ✗ |
| pp E7 | 3.12–4.19 s | 5.96 | 0.85 dB, 1.30 cents, 0.58 cents, 1.15 dB | 4.31 dB, 18.39 cents, 26.79 cents, 2.05 dB | ✓ |
| mf E7 | 3.51–4.00 s | no vibrato | 1.09 dB, 0.93 cents, 2.04 cents, 0.53 dB | 0.99 dB, 4.59 cents, 7.27 cents, 0.58 dB | ✗ |
| ff E7 | 0.47–0.83 s | no vibrato | 1.56 dB, 2.74 cents, 0.13 cents, 1.63 dB | 2.03 dB, 9.77 cents, 5.84 cents, 3.77 dB | ✓ |

## Misses

- **ff E7** (fits tried: 4 keyframes, 0 partials: 3.6 dB; 6 keyframes, 0 partials: 3.1 dB; 8 keyframes, 0 partials: 2.8 dB):
  - Vibrato 3.00 Hz ±8.0 cents against the recording's 3.00 Hz ±10.6 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 2.0 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp G3 | G3 (196.0 Hz), tuned +7.5 cents | -13.7 dB | – | 1.36, 4.11, 4.61, 5.74 s | 6 | 59, 123, 4, 258 |
| mf G3 | G3 (196.0 Hz), tuned +4.7 cents | -5.9 dB | – | 0.92, 3.78, 4.27, 5.90 s | 8 | 42, 71, 4, 232 |
| ff G3 | G3 (196.0 Hz), tuned -6.7 cents | 0.0 dB | – | 0.12, 0.32, 0.74, 0.90, 1.17, 1.88 s | 6, own level | 20, 12, 5, 53 |
| pp Bb3 | Bb3 (233.1 Hz), tuned +38.8 cents | -14.0 dB | – | 3.39, 3.99, 4.49, 5.22 s | 6, own level | 52, 93, 4, 256 |
| mf Bb3 | Bb3 (233.1 Hz), tuned +36.2 cents | -8.1 dB | – | 0.91, 2.55, 3.78, 4.29 s | 7 | 28, 36, 5, 248 |
| ff Bb3 | Bb3 (233.1 Hz), tuned +19.1 cents | -1.9 dB | – | 0.29, 0.75, 1.15, 1.25 s | 7, own level | 26, 24, 5, 91 |
| pp Db4 | Db4 (277.2 Hz), tuned +38.4 cents | -12.0 dB | – | 0.34, 1.08, 4.13, 4.62 s | 7 | 72, 128, 5, 286 |
| mf Db4 | Db4 (277.2 Hz), tuned -41.8 cents | -7.7 dB | – | 0.61, 1.57, 4.01, 4.52 s | 5 | 46, 71, 5, 306 |
| ff Db4 | Db4 (277.2 Hz), tuned -13.3 cents | -2.7 dB | – | 0.14, 0.56, 0.93, 1.42 s | 6 | 24, 26, 5, 109 |
| pp E4 | E4 (329.6 Hz), tuned +14.2 cents | -19.3 dB | – | 0.79, 2.51, 3.99, 4.49 s | 6 | 74, 225, 5, 316 |
| mf E4 | E4 (329.6 Hz), tuned +6.3 cents | -16.5 dB | – | 0.58, 2.66, 3.79, 4.29 s | 5, own level | 55, 174, 5, 312 |
| ff E4 | E4 (329.6 Hz), tuned -0.9 cents | -4.1 dB | – | 0.10, 0.38, 0.75, 1.26 s | 6 | 27, 48, 5, 96 |
| pp G4 | G4 (392.0 Hz), tuned +25.1 cents | -12.3 dB | – | 0.74, 2.88, 3.88, 4.39 s | 6 | 50, 103, 5, 313 |
| mf G4 | G4 (392.0 Hz), tuned -38.0 cents | -6.9 dB | – | 0.28, 1.04, 2.57, 3.08 s | 5, own level | 40, 56, 5, 225 |
| ff G4 | G4 (392.0 Hz), tuned -5.0 cents | -5.3 dB | – | 0.18, 0.56, 0.98, 1.13, 1.34, 1.47 s | 5, own level | 28, 31, 6, 117 |
| pp Bb4 | Bb4 (466.2 Hz), tuned +50.2 cents | -14.3 dB | – | 4.13, 4.17, 4.66, 4.87 s | 5 | 81, 125, 4, 359 |
| mf Bb4 | Bb4 (466.2 Hz), tuned +35.9 cents | -8.2 dB | – | 1.63, 3.06, 3.55, 3.87 s | 6 | 35, 66, 4, 245 |
| ff Bb4 | Bb4 (466.2 Hz), tuned -7.8 cents | -7.1 dB | – | 0.32, 0.84, 1.15, 1.40 s | 7 | 28, 38, 5, 120 |
| pp Db5 | Db5 (554.4 Hz), tuned +19.4 cents | -18.3 dB | – | 0.73, 1.06, 4.33, 4.82 s | 6 | 153, 180, 5, 388 |
| mf Db5 | Db5 (554.4 Hz), tuned -22.0 cents | -11.8 dB | – | 1.74, 3.70, 4.19, 5.14 s | 5, own level | 64, 112, 4, 330 |
| ff Db5 | Db5 (554.4 Hz), tuned -48.6 cents | -4.3 dB | – | 0.11, 0.81, 1.15, 1.30 s | 6 | 34, 35, 5, 115 |
| pp E5 | E5 (659.3 Hz), tuned -0.2 cents | -23.2 dB | – | 0.08, 0.86, 2.02, 2.58, 2.74, 4.04, 4.55, 5.04 s | 5 | 201, 228, 8, 369 |
| mf E5 | E5 (659.3 Hz), tuned -5.8 cents | -15.7 dB | – | 0.42, 2.38, 3.50, 4.00 s | 7, own level | 93, 104, 5, 317 |
| ff E5 | E5 (659.3 Hz), tuned -12.1 cents | -1.8 dB | – | 0.46, 0.90, 1.28, 1.68 s | 6, own level | 30, 25, 4, 113 |
| pp G5 | G5 (784.0 Hz), tuned +22.4 cents | -14.4 dB | – | 0.92, 2.78, 3.28, 3.77 s | 5 | 72, 135, 5, 307 |
| mf G5 | G5 (784.0 Hz), tuned +49.2 cents | -12.9 dB | – | 0.24, 0.98, 4.08, 4.57 s | 6 | 82, 151, 5, 367 |
| ff G5 | G5 (784.0 Hz), tuned -14.0 cents | -4.9 dB | – | 0.22, 0.55, 0.76, 1.03 s | 3 | 25, 33, 5, 90 |
| pp Bb5 | Bb5 (932.3 Hz), tuned -6.3 cents | -22.4 dB | – | 0.44, 2.66, 3.96, 4.47 s | 5 | 232, 175, 5, 379 |
| mf A5 | A5 (880.0 Hz), tuned -17.2 cents | -12.9 dB | – | 0.62, 2.24, 3.41, 3.90 s | 6 | 98, 165, 5, 332 |
| ff Bb5 | Bb5 (932.3 Hz), tuned -8.4 cents | -0.2 dB | – | 0.32, 0.46, 0.90, 1.12 s | 4, own level | 39, 61, 5, 103 |
| pp Db6 | Db6 (1108.7 Hz), tuned -20.9 cents | -9.7 dB | – | 1.47, 2.09, 3.32, 3.81 s | 4, own level | 100, 142, 5, 324 |
| mf C6 | C6 (1046.5 Hz), tuned +17.5 cents | -14.0 dB | – | 0.77, 2.03, 4.08, 4.58 s | 4, own level | 87, 134, 5, 405 |
| ff Db6 | Db6 (1108.7 Hz), tuned -11.2 cents | -9.7 dB | – | 0.14, 0.83, 1.16, 1.42 s | 6, own level | 71, 97, 5, 128 |
| pp E6 | E6 (1318.5 Hz), tuned +37.2 cents | -20.6 dB | – | 0.16, 1.05, 1.57, 2.91, 3.31, 3.62, 3.98, 4.29, 4.80, 4.85, 4.88, 5.14, 5.34, 5.40, 5.61, 5.68 s | 4, own level | 398, 336, 14, 459 |
| mf E6 | E6 (1318.5 Hz), tuned -36.4 cents | -14.5 dB | – | 1.21, 3.45, 4.39, 4.88 s | 4, own level | 172, 195, 5, 431 |
| ff E6 | E6 (1318.5 Hz), tuned -3.0 cents | -10.7 dB | – | 0.13, 0.30, 0.68, 1.10, 1.34, 1.43, 1.54, 1.62 s | 4 | 75, 78, 8, 130 |
| pp G6 | G6 (1568.0 Hz), tuned +28.1 cents | -13.5 dB | – | 0.02, 1.04, 3.22, 4.20, 4.26, 4.75 s | 4 | 282, 288, 7, 420 |
| mf G6 | G6 (1568.0 Hz), tuned -14.6 cents | -22.3 dB | – | 0.01, 0.41, 0.83, 1.16, 1.28, 1.53, 1.73, 2.10, 2.33, 2.65, 2.93, 3.36, 3.56, 4.36, 4.76, 4.87 s | 7, own level | 301, 283, 17, 420 |
| ff G6 | G6 (1568.0 Hz), tuned +4.0 cents | -6.8 dB | – | 0.14, 0.21, 0.32, 0.40, 0.70, 0.79, 0.86, 1.26, 1.44, 1.48, 1.63, 1.77, 1.80, 1.89, 1.93, 2.02 s | 7 | 95, 138, 15, 171 |
| pp A6 | A6 (1760.0 Hz), tuned -45.0 cents | -16.9 dB | – | 1.08, 2.28, 3.82, 4.33 s | 7 | 232, 244, 5, 371 |
| mf A6 | A6 (1760.0 Hz), tuned +1.8 cents | -10.2 dB | – | 0.30, 0.52, 0.60, 1.26, 1.36, 1.49, 1.78, 2.00, 2.24, 2.52, 3.16, 3.62, 4.04, 4.50, 4.62, 4.76 s | 6, own level | 63, 72, 9, 182 |
| ff Bb6 | Bb6 (1864.7 Hz), tuned -0.7 cents | -8.9 dB | – | 0.13, 0.35, 0.40, 0.53, 0.70, 0.74, 0.86, 1.09, 1.39, 1.80, 2.02, 2.35, 2.52, 2.60, 2.85, 2.91 s | 6 | 69, 120, 16, 263 |
| pp Db7 | Db7 (2217.5 Hz), tuned -31.8 cents | -16.6 dB | – | 0.55, 0.79, 0.80, 1.30 s | 4, own level | 113, 92, 5, 126 |
| mf Db7 | Db7 (2217.5 Hz), tuned +12.3 cents | -16.3 dB | – | 0.10, 0.16, 0.64, 0.85, 1.13, 1.31, 1.69, 1.91, 2.11, 2.63, 3.01, 3.23, 3.49, 3.74, 3.79, 4.36 s | 3, own level | 210, 179, 15, 335 |
| ff Db7 | Db7 (2217.5 Hz), tuned -8.5 cents | -4.0 dB | – | 0.03, 0.07, 0.08, 0.09, 0.14, 0.18, 0.23, 0.24, 0.27, 0.30, 0.35, 0.37, 0.44, 0.48, 0.52, 0.64 s | 5, own level | 33, 21, 16, 55 |
| pp E7 | E7 (2637.0 Hz), tuned +3.8 cents | -19.5 dB | – | 2.33, 3.12, 3.48, 4.19 s | 5, own level | 334, 281, 5, 378 |
| mf E7 | E7 (2637.0 Hz), tuned +16.0 cents | -13.7 dB | – | 1.20, 2.26, 3.51, 4.00 s | 3, own level | 263, 216, 5, 362 |
| ff E7 | E7 (2637.0 Hz), tuned -17.1 cents | -4.0 dB | – | 0.14, 0.22, 0.43, 0.47, 0.54, 0.78, 0.83, 0.99 s | 5, own level | 48, 41, 8, 75 |
