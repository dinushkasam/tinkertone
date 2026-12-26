# Acoustic guitar: analysis report

Written by `synth-analyze build library/guitar.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**42 of 44 fitted zones meet every target**, 1 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp E2 | Eb2–F2 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulE.E2B2.mono E2 | ring | 0 ms | 4 | 14 | 1.2 dB ✓ | 0.5 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| mf E2 | Eb2–F2 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulE.E2B2.mono E2 | ring | 0 ms | 4 | 13 | 1.6 dB ✓ | 0.8 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.7 dB ✓ | – | -0.0 dB ✓ |
| ff E2 | Eb2–F2 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulE.E2B2.mono E2 | ring | 0 ms | 4 | 22 | 1.8 dB ✓ | 0.5 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| pp G2 | Gb2–Ab2 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulE.E2B2.mono G2 | ring | 0 ms | 4 | 9 | 1.4 dB ✓ | 0.4 dB ✓ | +1.2 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | -0.0 dB ✓ |
| mf G2 | Gb2–Ab2 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulE.E2B2.mono G2 | ring | 0 ms | 4 | 10 | 1.0 dB ✓ | 0.3 dB ✓ | +1.9 cents ✓ | 0 % ✓ | 24 % ✗* | 2.8 dB ✓ | – | +0.0 dB ✓ |
| ff G2 | Gb2–Ab2 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulE.E2B2.mono G2 | ring | 0 ms | 4 | 18 | 1.6 dB ✓ | 0.6 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | +0.0 dB ✓ |
| pp Bb2 | A2–B2 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulA.A2B2.mono Bb2 | ring | 6 ms | 4 | 13 | 1.2 dB ✓ | 0.6 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| mf Bb2 | A2–B2 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulA.A2B2.mono Bb2 | ring | 5 ms | 4 | 10 | 1.1 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| ff Bb2 | A2–B2 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulA.A2B2.mono Bb2 | ring | 0 ms | 4 | 10 | 0.5 dB ✓ | 0.4 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | -0.0 dB ✓ |
| pp Db3 | C3–D3 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulA.C3B3.mono Db3 | ring | 6 ms | 4 | 12 | 2.3 dB ✓ | 0.5 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.1 dB ✓ |
| mf Db3 | C3–D3 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulA.C3B3.mono Db3 | ring | 0 ms | 4 | 21 | 1.6 dB ✓ | 0.7 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | +0.0 dB ✓ |
| ff Db3 | C3–D3 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulA.C3B3.mono Db3 | ring | 0 ms | 4 | 13 | 1.5 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | -0.0 dB ✓ |
| pp E3 | Eb3–F3 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulD.D3B3.mono E3 | ring | 4 ms | 4 | 6 | 1.4 dB ✓ | 0.6 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | -0.0 dB ✓ |
| mf E3 | Eb3–F3 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulD.D3B3.mono E3 | ring | 0 ms | 4 | 32 | 1.0 dB ✓ | 0.3 dB ✓ | +0.4 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| ff E3 | Eb3–F3 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulD.D3B3.mono E3 | ring | 0 ms | 4 | 12 | 1.7 dB ✓ | 0.9 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| pp G3 | Gb3–Ab3 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulG.G3B3.mono G3 | ring | 3 ms | 4 | 10 | 1.4 dB ✓ | 0.4 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 1.7 dB ✓ | – | -0.0 dB ✓ |
| mf G3 | Gb3–Ab3 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulD.D3B3.mono G3 | ring | 0 ms | 4 | 6 | 1.0 dB ✓ | 0.7 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| ff G3 | Gb3–Ab3 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulG.G3B3.mono G3 | ring | 0 ms | 4 | 10 | 1.4 dB ✓ | 0.5 dB ✓ | -0.5 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| pp Bb3 | A3–B3 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulE.C3B3.mono Bb3 | ring | 5 ms | 4 | 5 | 1.6 dB ✓ | 0.5 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| mf Bb3 | A3–B3 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulD.D3B3.mono Bb3 | ring | 1 ms | 4 | 9 | 0.7 dB ✓ | 0.4 dB ✓ | -2.1 cents ✓* | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| ff Bb3 | A3–B3 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulA.C3B3.mono Bb3 | ring | 1 ms | 4 | 7 | 1.3 dB ✓ | 0.4 dB ✓ | +1.4 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | -0.0 dB ✓ |
| pp Db4 | C4–D4 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulB.C4B4.mono Db4 | ring | 2 ms | 4 | 8 | 1.0 dB ✓ | 0.3 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| mf Db4 | C4–D4 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulG.C4B4.mono Db4 | ring | 0 ms | 4 | 4 | 1.4 dB ✓ | 0.6 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | -0.0 dB ✓ |
| ff Db4 | C4–D4 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulB.C4B4.mono Db4 | ring | 1 ms | 4 | 11 | 2.3 dB ✓ | 0.2 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | +0.0 dB ✓ |
| pp E4 | Eb4–F4 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulD.C4Ab4.mono E4 | ring | 2 ms | 4 | 6 | 1.7 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.3 dB ✓ | – | -0.0 dB ✓ |
| mf E4 | Eb4–F4 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sul_E.E4B4.mono E4 | ring | 0 ms | 4 | 13 | 1.8 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.3 dB ✓ | – | -0.0 dB ✓ |
| ff E4 | Eb4–F4 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.E4B4.mono E4 | ring | 0 ms | 4 | 11 | 2.1 dB ✓ | 0.2 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| pp G4 | Gb4–Ab4 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sul_E.E4B4.mono G4 | ring | 1 ms | 4 | 7 | 1.3 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| mf G4 | Gb4–Ab4 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sul_E.E4B4.mono G4 | ring | 2 ms | 4 | 15 | 2.8 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| ff G4 | Gb4–Ab4 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.E4B4.mono G4 | ring | 1 ms | 4 | 10 | 2.5 dB ✓ | 0.5 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| pp Bb4 | A4–B4 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulG.C4B4.mono Bb4 | ring | 12 ms | 4 | 3 | 1.9 dB ✓ | 0.4 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| mf Bb4 | A4–B4 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sul_E.E4B4.mono Bb4 | ring | 1 ms | 4 | 15 | 2.4 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.5 dB ✓ | – | +0.0 dB ✓ |
| ff Bb4 | A4–B4 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.E4B4.mono Bb4 | ring | 0 ms | 4 | 9 | 1.6 dB ✓ | 0.6 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | +1.5 dB ✗ |
| pp Db5 | C5–D5 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sulG.C5Db5.mono Db5 | ring | 10 ms | 4 | 3 | 1.5 dB ✓ | 0.1 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | +0.0 dB ✓ |
| mf Db5 | C5–D5 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sulB.C5Gb5.mono Db5 | ring | 1 ms | 4 | 4 | 2.2 dB ✓ | 0.4 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 2.9 dB ✓ | – | -0.0 dB ✓ |
| ff Db5 | C5–D5 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sulB.C5Gb5.mono Db5 | ring | 1 ms | 4 | 5 | 2.8 dB ✓ | 0.3 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.8 dB ✓ | – | +0.0 dB ✓ |
| pp Eb5 | Eb5–F5 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sul_E.C5B5.mono Eb5 | ring | 20 ms | 4 | 5 | 1.6 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.0 dB ✓ | – | -0.0 dB ✓ |
| mf E5 | Eb5–F5 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sul_E.C5B5.mono E5 | ring | 1 ms | 4 | 6 | 1.3 dB ✓ | 0.2 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 3.4 dB ✓ | – | -0.0 dB ✓ |
| ff Eb5 | Eb5–F5 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.C5Bb5.mono Eb5 | ring | 1 ms | 4 | 6 | 1.3 dB ✓ | 0.2 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| pp Ab5 | Gb5–Ab5 | 0.00–0.45 (checked at 0.25) | Guitar.pp.sul_E.C5B5.mono Ab5 | ring | 10 ms | 4 | 13 | 2.5 dB ✓ | 0.5 dB ✓ | +0.1 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| mf Gb5 | Gb5–Ab5 | 0.30–0.80 (checked at 0.55) | Guitar.mf.sul_E.C5B5.mono Gb5 | ring | 1 ms | 4 | 4 | 2.7 dB ✓ | 0.4 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 3.1 dB ✓ | – | +0.0 dB ✓ |
| ff G5 | Gb5–Ab5 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.C5Bb5.mono G5 | ring | 1 ms | 4 | 5 | 1.0 dB ✓ | 0.2 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| mf Bb5 | A5–B5 | 0.00–0.80 (checked at 0.55) | Guitar.mf.sul_E.C5B5.mono Bb5 | ring | 1 ms | 4 | 4 | 1.0 dB ✓ | 0.2 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.0 dB ✓ |
| ff Bb5 | A5–B5 | 0.65–1.00 (checked at 0.90) | Guitar.ff.sul_E.C5Bb5.mono Bb5 | ring | 1 ms | 4 | 4 | 0.7 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 3.5 dB ✓ | – | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 1.2 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 3.1 dB | 4.7 dB ✗ |
| pp | 1.6 dB | 3.6 dB ✗ |

Capped: these zones play short of their level, either because their sound is too quiet at amp 1 even boosted the most, +12 dB (their amp stays at 1), or because the zone at their keys in the next louder layer plays short, and no zone plays louder than that one at the same velocity. The ceiling is the loudest the zone may play, its peak at gain 1 and velocity 0.9.

| Zone | Ceiling | Short by |
|---|---|---|
| ff Bb4 | -13.1 dBFS | 1.5 dB |

## Made

The instrument plays a zone on every key, 135 in all, each made from smooth curves over the keys alone, one per layer, fitted from all 113 notes the recordings give. A made zone's overtones are partials: each starts between the model's level and its own curve's, and falls as its curves do. It plays no attack noise (T19.13); its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise and 3 dB of loudness. Fitted zones → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| pp | 13 → 0 | 14 → 1 | 12 → 1 | 9 → 22 | 12 → 0 |
| mf | 10 → 0 | 13 → 0 | 11 → 8 | 8 → 23 | 7 → 0 |
| ff | 11 → 0 | 13 → 0 | 10 → 1 | 12 → 15 | 12 → 0 |

A made zone's loudness lies 2.3 dB from that of the recording whose zone played its key before, at the median, and 23.6 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp E2 | -24.9 dB | – | -25.0 dB | -11.0 dB | 0.1 dB |
| mf E2 | -21.8 dB | – | -25.3 dB | -10.2 dB | 3.5 dB |
| ff E2 | -22.6 dB | 3.2 dB | -22.6 dB | 0.0 dB | 3.2 dB |
| pp G2 | -20.6 dB | – | -25.0 dB | -11.0 dB | 4.4 dB |
| mf G2 | -19.1 dB | – | -25.3 dB | -10.2 dB | 6.2 dB |
| ff G2 | -16.4 dB | 9.1 dB | -22.6 dB | 0.0 dB | 9.1 dB |
| mf Bb2 | -24.1 dB | – | -25.3 dB | -10.2 dB | 1.2 dB |
| pp Db3 | -14.0 dB | 7.3 dB | -25.0 dB | -11.0 dB | 18.3 dB |
| mf Db3 | -19.5 dB | -10.5 dB | -25.3 dB | -10.2 dB | 5.8 dB |
| ff Db3 | -21.0 dB | 0.6 dB | -22.6 dB | 0.0 dB | 1.6 dB |
| mf E3 | -25.3 dB | -6.1 dB | -25.3 dB | -10.2 dB | 4.1 dB |
| pp Bb3 | -23.5 dB | – | -25.0 dB | -11.0 dB | 1.5 dB |
| mf Bb3 | -28.8 dB | -4.5 dB | -25.3 dB | -10.2 dB | 5.7 dB |
| pp Db4 | -33.8 dB | -3.0 dB | -25.0 dB | -11.0 dB | 8.0 dB |
| ff Db4 | -17.9 dB | 3.7 dB | -22.6 dB | 0.0 dB | 4.7 dB |
| pp G4 | -21.2 dB | -13.6 dB | -25.0 dB | -11.0 dB | 3.7 dB |
| ff G4 | -14.5 dB | 0.0 dB | -22.6 dB | 0.0 dB | 8.1 dB |
| pp Bb4 | -23.7 dB | -6.2 dB | -25.0 dB | -11.0 dB | 4.8 dB |
| ff Bb4 | -6.0 dB | 1.0 dB | -22.6 dB | 0.0 dB | 16.6 dB |
| pp Db5 | -30.3 dB | -0.5 dB | -25.0 dB | -11.0 dB | 10.5 dB |
| mf Db5 | -28.0 dB | 3.4 dB | -25.3 dB | -10.2 dB | 13.6 dB |
| ff Db5 | -23.2 dB | 5.8 dB | -22.6 dB | 0.0 dB | 5.8 dB |
| mf E5 | -25.0 dB | -10.8 dB | -25.3 dB | -10.2 dB | 0.3 dB |
| ff Eb5 | -12.4 dB | -5.9 dB | -22.6 dB | 0.0 dB | 10.2 dB |
| pp Ab5 | -24.2 dB | -14.6 dB | -25.0 dB | -11.0 dB | 0.8 dB |
| mf Gb5 | -22.0 dB | -2.3 dB | -25.3 dB | -10.2 dB | 7.9 dB |
| ff G5 | -16.3 dB | -13.5 dB | -22.6 dB | 0.0 dB | 6.3 dB |
| mf Bb5 | -19.3 dB | -9.9 dB | -25.3 dB | -10.2 dB | 6.0 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp E2 | 0.2 dB | 0.2 dB | +0.1 cents | 3.3 dB |
| mf E2 | 0.2 dB | 0.3 dB | +0.0 cents | 3.9 dB |
| ff E2 | 0.1 dB | 0.4 dB | -0.0 cents | 2.4 dB |
| pp G2 | 0.3 dB | 0.3 dB | -0.0 cents | 2.3 dB |
| mf G2 | 0.2 dB | 0.2 dB | +0.0 cents | 1.9 dB |
| ff G2 | 0.3 dB | 0.2 dB | +0.0 cents | 1.4 dB |
| pp Bb2 | 0.3 dB | 0.3 dB | +0.5 cents | 0.9 dB |
| mf Bb2 | 0.3 dB | 0.4 dB | +0.1 cents | 1.5 dB |
| ff Bb2 | 0.1 dB | 0.5 dB | +0.5 cents | 2.8 dB |
| pp Db3 | 1.1 dB | 0.4 dB | -0.2 cents | 2.3 dB |
| mf Db3 | 0.3 dB | 0.1 dB | -0.0 cents | 2.1 dB |
| ff Db3 | 0.3 dB | 0.2 dB | +0.1 cents | 1.2 dB |
| pp E3 | 0.2 dB | 0.2 dB | -0.0 cents | 0.7 dB |
| mf E3 | 0.3 dB | 0.3 dB | +0.1 cents | 0.7 dB |
| ff E3 | 0.2 dB | 0.1 dB | -0.1 cents | 3.0 dB |
| pp G3 | 0.6 dB | 0.2 dB | +0.1 cents | 1.4 dB |
| mf G3 | 0.1 dB | 0.2 dB | -0.0 cents | 0.7 dB |
| ff G3 | 0.2 dB | 0.2 dB | +0.0 cents | 0.7 dB |
| pp Bb3 | 0.6 dB | 0.2 dB | +0.4 cents | 1.7 dB |
| mf Bb3 | 0.2 dB | 0.3 dB | +2.4 cents | 1.1 dB |
| ff Bb3 | 0.2 dB | 0.3 dB | +0.1 cents | 0.7 dB |
| pp Db4 | 0.4 dB | 0.3 dB | +0.4 cents | 1.3 dB |
| mf Db4 | 0.2 dB | 0.1 dB | -0.1 cents | 4.5 dB |
| ff Db4 | 0.4 dB | 0.2 dB | +0.1 cents | 1.7 dB |
| pp E4 | 0.9 dB | 0.1 dB | -0.1 cents | 3.4 dB |
| mf E4 | 0.2 dB | 0.1 dB | +0.1 cents | 2.1 dB |
| ff E4 | 0.2 dB | 0.2 dB | +0.1 cents | 3.5 dB |
| pp G4 | 0.3 dB | 0.4 dB | +0.1 cents | 1.9 dB |
| mf G4 | 1.0 dB | 0.2 dB | +0.1 cents | 3.7 dB |
| ff G4 | 0.2 dB | 0.1 dB | -0.0 cents | 1.8 dB |
| pp Bb4 | 0.3 dB | 0.3 dB | -0.2 cents | 2.7 dB |
| mf Bb4 | 1.1 dB | 0.1 dB | -0.0 cents | 4.5 dB |
| ff Bb4 | 0.3 dB | 0.1 dB | +0.0 cents | 1.5 dB |
| pp Db5 | 0.2 dB | 0.1 dB | +0.1 cents | 2.2 dB |
| mf Db5 | 0.2 dB | 0.0 dB | -0.1 cents | 2.3 dB |
| ff Db5 | 0.1 dB | 0.1 dB | +0.0 cents | 1.9 dB |
| pp Eb5 | 0.2 dB | 0.4 dB | -0.0 cents | 2.8 dB |
| mf E5 | 0.2 dB | 0.0 dB | -0.0 cents | 1.8 dB |
| ff Eb5 | 0.3 dB | 0.1 dB | -0.0 cents | 1.5 dB |
| pp Ab5 | 1.6 dB | 0.5 dB | -0.1 cents | 1.9 dB |
| mf Gb5 | 0.3 dB | 0.1 dB | -0.0 cents | 3.3 dB |
| ff G5 | 0.2 dB | 0.1 dB | +0.0 cents | 1.5 dB |
| mf Bb5 | 0.2 dB | 0.1 dB | +0.2 cents | 2.5 dB |
| ff Bb5 | 0.1 dB | 0.1 dB | -0.0 cents | 2.8 dB |

## Misses

- **mf G2** (fits tried: 4 keyframes, 10 partials: 2.0 dB; 4 keyframes, 10 partials that may beat: 1.0 dB):
  - Vibrato 10.00 Hz ±3.9 cents against the recording's 10.00 Hz ±5.2 cents (target rate within 10 %, depth within 20 %): the pitch envelope.
- **ff Bb4** (fits tried: 4 keyframes, 9 partials: 1.9 dB; 4 keyframes, 9 partials that may beat: 1.6 dB):
  - Balance +1.5 dB (target within ±1 dB): the zone plays 1.5 dB too quietly against the other zones of its layer than its recording does.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **mf Bb3**: Pitch -2.1 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix. The ceiling misses too (+2.4 cents): the measure reads this note's pitch no closer.

## Left out

- Bb5: no pp recording; the other layers cover its velocities.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp E2 | E2 (82.4 Hz) | -10.9 dB | partials | 0.09, 0.35, 1.23, 3.71 s | 5 | 136, 46, 5, 189 |
| mf E2 | E2 (82.4 Hz) | -16.8 dB | partials | 0.16, 0.38, 0.74, 2.22 s | 4 | 51, 49, 5, 112 |
| ff E2 | E2 (82.4 Hz) | -10.2 dB | partials | 0.51, 0.87, 1.14, 8.44 s | 3, own level | 105, 109, 5, 274 |
| pp G2 | G2 (98.0 Hz) | -12.9 dB | keyframes | 0.07, 0.29, 1.05, 4.13 s | 3, own level | 159, 155, 5, 131 |
| mf G2 | G2 (98.0 Hz) | -6.8 dB | – | 0.35, 0.67, 1.31, 3.62 s | 3 | 64, 62, 5, 141 |
| ff G2 | G2 (98.0 Hz) | -6.3 dB | partials | 0.26, 0.54, 0.92, 5.25 s | 4, own level | 85, 74, 5, 96 |
| pp Bb2 | Bb2 (116.5 Hz) | -4.1 dB | keyframes | 0.25, 0.52, 0.84, 3.07 s | 8 | 116, 68, 5, 157 |
| mf Bb2 | Bb2 (116.5 Hz) | -2.7 dB | partials | 0.11, 0.26, 0.68, 2.62 s | 6 | 43, 35, 5, 90 |
| ff Bb2 | Bb2 (116.5 Hz) | -2.5 dB | partials | 0.24, 0.53, 0.97, 1.73 s | 3, own level | 53, 17, 5, 82 |
| pp Db3 | Db3 (138.6 Hz) | -26.4 dB | partials | 0.10, 0.23, 0.88, 1.99 s | 6 | 66, 163, 5, 103 |
| mf Db3 | Db3 (138.6 Hz) | -23.9 dB | partials | 0.12, 0.24, 0.78, 3.76 s | 8, own level | 55, 107, 5, 124 |
| ff Db3 | Db3 (138.6 Hz) | -18.3 dB | partials | 0.23, 0.43, 0.79, 3.65 s | 3, own level | 42, 63, 5, 123 |
| pp E3 | E3 (164.8 Hz) | -9.9 dB | partials | 0.18, 0.44, 0.84, 5.14 s | 4 | 77, 82, 5, 329 |
| mf E3 | E3 (164.8 Hz) | -11.9 dB | keyframes, 10 % | 0.10, 0.54, 3.00, 4.74 s | 4, own level | 499, 137, 5, 172 |
| ff E3 | E3 (164.8 Hz) | -13.2 dB | partials | 0.35, 0.59, 0.83, 6.17 s | 4, own level | 160, 63, 5, 490 |
| pp G3 | G3 (196.0 Hz) | -14.8 dB | partials | 0.10, 0.33, 0.49, 2.44 s | 5, own level | 55, 74, 5, 158 |
| mf G3 | G3 (196.0 Hz) | -4.8 dB | partials | 0.20, 0.62, 1.42, 3.44 s | 6, own level | 70, 47, 5, 257 |
| ff G3 | G3 (196.0 Hz) | -7.4 dB | partials | 0.03, 0.21, 0.70, 2.48 s | 6, own level | 67, 26, 5, 226 |
| pp Bb3 | Bb3 (233.1 Hz) | -2.9 dB | – | 0.07, 0.22, 0.43, 1.22 s | 4, own level | 70, 55, 5, 137 |
| mf Bb3 | Bb3 (233.1 Hz) | -0.8 dB | – | 0.14, 0.30, 0.43, 1.50 s | 5, own level | 69, 59, 5, 174 |
| ff Bb3 | Bb3 (233.1 Hz) | 8.9 dB | partials | 0.02, 0.05, 0.31, 0.37 s | 5 | 135, 26, 5, 196 |
| pp Db4 | Db4 (277.2 Hz) | -7.3 dB | partials | 0.11, 0.32, 0.55, 1.66 s | 8, own level | 129, 95, 5, 166 |
| mf Db4 | Db4 (277.2 Hz) | -7.3 dB | partials | 0.22, 0.33, 0.38, 2.05 s | 8, own level | 63, 25, 5, 198 |
| ff Db4 | Db4 (277.2 Hz) | -10.2 dB | partials | 0.05, 0.17, 0.48, 1.19 s | 6 | 18, 19, 5, 115 |
| pp E4 | E4 (329.6 Hz) | -12.4 dB | keyframes, 10 % | 0.04, 0.17, 0.36, 2.20 s | 6 | 76, 63, 5, 205 |
| mf E4 | E4 (329.6 Hz) | -15.3 dB | partials | 0.05, 0.16, 0.47, 1.67 s | 8, own level | 46, 81, 5, 156 |
| ff E4 | E4 (329.6 Hz) | -10.0 dB | partials | 0.16, 0.27, 0.52, 1.52 s | 7, own level | 134, 18, 5, 208 |
| pp G4 | G4 (392.0 Hz) | -25.6 dB | partials | 0.07, 0.20, 0.31, 0.73 s | 7, own level | 71, 99, 5, 108 |
| mf G4 | G4 (392.0 Hz) | -16.6 dB | partials | 0.04, 0.18, 0.81, 2.35 s | 5 | 184, 44, 5, 179 |
| ff G4 | G4 (392.0 Hz) | -10.1 dB | partials | 0.06, 0.16, 0.34, 1.95 s | 8 | 220, 16, 5, 206 |
| pp Bb4 | Bb4 (466.2 Hz) | -29.7 dB | partials | 0.07, 0.18, 0.30, 0.51 s | 4, own level | 50, 80, 5, 83 |
| mf Bb4 | Bb4 (466.2 Hz) | -15.7 dB | partials | 0.06, 0.17, 0.36, 2.21 s | 7 | 196, 50, 5, 200 |
| ff Bb4 | Bb4 (466.2 Hz) | 12.0 dB | keyframes, 10 % | 0.06, 0.20, 0.48, 1.40 s | 8 | 123, 14, 5, 206 |
| pp Db5 | Db5 (554.4 Hz) | -22.2 dB | partials | 0.05, 0.11, 0.21, 0.52 s | 3 | 45, 54, 5, 87 |
| mf Db5 | Db5 (554.4 Hz) | -6.4 dB | partials | 0.02, 0.14, 0.32, 1.08 s | 7 | 42, 15, 5, 134 |
| ff Db5 | Db5 (554.4 Hz) | -5.2 dB | partials | 0.02, 0.05, 0.18, 0.45 s | 5 | 171, 5, 5, 203 |
| pp Eb5 | Eb5 (622.3 Hz) | -19.7 dB | partials | 0.06, 0.11, 0.19, 0.62 s | 5, own level | 42, 39, 5, 78 |
| mf E5 | E5 (659.3 Hz) | 5.1 dB | keyframes | 0.08, 0.16, 0.26, 0.58 s | 6 | 36, 15, 5, 70 |
| ff Eb5 | Eb5 (622.3 Hz) | -10.1 dB | own levels | 0.03, 0.06, 0.20, 0.45 s | 7, own level | 42, 8, 5, 94 |
| pp Ab5 | Ab5 (830.6 Hz) | -27.3 dB | partials | 0.06, 0.09, 0.31, 0.40 s | 7, own level | 22, 29, 5, 33 |
| mf Gb5 | Gb5 (740.0 Hz) | -9.5 dB | partials | 0.03, 0.14, 0.32, 0.59 s | 4 | 62, 10, 5, 129 |
| ff G5 | G5 (784.0 Hz) | -10.2 dB | own levels | 0.03, 0.14, 0.22, 0.42 s | 4 | 26, 6, 5, 72 |
| mf Bb5 | Bb5 (932.3 Hz) | -11.7 dB | own levels | 0.02, 0.09, 0.17, 0.31 s | 6, own level | 21, 4, 5, 59 |
| ff Bb5 | Bb5 (932.3 Hz) | -3.8 dB | own levels | 0.02, 0.08, 0.22, 0.38 s | 6 | 28, 7, 5, 74 |
