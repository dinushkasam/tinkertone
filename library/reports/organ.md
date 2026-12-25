# Pipe organ: analysis report

Written by `synth-analyze build library/organ.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**14 of 21 fitted zones meet every target**, 1 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| all C1 | B0–Db1 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C1 | loop | 30 ms | 4 | 0 | 2.7 dB ✓ | 1.4 dB ✗ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +1.9 dB ✓ | +0.1 dB ✓ |
| all Eb1 | D1–E1 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_D#1 | loop | 25 ms | 4 | 0 | 2.9 dB ✓ | 1.1 dB ✗ | +0.1 cents ✓ | no vibrato | no vibrato | 4.6 dB ✗* | +0.4 dB ✓ | +0.0 dB ✓ |
| all Gb1 | F1–G1 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_F#1 | loop | 21 ms | 4 | 0 | 2.9 dB ✓ | 0.6 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.4 dB ✗ | +2.2 dB ✓ | +0.0 dB ✓ |
| all A1 | Ab1–Bb1 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_A1 | loop | 36 ms | 4 | 0 | 2.3 dB ✓ | 0.4 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.3 dB ✓ | +0.0 dB ✓ |
| all C2 | B1–Db2 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C2 | loop | 14 ms | 4 | 0 | 2.3 dB ✓ | 0.9 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 3.2 dB ✗ | +1.4 dB ✓ | +0.0 dB ✓ |
| all Eb2 | D2–E2 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_D#2 | loop | 12 ms | 4 | 0 | 2.5 dB ✓ | 0.6 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 4.1 dB ✗ | +0.9 dB ✓ | -0.0 dB ✓ |
| all Gb2 | F2–G2 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_F#2 | loop | 21 ms | 4 | 0 | 2.4 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 3.5 dB ✗ | +1.7 dB ✓ | +0.0 dB ✓ |
| all A2 | Ab2–Bb2 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_A2 | loop | 17 ms | 4 | 0 | 2.7 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +2.5 dB ✓ | +0.0 dB ✓ |
| all C3 | B2–Db3 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C3 | loop | 15 ms | 16 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.7 dB ✓ | +0.0 dB ✓ |
| all Eb3 | D3–E3 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_D#3 | loop | 19 ms | 4 | 0 | 2.3 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.0 dB ✓ | -0.0 dB ✓ |
| all Gb3 | F3–G3 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_F#3 | loop | 16 ms | 4 | 0 | 3.0 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| all A3 | Ab3–Bb3 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_A3 | loop | 17 ms | 8 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| all C4 | B3–Db4 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C4 | loop | 15 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| all Eb4 | D4–E4 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_D#4 | loop | 18 ms | 4 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| all Gb4 | F4–G4 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_F#4 | loop | 16 ms | 4 | 0 | 2.9 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| all A4 | Ab4–Bb4 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_A4 | loop | 9 ms | 6 | 0 | 2.7 dB ✓ | 0.4 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓* | +1.1 dB ✓ | -0.0 dB ✓ |
| all C5 | B4–Db5 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C5 | loop | 9 ms | 4 | 0 | 2.4 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| all Eb5 | D5–E5 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_D#5 | loop | 16 ms | 16 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +1.1 dB ✓ | -0.0 dB ✓ |
| all Gb5 | F5–G5 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_F#5 | loop | 13 ms | 16 | 0 | 3.0 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| all A5 | Ab5–Bb5 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_A5 | loop | 13 ms | 16 | 0 | 2.4 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| all C6 | B5–Db6 | 0.00–1.00 (checked at 0.80) | Rode_Man3Open_C6 | loop | 19 ms | 4 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 6.8 dB ✗* | +1.2 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (0), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. A note under 100 Hz is read in windows a period long, so each holds a whole cycle of its tone. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 2.3 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

## Made

The instrument plays a zone on every key, 63 in all, each a held note made from smooth curves over the keys alone, one per layer, fitted from all 21 notes the recordings give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: its held spectrum, each overtone between the model's level and its own curve's; its attack, the time its level takes to rise to 20, 10 and 3 dB under its held level, and its overtones over that rise; its vibrato, where the curves give 5 cents or more; and its noise over the held part, octave by octave from 250 Hz to 16 kHz against its tone, following the tone's level. It is then fitted as the manifest's first fit is, with its keyframes, a loop and its tuning. Left out: the slow changes over a held note (its swells and beating: a made note holds still once its attack ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone rising at a time of its own, and each string's own timbre (one curve runs across the strings). Its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of loudness and 6 dB of held spectrum. Fitted zones → made.

| Layer | Level | Start | Noise | Loudness | Held spectrum |
|---|---|---|---|---|---|
| all | 5 → 0 | 5 → 6 | 13 → 6 | 3 → 0 | 9 → 6 |

A made zone's loudness lies 0.5 dB from that of the recording whose zone played its key before, at the median, and 1.9 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| all C1 | -20.7 dB | -7.4 dB | -38.5 dB | -32.1 dB | 24.6 dB |
| all Eb1 | -27.5 dB | -12.1 dB | -38.5 dB | -32.1 dB | 20.0 dB |
| all Gb1 | -25.4 dB | -14.6 dB | -38.5 dB | -32.1 dB | 17.4 dB |
| all A1 | -33.1 dB | -23.5 dB | -38.5 dB | -32.1 dB | 8.5 dB |
| all C2 | -33.4 dB | -24.4 dB | -38.5 dB | -32.1 dB | 7.6 dB |
| all Eb2 | -32.6 dB | -26.4 dB | -38.5 dB | -32.1 dB | 5.9 dB |
| all Gb2 | -33.1 dB | -26.9 dB | -38.5 dB | -32.1 dB | 5.3 dB |
| all A2 | -30.3 dB | -26.1 dB | -38.5 dB | -32.1 dB | 8.2 dB |
| all Eb3 | -39.5 dB | -31.3 dB | -38.5 dB | -32.1 dB | 0.7 dB |
| all Gb4 | -39.1 dB | -30.5 dB | -38.5 dB | -32.1 dB | 1.6 dB |
| all A5 | -35.5 dB | -32.9 dB | -38.5 dB | -32.1 dB | 2.9 dB |
| all C6 | -36.9 dB | -33.5 dB | -38.5 dB | -32.1 dB | 1.6 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| all C1 | 1.5 dB | 0.6 dB | +0.2 cents | 0.9 dB |
| all Eb1 | 0.7 dB | 0.5 dB | +0.0 cents | 2.9 dB |
| all Gb1 | 0.6 dB | 0.3 dB | -0.1 cents | 1.6 dB |
| all A1 | 0.3 dB | 0.3 dB | -0.0 cents | 0.7 dB |
| all C2 | 0.5 dB | 0.5 dB | +0.0 cents | 1.1 dB |
| all Eb2 | 0.4 dB | 0.2 dB | +0.0 cents | 1.3 dB |
| all Gb2 | 0.4 dB | 0.2 dB | -0.0 cents | 1.8 dB |
| all A2 | 0.3 dB | 0.2 dB | -0.0 cents | 2.0 dB |
| all C3 | 0.2 dB | 0.1 dB | -0.0 cents | 1.6 dB |
| all Eb3 | 0.2 dB | 0.1 dB | -0.1 cents | 1.7 dB |
| all Gb3 | 0.2 dB | 0.1 dB | +0.0 cents | 1.4 dB |
| all A3 | 0.4 dB | 0.1 dB | +0.1 cents | 1.3 dB |
| all C4 | 0.2 dB | 0.1 dB | -0.0 cents | 1.0 dB |
| all Eb4 | 0.2 dB | 0.1 dB | -0.0 cents | 1.6 dB |
| all Gb4 | 0.2 dB | 0.1 dB | -0.0 cents | 1.7 dB |
| all A4 | 0.2 dB | 0.1 dB | +0.0 cents | 2.7 dB |
| all C5 | 0.3 dB | 0.1 dB | -0.0 cents | 1.9 dB |
| all Eb5 | 0.2 dB | 0.0 dB | +0.0 cents | 1.5 dB |
| all Gb5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.7 dB |
| all A5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| all C6 | 0.3 dB | 0.1 dB | +0.0 cents | 5.5 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| all C1 | 9.76–10.26 s | no vibrato | 2.86 dB, 0.75 cents, 0.25 cents, 0.73 dB | 3.52 dB, 0.79 cents, 0.43 cents, 0.77 dB | ✓ |
| all Eb1 | 9.55–10.04 s | no vibrato | 0.68 dB, 0.08 cents, 0.13 cents, 0.27 dB | 3.68 dB, 0.16 cents, 0.15 cents, 0.24 dB | ✗ |
| all Gb1 | 9.73–10.22 s | no vibrato | 0.62 dB, 0.19 cents, 0.29 cents, 0.31 dB | 6.14 dB, 0.43 cents, 0.35 cents, 0.32 dB | ✓ |
| all A1 | 9.62–10.13 s | no vibrato | 0.59 dB, 0.47 cents, 0.27 cents, 0.19 dB | 1.90 dB, 0.62 cents, 0.47 cents, 0.21 dB | ✓ |
| all C2 | 9.46–9.97 s | no vibrato | 2.36 dB, 0.11 cents, 0.24 cents, 0.19 dB | 2.43 dB, 0.18 cents, 0.27 cents, 0.23 dB | ✓ |
| all Eb2 | 9.52–10.01 s | no vibrato | 1.93 dB, 0.21 cents, 0.54 cents, 0.33 dB | 2.05 dB, 0.52 cents, 0.42 cents, 0.29 dB | ✗ |
| all Gb2 | 9.64–10.15 s | no vibrato | 1.71 dB, 1.41 cents, 2.52 cents, 0.26 dB | 2.12 dB, 5.37 cents, 7.01 cents, 0.64 dB | ✓ |
| all A2 | 9.51–10.02 s | no vibrato | 0.49 dB, 0.84 cents, 2.51 cents, 0.38 dB | 1.35 dB, 2.53 cents, 2.45 cents, 0.61 dB | ✗ |
| all C3 | 9.50–10.01 s | no vibrato | 0.12 dB, 0.22 cents, 0.74 cents, 0.11 dB | 0.69 dB, 0.91 cents, 0.86 cents, 0.16 dB | ✓ |
| all Eb3 | 9.50–9.99 s | no vibrato | 0.10 dB, 0.10 cents, 0.20 cents, 0.20 dB | 0.71 dB, 0.65 cents, 0.99 cents, 0.27 dB | ✓ |
| all Gb3 | 9.50–9.99 s | no vibrato | 0.83 dB, 0.20 cents, 0.55 cents, 0.17 dB | 0.88 dB, 0.36 cents, 0.43 cents, 0.31 dB | ✓ |
| all A3 | 9.79–10.28 s | no vibrato | 0.52 dB, 1.93 cents, 2.97 cents, 0.17 dB | 1.09 dB, 7.21 cents, 9.97 cents, 0.31 dB | ✓ |
| all C4 | 9.73–10.23 s | no vibrato | 1.20 dB, 1.59 cents, 0.92 cents, 0.14 dB | 1.65 dB, 0.51 cents, 1.73 cents, 0.25 dB | ✗ |
| all Eb4 | 9.49–10.00 s | no vibrato | 0.60 dB, 0.09 cents, 0.73 cents, 0.10 dB | 1.12 dB, 1.20 cents, 1.82 cents, 0.37 dB | ✓ |
| all Gb4 | 9.45–9.96 s | no vibrato | 0.81 dB, 1.62 cents, 6.30 cents, 0.28 dB | 1.95 dB, 6.86 cents, 12.18 cents, 0.89 dB | ✓ |
| all A4 | 9.57–10.06 s | no vibrato | 0.22 dB, 0.09 cents, 0.62 cents, 0.15 dB | 0.77 dB, 0.44 cents, 0.44 cents, 0.19 dB | ✓ |
| all C5 | 9.55–10.04 s | no vibrato | 1.42 dB, 0.37 cents, 0.61 cents, 0.18 dB | 1.98 dB, 0.62 cents, 0.75 cents, 0.31 dB | ✓ |
| all Eb5 | 9.40–9.89 s | no vibrato | 0.26 dB, 0.15 cents, 0.30 cents, 0.12 dB | 3.45 dB, 2.03 cents, 2.80 cents, 0.47 dB | ✓ |
| all Gb5 | 9.55–10.04 s | no vibrato | 0.55 dB, 0.68 cents, 1.30 cents, 0.33 dB | 2.32 dB, 0.68 cents, 1.29 cents, 0.46 dB | ✗ |
| all A5 | 9.57–10.08 s | no vibrato | 1.44 dB, 0.39 cents, 0.13 cents, 0.99 dB | 2.61 dB, 2.33 cents, 4.46 cents, 1.44 dB | ✓ |
| all C6 | 9.49–10.00 s | no vibrato | 1.77 dB, 0.12 cents, 1.58 cents, 0.47 dB | 3.19 dB, 2.55 cents, 3.41 cents, 1.07 dB | ✓ |

## Misses

- **all C1** (fits tried: 4 keyframes, 0 partials: 2.7 dB):
  - Level 1.4 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 8 % of the error lies in the first 0.2 s (-1.4 dB there on average), 51 % in the second half (-0.5 dB), and from frame to frame it changes by 2.5 dB.
- **all Eb1** (fits tried: 4 keyframes, 0 partials: 2.9 dB):
  - Level 1.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 7 % of the error lies in the first 0.2 s (-1.2 dB there on average), 49 % in the second half (-0.4 dB), and from frame to frame it changes by 1.8 dB.
  - Noise bands 4.6 dB (target 2 dB, ceiling 2.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all Gb1** (fits tried: 4 keyframes, 0 partials: 2.9 dB):
  - Noise bands 3.4 dB (target 2 dB, ceiling 1.6 dB): the noise level. The noise follows the amp, having done no better at its own level, and its level goes no higher than 1 nor a band's gain than 16, so noise louder against the tone than that, as a pick's or a bow's scratch at the attack, can't play: where the recording's noise is loudest, the render's is 3.9 dB under it.
- **all C2** (fits tried: 4 keyframes, 0 partials: 2.3 dB):
  - Noise bands 3.2 dB (target 2 dB, ceiling 1.1 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all Eb2** (fits tried: 4 keyframes, 0 partials: 2.5 dB):
  - Noise bands 4.1 dB (target 2 dB, ceiling 1.3 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all Gb2** (fits tried: 4 keyframes, 0 partials: 2.4 dB):
  - Noise bands 3.5 dB (target 2 dB, ceiling 1.8 dB): the noise level. The noise follows the amp, having done no better at its own level, and its level goes no higher than 1 nor a band's gain than 16, so noise louder against the tone than that, as a pick's or a bow's scratch at the attack, can't play: where the recording's noise is loudest, the render's is 5.4 dB under it.
- **all C6** (fits tried: 4 keyframes, 0 partials: 2.6 dB):
  - Noise bands 6.8 dB (target 2 dB, ceiling 5.5 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **all A4**: Noise bands 2.2 dB (target 2 dB, ceiling 2.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| all C1 | C1 (32.7 Hz), tuned +2.5 cents | 0.4 dB | – | 0.87, 9.51, 9.76, 10.26 s | 5 | 74, 51, 5, 195 |
| all Eb1 | Eb1 (38.9 Hz), tuned -4.2 cents | 2.4 dB | – | 0.24, 9.26, 9.55, 10.04 s | 5, own level | 72, 43, 5, 174 |
| all Gb1 | Gb1 (46.2 Hz), tuned -4.8 cents | 2.2 dB | – | 0.63, 8.95, 9.73, 10.22 s | 5 | 70, 50, 5, 251 |
| all A1 | A1 (55.0 Hz), tuned +3.0 cents | -0.9 dB | – | 2.56, 9.08, 9.62, 10.13 s | 6 | 58, 89, 5, 122 |
| all C2 | C2 (65.4 Hz), tuned -3.5 cents | -0.2 dB | – | 0.51, 7.63, 9.46, 9.97 s | 5, own level | 51, 25, 5, 158 |
| all Eb2 | Eb2 (77.8 Hz), tuned -3.2 cents | -0.4 dB | – | 1.08, 2.68, 9.52, 10.01 s | 7, own level | 89, 64, 5, 262 |
| all Gb2 | Gb2 (92.5 Hz), tuned -4.5 cents | -1.2 dB | – | 0.28, 6.32, 9.64, 10.15 s | 3 | 102, 102, 5, 467 |
| all A2 | A2 (110.0 Hz), tuned -0.6 cents | -4.3 dB | – | 2.01, 8.45, 9.51, 10.02 s | 6 | 111, 76, 5, 279 |
| all C3 | C3 (130.8 Hz), tuned +2.4 cents | -3.8 dB | – | 0.30, 0.94, 1.34, 2.34, 2.62, 3.34, 3.82, 4.30, 4.98, 5.78, 6.06, 6.66, 7.34, 7.98, 9.50, 10.01 s | 4 | 75, 77, 17, 244 |
| all Eb3 | Eb3 (155.6 Hz), tuned +1.6 cents | -7.3 dB | – | 1.30, 1.54, 9.50, 9.99 s | 6 | 57, 117, 5, 295 |
| all Gb3 | Gb3 (185.0 Hz), tuned -0.4 cents | -6.4 dB | – | 0.60, 9.20, 9.50, 9.99 s | 6, own level | 104, 55, 5, 351 |
| all A3 | A3 (220.0 Hz), tuned +1.1 cents | -7.8 dB | – | 1.10, 4.90, 9.54, 9.70, 9.79, 10.28, 10.38, 10.70 s | 8 | 157, 155, 7, 467 |
| all C4 | C4 (261.6 Hz), tuned +1.4 cents | -4.9 dB | – | 8.83, 9.73, 10.23, 10.63 s | 8 | 101, 20, 4, 543 |
| all Eb4 | Eb4 (311.1 Hz), tuned +1.7 cents | -8.5 dB | – | 1.42, 8.78, 9.49, 10.00 s | 6, own level | 161, 103, 5, 542 |
| all Gb4 | Gb4 (370.0 Hz), tuned -0.2 cents | -11.3 dB | – | 2.46, 8.18, 9.45, 9.96 s | 8 | 196, 90, 5, 619 |
| all A4 | A4 (440.0 Hz), tuned -1.5 cents | -12.6 dB | – | 1.46, 2.52, 3.56, 9.49, 9.57, 10.06 s | 8 | 159, 124, 7, 672 |
| all C5 | C5 (523.3 Hz), tuned +0.3 cents | -10.7 dB | – | 1.27, 8.75, 9.55, 10.04 s | 7, own level | 261, 83, 5, 708 |
| all Eb5 | Eb5 (622.3 Hz), tuned +0.9 cents | -9.2 dB | – | 0.03, 0.23, 1.83, 2.71, 2.95, 2.99, 3.51, 3.63, 3.75, 7.80, 8.96, 9.16, 9.32, 9.40, 9.89, 10.13 s | 8, own level | 272, 131, 16, 710 |
| all Gb5 | Gb5 (740.0 Hz), tuned +0.7 cents | -10.8 dB | – | 0.01, 0.05, 0.13, 0.37, 6.85, 8.05, 8.21, 8.29, 9.55, 9.81, 10.04, 10.09, 10.21, 10.41, 10.45, 10.73 s | 5 | 230, 110, 12, 713 |
| all A5 | A5 (880.0 Hz), tuned +2.2 cents | -14.8 dB | – | 0.10, 0.86, 1.10, 2.17, 2.41, 2.69, 5.09, 5.29, 5.57, 8.71, 9.31, 9.57, 9.71, 9.91, 10.08, 10.29 s | 8 | 397, 138, 16, 776 |
| all C6 | C6 (1046.5 Hz), tuned +4.2 cents | -13.4 dB | – | 3.84, 9.04, 9.49, 10.00 s | 3, own level | 344, 153, 5, 786 |
