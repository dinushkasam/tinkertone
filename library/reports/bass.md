# Electric bass: analysis report

Written by `synth-analyze build library/bass.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**44 of 56 fitted zones meet every target**, 3 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| p B0 | Bb0–C1 | 0.00–0.35 (checked at 0.15) | darkblack_B0_p | ring | 0 ms | 4 | 14 | 1.5 dB ✓ | 4.9 dB ✗* | +0.4 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | -0.0 dB ✓ |
| mp B0 | Bb0–C1 | 0.25–0.55 (checked at 0.40) | darkblack_B0_mp | ring | 0 ms | 4 | 15 | 0.8 dB ✓ | 5.1 dB ✗* | -0.1 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | -0.0 dB ✓ |
| mf B0 | Bb0–C1 | 0.45–0.75 (checked at 0.60) | darkblack_B0_mf | ring | 0 ms | 4 | 16 | 1.5 dB ✓ | 5.4 dB ✗* | +0.3 cents ✓ | no vibrato | no vibrato | 5.0 dB ✗ | – | -0.0 dB ✓ |
| f B0 | Bb0–C1 | 0.65–1.00 (checked at 0.90) | darkblack_B0_f | ring | 0 ms | 4 | 16 | 1.5 dB ✓ | 6.2 dB ✓* | +0.1 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | -0.0 dB ✓ |
| p D1 | Db1–Eb1 | 0.00–0.35 (checked at 0.15) | darkblack_D1_p | ring | 0 ms | 4 | 11 | 1.1 dB ✓ | 2.0 dB ✗* | +0.2 cents ✓ | no vibrato | no vibrato | 3.9 dB ✓ | – | +0.0 dB ✓ |
| mp D1 | Db1–Eb1 | 0.25–0.55 (checked at 0.40) | darkblack_D1_mp | ring | 0 ms | 4 | 11 | 1.1 dB ✓ | 2.1 dB ✗* | +0.4 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | -0.0 dB ✓ |
| mf D1 | Db1–Eb1 | 0.45–0.75 (checked at 0.60) | darkblack_D1_mf | ring | 3 ms | 4 | 13 | 2.0 dB ✓ | 2.6 dB ✓* | +0.1 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | +0.0 dB ✓ |
| f D1 | Db1–Eb1 | 0.65–1.00 (checked at 0.90) | darkblack_D1_f | ring | 3 ms | 4 | 13 | 2.1 dB ✓ | 2.8 dB ✓* | +0.1 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| p F1 | E1–Gb1 | 0.00–0.35 (checked at 0.15) | darkblack_F1_p | ring | 0 ms | 4 | 11 | 1.0 dB ✓ | 1.2 dB ✗ | +0.1 cents ✓ | no vibrato | no vibrato | 3.7 dB ✓ | – | +0.0 dB ✓ |
| mp F1 | E1–Gb1 | 0.25–0.55 (checked at 0.40) | darkblack_F1_mp | ring | 0 ms | 4 | 13 | 1.4 dB ✓ | 0.8 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | -0.0 dB ✓ |
| mf F1 | E1–Gb1 | 0.45–0.75 (checked at 0.60) | darkblack_F1_mf | ring | 0 ms | 4 | 20 | 1.2 dB ✓ | 1.2 dB ✗* | -0.1 cents ✓ | no vibrato | no vibrato | 2.3 dB ✓ | – | -0.0 dB ✓ |
| f F1 | E1–Gb1 | 0.65–1.00 (checked at 0.90) | darkblack_F1_f | ring | 0 ms | 4 | 25 | 1.1 dB ✓ | 0.9 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| p Ab1 | G1–A1 | 0.00–0.35 (checked at 0.15) | darkblack_Ab1_p | ring | 0 ms | 4 | 10 | 1.4 dB ✓ | 0.6 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | -0.0 dB ✓ |
| mp Ab1 | G1–A1 | 0.25–0.55 (checked at 0.40) | darkblack_Ab1_mp | ring | 0 ms | 4 | 11 | 1.4 dB ✓ | 0.7 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | -0.0 dB ✓ |
| mf Ab1 | G1–A1 | 0.45–0.75 (checked at 0.60) | darkblack_Ab1_mf | ring | 0 ms | 4 | 15 | 1.6 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| f Ab1 | G1–A1 | 0.65–1.00 (checked at 0.90) | darkblack_Ab1_f | ring | 0 ms | 4 | 23 | 1.4 dB ✓ | 0.7 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| p B1 | Bb1–C2 | 0.00–0.35 (checked at 0.15) | darkblack_B1_p | ring | 0 ms | 4 | 11 | 1.3 dB ✓ | 0.9 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| mp B1 | Bb1–C2 | 0.25–0.55 (checked at 0.40) | darkblack_B1_mp | ring | 0 ms | 4 | 12 | 1.3 dB ✓ | 0.8 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| mf B1 | Bb1–C2 | 0.45–0.75 (checked at 0.60) | darkblack_B1_mf | ring | 0 ms | 4 | 17 | 1.3 dB ✓ | 1.0 dB ✗ | +0.0 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| f B1 | Bb1–C2 | 0.65–1.00 (checked at 0.90) | darkblack_B1_f | ring | 1 ms | 4 | 28 | 1.4 dB ✓ | 1.3 dB ✗ | -0.2 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | +0.3 dB ✓ |
| p D2 | Db2–Eb2 | 0.00–0.35 (checked at 0.15) | darkblack_D2_p | ring | 0 ms | 4 | 9 | 1.4 dB ✓ | 0.8 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| mp D2 | Db2–Eb2 | 0.25–0.55 (checked at 0.40) | darkblack_D2_mp | ring | 0 ms | 4 | 11 | 1.2 dB ✓ | 0.5 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.0 dB ✓ |
| mf D2 | Db2–Eb2 | 0.45–0.75 (checked at 0.60) | darkblack_D2_mf | ring | 0 ms | 4 | 17 | 1.8 dB ✓ | 1.4 dB ✗ | +0.0 cents ✓ | no vibrato | no vibrato | 3.6 dB ✓ | – | +0.1 dB ✓ |
| f D2 | Db2–Eb2 | 0.65–1.00 (checked at 0.90) | darkblack_D2_f | ring | 7 ms | 4 | 22 | 1.9 dB ✓ | 1.0 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.1 dB ✓ |
| p F2 | E2–Gb2 | 0.00–0.35 (checked at 0.15) | darkblack_F2_p | ring | 1 ms | 4 | 0 | 0.5 dB ✓ | 0.6 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| mp F2 | E2–Gb2 | 0.25–0.55 (checked at 0.40) | darkblack_F2_mp | ring | 6 ms | 4 | 0 | 0.5 dB ✓ | 0.6 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| mf F2 | E2–Gb2 | 0.45–0.75 (checked at 0.60) | darkblack_F2_mf | ring | 9 ms | 4 | 16 | 1.7 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | – | +0.0 dB ✓ |
| f F2 | E2–Gb2 | 0.65–1.00 (checked at 0.90) | darkblack_F2_f | ring | 0 ms | 4 | 20 | 2.6 dB ✓ | 1.2 dB ✗ | -0.0 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | +0.1 dB ✓ |
| p Ab2 | G2–A2 | 0.00–0.35 (checked at 0.15) | darkblack_Ab2_p | ring | 6 ms | 4 | 11 | 0.7 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| mp Ab2 | G2–A2 | 0.25–0.55 (checked at 0.40) | darkblack_Ab2_mp | ring | 6 ms | 4 | 13 | 1.1 dB ✓ | 0.5 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| mf Ab2 | G2–A2 | 0.45–0.75 (checked at 0.60) | darkblack_Ab2_mf | ring | 0 ms | 4 | 17 | 1.0 dB ✓ | 0.3 dB ✓ | +1.8 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | – | -0.0 dB ✓ |
| f Ab2 | G2–A2 | 0.65–1.00 (checked at 0.90) | darkblack_Ab2_f | ring | 0 ms | 4 | 20 | 0.9 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| p B2 | Bb2–C3 | 0.00–0.35 (checked at 0.15) | darkblack_B2_p | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.8 dB ✓ | -0.9 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| mp B2 | Bb2–C3 | 0.25–0.55 (checked at 0.40) | darkblack_B2_mp | ring | 0 ms | 4 | 10 | 0.7 dB ✓ | 0.4 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| mf B2 | Bb2–C3 | 0.45–0.75 (checked at 0.60) | darkblack_B2_mf | ring | 0 ms | 4 | 16 | 1.3 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.0 dB ✓ |
| f B2 | Bb2–C3 | 0.65–1.00 (checked at 0.90) | darkblack_B2_f | ring | 0 ms | 4 | 19 | 1.3 dB ✓ | 0.6 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | -0.0 dB ✓ |
| p D3 | Db3–Eb3 | 0.00–0.35 (checked at 0.15) | darkblack_D3_p | ring | 5 ms | 4 | 0 | 0.4 dB ✓ | 0.2 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 2.3 dB ✓ | – | -0.0 dB ✓ |
| mp D3 | Db3–Eb3 | 0.25–0.55 (checked at 0.40) | darkblack_D3_mp | ring | 0 ms | 4 | 9 | 0.3 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | -0.0 dB ✓ |
| mf D3 | Db3–Eb3 | 0.45–0.75 (checked at 0.60) | darkblack_D3_mf | ring | 0 ms | 4 | 13 | 1.4 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| f D3 | Db3–Eb3 | 0.65–1.00 (checked at 0.90) | darkblack_D3_f | ring | 0 ms | 4 | 16 | 1.6 dB ✓ | 0.2 dB ✓ | +1.7 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.0 dB ✓ |
| p F3 | E3–Gb3 | 0.00–0.35 (checked at 0.15) | darkblack_F3_p | ring | 10 ms | 4 | 0 | 0.4 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| mp F3 | E3–Gb3 | 0.25–0.55 (checked at 0.40) | darkblack_F3_mp | ring | 4 ms | 4 | 0 | 0.6 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 2.3 dB ✓ | – | +0.0 dB ✓ |
| mf F3 | E3–Gb3 | 0.45–0.75 (checked at 0.60) | darkblack_F3_mf | ring | 0 ms | 4 | 12 | 1.8 dB ✓ | 0.8 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | +0.0 dB ✓ |
| f F3 | E3–Gb3 | 0.65–1.00 (checked at 0.90) | darkblack_F3_f | ring | 0 ms | 4 | 14 | 2.3 dB ✓ | 0.6 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | – | -0.0 dB ✓ |
| p Ab3 | G3–A3 | 0.00–0.35 (checked at 0.15) | darkblack_Ab3_p | ring | 3 ms | 4 | 0 | 0.2 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 4.3 dB ✗ | – | +0.0 dB ✓ |
| mp Ab3 | G3–A3 | 0.25–0.55 (checked at 0.40) | darkblack_Ab3_mp | ring | 12 ms | 4 | 0 | 1.0 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | -0.0 dB ✓ |
| mf Ab3 | G3–A3 | 0.45–0.75 (checked at 0.60) | darkblack_Ab3_mf | ring | 1 ms | 4 | 10 | 2.2 dB ✓ | 0.7 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | -0.0 dB ✓ |
| f Ab3 | G3–A3 | 0.65–1.00 (checked at 0.90) | darkblack_Ab3_f | ring | 0 ms | 4 | 10 | 2.0 dB ✓ | 0.7 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| p B3 | Bb3–C4 | 0.00–0.35 (checked at 0.15) | darkblack_B3_p | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 3.6 dB ✓ | – | +0.0 dB ✓ |
| mp B3 | Bb3–C4 | 0.25–0.55 (checked at 0.40) | darkblack_B3_mp | ring | 2 ms | 4 | 0 | 0.3 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| mf B3 | Bb3–C4 | 0.45–0.75 (checked at 0.60) | darkblack_B3_mf | ring | 0 ms | 4 | 6 | 1.0 dB ✓ | 0.5 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| f B3 | Bb3–C4 | 0.65–1.00 (checked at 0.90) | darkblack_B3_f | ring | 3 ms | 4 | 8 | 1.8 dB ✓ | 0.7 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | -0.0 dB ✓ |
| p D4 | Db4–Eb4 | 0.00–0.35 (checked at 0.15) | darkblack_D4_p | ring | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 3.9 dB ✓ | – | -0.0 dB ✓ |
| mp D4 | Db4–Eb4 | 0.25–0.55 (checked at 0.40) | darkblack_D4_mp | ring | 2 ms | 4 | 0 | 0.7 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 3.9 dB ✓ | – | +0.0 dB ✓ |
| mf D4 | Db4–Eb4 | 0.45–0.75 (checked at 0.60) | darkblack_D4_mf | ring | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.0 dB ✓ |
| f D4 | Db4–Eb4 | 0.65–1.00 (checked at 0.90) | darkblack_D4_f | ring | 0 ms | 4 | 5 | 2.5 dB ✓ | 0.1 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.99. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 1.6 dB | 1.4 dB ✓ |
| mp | 1.6 dB | 1.2 dB ✓ |
| p | 0.0 dB | -0.0 dB ✓ |

## Made

The instrument plays a zone on every key, 168 in all, each made from smooth curves over the keys alone, one per layer, fitted from all 168 notes the recordings give. A made zone's overtones are partials: each starts between the model's level and its own curve's, and falls as its curves do. It plays no attack noise (T19.13); its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise and 3 dB of loudness. Fitted zones → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| p | 0 → 0 | 6 → 0 | 1 → 0 | 20 → 19 | 0 → 0 |
| mp | 0 → 0 | 10 → 0 | 4 → 0 | 15 → 21 | 0 → 0 |
| mf | 0 → 0 | 10 → 0 | 2 → 0 | 12 → 19 | 0 → 0 |
| f | 2 → 0 | 6 → 0 | 5 → 0 | 8 → 21 | 0 → 0 |

A made zone's loudness lies 0.6 dB from that of the recording whose zone played its key before, at the median, and 2.1 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| p B0 | -26.3 dB | – | -31.5 dB | – | 5.2 dB |
| mp B0 | -24.3 dB | – | -27.7 dB | – | 3.3 dB |
| mf B0 | -24.3 dB | – | -25.0 dB | -14.9 dB | 0.7 dB |
| mp D1 | -27.5 dB | – | -27.7 dB | – | 0.1 dB |
| f D1 | -19.4 dB | – | -21.5 dB | -9.8 dB | 2.0 dB |
| mp F1 | -27.0 dB | – | -27.7 dB | – | 0.6 dB |
| mf F1 | -23.0 dB | – | -25.0 dB | -14.9 dB | 2.0 dB |
| f F1 | -21.4 dB | – | -21.5 dB | -9.8 dB | 0.1 dB |
| p Ab1 | -27.5 dB | – | -31.5 dB | – | 4.0 dB |
| mp Ab1 | -27.4 dB | – | -27.7 dB | – | 0.2 dB |
| mf Ab1 | -22.9 dB | – | -25.0 dB | -14.9 dB | 2.1 dB |
| f Ab1 | -19.2 dB | – | -21.5 dB | -9.8 dB | 2.2 dB |
| p B1 | -27.5 dB | – | -31.5 dB | – | 4.0 dB |
| mp B1 | -26.6 dB | – | -27.7 dB | – | 1.0 dB |
| mf B1 | -20.7 dB | – | -25.0 dB | -14.9 dB | 4.3 dB |
| f B1 | -17.3 dB | -4.9 dB | -21.5 dB | -9.8 dB | 4.9 dB |
| p D2 | -25.9 dB | – | -31.5 dB | – | 5.6 dB |
| mp D2 | -22.2 dB | – | -27.7 dB | – | 5.4 dB |
| mf D2 | -21.0 dB | – | -25.0 dB | -14.9 dB | 4.0 dB |
| f D2 | -15.5 dB | -3.3 dB | -21.5 dB | -9.8 dB | 6.5 dB |
| p F2 | -29.4 dB | – | -31.5 dB | – | 2.1 dB |
| mf F2 | -22.5 dB | – | -25.0 dB | -14.9 dB | 2.5 dB |
| f F2 | -10.6 dB | -0.7 dB | -21.5 dB | -9.8 dB | 10.9 dB |
| p Ab2 | -29.2 dB | – | -31.5 dB | – | 2.3 dB |
| p D3 | -31.4 dB | – | -31.5 dB | – | 0.1 dB |
| mp D3 | -26.0 dB | – | -27.7 dB | – | 1.6 dB |
| f D3 | -21.2 dB | -21.5 dB | -21.5 dB | -9.8 dB | 0.3 dB |
| mf Ab3 | -24.9 dB | -10.2 dB | -25.0 dB | -14.9 dB | 4.7 dB |
| f Ab3 | -23.3 dB | -9.4 dB | -21.5 dB | -9.8 dB | 0.4 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| p B0 | 0.1 dB | 4.8 dB | -0.0 cents | 1.1 dB |
| mp B0 | 0.4 dB | 4.7 dB | -0.0 cents | 0.9 dB |
| mf B0 | 0.3 dB | 5.0 dB | -0.0 cents | 1.8 dB |
| f B0 | 0.1 dB | 6.2 dB | -0.1 cents | 0.9 dB |
| p D1 | 0.2 dB | 2.0 dB | +0.0 cents | 1.1 dB |
| mp D1 | 0.2 dB | 2.1 dB | +0.0 cents | 1.5 dB |
| mf D1 | 0.3 dB | 2.7 dB | -0.0 cents | 0.9 dB |
| f D1 | 0.6 dB | 3.0 dB | -0.0 cents | 1.1 dB |
| p F1 | 0.1 dB | 0.9 dB | +0.0 cents | 1.0 dB |
| mp F1 | 0.1 dB | 0.7 dB | -0.0 cents | 0.4 dB |
| mf F1 | 0.1 dB | 1.0 dB | -0.0 cents | 0.7 dB |
| f F1 | 0.2 dB | 0.9 dB | -0.0 cents | 0.9 dB |
| p Ab1 | 0.0 dB | 0.2 dB | +0.0 cents | 1.3 dB |
| mp Ab1 | 0.0 dB | 0.2 dB | -0.0 cents | 1.0 dB |
| mf Ab1 | 0.1 dB | 0.3 dB | -0.0 cents | 0.9 dB |
| f Ab1 | 0.2 dB | 0.3 dB | -0.0 cents | 0.6 dB |
| p B1 | 0.0 dB | 0.5 dB | -0.0 cents | 1.4 dB |
| mp B1 | 0.1 dB | 0.6 dB | -0.0 cents | 1.0 dB |
| mf B1 | 0.1 dB | 0.8 dB | -0.0 cents | 1.0 dB |
| f B1 | 0.5 dB | 0.9 dB | -0.0 cents | 1.5 dB |
| p D2 | 0.0 dB | 0.4 dB | -0.0 cents | 1.1 dB |
| mp D2 | 0.0 dB | 0.4 dB | -0.0 cents | 0.9 dB |
| mf D2 | 0.4 dB | 1.0 dB | +0.0 cents | 1.4 dB |
| f D2 | 0.3 dB | 0.3 dB | -0.0 cents | 1.3 dB |
| p F2 | 0.0 dB | 0.3 dB | +0.0 cents | 2.0 dB |
| mp F2 | 0.1 dB | 0.6 dB | -0.0 cents | 2.1 dB |
| mf F2 | 0.1 dB | 0.2 dB | -0.0 cents | 1.5 dB |
| f F2 | 1.7 dB | 0.6 dB | +0.1 cents | 1.1 dB |
| p Ab2 | 0.0 dB | 0.2 dB | +0.0 cents | 1.1 dB |
| mp Ab2 | 0.0 dB | 0.3 dB | -0.0 cents | 1.4 dB |
| mf Ab2 | 0.0 dB | 0.3 dB | +0.0 cents | 0.5 dB |
| f Ab2 | 0.1 dB | 0.2 dB | -0.0 cents | 1.3 dB |
| p B2 | 0.0 dB | 0.6 dB | -0.0 cents | 0.7 dB |
| mp B2 | 0.0 dB | 0.6 dB | +0.0 cents | 1.1 dB |
| mf B2 | 0.1 dB | 0.2 dB | -0.0 cents | 2.3 dB |
| f B2 | 0.0 dB | 0.4 dB | +0.0 cents | 2.7 dB |
| p D3 | 0.0 dB | 0.2 dB | -0.0 cents | 2.7 dB |
| mp D3 | 0.0 dB | 0.2 dB | -0.0 cents | 0.9 dB |
| mf D3 | 0.0 dB | 0.2 dB | -0.0 cents | 2.8 dB |
| f D3 | 0.1 dB | 0.1 dB | -0.0 cents | 2.4 dB |
| p F3 | 0.0 dB | 0.2 dB | +0.0 cents | 1.9 dB |
| mp F3 | 0.0 dB | 0.2 dB | +0.0 cents | 1.4 dB |
| mf F3 | 0.0 dB | 0.1 dB | +0.0 cents | 2.4 dB |
| f F3 | 0.1 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| p Ab3 | 0.0 dB | 0.2 dB | +0.0 cents | 2.9 dB |
| mp Ab3 | 0.0 dB | 0.2 dB | +0.0 cents | 1.4 dB |
| mf Ab3 | 0.1 dB | 0.1 dB | +0.0 cents | 2.1 dB |
| f Ab3 | 0.1 dB | 0.1 dB | +0.0 cents | 2.5 dB |
| p B3 | 0.0 dB | 0.1 dB | -0.0 cents | 3.7 dB |
| mp B3 | 0.0 dB | 0.1 dB | -0.0 cents | 2.7 dB |
| mf B3 | 0.0 dB | 0.1 dB | -0.0 cents | 3.8 dB |
| f B3 | 0.0 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| p D4 | 0.0 dB | 0.1 dB | -0.0 cents | 4.3 dB |
| mp D4 | 0.0 dB | 0.1 dB | -0.0 cents | 6.0 dB |
| mf D4 | 0.0 dB | 0.1 dB | -0.0 cents | 7.4 dB |
| f D4 | 0.0 dB | 0.1 dB | -0.0 cents | 7.0 dB |

## Misses

- **p B0** (fits tried: 4 keyframes, 14 partials: 1.5 dB; 4 keyframes, 14 partials that may beat: 0.9 dB):
  - Level 4.9 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 8 % of the error lies in the first 0.2 s (-0.3 dB there on average), 42 % in the second half (-1.3 dB), and from frame to frame it changes by 8.7 dB. The ceiling misses too (4.8 dB): the measure reads this note's level no closer.
- **mp B0** (fits tried: 4 keyframes, 15 partials: 1.6 dB; 4 keyframes, 15 partials that may beat: 0.8 dB):
  - Level 5.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 7 % of the error lies in the first 0.2 s (+0.0 dB there on average), 42 % in the second half (-0.9 dB), and from frame to frame it changes by 9.0 dB. The ceiling misses too (4.7 dB): the measure reads this note's level no closer.
- **mf B0** (fits tried: 4 keyframes, 16 partials: 1.5 dB; 4 keyframes, 16 partials that may beat: 0.9 dB):
  - Level 5.4 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 7 % of the error lies in the first 0.2 s (+0.4 dB there on average), 42 % in the second half (-0.8 dB), and from frame to frame it changes by 9.7 dB. The ceiling misses too (5.0 dB): the measure reads this note's level no closer.
  - Noise bands 5.0 dB (target 4 dB, ceiling 1.8 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **p D1** (fits tried: 4 keyframes, 11 partials: 1.1 dB; 4 keyframes, 11 partials that may beat: 1.1 dB):
  - Level 2.0 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 14 % of the error lies in the first 0.2 s (+1.3 dB there on average), 36 % in the second half (-0.5 dB), and from frame to frame it changes by 3.4 dB. The ceiling misses too (2.0 dB): the measure reads this note's level no closer.
- **mp D1** (fits tried: 4 keyframes, 11 partials: 1.2 dB; 4 keyframes, 11 partials that may beat: 1.1 dB):
  - Level 2.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 12 % of the error lies in the first 0.2 s (+1.1 dB there on average), 35 % in the second half (-0.5 dB), and from frame to frame it changes by 3.6 dB. The ceiling misses too (2.1 dB): the measure reads this note's level no closer.
- **p F1** (fits tried: 4 keyframes, 11 partials: 1.0 dB; 4 keyframes, 11 partials that may beat: 1.0 dB):
  - Level 1.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 13 % of the error lies in the first 0.2 s (+1.3 dB there on average), 49 % in the second half (-0.8 dB), and from frame to frame it changes by 1.9 dB.
- **mf F1** (fits tried: 4 keyframes, 20 partials: 1.5 dB; 4 keyframes, 20 partials that may beat: 1.2 dB):
  - Level 1.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 11 % of the error lies in the first 0.2 s (-0.9 dB there on average), 46 % in the second half (-0.4 dB), and from frame to frame it changes by 2.1 dB. The ceiling misses too (1.0 dB): the measure reads this note's level no closer.
- **mf B1** (fits tried: 4 keyframes, 17 partials: 1.4 dB; 4 keyframes, 17 partials that may beat: 1.3 dB):
  - Level 1.0 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 12 % of the error lies in the first 0.2 s (+0.1 dB there on average), 38 % in the second half (-0.2 dB), and from frame to frame it changes by 1.6 dB.
- **f B1** (fits tried: 4 keyframes, 28 partials: 1.6 dB; 4 keyframes, 28 partials that may beat: 1.3 dB):
  - Level 1.3 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 37 % of the error lies in the first 0.2 s (+0.5 dB there on average), 33 % in the second half (+0.2 dB), and from frame to frame it changes by 2.2 dB.
- **mf D2** (fits tried: 4 keyframes, 17 partials: 2.1 dB; 4 keyframes, 17 partials that may beat: 1.8 dB):
  - Level 1.4 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 35 % of the error lies in the first 0.2 s (+0.4 dB there on average), 38 % in the second half (+0.2 dB), and from frame to frame it changes by 1.9 dB.
- **f F2** (fits tried: 4 keyframes, 20 partials: 2.6 dB; 4 keyframes, 20 partials that may beat: 1.8 dB):
  - Level 1.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 39 % of the error lies in the first 0.2 s (+0.3 dB there on average), 41 % in the second half (-1.1 dB), and from frame to frame it changes by 0.7 dB.
- **p Ab3** (fits tried: 4 keyframes, 0 partials: 0.2 dB):
  - Noise bands 4.3 dB (target 4 dB, ceiling 2.9 dB): the noise level. The noise follows the amp, having done no better at its own level, and its level goes no higher than 1 nor a band's gain than 16, so noise louder against the tone than that, as a pick's or a bow's scratch at the attack, can't play: where the recording's noise is loudest, the render's is 1.5 dB under it.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **f B0**: Level 6.2 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 9 % of the error lies in the first 0.2 s (+1.6 dB there on average), 41 % in the second half (-0.3 dB), and from frame to frame it changes by 10.9 dB. The ceiling misses too (6.2 dB): the measure reads this note's level no closer.
- **mf D1**: Level 2.6 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 27 % of the error lies in the first 0.2 s (+0.7 dB there on average), 29 % in the second half (-0.3 dB), and from frame to frame it changes by 4.4 dB. The ceiling misses too (2.7 dB): the measure reads this note's level no closer.
- **f D1**: Level 2.8 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 28 % of the error lies in the first 0.2 s (+0.6 dB there on average), 30 % in the second half (-0.5 dB), and from frame to frame it changes by 4.5 dB. The ceiling misses too (3.0 dB): the measure reads this note's level no closer.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| p B0 | B0 (30.9 Hz) | -8.7 dB | partials | 0.96, 1.38, 2.82, 3.26 s | 3 | 10, 7, 5, 61 |
| mp B0 | B0 (30.9 Hz) | -12.4 dB | own levels | 0.68, 1.70, 2.44, 3.16 s | 5 | 11, 7, 5, 61 |
| mf B0 | B0 (30.9 Hz) | -7.9 dB | keyframes, 10 % | 0.64, 1.52, 2.48, 3.46 s | 6, own level | 12, 7, 5, 59 |
| f B0 | B0 (30.9 Hz) | -2.2 dB | keyframes, 10 % | 0.62, 3.08, 3.56, 3.62 s | 4, own level | 13, 13, 5, 52 |
| p D1 | D1 (36.7 Hz) | -9.2 dB | keyframes | 0.91, 1.33, 1.97, 3.63 s | 4 | 13, 7, 5, 81 |
| mp D1 | D1 (36.7 Hz) | -10.9 dB | keyframes | 0.73, 1.97, 2.99, 3.67 s | 5 | 14, 7, 5, 70 |
| mf D1 | D1 (36.7 Hz) | -8.7 dB | partials | 0.36, 0.95, 1.07, 1.30 s | 6 | 11, 9, 5, 77 |
| f D1 | D1 (36.7 Hz) | -8.0 dB | partials | 0.08, 0.42, 1.00, 1.24 s | 5 | 12, 9, 5, 74 |
| p F1 | F1 (43.7 Hz) | -13.9 dB | own levels | 0.16, 0.88, 1.76, 3.06 s | 3 | 11, 8, 5, 78 |
| mp F1 | F1 (43.7 Hz) | -10.6 dB | partials | 0.71, 1.49, 2.21, 3.25 s | 7 | 11, 8, 5, 70 |
| mf F1 | F1 (43.7 Hz) | -9.2 dB | keyframes, 10 % | 1.92, 2.12, 2.46, 3.16 s | 5, own level | 14, 8, 5, 69 |
| f F1 | F1 (43.7 Hz) | -13.1 dB | partials | 0.69, 1.97, 2.25, 2.85 s | 6 | 12, 9, 5, 63 |
| p Ab1 | Ab1 (51.9 Hz) | -9.0 dB | partials | 0.81, 1.97, 2.23, 2.95 s | 5, own level | 11, 8, 5, 64 |
| mp Ab1 | Ab1 (51.9 Hz) | -9.4 dB | partials | 0.85, 1.71, 3.15, 3.33 s | 3, own level | 11, 9, 5, 68 |
| mf Ab1 | Ab1 (51.9 Hz) | -10.3 dB | partials | 0.82, 1.14, 1.26, 3.40 s | 3, own level | 12, 7, 5, 70 |
| f Ab1 | Ab1 (51.9 Hz) | -12.2 dB | partials | 0.39, 1.13, 1.41, 3.37 s | 5 | 12, 9, 5, 72 |
| p B1 | B1 (61.7 Hz) | -10.2 dB | partials | 0.22, 1.28, 3.14, 3.50 s | 4 | 11, 10, 5, 74 |
| mp B1 | B1 (61.7 Hz) | -11.2 dB | partials | 0.30, 1.08, 2.48, 3.36 s | 5, own level | 11, 8, 5, 72 |
| mf B1 | B1 (61.7 Hz) | -15.8 dB | own levels | 0.05, 1.15, 1.61, 3.43 s | 7 | 12, 9, 5, 74 |
| f B1 | B1 (61.7 Hz) | -13.0 dB | partials | 0.25, 0.42, 0.48, 0.79 s | 4 | 12, 17, 5, 89 |
| p D2 | D2 (73.4 Hz) | -10.7 dB | keyframes | 0.12, 1.04, 3.30, 3.62 s | 5, own level | 14, 8, 5, 70 |
| mp D2 | D2 (73.4 Hz) | -10.4 dB | partials | 0.55, 1.31, 2.09, 3.19 s | 6 | 12, 10, 5, 90 |
| mf D2 | D2 (73.4 Hz) | 0.5 dB | keyframes, 10 % | 0.07, 0.18, 0.36, 0.43 s | 6 | 19, 11, 5, 75 |
| f D2 | D2 (73.4 Hz) | -13.9 dB | partials | 0.16, 0.51, 0.70, 0.89 s | 7, own level | 14, 15, 5, 104 |
| p F2 | F2 (87.3 Hz) | -8.8 dB | – | 0.10, 0.62, 1.30, 2.28 s | 6 | 10, 8, 5, 87 |
| mp F2 | F2 (87.3 Hz) | -9.0 dB | – | 0.04, 0.94, 1.70, 2.36 s | 4 | 11, 8, 5, 121 |
| mf F2 | F2 (87.3 Hz) | -11.9 dB | partials | 0.04, 0.27, 0.68, 0.75 s | 7 | 12, 6, 5, 105 |
| f F2 | F2 (87.3 Hz) | -17.8 dB | own levels | 0.06, 0.22, 0.60, 0.70 s | 7, own level | 15, 9, 5, 58 |
| p Ab2 | Ab2 (103.8 Hz) | -14.2 dB | keyframes | 0.09, 0.69, 1.63, 2.95 s | 3 | 10, 9, 5, 60 |
| mp Ab2 | Ab2 (103.8 Hz) | -12.6 dB | partials | 0.91, 1.45, 2.57, 3.01 s | 8 | 15, 6, 5, 47 |
| mf Ab2 | Ab2 (103.8 Hz) | -13.0 dB | partials | 0.65, 1.17, 2.13, 3.51 s | 8, own level | 13, 5, 5, 55 |
| f Ab2 | Ab2 (103.8 Hz) | -16.3 dB | partials | 0.46, 0.72, 1.42, 3.66 s | 4 | 11, 5, 5, 59 |
| p B2 | B2 (123.5 Hz) | -9.3 dB | – | 0.23, 0.89, 1.65, 2.67 s | 8 | 10, 7, 5, 80 |
| mp B2 | B2 (123.5 Hz) | -11.9 dB | partials | 0.79, 0.95, 1.35, 3.61 s | 5 | 13, 5, 5, 90 |
| mf B2 | B2 (123.5 Hz) | -12.0 dB | partials | 0.44, 0.82, 1.50, 3.26 s | 5 | 13, 8, 5, 98 |
| f B2 | B2 (123.5 Hz) | -14.1 dB | partials | 0.46, 1.12, 1.64, 3.56 s | 8 | 14, 7, 5, 112 |
| p D3 | D3 (146.8 Hz) | -9.9 dB | – | 0.08, 0.45, 1.07, 1.75 s | 7, own level | 14, 3, 5, 103 |
| mp D3 | D3 (146.8 Hz) | -14.8 dB | keyframes | 0.20, 0.64, 0.86, 1.64 s | 7, own level | 14, 4, 5, 69 |
| mf D3 | D3 (146.8 Hz) | -11.6 dB | partials | 0.32, 0.70, 0.82, 1.65 s | 5, own level | 12, 7, 5, 92 |
| f D3 | D3 (146.8 Hz) | -15.2 dB | partials | 0.64, 0.88, 0.97, 1.44 s | 7 | 14, 9, 5, 108 |
| p F3 | F3 (174.6 Hz) | -9.8 dB | – | 0.10, 1.20, 1.70, 2.90 s | 7, own level | 10, 4, 5, 63 |
| mp F3 | F3 (174.6 Hz) | -11.3 dB | – | 0.10, 0.60, 1.50, 2.88 s | 5 | 10, 6, 5, 80 |
| mf F3 | F3 (174.6 Hz) | -12.5 dB | partials | 0.64, 1.28, 1.94, 3.20 s | 7 | 12, 7, 5, 108 |
| f F3 | F3 (174.6 Hz) | -14.0 dB | partials | 0.62, 1.42, 1.62, 2.98 s | 6 | 12, 11, 5, 147 |
| p Ab3 | Ab3 (207.7 Hz) | -11.7 dB | – | 0.13, 0.75, 1.59, 2.41 s | 3 | 10, 4, 5, 107 |
| mp Ab3 | Ab3 (207.7 Hz) | -14.3 dB | – | 0.14, 0.60, 2.34, 3.24 s | 3 | 11, 5, 5, 116 |
| mf Ab3 | Ab3 (207.7 Hz) | -11.4 dB | partials | 0.78, 0.96, 2.10, 3.50 s | 7 | 11, 5, 5, 139 |
| f Ab3 | Ab3 (207.7 Hz) | -13.1 dB | partials | 0.58, 1.52, 2.06, 3.40 s | 4, own level | 12, 7, 5, 169 |
| p B3 | B3 (246.9 Hz) | -12.6 dB | – | 0.12, 0.31, 0.74, 2.21 s | 5, own level | 14, 3, 5, 119 |
| mp B3 | B3 (246.9 Hz) | -14.8 dB | – | 0.04, 0.16, 1.08, 2.34 s | 5 | 16, 5, 5, 124 |
| mf B3 | B3 (246.9 Hz) | -9.6 dB | partials | 0.62, 1.16, 1.72, 2.72 s | 5 | 16, 2, 5, 129 |
| f B3 | B3 (246.9 Hz) | -9.7 dB | partials | 0.55, 0.82, 1.25, 2.95 s | 5 | 16, 8, 5, 171 |
| p D4 | D4 (293.7 Hz) | -12.8 dB | – | 0.02, 0.30, 1.08, 1.88 s | 5 | 11, 2, 5, 128 |
| mp D4 | D4 (293.7 Hz) | -13.5 dB | – | 0.07, 0.29, 0.67, 0.87 s | 5, own level | 10, 6, 5, 117 |
| mf D4 | D4 (293.7 Hz) | -9.7 dB | – | 0.03, 0.21, 0.57, 1.43 s | 3 | 10, 6, 5, 154 |
| f D4 | D4 (293.7 Hz) | -8.1 dB | partials | 0.68, 1.06, 1.54, 1.61 s | 3 | 14, 3, 5, 164 |
