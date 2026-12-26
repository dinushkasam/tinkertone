# Trumpet, harmon mute: analysis report

Written by `synth-analyze build library/trumpet-harmon.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

Each zone is tuned to its key (`tune`): its pitch envelope is shifted so the median pitch over its note's sustain sits on its root, its vibrato and drift kept, and its pitch is checked against the recording shifted the same way. The Fits table lists each shift.

**14 of 16 fitted zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| p Bb3 | A3–B3 | 0.00–0.60 (checked at 0.30) | harmonM_Bb3_v1 | loop | 0 ms | 4 | 0 | 2.6 dB ✓ | 0.2 dB ✓ | +1.8 cents ✓ | no vibrato | no vibrato | 0.4 dB ✓ | +1.2 dB ✓ | -0.0 dB ✓ |
| f Bb3 | A3–B3 | 0.45–1.00 (checked at 0.85) | harmonM_Bb3_v3 | loop | 0 ms | 4 | 0 | 2.2 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.6 dB ✓ | +0.3 dB ✓ | +0.1 dB ✓ |
| p C4 | C4–Db4 | 0.00–0.60 (checked at 0.30) | harmonM_C4_v1 | loop | 0 ms | 4 | 0 | 1.9 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +1.0 dB ✓ | +0.0 dB ✓ |
| f C4 | C4–Db4 | 0.45–1.00 (checked at 0.85) | harmonM_C4_v3 | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| p Eb4 | D4–F4 | 0.00–0.60 (checked at 0.30) | harmonM_Eb4_v1 | loop | 0 ms | 4 | 0 | 2.1 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| f Eb4 | D4–F4 | 0.45–1.00 (checked at 0.85) | harmonM_Eb4_v3 | loop | 0 ms | 4 | 0 | 1.6 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | +0.8 dB ✓ | +0.0 dB ✓ |
| p Ab4 | Gb4–A4 | 0.00–0.60 (checked at 0.30) | harmonM_Ab4_v1 | loop | 0 ms | 4 | 0 | 1.7 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| f Ab4 | Gb4–A4 | 0.45–1.00 (checked at 0.85) | harmonM_Ab4_v3 | loop | 17 ms | 16 | 0 | 3.9 dB ✗ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | +0.9 dB ✓ | -0.0 dB ✓ |
| p Bb4 | Bb4–C5 | 0.00–0.60 (checked at 0.30) | harmonM_Bb4_v1 | loop | 0 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | -0.3 dB ✓ | -0.0 dB ✓ |
| f Bb4 | Bb4–C5 | 0.45–1.00 (checked at 0.85) | harmonM_Bb4_v3 | loop | 28 ms | 16 | 0 | 6.9 dB ✗ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.7 dB ✓ | +0.7 dB ✓ | -0.0 dB ✓ |
| p D5 | Db5–Eb5 | 0.00–0.60 (checked at 0.30) | harmonM_D5_v1 | loop | 0 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | +0.2 dB ✓ | +0.0 dB ✓ |
| f D5 | Db5–Eb5 | 0.45–1.00 (checked at 0.85) | harmonM_D5_v3 | loop | 16 ms | 8 | 0 | 2.9 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | +1.2 dB ✓ | -0.0 dB ✓ |
| p F5 | E5–G5 | 0.00–0.60 (checked at 0.30) | harmonM_F5_v1 | loop | 12 ms | 4 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 0.5 dB ✓ | +1.6 dB ✓ | +0.0 dB ✓ |
| f F5 | E5–G5 | 0.45–1.00 (checked at 0.85) | harmonM_F5_v3 | loop | 2 ms | 4 | 0 | 2.2 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | +0.2 dB ✓ | -0.0 dB ✓ |
| p A5 | Ab5–B5 | 0.00–0.60 (checked at 0.30) | harmonM_A5_v1 | loop | 14 ms | 16 | 0 | 2.0 dB ✓ | 0.1 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | +1.4 dB ✓ | -0.0 dB ✓ |
| f A5 | Ab5–B5 | 0.45–1.00 (checked at 0.85) | harmonM_A5_v3 | loop | 14 ms | 16 | 0 | 2.5 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | -0.6 dB ✓ | +0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 2.3 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| p | 6.3 dB | 6.1 dB ✓ |

## Made

The instrument plays a zone on every key, 54 in all, each a held note made from smooth curves over the keys alone, one per layer, fitted from all 16 notes the recordings give ([held-made-spike.md](../../docs/held-made-spike.md)). Each is drawn from: its held spectrum, each overtone between the model's level and its own curve's; its attack, the time its level takes to rise to 20, 10 and 3 dB under its held level, and its overtones over that rise; its vibrato, where the curves give 5 cents or more; and its noise over the held part, octave by octave from 250 Hz to 16 kHz against its tone, following the tone's level. It is then fitted as the manifest's first fit is, with its keyframes, a loop and its tuning. Left out: the slow changes over a held note (its swells and beating: a made note holds still once its attack ends), the attack's own noise (a bow's scrape, a pipe's chiff), each overtone rising at a time of its own, and each string's own timbre (one curve runs across the strings). Its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 6 dB of noise, 3 dB of loudness and 6 dB of held spectrum. Fitted zones → made.

| Layer | Level | Start | Noise | Loudness | Held spectrum |
|---|---|---|---|---|---|
| p | 3 → 0 | 5 → 0 | 1 → 0 | 2 → 0 | 5 → 0 |
| f | 2 → 0 | 7 → 0 | 2 → 0 | 3 → 0 | 7 → 0 |

A made zone's loudness lies 1.2 dB from that of the recording whose zone played its key before, at the median, and 3.6 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| p Bb3 | -30.9 dB | -14.0 dB | -31.4 dB | -19.8 dB | 5.8 dB |
| f Bb3 | -19.7 dB | -10.6 dB | -26.1 dB | -25.5 dB | 14.9 dB |
| p C4 | -35.2 dB | -16.4 dB | -31.4 dB | -19.8 dB | 3.4 dB |
| f C4 | -22.0 dB | -17.2 dB | -26.1 dB | -25.5 dB | 8.3 dB |
| p Eb4 | -32.2 dB | -17.0 dB | -31.4 dB | -19.8 dB | 2.8 dB |
| f Eb4 | -22.2 dB | -17.4 dB | -26.1 dB | -25.5 dB | 8.2 dB |
| p Ab4 | -31.9 dB | -16.3 dB | -31.4 dB | -19.8 dB | 3.5 dB |
| p Bb4 | -25.3 dB | -22.6 dB | -31.4 dB | -19.8 dB | 6.1 dB |
| p D5 | -29.4 dB | -27.3 dB | -31.4 dB | -19.8 dB | 2.0 dB |
| p F5 | -28.4 dB | -28.3 dB | -31.4 dB | -19.8 dB | 3.0 dB |
| f A5 | -25.3 dB | -25.1 dB | -26.1 dB | -25.5 dB | 0.8 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| p Bb3 | 0.9 dB | 0.2 dB | +0.2 cents | 4.2 dB |
| f Bb3 | 1.5 dB | 0.2 dB | -0.1 cents | 1.3 dB |
| p C4 | 0.5 dB | 0.2 dB | -0.2 cents | 1.5 dB |
| f C4 | 0.9 dB | 0.2 dB | +0.0 cents | 1.5 dB |
| p Eb4 | 0.5 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| f Eb4 | 0.5 dB | 0.1 dB | +0.1 cents | 1.7 dB |
| p Ab4 | 0.5 dB | 0.1 dB | -0.1 cents | 1.6 dB |
| f Ab4 | 0.7 dB | 0.1 dB | +0.0 cents | 2.0 dB |
| p Bb4 | 0.5 dB | 0.1 dB | +0.0 cents | 1.8 dB |
| f Bb4 | 0.3 dB | 0.1 dB | +0.1 cents | 1.1 dB |
| p D5 | 0.3 dB | 0.1 dB | -0.0 cents | 1.3 dB |
| f D5 | 0.3 dB | 0.1 dB | -0.1 cents | 1.2 dB |
| p F5 | 0.3 dB | 0.1 dB | +0.0 cents | 0.5 dB |
| f F5 | 0.2 dB | 0.0 dB | -0.1 cents | 0.7 dB |
| p A5 | 0.2 dB | 0.1 dB | -0.0 cents | 2.2 dB |
| f A5 | 0.3 dB | 0.1 dB | -0.1 cents | 0.8 dB |

## Sustain loops

Each loop is rendered held through three wraps. A join is seamless when no wrap changes the sound more, from the frame before it to the frame after, than the loop does by itself across a frame: in level, pitch, the pitch's turn (the change in its slope over two frames either side, which shows a vibrato cycle cut short) and the overtones' shape (their mean difference after scaling each frame to the same power). Each cell lists level, pitch, turn and overtones.

| Zone | Loop | Vibrato cycles | Largest change at a wrap | Largest change inside the loop | Seamless |
|---|---|---|---|---|---|
| p Bb3 | 4.58–5.07 s | no vibrato | 0.32 dB, 4.56 cents, 3.75 cents, 0.62 dB | 0.88 dB, 8.47 cents, 11.40 cents, 1.03 dB | ✓ |
| f Bb3 | 4.53–5.03 s | no vibrato | 0.33 dB, 7.76 cents, 11.40 cents, 6.87 dB | 0.66 dB, 16.89 cents, 28.56 cents, 6.65 dB | ✗ |
| p C4 | 5.58–6.09 s | no vibrato | 0.35 dB, 0.72 cents, 1.79 cents, 0.60 dB | 0.50 dB, 10.55 cents, 11.77 cents, 0.86 dB | ✓ |
| f C4 | 0.16–0.49 s | no vibrato | 0.56 dB, 2.07 cents, 3.41 cents, 1.17 dB | 1.37 dB, 6.98 cents, 4.82 cents, 1.66 dB | ✓ |
| p Eb4 | 4.38–4.89 s | no vibrato | 0.14 dB, 0.78 cents, 0.90 cents, 0.58 dB | 0.32 dB, 2.29 cents, 3.31 cents, 0.66 dB | ✓ |
| f Eb4 | 4.00–4.50 s | no vibrato | 0.44 dB, 0.23 cents, 0.85 cents, 0.87 dB | 1.68 dB, 5.57 cents, 5.50 cents, 1.54 dB | ✓ |
| p Ab4 | 4.48–4.98 s | no vibrato | 0.18 dB, 2.13 cents, 2.40 cents, 0.66 dB | 0.17 dB, 4.26 cents, 4.74 cents, 1.16 dB | ✗ |
| f Ab4 | 4.03–4.52 s | no vibrato | 0.45 dB, 2.68 cents, 0.19 cents, 0.63 dB | 1.26 dB, 8.51 cents, 6.82 cents, 1.43 dB | ✓ |
| p Bb4 | 6.09–6.60 s | no vibrato | 0.33 dB, 1.12 cents, 0.98 cents, 1.39 dB | 0.78 dB, 2.92 cents, 3.25 cents, 1.87 dB | ✓ |
| f Bb4 | 5.92–6.42 s | no vibrato | 0.61 dB, 0.51 cents, 0.96 cents, 0.80 dB | 1.50 dB, 3.66 cents, 3.80 cents, 1.46 dB | ✓ |
| p D5 | 7.72–8.21 s | no vibrato | 0.13 dB, 1.03 cents, 3.48 cents, 0.52 dB | 1.14 dB, 2.83 cents, 3.55 cents, 1.10 dB | ✓ |
| f D5 | 5.45–5.96 s | no vibrato | 0.63 dB, 0.32 cents, 3.49 cents, 0.20 dB | 1.90 dB, 3.78 cents, 3.90 cents, 0.57 dB | ✓ |
| p F5 | 5.91–6.40 s | no vibrato | 0.61 dB, 1.21 cents, 0.94 cents, 0.18 dB | 3.31 dB, 7.09 cents, 7.80 cents, 0.53 dB | ✓ |
| f F5 | 5.13–5.64 s | no vibrato | 0.12 dB, 3.24 cents, 3.32 cents, 0.39 dB | 0.91 dB, 5.12 cents, 5.61 cents, 0.40 dB | ✓ |
| p A5 | 6.63–7.12 s | no vibrato | 0.15 dB, 0.29 cents, 0.45 cents, 0.12 dB | 1.03 dB, 1.88 cents, 2.84 cents, 0.15 dB | ✓ |
| f A5 | 3.48–3.97 s | no vibrato | 0.07 dB, 0.59 cents, 0.37 cents, 0.52 dB | 2.46 dB, 3.84 cents, 3.61 cents, 1.22 dB | ✓ |

## Misses

- **f Ab4** (fits tried: 4 keyframes, 0 partials: 4.5 dB; 6 keyframes, 0 partials: 4.3 dB; 8 keyframes, 0 partials: 4.2 dB; 16 keyframes, 0 partials: 3.9 dB):
  - Overtones 3.9 dB (target 3 dB): band-limited tables. At Ab4 the engine's tables hold the first 31 overtones, to 12.9 kHz, as it keeps one table per octave, so the recording's overtones above them, within 40 dB of its strongest and below half the sample rate, don't play; over the 31 it holds, the overtones are within 1.8 dB.
- **f Bb4** (fits tried: 4 keyframes, 0 partials: 7.7 dB; 6 keyframes, 0 partials: 7.3 dB; 8 keyframes, 0 partials: 7.3 dB; 16 keyframes, 0 partials: 6.9 dB):
  - Overtones 6.9 dB (target 3 dB): band-limited tables. At Bb4 the engine's tables hold the first 31 overtones, to 14.5 kHz, as it keeps one table per octave, so the recording's overtones above them, within 40 dB of its strongest and below half the sample rate, don't play; over the 31 it holds, the overtones are within 1.3 dB.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| p Bb3 | Bb3 (233.1 Hz), tuned +0.7 cents | -20.9 dB | – | 0.20, 0.36, 4.58, 5.07 s | 6 | 57, 303, 5, 304 |
| f Bb3 | Bb3 (233.1 Hz), tuned +3.0 cents | -15.6 dB | – | 0.20, 0.57, 4.53, 5.03 s | 4 | 61, 216, 5, 329 |
| p C4 | C4 (261.6 Hz), tuned -0.9 cents | -18.3 dB | – | 0.18, 0.48, 5.58, 6.09 s | 5, own level | 47, 211, 5, 398 |
| f C4 | C4 (261.6 Hz), tuned -6.5 cents | -14.3 dB | – | 0.09, 0.16, 0.25, 0.49 s | 5, own level | 21, 25, 5, 39 |
| p Eb4 | Eb4 (311.1 Hz), tuned +2.4 cents | -20.0 dB | – | 1.19, 3.23, 4.38, 4.89 s | 8 | 51, 197, 5, 325 |
| f Eb4 | Eb4 (311.1 Hz), tuned +0.5 cents | -15.5 dB | – | 0.28, 1.26, 4.00, 4.50 s | 6 | 71, 136, 5, 324 |
| p Ab4 | Ab4 (415.3 Hz), tuned -0.6 cents | -22.4 dB | – | 0.52, 2.74, 4.48, 4.98 s | 5, own level | 28, 173, 5, 354 |
| f Ab4 | Ab4 (415.3 Hz), tuned +0.9 cents | -5.4 dB | – | 0.08, 0.28, 0.86, 1.14, 1.30, 1.46, 1.60, 2.20, 2.44, 3.34, 3.68, 3.84, 4.03, 4.18, 4.52, 4.62 s | 8, own level | 97, 174, 16, 360 |
| p Bb4 | Bb4 (466.2 Hz), tuned -0.7 cents | -16.7 dB | – | 1.10, 3.89, 6.09, 6.60 s | 8, own level | 72, 166, 5, 495 |
| f Bb4 | Bb4 (466.2 Hz), tuned -0.8 cents | 0.0 dB | – | 0.53, 0.71, 1.01, 1.16, 1.31, 1.67, 1.76, 2.30, 2.42, 2.78, 4.10, 5.48, 5.92, 6.38, 6.42, 6.62 s | 6, own level | 95, 127, 16, 515 |
| p D5 | D5 (587.3 Hz), tuned +1.5 cents | -12.2 dB | – | 0.45, 4.71, 7.72, 8.21 s | 6, own level | 134, 169, 5, 655 |
| f D5 | D5 (587.3 Hz), tuned -2.0 cents | -3.5 dB | – | 0.31, 1.18, 1.57, 1.78, 2.44, 5.17, 5.45, 5.96 s | 4, own level | 89, 128, 9, 457 |
| p F5 | F5 (698.5 Hz), tuned -1.0 cents | -5.1 dB | – | 0.71, 2.27, 5.91, 6.40 s | 8, own level | 168, 156, 5, 552 |
| f F5 | F5 (698.5 Hz), tuned -1.1 cents | -1.0 dB | – | 0.54, 1.40, 5.13, 5.64 s | 5 | 76, 126, 5, 469 |
| p A5 | A5 (880.0 Hz), tuned -2.1 cents | -4.0 dB | – | 0.36, 0.45, 0.51, 0.92, 1.26, 1.35, 2.04, 2.22, 2.40, 2.67, 4.50, 5.61, 5.70, 6.06, 6.63, 7.12 s | 3, own level | 149, 161, 17, 525 |
| f A5 | A5 (880.0 Hz), tuned +0.1 cents | -2.4 dB | – | 0.09, 0.71, 0.83, 1.09, 2.13, 2.17, 2.51, 2.63, 2.81, 2.99, 3.05, 3.48, 3.61, 3.89, 3.97, 4.11 s | 6 | 107, 119, 16, 329 |
