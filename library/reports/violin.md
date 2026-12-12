# Violin: analysis report

Written by `synth-analyze build library/violin.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**47 of 48 zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp G3 | Gb3–Ab3 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.G3B3 G3 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.0 dB ✓ |
| mf G3 | Gb3–Ab3 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.G3B3 G3 | loop | 4 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.0 dB ✓ |
| ff G3 | Gb3–Ab3 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.G3.stereo | loop | 6 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | -0.0 dB ✓ |
| pp Bb3 | A3–B3 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.G3B3 Bb3 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.0 dB ✓ |
| mf Bb3 | A3–B3 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.G3B3 Bb3 | loop | 4 | 0 | 1.0 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.0 dB ✓ |
| ff Bb3 | A3–B3 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.Bb3.stereo | loop | 4 | 0 | 2.4 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | -0.0 dB ✓ |
| pp Db4 | C4–D4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.B3Ab4 Db4 | loop | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | -0.0 dB ✓ |
| mf Db4 | C4–D4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.B3B4 Db4 | loop | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | -0.0 dB ✓ |
| ff Db4 | C4–D4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.Db4.stereo | loop | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.0 dB ✓ |
| pp E4 | Eb4–F4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulG.B3Ab4 E4 | loop | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.0 dB ✓ |
| mf E4 | Eb4–F4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulG.B3B4 E4 | loop | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.0 dB ✓ |
| ff E4 | Eb4–F4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulG.E4.stereo | loop | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.0 dB ✓ |
| pp G4 | Gb4–Ab4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.D4Bb4 G4 | loop | 4 | 0 | 2.0 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.0 dB ✓ |
| mf G4 | Gb4–Ab4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.D4A4 G4 | loop | 4 | 0 | 1.3 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.0 dB ✓ |
| ff G4 | Gb4–Ab4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.G4.stereo | loop | 6 | 0 | 1.3 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.0 dB ✓ |
| pp Bb4 | A4–B4 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.D4Bb4 Bb4 | loop | 4 | 0 | 1.8 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | -0.0 dB ✓ |
| mf Bb4 | A4–B4 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 Bb4 | loop | 4 | 0 | 0.9 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.0 dB ✓ |
| ff Bb4 | A4–B4 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Bb4.stereo | loop | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.0 dB ✓ |
| pp Db5 | C5–D5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 Db5 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.0 dB ✓ |
| mf Db5 | C5–D5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 Db5 | loop | 4 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.0 dB ✓ |
| ff Db5 | C5–D5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Db5.stereo | loop | 4 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.0 dB ✓ |
| pp E5 | Eb5–F5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 E5 | loop | 8 | 0 | 2.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | -0.0 dB ✓ |
| mf E5 | Eb5–F5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 E5 | loop | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.0 dB ✓ |
| ff E5 | Eb5–F5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.E5.stereo | loop | 4 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -0.0 dB ✓ |
| pp G5 | Gb5–Ab5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.B4A5 G5 | loop | 4 | 0 | 1.4 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.0 dB ✓ |
| mf G5 | Gb5–Ab5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 G5 | loop | 4 | 0 | 1.4 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.0 dB ✓ |
| ff G5 | Gb5–Ab5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.G5.stereo | loop | 4 | 0 | 1.5 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | -0.0 dB ✓ |
| pp Bb5 | A5–B5 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulD.Bb5Db6 Bb5 | loop | 4 | 0 | 2.2 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.0 dB ✓ |
| mf A5 | A5–B5 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulD.Bb4C6 A5 | loop | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.0 dB ✓ |
| ff Bb5 | A5–B5 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulD.Bb5.stereo | loop | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | 1 % ✓ | 2 % ✓ | 1.6 dB ✓ | -0.0 dB ✓ |
| pp Db6 | C6–D6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 Db6 | loop | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.0 dB ✓ |
| mf C6 | C6–D6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.C5C6 C6 | loop | 4 | 0 | 1.4 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.0 dB ✓ |
| ff Db6 | C6–D6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.Db6.stereo | loop | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | 1 % ✓ | 10 % ✓ | 1.9 dB ✓ | +0.0 dB ✓ |
| pp E6 | Eb6–F6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 E6 | loop | 4 | 0 | 3.0 dB ✓ | 0.2 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.0 dB ✓ |
| mf E6 | Eb6–F6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.Db6Ab6 E6 | loop | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | -0.0 dB ✓ |
| ff E6 | Eb6–F6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.E6.stereo | loop | 8 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | -0.0 dB ✓ |
| pp G6 | Gb6–Ab6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulA.Bb5Ab6 G6 | loop | 6 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | -0.0 dB ✓ |
| mf G6 | Gb6–Ab6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulA.Db6Ab6 G6 | loop | 16 | 0 | 1.7 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.0 dB ✓ |
| ff G6 | Gb6–Ab6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulA.G6.stereo | loop | 16 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | 0 % ✓ | 10 % ✓ | 0.7 dB ✓ | +0.0 dB ✓ |
| pp A6 | A6–B6 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 A6 | loop | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.0 dB ✓ |
| mf A6 | A6–B6 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 A6 | loop | 16 | 0 | 1.6 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.0 dB ✓ |
| ff Bb6 | A6–B6 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.Bb6.stereo | loop | 16 | 0 | 1.3 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.0 dB ✓ |
| pp Db7 | C7–D7 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 Db7 | loop | 4 | 0 | 2.2 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.0 dB ✓ |
| mf Db7 | C7–D7 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 Db7 | loop | 16 | 0 | 1.3 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | -0.0 dB ✓ |
| ff Db7 | C7–D7 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.Db7.stereo | loop | 16 | 0 | 1.2 dB ✓ | 0.3 dB ✓ | +1.7 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | -0.0 dB ✓ |
| pp E7 | Eb7–F7 | 0.00–0.45 (checked at 0.25) | Violin.arco.pp.sulE.Ab6B7 E7 | loop | 4 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | -1.2 cents ✓ | 2 % ✓ | 6 % ✓ | 0.6 dB ✓ | -0.0 dB ✓ |
| mf E7 | Eb7–F7 | 0.30–0.80 (checked at 0.55) | Violin.arco.mf.sulE.C6Gb7 E7 | loop | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | -0.0 dB ✓ |
| ff E7 | Eb7–F7 | 0.65–1.00 (checked at 0.90) | Violin.arco.ff.sulE.E7.stereo | loop | 8 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | -0.3 cents ✓ | 0 % ✓ | 21 % ✗ | 1.6 dB ✓ | +0.0 dB ✓ |
| Target | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.87. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 6.0 dB | 6.0 dB ✓ |
| pp | 6.0 dB | 6.0 dB ✓ |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp G3 | 1.1 dB | 0.1 dB | -0.1 cents | 1.3 dB |
| mf G3 | 0.6 dB | 0.2 dB | -0.1 cents | 0.8 dB |
| ff G3 | 0.3 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| pp Bb3 | 0.9 dB | 0.1 dB | +0.1 cents | 1.0 dB |
| mf Bb3 | 0.5 dB | 0.1 dB | -0.0 cents | 0.8 dB |
| ff Bb3 | 0.4 dB | 0.2 dB | -0.2 cents | 1.7 dB |
| pp Db4 | 1.2 dB | 0.1 dB | -0.0 cents | 0.9 dB |
| mf Db4 | 0.5 dB | 0.1 dB | -0.0 cents | 1.9 dB |
| ff Db4 | 0.3 dB | 0.2 dB | -0.0 cents | 2.4 dB |
| pp E4 | 1.5 dB | 0.1 dB | +0.2 cents | 1.6 dB |
| mf E4 | 0.9 dB | 0.1 dB | +0.1 cents | 1.4 dB |
| ff E4 | 0.4 dB | 0.1 dB | +0.1 cents | 1.8 dB |
| pp G4 | 0.9 dB | 0.1 dB | +0.1 cents | 1.0 dB |
| mf G4 | 0.4 dB | 0.0 dB | +0.0 cents | 1.1 dB |
| ff G4 | 0.3 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| pp Bb4 | 0.6 dB | 0.1 dB | +0.1 cents | 1.4 dB |
| mf Bb4 | 0.2 dB | 0.1 dB | -0.2 cents | 0.7 dB |
| ff Bb4 | 0.3 dB | 0.1 dB | -0.0 cents | 1.2 dB |
| pp Db5 | 1.1 dB | 0.2 dB | -0.0 cents | 0.8 dB |
| mf Db5 | 0.5 dB | 0.2 dB | -0.2 cents | 1.5 dB |
| ff Db5 | 0.2 dB | 0.1 dB | +0.1 cents | 1.3 dB |
| pp E5 | 1.6 dB | 0.2 dB | -0.3 cents | 1.7 dB |
| mf E5 | 0.6 dB | 0.1 dB | -0.1 cents | 1.5 dB |
| ff E5 | 0.2 dB | 0.1 dB | -0.1 cents | 1.3 dB |
| pp G5 | 0.5 dB | 0.1 dB | -0.1 cents | 1.1 dB |
| mf G5 | 0.6 dB | 0.1 dB | -0.2 cents | 0.4 dB |
| ff G5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| pp Bb5 | 0.9 dB | 0.2 dB | -0.3 cents | 0.7 dB |
| mf A5 | 0.7 dB | 0.1 dB | +0.3 cents | 0.6 dB |
| ff Bb5 | 0.2 dB | 0.3 dB | -0.2 cents | 1.9 dB |
| pp Db6 | 0.5 dB | 0.1 dB | -0.0 cents | 1.1 dB |
| mf C6 | 0.3 dB | 0.1 dB | +0.2 cents | 1.0 dB |
| ff Db6 | 0.3 dB | 0.1 dB | +0.1 cents | 0.6 dB |
| pp E6 | 0.7 dB | 0.2 dB | -0.7 cents | 1.1 dB |
| mf E6 | 0.5 dB | 0.1 dB | +0.1 cents | 2.8 dB |
| ff E6 | 0.3 dB | 0.1 dB | -0.0 cents | 1.1 dB |
| pp G6 | 0.6 dB | 0.2 dB | +0.8 cents | 1.2 dB |
| mf G6 | 0.6 dB | 0.2 dB | +0.3 cents | 0.7 dB |
| ff G6 | 0.3 dB | 0.2 dB | +0.0 cents | 1.2 dB |
| pp A6 | 0.8 dB | 0.3 dB | +0.6 cents | 1.5 dB |
| mf A6 | 0.3 dB | 0.1 dB | +0.1 cents | 1.0 dB |
| ff Bb6 | 0.1 dB | 0.1 dB | -0.1 cents | 0.8 dB |
| pp Db7 | 0.9 dB | 0.4 dB | -0.2 cents | 1.7 dB |
| mf Db7 | 0.3 dB | 0.1 dB | +0.2 cents | 1.9 dB |
| ff Db7 | 0.4 dB | 0.2 dB | +0.2 cents | 0.4 dB |
| pp E7 | 0.6 dB | 0.3 dB | -1.1 cents | 0.5 dB |
| mf E7 | 0.2 dB | 0.1 dB | -0.8 cents | 2.1 dB |
| ff E7 | 0.4 dB | 0.2 dB | -0.3 cents | 1.3 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp G3 | 4.14–4.63 s | no vibrato | 0.16 dB, 1.16 cents, 1.48 cents, 1.38 dB | 0.50 dB, 1.43 cents, 2.73 cents, 1.91 dB | ✓ |
| mf G3 | 3.83–4.32 s | no vibrato | 0.04 dB, 1.19 cents, 2.38 cents, 0.84 dB | 0.66 dB, 1.66 cents, 2.66 cents, 1.12 dB | ✓ |
| ff G3 | 0.74–0.90 s | no vibrato | 0.71 dB, 0.81 cents, 2.56 cents, 0.70 dB | 1.66 dB, 1.89 cents, 2.33 cents, 0.73 dB | ✗ |
| pp Bb3 | 4.06–4.56 s | no vibrato | 0.41 dB, 0.90 cents, 0.68 cents, 1.28 dB | 0.76 dB, 2.14 cents, 3.08 cents, 2.18 dB | ✓ |
| mf Bb3 | 3.84–4.35 s | no vibrato | 0.30 dB, 0.50 cents, 0.55 cents, 1.03 dB | 0.39 dB, 0.79 cents, 0.97 cents, 1.21 dB | ✓ |
| ff Bb3 | 0.79–1.29 s | no vibrato | 1.70 dB, 0.72 cents, 3.00 cents, 2.10 dB | 1.57 dB, 5.29 cents, 3.76 cents, 2.20 dB | ✗ |
| pp Db4 | 4.19–4.68 s | no vibrato | 0.23 dB, 2.60 cents, 3.15 cents, 2.51 dB | 0.86 dB, 2.92 cents, 4.65 cents, 2.68 dB | ✓ |
| mf Db4 | 4.07–4.58 s | no vibrato | 0.65 dB, 0.99 cents, 1.38 cents, 0.51 dB | 0.79 dB, 1.45 cents, 2.12 cents, 1.07 dB | ✓ |
| ff Db4 | 0.98–1.47 s | no vibrato | 0.37 dB, 1.39 cents, 0.36 cents, 0.71 dB | 1.15 dB, 2.33 cents, 3.56 cents, 1.34 dB | ✓ |
| pp E4 | 4.05–4.55 s | no vibrato | 0.49 dB, 3.67 cents, 1.35 cents, 2.00 dB | 0.69 dB, 6.01 cents, 8.98 cents, 2.19 dB | ✓ |
| mf E4 | 3.88–4.37 s | no vibrato | 0.53 dB, 1.97 cents, 1.42 cents, 1.81 dB | 0.85 dB, 2.72 cents, 5.27 cents, 2.19 dB | ✓ |
| ff E4 | 0.80–1.30 s | no vibrato | 0.05 dB, 1.34 cents, 3.53 cents, 1.37 dB | 0.87 dB, 3.63 cents, 4.85 cents, 1.20 dB | ✗ |
| pp G4 | 3.91–4.42 s | no vibrato | 0.06 dB, 0.79 cents, 1.14 cents, 0.88 dB | 0.24 dB, 2.86 cents, 4.88 cents, 1.78 dB | ✓ |
| mf G4 | 2.62–3.13 s | no vibrato | 0.12 dB, 0.30 cents, 0.43 cents, 0.83 dB | 0.27 dB, 1.67 cents, 2.54 cents, 1.10 dB | ✓ |
| ff G4 | 1.17–1.38 s | no vibrato | 0.90 dB, 1.11 cents, 2.70 cents, 0.68 dB | 1.78 dB, 2.12 cents, 3.89 cents, 0.85 dB | ✓ |
| pp Bb4 | 4.24–4.73 s | no vibrato | 0.35 dB, 0.25 cents, 1.98 cents, 0.71 dB | 1.08 dB, 2.82 cents, 5.59 cents, 1.54 dB | ✓ |
| mf Bb4 | 3.13–3.62 s | no vibrato | 0.10 dB, 0.32 cents, 1.55 cents, 0.60 dB | 0.33 dB, 2.04 cents, 3.01 cents, 1.13 dB | ✓ |
| ff Bb4 | 1.22–1.47 s | no vibrato | 1.05 dB, 1.21 cents, 3.04 cents, 0.57 dB | 2.10 dB, 2.72 cents, 3.70 cents, 0.64 dB | ✓ |
| pp Db5 | 4.33–4.82 s | no vibrato | 0.98 dB, 3.53 cents, 2.02 cents, 0.81 dB | 1.12 dB, 4.96 cents, 7.78 cents, 1.37 dB | ✓ |
| mf Db5 | 3.83–4.32 s | no vibrato | 0.27 dB, 1.91 cents, 2.70 cents, 1.30 dB | 0.45 dB, 2.04 cents, 3.85 cents, 1.33 dB | ✓ |
| ff Db5 | 0.83–1.32 s | no vibrato | 0.73 dB, 0.54 cents, 0.27 cents, 0.68 dB | 1.52 dB, 3.85 cents, 5.25 cents, 1.25 dB | ✓ |
| pp E5 | 4.04–4.55 s | no vibrato | 0.22 dB, 5.47 cents, 1.87 cents, 1.05 dB | 2.19 dB, 5.37 cents, 7.45 cents, 1.87 dB | ✗ |
| mf E5 | 3.55–4.05 s | no vibrato | 0.52 dB, 0.32 cents, 1.79 cents, 2.22 dB | 0.93 dB, 2.84 cents, 3.45 cents, 1.74 dB | ✗ |
| ff E5 | 0.96–1.33 s | no vibrato | 0.36 dB, 0.76 cents, 1.20 cents, 0.21 dB | 1.14 dB, 3.55 cents, 4.33 cents, 0.88 dB | ✓ |
| pp G5 | 3.28–3.77 s | no vibrato | 0.31 dB, 4.05 cents, 1.30 cents, 0.81 dB | 0.53 dB, 2.68 cents, 3.86 cents, 1.20 dB | ✗ |
| mf G5 | 4.18–4.68 s | no vibrato | 0.40 dB, 1.10 cents, 2.10 cents, 1.17 dB | 0.64 dB, 2.86 cents, 4.75 cents, 1.27 dB | ✓ |
| ff G5 | 0.80–1.07 s | no vibrato | 0.39 dB, 3.29 cents, 1.01 cents, 0.34 dB | 1.07 dB, 2.42 cents, 3.10 cents, 0.71 dB | ✗ |
| pp Bb5 | 3.96–4.47 s | no vibrato | 0.73 dB, 1.43 cents, 1.95 cents, 0.89 dB | 2.62 dB, 4.72 cents, 8.03 cents, 1.44 dB | ✓ |
| mf A5 | 3.47–3.98 s | no vibrato | 0.30 dB, 1.14 cents, 1.81 cents, 1.20 dB | 0.91 dB, 5.09 cents, 8.48 cents, 1.45 dB | ✓ |
| ff Bb5 | 0.50–1.15 s | 1.98 | 1.16 dB, 3.55 cents, 8.79 cents, 0.27 dB | 4.22 dB, 17.81 cents, 20.34 cents, 0.46 dB | ✓ |
| pp Db6 | 3.32–3.81 s | no vibrato | 0.68 dB, 4.49 cents, 3.33 cents, 0.40 dB | 1.00 dB, 5.52 cents, 7.00 cents, 1.50 dB | ✓ |
| mf C6 | 4.08–4.58 s | no vibrato | 0.20 dB, 0.47 cents, 1.57 cents, 0.36 dB | 0.49 dB, 1.99 cents, 3.54 cents, 0.67 dB | ✓ |
| ff Db6 | 1.18–1.44 s | no vibrato | 2.30 dB, 1.11 cents, 6.15 cents, 0.05 dB | 2.65 dB, 28.39 cents, 38.88 cents, 0.19 dB | ✓ |
| pp E6 | 4.85–5.34 s | no vibrato | 1.25 dB, 15.17 cents, 7.57 cents, 0.92 dB | 2.66 dB, 15.85 cents, 28.22 cents, 1.48 dB | ✓ |
| mf E6 | 4.51–5.02 s | no vibrato | 0.25 dB, 1.28 cents, 0.42 cents, 0.75 dB | 0.84 dB, 4.58 cents, 7.01 cents, 1.23 dB | ✓ |
| ff E6 | 1.48–1.58 s | no vibrato | 0.51 dB, 0.59 cents, 0.70 cents, 0.03 dB | 1.39 dB, 2.42 cents, 3.21 cents, 0.05 dB | ✓ |
| pp G6 | 4.26–4.75 s | no vibrato | 0.34 dB, 0.85 cents, 3.02 cents, 0.36 dB | 4.29 dB, 11.93 cents, 18.42 cents, 0.89 dB | ✓ |
| mf G6 | 4.36–4.87 s | no vibrato | 0.34 dB, 0.73 cents, 0.00 cents, 0.52 dB | 1.12 dB, 3.41 cents, 6.08 cents, 1.11 dB | ✓ |
| ff G6 | 1.82–1.94 s | no vibrato | 3.33 dB, 0.54 cents, 8.77 cents, 0.21 dB | 1.85 dB, 9.87 cents, 11.76 cents, 0.14 dB | ✗ |
| pp A6 | 3.97–4.48 s | no vibrato | 0.95 dB, 0.59 cents, 4.13 cents, 0.38 dB | 3.17 dB, 7.52 cents, 12.81 cents, 0.72 dB | ✓ |
| mf A6 | 1.75–2.26 s | no vibrato | 0.24 dB, 1.36 cents, 0.91 cents, 0.29 dB | 1.23 dB, 4.11 cents, 4.13 cents, 0.60 dB | ✓ |
| ff Bb6 | 2.40–2.90 s | no vibrato | 0.90 dB, 0.40 cents, 0.57 cents, 0.33 dB | 0.78 dB, 4.86 cents, 4.57 cents, 1.91 dB | ✗ |
| pp Db7 | 0.79–1.30 s | no vibrato | 3.20 dB, 5.38 cents, 11.89 cents, 5.77 dB | 5.56 dB, 14.44 cents, 18.82 cents, 1.16 dB | ✗ |
| mf Db7 | 3.23–3.74 s | no vibrato | 1.31 dB, 7.55 cents, 6.19 cents, 0.36 dB | 1.75 dB, 12.82 cents, 16.59 cents, 0.89 dB | ✓ |
| ff Db7 | 0.40–0.55 s | no vibrato | 0.77 dB, 0.35 cents, 1.48 cents, 2.13 dB | 1.14 dB, 3.20 cents, 3.60 cents, 2.13 dB | ✓ |
| pp E7 | 3.12–4.19 s | 5.96 | 1.24 dB, 1.20 cents, 0.23 cents, 0.97 dB | 4.05 dB, 18.18 cents, 26.52 cents, 1.49 dB | ✓ |
| mf E7 | 3.51–4.00 s | no vibrato | 1.13 dB, 0.94 cents, 2.05 cents, 0.47 dB | 0.78 dB, 4.59 cents, 7.28 cents, 0.56 dB | ✗ |
| ff E7 | 0.50–0.86 s | no vibrato | 2.16 dB, 2.06 cents, 1.71 cents, 2.09 dB | 2.29 dB, 9.87 cents, 8.31 cents, 3.87 dB | ✓ |

## Misses

- **ff E7** (fits tried: 4 keyframes, 0 partials: 4.0 dB; 6 keyframes, 0 partials: 3.4 dB; 8 keyframes, 0 partials: 2.9 dB):
  - Vibrato 3.00 Hz ±8.8 cents against the recording's 3.00 Hz ±11.2 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 2.1 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp G3 | G3 (196.0 Hz), tuned +7.5 cents | -13.9 dB | – | 1.32, 4.14, 4.63, 5.72 s | 6 | 58, 119, 4, 254 |
| mf G3 | G3 (196.0 Hz), tuned +4.7 cents | -5.9 dB | – | 0.97, 3.83, 4.32, 5.95 s | 7, own level | 48, 67, 4, 232 |
| ff G3 | G3 (196.0 Hz), tuned -6.7 cents | 0.0 dB | – | 0.12, 0.32, 0.74, 0.90, 1.17, 1.88 s | 6, own level | 20, 12, 5, 53 |
| pp Bb3 | Bb3 (233.1 Hz), tuned +38.8 cents | -14.4 dB | – | 3.46, 4.06, 4.56, 5.18 s | 8, own level | 53, 95, 4, 271 |
| mf Bb3 | Bb3 (233.1 Hz), tuned +36.3 cents | -8.1 dB | – | 0.97, 2.61, 3.84, 4.35 s | 7, own level | 35, 36, 5, 253 |
| ff Bb3 | Bb3 (233.1 Hz), tuned +18.7 cents | -2.0 dB | – | 0.33, 0.79, 1.19, 1.29 s | 7 | 27, 25, 5, 93 |
| pp Db4 | Db4 (277.2 Hz), tuned +38.4 cents | -12.3 dB | – | 0.45, 0.79, 4.19, 4.68 s | 7 | 78, 132, 5, 289 |
| mf Db4 | Db4 (277.2 Hz), tuned -41.8 cents | -7.7 dB | – | 0.67, 1.63, 4.07, 4.58 s | 5, own level | 44, 61, 5, 313 |
| ff Db4 | Db4 (277.2 Hz), tuned -13.2 cents | -2.3 dB | – | 0.43, 0.98, 1.32, 1.47 s | 8, own level | 30, 28, 5, 107 |
| pp E4 | E4 (329.6 Hz), tuned +14.2 cents | -19.4 dB | – | 0.90, 2.56, 4.05, 4.55 s | 6 | 80, 221, 5, 315 |
| mf E4 | E4 (329.6 Hz), tuned +6.5 cents | -16.3 dB | – | 1.08, 3.36, 3.88, 4.37 s | 6, own level | 63, 175, 5, 324 |
| ff E4 | E4 (329.6 Hz), tuned -0.8 cents | -4.0 dB | – | 0.15, 0.43, 0.80, 1.30 s | 6 | 28, 41, 5, 104 |
| pp G4 | G4 (392.0 Hz), tuned +25.1 cents | -12.7 dB | – | 0.63, 3.43, 3.91, 4.42 s | 6, own level | 43, 100, 5, 320 |
| mf G4 | G4 (392.0 Hz), tuned -38.0 cents | -6.9 dB | – | 0.33, 1.09, 2.62, 3.13 s | 5, own level | 41, 52, 5, 225 |
| ff G4 | G4 (392.0 Hz), tuned -5.0 cents | -4.9 dB | – | 0.22, 0.59, 0.89, 1.17, 1.38, 1.52 s | 4, own level | 31, 34, 6, 114 |
| pp Bb4 | Bb4 (466.2 Hz), tuned +50.2 cents | -14.6 dB | – | 0.86, 4.24, 4.73, 5.16 s | 5, own level | 87, 130, 4, 377 |
| mf Bb4 | Bb4 (466.2 Hz), tuned +36.0 cents | -8.2 dB | – | 0.57, 0.83, 3.13, 3.62 s | 6, own level | 39, 58, 5, 259 |
| ff Bb4 | Bb4 (466.2 Hz), tuned -7.7 cents | -7.1 dB | – | 0.39, 0.91, 1.22, 1.47 s | 7, own level | 32, 40, 5, 132 |
| pp Db5 | Db5 (554.4 Hz), tuned +19.4 cents | -18.5 dB | – | 0.73, 1.06, 4.33, 4.82 s | 6 | 153, 180, 5, 388 |
| mf Db5 | Db5 (554.4 Hz), tuned -22.3 cents | -11.8 dB | – | 1.85, 3.83, 4.32, 5.30 s | 6, own level | 77, 108, 4, 348 |
| ff Db5 | Db5 (554.4 Hz), tuned -48.4 cents | -4.3 dB | – | 0.13, 0.83, 1.17, 1.32 s | 6 | 34, 36, 5, 120 |
| pp E5 | E5 (659.3 Hz), tuned -0.2 cents | -23.4 dB | – | 0.08, 0.86, 2.02, 2.58, 2.74, 4.04, 4.55, 5.04 s | 5 | 201, 228, 8, 369 |
| mf E5 | E5 (659.3 Hz), tuned -6.0 cents | -15.7 dB | – | 0.38, 2.42, 3.55, 4.05 s | 7 | 98, 107, 5, 333 |
| ff E5 | E5 (659.3 Hz), tuned -12.0 cents | -1.7 dB | – | 0.51, 0.96, 1.33, 1.73 s | 7 | 34, 28, 4, 120 |
| pp G5 | G5 (784.0 Hz), tuned +22.4 cents | -14.7 dB | – | 0.92, 2.78, 3.28, 3.77 s | 5 | 72, 135, 5, 307 |
| mf G5 | G5 (784.0 Hz), tuned +49.2 cents | -12.9 dB | – | 0.35, 1.09, 4.18, 4.68 s | 5 | 81, 149, 5, 367 |
| ff G5 | G5 (784.0 Hz), tuned -14.2 cents | -4.9 dB | – | 0.28, 0.59, 0.80, 1.07 s | 3 | 25, 32, 5, 90 |
| pp Bb5 | Bb5 (932.3 Hz), tuned -6.3 cents | -22.6 dB | – | 0.44, 2.66, 3.96, 4.47 s | 5 | 232, 175, 5, 379 |
| mf A5 | A5 (880.0 Hz), tuned -16.9 cents | -13.3 dB | – | 1.43, 2.41, 3.47, 3.98 s | 5, own level | 109, 157, 5, 335 |
| ff Bb5 | Bb5 (932.3 Hz), tuned -8.5 cents | -0.2 dB | – | 0.36, 0.50, 0.93, 1.15 s | 5 | 44, 61, 5, 108 |
| pp Db6 | Db6 (1108.7 Hz), tuned -20.9 cents | -10.0 dB | – | 1.47, 2.09, 3.32, 3.81 s | 4, own level | 100, 142, 5, 324 |
| mf C6 | C6 (1046.5 Hz), tuned +17.5 cents | -14.0 dB | – | 0.77, 2.03, 4.08, 4.58 s | 4, own level | 87, 134, 5, 405 |
| ff Db6 | Db6 (1108.7 Hz), tuned -11.2 cents | -9.7 dB | – | 0.16, 0.85, 1.18, 1.44 s | 6, own level | 73, 97, 5, 131 |
| pp E6 | E6 (1318.5 Hz), tuned +37.2 cents | -21.3 dB | – | 4.78, 4.85, 5.14, 5.34 s | 4, own level | 360, 336, 5, 459 |
| mf E6 | E6 (1318.5 Hz), tuned -37.0 cents | -14.7 dB | – | 1.46, 3.56, 4.51, 5.02 s | 4, own level | 193, 208, 5, 435 |
| ff E6 | E6 (1318.5 Hz), tuned -3.2 cents | -10.8 dB | – | 0.17, 0.36, 0.73, 1.15, 1.39, 1.48, 1.58, 1.67 s | 5 | 81, 79, 8, 139 |
| pp G6 | G6 (1568.0 Hz), tuned +28.1 cents | -13.8 dB | – | 0.02, 1.04, 3.22, 4.20, 4.26, 4.75 s | 4 | 282, 288, 7, 420 |
| mf G6 | G6 (1568.0 Hz), tuned -14.6 cents | -22.3 dB | – | 0.01, 0.41, 0.83, 1.16, 1.28, 1.53, 1.73, 2.10, 2.33, 2.65, 2.93, 3.36, 3.56, 4.36, 4.76, 4.87 s | 7, own level | 301, 283, 17, 420 |
| ff G6 | G6 (1568.0 Hz), tuned +4.2 cents | -6.8 dB | – | 0.19, 0.33, 0.45, 0.75, 0.89, 1.31, 1.38, 1.41, 1.44, 1.48, 1.53, 1.68, 1.82, 1.94, 1.98, 2.04 s | 4, own level | 95, 132, 15, 173 |
| pp A6 | A6 (1760.0 Hz), tuned -44.7 cents | -17.1 dB | – | 1.18, 2.38, 3.97, 4.48 s | 6, own level | 248, 232, 5, 394 |
| mf A6 | A6 (1760.0 Hz), tuned +1.7 cents | -10.8 dB | – | 0.06, 0.75, 0.89, 1.07, 1.25, 1.35, 1.53, 1.75, 2.05, 2.26, 2.49, 2.71, 3.37, 4.49, 4.91, 5.01 s | 8, own level | 93, 72, 11, 210 |
| ff Bb6 | Bb6 (1864.7 Hz), tuned -0.7 cents | -8.9 dB | – | 0.18, 0.40, 0.45, 0.58, 0.75, 0.79, 0.93, 1.14, 1.44, 1.85, 2.07, 2.40, 2.57, 2.65, 2.90, 2.96 s | 5 | 69, 117, 16, 268 |
| pp Db7 | Db7 (2217.5 Hz), tuned -31.8 cents | -16.9 dB | – | 0.55, 0.79, 0.80, 1.30 s | 4, own level | 113, 92, 5, 126 |
| mf Db7 | Db7 (2217.5 Hz), tuned +12.3 cents | -16.3 dB | – | 0.31, 0.61, 0.85, 1.16, 1.24, 1.51, 1.73, 1.87, 2.11, 2.63, 3.01, 3.23, 3.46, 3.74, 4.03, 4.19 s | 3, own level | 194, 179, 15, 335 |
| ff Db7 | Db7 (2217.5 Hz), tuned -8.4 cents | -4.2 dB | – | 0.09, 0.11, 0.12, 0.15, 0.17, 0.21, 0.26, 0.28, 0.30, 0.33, 0.38, 0.40, 0.47, 0.53, 0.55, 0.68 s | 4, own level | 34, 20, 16, 53 |
| pp E7 | E7 (2637.0 Hz), tuned +3.8 cents | -20.2 dB | – | 2.33, 3.12, 3.43, 4.19 s | 5, own level | 312, 281, 5, 378 |
| mf E7 | E7 (2637.0 Hz), tuned +16.0 cents | -14.2 dB | – | 1.55, 1.76, 3.51, 4.00 s | 3, own level | 203, 216, 5, 362 |
| ff E7 | E7 (2637.0 Hz), tuned -16.8 cents | -3.2 dB | – | 0.19, 0.37, 0.50, 0.57, 0.70, 0.82, 0.86, 1.03 s | 6 | 56, 39, 8, 81 |
