# Grand piano: analysis report

Written by `synth-analyze build library/piano.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**110 of 126 zones meet every target**, 7 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp Bb0 | A0–B0 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#0_vl2_rr1 | ring | 0 ms | 8 | 16 | 3.3 dB ✗ | 2.4 dB ✗* | -4.1 cents ✗* | no vibrato | no vibrato | 2.5 dB ✓ | – | +0.7 dB ✓ |
| mf Bb0 | A0–B0 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#0_vl3_rr1 | ring | 0 ms | 4 | 32 | 2.9 dB ✓ | 0.9 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | +0.6 dB ✓ |
| ff Bb0 | A0–B0 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#0_vl4_rr1 | ring | 0 ms | 6 | 38 | 2.8 dB ✓ | 1.1 dB ✗ | -0.2 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | +0.0 dB ✓ |
| pp C1 | C1–Db1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C1_vl2_rr1 | ring | 0 ms | 4 | 27 | 0.7 dB ✓ | 1.4 dB ✗* | -0.3 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | +0.0 dB ✓ |
| mf C1 | C1–Db1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C1_vl3_rr1 | ring | 0 ms | 6 | 47 | 0.6 dB ✓ | 0.9 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| ff C1 | C1–Db1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C1_vl4_rr1 | ring | 0 ms | 6 | 56 | 0.7 dB ✓ | 0.8 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| pp D1 | D1–Eb1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D1_vl2_rr1 | ring | 0 ms | 4 | 32 | 0.8 dB ✓ | 1.3 dB ✗ | +0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.0 dB ✓ |
| mf D1 | D1–Eb1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D1_vl3_rr1 | ring | 0 ms | 6 | 54 | 0.9 dB ✓ | 0.6 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| ff D1 | D1–Eb1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D1_vl4_rr1 | ring | 0 ms | 4 | 32 | 3.4 dB ✗ | 1.3 dB ✗ | +0.2 cents ✓ | no vibrato | no vibrato | 3.8 dB ✓ | – | +0.5 dB ✓ |
| pp E1 | E1–F1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E1_vl2_rr1 | ring | 0 ms | 16 | 16 | 3.4 dB ✗ | 0.6 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | +0.1 dB ✓ |
| mf E1 | E1–F1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E1_vl3_rr1 | ring | 0 ms | 6 | 48 | 0.8 dB ✓ | 0.7 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.0 dB ✓ |
| ff E1 | E1–F1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E1_vl4_rr1 | ring | 0 ms | 4 | 32 | 2.8 dB ✓ | 0.8 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +1.0 dB ✓ |
| pp Gb1 | Gb1–G1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#1_vl2_rr1 | ring | 0 ms | 8 | 7 | 3.0 dB ✗ | 0.6 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.6 dB ✓ |
| mf Gb1 | Gb1–G1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#1_vl3_rr1 | ring | 0 ms | 4 | 32 | 2.3 dB ✓ | 0.5 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| ff Gb1 | Gb1–G1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#1_vl4_rr1 | ring | 0 ms | 4 | 32 | 2.6 dB ✓ | 0.6 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | -0.0 dB ✓ |
| pp Ab1 | Ab1–A1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#1_vl2_rr1 | ring | 0 ms | 4 | 26 | 2.0 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.1 dB ✓ |
| mf Ab1 | Ab1–A1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#1_vl3_rr1 | ring | 0 ms | 4 | 32 | 2.5 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | +0.2 dB ✓ |
| ff Ab1 | Ab1–A1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#1_vl4_rr1 | ring | 0 ms | 4 | 32 | 2.9 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | +0.3 dB ✓ |
| pp Bb1 | Bb1–B1 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#1_vl2_rr1 | ring | 0 ms | 4 | 25 | 1.5 dB ✓ | 0.5 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | +0.1 dB ✓ |
| mf Bb1 | Bb1–B1 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#1_vl3_rr1 | ring | 0 ms | 4 | 32 | 1.5 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| ff Bb1 | Bb1–B1 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#1_vl4_rr1 | ring | 0 ms | 6 | 57 | 3.6 dB ✗* | 0.6 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.4 dB ✓ |
| pp C2 | C2–Db2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C2_vl2_rr1 | ring | 0 ms | 4 | 27 | 1.4 dB ✓ | 0.6 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.1 dB ✓ |
| mf C2 | C2–Db2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C2_vl3_rr1 | ring | 0 ms | 4 | 32 | 2.9 dB ✓ | 0.7 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | -0.0 dB ✓ |
| ff C2 | C2–Db2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C2_vl4_rr1 | ring | 0 ms | 6 | 49 | 2.7 dB ✓ | 0.4 dB ✓ | +1.2 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.0 dB ✓ |
| pp D2 | D2–Eb2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D2_vl2_rr1 | ring | 0 ms | 4 | 14 | 3.7 dB ✗ | 4.0 dB ✗* | – | no vibrato | no vibrato | 3.8 dB ✓ | – | +0.7 dB ✓ |
| mf D2 | D2–Eb2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D2_vl3_rr1 | ring | 0 ms | 4 | 32 | 2.9 dB ✓ | 0.7 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| ff D2 | D2–Eb2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D2_vl4_rr1 | ring | 0 ms | 6 | 42 | 1.9 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | +0.0 dB ✓ |
| pp E2 | E2–F2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E2_vl2_rr1 | ring | 0 ms | 4 | 14 | 0.9 dB ✓ | 0.5 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.1 dB ✓ |
| mf E2 | E2–F2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E2_vl3_rr1 | ring | 0 ms | 4 | 29 | 1.4 dB ✓ | 0.7 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | -0.0 dB ✓ |
| ff E2 | E2–F2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E2_vl4_rr1 | ring | 0 ms | 4 | 32 | 1.6 dB ✓ | 0.7 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| pp Gb2 | Gb2–G2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#2_vl2_rr1 | ring | 0 ms | 4 | 15 | 1.0 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | +0.0 dB ✓ |
| mf Gb2 | Gb2–G2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#2_vl3_rr1 | ring | 0 ms | 4 | 23 | 1.1 dB ✓ | 0.4 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| ff Gb2 | Gb2–G2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#2_vl4_rr1 | ring | 0 ms | 4 | 32 | 1.8 dB ✓ | 0.7 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| pp Ab2 | Ab2–A2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#2_vl2_rr1 | ring | 0 ms | 4 | 10 | 0.9 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| mf Ab2 | Ab2–A2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#2_vl3_rr1 | ring | 0 ms | 4 | 22 | 0.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| ff Ab2 | Ab2–A2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#2_vl4_rr1 | ring | 0 ms | 4 | 32 | 1.4 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| pp Bb2 | Bb2–B2 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#2_vl2_rr1 | ring | 0 ms | 4 | 11 | 1.3 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| mf Bb2 | Bb2–B2 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#2_vl3_rr1 | ring | 1 ms | 4 | 21 | 0.9 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| ff Bb2 | Bb2–B2 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#2_vl4_rr1 | ring | 1 ms | 4 | 28 | 1.3 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| pp C3 | C3–Db3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C3_vl2_rr1 | ring | 0 ms | 4 | 13 | 1.1 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | +0.0 dB ✓ |
| mf C3 | C3–Db3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C3_vl3_rr1 | ring | 0 ms | 4 | 22 | 1.2 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| ff C3 | C3–Db3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C3_vl4_rr1 | ring | 0 ms | 4 | 29 | 1.3 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| pp D3 | D3–Eb3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D3_vl2_rr1 | ring | 0 ms | 4 | 12 | 0.9 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| mf D3 | D3–Eb3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D3_vl3_rr1 | ring | 0 ms | 4 | 15 | 1.1 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.0 dB ✓ |
| ff D3 | D3–Eb3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D3_vl4_rr1 | ring | 0 ms | 4 | 30 | 0.9 dB ✓ | 0.2 dB ✓ | +0.9 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| pp E3 | E3–F3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E3_vl2_rr1 | ring | 0 ms | 4 | 12 | 0.9 dB ✓ | 0.3 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| mf E3 | E3–F3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E3_vl3_rr1 | ring | 0 ms | 4 | 23 | 1.1 dB ✓ | 0.5 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | -0.0 dB ✓ |
| ff E3 | E3–F3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E3_vl4_rr1 | ring | 0 ms | 4 | 28 | 1.6 dB ✓ | 0.2 dB ✓ | +1.6 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| pp Gb3 | Gb3–G3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#3_vl2_rr1 | ring | 0 ms | 4 | 8 | 0.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.1 dB ✓ |
| mf Gb3 | Gb3–G3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#3_vl3_rr1 | ring | 1 ms | 4 | 15 | 1.0 dB ✓ | 0.4 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | – | +0.0 dB ✓ |
| ff Gb3 | Gb3–G3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#3_vl4_rr1 | ring | 1 ms | 4 | 24 | 1.4 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| pp Ab3 | Ab3–A3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#3_vl2_rr1 | ring | 0 ms | 4 | 7 | 0.9 dB ✓ | 0.2 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| mf Ab3 | Ab3–A3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#3_vl3_rr1 | ring | 0 ms | 4 | 12 | 0.7 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | -0.0 dB ✓ |
| ff Ab3 | Ab3–A3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#3_vl4_rr1 | ring | 1 ms | 4 | 19 | 0.7 dB ✓ | 0.2 dB ✓ | +0.9 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| pp Bb3 | Bb3–B3 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#3_vl2_rr1 | ring | 0 ms | 4 | 8 | 1.4 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.1 dB ✓ |
| mf Bb3 | Bb3–B3 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#3_vl3_rr1 | ring | 0 ms | 4 | 18 | 1.3 dB ✓ | 0.2 dB ✓ | +1.3 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | +0.0 dB ✓ |
| ff Bb3 | Bb3–B3 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#3_vl4_rr1 | ring | 0 ms | 4 | 21 | 1.6 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | +0.0 dB ✓ |
| pp C4 | C4–Db4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C4_vl2_rr1 | ring | 0 ms | 4 | 7 | 1.4 dB ✓ | 0.3 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.0 dB ✓ |
| mf C4 | C4–Db4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C4_vl3_rr1 | ring | 0 ms | 4 | 15 | 1.4 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| ff C4 | C4–Db4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C4_vl4_rr1 | ring | 0 ms | 4 | 22 | 1.6 dB ✓ | 0.3 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | -0.0 dB ✓ |
| pp D4 | D4–Eb4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D4_vl2_rr1 | ring | 0 ms | 4 | 7 | 1.3 dB ✓ | 0.2 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | -0.0 dB ✓ |
| mf D4 | D4–Eb4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D4_vl3_rr1 | ring | 0 ms | 4 | 12 | 0.9 dB ✓ | 0.2 dB ✓ | +0.9 cents ✓ | no vibrato | no vibrato | 3.8 dB ✓ | – | -0.0 dB ✓ |
| ff D4 | D4–Eb4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D4_vl4_rr1 | ring | 0 ms | 4 | 14 | 1.7 dB ✓ | 0.7 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| pp E4 | E4–F4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E4_vl2_rr1 | ring | 0 ms | 4 | 7 | 1.4 dB ✓ | 0.2 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 5.9 dB ✗* | – | -0.0 dB ✓ |
| mf E4 | E4–F4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E4_vl3_rr1 | ring | 0 ms | 4 | 9 | 1.2 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | -0.0 dB ✓ |
| ff E4 | E4–F4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E4_vl4_rr1 | ring | 0 ms | 4 | 13 | 1.6 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| pp Gb4 | Gb4–G4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#4_vl2_rr1 | ring | 0 ms | 4 | 25 | 1.9 dB ✓ | 0.2 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 4.7 dB ✓* | – | +0.0 dB ✓ |
| mf Gb4 | Gb4–G4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#4_vl3_rr1 | ring | 0 ms | 4 | 11 | 2.1 dB ✓ | 0.4 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| ff Gb4 | Gb4–G4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#4_vl4_rr1 | ring | 0 ms | 4 | 14 | 2.5 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | -0.0 dB ✓ |
| pp Ab4 | Ab4–A4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#4_vl2_rr1 | ring | 0 ms | 4 | 6 | 1.8 dB ✓ | 0.8 dB ✓ | +1.3 cents ✓ | no vibrato | no vibrato | 3.8 dB ✓ | – | -0.0 dB ✓ |
| mf Ab4 | Ab4–A4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#4_vl3_rr1 | ring | 0 ms | 4 | 8 | 2.4 dB ✓ | 0.8 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| ff Ab4 | Ab4–A4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#4_vl4_rr1 | ring | 0 ms | 4 | 12 | 2.3 dB ✓ | 0.3 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| pp Bb4 | Bb4–B4 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#4_vl2_rr1 | ring | 1 ms | 4 | 23 | 2.3 dB ✓ | 0.1 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | -0.0 dB ✓ |
| mf Bb4 | Bb4–B4 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#4_vl3_rr1 | ring | 1 ms | 4 | 8 | 1.4 dB ✓ | 0.2 dB ✓ | +0.6 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| ff Bb4 | Bb4–B4 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#4_vl4_rr1 | ring | 0 ms | 4 | 11 | 2.0 dB ✓ | 0.2 dB ✓ | +1.2 cents ✓ | no vibrato | no vibrato | 3.8 dB ✓ | – | +0.0 dB ✓ |
| pp C5 | C5–Db5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C5_vl2_rr1 | ring | 0 ms | 1 | 22 | 1.5 dB ✓ | 0.2 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | -0.0 dB ✓ |
| mf C5 | C5–Db5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C5_vl3_rr1 | ring | 0 ms | 4 | 8 | 2.4 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.0 dB ✓ |
| ff C5 | C5–Db5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C5_vl4_rr1 | ring | 0 ms | 6 | 9 | 3.0 dB ✗ | 0.2 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | -0.0 dB ✓ |
| pp D5 | D5–Eb5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D5_vl2_rr1 | ring | 0 ms | 1 | 26 | 1.6 dB ✓ | 0.2 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| mf D5 | D5–Eb5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D5_vl3_rr1 | ring | 0 ms | 4 | 7 | 1.9 dB ✓ | 0.6 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | +0.0 dB ✓ |
| ff D5 | D5–Eb5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D5_vl4_rr1 | ring | 0 ms | 4 | 7 | 2.1 dB ✓ | 0.6 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | -0.0 dB ✓ |
| pp E5 | E5–F5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E5_vl2_rr1 | ring | 0 ms | 1 | 30 | 1.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 3.6 dB ✓ | – | -0.0 dB ✓ |
| mf E5 | E5–F5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E5_vl3_rr1 | ring | 0 ms | 4 | 5 | 2.0 dB ✓ | 0.2 dB ✓ | +0.9 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| ff E5 | E5–F5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E5_vl4_rr1 | ring | 0 ms | 4 | 6 | 2.6 dB ✓ | 0.1 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | -0.0 dB ✓ |
| pp Gb5 | Gb5–G5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#5_vl2_rr1 | ring | 2 ms | 1 | 17 | 1.3 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | -0.0 dB ✓ |
| mf Gb5 | Gb5–G5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#5_vl3_rr1 | ring | 1 ms | 4 | 5 | 2.7 dB ✓ | 0.2 dB ✓ | -1.0 cents ✓ | no vibrato | no vibrato | 5.5 dB ✓* | – | -0.0 dB ✓ |
| ff Gb5 | Gb5–G5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#5_vl4_rr1 | ring | 0 ms | 4 | 7 | 2.8 dB ✓ | 0.5 dB ✓ | +1.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | -0.0 dB ✓ |
| pp Ab5 | Ab5–A5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#5_vl2_rr1 | ring | 4 ms | 4 | 3 | 1.8 dB ✓ | 0.6 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| mf Ab5 | Ab5–A5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#5_vl3_rr1 | ring | 3 ms | 4 | 4 | 2.5 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | -0.0 dB ✓ |
| ff Ab5 | Ab5–A5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#5_vl4_rr1 | ring | 2 ms | 4 | 4 | 2.7 dB ✓ | 0.1 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | -0.0 dB ✓ |
| pp Bb5 | Bb5–B5 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#5_vl2_rr1 | ring | 3 ms | 4 | 5 | 2.2 dB ✓ | 0.2 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 4.1 dB ✓* | – | +0.0 dB ✓ |
| mf Bb5 | Bb5–B5 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#5_vl3_rr1 | ring | 0 ms | 4 | 4 | 2.9 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | +0.0 dB ✓ |
| ff Bb5 | Bb5–B5 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#5_vl4_rr1 | ring | 0 ms | 4 | 5 | 3.3 dB ✗ | 0.7 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | -0.0 dB ✓ |
| pp C6 | C6–Db6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C6_vl2_rr1 | ring | 0 ms | 1 | 13 | 1.9 dB ✓ | 0.2 dB ✓ | +1.9 cents ✓ | no vibrato | no vibrato | 4.2 dB ✓* | – | -0.0 dB ✓ |
| mf C6 | C6–Db6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C6_vl3_rr1 | ring | 0 ms | 4 | 4 | 1.6 dB ✓ | 0.2 dB ✓ | +0.7 cents ✓ | no vibrato | no vibrato | 5.0 dB ✓* | – | +0.0 dB ✓ |
| ff C6 | C6–Db6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C6_vl4_rr1 | ring | 0 ms | 4 | 5 | 1.9 dB ✓ | 0.5 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 4.4 dB ✓* | – | +0.0 dB ✓ |
| pp D6 | D6–Eb6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D6_vl2_rr1 | ring | 0 ms | 1 | 13 | 2.0 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | -0.0 dB ✓ |
| mf D6 | D6–Eb6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D6_vl3_rr1 | ring | 0 ms | 4 | 3 | 1.9 dB ✓ | 0.7 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | -0.0 dB ✓ |
| ff D6 | D6–Eb6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D6_vl4_rr1 | ring | 0 ms | 4 | 4 | 2.3 dB ✓ | 0.7 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | -0.0 dB ✓ |
| pp E6 | E6–F6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E6_vl2_rr1 | ring | 0 ms | 4 | 2 | 1.0 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | -0.0 dB ✓ |
| mf E6 | E6–F6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E6_vl3_rr1 | ring | 0 ms | 4 | 3 | 1.3 dB ✓ | 0.5 dB ✓ | +1.6 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | +0.0 dB ✓ |
| ff E6 | E6–F6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E6_vl4_rr1 | ring | 0 ms | 4 | 3 | 2.2 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | -0.0 dB ✓ |
| pp Gb6 | Gb6–G6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#6_vl2_rr1 | ring | 0 ms | 4 | 2 | 0.8 dB ✓ | 0.1 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | -0.0 dB ✓ |
| mf Gb6 | Gb6–G6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#6_vl3_rr1 | ring | 0 ms | 4 | 2 | 1.5 dB ✓ | 0.3 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | -0.0 dB ✓ |
| ff Gb6 | Gb6–G6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#6_vl4_rr1 | ring | 0 ms | 4 | 2 | 1.4 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| pp Ab6 | Ab6–A6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#6_vl2_rr1 | ring | 2 ms | 1 | 9 | 1.7 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | -0.0 dB ✓ |
| mf Ab6 | Ab6–A6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#6_vl3_rr1 | ring | 0 ms | 4 | 3 | 1.8 dB ✓ | 0.5 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | -0.0 dB ✓ |
| ff Ab6 | Ab6–A6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#6_vl4_rr1 | ring | 0 ms | 4 | 3 | 1.5 dB ✓ | 0.5 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| pp Bb6 | Bb6–B6 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_A#6_vl2_rr1 | ring | 0 ms | 1 | 10 | 1.4 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | -0.0 dB ✓ |
| mf Bb6 | Bb6–B6 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_A#6_vl3_rr1 | ring | 0 ms | 4 | 2 | 2.4 dB ✓ | 0.6 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | -0.0 dB ✓ |
| ff Bb6 | Bb6–B6 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_A#6_vl4_rr1 | ring | 0 ms | 8 | 2 | 3.2 dB ✗ | 0.8 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | +0.0 dB ✓ |
| pp C7 | C7–Db7 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_C7_vl2_rr1 | ring | 2 ms | 1 | 7 | 1.8 dB ✓ | 0.4 dB ✓ | +1.4 cents ✓ | no vibrato | no vibrato | 3.0 dB ✓ | – | -0.0 dB ✓ |
| mf C7 | C7–Db7 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_C7_vl3_rr1 | ring | 0 ms | 4 | 2 | 1.1 dB ✓ | 0.7 dB ✓ | -2.1 cents ✗ | no vibrato | no vibrato | 3.2 dB ✓ | – | +0.0 dB ✓ |
| ff C7 | C7–Db7 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_C7_vl4_rr1 | ring | 0 ms | 4 | 2 | 1.7 dB ✓ | 0.5 dB ✓ | -2.7 cents ✗ | no vibrato | no vibrato | 3.6 dB ✓ | – | -0.0 dB ✓ |
| pp D7 | D7–Eb7 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_D7_vl2_rr1 | ring | 0 ms | 16 | 2 | 4.6 dB ✗ | 0.3 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 5.2 dB ✗ | – | -0.0 dB ✓ |
| mf D7 | D7–Eb7 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_D7_vl3_rr1 | ring | 0 ms | 4 | 2 | 2.0 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 4.0 dB ✓ | – | +0.0 dB ✓ |
| ff D7 | D7–Eb7 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_D7_vl4_rr1 | ring | 0 ms | 4 | 2 | 2.7 dB ✓ | 0.4 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | -0.0 dB ✓ |
| pp E7 | E7–F7 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_E7_vl2_rr1 | ring | 0 ms | 1 | 7 | 1.5 dB ✓ | 0.3 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | – | -0.0 dB ✓ |
| mf E7 | E7–F7 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_E7_vl3_rr1 | ring | 0 ms | 4 | 1 | 1.0 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | +0.0 dB ✓ |
| ff E7 | E7–F7 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_E7_vl4_rr1 | ring | 0 ms | 4 | 2 | 1.0 dB ✓ | 0.3 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| pp Gb7 | Gb7–G7 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_F#7_vl2_rr1 | ring | 0 ms | 4 | 1 | 2.5 dB ✓ | 0.2 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| mf Gb7 | Gb7–G7 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_F#7_vl3_rr1 | ring | 0 ms | 4 | 1 | 0.7 dB ✓ | 0.3 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| ff Gb7 | Gb7–G7 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_F#7_vl4_rr1 | ring | 0 ms | 4 | 2 | 1.1 dB ✓ | 0.3 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 5.8 dB ✓* | – | -0.0 dB ✓ |
| pp Ab7 | Ab7–A7 | 0.00–0.45 (checked at 0.25) | JHPiano_NoSus_Close_G#7_vl2_rr1 | ring | 0 ms | 8 | 2 | 0.6 dB ✓ | 0.2 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| mf Ab7 | Ab7–A7 | 0.30–0.80 (checked at 0.55) | JHPiano_NoSus_Close_G#7_vl3_rr1 | ring | 0 ms | 4 | 0 | 2.7 dB ✓ | 0.9 dB ✓ | -0.8 cents ✓ | no vibrato | no vibrato | 3.7 dB ✓ | – | -0.0 dB ✓ |
| ff Ab7 | Ab7–A7 | 0.65–1.00 (checked at 0.90) | JHPiano_NoSus_Close_G#7_vl4_rr1 | ring | 0 ms | 6 | 0 | 2.8 dB ✓ | 0.9 dB ✓ | -1.2 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.1 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 6.0 dB | 5.9 dB ✓ |
| pp | 6.0 dB | 6.0 dB ✓ |

Capped: these zones play short of their level, either because their sound is too quiet at amp 1 even boosted the most, +12 dB (their amp stays at 1), or because the zone at their keys in the next louder layer plays short, and no zone plays louder than that one at the same velocity. The ceiling is the loudest the zone may play, its peak at gain 1 and velocity 0.9.

| Zone | Ceiling | Short by |
|---|---|---|
| ff E1 | -6.8 dBFS | 1.0 dB |

## Made

The instrument plays a zone on every key, 255 in all (T19.10, T19.11), each made from smooth curves over the keys alone, one per layer, fitted from all 126 notes the recordings give. A made zone's overtones are partials: each starts between the model's level and its own curve's, and falls as its curves do. It plays no attack noise (T19.13); its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise and 3 dB of loudness. Fitted zones → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| pp | 19 → 0 | 21 → 1 | 24 → 1 | 17 → 30 | 20 → 0 |
| mf | 17 → 1 | 25 → 5 | 12 → 3 | 28 → 35 | 17 → 0 |
| ff | 16 → 1 | 26 → 2 | 15 → 2 | 25 → 33 | 14 → 0 |

A made zone's loudness lies 1.3 dB from that of the recording whose zone played its key before, at the median, and 6.9 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp Bb0 | -10.4 dB | – | -30.0 dB | -18.4 dB | 19.6 dB |
| mf Bb0 | -6.7 dB | – | -25.2 dB | -17.8 dB | 18.4 dB |
| ff Bb0 | -21.7 dB | – | -24.6 dB | -14.9 dB | 2.9 dB |
| pp C1 | -18.1 dB | – | -30.0 dB | -18.4 dB | 11.9 dB |
| mf C1 | -22.5 dB | -10.2 dB | -25.2 dB | -17.8 dB | 7.7 dB |
| ff C1 | -19.3 dB | -10.8 dB | -24.6 dB | -14.9 dB | 5.3 dB |
| pp D1 | -24.2 dB | – | -30.0 dB | -18.4 dB | 5.8 dB |
| mf D1 | -23.1 dB | -8.1 dB | -25.2 dB | -17.8 dB | 9.7 dB |
| ff D1 | -13.0 dB | 14.0 dB | -24.6 dB | -14.9 dB | 28.9 dB |
| pp E1 | -12.4 dB | – | -30.0 dB | -18.4 dB | 17.6 dB |
| mf E1 | -23.2 dB | -6.9 dB | -25.2 dB | -17.8 dB | 11.0 dB |
| ff E1 | -21.7 dB | -8.0 dB | -24.6 dB | -14.9 dB | 6.9 dB |
| pp Gb1 | -3.8 dB | – | -30.0 dB | -18.4 dB | 26.2 dB |
| mf Gb1 | -19.1 dB | – | -25.2 dB | -17.8 dB | 6.0 dB |
| ff Gb1 | -21.1 dB | 2.1 dB | -24.6 dB | -14.9 dB | 17.0 dB |
| pp Ab1 | -15.7 dB | – | -30.0 dB | -18.4 dB | 14.3 dB |
| mf Ab1 | -13.7 dB | 5.2 dB | -25.2 dB | -17.8 dB | 23.0 dB |
| ff Ab1 | -11.0 dB | 5.3 dB | -24.6 dB | -14.9 dB | 20.2 dB |
| pp Bb1 | -17.0 dB | – | -30.0 dB | -18.4 dB | 13.0 dB |
| mf Bb1 | -20.5 dB | -8.3 dB | -25.2 dB | -17.8 dB | 9.5 dB |
| ff Bb1 | -9.7 dB | 0.5 dB | -24.6 dB | -14.9 dB | 15.4 dB |
| pp C2 | -15.8 dB | – | -30.0 dB | -18.4 dB | 14.2 dB |
| mf C2 | -15.8 dB | -9.2 dB | -25.2 dB | -17.8 dB | 9.4 dB |
| ff C2 | -16.2 dB | -8.9 dB | -24.6 dB | -14.9 dB | 8.4 dB |
| pp D2 | -17.4 dB | – | -30.0 dB | -18.4 dB | 12.6 dB |
| mf D2 | -20.3 dB | -9.6 dB | -25.2 dB | -17.8 dB | 8.2 dB |
| ff D2 | -18.9 dB | -8.6 dB | -24.6 dB | -14.9 dB | 6.4 dB |
| pp E2 | -20.2 dB | – | -30.0 dB | -18.4 dB | 9.8 dB |
| mf E2 | -21.7 dB | -13.8 dB | -25.2 dB | -17.8 dB | 4.0 dB |
| ff E2 | -18.9 dB | -10.0 dB | -24.6 dB | -14.9 dB | 5.7 dB |
| pp Gb2 | -24.1 dB | – | -30.0 dB | -18.4 dB | 5.9 dB |
| mf Gb2 | -22.8 dB | -17.8 dB | -25.2 dB | -17.8 dB | 2.4 dB |
| ff Gb2 | -22.8 dB | -19.1 dB | -24.6 dB | -14.9 dB | 1.8 dB |
| pp Ab2 | -23.0 dB | – | -30.0 dB | -18.4 dB | 7.0 dB |
| mf Ab2 | -23.0 dB | -15.7 dB | -25.2 dB | -17.8 dB | 2.2 dB |
| ff Ab2 | -23.2 dB | -11.9 dB | -24.6 dB | -14.9 dB | 3.0 dB |
| pp Bb2 | -27.1 dB | – | -30.0 dB | -18.4 dB | 2.9 dB |
| pp C3 | -19.7 dB | – | -30.0 dB | -18.4 dB | 10.3 dB |
| mf C3 | -20.2 dB | -20.7 dB | -25.2 dB | -17.8 dB | 4.9 dB |
| ff C3 | -20.6 dB | -17.2 dB | -24.6 dB | -14.9 dB | 4.0 dB |
| pp D3 | -24.5 dB | -2.9 dB | -30.0 dB | -18.4 dB | 15.6 dB |
| mf D3 | -23.3 dB | -2.0 dB | -25.2 dB | -17.8 dB | 15.8 dB |
| ff D3 | -22.0 dB | -14.1 dB | -24.6 dB | -14.9 dB | 2.6 dB |
| pp E3 | -23.6 dB | – | -30.0 dB | -18.4 dB | 6.4 dB |
| mf E3 | -20.9 dB | -19.0 dB | -25.2 dB | -17.8 dB | 4.3 dB |
| ff E3 | -20.0 dB | -15.7 dB | -24.6 dB | -14.9 dB | 4.6 dB |
| pp Gb3 | -23.8 dB | – | -30.0 dB | -18.4 dB | 6.2 dB |
| mf Gb3 | -24.4 dB | -24.7 dB | -25.2 dB | -17.8 dB | 0.7 dB |
| ff Gb3 | -23.4 dB | -18.7 dB | -24.6 dB | -14.9 dB | 1.2 dB |
| pp Ab3 | -24.1 dB | – | -30.0 dB | -18.4 dB | 5.9 dB |
| mf Ab3 | -23.9 dB | -17.9 dB | -25.2 dB | -17.8 dB | 1.3 dB |
| ff Ab3 | -22.1 dB | -19.0 dB | -24.6 dB | -14.9 dB | 2.5 dB |
| pp Bb3 | -20.1 dB | – | -30.0 dB | -18.4 dB | 9.9 dB |
| mf Bb3 | -16.6 dB | -21.6 dB | -25.2 dB | -17.8 dB | 8.6 dB |
| ff Bb3 | -18.0 dB | -19.2 dB | -24.6 dB | -14.9 dB | 6.6 dB |
| pp C4 | -23.5 dB | -5.1 dB | -30.0 dB | -18.4 dB | 13.3 dB |
| mf C4 | -25.1 dB | -20.0 dB | -25.2 dB | -17.8 dB | 0.0 dB |
| ff C4 | -23.9 dB | -13.5 dB | -24.6 dB | -14.9 dB | 1.4 dB |
| ff D4 | -27.7 dB | -14.2 dB | -24.6 dB | -14.9 dB | 0.8 dB |
| ff E4 | -27.7 dB | -14.6 dB | -24.6 dB | -14.9 dB | 0.3 dB |
| pp Gb4 | -31.0 dB | -15.2 dB | -30.0 dB | -18.4 dB | 3.2 dB |
| mf Gb4 | -26.8 dB | -17.8 dB | -25.2 dB | -17.8 dB | 0.1 dB |
| ff Gb4 | -25.3 dB | -14.9 dB | -24.6 dB | -14.9 dB | 0.1 dB |
| pp Bb4 | -33.9 dB | -13.7 dB | -30.0 dB | -18.4 dB | 4.8 dB |
| mf Bb4 | -31.1 dB | -12.4 dB | -25.2 dB | -17.8 dB | 5.5 dB |
| ff Bb4 | -32.1 dB | -11.7 dB | -24.6 dB | -14.9 dB | 3.2 dB |
| pp C5 | -33.0 dB | -10.1 dB | -30.0 dB | -18.4 dB | 8.3 dB |
| mf D5 | -35.3 dB | -16.1 dB | -25.2 dB | -17.8 dB | 1.8 dB |
| mf E5 | -35.4 dB | -17.3 dB | -25.2 dB | -17.8 dB | 0.5 dB |
| ff E5 | -30.8 dB | -13.5 dB | -24.6 dB | -14.9 dB | 1.5 dB |
| pp Gb5 | -38.1 dB | -17.1 dB | -30.0 dB | -18.4 dB | 1.4 dB |
| pp Ab5 | -34.7 dB | -13.2 dB | -30.0 dB | -18.4 dB | 5.3 dB |
| mf Ab5 | -32.6 dB | -9.2 dB | -25.2 dB | -17.8 dB | 8.7 dB |
| ff Ab5 | -29.8 dB | -9.6 dB | -24.6 dB | -14.9 dB | 5.3 dB |
| pp Bb5 | -29.1 dB | -1.7 dB | -30.0 dB | -18.4 dB | 16.7 dB |
| mf Bb5 | -29.8 dB | -16.4 dB | -25.2 dB | -17.8 dB | 1.4 dB |
| pp C6 | -35.3 dB | -12.1 dB | -30.0 dB | -18.4 dB | 6.4 dB |
| mf C6 | -25.2 dB | -6.7 dB | -25.2 dB | -17.8 dB | 11.1 dB |
| ff C6 | -28.9 dB | -12.4 dB | -24.6 dB | -14.9 dB | 2.5 dB |
| pp D6 | -37.7 dB | -13.2 dB | -30.0 dB | -18.4 dB | 5.3 dB |
| mf D6 | -33.1 dB | -10.9 dB | -25.2 dB | -17.8 dB | 7.0 dB |
| ff D6 | -28.2 dB | -8.4 dB | -24.6 dB | -14.9 dB | 6.5 dB |
| mf Bb6 | -20.8 dB | -13.5 dB | -25.2 dB | -17.8 dB | 4.4 dB |
| ff Bb6 | -22.0 dB | -15.4 dB | -24.6 dB | -14.9 dB | 2.6 dB |
| mf C7 | -22.7 dB | -19.3 dB | -25.2 dB | -17.8 dB | 2.5 dB |
| ff Ab7 | -20.9 dB | -20.8 dB | -24.6 dB | -14.9 dB | 3.7 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp Bb0 | 2.9 dB | 1.3 dB | -4.0 cents | 2.5 dB |
| mf Bb0 | 2.2 dB | 0.9 dB | -0.1 cents | 0.9 dB |
| ff Bb0 | 0.6 dB | 0.9 dB | +0.0 cents | 1.5 dB |
| pp C1 | 0.4 dB | 1.1 dB | -0.0 cents | 1.3 dB |
| mf C1 | 0.3 dB | 0.8 dB | -0.0 cents | 1.2 dB |
| ff C1 | 0.4 dB | 0.8 dB | -0.0 cents | 1.0 dB |
| pp D1 | 0.3 dB | 0.9 dB | -0.1 cents | 1.9 dB |
| mf D1 | 0.5 dB | 0.5 dB | +0.0 cents | 2.2 dB |
| ff D1 | 2.9 dB | 0.6 dB | -0.2 cents | 1.5 dB |
| pp E1 | 1.6 dB | 0.9 dB | +0.4 cents | 2.7 dB |
| mf E1 | 0.4 dB | 0.8 dB | +0.0 cents | 2.4 dB |
| ff E1 | 0.4 dB | 0.7 dB | +0.0 cents | 2.4 dB |
| pp Gb1 | 2.5 dB | 0.7 dB | -0.3 cents | 0.6 dB |
| mf Gb1 | 1.4 dB | 0.4 dB | +0.1 cents | 1.9 dB |
| ff Gb1 | 1.7 dB | 0.4 dB | -0.1 cents | 0.9 dB |
| pp Ab1 | 1.2 dB | 0.4 dB | -0.1 cents | 1.1 dB |
| mf Ab1 | 2.0 dB | 0.4 dB | -0.1 cents | 0.8 dB |
| ff Ab1 | 3.0 dB | 0.4 dB | +0.0 cents | 0.5 dB |
| pp Bb1 | 1.1 dB | 0.6 dB | +0.1 cents | 0.8 dB |
| mf Bb1 | 0.4 dB | 0.4 dB | +0.1 cents | 0.7 dB |
| ff Bb1 | 3.1 dB | 0.4 dB | +0.1 cents | 1.0 dB |
| pp C2 | 0.5 dB | 0.5 dB | +0.1 cents | 0.7 dB |
| mf C2 | 0.4 dB | 0.4 dB | -0.0 cents | 1.0 dB |
| ff C2 | 0.5 dB | 0.4 dB | +0.0 cents | 2.0 dB |
| pp D2 | 2.3 dB | 1.3 dB | – | 2.9 dB |
| mf D2 | 0.4 dB | 0.7 dB | -0.0 cents | 1.5 dB |
| ff D2 | 0.7 dB | 0.6 dB | -0.1 cents | 1.8 dB |
| pp E2 | 0.4 dB | 0.5 dB | -0.0 cents | 1.0 dB |
| mf E2 | 0.3 dB | 0.6 dB | +0.1 cents | 1.4 dB |
| ff E2 | 0.4 dB | 0.5 dB | -0.0 cents | 1.2 dB |
| pp Gb2 | 0.4 dB | 0.3 dB | +0.0 cents | 1.3 dB |
| mf Gb2 | 0.2 dB | 0.3 dB | -0.1 cents | 1.4 dB |
| ff Gb2 | 0.1 dB | 0.3 dB | -0.0 cents | 1.8 dB |
| pp Ab2 | 0.4 dB | 0.3 dB | -0.2 cents | 1.3 dB |
| mf Ab2 | 0.2 dB | 0.2 dB | -0.0 cents | 0.8 dB |
| ff Ab2 | 0.1 dB | 0.2 dB | +0.0 cents | 1.4 dB |
| pp Bb2 | 0.3 dB | 0.4 dB | -0.0 cents | 1.8 dB |
| mf Bb2 | 0.1 dB | 0.2 dB | -0.0 cents | 0.8 dB |
| ff Bb2 | 0.1 dB | 0.2 dB | +0.0 cents | 2.0 dB |
| pp C3 | 0.2 dB | 0.3 dB | +0.0 cents | 1.5 dB |
| mf C3 | 0.1 dB | 0.2 dB | +0.0 cents | 1.5 dB |
| ff C3 | 0.1 dB | 0.2 dB | -0.1 cents | 1.0 dB |
| pp D3 | 0.0 dB | 0.1 dB | -0.1 cents | 1.6 dB |
| mf D3 | 0.1 dB | 0.1 dB | -0.1 cents | 1.5 dB |
| ff D3 | 0.1 dB | 0.1 dB | -0.0 cents | 1.7 dB |
| pp E3 | 0.4 dB | 0.3 dB | -0.0 cents | 2.1 dB |
| mf E3 | 0.2 dB | 0.3 dB | +0.0 cents | 0.9 dB |
| ff E3 | 0.2 dB | 0.3 dB | -0.1 cents | 1.4 dB |
| pp Gb3 | 0.2 dB | 0.3 dB | -0.0 cents | 3.2 dB |
| mf Gb3 | 0.2 dB | 0.2 dB | -0.0 cents | 1.1 dB |
| ff Gb3 | 0.1 dB | 0.2 dB | +0.0 cents | 2.6 dB |
| pp Ab3 | 0.2 dB | 0.1 dB | -0.0 cents | 0.3 dB |
| mf Ab3 | 0.3 dB | 0.4 dB | +0.0 cents | 1.5 dB |
| ff Ab3 | 0.1 dB | 0.2 dB | +0.0 cents | 2.5 dB |
| pp Bb3 | 0.2 dB | 0.2 dB | +0.0 cents | 0.9 dB |
| mf Bb3 | 0.1 dB | 0.3 dB | -0.2 cents | 2.2 dB |
| ff Bb3 | 0.1 dB | 0.2 dB | +0.0 cents | 1.9 dB |
| pp C4 | 0.2 dB | 0.2 dB | +0.3 cents | 7.7 dB |
| mf C4 | 0.1 dB | 0.2 dB | -0.1 cents | 2.4 dB |
| ff C4 | 0.3 dB | 0.1 dB | -0.0 cents | 2.4 dB |
| pp D4 | 0.2 dB | 0.1 dB | +0.2 cents | 6.1 dB |
| mf D4 | 0.1 dB | 0.1 dB | +0.0 cents | 5.5 dB |
| ff D4 | 0.1 dB | 0.1 dB | +0.1 cents | 5.4 dB |
| pp E4 | 0.1 dB | 0.1 dB | -0.0 cents | 4.1 dB |
| mf E4 | 0.0 dB | 0.1 dB | -0.0 cents | 2.7 dB |
| ff E4 | 0.1 dB | 0.2 dB | +0.0 cents | 3.1 dB |
| pp Gb4 | 0.1 dB | 0.1 dB | +0.0 cents | 5.2 dB |
| mf Gb4 | 0.1 dB | 0.2 dB | -0.0 cents | 4.4 dB |
| ff Gb4 | 0.1 dB | 0.2 dB | +0.0 cents | 5.5 dB |
| pp Ab4 | 0.1 dB | 0.1 dB | -0.1 cents | 7.0 dB |
| mf Ab4 | 0.1 dB | 0.1 dB | -0.0 cents | 4.5 dB |
| ff Ab4 | 0.1 dB | 0.1 dB | -0.0 cents | 2.5 dB |
| pp Bb4 | 0.1 dB | 0.1 dB | +0.0 cents | 8.2 dB |
| mf Bb4 | 0.0 dB | 0.1 dB | +0.0 cents | 4.3 dB |
| ff Bb4 | 0.1 dB | 0.1 dB | +0.0 cents | 3.5 dB |
| pp C5 | 0.2 dB | 0.1 dB | -0.2 cents | 4.1 dB |
| mf C5 | 0.1 dB | 0.1 dB | -0.1 cents | 4.7 dB |
| ff C5 | 0.1 dB | 0.1 dB | +0.0 cents | 4.2 dB |
| pp D5 | 0.3 dB | 0.1 dB | +0.0 cents | 2.8 dB |
| mf D5 | 0.1 dB | 0.1 dB | -0.0 cents | 3.5 dB |
| ff D5 | 0.1 dB | 0.0 dB | +0.1 cents | 3.2 dB |
| pp E5 | 0.1 dB | 0.1 dB | +0.0 cents | 4.4 dB |
| mf E5 | 0.1 dB | 0.1 dB | +0.0 cents | 5.3 dB |
| ff E5 | 0.1 dB | 0.0 dB | -0.1 cents | 3.7 dB |
| pp Gb5 | 0.2 dB | 0.1 dB | +0.2 cents | 2.3 dB |
| mf Gb5 | 0.1 dB | 0.0 dB | +0.1 cents | 5.6 dB |
| ff Gb5 | 0.1 dB | 0.1 dB | -0.0 cents | 5.0 dB |
| pp Ab5 | 0.1 dB | 0.0 dB | -0.0 cents | 6.1 dB |
| mf Ab5 | 0.1 dB | 0.0 dB | -0.2 cents | 5.4 dB |
| ff Ab5 | 0.1 dB | 0.0 dB | -0.3 cents | 4.3 dB |
| pp Bb5 | 0.2 dB | 0.0 dB | +0.0 cents | 7.3 dB |
| mf Bb5 | 0.1 dB | 0.1 dB | +0.0 cents | 5.5 dB |
| ff Bb5 | 0.1 dB | 0.0 dB | -0.1 cents | 5.2 dB |
| pp C6 | 1.0 dB | 0.1 dB | -0.0 cents | 5.4 dB |
| mf C6 | 0.2 dB | 0.1 dB | -0.0 cents | 8.4 dB |
| ff C6 | 0.2 dB | 0.1 dB | -0.2 cents | 4.7 dB |
| pp D6 | 0.9 dB | 0.0 dB | -0.1 cents | 2.8 dB |
| mf D6 | 0.1 dB | 0.0 dB | -0.0 cents | 3.8 dB |
| ff D6 | 0.1 dB | 0.0 dB | +0.0 cents | 3.7 dB |
| pp E6 | 0.0 dB | 0.0 dB | -0.0 cents | 2.2 dB |
| mf E6 | 0.1 dB | 0.1 dB | +0.0 cents | 1.4 dB |
| ff E6 | 0.1 dB | 0.1 dB | -0.0 cents | 1.0 dB |
| pp Gb6 | 0.1 dB | 0.1 dB | +0.0 cents | 1.2 dB |
| mf Gb6 | 0.2 dB | 0.1 dB | -0.0 cents | 2.9 dB |
| ff Gb6 | 0.3 dB | 0.1 dB | -0.2 cents | 2.8 dB |
| pp Ab6 | 1.2 dB | 0.2 dB | -0.1 cents | 2.8 dB |
| mf Ab6 | 0.3 dB | 0.4 dB | +0.2 cents | 3.7 dB |
| ff Ab6 | 0.4 dB | 0.3 dB | +0.8 cents | 1.8 dB |
| pp Bb6 | 1.6 dB | 0.3 dB | +0.1 cents | 1.0 dB |
| mf Bb6 | 0.7 dB | 0.5 dB | -0.7 cents | 4.0 dB |
| ff Bb6 | 0.7 dB | 0.7 dB | -0.9 cents | 5.2 dB |
| pp C7 | 1.4 dB | 0.3 dB | +0.9 cents | 3.9 dB |
| mf C7 | 0.4 dB | 0.4 dB | -0.6 cents | 3.0 dB |
| ff C7 | 0.3 dB | 0.4 dB | -1.1 cents | 4.4 dB |
| pp D7 | 1.1 dB | 0.3 dB | -0.9 cents | 3.5 dB |
| mf D7 | 0.5 dB | 0.3 dB | -1.0 cents | 3.4 dB |
| ff D7 | 0.5 dB | 0.3 dB | +0.2 cents | 2.0 dB |
| pp E7 | 1.8 dB | 0.2 dB | -0.3 cents | 5.7 dB |
| mf E7 | 0.2 dB | 0.2 dB | -0.7 cents | 4.5 dB |
| ff E7 | 0.3 dB | 0.2 dB | +0.5 cents | 1.9 dB |
| pp Gb7 | 0.7 dB | 0.1 dB | +0.1 cents | 4.1 dB |
| mf Gb7 | 0.2 dB | 0.2 dB | -0.4 cents | 5.3 dB |
| ff Gb7 | 0.4 dB | 0.2 dB | -0.8 cents | 6.9 dB |
| pp Ab7 | 1.6 dB | 0.2 dB | +0.4 cents | 4.0 dB |
| mf Ab7 | 2.5 dB | 1.1 dB | -0.0 cents | 4.7 dB |
| ff Ab7 | 3.0 dB | 1.2 dB | +1.3 cents | 3.8 dB |

## Misses

- **pp Bb0** (fits tried: 4 keyframes, 16 partials: 3.3 dB; 4 keyframes, 16 partials that may beat: 8.2 dB; 6 keyframes, 16 partials: 3.4 dB; 6 keyframes, 16 partials that may beat: 7.8 dB; 8 keyframes, 16 partials: 3.3 dB; 8 keyframes, 16 partials that may beat: 8.1 dB; 16 keyframes, 16 partials: 3.4 dB; 16 keyframes, 16 partials that may beat: 7.8 dB):
  - Overtones 3.3 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 92 % lies in the 16 overtones played as partials (3.4 dB on average; with their shared level exact, their attacks and decays come to 1.1 dB) and 8 % in the 2 the keyframes play (2.7 dB on average; with every frame's level exact, they come to 2.4 dB).
  - Level 2.4 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 17 % of the error lies in the first 0.2 s (+6.1 dB there on average), 32 % in the second half (-1.4 dB), and from frame to frame it changes by 1.1 dB. The ceiling misses too (1.3 dB): the measure reads this note's level no closer.
  - Pitch -4.1 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix. The ceiling misses too (-4.0 cents): the measure reads this note's pitch no closer.
- **ff Bb0** (fits tried: 4 keyframes, 32 partials: 3.9 dB; 4 keyframes, 32 partials that may beat: 3.4 dB; 6 keyframes, 38 partials: 3.6 dB; 6 keyframes, 38 partials that may beat: 2.8 dB):
  - Level 1.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 21 % of the error lies in the first 0.2 s (+3.3 dB there on average), 31 % in the second half (-0.2 dB), and from frame to frame it changes by 1.3 dB.
- **pp C1** (fits tried: 4 keyframes, 27 partials: 0.8 dB; 4 keyframes, 27 partials that may beat: 0.7 dB):
  - Level 1.4 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 9 % of the error lies in the first 0.2 s (-1.0 dB there on average), 49 % in the second half (-0.3 dB), and from frame to frame it changes by 2.4 dB. The ceiling misses too (1.1 dB): the measure reads this note's level no closer.
- **pp D1** (fits tried: 4 keyframes, 32 partials: 1.2 dB; 4 keyframes, 32 partials that may beat: 0.8 dB):
  - Level 1.3 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 10 % of the error lies in the first 0.2 s (-0.7 dB there on average), 45 % in the second half (-0.6 dB), and from frame to frame it changes by 2.0 dB.
- **ff D1** (fits tried: 4 keyframes, 32 partials: 3.0 dB; 4 keyframes, 32 partials that may beat: 2.6 dB):
  - Overtones 3.4 dB (target 3 dB): the keyframes. The spectrum changes faster than 4 keyframes morphed linearly follow. Of the error, 27 % lies in the 32 overtones played as partials (1.6 dB on average; with their shared level exact, their attacks and decays come to 3.4 dB) and 73 % in the 57 the keyframes play (5.9 dB on average; with every frame's level exact, they come to 3.3 dB).
  - Level 1.3 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 8 % of the error lies in the first 0.2 s (-1.1 dB there on average), 45 % in the second half (-0.8 dB), and from frame to frame it changes by 2.4 dB.
- **pp E1** (fits tried: 4 keyframes, 16 partials: 3.8 dB; 4 keyframes, 16 partials that may beat: 3.5 dB; 6 keyframes, 16 partials: 3.8 dB; 6 keyframes, 16 partials that may beat: 3.5 dB; 8 keyframes, 16 partials: 3.8 dB; 8 keyframes, 16 partials that may beat: 3.5 dB; 16 keyframes, 16 partials: 3.8 dB; 16 keyframes, 16 partials that may beat: 3.5 dB):
  - Overtones 3.4 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 100 % lies in the 16 overtones played as partials (3.4 dB on average; with their shared level exact, their attacks and decays come to 1.0 dB) and 0 % in the 1 the keyframes play (3.2 dB on average; with every frame's level exact, they come to 2.1 dB).
- **pp Gb1** (fits tried: 4 keyframes, 7 partials: 3.1 dB; 4 keyframes, 7 partials that may beat: 3.1 dB; 6 keyframes, 7 partials: 3.1 dB; 6 keyframes, 7 partials that may beat: 3.1 dB; 8 keyframes, 7 partials: 3.1 dB; 8 keyframes, 7 partials that may beat: 3.1 dB; 16 keyframes, 7 partials: 3.1 dB; 16 keyframes, 7 partials that may beat: 3.1 dB):
  - Overtones 3.0 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 100 % lies in the 7 overtones played as partials (3.0 dB on average; with their shared level exact, their attacks and decays come to 1.0 dB) and 0 % in the 1 the keyframes play (15.6 dB on average; with every frame's level exact, they come to 2.2 dB).
- **ff Bb1** (fits tried: 4 keyframes, 32 partials: 4.5 dB; 4 keyframes, 32 partials that may beat: 3.7 dB; 6 keyframes, 57 partials: 4.5 dB; 6 keyframes, 57 partials that may beat: 3.7 dB; 8 keyframes, 57 partials: 4.5 dB; 8 keyframes, 57 partials that may beat: 3.7 dB; 16 keyframes, 57 partials: 4.5 dB; 16 keyframes, 57 partials that may beat: 3.7 dB):
  - Overtones 3.6 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 99 % lies in the 57 overtones played as partials (3.6 dB on average; with their shared level exact, their attacks and decays come to 10.2 dB) and 1 % in the 15 the keyframes play (6.1 dB on average; with every frame's level exact, they come to 2.5 dB).
- **pp D2** (fits tried: 4 keyframes, 14 partials: 3.7 dB; 4 keyframes, 14 partials that may beat: 5.5 dB; 6 keyframes, 14 partials: 3.8 dB; 6 keyframes, 14 partials that may beat: 5.5 dB; 8 keyframes, 14 partials: 4.5 dB; 8 keyframes, 14 partials that may beat: 5.4 dB; 16 keyframes, 14 partials: 4.0 dB; 16 keyframes, 14 partials that may beat: 5.4 dB):
  - Overtones 3.7 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 95 % lies in the 14 overtones played as partials (3.6 dB on average; with their shared level exact, their attacks and decays come to 1.4 dB) and 5 % in the 3 the keyframes play (9.4 dB on average; with every frame's level exact, they come to 2.6 dB).
  - Level 4.0 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 23 % of the error lies in the first 0.2 s (+13.8 dB there on average), 22 % in the second half (-1.7 dB), and from frame to frame it changes by 0.8 dB. The ceiling misses too (1.3 dB): the measure reads this note's level no closer.
- **pp E4** (fits tried: 4 keyframes, 7 partials: 2.7 dB; 4 keyframes, 7 partials that may beat: 1.4 dB):
  - Noise bands 5.9 dB (target 4 dB, ceiling 4.1 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **ff C5** (fits tried: 4 keyframes, 9 partials: 3.8 dB; 4 keyframes, 9 partials that may beat: 3.0 dB; 6 keyframes, 9 partials: 3.8 dB; 6 keyframes, 9 partials that may beat: 3.0 dB; 8 keyframes, 9 partials: 3.8 dB; 8 keyframes, 9 partials that may beat: 3.0 dB; 16 keyframes, 9 partials: 3.8 dB; 16 keyframes, 9 partials that may beat: 3.0 dB):
  - Overtones 3.0 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 97 % lies in the 9 overtones played as partials (2.9 dB on average; with their shared level exact, their attacks and decays come to 3.6 dB) and 3 % in the 4 the keyframes play (11.0 dB on average; with every frame's level exact, they come to 2.4 dB).
- **ff Bb5** (fits tried: 4 keyframes, 5 partials: 3.1 dB; 4 keyframes, 5 partials that may beat: 2.9 dB):
  - Overtones 3.3 dB (target 3 dB): the partials' shape. Each has one attack and one exponential decay, or two meeting at a knee, or a beat with one other sine, so an overtone that beats with more than one or swells again otherwise can't follow. Of the error, 77 % lies in the 5 overtones played as partials (2.6 dB on average; with their shared level exact, their attacks and decays come to 2.4 dB) and 23 % in the 4 the keyframes play (20.4 dB on average; with every frame's level exact, they come to 1.9 dB).
- **ff Bb6** (fits tried: 4 keyframes, 2 partials: 3.5 dB; 4 keyframes, 2 partials that may beat: 3.2 dB; 6 keyframes, 2 partials: 3.5 dB; 6 keyframes, 2 partials that may beat: 3.2 dB; 8 keyframes, 2 partials: 3.4 dB; 8 keyframes, 2 partials that may beat: 3.2 dB; 16 keyframes, 2 partials: 3.4 dB; 16 keyframes, 2 partials that may beat: 3.2 dB; 8 keyframes, 2 partials that may beat, fine tables: 3.2 dB):
  - Overtones 3.2 dB (target 3 dB): the keyframes' tuning. They play every overtone at its harmonic place, and the partials, at most 64, take only the strongest of a stretched string's overtones the measure hears for 0.2 s or more, so the rest play out of tune: overtone 4 lies 130 cents above where the keyframes play it. Of the error, 38 % lies in the 2 overtones played as partials (1.5 dB on average; with their shared level exact, their attacks and decays come to 1.4 dB) and 62 % in the 2 the keyframes play (9.1 dB on average; with every frame's level exact, they come to 2.0 dB).
- **mf C7** (fits tried: 4 keyframes, 2 partials: 1.5 dB; 4 keyframes, 2 partials that may beat: 1.1 dB):
  - Pitch -2.1 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix.
- **ff C7** (fits tried: 4 keyframes, 2 partials: 1.9 dB; 4 keyframes, 2 partials that may beat: 1.7 dB):
  - Pitch -2.7 cents (target 2 cents): the keyframes' tuning. The pitch is read from the first 12 overtones where the string's stretch puts them, and the keyframes play overtone 4 at its harmonic place, 143 cents under its own.
- **pp D7** (fits tried: 4 keyframes, 2 partials: 4.6 dB; 4 keyframes, 2 partials that may beat: 4.6 dB; 6 keyframes, 2 partials: 4.6 dB; 6 keyframes, 2 partials that may beat: 4.6 dB; 8 keyframes, 2 partials: 4.6 dB; 8 keyframes, 2 partials that may beat: 4.6 dB; 16 keyframes, 2 partials: 4.6 dB; 16 keyframes, 2 partials that may beat: 4.6 dB; 16 keyframes, 2 partials, fine tables: 4.6 dB):
  - Overtones 4.6 dB (target 3 dB): the keyframes' tuning. They play every overtone at its harmonic place, and the partials, at most 64, take only the strongest of a stretched string's overtones the measure hears for 0.2 s or more, so the rest play out of tune: overtone 6 lies 357 cents above where the keyframes play it. Of the error, 24 % lies in the 2 overtones played as partials (1.6 dB on average; with their shared level exact, their attacks and decays come to 1.2 dB) and 76 % in the 4 the keyframes play (11.9 dB on average; with every frame's level exact, they come to 0.7 dB).
  - Noise bands 5.2 dB (target 4 dB, ceiling 3.5 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **pp Gb4**: Noise bands 4.7 dB (target 4 dB, ceiling 5.2 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf Gb5**: Noise bands 5.5 dB (target 4 dB, ceiling 5.6 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp Bb5**: Noise bands 4.1 dB (target 4 dB, ceiling 7.3 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **pp C6**: Noise bands 4.2 dB (target 4 dB, ceiling 5.4 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **mf C6**: Noise bands 5.0 dB (target 4 dB, ceiling 8.4 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **ff C6**: Noise bands 4.4 dB (target 4 dB, ceiling 4.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **ff Gb7**: Noise bands 5.8 dB (target 4 dB, ceiling 6.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp Bb0 | Bb0 (29.1 Hz) | -18.4 dB | own levels | 3.44, 4.73, 5.36, 5.94, 6.28, 6.89, 7.33, 7.90 s | 6 | 28, 336, 9, 188 |
| mf Bb0 | Bb0 (29.1 Hz) | -19.2 dB | partials | 1.87, 4.23, 4.98, 10.90 s | 5 | 42, 108, 5, 89 |
| ff Bb0 | Bb0 (29.1 Hz) | -13.1 dB | – | 2.17, 3.07, 4.25, 5.19, 11.27, 16.46 s | 8 | 41, 32, 7, 176 |
| pp C1 | C1 (32.7 Hz) | -8.5 dB | keyframes, 10 % | 0.39, 0.75, 1.54, 3.30 s | 3 | 101, 143, 5, 145 |
| mf C1 | C1 (32.7 Hz) | -20.3 dB | – | 0.33, 1.85, 2.89, 4.09, 7.39, 10.62 s | 5, own level | 41, 276, 7, 243 |
| ff C1 | C1 (32.7 Hz) | -15.0 dB | – | 0.30, 1.45, 2.65, 3.55, 9.75, 13.53 s | 4 | 37, 115, 7, 192 |
| pp D1 | D1 (36.7 Hz) | -20.6 dB | – | 0.19, 0.56, 0.92, 2.11 s | 3 | 78, 53, 5, 139 |
| mf D1 | D1 (36.7 Hz) | -16.4 dB | – | 0.15, 0.79, 1.93, 2.69, 4.29, 6.38 s | 7, own level | 100, 139, 7, 411 |
| ff D1 | D1 (36.7 Hz) | -11.6 dB | partials | 0.11, 1.31, 6.17, 9.33 s | 8 | 84, 71, 5, 280 |
| pp E1 | E1 (41.2 Hz) | -23.7 dB | keyframes | 0.20, 0.82, 1.08, 1.18, 1.26, 1.38, 1.54, 1.72, 1.82, 1.90, 1.98, 2.22, 2.42, 2.48, 5.14, 6.56 s | 3, own level | 32, 339, 17, 153 |
| mf E1 | E1 (41.2 Hz) | -18.6 dB | – | 1.28, 1.80, 3.10, 4.82, 5.02, 5.98 s | 3, own level | 19, 223, 7, 205 |
| ff E1 | E1 (41.2 Hz) | 12.0 dB | keyframes, 10 % | 0.31, 2.47, 6.52, 8.58 s | 6, own level | 41, 106, 5, 251 |
| pp Gb1 | Gb1 (46.2 Hz) | -18.3 dB | own levels | 0.10, 0.37, 0.60, 0.71, 1.08, 1.55, 1.83, 3.98 s | 4, own level | 63, 391, 9, 108 |
| mf Gb1 | Gb1 (46.2 Hz) | -15.5 dB | – | 2.75, 5.65, 10.10, 15.38 s | 8 | 147, 144, 5, 362 |
| ff Gb1 | Gb1 (46.2 Hz) | 5.1 dB | keyframes, 10 % | 3.76, 6.40, 8.74, 13.11 s | 3 | 147, 47, 5, 383 |
| pp Ab1 | Ab1 (51.9 Hz) | -20.1 dB | – | 0.25, 0.45, 1.39, 4.67 s | 3 | 106, 248, 5, 214 |
| mf Ab1 | Ab1 (51.9 Hz) | -16.2 dB | partials | 0.10, 3.45, 4.51, 6.29 s | 7, own level | 79, 294, 5, 152 |
| ff Ab1 | Ab1 (51.9 Hz) | -10.5 dB | partials | 0.27, 12.31, 13.48, 14.73 s | 6 | 72, 85, 5, 305 |
| pp Bb1 | Bb1 (58.3 Hz) | -18.1 dB | partials | 0.27, 1.98, 3.99, 8.16 s | 3, own level | 83, 403, 5, 282 |
| mf Bb1 | Bb1 (58.3 Hz) | -14.3 dB | partials | 2.05, 4.84, 8.41, 11.74 s | 5 | 47, 186, 5, 317 |
| ff Bb1 | Bb1 (58.3 Hz) | -9.9 dB | – | 1.41, 2.25, 4.11, 5.37, 14.38, 16.83 s | 3, own level | 49, 39, 7, 255 |
| pp C2 | C2 (65.4 Hz) | -20.3 dB | – | 0.30, 1.72, 4.07, 5.77 s | 6, own level | 241, 318, 5, 380 |
| mf C2 | C2 (65.4 Hz) | -5.1 dB | keyframes, 10 % | 0.69, 4.02, 6.48, 9.78 s | 5 | 799, 88, 5, 929 |
| ff C2 | C2 (65.4 Hz) | -11.4 dB | – | 1.10, 1.55, 1.90, 2.55, 4.85, 15.67 s | 7 | 220, 35, 7, 584 |
| pp D2 | D2 (73.4 Hz) | -3.9 dB | keyframes | 2.44, 2.59, 2.89, 4.07 s | 3 | 305, 78, 5, 321 |
| mf D2 | D2 (73.4 Hz) | -15.9 dB | partials | 0.15, 2.49, 4.77, 9.15 s | 7 | 148, 11, 5, 483 |
| ff D2 | D2 (73.4 Hz) | -9.9 dB | – | 0.20, 1.14, 2.73, 4.95, 7.75, 17.76 s | 7 | 258, 8, 7, 475 |
| pp E2 | E2 (82.4 Hz) | -15.5 dB | keyframes | 0.33, 0.84, 2.79, 8.85 s | 4 | 233, 819, 5, 414 |
| mf E2 | E2 (82.4 Hz) | -15.8 dB | partials | 1.17, 4.95, 6.45, 15.77 s | 5, own level | 380, 479, 5, 793 |
| ff E2 | E2 (82.4 Hz) | -10.1 dB | partials | 0.03, 2.67, 6.93, 15.57 s | 8, own level | 250, 221, 5, 758 |
| pp Gb2 | Gb2 (92.5 Hz) | -19.9 dB | keyframes | 0.47, 0.89, 2.90, 5.96 s | 6 | 219, 585, 5, 428 |
| mf Gb2 | Gb2 (92.5 Hz) | -16.1 dB | – | 0.50, 2.54, 4.66, 10.02 s | 7, own level | 284, 348, 5, 592 |
| ff Gb2 | Gb2 (92.5 Hz) | -11.3 dB | keyframes, 10 % | 0.67, 2.55, 6.19, 10.73 s | 8 | 565, 161, 5, 857 |
| pp Ab2 | Ab2 (103.8 Hz) | -22.1 dB | keyframes | 0.06, 0.46, 1.54, 3.61 s | 4 | 291, 253, 5, 349 |
| mf Ab2 | Ab2 (103.8 Hz) | -18.3 dB | partials | 0.06, 2.02, 2.86, 6.94 s | 5, own level | 286, 93, 5, 718 |
| ff Ab2 | Ab2 (103.8 Hz) | -12.1 dB | partials | 0.34, 2.22, 4.06, 6.10 s | 7 | 199, 17, 5, 738 |
| pp Bb2 | Bb2 (116.5 Hz) | -23.0 dB | keyframes | 0.18, 0.82, 1.44, 3.63 s | 5 | 270, 135, 5, 385 |
| mf Bb2 | Bb2 (116.5 Hz) | -14.3 dB | partials | 1.82, 2.18, 3.98, 10.22 s | 7 | 240, 25, 5, 832 |
| ff Bb2 | Bb2 (116.5 Hz) | -11.0 dB | partials | 0.23, 1.94, 4.46, 7.13 s | 6 | 69, 6, 5, 949 |
| pp C3 | C3 (130.8 Hz) | -23.2 dB | keyframes | 0.14, 0.46, 1.26, 2.74 s | 3 | 426, 183, 5, 700 |
| mf C3 | C3 (130.8 Hz) | -17.0 dB | keyframes | 0.61, 2.74, 3.92, 9.75 s | 3 | 476, 118, 5, 805 |
| ff C3 | C3 (130.8 Hz) | -10.6 dB | partials | 0.18, 1.47, 4.14, 7.93 s | 4 | 254, 80, 5, 831 |
| pp D3 | D3 (146.8 Hz) | -27.0 dB | keyframes | 0.47, 1.13, 3.59, 6.88 s | 3 | 516, 229, 5, 954 |
| mf D3 | D3 (146.8 Hz) | -17.7 dB | – | 0.71, 2.12, 3.89, 6.29 s | 7, own level | 535, 225, 5, 851 |
| ff D3 | D3 (146.8 Hz) | -12.2 dB | – | 0.14, 1.28, 3.14, 7.01 s | 6, own level | 453, 78, 5, 1197 |
| pp E3 | E3 (164.8 Hz) | -25.8 dB | keyframes | 0.06, 0.26, 2.54, 6.18 s | 6 | 403, 564, 5, 674 |
| mf E3 | E3 (164.8 Hz) | -19.4 dB | – | 0.18, 1.08, 1.89, 5.82 s | 7, own level | 147, 360, 5, 627 |
| ff E3 | E3 (164.8 Hz) | -17.3 dB | keyframes | 0.94, 1.50, 3.22, 8.78 s | 7 | 505, 95, 5, 1281 |
| pp Gb3 | Gb3 (185.0 Hz) | -22.1 dB | keyframes | 0.20, 0.49, 1.51, 2.94 s | 8, own level | 308, 211, 5, 580 |
| mf Gb3 | Gb3 (185.0 Hz) | -17.0 dB | – | 0.56, 2.00, 3.83, 6.80 s | 3, own level | 183, 65, 5, 910 |
| ff Gb3 | Gb3 (185.0 Hz) | -13.8 dB | keyframes, 10 % | 0.86, 1.34, 2.39, 4.40 s | 8 | 99, 17, 5, 1166 |
| pp Ab3 | Ab3 (207.7 Hz) | -17.4 dB | partials | 0.38, 1.64, 3.02, 6.83 s | 6, own level | 34, 244, 5, 756 |
| mf Ab3 | Ab3 (207.7 Hz) | -8.1 dB | partials | 0.54, 1.62, 4.46, 13.61 s | 4 | 63, 121, 5, 1107 |
| ff Ab3 | Ab3 (207.7 Hz) | -10.6 dB | partials | 0.58, 1.10, 3.02, 12.86 s | 5, own level | 121, 89, 5, 1056 |
| pp Bb3 | Bb3 (233.1 Hz) | -27.6 dB | keyframes | 0.02, 0.90, 1.62, 2.91 s | 4, own level | 257, 163, 5, 531 |
| mf Bb3 | Bb3 (233.1 Hz) | -20.4 dB | partials | 0.61, 0.75, 2.05, 5.55 s | 6 | 134, 54, 5, 964 |
| ff Bb3 | Bb3 (233.1 Hz) | -16.1 dB | partials | 0.84, 1.82, 2.60, 4.90 s | 3, own level | 274, 19, 5, 1000 |
| pp C4 | C4 (261.6 Hz) | -19.1 dB | keyframes, 10 % | 0.13, 0.40, 0.66, 2.32 s | 3, own level | 265, 140, 5, 474 |
| mf C4 | C4 (261.6 Hz) | -14.6 dB | – | 0.10, 0.24, 1.32, 3.94 s | 5, own level | 108, 30, 5, 931 |
| ff C4 | C4 (261.6 Hz) | -10.4 dB | keyframes | 0.14, 0.88, 1.48, 3.36 s | 6 | 313, 13, 5, 1160 |
| pp D4 | D4 (293.7 Hz) | -21.3 dB | – | 0.05, 0.47, 2.03, 4.49 s | 7, own level | 232, 70, 5, 620 |
| mf D4 | D4 (293.7 Hz) | -17.9 dB | partials | 0.29, 1.13, 2.09, 4.55 s | 7, own level | 77, 24, 5, 756 |
| ff D4 | D4 (293.7 Hz) | -11.2 dB | partials | 0.74, 1.62, 2.20, 4.68 s | 6, own level | 125, 14, 5, 1110 |
| pp E4 | E4 (329.6 Hz) | -12.0 dB | – | 0.07, 0.82, 1.45, 6.29 s | 5 | 107, 195, 5, 734 |
| mf E4 | E4 (329.6 Hz) | -9.8 dB | – | 0.40, 1.63, 2.71, 6.94 s | 7, own level | 57, 16, 5, 1017 |
| ff E4 | E4 (329.6 Hz) | -5.7 dB | partials | 0.11, 1.07, 1.93, 3.05 s | 6, own level | 47, 16, 5, 1411 |
| pp Gb4 | Gb4 (370.0 Hz) | -12.6 dB | own levels | 0.02, 0.52, 4.84, 5.12 s | 6, own level | 93, 42, 5, 536 |
| mf Gb4 | Gb4 (370.0 Hz) | -17.1 dB | partials | 0.28, 1.12, 1.88, 3.10 s | 7 | 50, 16, 5, 640 |
| ff Gb4 | Gb4 (370.0 Hz) | -15.9 dB | keyframes, 10 % | 0.38, 1.40, 1.94, 2.70 s | 6, own level | 399, 15, 5, 676 |
| pp Ab4 | Ab4 (415.3 Hz) | -18.7 dB | keyframes, 10 % | 0.10, 0.30, 1.08, 5.00 s | 3 | 226, 118, 5, 580 |
| mf Ab4 | Ab4 (415.3 Hz) | -13.8 dB | partials | 0.14, 0.84, 1.88, 3.90 s | 5 | 290, 49, 5, 927 |
| ff Ab4 | Ab4 (415.3 Hz) | -8.3 dB | partials | 0.09, 0.55, 1.53, 2.89 s | 7, own level | 56, 15, 5, 843 |
| pp Bb4 | Bb4 (466.2 Hz) | -2.2 dB | keyframes | 1.03, 1.06, 1.27, 4.55 s | 4, own level | 770, 39, 5, 801 |
| mf Bb4 | Bb4 (466.2 Hz) | -8.5 dB | partials | 0.28, 1.36, 2.50, 7.13 s | 7, own level | 174, 16, 5, 1035 |
| ff Bb4 | Bb4 (466.2 Hz) | 0.1 dB | partials | 0.51, 0.81, 1.31, 2.33 s | 8 | 42, 12, 5, 873 |
| pp C5 | C5 (523.3 Hz) | -17.0 dB | – | 0.01 s | 8 | 238, 54, 2, 658 |
| mf C5 | C5 (523.3 Hz) | -16.5 dB | partials | 0.01, 0.47, 0.85, 5.43 s | 5, own level | 169, 29, 5, 699 |
| ff C5 | C5 (523.3 Hz) | 4.3 dB | keyframes | 0.07, 0.47, 0.99, 1.23, 1.87, 3.81 s | 6, own level | 415, 15, 7, 775 |
| pp D5 | D5 (587.3 Hz) | -24.2 dB | – | 0.01 s | 6 | 290, 37, 2, 637 |
| mf D5 | D5 (587.3 Hz) | -19.6 dB | own levels | 0.13, 0.59, 0.95, 2.51 s | 5 | 117, 19, 5, 536 |
| ff D5 | D5 (587.3 Hz) | -9.9 dB | partials | 0.41, 0.89, 1.23, 2.17 s | 8, own level | 110, 14, 5, 557 |
| pp E5 | E5 (659.3 Hz) | -7.6 dB | – | 0.01 s | 3 | 162, 20, 2, 524 |
| mf E5 | E5 (659.3 Hz) | -15.5 dB | partials | 0.11, 0.71, 1.37, 2.41 s | 4, own level | 189, 21, 5, 591 |
| ff E5 | E5 (659.3 Hz) | -10.7 dB | partials | 0.27, 0.47, 1.37, 1.83 s | 7, own level | 152, 21, 5, 566 |
| pp Gb5 | Gb5 (740.0 Hz) | -12.0 dB | – | 0.01 s | 3, own level | 145, 25, 2, 520 |
| mf Gb5 | Gb5 (740.0 Hz) | -8.9 dB | partials | 0.18, 0.75, 1.07, 3.02 s | 6 | 130, 18, 5, 492 |
| ff Gb5 | Gb5 (740.0 Hz) | -9.1 dB | – | 0.07, 0.20, 0.60, 1.09 s | 4 | 140, 18, 5, 672 |
| pp Ab5 | Ab5 (830.6 Hz) | -18.5 dB | keyframes | 0.04, 0.11, 0.78, 2.08 s | 4, own level | 303, 7, 5, 446 |
| mf Ab5 | Ab5 (830.6 Hz) | -12.0 dB | partials | 0.08, 0.32, 0.77, 1.76 s | 7, own level | 137, 12, 5, 506 |
| ff Ab5 | Ab5 (830.6 Hz) | -6.4 dB | partials | 0.04, 0.23, 0.68, 1.70 s | 5, own level | 220, 13, 5, 641 |
| pp Bb5 | Bb5 (932.3 Hz) | -6.0 dB | partials | 0.03, 0.15, 0.49, 2.85 s | 4, own level | 120, 19, 5, 408 |
| mf Bb5 | Bb5 (932.3 Hz) | -12.0 dB | partials | 0.03, 0.50, 0.95, 1.74 s | 5, own level | 97, 23, 5, 391 |
| ff Bb5 | Bb5 (932.3 Hz) | -9.6 dB | partials | 0.35, 0.48, 0.99, 2.15 s | 7, own level | 121, 18, 5, 494 |
| pp C6 | C6 (1046.5 Hz) | -23.1 dB | – | 0.01 s | 4 | 182, 23, 2, 355 |
| mf C6 | C6 (1046.5 Hz) | -17.7 dB | partials | 0.15, 0.20, 0.69, 0.96 s | 5, own level | 132, 17, 5, 342 |
| ff C6 | C6 (1046.5 Hz) | -13.7 dB | partials | 0.02, 0.33, 0.45, 0.91 s | 6, own level | 182, 15, 5, 456 |
| pp D6 | D6 (1174.7 Hz) | -25.6 dB | – | 0.01 s | 5 | 118, 21, 2, 426 |
| mf D6 | D6 (1174.7 Hz) | -17.2 dB | partials | 0.20, 0.25, 0.77, 1.46 s | 5 | 112, 13, 5, 445 |
| ff D6 | D6 (1174.7 Hz) | -10.7 dB | partials | 0.22, 0.29, 0.79, 1.76 s | 6 | 113, 13, 5, 460 |
| pp E6 | E6 (1318.5 Hz) | -18.1 dB | keyframes | 0.10, 0.51, 0.52, 0.98 s | 4, own level | 195, 12, 5, 363 |
| mf E6 | E6 (1318.5 Hz) | -15.7 dB | keyframes | 0.10, 0.13, 0.47, 0.84 s | 6 | 257, 21, 5, 356 |
| ff E6 | E6 (1318.5 Hz) | -2.7 dB | keyframes, 10 % | 0.05, 0.30, 0.31, 0.91 s | 7, own level | 232, 24, 5, 336 |
| pp Gb6 | Gb6 (1480.0 Hz) | -22.2 dB | – | 0.01, 0.15, 0.30, 0.65 s | 5, own level | 73, 5, 5, 196 |
| mf Gb6 | Gb6 (1480.0 Hz) | -16.8 dB | partials | 0.23, 0.40, 0.67, 0.93 s | 4, own level | 124, 42, 5, 216 |
| ff Gb6 | Gb6 (1480.0 Hz) | -10.9 dB | keyframes | 0.01, 0.16, 0.68, 0.84 s | 4 | 339, 32, 5, 417 |
| pp Ab6 | Ab6 (1661.2 Hz) | -23.5 dB | – | 0.01 s | 3, own level | 91, 17, 2, 190 |
| mf Ab6 | Ab6 (1661.2 Hz) | -21.4 dB | – | 0.01, 0.16, 0.23, 0.97 s | 6 | 101, 28, 5, 227 |
| ff Ab6 | Ab6 (1661.2 Hz) | -20.2 dB | – | 0.04, 0.14, 0.32, 0.54 s | 6, own level | 133, 24, 5, 271 |
| pp Bb6 | Bb6 (1864.7 Hz) | -30.4 dB | – | 0.05 s | 3 | 70, 18, 2, 120 |
| mf Bb6 | Bb6 (1864.7 Hz) | -27.5 dB | partials | 0.05, 0.24, 0.33, 0.77 s | 4, own level | 108, 18, 5, 172 |
| ff Bb6 | Bb6 (1864.7 Hz) | -20.2 dB | own levels | 0.05, 0.10, 0.11, 0.12, 0.14, 0.24, 0.36, 0.62 s | 3 | 117, 22, 9, 151 |
| pp C7 | C7 (2093.0 Hz) | -24.1 dB | – | 0.01 s | 4, own level | 87, 20, 2, 156 |
| mf C7 | C7 (2093.0 Hz) | -22.6 dB | – | 0.04, 0.10, 0.11, 0.27 s | 4 | 91, 21, 5, 114 |
| ff C7 | C7 (2093.0 Hz) | -13.3 dB | keyframes | 0.04, 0.14, 0.24, 0.48 s | 4 | 143, 21, 5, 200 |
| pp D7 | D7 (2349.3 Hz) | -25.8 dB | keyframes, 10 % | 0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.07, 0.17, 0.18, 0.31, 0.32, 0.36, 0.37, 0.39, 0.40, 0.52 s | 3, own level | 98, 19, 17, 109 |
| mf D7 | D7 (2349.3 Hz) | -16.5 dB | partials | 0.08, 0.10, 0.11, 0.30 s | 4, own level | 108, 16, 5, 156 |
| ff D7 | D7 (2349.3 Hz) | -11.4 dB | partials | 0.01, 0.11, 0.21, 0.39 s | 6, own level | 110, 19, 5, 180 |
| pp E7 | E7 (2637.0 Hz) | -28.4 dB | – | 0.01 s | 5, own level | 94, 12, 2, 134 |
| mf E7 | E7 (2637.0 Hz) | -19.5 dB | partials | 0.11, 0.12, 0.14, 0.43 s | 4, own level | 145, 8, 5, 205 |
| ff E7 | E7 (2637.0 Hz) | -11.4 dB | keyframes | 0.02, 0.13, 0.16, 0.35 s | 3, own level | 175, 9, 5, 239 |
| pp Gb7 | Gb7 (2960.0 Hz) | -28.3 dB | partials | 0.02, 0.10, 0.14, 0.32 s | 3, own level | 59, 12, 5, 110 |
| mf Gb7 | Gb7 (2960.0 Hz) | -20.3 dB | partials | 0.04, 0.11, 0.17, 0.33 s | 3, own level | 130, 16, 5, 139 |
| ff Gb7 | Gb7 (2960.0 Hz) | -14.5 dB | – | 0.02, 0.06, 0.10, 0.23 s | 3 | 103, 15, 5, 97 |
| pp Ab7 | Ab7 (3322.4 Hz) | -25.2 dB | keyframes, 10 % | 0.01, 0.03, 0.04, 0.05, 0.06, 0.07, 0.14, 0.44 s | 3, own level | 73, 11, 9, 87 |
| mf Ab7 | Ab7 (3322.4 Hz) | -23.0 dB | – | 0.03, 0.20, 0.23, 0.30 s | 3 | 90, 10, 5, 91 |
| ff Ab7 | Ab7 (3322.4 Hz) | -17.1 dB | – | 0.07, 0.08, 0.10, 0.14, 0.15, 0.19 s | 3 | 69, 11, 7, 65 |
