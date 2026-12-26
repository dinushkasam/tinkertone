# Trumpet, straight mute: analysis report

Written by `synth-analyze build library/trumpet-straight.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**15 of 16 fitted zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| p Bb3 | A3–B3 | 0.00–0.60 (checked at 0.30) | straightM_Bb3_v1 | loop | 0 ms | 4 | 0 | 2.0 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| f Bb3 | A3–B3 | 0.45–1.00 (checked at 0.85) | straightM_Bb3_v3 | loop | 13 ms | 6 | 0 | 2.9 dB ✓ | 0.5 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.7 dB ✓ | +0.1 dB ✓ |
| p C4 | C4–Db4 | 0.00–0.60 (checked at 0.30) | straightM_C4_v1 | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.3 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.1 dB ✓ | +0.0 dB ✓ |
| f C4 | C4–Db4 | 0.45–1.00 (checked at 0.85) | straightM_C4_v3 | loop | 7 ms | 4 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | +0.6 dB ✓ | +0.1 dB ✓ |
| p D4 | D4–E4 | 0.00–0.60 (checked at 0.30) | straightM_D4_v1 | loop | 6 ms | 16 | 0 | 2.9 dB ✓ | 0.4 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +1.3 dB ✓ | -0.0 dB ✓ |
| f D4 | D4–E4 | 0.45–1.00 (checked at 0.85) | straightM_D4_v3 | loop | 6 ms | 4 | 0 | 2.7 dB ✓ | 0.4 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.0 dB ✓ | +0.0 dB ✓ |
| p G4 | F4–Ab4 | 0.00–0.60 (checked at 0.30) | straightM_G4_v1 | loop | 0 ms | 4 | 0 | 2.7 dB ✓ | 0.6 dB ✓ | -2.1 cents ✗ | no vibrato | no vibrato | 2.0 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| f G4 | F4–Ab4 | 0.45–1.00 (checked at 0.85) | straightM_G4_v3 | loop | 20 ms | 4 | 0 | 3.0 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +0.1 dB ✓ | -0.0 dB ✓ |
| p Bb4 | A4–C5 | 0.00–0.60 (checked at 0.30) | straightM_Bb4_v1 | loop | 6 ms | 4 | 0 | 2.3 dB ✓ | 0.3 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | -0.5 dB ✓ | -0.0 dB ✓ |
| f Bb4 | A4–C5 | 0.45–1.00 (checked at 0.85) | straightM_Bb4_v3 | loop | 2 ms | 4 | 0 | 2.0 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 0.6 dB ✓ | -0.3 dB ✓ | +0.0 dB ✓ |
| p D5 | Db5–Eb5 | 0.00–0.60 (checked at 0.30) | straightM_D5_v1 | loop | 1 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | -1.4 dB ✓ | +0.0 dB ✓ |
| f D5 | Db5–Eb5 | 0.45–1.00 (checked at 0.85) | straightM_D5_v3 | loop | 8 ms | 4 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | +0.8 dB ✓ | -0.0 dB ✓ |
| p F5 | E5–G5 | 0.00–0.60 (checked at 0.30) | straightM_F5_v1 | loop | 0 ms | 4 | 0 | 1.0 dB ✓ | 0.1 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | -1.9 dB ✓ | +0.0 dB ✓ |
| f F5 | E5–G5 | 0.45–1.00 (checked at 0.85) | straightM_F5_v3 | loop | 0 ms | 4 | 0 | 1.9 dB ✓ | 0.1 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| p A5 | Ab5–B5 | 0.00–0.60 (checked at 0.30) | straightM_A5_v1 | loop | 13 ms | 8 | 0 | 2.7 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | +0.6 dB ✓ | -0.0 dB ✓ |
| f A5 | Ab5–B5 | 0.45–1.00 (checked at 0.85) | straightM_A5_v3 | loop | 24 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | -0.3 dB ✓ | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 0.96. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| p | 6.7 dB | 6.2 dB ✓ |

## Made

The instrument plays a zone on every key, 54 in all, each a held note made from smooth curves over the keys alone, one per layer, fitted from all 16 notes the recordings give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: its held spectrum, each overtone between the model's level and its own curve's; its attack, the time its level takes to rise to 20, 10 and 3 dB under its held level, and its overtones over that rise; its vibrato, where the curves give 5 cents or more; and its noise over the held part, octave by octave from 250 Hz to 16 kHz against its tone, following the tone's level. It is then fitted as the manifest's first fit is, with its keyframes, a loop and its tuning. Left out: the slow changes over a held note (its swells and beating: a made note holds still once its attack ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone rising at a time of its own, and each string's own timbre (one curve runs across the strings). Its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of loudness and 6 dB of held spectrum. Fitted zones → made.

| Layer | Level | Start | Noise | Loudness | Held spectrum |
|---|---|---|---|---|---|
| p | 5 → 0 | 3 → 0 | 1 → 0 | 5 → 0 | 3 → 0 |
| f | 3 → 0 | 4 → 0 | 4 → 0 | 3 → 0 | 3 → 0 |

A made zone's loudness lies 2.3 dB from that of the recording whose zone played its key before, at the median, and 5.4 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| p Bb3 | -22.6 dB | -24.2 dB | -26.9 dB | -23.0 dB | 4.3 dB |
| f Bb3 | -16.5 dB | -14.7 dB | -30.9 dB | -29.3 dB | 14.6 dB |
| p C4 | -20.8 dB | -20.1 dB | -26.9 dB | -23.0 dB | 6.1 dB |
| f C4 | -14.8 dB | -14.7 dB | -30.9 dB | -29.3 dB | 16.1 dB |
| p D4 | -28.4 dB | -21.9 dB | -26.9 dB | -23.0 dB | 1.1 dB |
| f D4 | -29.6 dB | -29.5 dB | -30.9 dB | -29.3 dB | 1.3 dB |
| f G4 | -31.0 dB | -27.4 dB | -30.9 dB | -29.3 dB | 1.9 dB |
| p Bb4 | -26.1 dB | -21.2 dB | -26.9 dB | -23.0 dB | 1.8 dB |
| p D5 | -23.4 dB | -21.2 dB | -26.9 dB | -23.0 dB | 3.5 dB |
| f F5 | -31.3 dB | -29.1 dB | -30.9 dB | -29.3 dB | 0.2 dB |
| f A5 | -30.9 dB | -32.0 dB | -30.9 dB | -29.3 dB | 0.0 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| p Bb3 | 0.6 dB | 0.1 dB | +0.0 cents | 0.9 dB |
| f Bb3 | 1.3 dB | 0.4 dB | +0.3 cents | 2.8 dB |
| p C4 | 0.7 dB | 0.1 dB | -0.1 cents | 0.7 dB |
| f C4 | 1.0 dB | 0.3 dB | -0.1 cents | 2.2 dB |
| p D4 | 1.0 dB | 0.2 dB | -0.0 cents | 2.3 dB |
| f D4 | 0.9 dB | 0.2 dB | +0.1 cents | 1.8 dB |
| p G4 | 0.5 dB | 0.2 dB | -0.0 cents | 3.9 dB |
| f G4 | 0.3 dB | 0.1 dB | -0.1 cents | 0.8 dB |
| p Bb4 | 0.3 dB | 0.1 dB | -0.1 cents | 3.1 dB |
| f Bb4 | 0.2 dB | 0.1 dB | -0.0 cents | 2.3 dB |
| p D5 | 0.3 dB | 0.1 dB | +0.0 cents | 3.1 dB |
| f D5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.1 dB |
| p F5 | 0.2 dB | 0.1 dB | -0.0 cents | 2.9 dB |
| f F5 | 0.1 dB | 0.0 dB | +0.0 cents | 2.1 dB |
| p A5 | 0.2 dB | 0.1 dB | +0.1 cents | 1.8 dB |
| f A5 | 0.1 dB | 0.1 dB | +0.0 cents | 1.6 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| p Bb3 | 0.10–0.49 s | no vibrato | 0.37 dB, 2.17 cents, 5.82 cents, 0.84 dB | 2.72 dB, 8.25 cents, 9.33 cents, 1.31 dB | ✓ |
| f Bb3 | 4.76–5.25 s | no vibrato | 1.03 dB, 0.80 cents, 5.90 cents, 1.47 dB | 3.33 dB, 16.21 cents, 21.18 cents, 1.77 dB | ✓ |
| p C4 | 1.73–2.24 s | no vibrato | 0.94 dB, 3.36 cents, 1.00 cents, 1.57 dB | 1.93 dB, 8.71 cents, 9.02 cents, 2.11 dB | ✓ |
| f C4 | 5.44–5.93 s | no vibrato | 0.65 dB, 0.56 cents, 3.76 cents, 1.25 dB | 2.44 dB, 5.48 cents, 7.16 cents, 2.36 dB | ✓ |
| p D4 | 0.06–0.18 s | no vibrato | 1.87 dB, 2.05 cents, 14.81 cents, 0.91 dB | 1.24 dB, 8.38 cents, 8.24 cents, 0.84 dB | ✗ |
| f D4 | 8.01–8.51 s | no vibrato | 0.60 dB, 0.95 cents, 1.37 cents, 0.36 dB | 0.75 dB, 1.49 cents, 1.55 cents, 0.56 dB | ✓ |
| p G4 | 0.15–0.40 s | no vibrato | 1.00 dB, 0.72 cents, 3.15 cents, 0.47 dB | 1.35 dB, 5.08 cents, 5.86 cents, 1.39 dB | ✓ |
| f G4 | 7.81–8.30 s | no vibrato | 0.29 dB, 2.42 cents, 2.72 cents, 0.30 dB | 0.83 dB, 3.57 cents, 3.20 cents, 0.58 dB | ✓ |
| p Bb4 | 6.15–6.65 s | no vibrato | 0.62 dB, 0.58 cents, 1.75 cents, 0.59 dB | 0.86 dB, 1.91 cents, 2.78 cents, 0.90 dB | ✓ |
| f Bb4 | 6.94–7.43 s | no vibrato | 0.32 dB, 0.63 cents, 1.33 cents, 0.18 dB | 0.84 dB, 1.24 cents, 1.15 cents, 0.24 dB | ✗ |
| p D5 | 6.89–7.38 s | no vibrato | 0.48 dB, 0.99 cents, 3.39 cents, 0.91 dB | 1.01 dB, 4.58 cents, 4.05 cents, 1.61 dB | ✓ |
| f D5 | 5.93–6.42 s | no vibrato | 0.53 dB, 0.89 cents, 0.78 cents, 0.20 dB | 0.80 dB, 3.15 cents, 3.02 cents, 0.28 dB | ✓ |
| p F5 | 0.04–0.34 s | no vibrato | 0.49 dB, 1.65 cents, 2.22 cents, 1.15 dB | 1.61 dB, 2.69 cents, 2.39 cents, 2.22 dB | ✓ |
| f F5 | 5.73–6.22 s | no vibrato | 0.07 dB, 0.82 cents, 2.44 cents, 0.19 dB | 0.45 dB, 3.45 cents, 2.97 cents, 0.28 dB | ✓ |
| p A5 | 7.52–8.03 s | no vibrato | 1.40 dB, 1.81 cents, 1.70 cents, 0.27 dB | 2.24 dB, 2.76 cents, 2.52 cents, 0.28 dB | ✓ |
| f A5 | 5.57–6.08 s | no vibrato | 0.17 dB, 0.56 cents, 3.03 cents, 0.18 dB | 0.86 dB, 1.77 cents, 2.08 cents, 0.32 dB | ✗ |

## Misses

- **p G4** (fits tried: 4 keyframes, 0 partials: 2.7 dB):
  - Pitch -2.1 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| p Bb3 | Bb3 (233.1 Hz), tuned +8.2 cents | -16.0 dB | – | 0.10, 0.21, 0.49, 0.61 s | 4, own level | 20, 21, 4, 35 |
| f Bb3 | Bb3 (233.1 Hz), tuned -0.4 cents | -10.3 dB | – | 0.79, 3.06, 4.47, 4.76, 5.25, 5.50 s | 6, own level | 173, 268, 6, 384 |
| p C4 | C4 (261.6 Hz), tuned +0.9 cents | -20.4 dB | – | 1.03, 1.73, 2.22, 2.24 s | 5 | 46, 95, 5, 137 |
| f C4 | C4 (261.6 Hz), tuned +1.6 cents | -11.6 dB | – | 1.04, 1.67, 5.44, 5.93 s | 7, own level | 164, 188, 5, 433 |
| p D4 | D4 (293.7 Hz), tuned -0.5 cents | -15.6 dB | – | 0.06, 0.18, 0.34, 0.47, 2.28, 2.49, 3.12, 3.82, 4.04, 4.38, 5.28, 5.37, 6.22, 7.30, 7.66, 8.80 s | 5, own level | 18, 10, 3, 24 |
| f D4 | D4 (293.7 Hz), tuned +0.4 cents | -12.5 dB | – | 1.61, 6.41, 8.01, 8.51 s | 8 | 132, 195, 5, 629 |
| p G4 | G4 (392.0 Hz), tuned -3.1 cents | -11.0 dB | – | 0.04, 0.15, 0.25, 0.40 s | 6 | 26, 11, 5, 36 |
| f G4 | G4 (392.0 Hz), tuned +0.2 cents | -4.3 dB | – | 2.73, 6.93, 7.81, 8.30 s | 7, own level | 122, 160, 5, 645 |
| p Bb4 | Bb4 (466.2 Hz), tuned -0.6 cents | -13.2 dB | – | 1.11, 2.71, 6.15, 6.65 s | 5, own level | 112, 177, 5, 530 |
| f Bb4 | Bb4 (466.2 Hz), tuned -0.1 cents | -5.5 dB | – | 0.20, 3.02, 6.94, 7.43 s | 8 | 87, 123, 5, 564 |
| p D5 | D5 (587.3 Hz), tuned +2.0 cents | -4.8 dB | – | 0.89, 2.69, 6.89, 7.38 s | 7 | 121, 138, 5, 601 |
| f D5 | D5 (587.3 Hz), tuned -0.7 cents | -3.4 dB | – | 1.07, 1.64, 5.93, 6.42 s | 7 | 103, 103, 5, 526 |
| p F5 | F5 (698.5 Hz), tuned -0.4 cents | -7.8 dB | – | 0.04, 0.12, 0.24, 0.34 s | 5, own level | 15, 7, 5, 30 |
| f F5 | F5 (698.5 Hz), tuned -0.1 cents | 0.0 dB | – | 1.96, 4.93, 5.73, 6.22 s | 7 | 67, 94, 5, 519 |
| p A5 | A5 (880.0 Hz), tuned -2.2 cents | -3.6 dB | – | 0.21, 1.71, 2.28, 2.46, 3.24, 6.69, 7.52, 8.03 s | 4, own level | 132, 152, 9, 670 |
| f A5 | A5 (880.0 Hz), tuned -0.5 cents | -4.0 dB | – | 0.92, 2.60, 5.57, 6.08 s | 5 | 88, 92, 5, 528 |
