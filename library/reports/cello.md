# Cello: analysis report

Written by `synth-analyze build library/cello.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**43 of 48 zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp C2 | B1–Db2 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulC.C2Gb2 C2 | loop | 45 ms | 4 | 0 | 2.2 dB ✓ | 1.0 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.2 dB ✗* | +1.7 dB ✓ | +0.2 dB ✓ |
| mf C2 | B1–Db2 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulC.C2Ab2 C2 | loop | 0 ms | 4 | 0 | 2.2 dB ✓ | 1.2 dB ✗ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | -0.1 dB ✓ | +0.1 dB ✓ |
| ff C2 | B1–Db2 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulC.C2.stereo | loop | 0 ms | 4 | 0 | 1.5 dB ✓ | 1.0 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +2.5 dB ✓ | +0.0 dB ✓ |
| pp Eb2 | D2–E2 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulC.C2Gb2 Eb2 | loop | 0 ms | 4 | 0 | 1.8 dB ✓ | 1.1 dB ✗ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| mf Eb2 | D2–E2 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulC.C2Ab2 Eb2 | loop | 38 ms | 4 | 0 | 1.8 dB ✓ | 1.0 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| ff Eb2 | D2–E2 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulC.Eb2.stereo | loop | 0 ms | 4 | 0 | 1.8 dB ✓ | 0.9 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp Gb2 | F2–G2 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulC.C2Gb2 Gb2 | loop | 53 ms | 4 | 0 | 2.6 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +1.9 dB ✓ | +0.0 dB ✓ |
| mf Gb2 | F2–G2 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulC.C2Ab2 Gb2 | loop | 63 ms | 4 | 0 | 1.3 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.2 dB ✓ | +0.0 dB ✓ |
| ff Gb2 | F2–G2 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulC.Gb2.stereo | loop | 9 ms | 4 | 0 | 1.4 dB ✓ | 0.4 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +2.6 dB ✓ | +0.0 dB ✓ |
| pp A2 | Ab2–Bb2 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulG.G2Bb2 A2 | loop | 36 ms | 4 | 0 | 1.6 dB ✓ | 0.5 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| mf A2 | Ab2–Bb2 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulG.G2Bb2 A2 | loop | 27 ms | 4 | 0 | 1.6 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| ff A2 | Ab2–Bb2 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulG.A2.stereo | loop | 7 ms | 4 | 0 | 1.7 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +3.8 dB ✗ | -0.0 dB ✓ |
| pp C3 | B2–Db3 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulG.B2A3 C3 | loop | 0 ms | 4 | 0 | 1.7 dB ✓ | 0.6 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| mf C3 | B2–Db3 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulG.B2A3 C3 | loop | 45 ms | 4 | 0 | 1.3 dB ✓ | 0.6 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| ff C3 | B2–Db3 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulG.C3.stereo | loop | 7 ms | 4 | 0 | 1.3 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| pp Eb3 | D3–E3 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulD.D3B3 Eb3 | loop | 0 ms | 4 | 0 | 1.3 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| mf D3 | D3–E3 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulD.D3B3 D3 | loop | 20 ms | 4 | 0 | 1.8 dB ✓ | 0.4 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| ff Eb3 | D3–E3 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulD.Eb3.stereo | loop | 6 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| pp Gb3 | F3–G3 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulD.D3B3 Gb3 | loop | 0 ms | 4 | 0 | 1.1 dB ✓ | 0.4 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf Gb3 | F3–G3 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulD.D3B3 Gb3 | loop | 27 ms | 4 | 0 | 1.3 dB ✓ | 0.3 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +1.1 dB ✓ | +0.0 dB ✓ |
| ff Gb3 | F3–G3 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulD.Gb3.stereo | loop | 15 ms | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| pp A3 | Ab3–Bb3 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.A3B3 A3 | loop | 32 ms | 4 | 0 | 1.5 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| mf A3 | Ab3–Bb3 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.A3B3 A3 | loop | 23 ms | 4 | 0 | 1.7 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +1.9 dB ✓ | -0.0 dB ✓ |
| ff A3 | Ab3–Bb3 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.A3.stereo | loop | 0 ms | 4 | 0 | 1.8 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +1.7 dB ✓ | +0.0 dB ✓ |
| pp C4 | B3–Db4 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.C4Bb4 C4 | loop | 34 ms | 4 | 0 | 1.5 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf C4 | B3–Db4 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C4C5 C4 | loop | 54 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff C4 | B3–Db4 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.C4.stereo | loop | 0 ms | 4 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +2.6 dB ✓ | +0.0 dB ✓ |
| pp D4 | D4–E4 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.C4Bb4 D4 | loop | 0 ms | 4 | 0 | 1.7 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| mf Eb4 | D4–E4 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C4C5 Eb4 | loop | 19 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| ff Eb4 | D4–E4 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.Eb4.stereo | loop | 16 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.7 dB ✓ | -0.0 dB ✓ |
| pp Gb4 | F4–G4 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.C4Bb4 Gb4 | loop | 65 ms | 4 | 0 | 1.4 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.4 dB ✓ | -0.0 dB ✓ |
| mf Gb4 | F4–G4 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C4C5 Gb4 | loop | 24 ms | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| ff Gb4 | F4–G4 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.Gb4.stereo | loop | 13 ms | 4 | 0 | 2.6 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +1.5 dB ✓ | +0.0 dB ✓ |
| pp A4 | Ab4–Bb4 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.C4Bb4 A4 | loop | 25 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +1.4 dB ✓ | -0.0 dB ✓ |
| mf A4 | Ab4–Bb4 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C4C5 A4 | loop | 185 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| ff A4 | Ab4–Bb4 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.A4.stereo | loop | 0 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +3.0 dB ✓ | -0.0 dB ✓ |
| pp C5 | B4–Db5 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.B4Ab5 C5 | loop | 58 ms | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.6 dB ✓ | +0.0 dB ✓ |
| mf C5 | B4–Db5 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C4C5 C5 | loop | 73 ms | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| ff C5 | B4–Db5 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.C5.stereo | loop | 13 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +1.4 dB ✓ | -0.0 dB ✓ |
| pp Eb5 | D5–E5 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.B4Ab5 Eb5 | loop | 66 ms | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.4 dB ✓ | +0.0 dB ✓ |
| mf Eb5 | D5–E5 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C5Ab5 Eb5 | loop | 26 ms | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| ff Eb5 | D5–E5 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.Eb5.stereo | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.9 dB ✓ | -0.0 dB ✓ |
| pp Gb5 | F5–G5 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.B4Ab5 Gb5 | loop | 42 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| mf Gb5 | F5–G5 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C5Ab5 Gb5 | loop | 56 ms | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| ff Gb5 | F5–G5 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.Gb5.stereo | loop | 17 ms | 16 | 0 | 1.3 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.0 dB ✗ | +1.8 dB ✓ | -0.0 dB ✓ |
| pp Ab5 | Ab5–Bb5 | 0.00–0.45 (checked at 0.25) | Cello.arco.pp.sulA.B4Ab5 Ab5 | loop | 48 ms | 4 | 0 | 1.8 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| mf Ab5 | Ab5–Bb5 | 0.30–0.80 (checked at 0.55) | Cello.arco.mf.sulA.C5Ab5 Ab5 | loop | 48 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff A5 | Ab5–Bb5 | 0.65–1.00 (checked at 0.90) | Cello.arco.ff.sulA.A5.stereo | loop | 0 ms | 16 | 0 | 1.4 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +2.1 dB ✓ | +0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. A note under 100 Hz is read in windows a period long, so each holds a whole cycle of its tone. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.79. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 6.0 dB | 6.0 dB ✓ |
| pp | 6.0 dB | 6.0 dB ✓ |

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp C2 | -26.2 dB | -13.4 dB | -32.5 dB | -22.3 dB | 8.9 dB |
| mf C2 | -29.6 dB | -14.0 dB | -35.1 dB | -28.3 dB | 14.2 dB |
| ff C2 | -36.0 dB | -25.0 dB | -36.6 dB | -24.8 dB | 0.7 dB |
| pp Eb2 | -24.1 dB | -8.9 dB | -32.5 dB | -22.3 dB | 13.3 dB |
| mf Eb2 | -28.2 dB | -14.2 dB | -35.1 dB | -28.3 dB | 14.0 dB |
| ff Eb2 | -33.5 dB | -19.3 dB | -36.6 dB | -24.8 dB | 5.6 dB |
| pp Gb2 | -29.8 dB | -4.0 dB | -32.5 dB | -22.3 dB | 18.3 dB |
| mf Gb2 | -31.8 dB | -13.6 dB | -35.1 dB | -28.3 dB | 14.6 dB |
| ff Gb2 | -37.7 dB | -22.5 dB | -36.6 dB | -24.8 dB | 2.3 dB |
| pp A2 | -35.6 dB | -10.5 dB | -32.5 dB | -22.3 dB | 11.8 dB |
| mf A2 | -35.2 dB | -20.6 dB | -35.1 dB | -28.3 dB | 7.7 dB |
| pp C3 | -26.8 dB | -8.7 dB | -32.5 dB | -22.3 dB | 13.6 dB |
| mf C3 | -30.0 dB | -21.4 dB | -35.1 dB | -28.3 dB | 6.9 dB |
| pp Eb3 | -25.1 dB | -15.2 dB | -32.5 dB | -22.3 dB | 7.4 dB |
| mf D3 | -38.8 dB | -25.0 dB | -35.1 dB | -28.3 dB | 3.3 dB |
| ff Eb3 | -36.7 dB | -24.7 dB | -36.6 dB | -24.8 dB | 0.2 dB |
| pp Gb3 | -34.5 dB | -17.1 dB | -32.5 dB | -22.3 dB | 5.1 dB |
| mf Gb3 | -37.2 dB | -24.4 dB | -35.1 dB | -28.3 dB | 3.9 dB |
| ff Gb3 | -39.3 dB | -20.1 dB | -36.6 dB | -24.8 dB | 4.7 dB |
| ff A3 | -30.2 dB | -23.9 dB | -36.6 dB | -24.8 dB | 6.4 dB |
| pp C4 | -32.2 dB | -27.9 dB | -32.5 dB | -22.3 dB | 0.3 dB |
| mf C4 | -35.6 dB | -27.2 dB | -35.1 dB | -28.3 dB | 1.1 dB |
| ff C4 | -27.1 dB | -8.6 dB | -36.6 dB | -24.8 dB | 16.2 dB |
| pp D4 | -28.9 dB | -21.5 dB | -32.5 dB | -22.3 dB | 3.6 dB |
| ff Eb4 | -41.4 dB | -21.4 dB | -36.6 dB | -24.8 dB | 3.4 dB |
| ff Gb4 | -32.4 dB | -26.6 dB | -36.6 dB | -24.8 dB | 4.3 dB |
| pp A4 | -31.2 dB | -23.1 dB | -32.5 dB | -22.3 dB | 1.3 dB |
| mf A4 | -35.0 dB | -31.4 dB | -35.1 dB | -28.3 dB | 0.1 dB |
| ff A4 | -40.4 dB | -23.1 dB | -36.6 dB | -24.8 dB | 1.7 dB |
| mf C5 | -33.7 dB | -29.3 dB | -35.1 dB | -28.3 dB | 1.4 dB |
| mf Eb5 | -34.9 dB | -29.9 dB | -35.1 dB | -28.3 dB | 0.2 dB |
| ff Eb5 | -36.6 dB | -36.7 dB | -36.6 dB | -24.8 dB | 0.1 dB |
| ff Gb5 | -31.5 dB | -35.9 dB | -36.6 dB | -24.8 dB | 5.1 dB |
| mf Ab5 | -34.3 dB | -32.1 dB | -35.1 dB | -28.3 dB | 0.8 dB |
| ff A5 | -26.5 dB | -26.1 dB | -36.6 dB | -24.8 dB | 10.1 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp C2 | 0.9 dB | 0.5 dB | +0.0 cents | 2.2 dB |
| mf C2 | 0.4 dB | 0.4 dB | -0.0 cents | 1.3 dB |
| ff C2 | 0.3 dB | 0.5 dB | -0.0 cents | 1.6 dB |
| pp Eb2 | 1.0 dB | 0.4 dB | -0.1 cents | 1.6 dB |
| mf Eb2 | 0.5 dB | 0.8 dB | -0.0 cents | 1.3 dB |
| ff Eb2 | 0.3 dB | 0.7 dB | +0.1 cents | 0.7 dB |
| pp Gb2 | 1.0 dB | 0.3 dB | +0.1 cents | 1.3 dB |
| mf Gb2 | 0.6 dB | 0.4 dB | +0.0 cents | 0.8 dB |
| ff Gb2 | 0.2 dB | 0.2 dB | -0.1 cents | 0.7 dB |
| pp A2 | 0.5 dB | 0.3 dB | -0.0 cents | 1.0 dB |
| mf A2 | 0.4 dB | 0.2 dB | -0.0 cents | 1.2 dB |
| ff A2 | 0.1 dB | 0.2 dB | +0.1 cents | 0.2 dB |
| pp C3 | 0.8 dB | 0.3 dB | -0.1 cents | 1.0 dB |
| mf C3 | 0.5 dB | 0.3 dB | -0.1 cents | 1.6 dB |
| ff C3 | 0.2 dB | 0.3 dB | -0.0 cents | 1.0 dB |
| pp Eb3 | 0.6 dB | 0.2 dB | +0.0 cents | 0.8 dB |
| mf D3 | 0.2 dB | 0.1 dB | +0.0 cents | 0.9 dB |
| ff Eb3 | 0.2 dB | 0.3 dB | +0.1 cents | 1.1 dB |
| pp Gb3 | 0.4 dB | 0.1 dB | -0.0 cents | 1.0 dB |
| mf Gb3 | 0.2 dB | 0.2 dB | -0.0 cents | 0.5 dB |
| ff Gb3 | 0.2 dB | 0.3 dB | -0.7 cents | 1.5 dB |
| pp A3 | 0.3 dB | 0.1 dB | +0.1 cents | 0.8 dB |
| mf A3 | 0.3 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| ff A3 | 0.2 dB | 0.2 dB | +0.1 cents | 0.5 dB |
| pp C4 | 0.2 dB | 0.1 dB | +0.0 cents | 1.5 dB |
| mf C4 | 0.3 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| ff C4 | 0.2 dB | 0.3 dB | +0.0 cents | 1.1 dB |
| pp D4 | 0.4 dB | 0.1 dB | -0.1 cents | 1.3 dB |
| mf Eb4 | 0.3 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| ff Eb4 | 0.2 dB | 0.1 dB | +0.2 cents | 1.7 dB |
| pp Gb4 | 0.4 dB | 0.1 dB | +0.1 cents | 1.2 dB |
| mf Gb4 | 0.2 dB | 0.2 dB | -0.1 cents | 0.6 dB |
| ff Gb4 | 0.2 dB | 0.2 dB | -0.0 cents | 0.9 dB |
| pp A4 | 0.4 dB | 0.1 dB | -0.1 cents | 0.8 dB |
| mf A4 | 0.4 dB | 0.1 dB | -0.1 cents | 0.5 dB |
| ff A4 | 0.1 dB | 0.1 dB | -0.2 cents | 0.5 dB |
| pp C5 | 0.4 dB | 0.1 dB | -0.1 cents | 1.1 dB |
| mf C5 | 0.3 dB | 0.1 dB | +0.2 cents | 0.6 dB |
| ff C5 | 0.2 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| pp Eb5 | 0.4 dB | 0.1 dB | +0.1 cents | 1.1 dB |
| mf Eb5 | 0.2 dB | 0.1 dB | +0.0 cents | 0.8 dB |
| ff Eb5 | 0.2 dB | 0.1 dB | +0.1 cents | 1.3 dB |
| pp Gb5 | 0.4 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| mf Gb5 | 0.2 dB | 0.9 dB | -0.1 cents | 0.5 dB |
| ff Gb5 | 0.1 dB | 0.1 dB | +0.1 cents | 1.2 dB |
| pp Ab5 | 0.2 dB | 0.1 dB | +0.0 cents | 0.8 dB |
| mf Ab5 | 0.4 dB | 0.3 dB | +0.1 cents | 0.4 dB |
| ff A5 | 0.2 dB | 0.1 dB | -0.2 cents | 0.7 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp C2 | 1.38–1.89 s | no vibrato | 1.42 dB, 0.14 cents, 0.08 cents, 0.34 dB | 2.98 dB, 0.28 cents, 0.30 cents, 0.59 dB | ✓ |
| mf C2 | 1.17–1.66 s | no vibrato | 1.64 dB, 0.47 cents, 0.36 cents, 0.33 dB | 2.85 dB, 0.74 cents, 0.40 cents, 0.43 dB | ✓ |
| ff C2 | 1.96–2.45 s | no vibrato | 0.63 dB, 0.64 cents, 0.52 cents, 0.13 dB | 2.30 dB, 0.92 cents, 1.04 cents, 0.16 dB | ✓ |
| pp Eb2 | 1.09–1.60 s | no vibrato | 2.83 dB, 0.26 cents, 0.64 cents, 0.78 dB | 2.92 dB, 0.64 cents, 0.75 cents, 0.78 dB | ✓ |
| mf Eb2 | 1.04–1.53 s | no vibrato | 2.10 dB, 0.15 cents, 0.22 cents, 0.37 dB | 2.71 dB, 0.76 cents, 0.77 cents, 0.48 dB | ✓ |
| ff Eb2 | 1.90–2.39 s | no vibrato | 2.54 dB, 0.78 cents, 0.54 cents, 0.23 dB | 2.66 dB, 1.00 cents, 1.23 cents, 0.67 dB | ✓ |
| pp Gb2 | 1.19–1.68 s | no vibrato | 0.72 dB, 0.61 cents, 0.42 cents, 1.01 dB | 1.16 dB, 1.08 cents, 0.97 cents, 1.62 dB | ✓ |
| mf Gb2 | 1.00–1.51 s | no vibrato | 0.45 dB, 0.26 cents, 0.33 cents, 0.42 dB | 0.86 dB, 0.50 cents, 0.53 cents, 0.57 dB | ✓ |
| ff Gb2 | 2.03–2.54 s | no vibrato | 1.00 dB, 1.13 cents, 0.98 cents, 0.13 dB | 0.99 dB, 1.44 cents, 1.89 cents, 0.23 dB | ✗ |
| pp A2 | 1.26–1.75 s | no vibrato | 0.98 dB, 0.08 cents, 0.16 cents, 0.63 dB | 1.21 dB, 0.15 cents, 0.29 cents, 0.66 dB | ✓ |
| mf A2 | 1.08–1.57 s | no vibrato | 0.19 dB, 0.58 cents, 0.67 cents, 0.18 dB | 1.53 dB, 0.81 cents, 1.22 cents, 0.40 dB | ✓ |
| ff A2 | 1.97–2.46 s | no vibrato | 0.45 dB, 0.16 cents, 0.72 cents, 0.10 dB | 1.42 dB, 1.94 cents, 2.85 cents, 0.19 dB | ✓ |
| pp C3 | 1.08–1.58 s | no vibrato | 1.19 dB, 0.58 cents, 0.62 cents, 0.66 dB | 1.43 dB, 1.37 cents, 1.81 cents, 1.30 dB | ✓ |
| mf C3 | 0.88–1.37 s | no vibrato | 1.38 dB, 0.21 cents, 0.40 cents, 0.44 dB | 1.52 dB, 0.73 cents, 1.01 cents, 0.56 dB | ✓ |
| ff C3 | 2.13–2.64 s | no vibrato | 1.31 dB, 1.08 cents, 1.11 cents, 0.11 dB | 1.51 dB, 2.24 cents, 2.35 cents, 0.11 dB | ✓ |
| pp Eb3 | 1.06–1.57 s | no vibrato | 0.89 dB, 0.11 cents, 2.24 cents, 0.62 dB | 1.01 dB, 3.67 cents, 2.37 cents, 0.88 dB | ✓ |
| mf D3 | 0.66–1.17 s | no vibrato | 0.14 dB, 0.29 cents, 0.23 cents, 0.18 dB | 0.35 dB, 1.16 cents, 1.26 cents, 0.30 dB | ✓ |
| ff Eb3 | 1.88–2.37 s | no vibrato | 0.80 dB, 0.24 cents, 1.34 cents, 0.55 dB | 1.36 dB, 4.69 cents, 4.22 cents, 1.34 dB | ✓ |
| pp Gb3 | 1.05–1.55 s | no vibrato | 0.55 dB, 0.43 cents, 1.24 cents, 0.46 dB | 0.89 dB, 0.84 cents, 1.42 cents, 0.55 dB | ✓ |
| mf Gb3 | 0.74–1.23 s | no vibrato | 0.35 dB, 0.61 cents, 1.01 cents, 0.22 dB | 0.62 dB, 1.37 cents, 2.23 cents, 0.36 dB | ✓ |
| ff Gb3 | 1.75–2.25 s | no vibrato | 0.97 dB, 0.61 cents, 3.91 cents, 1.44 dB | 1.02 dB, 3.38 cents, 3.85 cents, 2.49 dB | ✗ |
| pp A3 | 0.51–1.02 s | no vibrato | 0.80 dB, 0.20 cents, 0.05 cents, 0.27 dB | 1.08 dB, 1.08 cents, 1.37 cents, 0.76 dB | ✓ |
| mf A3 | 0.68–1.19 s | no vibrato | 0.74 dB, 0.15 cents, 0.14 cents, 0.22 dB | 1.00 dB, 1.40 cents, 2.37 cents, 0.76 dB | ✓ |
| ff A3 | 1.84–2.35 s | no vibrato | 0.54 dB, 0.38 cents, 0.55 cents, 0.12 dB | 1.95 dB, 3.65 cents, 3.91 cents, 0.62 dB | ✓ |
| pp C4 | 0.56–1.07 s | no vibrato | 0.63 dB, 0.14 cents, 0.18 cents, 0.19 dB | 0.87 dB, 0.40 cents, 0.59 cents, 0.57 dB | ✓ |
| mf C4 | 0.65–1.16 s | no vibrato | 0.47 dB, 0.25 cents, 0.40 cents, 0.50 dB | 0.84 dB, 0.45 cents, 0.55 cents, 1.08 dB | ✓ |
| ff C4 | 1.96–2.21 s | no vibrato | 0.45 dB, 1.95 cents, 2.82 cents, 0.39 dB | 1.36 dB, 6.56 cents, 8.90 cents, 2.16 dB | ✓ |
| pp D4 | 0.56–1.07 s | no vibrato | 0.32 dB, 0.70 cents, 0.97 cents, 0.44 dB | 0.50 dB, 1.11 cents, 1.49 cents, 0.86 dB | ✓ |
| mf Eb4 | 0.56–1.05 s | no vibrato | 0.61 dB, 0.25 cents, 0.68 cents, 0.32 dB | 0.93 dB, 1.09 cents, 1.35 cents, 0.83 dB | ✓ |
| ff Eb4 | 1.90–2.12 s | no vibrato | 3.41 dB, 1.88 cents, 2.77 cents, 0.27 dB | 1.93 dB, 1.17 cents, 2.21 cents, 0.47 dB | ✗ |
| pp Gb4 | 0.74–1.21 s | no vibrato | 0.28 dB, 0.37 cents, 0.36 cents, 0.51 dB | 0.82 dB, 0.62 cents, 0.82 cents, 1.01 dB | ✓ |
| mf Gb4 | 0.52–1.02 s | no vibrato | 0.50 dB, 0.53 cents, 1.15 cents, 0.27 dB | 0.74 dB, 1.14 cents, 0.80 cents, 0.73 dB | ✗ |
| ff Gb4 | 1.61–2.10 s | no vibrato | 0.53 dB, 0.55 cents, 0.73 cents, 0.16 dB | 0.88 dB, 3.26 cents, 5.94 cents, 1.07 dB | ✓ |
| pp A4 | 0.72–1.22 s | no vibrato | 0.14 dB, 1.15 cents, 0.83 cents, 0.59 dB | 0.36 dB, 1.70 cents, 3.01 cents, 0.96 dB | ✓ |
| mf A4 | 0.75–1.20 s | no vibrato | 0.25 dB, 0.22 cents, 0.66 cents, 0.33 dB | 0.73 dB, 2.45 cents, 2.88 cents, 0.66 dB | ✓ |
| ff A4 | 2.33–2.51 s | no vibrato | 1.55 dB, 1.22 cents, 4.12 cents, 0.23 dB | 1.87 dB, 3.06 cents, 2.85 cents, 0.54 dB | ✗ |
| pp C5 | 0.75–1.24 s | no vibrato | 0.37 dB, 0.51 cents, 0.32 cents, 0.38 dB | 0.61 dB, 1.63 cents, 2.03 cents, 0.68 dB | ✓ |
| mf C5 | 0.86–1.35 s | no vibrato | 0.42 dB, 0.63 cents, 1.31 cents, 0.76 dB | 0.59 dB, 2.06 cents, 2.67 cents, 0.71 dB | ✗ |
| ff C5 | 1.92–2.10 s | no vibrato | 2.07 dB, 7.11 cents, 1.47 cents, 0.14 dB | 0.71 dB, 2.11 cents, 4.50 cents, 0.15 dB | ✗ |
| pp Eb5 | 0.88–1.37 s | no vibrato | 0.30 dB, 0.79 cents, 2.04 cents, 0.50 dB | 0.59 dB, 1.62 cents, 1.22 cents, 0.58 dB | ✗ |
| mf Eb5 | 0.61–1.12 s | no vibrato | 0.60 dB, 1.41 cents, 0.38 cents, 0.39 dB | 0.51 dB, 1.97 cents, 2.34 cents, 0.67 dB | ✗ |
| ff Eb5 | 1.80–2.06 s | no vibrato | 0.94 dB, 3.65 cents, 7.17 cents, 0.10 dB | 1.25 dB, 4.96 cents, 6.94 cents, 0.17 dB | ✗ |
| pp Gb5 | 0.97–1.47 s | no vibrato | 0.08 dB, 0.14 cents, 0.87 cents, 0.35 dB | 0.28 dB, 1.24 cents, 2.13 cents, 0.78 dB | ✓ |
| mf Gb5 | 0.66–1.16 s | no vibrato | 0.10 dB, 0.84 cents, 1.03 cents, 0.28 dB | 0.39 dB, 3.28 cents, 3.37 cents, 0.18 dB | ✗ |
| ff Gb5 | 1.63–2.12 s | no vibrato | 2.51 dB, 0.47 cents, 1.17 cents, 0.59 dB | 2.28 dB, 2.60 cents, 2.43 cents, 2.40 dB | ✗ |
| pp Ab5 | 0.93–1.44 s | no vibrato | 0.14 dB, 0.09 cents, 1.40 cents, 0.22 dB | 0.66 dB, 1.10 cents, 1.06 cents, 0.74 dB | ✗ |
| mf Ab5 | 0.78–1.25 s | no vibrato | 0.67 dB, 0.83 cents, 1.77 cents, 0.47 dB | 0.75 dB, 2.38 cents, 2.67 cents, 0.81 dB | ✓ |
| ff A5 | 0.96–1.46 s | no vibrato | 1.01 dB, 2.08 cents, 2.75 cents, 1.98 dB | 1.86 dB, 3.60 cents, 4.62 cents, 3.01 dB | ✓ |

## Misses

- **pp C2** (fits tried: 4 keyframes, 0 partials: 2.2 dB):
  - Noise bands 2.2 dB (target 2 dB, ceiling 2.2 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf C2** (fits tried: 4 keyframes, 0 partials: 2.2 dB):
  - Level 1.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 25 % of the error lies in the first 0.2 s (-1.8 dB there on average), 48 % in the second half (+0.5 dB), and from frame to frame it changes by 1.8 dB.
- **pp Eb2** (fits tried: 4 keyframes, 0 partials: 1.8 dB):
  - Level 1.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 17 % of the error lies in the first 0.2 s (-0.9 dB there on average), 47 % in the second half (-0.0 dB), and from frame to frame it changes by 1.3 dB.
- **ff A2** (fits tried: 4 keyframes, 0 partials: 1.7 dB):
  - Onset noise: its start's noise stands +3.8 dB closer to its tone than its loop's, against +3 dB.
- **ff Gb5** (fits tried: 4 keyframes, 0 partials: 5.5 dB; 6 keyframes, 0 partials: 5.3 dB; 8 keyframes, 0 partials: 5.1 dB; 16 keyframes, 0 partials: 4.8 dB; 16 keyframes, 0 partials, fine tables: 1.3 dB):
  - Noise bands 2.0 dB (target 2 dB, ceiling 1.2 dB): the noise level. The noise follows the amp, having done no better at its own level, and its level goes no higher than 1 nor a band's gain than 16, so noise louder against the tone than that, as a pick's or a bow's scratch at the attack, can't play: where the recording's noise is loudest, the render's is 3.9 dB under it.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp C2 | C2 (65.4 Hz), tuned -8.5 cents | -17.3 dB | – | 0.31, 1.38, 1.89, 2.49 s | 3 | 28, 24, 4, 32 |
| mf C2 | C2 (65.4 Hz), tuned -9.1 cents | -12.9 dB | – | 0.34, 1.17, 1.66, 2.39 s | 3 | 20, 16, 4, 39 |
| ff C2 | C2 (65.4 Hz), tuned -20.2 cents | -2.7 dB | – | 0.95, 1.96, 2.45, 3.45 s | 4 | 24, 18, 4, 49 |
| pp Eb2 | Eb2 (77.8 Hz), tuned +43.6 cents | -23.9 dB | – | 0.34, 1.09, 1.60, 1.90 s | 4 | 21, 11, 4, 34 |
| mf Eb2 | Eb2 (77.8 Hz), tuned +6.2 cents | -15.3 dB | – | 0.43, 1.04, 1.53, 1.74 s | 8 | 19, 14, 4, 31 |
| ff Eb2 | Eb2 (77.8 Hz), tuned -19.3 cents | -0.5 dB | – | 0.46, 1.08, 1.90, 2.39 s | 7 | 22, 41, 5, 60 |
| pp Gb2 | Gb2 (92.5 Hz), tuned +24.8 cents | -20.4 dB | – | 0.15, 0.65, 1.19, 1.68 s | 3, own level | 20, 20, 5, 43 |
| mf Gb2 | Gb2 (92.5 Hz), tuned -5.0 cents | -12.1 dB | – | 0.51, 1.00, 1.51, 1.90 s | 6, own level | 16, 17, 4, 36 |
| ff Gb2 | Gb2 (92.5 Hz), tuned +18.5 cents | -3.4 dB | – | 0.99, 2.03, 2.54, 2.91 s | 6 | 21, 33, 4, 69 |
| pp A2 | A2 (110.0 Hz), tuned +44.5 cents | -15.4 dB | – | 0.21, 0.51, 1.26, 1.75 s | 4, own level | 19, 17, 5, 51 |
| mf A2 | A2 (110.0 Hz), tuned -27.9 cents | -11.4 dB | – | 0.34, 1.08, 1.57, 1.87 s | 7 | 16, 17, 4, 48 |
| ff A2 | A2 (110.0 Hz), tuned -9.8 cents | -1.6 dB | – | 1.19, 1.97, 2.46, 3.21 s | 5, own level | 25, 43, 4, 70 |
| pp C3 | C3 (130.8 Hz), tuned -45.6 cents | -18.3 dB | – | 0.21, 1.08, 1.58, 1.75 s | 7 | 28, 24, 4, 51 |
| mf C3 | C3 (130.8 Hz), tuned -31.3 cents | -11.1 dB | – | 0.14, 0.88, 1.37, 1.76 s | 6, own level | 21, 15, 4, 45 |
| ff C3 | C3 (130.8 Hz), tuned -37.2 cents | -2.1 dB | – | 0.65, 2.13, 2.64, 3.55 s | 7 | 27, 48, 4, 87 |
| pp Eb3 | Eb3 (155.6 Hz), tuned -30.2 cents | -22.4 dB | – | 0.22, 0.65, 1.06, 1.57 s | 7, own level | 24, 29, 5, 71 |
| mf D3 | D3 (146.8 Hz), tuned +2.7 cents | -12.1 dB | – | 0.16, 0.66, 1.17, 1.85 s | 5 | 16, 18, 4, 41 |
| ff Eb3 | Eb3 (155.6 Hz), tuned -12.4 cents | -2.0 dB | – | 0.52, 1.88, 2.20, 2.37 s | 6 | 30, 66, 5, 91 |
| pp Gb3 | Gb3 (185.0 Hz), tuned -3.2 cents | -21.4 dB | – | 0.20, 1.05, 1.55, 1.82 s | 5, own level | 18, 22, 4, 71 |
| mf Gb3 | Gb3 (185.0 Hz), tuned -31.4 cents | -9.8 dB | – | 0.30, 0.74, 1.23, 1.44 s | 7, own level | 18, 13, 4, 58 |
| ff Gb3 | Gb3 (185.0 Hz), tuned +5.4 cents | -1.5 dB | – | 1.53, 1.75, 2.09, 2.25 s | 7 | 28, 39, 5, 95 |
| pp A3 | A3 (220.0 Hz), tuned +4.5 cents | -14.5 dB | – | 0.18, 0.51, 1.02, 1.42 s | 8, own level | 13, 16, 4, 69 |
| mf A3 | A3 (220.0 Hz), tuned +3.4 cents | -8.1 dB | – | 0.22, 0.68, 1.19, 1.39 s | 8 | 14, 17, 4, 77 |
| ff A3 | A3 (220.0 Hz), tuned -5.2 cents | -0.3 dB | – | 0.96, 1.84, 2.35, 2.78 s | 5, own level | 33, 31, 4, 156 |
| pp C4 | C4 (261.6 Hz), tuned -4.8 cents | -13.4 dB | – | 0.19, 0.56, 1.07, 1.36 s | 6 | 27, 12, 4, 104 |
| mf C4 | C4 (261.6 Hz), tuned +23.4 cents | -9.3 dB | – | 0.27, 0.65, 0.86, 1.16 s | 8, own level | 16, 11, 5, 98 |
| ff C4 | C4 (261.6 Hz), tuned +5.5 cents | -4.7 dB | – | 0.24, 1.38, 1.96, 2.21 s | 4 | 30, 37, 5, 156 |
| pp D4 | D4 (293.7 Hz), tuned -25.3 cents | -14.3 dB | – | 0.56, 0.96, 1.07, 1.26 s | 3 | 20, 13, 4, 83 |
| mf Eb4 | Eb4 (311.1 Hz), tuned +6.8 cents | -8.6 dB | – | 0.21, 0.56, 1.05, 1.32 s | 7, own level | 22, 14, 4, 80 |
| ff Eb4 | Eb4 (311.1 Hz), tuned +13.4 cents | -1.7 dB | – | 0.60, 1.57, 1.90, 2.12 s | 7 | 26, 47, 5, 78 |
| pp Gb4 | Gb4 (370.0 Hz), tuned +28.3 cents | -13.0 dB | – | 0.24, 0.74, 1.21, 1.42 s | 6 | 18, 15, 4, 90 |
| mf Gb4 | Gb4 (370.0 Hz), tuned +22.3 cents | -8.7 dB | – | 0.10, 0.52, 1.02, 1.25 s | 5 | 15, 13, 4, 74 |
| ff Gb4 | Gb4 (370.0 Hz), tuned +3.5 cents | 0.0 dB | – | 0.12, 0.87, 1.61, 2.10 s | 7, own level | 36, 51, 5, 174 |
| pp A4 | A4 (440.0 Hz), tuned -12.3 cents | -17.9 dB | – | 0.25, 0.72, 0.93, 1.22 s | 6, own level | 18, 27, 5, 99 |
| mf A4 | A4 (440.0 Hz), tuned -9.3 cents | -11.6 dB | – | 0.08, 0.75, 1.20, 1.39 s | 5, own level | 23, 27, 4, 94 |
| ff A4 | A4 (440.0 Hz), tuned -6.9 cents | -2.8 dB | – | 1.12, 2.10, 2.33, 2.51 s | 3, own level | 35, 64, 5, 191 |
| pp C5 | C5 (523.3 Hz), tuned +6.7 cents | -12.5 dB | – | 0.15, 0.47, 0.75, 1.24 s | 5 | 18, 29, 5, 95 |
| mf C5 | C5 (523.3 Hz), tuned +33.3 cents | -10.5 dB | – | 0.75, 0.86, 1.35, 1.47 s | 5, own level | 25, 20, 4, 108 |
| ff C5 | C5 (523.3 Hz), tuned +20.5 cents | -3.8 dB | – | 1.27, 1.92, 2.10, 2.21 s | 5 | 28, 57, 4, 208 |
| pp Eb5 | Eb5 (622.3 Hz), tuned -14.5 cents | -13.4 dB | – | 0.26, 0.59, 0.88, 1.37 s | 7 | 27, 15, 5, 80 |
| mf Eb5 | Eb5 (622.3 Hz), tuned -7.8 cents | -11.3 dB | – | 0.08, 0.61, 0.94, 1.12 s | 5 | 22, 20, 5, 69 |
| ff Eb5 | Eb5 (622.3 Hz), tuned -2.1 cents | -1.4 dB | – | 0.11, 1.31, 1.80, 2.06 s | 5 | 30, 56, 5, 76 |
| pp Gb5 | Gb5 (740.0 Hz), tuned +5.8 cents | -16.4 dB | – | 0.27, 0.81, 0.97, 1.47 s | 6, own level | 24, 27, 5, 94 |
| mf Gb5 | Gb5 (740.0 Hz), tuned -27.8 cents | -8.0 dB | – | 0.10, 0.66, 1.16, 1.49 s | 3 | 22, 27, 4, 76 |
| ff Gb5 | Gb5 (740.0 Hz), tuned +40.4 cents | -3.0 dB | – | 0.12, 0.23, 0.46, 0.80, 0.88, 0.99, 1.08, 1.20, 1.27, 1.38, 1.53, 1.63, 1.73, 1.87, 2.00, 2.12 s | 6 | 36, 43, 17, 180 |
| pp Ab5 | Ab5 (830.6 Hz), tuned +27.6 cents | -12.4 dB | – | 0.21, 0.93, 1.15, 1.44 s | 4, own level | 25, 21, 5, 89 |
| mf Ab5 | Ab5 (830.6 Hz), tuned +43.3 cents | -8.3 dB | – | 0.18, 0.78, 1.12, 1.25 s | 3 | 28, 37, 5, 57 |
| ff A5 | A5 (880.0 Hz), tuned -6.3 cents | -4.7 dB | – | 0.11, 0.17, 0.26, 0.38, 0.48, 0.69, 0.78, 0.87, 0.96, 1.04, 1.14, 1.25, 1.33, 1.42, 1.46, 1.61 s | 7, own level | 25, 32, 16, 141 |
