# Analysis spike (T4.1)

Status: done on 2026-11-28. You listened to the pairs and agreed every proposal; [mvp-design.md](mvp-design.md) §5.2, §5.3 and §5.6 now carry them, and [Outcome](#outcome) lists where each item went.

The spike checks, before any engine work, how close analysis can get to a real instrument and what it needs (MVP design §5.6).

## What was done

- **Notes**, from the University of Iowa recordings ([library/SOURCES.md](../library/SOURCES.md)):
  - a flute A4 at mf with vibrato, cut from the B3–B4 run (2.45 s);
  - a violin A4 at ff, bowed on the D string (1.96 s, its two channels mixed to mono). It comes from Iowa's 2014 edits, which were high-pass filtered and mostly denoised, so its noise is partly the editing's (finding 5).

  Their neighbours set the zone spacing: the run's 13 flute notes (B3–B4) and 6 violin notes (G4–C5).
- **Tool:** the new `crates/synth-analysis` and its `synth-analyze spike` command. They cover:
  - reading AIFF and WAV;
  - pitch, by YIN then refined from the overtones;
  - overtones, tracked frame by frame (every 10 ms, through an 8-period Blackman–Harris window);
  - levels, and the noise between the overtones;
  - noise bands fitted to that noise;
  - the §5.3 measures.
- **Two renders per note**, each compared with the recording:
  1. *The POC engine*, playing an instrument fitted from the measurements:
     - 8 wave keyframes, picked where the spectrum changes most and drawn as curves (60–234 points each);
     - the measured amp and pitch envelopes, and a morph through the keyframes;
     - one noise band.
  2. *The ceiling:* the measured overtones played back directly, plus three noise bands.

To reproduce it, run the commands in the README's "Analyse recordings" section. The run takes a few seconds.

## Results

### Renders against the recordings

Each render's level is matched to the recording's first. ✓ meets the design's first-guess target, ✗ misses it.

| Note | Render | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise bands |
|---|---|---|---|---|---|---|---|
| Flute A4 | POC engine | 2.5 dB ✓ | 0.4 dB ✓ | +0.3 cents ✓ | 0 % ✓ | 5 % ✓ | 2.2 dB ✓ |
| Flute A4 | Ceiling | 0.6 dB ✓ | 0.2 dB ✓ | +0.1 cents ✓ | 0 % ✓ | 1 % ✓ | 0.8 dB ✓ |
| Violin A4 | POC engine | 1.6 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 4.0 dB ✗ |
| Violin A4 | Ceiling | 0.3 dB ✓ | 0.1 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ |
| First-guess target | | ≤ 3 dB | ≤ 2 dB | ≤ 3 cents | ≤ 10 % | ≤ 20 % | ≤ 3 dB |

The flute's vibrato is 4.99 Hz at ±7.7 cents. The violin's pitch wobbles only ±3.3 cents, which is too little to count as vibrato (see finding 6).

### Spectral keyframes needed

The overtone error of following each note with N spectral keyframes morphed over time, its level fitted frame by frame:

| Keyframes | 1 | 2 | 3 | 4 | 6 | 8 |
|---|---|---|---|---|---|---|
| Flute A4 | 5.2 dB | 4.0 dB | 3.0 dB | 2.8 dB | 2.5 dB | 2.3 dB |
| Violin A4 | 4.2 dB | 3.5 dB | 2.8 dB | 2.4 dB | 1.8 dB | 1.5 dB |

### Zone spacing

How far one recorded note's spectrum is from another's, by how many semitones apart they are. That is the overtone error of a zone played that far from the key it was measured at. Each cell is the mean over every pair of notes that far apart, with the largest in brackets.

| Semitones apart | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| Flute (13 notes) | 4.0 dB (5.3) | 4.5 dB (6.1) | 5.2 dB (8.3) | 5.8 dB (7.9) |
| Violin (6 notes) | 6.5 dB (7.5) | 5.7 dB (7.4) | 5.9 dB (7.5) | 6.0 dB (7.9) |

### Noise bands needed

RMS error of filter bands fitted to each note's noise spectrum:

| Bands | 1 | 2 | 3 |
|---|---|---|---|
| Flute A4 | 3.1 dB | 1.9 dB | 1.4 dB |
| Violin A4 | 2.8 dB | 2.4 dB | 2.3 dB |

The command's full report also lists the noise per octave band, the bands fitted, and the fitted instruments' keyframe times and point counts.

## Findings

1. **The analysis can be trusted to well under the targets.** The ceiling plays back exactly what was measured, then gets measured again. Both notes come back within 0.6 dB on overtones, 0.2 dB on level, 0.3 cents on pitch and 1.0 dB on noise. The tests check the same pieces on made-up signals whose overtones, vibrato and noise are known.
2. **The POC engine already gets close on sustained notes.** With 8 drawn keyframes, its overtones are within 2.5 dB (flute) and 1.6 dB (violin), and its level and pitch are nearly exact.
   - Drawn curves aren't the limit: the fitted keyframes, at 60–234 points each, keep their overtones within 0.07 dB of the measured spectra.
   - The limits are over time: at most 8 keyframes, and one noise band.
3. **Three or four keyframes reach 3 dB.** The error falls quickly up to three keyframes, then slowly. Most of the remaining 1.5–2.3 dB is change too fast for keyframes:
   - the overtones shimmer with the flute's 5 Hz vibrato;
   - the weakest overtones counted sit in the breath noise.

   With the measure's range cut from 40 dB to 30 or 20 dB, 8 keyframes come to 1.7 or 1.3 dB (flute) and 1.1 or 0.9 dB (violin).
4. **Neighbouring notes already differ by more than 3 dB.** Even one semitone apart, real notes differ by 4.0 dB (flute) and 6.5 dB (violin). Counting only the overtones within 20 dB of the strongest still gives 3.7 dB and 5.0 dB. The real instruments change from note to note, through the flute's fingerings and the violin's body resonances. So zone spacing can't be set by the 3 dB target, because even one zone per key would miss it. What matters is how fast the difference grows with distance:
   - *flute:* +0.5 dB at 2 semitones, +1.2 dB at 3, +1.8 dB at 4;
   - *violin:* no growth at all within 4 semitones.

   With zones every 3 semitones, every key is at most 1 semitone from its zone's root. That adds nothing beyond the difference the instruments have between neighbouring notes anyway.
5. **Noise needs three bands.**
   - With one band (the POC's), the flute render's noise is within 2.2 dB by octave. The violin render's is 4.0 dB off, and 9.5 dB short in its lowest octave.
   - With three bands, the ceiling's noise is within 0.8 dB (flute) and 1.0 dB (violin) by octave.
   - Finer detail fits less well. At the spacing of the gaps between overtones (441 Hz), three bands leave a 1.4 dB (flute) and 2.3 dB (violin) RMS error. The violin's noise has detail that no three bands follow.
   - The violin files were high-pass filtered and denoised by Iowa in 2014 ([library/SOURCES.md](../library/SOURCES.md)), so its lowest octave and its finer noise detail may be the editing's rather than the violin's.
   - The bands were fitted as adding in power, so each band needs its own noise source. One source through overlapping filters would interfere with itself. This matters for T6.5.
6. **Vibrato needs a threshold.** The violin's ±3.3-cent wobble measured 6.4 Hz here, and 4.2 Hz in an independent check over slightly different frames: it is too shallow and irregular to have a rate. A wobble now counts as vibrato from ±5 cents. The pitch envelope still reproduces shallower wobbles, and the render's vibrato is measured without the threshold, so a render can't lose vibrato by dipping under it.
7. **Pitch is unreliable in quiet frames.** More than 30 dB under a note's peak, pitch readings scatter by tens of cents from frame to frame, and the first fitted instruments followed them into their releases. The pitch envelope now follows the pitch only within 30 dB of the peak, median-filtered over 50 ms, and holds it after that. A steady offset survives, such as the violin ringing 6–9 cents sharp once the bow lets go.
8. **Linear morphing lags a fast-darkening release.** Morphing between keyframes blends amplitudes, so halfway between a bright and a dark keyframe the upper overtones are only 6 dB down.
   - In the flute's release, the recording's 12th overtone falls from −35 to −49 dB, while the POC render's stays at −24 to −30 dB. Its upper overtones then show the release's real pitch droop (−15 cents), which in the recording is buried in the noise.
   - Options for T6.3: morph harmonic levels in dB, or place keyframes more densely where the spectrum changes fast. T6.3 chose denser keyframes. The engine's morph stays a linear blend of two tables, which keeps the POC's sounds exactly as they were and costs nothing on the audio thread. Keyframe picking now keeps neighbouring keyframes within D = 12 dB of each other in every overtone within 40 dB of the strongest, as far as 8 keyframes allow; a step of 12 dB lags a morph in dB by at most 1.9 dB (2.9 dB at 15). A synthetic release whose upper overtones fade 30 dB faster than its fundamental over 0.2 s then stays within 1.9 dB between keyframes, where a bright and a dark keyframe alone miss by 8.2 dB. The keyframe table above was measured before this rule.

## Proposals

All agreed on 2026-11-28. The targets apply to sustained instruments.

| Measure | First guess (§5.3) | Proposed | Why |
|---|---|---|---|
| Overtone levels | ≤ 3 dB | ≤ 3 dB | Keyframes reach it with 3–4; the POC engine is at 1.6–2.5 dB; the ceiling at 0.3–0.6 dB |
| Level over time | ≤ 2 dB | ≤ 1 dB | Both renders are within 0.4 dB |
| Pitch | within 3 cents | within 2 cents | Both renders are within 0.3 cents; this leaves room for harder notes |
| Vibrato rate and depth | within 10 % and 20 % | unchanged, measured only where the recording's wobble is at least ±5 cents | Finding 6 |
| Noise band levels | within 3 dB | within 2 dB, with three bands | The ceiling is at 0.8–1.0 dB; one band is not enough for the violin |
| Listening | your approval | unchanged | |

- **Keyframes:** up to 8 per zone, as designed. Sustained notes need 3–4 to meet the overtone target; the rest is headroom.
- **Zone spacing:** every 3 semitones for the flute and violin, as designed (finding 4). The overtone target is checked at each zone's own key, where it was measured. Between those keys, the spacing rule applies: a key is at most 1 semitone from its zone's root.
- **Noise bands:** three, as designed, each from its own noise source (finding 5).
- **Decaying and inharmonic sounds** (guitar, piano, drums): their targets are set the same way once partials exist (T6.4), as §5.6 says.
- **For T7.1's analysis:** the vibrato threshold and the pitch rule from findings 6 and 7.
- **For T6.3:** decide between morphing in dB and denser keyframes (finding 8). Decided: denser keyframes.

## Listening

`synth-analyze spike` writes into `recordings/spike/`. Each note has three files, level-matched and raised together to a −3 dBFS peak:

- `flute-a4-1-recording.wav`, `flute-a4-2-poc-engine.wav`, `flute-a4-3-ceiling.wav`;
- `violin-a4-1-recording.wav`, `violin-a4-2-poc-engine.wav`, `violin-a4-3-ceiling.wav`.

The ceiling file is level-matched since the M4 review; in the files heard for T4.1 it played at its own level, unlike the POC engine's.

Things to listen for:
- the attack: breath and bow;
- the flute's vibrato shimmer;
- how much noise there is;
- the release.

The fitted POC instruments are beside them: `flute-a4-poc-engine.json` and `violin-a4-poc-engine.json`. Open one with **Open…** in the instrument editor and play it from the keyboard.
- Each plays its whole recorded note once, however long you hold the key: its envelopes have no sustain.
- It sounds right only at A4. Other keys transpose the same spectrum, which is what zones will avoid.

## Outcome

What you heard: the POC engine's flute and violin A4 sound exactly like the recordings. Two limits showed up, and both are planned:

- **Other keys sound off.** A fitted instrument is one measured note, transposed across the keyboard. Zones fix this: one per analysed note, every 3 semitones. T6.2 adds zones to the engine, T7.1 fits them from the recordings, and T7.2–T7.6 build each instrument's set.
- **Notes can't be short.** The spike's instruments play their whole recording whatever the key does, because their envelopes have no sustain. T7.1 now fits sustain loops over whole vibrato cycles, and the recorded release after note-off. A note then lasts as long as its key (mvp-design §5.2, step 6).

The agreed proposals, and where they went:

| Item | Where |
|---|---|
| Targets | mvp-design §5.3 |
| Vibrato threshold and the pitch rule (findings 6, 7) | mvp-design §5.2, step 3; T7.1 |
| Keyframes, zone spacing, three noise bands | mvp-design §5.2 and §5.6 |
| Each noise band with its own source (finding 5) | mvp-design §3.2; T6.5 |
| Morphing fast-darkening releases (finding 8) | T6.3 |
| Zoom in the curve editors, now that analysed curves are dense (your request) | mvp-design §2.9; T6.7 |
