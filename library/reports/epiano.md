# Electric piano: analysis report

Written by `synth-analyze build library/epiano.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**60 of 65 zones meet every target**, 2 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp F1 | D1–Ab1 | 0.00–0.30 (checked at 0.15) | A_029__F1_5 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.8 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| p F1 | D1–Ab1 | 0.20–0.50 (checked at 0.35) | A_029__F1_4 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.7 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.6 dB ✓ | – | +0.0 dB ✓ |
| mf F1 | D1–Ab1 | 0.40–0.70 (checked at 0.55) | A_029__F1_3 | ring | 0 ms | 4 | 0 | 1.8 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| f F1 | D1–Ab1 | 0.60–0.88 (checked at 0.75) | A_029__F1_2 | ring | 0 ms | 4 | 0 | 2.3 dB ✓ | 0.7 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.0 dB ✓ |
| ff F1 | D1–Ab1 | 0.82–1.00 (checked at 0.90) | A_029__F1_1 | ring | 0 ms | 4 | 0 | 2.4 dB ✓ | 0.8 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| pp B1 | A1–Db2 | 0.00–0.30 (checked at 0.15) | A_035__B1_5 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| p B1 | A1–Db2 | 0.20–0.50 (checked at 0.35) | A_035__B1_4 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| mf B1 | A1–Db2 | 0.40–0.70 (checked at 0.55) | A_035__B1_3 | ring | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | -0.0 dB ✓ |
| f B1 | A1–Db2 | 0.60–0.88 (checked at 0.75) | A_035__B1_2 | ring | 0 ms | 4 | 0 | 2.7 dB ✓ | 0.6 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.0 dB ✓ |
| ff B1 | A1–Db2 | 0.82–1.00 (checked at 0.90) | A_035__B1_1 | ring | 0 ms | 6 | 0 | 2.6 dB ✓ | 0.7 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| pp E2 | D2–Gb2 | 0.00–0.30 (checked at 0.15) | A_040__E2_5 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | -0.0 dB ✓ |
| p E2 | D2–Gb2 | 0.20–0.50 (checked at 0.35) | A_040__E2_4 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | – | +0.0 dB ✓ |
| mf E2 | D2–Gb2 | 0.40–0.70 (checked at 0.55) | A_040__E2_3 | ring | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | -0.0 dB ✓ |
| f E2 | D2–Gb2 | 0.60–0.88 (checked at 0.75) | A_040__E2_2 | ring | 0 ms | 4 | 0 | 1.8 dB ✓ | 0.7 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.0 dB ✓ |
| ff E2 | D2–Gb2 | 0.82–1.00 (checked at 0.90) | A_040__E2_1 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.7 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | -0.0 dB ✓ |
| pp A2 | G2–B2 | 0.00–0.30 (checked at 0.15) | A_045__A2_5 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| p A2 | G2–B2 | 0.20–0.50 (checked at 0.35) | A_045__A2_4 | ring | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | – | -0.0 dB ✓ |
| mf A2 | G2–B2 | 0.40–0.70 (checked at 0.55) | A_045__A2_3 | ring | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| f A2 | G2–B2 | 0.60–0.88 (checked at 0.75) | A_045__A2_2 | ring | 0 ms | 4 | 0 | 1.3 dB ✓ | 0.4 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| ff A2 | G2–B2 | 0.82–1.00 (checked at 0.90) | A_045__A2_1 | ring | 0 ms | 4 | 0 | 2.0 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| pp D3 | C3–E3 | 0.00–0.30 (checked at 0.15) | A_050__D3_5 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| p D3 | C3–E3 | 0.20–0.50 (checked at 0.35) | A_050__D3_4 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.0 dB ✓ |
| mf D3 | C3–E3 | 0.40–0.70 (checked at 0.55) | A_050__D3_3 | ring | 0 ms | 4 | 0 | 1.1 dB ✓ | 0.1 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.0 dB ✓ |
| f D3 | C3–E3 | 0.60–0.88 (checked at 0.75) | A_050__D3_2 | ring | 0 ms | 4 | 0 | 0.9 dB ✓ | 0.1 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| ff D3 | C3–E3 | 0.82–1.00 (checked at 0.90) | A_050__D3_1 | ring | 0 ms | 4 | 0 | 1.4 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | -0.0 dB ✓ |
| pp G3 | F3–A3 | 0.00–0.30 (checked at 0.15) | A_055__G3_5 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| p G3 | F3–A3 | 0.20–0.50 (checked at 0.35) | A_055__G3_4 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | -0.0 dB ✓ |
| mf G3 | F3–A3 | 0.40–0.70 (checked at 0.55) | A_055__G3_3 | ring | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.1 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| f G3 | F3–A3 | 0.60–0.88 (checked at 0.75) | A_055__G3_2 | ring | 0 ms | 4 | 0 | 1.3 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | +0.0 dB ✓ |
| ff G3 | F3–A3 | 0.82–1.00 (checked at 0.90) | A_055__G3_1 | ring | 0 ms | 4 | 0 | 2.0 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.0 dB ✓ |
| pp B3 | Bb3–C4 | 0.00–0.30 (checked at 0.15) | A_059__B3_5 | ring | 0 ms | 4 | 3 | 1.2 dB ✓ | 0.6 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| p B3 | Bb3–C4 | 0.20–0.50 (checked at 0.35) | A_059__B3_4 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | -0.9 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | -0.0 dB ✓ |
| mf B3 | Bb3–C4 | 0.40–0.70 (checked at 0.55) | A_059__B3_3 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | -0.0 dB ✓ |
| f B3 | Bb3–C4 | 0.60–0.88 (checked at 0.75) | A_059__B3_2 | ring | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.1 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | +0.0 dB ✓ |
| ff B3 | Bb3–C4 | 0.82–1.00 (checked at 0.90) | A_059__B3_1 | ring | 0 ms | 4 | 0 | 1.5 dB ✓ | 0.1 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | +0.0 dB ✓ |
| pp D4 | Db4–Eb4 | 0.00–0.30 (checked at 0.15) | A_062__D4_5 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.1 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.0 dB ✓ |
| p D4 | Db4–Eb4 | 0.20–0.50 (checked at 0.35) | A_062__D4_4 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | -0.0 dB ✓ |
| mf D4 | Db4–Eb4 | 0.40–0.70 (checked at 0.55) | A_062__D4_3 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | -0.0 dB ✓ |
| f D4 | Db4–Eb4 | 0.60–0.88 (checked at 0.75) | A_062__D4_2 | ring | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | -0.0 dB ✓ |
| ff D4 | Db4–Eb4 | 0.82–1.00 (checked at 0.90) | A_062__D4_1 | ring | 0 ms | 4 | 9 | 1.0 dB ✓ | 0.5 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| pp F4 | E4–Ab4 | 0.00–0.30 (checked at 0.15) | A_065__F4_5 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| p F4 | E4–Ab4 | 0.20–0.50 (checked at 0.35) | A_065__F4_4 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | +0.0 dB ✓ |
| mf F4 | E4–Ab4 | 0.40–0.70 (checked at 0.55) | A_065__F4_3 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 3.9 dB ✓ | – | +0.0 dB ✓ |
| f F4 | E4–Ab4 | 0.60–0.88 (checked at 0.75) | A_065__F4_2 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | -0.0 dB ✓ |
| ff F4 | E4–Ab4 | 0.82–1.00 (checked at 0.90) | A_065__F4_1 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.0 dB ✓ |
| pp B4 | A4–Db5 | 0.00–0.30 (checked at 0.15) | A_071__B4_5 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | -1.2 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.0 dB ✓ |
| p B4 | A4–Db5 | 0.20–0.55 (checked at 0.35) | A_071__B4_4 | ring | 0 ms | 4 | 3 | 1.7 dB ✓ | 0.8 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| f B4 | A4–Db5 | 0.55–0.88 (checked at 0.75) | A_071__B4_2 | ring | 0 ms | 4 | 4 | 1.7 dB ✓ | 0.7 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | -0.0 dB ✓ |
| ff B4 | A4–Db5 | 0.82–1.00 (checked at 0.90) | A_071__B4_1 | ring | 0 ms | 4 | 6 | 2.1 dB ✓ | 0.8 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| pp E5 | D5–Gb5 | 0.00–0.30 (checked at 0.15) | A_076__E5_5 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| p E5 | D5–Gb5 | 0.20–0.55 (checked at 0.35) | A_076__E5_4 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | -0.0 dB ✓ |
| f E5 | D5–Gb5 | 0.55–0.88 (checked at 0.75) | A_076__E5_2 | ring | 0 ms | 4 | 0 | 0.3 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | -0.0 dB ✓ |
| ff E5 | D5–Gb5 | 0.82–1.00 (checked at 0.90) | A_076__E5_1 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.1 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.0 dB ✓ |
| pp A5 | G5–B5 | 0.00–0.30 (checked at 0.15) | A_081__A5_5 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.0 dB ✓ |
| p A5 | G5–B5 | 0.20–0.55 (checked at 0.35) | A_081__A5_4 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.1 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| f A5 | G5–B5 | 0.55–1.00 (checked at 0.75) | A_081__A5_2 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.1 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | -0.0 dB ✓ |
| pp D6 | C6–E6 | 0.00–0.30 (checked at 0.15) | A_086__D6_5 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 4.3 dB ✗* | – | +0.0 dB ✓ |
| p D6 | C6–E6 | 0.20–0.55 (checked at 0.35) | A_086__D6_4 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 4.8 dB ✓* | – | +0.0 dB ✓ |
| f D6 | C6–E6 | 0.55–1.00 (checked at 0.75) | A_086__D6_2 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 3.7 dB ✓ | – | +0.0 dB ✓ |
| pp G6 | F6–A6 | 0.00–0.30 (checked at 0.15) | A_091__G6_5 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 4.7 dB ✗ | – | -0.0 dB ✓ |
| p G6 | F6–A6 | 0.20–0.55 (checked at 0.35) | A_091__G6_4 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 4.2 dB ✗* | – | -0.0 dB ✓ |
| f G6 | F6–A6 | 0.55–1.00 (checked at 0.75) | A_091__G6_2 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | -0.0 dB ✓ |
| pp C7 | Bb6–D7 | 0.00–0.30 (checked at 0.15) | A_096__C7_5 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 4.8 dB ✗ | – | -0.0 dB ✓ |
| p C7 | Bb6–D7 | 0.20–0.55 (checked at 0.35) | A_096__C7_4 | ring | 0 ms | 4 | 0 | 0.2 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 5.5 dB ✓* | – | -0.0 dB ✓ |
| f C7 | Bb6–D7 | 0.55–1.00 (checked at 0.75) | A_096__C7_2 | ring | 0 ms | 4 | 0 | 0.1 dB ✓ | 0.1 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 4.7 dB ✗* | – | +0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.53. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 3 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| f | 3.0 dB | 3.0 dB ✓ |
| mf | 3.0 dB | 3.0 dB ✓ |
| p | 3.0 dB | 4.1 dB ✗ |
| pp | 3.0 dB | 3.0 dB ✓ |

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| p F1 | -27.1 dB | – | -28.9 dB | -15.6 dB | 1.8 dB |
| mf F1 | -25.5 dB | – | -26.8 dB | – | 1.3 dB |
| pp B1 | -26.3 dB | – | -30.3 dB | -16.8 dB | 4.1 dB |
| p B1 | -27.3 dB | – | -28.9 dB | -15.6 dB | 1.5 dB |
| f B1 | -24.8 dB | – | -24.9 dB | -10.9 dB | 0.2 dB |
| pp E2 | -29.7 dB | – | -30.3 dB | -16.8 dB | 0.6 dB |
| p E2 | -28.4 dB | – | -28.9 dB | -15.6 dB | 0.5 dB |
| mf E2 | -26.6 dB | – | -26.8 dB | – | 0.2 dB |
| f E2 | -24.5 dB | – | -24.9 dB | -10.9 dB | 0.4 dB |
| ff A2 | -19.9 dB | -2.7 dB | -21.5 dB | -6.1 dB | 3.4 dB |
| pp D3 | -27.4 dB | – | -30.3 dB | -16.8 dB | 3.0 dB |
| p D3 | -26.0 dB | – | -28.9 dB | -15.6 dB | 2.9 dB |
| mf D3 | -25.9 dB | – | -26.8 dB | – | 0.9 dB |
| f D3 | -22.9 dB | -5.8 dB | -24.9 dB | -10.9 dB | 5.1 dB |
| ff D3 | -21.0 dB | -6.1 dB | -21.5 dB | -6.1 dB | 0.5 dB |
| f G3 | -23.0 dB | – | -24.9 dB | -10.9 dB | 1.9 dB |
| ff G3 | -18.9 dB | -3.2 dB | -21.5 dB | -6.1 dB | 2.9 dB |
| pp B3 | -26.8 dB | – | -30.3 dB | -16.8 dB | 3.5 dB |
| f B3 | -23.9 dB | – | -24.9 dB | -10.9 dB | 1.1 dB |
| ff B3 | -18.7 dB | -3.2 dB | -21.5 dB | -6.1 dB | 2.9 dB |
| p D4 | -28.0 dB | – | -28.9 dB | -15.6 dB | 0.8 dB |
| mf D4 | -25.6 dB | – | -26.8 dB | – | 1.2 dB |
| f D4 | -22.3 dB | – | -24.9 dB | -10.9 dB | 2.7 dB |
| ff D4 | -19.3 dB | -4.0 dB | -21.5 dB | -6.1 dB | 2.2 dB |
| ff F4 | -23.7 dB | -2.4 dB | -21.5 dB | -6.1 dB | 3.7 dB |
| pp B4 | -28.8 dB | – | -30.3 dB | -16.8 dB | 1.6 dB |
| p B4 | -28.0 dB | – | -28.9 dB | -15.6 dB | 0.9 dB |
| f B4 | -25.4 dB | -1.9 dB | -24.9 dB | -10.9 dB | 9.1 dB |
| pp A5 | -31.3 dB | -8.6 dB | -30.3 dB | -16.8 dB | 8.2 dB |
| p A5 | -31.8 dB | -14.4 dB | -28.9 dB | -15.6 dB | 1.2 dB |
| pp D6 | -29.2 dB | -0.9 dB | -30.3 dB | -16.8 dB | 15.9 dB |
| p D6 | -29.4 dB | -1.0 dB | -28.9 dB | -15.6 dB | 14.6 dB |
| f D6 | -27.2 dB | -3.5 dB | -24.9 dB | -10.9 dB | 7.4 dB |
| p G6 | -28.4 dB | -16.8 dB | -28.9 dB | -15.6 dB | 0.5 dB |
| pp C7 | -25.3 dB | -25.0 dB | -30.3 dB | -16.8 dB | 5.0 dB |
| f C7 | -24.4 dB | -26.5 dB | -24.9 dB | -10.9 dB | 0.5 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp F1 | 0.1 dB | 0.7 dB | +0.0 cents | 2.7 dB |
| p F1 | 0.1 dB | 0.7 dB | +0.1 cents | 0.6 dB |
| mf F1 | 0.2 dB | 0.6 dB | -0.1 cents | 1.8 dB |
| f F1 | 0.2 dB | 0.6 dB | -0.1 cents | 1.1 dB |
| ff F1 | 0.2 dB | 0.6 dB | -0.1 cents | 0.5 dB |
| pp B1 | 0.1 dB | 0.6 dB | +0.0 cents | 0.9 dB |
| p B1 | 0.2 dB | 0.6 dB | -0.0 cents | 1.8 dB |
| mf B1 | 0.3 dB | 0.7 dB | +0.0 cents | 1.2 dB |
| f B1 | 0.2 dB | 0.8 dB | -0.0 cents | 1.0 dB |
| ff B1 | 0.3 dB | 0.7 dB | -0.0 cents | 2.0 dB |
| pp E2 | 0.1 dB | 0.1 dB | +0.0 cents | 1.2 dB |
| p E2 | 0.1 dB | 0.4 dB | +0.0 cents | 2.1 dB |
| mf E2 | 0.2 dB | 0.5 dB | -0.0 cents | 1.5 dB |
| f E2 | 0.2 dB | 0.6 dB | +0.0 cents | 1.5 dB |
| ff E2 | 0.3 dB | 0.7 dB | -0.0 cents | 1.0 dB |
| pp A2 | 0.0 dB | 0.1 dB | +0.0 cents | 0.7 dB |
| p A2 | 0.1 dB | 0.2 dB | -0.0 cents | 1.0 dB |
| mf A2 | 0.1 dB | 0.4 dB | +0.0 cents | 1.1 dB |
| f A2 | 0.1 dB | 0.4 dB | +0.0 cents | 1.0 dB |
| ff A2 | 0.2 dB | 0.4 dB | -0.0 cents | 0.9 dB |
| pp D3 | 0.1 dB | 0.1 dB | -0.0 cents | 0.8 dB |
| p D3 | 0.1 dB | 0.1 dB | +0.1 cents | 0.9 dB |
| mf D3 | 0.1 dB | 0.1 dB | -0.0 cents | 1.0 dB |
| f D3 | 0.2 dB | 0.1 dB | -0.0 cents | 0.9 dB |
| ff D3 | 0.2 dB | 0.1 dB | -0.1 cents | 1.5 dB |
| pp G3 | 0.1 dB | 0.0 dB | +0.0 cents | 2.2 dB |
| p G3 | 0.1 dB | 0.0 dB | +0.0 cents | 1.7 dB |
| mf G3 | 0.1 dB | 0.1 dB | -0.0 cents | 2.8 dB |
| f G3 | 0.1 dB | 0.1 dB | +0.0 cents | 1.1 dB |
| ff G3 | 0.1 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| pp B3 | 0.1 dB | 0.0 dB | -0.0 cents | 2.1 dB |
| p B3 | 0.0 dB | 0.0 dB | +0.0 cents | 2.1 dB |
| mf B3 | 0.0 dB | 0.0 dB | -0.0 cents | 1.9 dB |
| f B3 | 0.1 dB | 0.0 dB | +0.0 cents | 1.2 dB |
| ff B3 | 0.1 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| pp D4 | 0.1 dB | 0.0 dB | -0.0 cents | 2.5 dB |
| p D4 | 0.0 dB | 0.0 dB | +0.0 cents | 1.3 dB |
| mf D4 | 0.0 dB | 0.1 dB | -0.0 cents | 2.1 dB |
| f D4 | 0.1 dB | 0.1 dB | +0.0 cents | 1.2 dB |
| ff D4 | 0.1 dB | 0.1 dB | -0.0 cents | 1.2 dB |
| pp F4 | 0.0 dB | 0.0 dB | +0.0 cents | 2.9 dB |
| p F4 | 0.0 dB | 0.0 dB | +0.0 cents | 0.8 dB |
| mf F4 | 0.0 dB | 0.0 dB | +0.0 cents | 1.4 dB |
| f F4 | 0.1 dB | 0.0 dB | -0.0 cents | 0.9 dB |
| ff F4 | 0.0 dB | 0.0 dB | -0.0 cents | 0.7 dB |
| pp B4 | 0.0 dB | 0.0 dB | -0.0 cents | 3.0 dB |
| p B4 | 0.0 dB | 0.0 dB | -0.0 cents | 3.4 dB |
| f B4 | 0.1 dB | 0.0 dB | -0.0 cents | 1.5 dB |
| ff B4 | 0.1 dB | 0.0 dB | +0.0 cents | 1.5 dB |
| pp E5 | 0.1 dB | 0.0 dB | +0.0 cents | 3.0 dB |
| p E5 | 0.0 dB | 0.0 dB | +0.0 cents | 3.0 dB |
| f E5 | 0.1 dB | 0.0 dB | +0.0 cents | 2.7 dB |
| ff E5 | 0.0 dB | 0.0 dB | +0.0 cents | 1.5 dB |
| pp A5 | 0.0 dB | 0.0 dB | +0.0 cents | 2.7 dB |
| p A5 | 0.0 dB | 0.0 dB | +0.0 cents | 2.6 dB |
| f A5 | 0.0 dB | 0.0 dB | +0.0 cents | 2.7 dB |
| pp D6 | 0.0 dB | 0.0 dB | +0.0 cents | 4.1 dB |
| p D6 | 0.0 dB | 0.0 dB | +0.0 cents | 4.9 dB |
| f D6 | 0.0 dB | 0.0 dB | +0.0 cents | 3.0 dB |
| pp G6 | 0.0 dB | 0.0 dB | +0.0 cents | 2.4 dB |
| p G6 | 0.0 dB | 0.0 dB | -0.0 cents | 4.2 dB |
| f G6 | 0.0 dB | 0.0 dB | -0.0 cents | 3.7 dB |
| pp C7 | 0.1 dB | 0.1 dB | -0.0 cents | 3.0 dB |
| p C7 | 0.0 dB | 0.1 dB | -0.0 cents | 5.8 dB |
| f C7 | 0.1 dB | 0.1 dB | -0.0 cents | 4.1 dB |

## Misses

- **pp D6** (fits tried: 4 keyframes, 0 partials: 0.1 dB):
  - Noise bands 4.3 dB (target 4 dB, ceiling 4.1 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp G6** (fits tried: 4 keyframes, 0 partials: 0.1 dB):
  - Noise bands 4.7 dB (target 4 dB, ceiling 2.4 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **p G6** (fits tried: 4 keyframes, 0 partials: 0.1 dB):
  - Noise bands 4.2 dB (target 4 dB, ceiling 4.2 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp C7** (fits tried: 4 keyframes, 0 partials: 0.1 dB):
  - Noise bands 4.8 dB (target 4 dB, ceiling 3.0 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **f C7** (fits tried: 4 keyframes, 0 partials: 0.1 dB):
  - Noise bands 4.7 dB (target 4 dB, ceiling 4.1 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **p D6**: Noise bands 4.8 dB (target 4 dB, ceiling 4.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **p C7**: Noise bands 5.5 dB (target 4 dB, ceiling 5.8 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Left out

- B4: no mf recording; the other layers cover its velocities.
- E5: no mf recording; the other layers cover its velocities.
- A5: no mf, ff recording; the other layers cover its velocities.
- D6: no mf, ff recording; the other layers cover its velocities.
- G6: no mf, ff recording; the other layers cover its velocities.
- C7: no mf, ff recording; the other layers cover its velocities.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp F1 | F1 (43.7 Hz) | -14.1 dB | – | 0.04, 0.06, 2.06, 3.80 s | 5 | 14, 27, 5, 138 |
| p F1 | F1 (43.7 Hz) | -14.7 dB | – | 0.25, 1.00, 1.69, 7.36 s | 7 | 14, 21, 5, 69 |
| mf F1 | F1 (43.7 Hz) | -7.2 dB | – | 0.36, 1.12, 2.02, 3.58 s | 7 | 14, 25, 5, 98 |
| f F1 | F1 (43.7 Hz) | -3.3 dB | – | 0.06, 1.02, 1.84, 3.61 s | 3, own level | 220, 29, 5, 70 |
| ff F1 | F1 (43.7 Hz) | -1.2 dB | – | 0.26, 1.04, 1.82, 3.86 s | 5, own level | 261, 26, 5, 81 |
| pp B1 | B1 (61.7 Hz) | -13.2 dB | – | 0.03, 0.15, 1.75, 3.85 s | 3 | 72, 25, 5, 173 |
| p B1 | B1 (61.7 Hz) | -11.8 dB | – | 0.08, 0.43, 1.16, 1.89 s | 5, own level | 169, 21, 5, 101 |
| mf B1 | B1 (61.7 Hz) | -7.8 dB | – | 0.18, 0.87, 2.73, 7.56 s | 7, own level | 18, 23, 5, 109 |
| f B1 | B1 (61.7 Hz) | -4.5 dB | – | 0.29, 1.01, 1.87, 3.95 s | 8, own level | 182, 13, 5, 83 |
| ff B1 | B1 (61.7 Hz) | 0.0 dB | – | 0.23, 0.65, 1.07, 1.49, 2.01, 4.57 s | 8 | 154, 13, 7, 168 |
| pp E2 | E2 (82.4 Hz) | -14.0 dB | – | 0.17, 1.31, 2.63, 5.36 s | 6 | 13, 17, 5, 176 |
| p E2 | E2 (82.4 Hz) | -10.8 dB | – | 0.26, 2.02, 4.22, 7.34 s | 4 | 8, 20, 5, 130 |
| mf E2 | E2 (82.4 Hz) | -7.7 dB | – | 0.14, 0.84, 2.28, 4.80 s | 3 | 12, 11, 5, 157 |
| f E2 | E2 (82.4 Hz) | -4.6 dB | – | 0.38, 1.91, 3.56, 6.92 s | 4 | 9, 10, 5, 85 |
| ff E2 | E2 (82.4 Hz) | -2.0 dB | – | 0.07, 0.51, 1.21, 1.82 s | 7 | 332, 8, 5, 349 |
| pp A2 | A2 (110.0 Hz) | -16.1 dB | – | 0.34, 2.22, 4.78, 8.10 s | 4, own level | 14, 11, 5, 192 |
| p A2 | A2 (110.0 Hz) | -12.6 dB | – | 0.17, 2.45, 4.37, 6.56 s | 4, own level | 11, 38, 5, 267 |
| mf A2 | A2 (110.0 Hz) | -6.8 dB | – | 0.35, 1.76, 4.07, 6.23 s | 6, own level | 15, 11, 5, 208 |
| f A2 | A2 (110.0 Hz) | -3.1 dB | – | 0.36, 1.56, 3.10, 5.06 s | 5, own level | 15, 11, 5, 171 |
| ff A2 | A2 (110.0 Hz) | -0.4 dB | – | 0.12, 1.53, 3.24, 6.51 s | 7, own level | 17, 12, 5, 178 |
| pp D3 | D3 (146.8 Hz) | -13.1 dB | – | 0.14, 2.42, 4.70, 8.94 s | 7 | 17, 9, 5, 314 |
| p D3 | D3 (146.8 Hz) | -9.8 dB | – | 0.17, 1.46, 4.16, 7.58 s | 5 | 16, 23, 5, 443 |
| mf D3 | D3 (146.8 Hz) | -6.7 dB | – | 0.34, 1.46, 4.82, 8.94 s | 6, own level | 18, 3, 5, 416 |
| f D3 | D3 (146.8 Hz) | -3.4 dB | – | 0.14, 0.76, 1.98, 4.94 s | 5, own level | 14, 3, 5, 206 |
| ff D3 | D3 (146.8 Hz) | -1.9 dB | – | 0.17, 1.01, 2.42, 6.38 s | 5 | 17, 8, 5, 271 |
| pp G3 | G3 (196.0 Hz) | -14.6 dB | – | 0.13, 2.37, 4.41, 7.01 s | 7 | 15, 22, 5, 369 |
| p G3 | G3 (196.0 Hz) | -13.3 dB | – | 0.01, 1.73, 4.97, 8.21 s | 3 | 16, 120, 5, 389 |
| mf G3 | G3 (196.0 Hz) | -11.6 dB | – | 0.21, 1.05, 2.73, 7.81 s | 4, own level | 14, 54, 5, 442 |
| f G3 | G3 (196.0 Hz) | -9.8 dB | – | 0.22, 1.70, 3.34, 7.98 s | 4 | 14, 12, 5, 378 |
| ff G3 | G3 (196.0 Hz) | -2.3 dB | – | 0.27, 1.08, 2.64, 6.15 s | 7 | 15, 2, 5, 373 |
| pp B3 | B3 (246.9 Hz) | -11.8 dB | partials | 0.57, 1.21, 2.25, 3.37 s | 4, own level | 23, 22, 5, 410 |
| p B3 | B3 (246.9 Hz) | -13.4 dB | – | 0.13, 1.18, 2.20, 3.97 s | 6 | 20, 18, 5, 360 |
| mf B3 | B3 (246.9 Hz) | -10.7 dB | – | 0.11, 1.07, 2.35, 4.67 s | 5, own level | 18, 16, 5, 283 |
| f B3 | B3 (246.9 Hz) | -6.0 dB | – | 0.16, 1.51, 2.80, 5.08 s | 3 | 15, 7, 5, 331 |
| ff B3 | B3 (246.9 Hz) | -0.6 dB | – | 0.16, 0.64, 2.12, 4.00 s | 6, own level | 16, 2, 5, 316 |
| pp D4 | D4 (293.7 Hz) | -15.7 dB | – | 0.01, 1.85, 3.57, 5.45 s | 6, own level | 14, 7, 5, 451 |
| p D4 | D4 (293.7 Hz) | -13.6 dB | – | 0.01, 1.48, 3.25, 5.80 s | 6, own level | 12, 4, 5, 359 |
| mf D4 | D4 (293.7 Hz) | -9.5 dB | – | 0.01, 1.49, 3.25, 6.57 s | 6, own level | 14, 5, 5, 459 |
| f D4 | D4 (293.7 Hz) | -5.9 dB | – | 0.28, 1.96, 3.79, 7.54 s | 5, own level | 17, 3, 5, 434 |
| ff D4 | D4 (293.7 Hz) | -3.5 dB | partials | 0.83, 1.19, 1.88, 6.80 s | 4 | 15, 5, 5, 422 |
| pp F4 | F4 (349.2 Hz) | -14.2 dB | – | 0.01, 0.34, 1.39, 2.41 s | 5 | 14, 3, 5, 414 |
| p F4 | F4 (349.2 Hz) | -11.2 dB | – | 0.10, 0.76, 1.60, 3.01 s | 6 | 17, 3, 5, 418 |
| mf F4 | F4 (349.2 Hz) | -8.6 dB | – | 0.01, 0.79, 1.81, 3.58 s | 5 | 16, 2, 5, 440 |
| f F4 | F4 (349.2 Hz) | -6.9 dB | – | 0.01, 1.09, 2.23, 3.97 s | 4, own level | 16, 3, 5, 396 |
| ff F4 | F4 (349.2 Hz) | -5.1 dB | – | 0.17, 1.28, 2.39, 4.16 s | 5, own level | 16, 3, 5, 427 |
| pp B4 | B4 (493.9 Hz) | -15.8 dB | – | 0.10, 1.33, 2.68, 4.12 s | 5, own level | 14, 2, 5, 484 |
| p B4 | B4 (493.9 Hz) | -11.8 dB | partials | 0.19, 0.61, 1.09, 5.26 s | 5 | 16, 3, 5, 448 |
| f B4 | B4 (493.9 Hz) | -7.0 dB | partials | 0.01, 0.59, 2.11, 3.61 s | 6 | 17, 2, 5, 423 |
| ff B4 | B4 (493.9 Hz) | -6.0 dB | partials | 0.22, 0.80, 1.64, 4.62 s | 5, own level | 17, 5, 5, 435 |
| pp E5 | E5 (659.3 Hz) | -15.2 dB | – | 0.07, 0.25, 0.41, 0.69 s | 5, own level | 15, 2, 5, 230 |
| p E5 | E5 (659.3 Hz) | -12.3 dB | – | 0.04, 0.34, 0.64, 0.99 s | 7, own level | 14, 2, 5, 233 |
| f E5 | E5 (659.3 Hz) | -5.8 dB | – | 0.09, 0.55, 1.15, 2.07 s | 6, own level | 15, 2, 5, 264 |
| ff E5 | E5 (659.3 Hz) | -6.0 dB | – | 0.08, 0.48, 1.01, 2.10 s | 7 | 12, 4, 5, 277 |
| pp A5 | A5 (880.0 Hz) | -19.7 dB | – | 0.05, 0.75, 1.33, 2.15 s | 5, own level | 12, 4, 5, 362 |
| p A5 | A5 (880.0 Hz) | -18.0 dB | – | 0.13, 0.83, 1.57, 2.39 s | 6, own level | 13, 3, 5, 328 |
| f A5 | A5 (880.0 Hz) | -15.2 dB | – | 0.01, 0.95, 1.62, 2.50 s | 3, own level | 13, 3, 5, 279 |
| pp D6 | D6 (1174.7 Hz) | -21.9 dB | – | 0.01, 0.03, 0.73, 1.61 s | 5 | 14, 2, 5, 341 |
| p D6 | D6 (1174.7 Hz) | -16.8 dB | – | 0.03, 0.21, 0.57, 1.03 s | 6, own level | 12, 2, 5, 333 |
| f D6 | D6 (1174.7 Hz) | -13.7 dB | – | 0.03, 0.59, 1.05, 1.57 s | 6 | 13, 2, 5, 308 |
| pp G6 | G6 (1568.0 Hz) | -19.4 dB | – | 0.84, 1.16, 1.53, 1.81 s | 7 | 14, 2, 5, 194 |
| p G6 | G6 (1568.0 Hz) | -19.8 dB | – | 0.01, 0.02, 0.04, 0.49 s | 4, own level | 12, 2, 5, 151 |
| f G6 | G6 (1568.0 Hz) | -16.0 dB | – | 0.01, 0.02, 0.03, 0.16 s | 6, own level | 12, 5, 5, 140 |
| pp C7 | C7 (2093.0 Hz) | -26.1 dB | – | 0.01, 0.02, 0.04, 0.05 s | 3, own level | 12, 2, 5, 83 |
| p C7 | C7 (2093.0 Hz) | -22.8 dB | – | 0.01, 0.02, 0.09, 0.21 s | 4, own level | 12, 2, 5, 82 |
| f C7 | C7 (2093.0 Hz) | -18.8 dB | – | 0.01, 0.13, 0.25, 0.40 s | 3 | 13, 2, 5, 75 |
