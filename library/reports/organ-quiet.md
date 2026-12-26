# Pipe organ, quiet: analysis report

Written by `synth-analyze build library/organ-quiet.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**18 of 21 fitted zones meet every target**, 2 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| all C2 | B1–Db2 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C2 | loop | 0 ms | 4 | 0 | 2.8 dB ✓ | 0.7 dB ✓ | -1.1 cents ✓ | 0 % ✓ | 19 % ✓ | 1.6 dB ✓ | +2.1 dB ✓ | +0.0 dB ✓ |
| all Eb2 | D2–E2 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Eb2 | loop | 39 ms | 16 | 0 | 15.7 dB ✗ | 0.2 dB ✓ | +1199.8 cents ✗ | no vibrato | no vibrato | 4.2 dB ✗ | -1.5 dB ✓ | +0.0 dB ✓ |
| all Gb2 | F2–G2 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Gb2 | loop | 42 ms | 4 | 0 | 2.6 dB ✓ | 1.1 dB ✗ | -0.5 cents ✓ | no vibrato | no vibrato | 3.2 dB ✗ | -0.6 dB ✓ | +0.0 dB ✓ |
| all A2 | Ab2–Bb2 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_A2 | loop | 52 ms | 4 | 0 | 1.4 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| all C3 | B2–Db3 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C3 | loop | 40 ms | 4 | 0 | 1.2 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +2.4 dB ✓ | +0.0 dB ✓ |
| all Eb3 | D3–E3 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Eb3 | loop | 13 ms | 4 | 0 | 1.1 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +1.2 dB ✓ | +0.0 dB ✓ |
| all Gb3 | F3–G3 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Gb3 | loop | 24 ms | 4 | 0 | 0.5 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓* | +0.9 dB ✓ | -0.0 dB ✓ |
| all A3 | Ab3–Bb3 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_A3 | loop | 26 ms | 4 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 2.6 dB ✗* | +0.4 dB ✓ | +0.0 dB ✓ |
| all C4 | B3–Db4 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C4 | loop | 6 ms | 4 | 0 | 1.7 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | -0.4 dB ✓ | +0.0 dB ✓ |
| all Eb4 | D4–E4 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Eb4 | loop | 18 ms | 4 | 0 | 0.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| all Gb4 | F4–G4 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Gb4 | loop | 11 ms | 4 | 0 | 0.7 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| all A4 | Ab4–Bb4 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_A4 | loop | 14 ms | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +1.9 dB ✓ | +0.0 dB ✓ |
| all C5 | B4–Db5 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C5 | loop | 13 ms | 4 | 0 | 1.6 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -0.2 dB ✓ | -0.0 dB ✓ |
| all Eb5 | D5–E5 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Eb5 | loop | 12 ms | 4 | 0 | 1.6 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| all Gb5 | F5–G5 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Gb5 | loop | 0 ms | 4 | 0 | 1.2 dB ✓ | 0.1 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -0.7 dB ✓ | -0.0 dB ✓ |
| all A5 | Ab5–Bb5 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_A5 | loop | 4 ms | 4 | 0 | 1.5 dB ✓ | 0.6 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| all C6 | B5–Db6 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C6 | loop | 4 ms | 4 | 0 | 0.8 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| all Eb6 | D6–E6 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Eb6 | loop | 30 ms | 4 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +0.9 dB ✓ | +0.0 dB ✓ |
| all Gb6 | F6–G6 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_Gb6 | loop | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| all A6 | Ab6–Bb6 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_A6 | loop | 0 ms | 4 | 0 | 2.3 dB ✓ | 1.7 dB ✓* | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | +0.4 dB ✓ | -0.0 dB ✓ |
| all C7 | B6–Db7 | 0.00–1.00 (checked at 0.80) | NT5_Man3Quiet_C7 | loop | 3 ms | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | -0.2 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (0), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. A note under 100 Hz is read in windows a period long, so each holds a whole cycle of its tone. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 1.9 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by 6 dB (`layer_step_db`); the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

## Made

The instrument plays a zone on every key, 63 in all, each a held note made from smooth curves over the keys alone, one per layer, fitted from all 21 notes the recordings give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: its held spectrum, each overtone between the model's level and its own curve's; its attack, the time its level takes to rise to 20, 10 and 3 dB under its held level, and its overtones over that rise; its vibrato, where the curves give 5 cents or more; and its noise over the held part, octave by octave from 250 Hz to 16 kHz against its tone, following the tone's level. It is then fitted as the manifest's first fit is, with its keyframes, a loop and its tuning. Left out: the slow changes over a held note (its swells and beating: a made note holds still once its attack ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone rising at a time of its own, and each string's own timbre (one curve runs across the strings). Its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of loudness and 6 dB of held spectrum. Fitted zones → made.

| Layer | Level | Start | Noise | Loudness | Held spectrum |
|---|---|---|---|---|---|
| all | 9 → 0 | 10 → 0 | 3 → 1 | 12 → 0 | 9 → 0 |

A made zone's loudness lies 2.4 dB from that of the recording whose zone played its key before, at the median, and 9.0 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| all C2 | -21.8 dB | – | -43.4 dB | -18.7 dB | 21.6 dB |
| all Eb2 | -17.9 dB | – | -43.4 dB | -18.7 dB | 25.5 dB |
| all Gb2 | -29.4 dB | – | -43.4 dB | -18.7 dB | 14.0 dB |
| all A2 | -37.7 dB | – | -43.4 dB | -18.7 dB | 5.7 dB |
| all C3 | -42.7 dB | – | -43.4 dB | -18.7 dB | 0.7 dB |
| all Eb3 | -35.6 dB | – | -43.4 dB | -18.7 dB | 7.8 dB |
| all A3 | -32.7 dB | – | -43.4 dB | -18.7 dB | 10.7 dB |
| all C4 | -36.2 dB | – | -43.4 dB | -18.7 dB | 7.2 dB |
| all A4 | -40.1 dB | -10.1 dB | -43.4 dB | -18.7 dB | 8.6 dB |
| all C5 | -41.3 dB | -18.9 dB | -43.4 dB | -18.7 dB | 2.1 dB |
| all Eb5 | -46.7 dB | -15.0 dB | -43.4 dB | -18.7 dB | 3.7 dB |
| all A5 | -47.8 dB | -13.5 dB | -43.4 dB | -18.7 dB | 5.1 dB |
| all C6 | -49.2 dB | -17.1 dB | -43.4 dB | -18.7 dB | 1.5 dB |
| all Eb6 | -44.4 dB | -18.4 dB | -43.4 dB | -18.7 dB | 0.2 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| all C2 | 1.9 dB | 0.7 dB | -0.5 cents | 1.2 dB |
| all Eb2 | 2.3 dB | 0.2 dB | -0.0 cents | 0.4 dB |
| all Gb2 | 1.6 dB | 0.3 dB | +0.3 cents | 0.7 dB |
| all A2 | 0.5 dB | 0.3 dB | +0.0 cents | 1.4 dB |
| all C3 | 0.3 dB | 0.1 dB | +0.1 cents | 2.6 dB |
| all Eb3 | 0.4 dB | 0.2 dB | -0.1 cents | 1.7 dB |
| all Gb3 | 0.1 dB | 0.2 dB | -0.0 cents | 2.9 dB |
| all A3 | 0.9 dB | 0.1 dB | -0.1 cents | 2.0 dB |
| all C4 | 0.6 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| all Eb4 | 0.1 dB | 0.1 dB | +0.0 cents | 1.3 dB |
| all Gb4 | 0.1 dB | 0.0 dB | +0.0 cents | 1.8 dB |
| all A4 | 0.4 dB | 0.1 dB | -0.0 cents | 1.5 dB |
| all C5 | 0.2 dB | 0.4 dB | +0.1 cents | 2.5 dB |
| all Eb5 | 0.2 dB | 0.0 dB | -0.0 cents | 2.3 dB |
| all Gb5 | 0.1 dB | 0.1 dB | +0.0 cents | 2.6 dB |
| all A5 | 0.2 dB | 0.6 dB | +0.1 cents | 1.9 dB |
| all C6 | 0.1 dB | 0.0 dB | -0.0 cents | 1.9 dB |
| all Eb6 | 0.1 dB | 0.1 dB | +0.1 cents | 3.0 dB |
| all Gb6 | 0.2 dB | 0.3 dB | -0.0 cents | 2.1 dB |
| all A6 | 2.3 dB | 1.8 dB | -0.2 cents | 1.9 dB |
| all C7 | 0.2 dB | 0.1 dB | +0.0 cents | 2.7 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| all C2 | 7.46–7.90 s | 1.95 | 0.53 dB, 5.76 cents, 12.38 cents, 1.41 dB | 1.42 dB, 14.79 cents, 19.88 cents, 1.76 dB | ✓ |
| all Eb2 | 9.35–9.86 s | no vibrato | 0.45 dB, 8.25 cents, 9.01 cents, 5.44 dB | 1.50 dB, 16.44 cents, 19.22 cents, 5.30 dB | ✗ |
| all Gb2 | 0.21–0.42 s | no vibrato | 0.44 dB, 1.59 cents, 2.70 cents, 1.29 dB | 0.96 dB, 12.07 cents, 9.66 cents, 1.63 dB | ✓ |
| all A2 | 9.60–10.11 s | no vibrato | 0.30 dB, 5.16 cents, 3.07 cents, 0.73 dB | 0.69 dB, 2.54 cents, 3.99 cents, 1.81 dB | ✗ |
| all C3 | 9.69–10.19 s | no vibrato | 0.03 dB, 1.31 cents, 0.89 cents, 0.25 dB | 0.20 dB, 4.10 cents, 5.27 cents, 0.66 dB | ✓ |
| all Eb3 | 9.48–9.98 s | no vibrato | 0.14 dB, 0.93 cents, 0.93 cents, 0.52 dB | 0.41 dB, 5.08 cents, 9.30 cents, 1.56 dB | ✓ |
| all Gb3 | 9.64–10.13 s | no vibrato | 0.56 dB, 0.14 cents, 0.64 cents, 0.03 dB | 0.95 dB, 2.95 cents, 5.56 cents, 0.15 dB | ✓ |
| all A3 | 9.79–10.28 s | no vibrato | 0.33 dB, 1.37 cents, 6.53 cents, 0.72 dB | 0.86 dB, 5.53 cents, 7.94 cents, 2.34 dB | ✓ |
| all C4 | 9.94–10.43 s | no vibrato | 0.70 dB, 1.85 cents, 2.02 cents, 1.32 dB | 5.96 dB, 56.52 cents, 106.77 cents, 4.51 dB | ✓ |
| all Eb4 | 9.63–10.13 s | no vibrato | 0.25 dB, 0.48 cents, 4.26 cents, 0.07 dB | 0.51 dB, 4.15 cents, 7.45 cents, 0.21 dB | ✓ |
| all Gb4 | 9.45–9.96 s | no vibrato | 0.06 dB, 0.20 cents, 0.43 cents, 0.14 dB | 0.06 dB, 1.71 cents, 2.37 cents, 0.34 dB | ✓ |
| all A4 | 9.66–10.16 s | no vibrato | 0.08 dB, 0.53 cents, 0.77 cents, 0.90 dB | 3.14 dB, 9.52 cents, 17.10 cents, 0.90 dB | ✓ |
| all C5 | 9.77–10.28 s | no vibrato | 1.77 dB, 0.53 cents, 3.38 cents, 0.54 dB | 2.90 dB, 9.27 cents, 13.25 cents, 0.39 dB | ✗ |
| all Eb5 | 10.07–10.58 s | no vibrato | 7.74 dB, 3.58 cents, 1.25 cents, 0.15 dB | 14.83 dB, 13.73 cents, 22.23 cents, 0.99 dB | ✓ |
| all Gb5 | 5.06–5.56 s | no vibrato | 0.13 dB, 1.90 cents, 4.36 cents, 0.39 dB | 2.32 dB, 6.96 cents, 12.16 cents, 0.73 dB | ✓ |
| all A5 | 6.84–7.35 s | no vibrato | 0.23 dB, 0.91 cents, 0.45 cents, 0.25 dB | 0.74 dB, 3.15 cents, 3.09 cents, 0.45 dB | ✓ |
| all C6 | 9.40–9.89 s | no vibrato | 0.07 dB, 0.21 cents, 0.17 cents, 0.10 dB | 0.62 dB, 1.34 cents, 1.93 cents, 0.31 dB | ✓ |
| all Eb6 | 9.44–9.93 s | no vibrato | 0.31 dB, 0.18 cents, 0.12 cents, 0.08 dB | 1.66 dB, 3.54 cents, 3.98 cents, 0.52 dB | ✓ |
| all Gb6 | 0.05–0.22 s | no vibrato | 0.20 dB, 0.10 cents, 0.03 cents, 0.28 dB | 0.65 dB, 0.10 cents, 0.16 cents, 1.08 dB | ✓ |
| all A6 | 0.13–0.34 s | no vibrato | 0.71 dB, 0.34 cents, 0.21 cents, 1.39 dB | 1.64 dB, 0.59 cents, 0.82 cents, 1.10 dB | ✗ |
| all C7 | 9.78–10.29 s | no vibrato | 0.66 dB, 0.59 cents, 0.71 cents, 0.20 dB | 8.58 dB, 14.58 cents, 21.10 cents, 0.71 dB | ✓ |

## Misses

- **all Eb2** (fits tried: 4 keyframes, 0 partials: 15.7 dB; 6 keyframes, 0 partials: 15.7 dB; 8 keyframes, 0 partials: 15.7 dB; 16 keyframes, 0 partials: 15.7 dB):
  - Overtones 15.7 dB (target 3 dB): keyframes. The spectrum changes faster than 16 keyframes morphed linearly follow, as a vibrato's shimmer does (analysis spike, findings 3 and 8): placed and shaped to fit, they alone come to 1.9 dB with every frame's level exact.
  - Pitch +1199.8 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix.
  - Noise bands 4.2 dB (target 2 dB, ceiling 0.4 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all Gb2** (fits tried: 4 keyframes, 0 partials: 2.6 dB):
  - Level 1.1 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 73 % of the error lies in the first 0.2 s (-1.6 dB there on average), 26 % in the second half (+0.5 dB), and from frame to frame it changes by 0.4 dB.
  - Noise bands 3.2 dB (target 2 dB, ceiling 0.7 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all A3** (fits tried: 4 keyframes, 0 partials: 2.0 dB):
  - Noise bands 2.6 dB (target 2 dB, ceiling 2.0 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **all Gb3**: Noise bands 2.4 dB (target 2 dB, ceiling 2.9 dB): noise bands. Up to eight, with one spectrum for the whole note under one level envelope where a pitched note's noise is fitted.
- **all A6**: Level 1.7 dB (target 1 dB): the amp's fit. The amp, and the keyframes' and partials' levels under it, are fitted to the overtones as measured, through the blended keyframes and the partials' fitted decays, not to the level the render plays, so where those part, the render's level does: 77 % of the error lies in the first 0.2 s (-1.6 dB there on average), 40 % in the second half (-0.4 dB), and from frame to frame it changes by 1.0 dB. The ceiling misses too (1.8 dB): the measure reads this note's level no closer.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| all C2 | C2 (65.4 Hz), tuned +9.2 cents | -19.9 dB | – | 3.01, 7.00, 7.46, 7.90 s | 3 | 166, 549, 5, 324 |
| all Eb2 | Eb2 (77.8 Hz), tuned -701.9 cents | -12.0 dB | – | 0.04, 0.16, 0.40, 0.76, 0.84, 4.96, 6.64, 8.53, 8.77, 9.01, 9.13, 9.25, 9.29, 9.35, 9.86, 9.93 s | 5 | 122, 388, 16, 397 |
| all Gb2 | Gb2 (92.5 Hz), tuned +1.8 cents | -13.6 dB | – | 0.08, 0.21, 0.42, 0.76 s | 3, own level | 17, 21, 4, 22 |
| all A2 | A2 (110.0 Hz), tuned -0.1 cents | -3.2 dB | – | 9.22, 9.60, 10.11, 10.34 s | 5 | 46, 400, 4, 301 |
| all C3 | C3 (130.8 Hz), tuned +1.1 cents | -1.9 dB | – | 0.07, 0.87, 9.69, 10.19 s | 5, own level | 54, 389, 5, 409 |
| all Eb3 | Eb3 (155.6 Hz), tuned -2.0 cents | -8.1 dB | – | 0.51, 5.87, 9.48, 9.98 s | 4, own level | 92, 533, 5, 488 |
| all Gb3 | Gb3 (185.0 Hz), tuned -5.2 cents | 2.9 dB | – | 8.30, 9.64, 10.13, 10.18 s | 6 | 24, 144, 4, 569 |
| all A3 | A3 (220.0 Hz), tuned -4.2 cents | -9.9 dB | – | 8.73, 9.79, 10.28, 10.33 s | 5, own level | 142, 244, 4, 725 |
| all C4 | C4 (261.6 Hz), tuned -2.4 cents | -10.2 dB | – | 8.40, 9.94, 10.43, 11.52 s | 5, own level | 156, 504, 4, 741 |
| all Eb4 | Eb4 (311.1 Hz), tuned -0.2 cents | -4.3 dB | – | 8.61, 9.63, 10.13, 10.41 s | 4 | 52, 181, 4, 773 |
| all Gb4 | Gb4 (370.0 Hz), tuned -0.4 cents | -3.7 dB | – | 6.89, 9.45, 9.96, 10.17 s | 6 | 41, 183, 4, 766 |
| all A4 | A4 (440.0 Hz), tuned +3.1 cents | -7.9 dB | – | 6.09, 9.57, 9.66, 10.16 s | 4, own level | 215, 403, 5, 840 |
| all C5 | C5 (523.3 Hz), tuned +3.7 cents | -7.3 dB | – | 8.81, 9.77, 10.28, 10.45 s | 7, own level | 212, 401, 4, 873 |
| all Eb5 | Eb5 (622.3 Hz), tuned +3.1 cents | -4.5 dB | – | 9.49, 10.07, 10.58, 11.18 s | 5, own level | 161, 208, 4, 842 |
| all Gb5 | Gb5 (740.0 Hz), tuned +0.3 cents | -7.4 dB | – | 5.06, 5.45, 5.56, 5.79 s | 3, own level | 134, 191, 4, 446 |
| all A5 | A5 (880.0 Hz), tuned +0.1 cents | -5.8 dB | – | 2.97, 6.84, 7.35, 8.49 s | 3 | 206, 360, 4, 571 |
| all C6 | C6 (1046.5 Hz), tuned +3.3 cents | -2.8 dB | – | 9.40, 9.89, 9.93, 10.01 s | 3, own level | 126, 138, 3, 865 |
| all Eb6 | Eb6 (1244.5 Hz), tuned +8.0 cents | -7.0 dB | – | 0.85, 8.85, 9.44, 9.93 s | 3 | 310, 323, 5, 867 |
| all Gb6 | Gb6 (1480.0 Hz), tuned +4.1 cents | -6.3 dB | – | 0.02, 0.05, 0.09, 0.22 s | 8 | 13, 3, 5, 26 |
| all A6 | A6 (1760.0 Hz), tuned +1.8 cents | -5.1 dB | – | 0.06, 0.13, 0.15, 0.34 s | 3 | 18, 8, 5, 34 |
| all C7 | C7 (2093.0 Hz), tuned +1.5 cents | -11.8 dB | – | 2.57, 5.13, 9.78, 10.29 s | 6, own level | 262, 150, 5, 851 |
