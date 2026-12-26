# Double bass, plucked: analysis report

Written by `synth-analyze build library/double-bass-plucked.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**29 of 38 fitted zones meet every target.**

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pp E1 | Eb1–F1 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulE.E1B1 E1 | ring | 6 ms | 4 | 8 | 0.6 dB ✓ | 0.6 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | -0.0 dB ✓ |
| mf E1 | Eb1–F1 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulE.E1B1 E1 | ring | 0 ms | 4 | 8 | 1.0 dB ✓ | 0.5 dB ✓ | +1.2 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | +0.0 dB ✓ |
| ff E1 | Eb1–F1 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulE.E1B1 E1 | ring | 0 ms | 4 | 8 | 1.6 dB ✓ | 0.7 dB ✓ | +1.1 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | -0.0 dB ✓ |
| pp G1 | Gb1–Ab1 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulE.E1B1 G1 | ring | 0 ms | 4 | 9 | 0.9 dB ✓ | 0.6 dB ✓ | -7.7 cents ✗ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| mf G1 | Gb1–Ab1 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulE.E1B1 G1 | ring | 0 ms | 4 | 9 | 2.3 dB ✓ | 0.3 dB ✓ | -1.2 cents ✓ | no vibrato | no vibrato | 4.0 dB ✓ | – | +0.0 dB ✓ |
| ff G1 | Gb1–Ab1 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulE.E1B1 G1 | ring | 0 ms | 4 | 9 | 1.7 dB ✓ | 0.3 dB ✓ | -1.7 cents ✓ | no vibrato | no vibrato | 3.2 dB ✓ | – | -0.0 dB ✓ |
| pp Bb1 | A1–B1 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulA.A1B1 Bb1 | ring | 12 ms | 4 | 5 | 1.3 dB ✓ | 0.8 dB ✓ | -0.3 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| mf Bb1 | A1–B1 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulA.A1B1 Bb1 | ring | 0 ms | 4 | 0 | 0.6 dB ✓ | 0.4 dB ✓ | -0.6 cents ✓ | 20 % ✗ | 25 % ✗ | 1.6 dB ✓ | – | -0.0 dB ✓ |
| ff Bb1 | A1–B1 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulA.A1B1 Bb1 | ring | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.6 dB ✓ | +0.8 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | -0.0 dB ✓ |
| pp Db2 | C2–D2 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulA.C2B2 Db2 | ring | 1 ms | 4 | 4 | 0.9 dB ✓ | 0.6 dB ✓ | +1.0 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | -0.0 dB ✓ |
| mf Db2 | C2–D2 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulA.C2B2 Db2 | ring | 0 ms | 4 | 4 | 0.8 dB ✓ | 0.7 dB ✓ | +0.1 cents ✓ | 10 % ✓ | 12 % ✓ | 0.5 dB ✓ | – | +0.0 dB ✓ |
| ff Db2 | C2–D2 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulA.C2B2 Db2 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.8 dB ✓ | -0.0 cents ✓ | no vibrato | no vibrato | 2.4 dB ✓ | – | +0.0 dB ✓ |
| pp E2 | Eb2–F2 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulD.D2B2 E2 | ring | 5 ms | 4 | 5 | 0.6 dB ✓ | 0.5 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | +0.0 dB ✓ |
| mf E2 | Eb2–F2 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulD.D2B2 E2 | ring | 0 ms | 4 | 6 | 0.9 dB ✓ | 0.5 dB ✓ | -0.6 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| ff E2 | Eb2–F2 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulD.D2B2 E2 | ring | 0 ms | 4 | 6 | 2.0 dB ✓ | 0.6 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| pp G2 | Gb2–Ab2 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.G2B2 G2 | ring | 0 ms | 4 | 7 | 0.5 dB ✓ | 0.4 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 2.1 dB ✓ | – | +0.0 dB ✓ |
| mf G2 | Gb2–Ab2 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.G2B2 G2 | ring | 0 ms | 4 | 7 | 1.8 dB ✓ | 0.6 dB ✓ | +0.2 cents ✓ | no vibrato | no vibrato | 3.8 dB ✓ | – | +0.0 dB ✓ |
| ff G2 | Gb2–Ab2 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.G2B2 G2 | ring | 1 ms | 4 | 7 | 1.2 dB ✓ | 0.9 dB ✓ | +0.5 cents ✓ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.0 dB ✓ |
| pp Bb2 | A2–B2 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.G2B2 Bb2 | ring | 5 ms | 4 | 6 | 0.6 dB ✓ | 0.4 dB ✓ | +1.1 cents ✓ | no vibrato | no vibrato | 0.9 dB ✓ | – | +0.0 dB ✓ |
| mf Bb2 | A2–B2 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.G2B2 Bb2 | ring | 0 ms | 4 | 6 | 0.4 dB ✓ | 0.7 dB ✓ | +0.3 cents ✓ | no vibrato | no vibrato | 0.3 dB ✓ | – | -0.0 dB ✓ |
| ff Bb2 | A2–B2 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.G2B2 Bb2 | ring | 0 ms | 4 | 8 | 0.8 dB ✓ | 0.3 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| pp Db3 | C3–D3 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.C3B3 Db3 | ring | 0 ms | 4 | 5 | 0.8 dB ✓ | 0.5 dB ✓ | -0.2 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | +0.0 dB ✓ |
| mf Db3 | C3–D3 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.C3B3 Db3 | ring | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.3 dB ✓ | -0.4 cents ✓ | no vibrato | no vibrato | 2.2 dB ✓ | – | -0.0 dB ✓ |
| ff Db3 | C3–D3 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C3B3 Db3 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.4 dB ✓ | -0.7 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | -0.0 dB ✓ |
| pp E3 | Eb3–F3 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.C3B3 E3 | ring | 0 ms | 4 | 0 | 0.5 dB ✓ | 0.5 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.8 dB ✓ | – | +0.5 dB ✓ |
| mf E3 | Eb3–F3 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.C3B3 E3 | ring | 0 ms | 4 | 0 | 0.4 dB ✓ | 0.7 dB ✓ | -2.8 cents ✗ | no vibrato | no vibrato | 0.8 dB ✓ | – | +0.1 dB ✓ |
| ff E3 | Eb3–F3 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C3B3 E3 | ring | 0 ms | 4 | 6 | 0.6 dB ✓ | 0.5 dB ✓ | -5.3 cents ✗* | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| pp G3 | Gb3–Ab3 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.C3B3 G3 | ring | 0 ms | 16 | 0 | 3.5 dB ✗ | 0.3 dB ✓ | +0.9 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | -0.0 dB ✓ |
| mf G3 | Gb3–Ab3 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.C3B3 G3 | ring | 0 ms | 4 | 0 | 0.7 dB ✓ | 0.2 dB ✓ | +1.3 cents ✓ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| ff G3 | Gb3–Ab3 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C3B3 G3 | ring | 0 ms | 4 | 0 | 0.8 dB ✓ | 0.2 dB ✓ | -0.1 cents ✓ | no vibrato | no vibrato | 1.0 dB ✓ | – | +0.1 dB ✓ |
| pp Bb3 | A3–B3 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.C3B3 Bb3 | ring | 0 ms | 8 | 0 | 4.4 dB ✗ | 0.7 dB ✓ | +4.9 cents ✓* | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| mf Bb3 | A3–B3 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.C3B3 Bb3 | ring | 7 ms | 4 | 4 | 1.8 dB ✓ | 0.6 dB ✓ | +2.0 cents ✓ | no vibrato | no vibrato | 2.6 dB ✓ | – | +0.0 dB ✓ |
| ff Bb3 | A3–B3 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C3B3 Bb3 | ring | 2 ms | 4 | 4 | 1.6 dB ✓ | 0.4 dB ✓ | +1.3 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| pp D4 | C4–D4 | 0.00–0.45 (checked at 0.25) | Bass.pizz.pp.sulG.C4G4 D4 | ring | 2 ms | 16 | 0 | 2.7 dB ✓ | 1.0 dB ✓ | -1.9 cents ✓ | no vibrato | no vibrato | 1.2 dB ✓ | – | +0.0 dB ✓ |
| mf D4 | C4–D4 | 0.30–0.80 (checked at 0.55) | Bass.pizz.mf.sulD.C4D4 D4 | ring | 6 ms | 4 | 0 | 2.5 dB ✓ | 0.6 dB ✓ | -3.0 cents ✗ | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| ff C4 | C4–D4 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C4G4 C4 | ring | 0 ms | 4 | 0 | 0.6 dB ✓ | 1.0 dB ✓ | -2.6 cents ✗ | no vibrato | no vibrato | 2.5 dB ✓ | – | +0.0 dB ✓ |
| mf E4 | Eb4–F4 | 0.00–0.80 (checked at 0.55) | Bass.pizz.mf.sulG.C4G4 E4 | ring | 35 ms | 6 | 2 | 7.0 dB ✗* | 0.9 dB ✓ | -1.6 cents ✓ | no vibrato | no vibrato | 1.9 dB ✓ | – | -0.0 dB ✓ |
| ff E4 | Eb4–F4 | 0.65–1.00 (checked at 0.90) | Bass.pizz.ff.sulG.C4G4 E4 | ring | 0 ms | 4 | 0 | 1.8 dB ✓ | 0.2 dB ✓ | +0.0 cents ✓ | no vibrato | no vibrato | 2.7 dB ✓ | – | -0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 3 dB (3 decaying) | ≤ 1 dB | ≤ 2 cents | ≤ 10 % | ≤ 20 % | ≤ 2 dB (4 decaying) | ≤ +3 dB (held notes) | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

Onset noise: for a note that loops, how much closer its noise comes to its tone as it starts than over its loop, each rendered apart (#46): the level 9 in 10 of its start's 10 ms windows stay under, against the same over its loop. Its start lasts until its tone first comes within 3 dB of its level over the loop, and at least 0.1 s. Overtones and noise are checked as fitted, before the noise was held to its instrument's level (*Noise held to the instrument*).

## Levels

Levels. The instrument is levelled by its made zones (*Made*): the top layer's median made zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00, every made zone boosted 1.0 dB. The layer steps that follow, and the caps, are the fitted zones'. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| mf | 2.6 dB | 2.8 dB ✓ |
| pp | 0.2 dB | 0.8 dB ✓ |

## Made

The instrument plays a zone on every key, 117 in all, each made from smooth curves over the keys alone, one per layer, fitted from all 102 notes the recordings give. A made zone's overtones are partials: each starts between the model's level and its own curve's, and falls as its curves do. It plays no attack noise (T19.13); its loudness is the recordings', A-weighted over its first 0.4 s. The tables above are the fitted zones'.

Every key as played at each layer's velocity, held 1.5 s, against the next key: the steps one hears, over 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise and 3 dB of loudness. Fitted zones → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| pp | 9 → 0 | 7 → 1 | 17 → 5 | 8 → 4 | 10 → 0 |
| mf | 9 → 0 | 8 → 0 | 12 → 6 | 6 → 5 | 10 → 0 |
| ff | 5 → 0 | 8 → 0 | 8 → 2 | 4 → 7 | 6 → 0 |

A made zone's loudness lies 3.0 dB from that of the recording whose zone played its key before, at the median, and 12.8 dB at most.

## Noise held to the instrument

Each zone's noise and tone are rendered apart, and the noise measured against the tone over the zone's loop (or its recording's sustain) and above 2000 Hz. A zone whose noise comes closer to its tone than its layer's median zone's, either way, has its noise lowered to that median, by the further of the two; no zone is raised (#46). A note that loops also has its noise capped as it starts, until its tone comes within 3 dB of its level over the loop and for at least 0.1 s: no louder against the tone than over 9 in 10 of the loop's moments. Hiss counts only where the tone has something above 2000 Hz within 40 dB of its whole (– where it hasn't). The Overtones and Noise columns check each zone as fitted, before its noise was held: the hold changes only the noise, which both read.

| Zone | Noise against tone | Above 2 kHz | Layer's median | Above 2 kHz | Lowered by |
|---|---|---|---|---|---|
| pp E1 | -17.2 dB | – | -18.8 dB | 0.6 dB | 1.6 dB |
| mf E1 | -17.3 dB | – | -18.2 dB | -2.6 dB | 0.8 dB |
| ff E1 | -16.4 dB | – | -16.5 dB | – | 0.1 dB |
| pp G1 | -17.2 dB | – | -18.8 dB | 0.6 dB | 1.6 dB |
| mf G1 | -15.4 dB | – | -18.2 dB | -2.6 dB | 2.7 dB |
| ff G1 | -13.9 dB | – | -16.5 dB | – | 2.6 dB |
| pp Bb1 | -13.3 dB | – | -18.8 dB | 0.6 dB | 5.5 dB |
| ff Bb1 | -12.1 dB | – | -16.5 dB | – | 4.3 dB |
| ff Db2 | -11.5 dB | – | -16.5 dB | – | 4.9 dB |
| pp E2 | -18.4 dB | – | -18.8 dB | 0.6 dB | 0.5 dB |
| pp Bb2 | -14.2 dB | – | -18.8 dB | 0.6 dB | 4.6 dB |
| mf Bb2 | -16.1 dB | – | -18.2 dB | -2.6 dB | 2.1 dB |
| mf Db3 | -17.0 dB | – | -18.2 dB | -2.6 dB | 1.2 dB |
| ff Db3 | -16.1 dB | – | -16.5 dB | – | 0.4 dB |
| pp E3 | -1.7 dB | – | -18.8 dB | 0.6 dB | 17.1 dB |
| mf E3 | -13.0 dB | – | -18.2 dB | -2.6 dB | 5.2 dB |
| mf G3 | -15.8 dB | – | -18.2 dB | -2.6 dB | 2.4 dB |
| ff G3 | -11.5 dB | – | -16.5 dB | – | 5.0 dB |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| pp E1 | 0.3 dB | 0.6 dB | -0.0 cents | 1.5 dB |
| mf E1 | 0.3 dB | 0.6 dB | -0.0 cents | 0.9 dB |
| ff E1 | 0.4 dB | 0.7 dB | +0.5 cents | 0.7 dB |
| pp G1 | 0.5 dB | 0.6 dB | -1.6 cents | 1.7 dB |
| mf G1 | 0.4 dB | 0.3 dB | -0.5 cents | 0.6 dB |
| ff G1 | 0.4 dB | 0.3 dB | -0.9 cents | 1.3 dB |
| pp Bb1 | 0.5 dB | 0.8 dB | -0.7 cents | 2.6 dB |
| mf Bb1 | 0.3 dB | 0.5 dB | -0.3 cents | 2.2 dB |
| ff Bb1 | 0.2 dB | 0.7 dB | +0.3 cents | 1.3 dB |
| pp Db2 | 0.2 dB | 0.5 dB | +0.4 cents | 1.1 dB |
| mf Db2 | 0.2 dB | 0.3 dB | +0.3 cents | 0.9 dB |
| ff Db2 | 0.3 dB | 0.8 dB | -0.0 cents | 1.0 dB |
| pp E2 | 0.2 dB | 0.6 dB | -0.3 cents | 0.8 dB |
| mf E2 | 0.3 dB | 0.5 dB | -0.5 cents | 0.8 dB |
| ff E2 | 0.2 dB | 0.4 dB | +0.1 cents | 1.6 dB |
| pp G2 | 0.1 dB | 0.2 dB | -0.0 cents | 1.7 dB |
| mf G2 | 0.1 dB | 0.1 dB | +0.0 cents | 2.0 dB |
| ff G2 | 0.1 dB | 0.1 dB | -0.4 cents | 0.9 dB |
| pp Bb2 | 0.5 dB | 0.4 dB | +0.8 cents | 1.3 dB |
| mf Bb2 | 0.2 dB | 0.5 dB | +1.3 cents | 1.4 dB |
| ff Bb2 | 0.2 dB | 0.3 dB | -0.3 cents | 1.6 dB |
| pp Db3 | 0.1 dB | 0.3 dB | -0.1 cents | 2.6 dB |
| mf Db3 | 0.3 dB | 0.3 dB | +0.1 cents | 3.0 dB |
| ff Db3 | 0.1 dB | 0.2 dB | -0.1 cents | 4.3 dB |
| pp E3 | 0.4 dB | 0.7 dB | -0.2 cents | 1.0 dB |
| mf E3 | 0.6 dB | 0.9 dB | -1.1 cents | 1.8 dB |
| ff E3 | 0.1 dB | 0.3 dB | -2.2 cents | 0.6 dB |
| pp G3 | 2.7 dB | 0.2 dB | +0.4 cents | 0.9 dB |
| mf G3 | 0.5 dB | 0.1 dB | +0.0 cents | 1.0 dB |
| ff G3 | 0.2 dB | 0.2 dB | +0.5 cents | 0.9 dB |
| pp Bb3 | 2.6 dB | 0.8 dB | +12.2 cents | 2.8 dB |
| mf Bb3 | 0.5 dB | 0.5 dB | +0.1 cents | 3.6 dB |
| ff Bb3 | 0.4 dB | 0.1 dB | -0.6 cents | 1.5 dB |
| pp D4 | 2.6 dB | 0.7 dB | -5.0 cents | 3.0 dB |
| mf D4 | 3.6 dB | 0.6 dB | -1.4 cents | 3.1 dB |
| ff C4 | 0.8 dB | 1.1 dB | -0.6 cents | 1.5 dB |
| mf E4 | 3.9 dB | 0.9 dB | +0.3 cents | 3.5 dB |
| ff E4 | 1.2 dB | 0.2 dB | +1.5 cents | 1.9 dB |

## Misses

- **pp G1** (fits tried: 4 keyframes, 9 partials: 3.4 dB; 4 keyframes, 9 partials that may beat: 0.9 dB):
  - Pitch -7.7 cents (target 2 cents): the keyframes' tuning. The pitch is read from the first 12 overtones where the string's stretch puts them, and the keyframes play overtone 10 at its harmonic place, 68 cents under its own.
- **mf Bb1** (fits tried: 4 keyframes, 0 partials: 0.6 dB):
  - Vibrato 4.16 Hz ±6.3 cents against the recording's 5.21 Hz ±8.4 cents (target rate within 10 %, depth within 20 %): the pitch envelope.
  - Vibrato 4.16 Hz ±6.3 cents against the recording's 5.21 Hz ±8.4 cents (target rate within 10 %, depth within 20 %): the pitch envelope.
- **mf E3** (fits tried: 4 keyframes, 0 partials: 0.4 dB):
  - Pitch -2.8 cents (target 2 cents): the keyframes' tuning. The pitch is read from the first 12 overtones where the string's stretch puts them, and the keyframes play overtone 6 at its harmonic place, 29 cents under its own.
- **ff E3** (fits tried: 4 keyframes, 6 partials: 1.3 dB; 4 keyframes, 6 partials that may beat: 0.6 dB):
  - Pitch -5.3 cents (target 2 cents): the keyframes' tuning. The pitch is read from the first 12 overtones where the string's stretch puts them, and the keyframes play overtone 8 at its harmonic place, 50 cents under its own. The ceiling misses too (-2.2 cents): the measure reads this note's pitch no closer.
- **pp G3** (fits tried: 4 keyframes, 0 partials: 3.8 dB; 6 keyframes, 0 partials: 3.8 dB; 8 keyframes, 0 partials: 3.8 dB; 16 keyframes, 0 partials: 3.7 dB):
  - Overtones 3.5 dB (target 3 dB): band-limited tables. At G3 the engine's tables hold the first 63 overtones, to 12.3 kHz, as it keeps one table per octave, so the recording's overtones above them, within 40 dB of its strongest and below half the sample rate, don't play; over the 63 it holds, the overtones are within 2.0 dB.
- **pp Bb3** (fits tried: 4 keyframes, 0 partials: 4.7 dB; 6 keyframes, 0 partials: 4.7 dB; 8 keyframes, 0 partials: 4.4 dB; 16 keyframes, 0 partials: 4.5 dB):
  - Overtones 4.4 dB (target 3 dB): band-limited tables. At Bb3 the engine's tables hold the first 63 overtones, to 14.7 kHz, as it keeps one table per octave, so the recording's overtones above them, within 40 dB of its strongest and below half the sample rate, don't play; over the 63 it holds, the overtones are within 1.5 dB.
- **mf D4** (fits tried: 4 keyframes, 0 partials: 2.5 dB):
  - Pitch -3.0 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix.
- **ff C4** (fits tried: 4 keyframes, 0 partials: 0.6 dB):
  - Pitch -2.6 cents (target 2 cents): the keyframes' tuning. The pitch is read from the first 12 overtones where the string's stretch puts them, and the keyframes play overtone 6 at its harmonic place, 25 cents under its own.
- **mf E4** (fits tried: 4 keyframes, 2 partials: 7.1 dB; 4 keyframes, 2 partials that may beat: 7.1 dB; 6 keyframes, 2 partials: 7.1 dB; 6 keyframes, 2 partials that may beat: 7.1 dB; 8 keyframes, 2 partials: 7.2 dB; 8 keyframes, 2 partials that may beat: 7.2 dB; 16 keyframes, 2 partials: 7.3 dB; 16 keyframes, 2 partials that may beat: 7.3 dB):
  - Overtones 7.0 dB (target 3 dB): the keyframes' tuning. They play every overtone at its harmonic place, and the partials, at most 64, take only the strongest of a stretched string's overtones the measure hears for 0.2 s or more, so the rest play out of tune: overtone 37 lies 796 cents above where the keyframes play it. Of the error, 4 % lies in the 2 overtones played as partials (1.3 dB on average; with their shared level exact, their attacks and decays come to 0.6 dB) and 96 % in the 35 the keyframes play (8.8 dB on average; with every frame's level exact, they come to 2.0 dB).

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **pp Bb3**: Pitch +4.9 cents (target 2 cents): the pitch envelope. It moves every overtone together, so overtones that drift apart in pitch are heard at their mix. The ceiling misses too (+12.2 cents): the measure reads this note's pitch no closer.

## Left out

- E4: no pp recording; the other layers cover its velocities.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| pp E1 | E1 (41.2 Hz) | -15.4 dB | partials | 0.24, 0.39, 0.73, 1.87 s | 4 | 18, 53, 5, 36 |
| mf E1 | E1 (41.2 Hz) | -10.9 dB | partials | 0.25, 0.45, 0.75, 2.69 s | 3, own level | 23, 96, 5, 61 |
| ff E1 | E1 (41.2 Hz) | -2.2 dB | partials | 0.55, 1.11, 2.09, 3.13 s | 3 | 24, 14, 5, 62 |
| pp G1 | G1 (49.0 Hz) | 6.8 dB | own levels | 0.08, 0.25, 0.37, 0.50 s | 3 | 25, 29, 5, 42 |
| mf G1 | G1 (49.0 Hz) | -1.5 dB | partials | 0.23, 0.36, 0.56, 1.99 s | 5 | 26, 33, 5, 53 |
| ff G1 | G1 (49.0 Hz) | -1.4 dB | partials | 0.17, 0.31, 0.54, 1.75 s | 5, own level | 31, 25, 5, 62 |
| pp Bb1 | Bb1 (58.3 Hz) | -14.5 dB | partials | 0.19, 0.26, 0.30, 0.33 s | 6 | 24, 42, 5, 44 |
| mf Bb1 | Bb1 (58.3 Hz) | -12.4 dB | – | 0.05, 0.09, 0.21, 0.34 s | 6, own level | 38, 39, 5, 36 |
| ff Bb1 | Bb1 (58.3 Hz) | 0.1 dB | – | 0.11, 0.37, 0.78, 1.26 s | 4, own level | 77, 24, 5, 49 |
| pp Db2 | Db2 (69.3 Hz) | -3.7 dB | partials | 0.13, 0.28, 0.69, 1.41 s | 3, own level | 26, 91, 5, 34 |
| mf Db2 | Db2 (69.3 Hz) | -14.8 dB | – | 0.10, 0.29, 0.74, 1.14 s | 3, own level | 36, 124, 5, 27 |
| ff Db2 | Db2 (69.3 Hz) | -5.7 dB | – | 0.20, 0.63, 0.90, 1.48 s | 4, own level | 57, 40, 5, 39 |
| pp E2 | E2 (82.4 Hz) | -3.2 dB | keyframes, 10 % | 0.23, 0.32, 0.39, 0.68 s | 3 | 41, 77, 5, 66 |
| mf E2 | E2 (82.4 Hz) | -10.9 dB | partials | 0.18, 0.48, 0.76, 0.96 s | 6, own level | 30, 118, 5, 80 |
| ff E2 | E2 (82.4 Hz) | -6.4 dB | partials | 0.29, 0.47, 0.82, 1.35 s | 8, own level | 45, 55, 5, 84 |
| pp G2 | G2 (98.0 Hz) | -0.8 dB | – | 0.09, 0.26, 0.49, 0.90 s | 4, own level | 20, 72, 5, 50 |
| mf G2 | G2 (98.0 Hz) | 4.4 dB | keyframes | 0.27, 0.87, 1.43, 3.11 s | 6 | 32, 25, 5, 88 |
| ff G2 | G2 (98.0 Hz) | 2.2 dB | partials | 0.37, 0.61, 1.21, 2.85 s | 7, own level | 37, 36, 5, 93 |
| pp Bb2 | Bb2 (116.5 Hz) | -9.5 dB | – | 0.04, 0.18, 0.26, 0.49 s | 3 | 28, 73, 5, 55 |
| mf Bb2 | Bb2 (116.5 Hz) | -6.6 dB | – | 0.17, 0.34, 0.43, 0.68 s | 4, own level | 26, 32, 5, 50 |
| ff Bb2 | Bb2 (116.5 Hz) | -7.9 dB | partials | 0.11, 0.17, 0.45, 1.46 s | 7 | 25, 37, 5, 76 |
| pp Db3 | Db3 (138.6 Hz) | -9.5 dB | partials | 0.13, 0.27, 0.58, 1.31 s | 7, own level | 20, 99, 5, 84 |
| mf Db3 | Db3 (138.6 Hz) | -8.7 dB | – | 0.16, 0.56, 1.30, 1.76 s | 4 | 21, 47, 5, 84 |
| ff Db3 | Db3 (138.6 Hz) | -8.0 dB | – | 0.16, 0.63, 1.01, 1.60 s | 3 | 25, 39, 5, 88 |
| pp E3 | E3 (164.8 Hz) | -13.6 dB | – | 0.09, 0.11, 0.18, 0.26 s | 4, own level | 52, 129, 5, 49 |
| mf E3 | E3 (164.8 Hz) | -12.5 dB | – | 0.09, 0.11, 0.16, 0.20 s | 4 | 42, 70, 5, 61 |
| ff E3 | E3 (164.8 Hz) | -11.0 dB | partials | 0.09, 0.36, 0.62, 0.90 s | 6 | 24, 53, 5, 64 |
| pp G3 | G3 (196.0 Hz) | -9.6 dB | – | 0.26, 0.34, 0.57, 1.19, 1.25, 1.26, 1.30, 1.31, 1.32, 1.33, 1.34, 1.35, 1.36, 1.37, 1.41, 1.42 s | 4, own level | 79, 83, 17, 59 |
| mf G3 | G3 (196.0 Hz) | -6.8 dB | – | 0.05, 0.46, 0.61, 0.79 s | 6, own level | 46, 52, 5, 57 |
| ff G3 | G3 (196.0 Hz) | -8.6 dB | – | 0.09, 0.34, 0.79, 1.30 s | 7 | 21, 34, 5, 78 |
| pp Bb3 | Bb3 (233.1 Hz) | -12.8 dB | – | 0.13, 0.30, 0.51, 0.66, 0.67, 0.68, 0.69, 0.70 s | 6 | 37, 46, 9, 25 |
| mf Bb3 | Bb3 (233.1 Hz) | -13.8 dB | keyframes | 0.04, 0.25, 0.41, 0.80 s | 3 | 86, 67, 5, 104 |
| ff Bb3 | Bb3 (233.1 Hz) | -11.0 dB | partials | 0.14, 0.36, 0.58, 1.44 s | 5, own level | 84, 70, 5, 91 |
| pp D4 | D4 (293.7 Hz) | -14.9 dB | – | 0.08, 0.10, 0.12, 0.22, 0.23, 0.24, 0.25, 0.26, 0.27, 0.28, 0.29, 0.30, 0.31, 0.32, 0.33, 0.34 s | 6, own level | 19, 20, 17, 21 |
| mf D4 | D4 (293.7 Hz) | -15.5 dB | – | 0.07, 0.40, 0.41, 0.42 s | 8 | 18, 21, 5, 27 |
| ff C4 | C4 (261.6 Hz) | -16.2 dB | – | 0.11, 0.12, 0.14, 0.19 s | 6 | 18, 22, 5, 32 |
| mf E4 | E4 (329.6 Hz) | -20.4 dB | own levels | 0.09, 0.15, 0.18, 0.24, 0.27, 0.44 s | 7, own level | 22, 22, 7, 36 |
| ff E4 | E4 (329.6 Hz) | -13.9 dB | – | 0.07, 0.49, 0.70, 0.73 s | 8 | 36, 23, 5, 60 |
