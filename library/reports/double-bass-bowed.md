# Double bass, bowed: analysis report

Written by `synth-analyze build library/double-bass-bowed.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**47 of 51 fitted zones meet every target**, 4 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp A0 | Ab0–Bb0 | 0.00–0.45 (checked at 0.25) | meatbass_A0_vl1 | loop | 1 ms | 4 | 0 | 2.3 dB ✓ | 4.6 dB ✗* | +0.0 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | -0.8 dB ✓ | +0.0 dB ✓ |
| mf A0 | Ab0–Bb0 | 0.30–0.80 (checked at 0.55) | meatbass_A0_vl3 | loop | 0 ms | 4 | 0 | 0.7 dB ✓ | 2.0 dB ✓* | -1.0 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | -1.4 dB ✓ | +0.0 dB ✓ |
| ff A0 | Ab0–Bb0 | 0.65–1.00 (checked at 0.90) | meatbass_A0_vl5 | loop | 0 ms | 4 | 0 | 1.7 dB ✓ | 2.7 dB ✓* | +0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.3 dB ✓ | -0.0 dB ✓ |
| pp C1 | B0–Db1 | 0.00–0.45 (checked at 0.25) | meatbass_C1_vl1 | loop | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +2.4 dB ✓ | -0.0 dB ✓ |
| mf C1 | B0–Db1 | 0.30–0.80 (checked at 0.55) | meatbass_C1_vl3 | loop | 0 ms | 4 | 0 | 0.9 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.6 dB ✓ | -0.0 dB ✓ |
| ff C1 | B0–Db1 | 0.65–1.00 (checked at 0.90) | meatbass_C1_vl5 | loop | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.6 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| pp Eb1 | D1–E1 | 0.00–0.45 (checked at 0.25) | meatbass_Eb1_vl1 | loop | 0 ms | 4 | 0 | 1.4 dB ✓ | 1.5 dB ✓* | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| mf Eb1 | D1–E1 | 0.30–0.80 (checked at 0.55) | meatbass_Eb1_vl3 | loop | 0 ms | 4 | 0 | 0.7 dB ✓ | 1.2 dB ✗ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | -0.1 dB ✓ | +0.0 dB ✓ |
| ff Eb1 | D1–E1 | 0.65–1.00 (checked at 0.90) | meatbass_Eb1_vl5 | loop | 0 ms | 4 | 0 | 1.1 dB ✓ | 1.6 dB ✗ | +0.4 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +1.5 dB ✓ | +0.0 dB ✓ |
| pp Gb1 | F1–G1 | 0.00–0.45 (checked at 0.25) | meatbass_Gb1_vl1 | loop | 0 ms | 4 | 0 | 1.3 dB ✓ | 0.5 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| mf Gb1 | F1–G1 | 0.30–0.80 (checked at 0.55) | meatbass_Gb1_vl3 | loop | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | -0.5 dB ✓ | -0.0 dB ✓ |
| ff Gb1 | F1–G1 | 0.65–1.00 (checked at 0.90) | meatbass_Gb1_vl5 | loop | 0 ms | 4 | 0 | 1.1 dB ✓ | 0.9 dB ✓ | +1.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +2.9 dB ✓ | +0.1 dB ✓ |
| pp A1 | Ab1–Bb1 | 0.00–0.45 (checked at 0.25) | meatbass_A1_vl1 | loop | 50 ms | 4 | 0 | 1.5 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +2.4 dB ✓ | +0.0 dB ✓ |
| mf A1 | Ab1–Bb1 | 0.30–0.80 (checked at 0.55) | meatbass_A1_vl3 | loop | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | -0.5 dB ✓ | +0.0 dB ✓ |
| ff A1 | Ab1–Bb1 | 0.65–1.00 (checked at 0.90) | meatbass_A1_vl5 | loop | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| pp C2 | B1–Db2 | 0.00–0.45 (checked at 0.25) | meatbass_C2_vl1 | loop | 42 ms | 4 | 0 | 1.4 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +2.2 dB ✓ | -0.0 dB ✓ |
| mf C2 | B1–Db2 | 0.30–0.80 (checked at 0.55) | meatbass_C2_vl3 | loop | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| ff C2 | B1–Db2 | 0.65–1.00 (checked at 0.90) | meatbass_C2_vl5 | loop | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +1.4 dB ✓ | +0.0 dB ✓ |
| pp Eb2 | D2–E2 | 0.00–0.45 (checked at 0.25) | meatbass_Eb2_vl1 | loop | 22 ms | 4 | 0 | 0.9 dB ✓ | 0.5 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +2.1 dB ✓ | +0.0 dB ✓ |
| mf Eb2 | D2–E2 | 0.30–0.80 (checked at 0.55) | meatbass_Eb2_vl3 | loop | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.7 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +1.7 dB ✓ | -0.0 dB ✓ |
| ff Eb2 | D2–E2 | 0.65–1.00 (checked at 0.90) | meatbass_Eb2_vl5 | loop | 0 ms | 4 | 0 | 1.4 dB ✓ | 0.5 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | -1.5 dB ✓ | -0.0 dB ✓ |
| pp Gb2 | F2–G2 | 0.00–0.45 (checked at 0.25) | meatbass_Gb2_vl1 | loop | 0 ms | 4 | 0 | 1.6 dB ✓ | 0.4 dB ✓ | +0.6 cents ✓ | 47 % ✓* | 64 % ✗* | 0.7 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| mf Gb2 | F2–G2 | 0.30–0.80 (checked at 0.55) | meatbass_Gb2_vl3 | loop | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.3 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | -0.2 dB ✓ | +0.0 dB ✓ |
| ff Gb2 | F2–G2 | 0.65–1.00 (checked at 0.90) | meatbass_Gb2_vl5 | loop | 0 ms | 4 | 0 | 1.3 dB ✓ | 0.5 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.9 dB ✓ | -0.0 dB ✓ |
| pp A2 | Ab2–Bb2 | 0.00–0.45 (checked at 0.25) | meatbass_A2_vl1 | loop | 11 ms | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.5 dB ✓ | -0.0 dB ✓ |
| mf A2 | Ab2–Bb2 | 0.30–0.80 (checked at 0.55) | meatbass_A2_vl3 | loop | 61 ms | 4 | 0 | 1.0 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +1.5 dB ✓ | -0.0 dB ✓ |
| ff A2 | Ab2–Bb2 | 0.65–1.00 (checked at 0.90) | meatbass_A2_vl5 | loop | 0 ms | 4 | 0 | 0.9 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +2.1 dB ✓ | -0.0 dB ✓ |
| pp C3 | B2–Db3 | 0.00–0.45 (checked at 0.25) | meatbass_C3_vl1 | loop | 0 ms | 4 | 0 | 1.9 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| mf C3 | B2–Db3 | 0.30–0.80 (checked at 0.55) | meatbass_C3_vl3 | loop | 0 ms | 4 | 0 | 1.2 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +2.7 dB ✓ | -0.0 dB ✓ |
| ff C3 | B2–Db3 | 0.65–1.00 (checked at 0.90) | meatbass_C3_vl5 | loop | 8 ms | 4 | 0 | 2.1 dB ✓ | 0.6 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | -0.7 dB ✓ | +0.0 dB ✓ |
| pp Eb3 | D3–E3 | 0.00–0.45 (checked at 0.25) | meatbass_Eb3_vl1 | loop | 0 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| mf Eb3 | D3–E3 | 0.30–0.80 (checked at 0.55) | meatbass_Eb3_vl3 | loop | 50 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| ff Eb3 | D3–E3 | 0.65–1.00 (checked at 0.90) | meatbass_Eb3_vl5 | loop | 0 ms | 4 | 0 | 2.5 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +0.4 dB ✓ | +0.1 dB ✓ |
| pp Gb3 | F3–G3 | 0.00–0.45 (checked at 0.25) | meatbass_Gb3_vl1 | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +2.8 dB ✓ | +0.0 dB ✓ |
| mf Gb3 | F3–G3 | 0.30–0.80 (checked at 0.55) | meatbass_Gb3_vl3 | loop | 0 ms | 4 | 0 | 1.6 dB ✓ | 0.7 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.9 dB ✓ | +0.1 dB ✓ |
| ff Gb3 | F3–G3 | 0.65–1.00 (checked at 0.90) | meatbass_Gb3_vl5 | loop | 0 ms | 4 | 0 | 2.6 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | +1.2 dB ✓ | +0.0 dB ✓ |
| pp A3 | Ab3–Bb3 | 0.00–0.45 (checked at 0.25) | meatbass_A3_vl1 | loop | 0 ms | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +1.8 dB ✓ | -0.0 dB ✓ |
| mf A3 | Ab3–Bb3 | 0.30–0.80 (checked at 0.55) | meatbass_A3_vl3 | loop | 0 ms | 4 | 0 | 1.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| ff A3 | Ab3–Bb3 | 0.65–1.00 (checked at 0.90) | meatbass_A3_vl5 | loop | 0 ms | 6 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.6 dB ✓ | +0.0 dB ✓ |
| pp C4 | B3–Db4 | 0.00–0.45 (checked at 0.25) | meatbass_C4_vl1 | loop | 0 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| mf C4 | B3–Db4 | 0.30–0.80 (checked at 0.55) | meatbass_C4_vl3 | loop | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓* | -0.3 dB ✓ | -0.0 dB ✓ |
| ff C4 | B3–Db4 | 0.65–1.00 (checked at 0.90) | meatbass_C4_vl5 | loop | 3 ms | 4 | 0 | 2.2 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.5 dB ✓ | -0.0 dB ✓ |
| pp Eb4 | D4–E4 | 0.00–0.45 (checked at 0.25) | meatbass_Eb4_vl1 | loop | 51 ms | 4 | 0 | 2.7 dB ✓ | 0.2 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +1.1 dB ✓ | +0.0 dB ✓ |
| mf Eb4 | D4–E4 | 0.30–0.80 (checked at 0.55) | meatbass_Eb4_vl3 | loop | 0 ms | 4 | 0 | 2.6 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| ff Eb4 | D4–E4 | 0.65–1.00 (checked at 0.90) | meatbass_Eb4_vl5 | loop | 0 ms | 8 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| pp Gb4 | F4–G4 | 0.00–0.45 (checked at 0.25) | meatbass_Gb4_vl1 | loop | 40 ms | 4 | 0 | 2.8 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| mf Gb4 | F4–G4 | 0.30–0.80 (checked at 0.55) | meatbass_Gb4_vl3 | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| ff Gb4 | F4–G4 | 0.65–1.00 (checked at 0.90) | meatbass_Gb4_vl5 | loop | 0 ms | 4 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +0.5 dB ✓ | +0.0 dB ✓ |
| pp A4 | Ab4–Bb4 | 0.00–0.45 (checked at 0.25) | meatbass_A4_vl1 | loop | 0 ms | 6 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +0.4 dB ✓ | +0.0 dB ✓ |
| mf A4 | Ab4–Bb4 | 0.30–0.80 (checked at 0.55) | meatbass_A4_vl3 | loop | 0 ms | 4 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | -0.0 dB ✓ | +0.0 dB ✓ |
| ff A4 | Ab4–Bb4 | 0.65–1.00 (checked at 0.90) | meatbass_A4_vl5 | loop | 9 ms | 16 | 0 | 2.4 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. A note under 100 Hz is read in windows a period long, so each holds a whole cycle of its tone. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 0.3 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 1.9 dB | 2.3 dB ✓ |
| pp | 0.0 dB | 1.1 dB ✗ |

## Made

The instrument plays a zone on every key, 153 in all, each a held note made from smooth curves over the keys alone, one per layer, fitted from all 51 notes the recordings give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: its held spectrum, each overtone between the model's level and its own curve's; its attack, the time its level takes to rise to 20, 10 and 3 dB under its held level, and its overtones over that rise; its vibrato, where the curves give 5 cents or more; and its noise over the held part, octave by octave from 250 Hz to 16 kHz against its tone, following the tone's level. It is then fitted as the manifest's first fit is, with its keyframes, a loop and its tuning. Left out: the slow changes over a held note (its swells and beating: a made note holds still once its attack ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone rising at a time of its own, and each string's own timbre (one curve runs across the strings). Its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of loudness and 6 dB of held spectrum. Fitted zones → made.

| Layer | Level | Start | Noise | Loudness | Held spectrum |
|---|---|---|---|---|---|
| pp | 11 → 0 | 10 → 0 | 5 → 1 | 9 → 0 | 9 → 0 |
| mf | 13 → 0 | 10 → 0 | 11 → 5 | 7 → 0 | 10 → 0 |
| ff | 10 → 0 | 9 → 0 | 9 → 1 | 6 → 0 | 7 → 0 |

A made zone's loudness lies 1.5 dB from that of the recording whose zone played its key before, at the median, and 6.9 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| ff A0 | -29.0 dB | – | -31.9 dB | -16.1 dB | 2.9 dB |
| pp Eb1 | -22.6 dB | – | -26.8 dB | -5.5 dB | 4.2 dB |
| mf Eb1 | -30.9 dB | – | -32.1 dB | -15.0 dB | 1.2 dB |
| ff Eb1 | -29.6 dB | – | -31.9 dB | -16.1 dB | 2.3 dB |
| pp Gb1 | -25.9 dB | – | -26.8 dB | -5.5 dB | 0.8 dB |
| mf Gb1 | -31.7 dB | – | -32.1 dB | -15.0 dB | 0.3 dB |
| ff Gb1 | -28.9 dB | – | -31.9 dB | -16.1 dB | 3.0 dB |
| ff Eb2 | -36.5 dB | -10.4 dB | -31.9 dB | -16.1 dB | 5.7 dB |
| pp Gb2 | -25.0 dB | 0.9 dB | -26.8 dB | -5.5 dB | 6.3 dB |
| mf Gb2 | -33.1 dB | -9.4 dB | -32.1 dB | -15.0 dB | 5.6 dB |
| ff Gb2 | -33.0 dB | -11.6 dB | -31.9 dB | -16.1 dB | 4.5 dB |
| mf C3 | -31.2 dB | -15.0 dB | -32.1 dB | -15.0 dB | 0.9 dB |
| ff C3 | -32.7 dB | -13.4 dB | -31.9 dB | -16.1 dB | 2.7 dB |
| pp Eb3 | -24.6 dB | -3.1 dB | -26.8 dB | -5.5 dB | 2.3 dB |
| mf Eb3 | -27.6 dB | -7.9 dB | -32.1 dB | -15.0 dB | 7.1 dB |
| ff Eb3 | -29.7 dB | -15.9 dB | -31.9 dB | -16.1 dB | 2.2 dB |
| mf Gb3 | -30.1 dB | -16.1 dB | -32.1 dB | -15.0 dB | 2.0 dB |
| ff Gb3 | -31.1 dB | -16.6 dB | -31.9 dB | -16.1 dB | 0.8 dB |
| pp A3 | -19.5 dB | -2.9 dB | -26.8 dB | -5.5 dB | 7.3 dB |
| mf A3 | -21.7 dB | -15.5 dB | -32.1 dB | -15.0 dB | 10.4 dB |
| ff A3 | -23.6 dB | -15.6 dB | -31.9 dB | -16.1 dB | 8.3 dB |
| pp Eb4 | -20.5 dB | -5.5 dB | -26.8 dB | -5.5 dB | 6.3 dB |
| mf Eb4 | -26.6 dB | -11.5 dB | -32.1 dB | -15.0 dB | 5.5 dB |
| ff Eb4 | -31.4 dB | -17.7 dB | -31.9 dB | -16.1 dB | 0.5 dB |
| pp Gb4 | -20.5 dB | -4.7 dB | -26.8 dB | -5.5 dB | 6.3 dB |
| pp A4 | -23.1 dB | -7.7 dB | -26.8 dB | -5.5 dB | 3.6 dB |
| mf A4 | -28.7 dB | -12.0 dB | -32.1 dB | -15.0 dB | 3.4 dB |
| ff A4 | -31.6 dB | -20.4 dB | -31.9 dB | -16.1 dB | 0.3 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp A0 | 0.6 dB | 2.3 dB | +0.0 cents | 0.8 dB |
| mf A0 | 0.3 dB | 2.8 dB | -0.6 cents | 1.2 dB |
| ff A0 | 0.7 dB | 2.8 dB | +0.8 cents | 1.8 dB |
| pp C1 | 0.4 dB | 0.7 dB | -0.0 cents | 0.9 dB |
| mf C1 | 0.3 dB | 0.8 dB | -0.0 cents | 1.1 dB |
| ff C1 | 0.3 dB | 0.6 dB | +0.2 cents | 0.6 dB |
| pp Eb1 | 0.7 dB | 1.5 dB | -0.1 cents | 1.6 dB |
| mf Eb1 | 0.4 dB | 0.5 dB | +0.0 cents | 0.7 dB |
| ff Eb1 | 0.4 dB | 0.7 dB | +0.5 cents | 1.1 dB |
| pp Gb1 | 0.5 dB | 0.6 dB | +0.0 cents | 1.1 dB |
| mf Gb1 | 0.2 dB | 0.4 dB | -0.1 cents | 1.1 dB |
| ff Gb1 | 0.4 dB | 0.5 dB | -0.0 cents | 1.1 dB |
| pp A1 | 0.5 dB | 0.3 dB | +0.2 cents | 1.4 dB |
| mf A1 | 0.3 dB | 0.5 dB | +0.0 cents | 0.6 dB |
| ff A1 | 0.2 dB | 0.4 dB | -0.0 cents | 0.8 dB |
| pp C2 | 0.2 dB | 0.1 dB | +0.1 cents | 2.0 dB |
| mf C2 | 0.2 dB | 0.2 dB | -0.2 cents | 1.3 dB |
| ff C2 | 0.2 dB | 0.4 dB | -0.2 cents | 0.9 dB |
| pp Eb2 | 0.3 dB | 0.3 dB | -0.1 cents | 1.0 dB |
| mf Eb2 | 0.2 dB | 0.6 dB | -0.1 cents | 0.6 dB |
| ff Eb2 | 0.2 dB | 0.4 dB | -0.2 cents | 0.7 dB |
| pp Gb2 | 0.7 dB | 0.4 dB | +0.6 cents | 0.7 dB |
| mf Gb2 | 0.3 dB | 0.2 dB | -0.1 cents | 0.8 dB |
| ff Gb2 | 0.3 dB | 0.5 dB | +0.2 cents | 0.6 dB |
| pp A2 | 0.3 dB | 0.2 dB | -0.2 cents | 0.6 dB |
| mf A2 | 0.2 dB | 0.3 dB | +0.0 cents | 0.7 dB |
| ff A2 | 0.2 dB | 0.2 dB | -0.0 cents | 0.7 dB |
| pp C3 | 0.7 dB | 0.2 dB | -0.0 cents | 1.1 dB |
| mf C3 | 0.2 dB | 0.2 dB | -0.1 cents | 1.0 dB |
| ff C3 | 0.4 dB | 0.3 dB | -0.4 cents | 0.6 dB |
| pp Eb3 | 0.7 dB | 0.2 dB | -0.1 cents | 0.7 dB |
| mf Eb3 | 0.5 dB | 0.2 dB | +0.1 cents | 0.9 dB |
| ff Eb3 | 0.4 dB | 0.1 dB | -0.1 cents | 0.8 dB |
| pp Gb3 | 0.7 dB | 0.4 dB | +0.1 cents | 1.0 dB |
| mf Gb3 | 0.3 dB | 0.5 dB | -0.1 cents | 1.3 dB |
| ff Gb3 | 0.5 dB | 0.2 dB | +0.1 cents | 0.3 dB |
| pp A3 | 1.3 dB | 0.3 dB | -0.0 cents | 0.6 dB |
| mf A3 | 0.7 dB | 0.2 dB | +0.0 cents | 0.9 dB |
| ff A3 | 0.9 dB | 0.1 dB | +0.4 cents | 0.4 dB |
| pp C4 | 0.5 dB | 0.1 dB | +0.2 cents | 1.6 dB |
| mf C4 | 0.3 dB | 0.2 dB | -0.2 cents | 2.8 dB |
| ff C4 | 0.5 dB | 0.2 dB | -0.1 cents | 0.7 dB |
| pp Eb4 | 1.1 dB | 0.3 dB | +0.1 cents | 1.7 dB |
| mf Eb4 | 0.9 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| ff Eb4 | 0.9 dB | 0.2 dB | -0.2 cents | 2.2 dB |
| pp Gb4 | 1.1 dB | 0.3 dB | +0.2 cents | 1.1 dB |
| mf Gb4 | 0.5 dB | 0.1 dB | -0.1 cents | 1.4 dB |
| ff Gb4 | 0.5 dB | 0.2 dB | +0.0 cents | 1.7 dB |
| pp A4 | 1.4 dB | 0.3 dB | +0.2 cents | 1.5 dB |
| mf A4 | 0.8 dB | 0.1 dB | +0.0 cents | 1.3 dB |
| ff A4 | 0.9 dB | 0.1 dB | +0.1 cents | 1.6 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| pp A0 | 3.60–4.11 s | no vibrato | 0.48 dB, 0.60 cents, 0.17 cents, 0.26 dB | 9.33 dB, 0.69 cents, 0.42 cents, 0.28 dB | ✓ |
| mf A0 | 1.34–1.83 s | no vibrato | 4.62 dB, 0.32 cents, 0.15 cents, 0.20 dB | 5.95 dB, 0.83 cents, 0.37 cents, 0.21 dB | ✓ |
| ff A0 | 1.69–2.18 s | no vibrato | 7.01 dB, 0.95 cents, 0.87 cents, 0.15 dB | 7.21 dB, 2.48 cents, 0.93 cents, 0.23 dB | ✓ |
| pp C1 | 1.17–1.66 s | no vibrato | 0.75 dB, 0.53 cents, 0.55 cents, 0.18 dB | 1.98 dB, 0.48 cents, 0.41 cents, 0.21 dB | ✓ |
| mf C1 | 3.76–4.26 s | no vibrato | 0.87 dB, 0.17 cents, 0.12 cents, 0.10 dB | 1.68 dB, 0.30 cents, 0.20 cents, 0.10 dB | ✗ |
| ff C1 | 2.11–2.60 s | no vibrato | 0.20 dB, 0.67 cents, 0.20 cents, 0.13 dB | 2.24 dB, 0.67 cents, 0.38 cents, 0.17 dB | ✓ |
| pp Eb1 | 6.04–6.54 s | no vibrato | 3.44 dB, 1.76 cents, 1.37 cents, 0.66 dB | 5.04 dB, 2.77 cents, 3.14 cents, 0.79 dB | ✓ |
| mf Eb1 | 3.22–3.71 s | no vibrato | 2.13 dB, 0.12 cents, 0.43 cents, 0.20 dB | 4.64 dB, 1.00 cents, 0.91 cents, 0.29 dB | ✓ |
| ff Eb1 | 1.89–2.40 s | no vibrato | 2.25 dB, 0.62 cents, 0.45 cents, 0.17 dB | 5.51 dB, 1.36 cents, 1.15 cents, 0.24 dB | ✓ |
| pp Gb1 | 4.52–5.01 s | no vibrato | 0.59 dB, 2.09 cents, 0.99 cents, 0.44 dB | 1.07 dB, 2.42 cents, 3.13 cents, 0.55 dB | ✓ |
| mf Gb1 | 1.92–2.41 s | no vibrato | 0.84 dB, 1.32 cents, 0.46 cents, 0.18 dB | 1.15 dB, 1.65 cents, 1.71 cents, 0.24 dB | ✓ |
| ff Gb1 | 1.09–1.58 s | no vibrato | 0.30 dB, 0.43 cents, 0.84 cents, 0.20 dB | 1.24 dB, 2.26 cents, 1.28 cents, 0.28 dB | ✓ |
| pp A1 | 5.13–5.63 s | no vibrato | 0.38 dB, 1.13 cents, 1.62 cents, 0.21 dB | 0.98 dB, 3.43 cents, 2.88 cents, 0.66 dB | ✓ |
| mf A1 | 0.66–1.15 s | no vibrato | 0.44 dB, 0.82 cents, 0.67 cents, 0.19 dB | 1.15 dB, 1.55 cents, 1.12 cents, 0.17 dB | ✗ |
| ff A1 | 1.61–2.12 s | no vibrato | 0.21 dB, 0.34 cents, 0.42 cents, 0.10 dB | 0.92 dB, 1.76 cents, 1.37 cents, 0.15 dB | ✓ |
| pp C2 | 5.75–6.26 s | no vibrato | 0.63 dB, 0.96 cents, 0.51 cents, 0.20 dB | 1.20 dB, 1.48 cents, 1.72 cents, 0.20 dB | ✗ |
| mf C2 | 2.23–2.72 s | no vibrato | 1.16 dB, 1.52 cents, 1.79 cents, 0.24 dB | 1.26 dB, 1.72 cents, 2.76 cents, 0.40 dB | ✓ |
| ff C2 | 1.73–2.24 s | no vibrato | 1.16 dB, 0.64 cents, 0.53 cents, 0.08 dB | 1.45 dB, 0.69 cents, 0.94 cents, 0.12 dB | ✓ |
| pp Eb2 | 5.56–6.05 s | no vibrato | 1.38 dB, 3.68 cents, 3.75 cents, 0.16 dB | 1.46 dB, 4.00 cents, 4.58 cents, 0.26 dB | ✓ |
| mf Eb2 | 0.45–0.95 s | no vibrato | 1.22 dB, 1.56 cents, 2.52 cents, 0.14 dB | 1.68 dB, 2.89 cents, 4.25 cents, 0.25 dB | ✓ |
| ff Eb2 | 0.73–1.22 s | no vibrato | 0.67 dB, 0.64 cents, 1.39 cents, 0.09 dB | 1.90 dB, 3.07 cents, 4.32 cents, 0.17 dB | ✓ |
| pp Gb2 | 5.49–5.98 s | no vibrato | 0.48 dB, 2.73 cents, 6.37 cents, 0.74 dB | 0.99 dB, 10.96 cents, 16.59 cents, 2.02 dB | ✓ |
| mf Gb2 | 0.33–0.84 s | no vibrato | 0.47 dB, 3.42 cents, 2.47 cents, 0.31 dB | 0.52 dB, 5.58 cents, 7.12 cents, 0.35 dB | ✓ |
| ff Gb2 | 0.89–1.40 s | no vibrato | 0.93 dB, 5.96 cents, 4.55 cents, 0.16 dB | 1.05 dB, 4.84 cents, 7.50 cents, 0.26 dB | ✗ |
| pp A2 | 4.83–5.32 s | no vibrato | 0.55 dB, 1.34 cents, 4.36 cents, 0.70 dB | 0.95 dB, 4.57 cents, 2.96 cents, 0.75 dB | ✗ |
| mf A2 | 2.67–3.18 s | no vibrato | 0.43 dB, 0.64 cents, 1.66 cents, 0.28 dB | 0.59 dB, 2.08 cents, 3.83 cents, 0.33 dB | ✓ |
| ff A2 | 1.89–2.38 s | no vibrato | 0.16 dB, 2.01 cents, 1.88 cents, 0.23 dB | 0.73 dB, 3.16 cents, 3.52 cents, 0.28 dB | ✓ |
| pp C3 | 5.97–6.48 s | no vibrato | 1.04 dB, 3.14 cents, 5.41 cents, 0.68 dB | 1.72 dB, 9.23 cents, 16.03 cents, 1.35 dB | ✓ |
| mf C3 | 0.36–0.86 s | no vibrato | 0.58 dB, 3.17 cents, 3.04 cents, 0.29 dB | 1.42 dB, 5.65 cents, 9.10 cents, 0.56 dB | ✓ |
| ff C3 | 1.40–1.90 s | no vibrato | 0.79 dB, 0.98 cents, 3.92 cents, 0.41 dB | 1.83 dB, 6.02 cents, 10.10 cents, 0.57 dB | ✓ |
| pp Eb3 | 5.37–5.86 s | no vibrato | 0.12 dB, 2.83 cents, 7.18 cents, 1.40 dB | 0.68 dB, 10.36 cents, 19.65 cents, 2.00 dB | ✓ |
| mf Eb3 | 3.26–3.76 s | no vibrato | 0.31 dB, 4.54 cents, 5.22 cents, 0.78 dB | 1.09 dB, 3.81 cents, 7.14 cents, 1.37 dB | ✗ |
| ff Eb3 | 0.73–1.22 s | no vibrato | 0.43 dB, 2.90 cents, 4.19 cents, 0.50 dB | 1.01 dB, 7.26 cents, 12.06 cents, 0.82 dB | ✓ |
| pp Gb3 | 4.95–5.46 s | no vibrato | 0.69 dB, 2.70 cents, 3.80 cents, 1.18 dB | 1.05 dB, 3.94 cents, 6.84 cents, 1.19 dB | ✓ |
| mf Gb3 | 0.19–0.68 s | no vibrato | 1.16 dB, 0.66 cents, 3.13 cents, 0.47 dB | 1.23 dB, 2.41 cents, 4.35 cents, 0.62 dB | ✓ |
| ff Gb3 | 0.43–0.92 s | no vibrato | 0.71 dB, 1.81 cents, 4.47 cents, 0.81 dB | 1.41 dB, 5.35 cents, 5.59 cents, 0.98 dB | ✓ |
| pp A3 | 4.80–5.30 s | no vibrato | 2.05 dB, 14.18 cents, 9.29 cents, 1.68 dB | 1.85 dB, 21.25 cents, 38.44 cents, 3.00 dB | ✗ |
| mf A3 | 0.56–1.05 s | no vibrato | 0.38 dB, 1.98 cents, 13.84 cents, 1.12 dB | 0.80 dB, 8.15 cents, 14.04 cents, 1.55 dB | ✓ |
| ff A3 | 0.86–1.37 s | no vibrato | 0.43 dB, 1.65 cents, 3.78 cents, 1.30 dB | 1.14 dB, 8.17 cents, 11.02 cents, 1.95 dB | ✓ |
| pp C4 | 2.99–3.48 s | no vibrato | 0.28 dB, 1.36 cents, 4.96 cents, 1.40 dB | 0.84 dB, 5.28 cents, 8.11 cents, 1.74 dB | ✓ |
| mf C4 | 0.03–0.22 s | no vibrato | 0.27 dB, 0.78 cents, 3.00 cents, 0.40 dB | 0.28 dB, 1.57 cents, 2.53 cents, 0.73 dB | ✗ |
| ff C4 | 0.18–0.67 s | no vibrato | 0.34 dB, 1.78 cents, 2.14 cents, 0.77 dB | 0.84 dB, 5.29 cents, 5.72 cents, 1.01 dB | ✓ |
| pp Eb4 | 4.17–4.66 s | no vibrato | 0.18 dB, 0.99 cents, 5.35 cents, 1.68 dB | 0.82 dB, 9.28 cents, 17.91 cents, 3.14 dB | ✓ |
| mf Eb4 | 0.83–1.32 s | no vibrato | 0.39 dB, 0.11 cents, 1.49 cents, 1.73 dB | 0.60 dB, 3.11 cents, 4.54 cents, 2.26 dB | ✓ |
| ff Eb4 | 0.43–0.93 s | no vibrato | 0.38 dB, 0.95 cents, 2.45 cents, 0.84 dB | 0.75 dB, 2.82 cents, 3.14 cents, 1.37 dB | ✓ |
| pp Gb4 | 3.34–3.83 s | no vibrato | 0.28 dB, 4.94 cents, 9.24 cents, 1.81 dB | 1.36 dB, 6.45 cents, 10.49 cents, 2.87 dB | ✓ |
| mf Gb4 | 0.34–0.84 s | no vibrato | 0.39 dB, 0.76 cents, 3.07 cents, 0.61 dB | 0.88 dB, 2.46 cents, 3.15 cents, 1.25 dB | ✓ |
| ff Gb4 | 0.50–0.99 s | no vibrato | 0.45 dB, 0.69 cents, 1.78 cents, 0.75 dB | 1.04 dB, 3.83 cents, 3.89 cents, 1.23 dB | ✓ |
| pp A4 | 3.94–4.44 s | no vibrato | 0.44 dB, 2.65 cents, 3.65 cents, 2.22 dB | 1.38 dB, 3.52 cents, 6.63 cents, 2.61 dB | ✓ |
| mf A4 | 0.96–1.45 s | no vibrato | 0.26 dB, 0.73 cents, 1.37 cents, 1.96 dB | 0.88 dB, 1.77 cents, 2.30 cents, 1.90 dB | ✗ |
| ff A4 | 0.28–0.73 s | no vibrato | 0.15 dB, 0.23 cents, 1.29 cents, 1.43 dB | 0.88 dB, 2.97 cents, 3.69 cents, 2.18 dB | ✓ |

## Misses

- **pp A0** (fits tried: 4 keyframes, 0 partials: 2.3 dB):
  - Level 4.6 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 5 % of the error lies in the first 0.2 s (-2.5 dB there on average), 52 % in the second half (-0.7 dB), and from frame to frame it changes by 7.4 dB. The ceiling misses too (2.3 dB): the measure reads this note's level no closer.
- **mf Eb1** (fits tried: 4 keyframes, 0 partials: 0.7 dB):
  - Level 1.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 5 % of the error lies in the first 0.2 s (-0.4 dB there on average), 45 % in the second half (-0.2 dB), and from frame to frame it changes by 2.3 dB.
- **ff Eb1** (fits tried: 4 keyframes, 0 partials: 1.1 dB):
  - Level 1.6 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 4 % of the error lies in the first 0.2 s (-0.2 dB there on average), 56 % in the second half (-0.3 dB), and from frame to frame it changes by 2.9 dB.
- **pp Gb2** (fits tried: 4 keyframes, 0 partials: 1.6 dB):
  - Vibrato 6.51 Hz ±2.5 cents against the recording's 4.42 Hz ±7.0 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 4.1 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **mf A0**: Level 2.0 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 18 % of the error lies in the first 0.2 s (-0.7 dB there on average), 27 % in the second half (-0.1 dB), and from frame to frame it changes by 3.0 dB. The ceiling misses too (2.8 dB): the measure reads this note's level no closer.
- **ff A0**: Level 2.7 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 14 % of the error lies in the first 0.2 s (-0.9 dB there on average), 49 % in the second half (-0.7 dB), and from frame to frame it changes by 4.3 dB. The ceiling misses too (2.8 dB): the measure reads this note's level no closer.
- **pp Eb1**: Level 1.5 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 8 % of the error lies in the first 0.2 s (-0.3 dB there on average), 54 % in the second half (-0.0 dB), and from frame to frame it changes by 2.7 dB. The ceiling misses too (1.5 dB): the measure reads this note's level no closer.
- **pp Gb2**: Vibrato 6.51 Hz ±2.5 cents against the recording's 4.42 Hz ±7.0 cents (target rate within 10 %, depth within 20 %): envelope loops. A loop's ends must meet, so its last vibrato cycle is bent by the step between them, 4.1 cents here, which a vibrato this shallow shows; envelopes that crossfade across a loop's wrap, as samplers do, would keep the cycle as recorded.
- **mf C4**: Noise bands 2.2 dB (target 2 dB, ceiling 2.8 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp A0 | A0 (27.5 Hz), tuned +3.6 cents | 3.5 dB | – | 1.06, 3.60, 4.11, 4.36 s | 8, own level | 27, 35, 4, 40 |
| mf A0 | A0 (27.5 Hz), tuned -17.7 cents | 5.6 dB | – | 0.24, 0.63, 1.34, 1.83 s | 5, own level | 26, 8, 5, 23 |
| ff A0 | A0 (27.5 Hz), tuned -41.7 cents | 1.9 dB | – | 0.40, 0.88, 1.69, 2.18 s | 5 | 19, 25, 5, 43 |
| pp C1 | C1 (32.7 Hz), tuned +20.1 cents | 2.0 dB | – | 0.09, 1.17, 1.46, 1.66 s | 3, own level | 16, 4, 5, 34 |
| mf C1 | C1 (32.7 Hz), tuned +17.0 cents | -1.3 dB | – | 0.37, 2.79, 3.76, 4.26 s | 3, own level | 20, 8, 5, 50 |
| ff C1 | C1 (32.7 Hz), tuned +9.0 cents | 0.4 dB | – | 0.17, 0.85, 2.11, 2.60 s | 3, own level | 18, 11, 5, 38 |
| pp Eb1 | Eb1 (38.9 Hz), tuned +23.9 cents | -0.6 dB | – | 0.23, 1.13, 6.04, 6.54 s | 8, own level | 43, 116, 5, 84 |
| mf Eb1 | Eb1 (38.9 Hz), tuned +20.0 cents | -0.3 dB | – | 0.56, 1.66, 3.22, 3.71 s | 4 | 22, 56, 5, 57 |
| ff Eb1 | Eb1 (38.9 Hz), tuned +14.3 cents | 0.5 dB | – | 0.19, 0.60, 1.89, 2.40 s | 8, own level | 17, 35, 5, 34 |
| pp Gb1 | Gb1 (46.2 Hz), tuned +4.5 cents | -2.2 dB | – | 0.14, 0.94, 4.52, 5.01 s | 3 | 39, 103, 5, 76 |
| mf Gb1 | Gb1 (46.2 Hz), tuned +0.7 cents | -3.2 dB | – | 0.33, 1.15, 1.92, 2.41 s | 3 | 20, 32, 5, 43 |
| ff Gb1 | Gb1 (46.2 Hz), tuned +2.3 cents | -2.4 dB | – | 0.56, 1.09, 1.58, 1.84 s | 6 | 27, 29, 4, 52 |
| pp A1 | A1 (55.0 Hz), tuned +3.4 cents | 1.3 dB | – | 0.35, 0.85, 5.13, 5.63 s | 6 | 39, 123, 5, 95 |
| mf A1 | A1 (55.0 Hz), tuned +1.1 cents | 0.5 dB | – | 0.12, 0.56, 0.66, 1.15 s | 6, own level | 14, 17, 5, 24 |
| ff A1 | A1 (55.0 Hz), tuned +2.3 cents | 0.1 dB | – | 0.17, 1.27, 1.61, 2.12 s | 5 | 17, 31, 5, 46 |
| pp C2 | C2 (65.4 Hz), tuned -8.9 cents | 3.9 dB | – | 1.49, 5.75, 6.26, 6.59 s | 6 | 40, 67, 4, 116 |
| mf C2 | C2 (65.4 Hz), tuned -3.6 cents | 3.1 dB | – | 0.15, 0.45, 2.23, 2.72 s | 6, own level | 17, 21, 5, 55 |
| ff C2 | C2 (65.4 Hz), tuned -5.8 cents | 3.5 dB | – | 0.74, 1.54, 1.73, 2.24 s | 4, own level | 14, 41, 5, 40 |
| pp Eb2 | Eb2 (77.8 Hz), tuned +0.7 cents | -6.5 dB | – | 1.26, 4.14, 5.56, 6.05 s | 8 | 57, 236, 5, 153 |
| mf Eb2 | Eb2 (77.8 Hz), tuned -0.2 cents | -5.6 dB | – | 0.21, 0.45, 0.72, 0.95 s | 4 | 18, 38, 5, 29 |
| ff Eb2 | Eb2 (77.8 Hz), tuned +0.2 cents | -3.6 dB | – | 0.73, 1.22, 1.49, 1.71 s | 5 | 16, 33, 3, 27 |
| pp Gb2 | Gb2 (92.5 Hz), tuned -3.2 cents | -10.4 dB | – | 1.38, 4.08, 5.49, 5.98 s | 7, own level | 81, 357, 5, 145 |
| mf Gb2 | Gb2 (92.5 Hz), tuned -3.2 cents | -8.6 dB | – | 0.12, 0.33, 0.66, 0.84 s | 5 | 21, 39, 5, 25 |
| ff Gb2 | Gb2 (92.5 Hz), tuned -3.0 cents | -6.2 dB | – | 0.38, 0.64, 0.89, 1.40 s | 5, own level | 26, 81, 5, 38 |
| pp A2 | A2 (110.0 Hz), tuned +4.3 cents | -1.7 dB | – | 0.26, 4.76, 4.83, 5.32 s | 7, own level | 52, 171, 5, 126 |
| mf A2 | A2 (110.0 Hz), tuned +1.1 cents | 0.8 dB | – | 1.41, 2.67, 3.18, 4.19 s | 6 | 27, 84, 4, 72 |
| ff A2 | A2 (110.0 Hz), tuned -1.0 cents | -0.1 dB | – | 0.52, 1.18, 1.89, 2.38 s | 4, own level | 20, 60, 5, 63 |
| pp C3 | C3 (130.8 Hz), tuned -4.9 cents | -9.9 dB | – | 0.89, 2.60, 5.97, 6.48 s | 5, own level | 78, 320, 5, 204 |
| mf C3 | C3 (130.8 Hz), tuned -2.5 cents | -8.9 dB | – | 0.14, 0.36, 0.53, 0.86 s | 3, own level | 18, 28, 5, 30 |
| ff C3 | C3 (130.8 Hz), tuned +5.8 cents | -6.1 dB | – | 0.66, 1.40, 1.90, 2.29 s | 5 | 26, 65, 4, 49 |
| pp Eb3 | Eb3 (155.6 Hz), tuned -2.5 cents | -15.1 dB | – | 0.66, 4.14, 5.37, 5.86 s | 6, own level | 59, 201, 5, 197 |
| mf Eb3 | Eb3 (155.6 Hz), tuned +3.6 cents | -14.1 dB | – | 0.31, 2.35, 3.26, 3.76 s | 5, own level | 47, 93, 5, 128 |
| ff Eb3 | Eb3 (155.6 Hz), tuned +0.2 cents | -7.7 dB | – | 0.42, 0.73, 1.22, 1.80 s | 5 | 22, 36, 4, 39 |
| pp Gb3 | Gb3 (185.0 Hz), tuned -2.7 cents | -12.5 dB | – | 0.65, 4.61, 4.95, 5.46 s | 8, own level | 63, 167, 5, 224 |
| mf Gb3 | Gb3 (185.0 Hz), tuned -0.7 cents | -11.5 dB | – | 0.02, 0.19, 0.44, 0.68 s | 6, own level | 11, 9, 5, 30 |
| ff Gb3 | Gb3 (185.0 Hz), tuned -5.5 cents | -7.8 dB | – | 0.29, 0.43, 0.60, 0.92 s | 4 | 19, 30, 5, 34 |
| pp A3 | A3 (220.0 Hz), tuned +1.8 cents | -17.0 dB | – | 0.33, 4.31, 4.80, 5.30 s | 6, own level | 102, 311, 5, 303 |
| mf A3 | A3 (220.0 Hz), tuned +0.2 cents | -16.7 dB | – | 0.12, 0.56, 0.75, 1.05 s | 5, own level | 15, 37, 5, 44 |
| ff A3 | A3 (220.0 Hz), tuned +1.2 cents | -10.5 dB | – | 0.25, 0.64, 0.86, 1.05, 1.37, 1.58 s | 4 | 33, 77, 6, 71 |
| pp C4 | C4 (261.6 Hz), tuned -2.0 cents | -12.9 dB | – | 0.59, 2.41, 2.99, 3.48 s | 7, own level | 58, 186, 5, 213 |
| mf C4 | C4 (261.6 Hz), tuned +1.4 cents | -14.6 dB | – | 0.03, 0.15, 0.22, 0.28 s | 7, own level | 9, 8, 4, 17 |
| ff C4 | C4 (261.6 Hz), tuned +2.2 cents | -8.9 dB | – | 0.11, 0.18, 0.37, 0.67 s | 6, own level | 19, 27, 5, 39 |
| pp Eb4 | Eb4 (311.1 Hz), tuned -7.2 cents | -15.5 dB | – | 0.46, 3.82, 4.17, 4.66 s | 8 | 86, 222, 5, 288 |
| mf Eb4 | Eb4 (311.1 Hz), tuned +7.1 cents | -16.8 dB | – | 0.02, 0.83, 1.15, 1.32 s | 6 | 21, 38, 5, 77 |
| ff Eb4 | Eb4 (311.1 Hz), tuned -2.0 cents | -9.7 dB | – | 0.06, 0.29, 0.43, 0.63, 0.93, 1.39, 1.57, 2.17 s | 5 | 21, 23, 6, 60 |
| pp Gb4 | Gb4 (370.0 Hz), tuned -2.8 cents | -12.7 dB | – | 0.93, 3.08, 3.34, 3.83 s | 6 | 87, 188, 5, 288 |
| mf Gb4 | Gb4 (370.0 Hz), tuned +1.3 cents | -11.7 dB | – | 0.11, 0.34, 0.65, 0.84 s | 7 | 16, 23, 5, 54 |
| ff Gb4 | Gb4 (370.0 Hz), tuned +2.6 cents | -7.3 dB | – | 0.06, 0.50, 0.60, 0.99 s | 7 | 24, 28, 5, 66 |
| pp A4 | A4 (440.0 Hz), tuned -2.1 cents | -19.2 dB | – | 0.40, 1.75, 2.15, 3.39, 3.94, 4.44 s | 8, own level | 140, 187, 7, 310 |
| mf A4 | A4 (440.0 Hz), tuned -2.6 cents | -15.4 dB | – | 0.14, 0.96, 1.29, 1.45 s | 6, own level | 28, 27, 5, 98 |
| ff A4 | A4 (440.0 Hz), tuned -1.4 cents | -7.6 dB | – | 0.04, 0.10, 0.20, 0.28, 0.37, 0.50, 0.55, 0.63, 0.73, 0.84, 0.97, 1.20, 1.44, 1.58, 1.78, 2.06 s | 7 | 21, 24, 10, 59 |
