# Drums: analysis report

Written by `synth-analyze build library/drums.json` from the recordings that `tools/fetch-recordings.sh` downloads (MVP design §5). Each fitted zone's note is rendered through the engine at its key, velocity and sample rate, the key let go where the player let go, and measured against its recording over its first 3 s (§5.3). ✓ meets the target, ✗ misses it.

**23 of 30 fitted zones meet every target**, 2 of them held to their ceiling for a measure it misses too (*Held to the ceiling*).

## Zones

| Zone | Keys | Velocities | Recording | Holds | Onset | Keyframes | Partials | Overtones | Level | Pitch | Vibrato rate | Vibrato depth | Noise | Onset noise | Balance |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| v2 C2 | C2 | 0.00–0.30 (checked at 0.15) | BDrumNew_hit_v2_rr1_Sum | once | 0 ms | 1 | 4 | 3.3 dB ✓ | 0.7 dB ✓ | – | no vibrato | no vibrato | 1.6 dB ✓ | – | +0.0 dB ✓ |
| v3 C2 | C2 | 0.20–0.55 (checked at 0.38) | BDrumNew_hit_v3_rr1_Sum | once | 0 ms | 1 | 5 | 2.8 dB ✓ | 0.7 dB ✓ | – | no vibrato | no vibrato | 1.0 dB ✓ | – | +0.0 dB ✓ |
| v5 C2 | C2 | 0.45–0.80 (checked at 0.62) | BDrumNew_hit_v5_rr1_Sum | once | 0 ms | 1 | 13 | 2.4 dB ✓ | 0.7 dB ✓ | – | no vibrato | no vibrato | 0.7 dB ✓ | – | +0.0 dB ✓ |
| v7 C2 | C2 | 0.70–1.00 (checked at 0.85) | BDrumNew_hit_v7_rr1_Sum | once | 0 ms | 1 | 13 | 2.5 dB ✓ | 0.5 dB ✓ | – | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| v3 D2 | D2 | 0.00–0.25 (checked at 0.12) | Snare2_HitSN_v3_rr1_Mid | once | 0 ms | 1 | 11 | 2.6 dB ✓ | 0.5 dB ✓ | – | no vibrato | no vibrato | 2.0 dB ✗ | – | +0.0 dB ✓ |
| v5 D2 | D2 | 0.15–0.45 (checked at 0.30) | Snare2_HitSN_v5_rr1_Mid | once | 0 ms | 1 | 9 | 2.4 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| v6 D2 | D2 | 0.35–0.65 (checked at 0.50) | Snare2_HitSN_v6_rr1_Mid | once | 0 ms | 1 | 14 | 2.9 dB ✓ | 0.8 dB ✓ | – | no vibrato | no vibrato | 0.9 dB ✓ | – | +0.0 dB ✓ |
| v7 D2 | D2 | 0.55–0.85 (checked at 0.70) | Snare2_HitSN_v7_rr1_Mid | once | 0 ms | 1 | 9 | 3.0 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 1.5 dB ✓ | – | +0.0 dB ✓ |
| v9 D2 | D2 | 0.75–1.00 (checked at 0.88) | Snare2_HitSN_v9_rr1_Mid | once | 0 ms | 1 | 10 | 2.5 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.9 dB ✓ | – | +0.0 dB ✓ |
| v1 Gb2 | Gb2 | 0.00–0.30 (checked at 0.15) | HiHat_HitC_v1_rr1_Mid | once | 0 ms | 1 | 9 | 2.8 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 2.6 dB ✓* | – | +0.0 dB ✓ |
| v2 Gb2 | Gb2 | 0.20–0.55 (checked at 0.38) | HiHat_HitC_v2_rr1_Mid | once | 0 ms | 1 | 9 | 5.0 dB ✗* | 0.5 dB ✓ | – | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| v3 Gb2 | Gb2 | 0.45–0.80 (checked at 0.62) | HiHat_HitC_v3_rr1_Mid | once | 0 ms | 1 | 12 | 4.4 dB ✗ | 0.8 dB ✓ | – | no vibrato | no vibrato | 2.3 dB ✓* | – | +0.0 dB ✓ |
| v4 Gb2 | Gb2 | 0.70–1.00 (checked at 0.85) | HiHat_HitC_v4_rr1_Mid | once | 0 ms | 1 | 15 | 5.7 dB ✗ | 0.5 dB ✓ | – | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| pedal Ab2 | Ab2 | 0.00–1.00 (checked at 0.50) | HiHat_Close_rr1_Mid | once | 0 ms | 1 | 13 | 2.1 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.6 dB ✓ | – | +0.0 dB ✓ |
| v2 A2 | A2 | 0.00–0.38 (checked at 0.19) | TomL_HitS_v2_rr1_Mid | once | 0 ms | 1 | 14 | 2.0 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| v3 A2 | A2 | 0.28–0.72 (checked at 0.50) | TomL_HitS_v3_rr1_Mid | once | 0 ms | 1 | 16 | 2.6 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 0.3 dB ✓ | – | +0.0 dB ✓ |
| v4 A2 | A2 | 0.62–1.00 (checked at 0.81) | TomL_HitS_v4_rr1_Mid | once | 0 ms | 1 | 15 | 2.9 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.4 dB ✓ | – | +0.0 dB ✓ |
| open Bb2 | Bb2 | 0.00–1.00 (checked at 0.50) | HiHat_HitO_rr1_Mid | once | 1 ms | 1 | 16 | 4.1 dB ✗ | 0.2 dB ✓ | – | no vibrato | no vibrato | 0.6 dB ✓ | – | +0.0 dB ✓ |
| v2 C3 | C3 | 0.00–0.38 (checked at 0.19) | TomH_HitS_v2_rr1_Mid | once | 0 ms | 1 | 14 | 1.9 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.6 dB ✓ | – | +0.0 dB ✓ |
| v3 C3 | C3 | 0.28–0.72 (checked at 0.50) | TomH_HitS_v3_rr1_Mid | once | 0 ms | 1 | 14 | 2.8 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.4 dB ✓ | – | +0.0 dB ✓ |
| v4 C3 | C3 | 0.62–1.00 (checked at 0.81) | TomH_HitS_v4_rr1_Mid | once | 0 ms | 1 | 13 | 3.1 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 0.5 dB ✓ | – | +0.0 dB ✓ |
| pp Db3 | Db3 | 0.00–0.38 (checked at 0.19) | susCymb2_hit_stick_pp1 | once | 0 ms | 1 | 16 | 3.5 dB ✓ | 0.2 dB ✓ | – | no vibrato | no vibrato | 2.0 dB ✓ | – | +0.0 dB ✓ |
| mp Db3 | Db3 | 0.28–0.72 (checked at 0.50) | susCymb2_hit_stick_mp1 | once | 0 ms | 1 | 14 | 4.8 dB ✗* | 0.4 dB ✓ | – | no vibrato | no vibrato | 1.9 dB ✓ | – | +0.0 dB ✓ |
| mf Db3 | Db3 | 0.62–1.00 (checked at 0.81) | susCymb2_hit_stick_mf1 | once | 0 ms | 1 | 16 | 5.2 dB ✗* | 0.5 dB ✓ | – | no vibrato | no vibrato | 0.6 dB ✓ | – | +0.0 dB ✓ |
| pp Eb3 | Eb3 | 0.00–0.38 (checked at 0.19) | susCymb1_hit_stick_pp1 | once | 0 ms | 1 | 16 | 1.5 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 1.1 dB ✓ | – | +0.0 dB ✓ |
| mp Eb3 | Eb3 | 0.28–0.72 (checked at 0.50) | susCymb1_hit_stick_mp1 | once | 0 ms | 1 | 16 | 2.3 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 0.7 dB ✓ | – | +0.0 dB ✓ |
| f Eb3 | Eb3 | 0.62–1.00 (checked at 0.81) | susCymb1_hit_stick_f1 | once | 0 ms | 1 | 15 | 1.9 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 1.3 dB ✓ | – | +0.0 dB ✓ |
| pp F3 | F3 | 0.00–0.38 (checked at 0.19) | susCymb1_hit_bell_pp1 | once | 0 ms | 1 | 16 | 3.1 dB ✓ | 0.4 dB ✓ | – | no vibrato | no vibrato | 2.2 dB ✓* | – | +0.0 dB ✓ |
| mf F3 | F3 | 0.28–0.72 (checked at 0.50) | susCymb1_hit_bell_mf1 | once | 0 ms | 1 | 16 | 2.7 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 1.9 dB ✓ | – | +0.0 dB ✓ |
| fff F3 | F3 | 0.62–1.00 (checked at 0.81) | susCymb1_hit_bell_fff1 | once | 0 ms | 1 | 16 | 3.3 dB ✓ | 0.3 dB ✓ | – | no vibrato | no vibrato | 1.4 dB ✓ | – | +0.0 dB ✓ |
| Target | | | | | | ≤ 8 | ≤ 64 | ≤ 4 dB | ≤ 1 dB | – | – | – | ≤ 2 dB | – | within ±1 dB |

Holds: *loop* sustains over a loop while the key is down and plays the recorded release after it; *ring* plays the recorded decay while the key is down and fades when it is let go; *once* plays the whole recording whatever the key does.

Balance: how much louder (−) or quieter (+) a zone plays, at its velocity through the velocity curve (1.5), against the median zone of its layer than its recording does against theirs. The other measures match each note's overall level first, so only this one shows a zone out of step with its layer.

## Levels

Levels. The top layer's median zone peaks at -10.0 dBFS ✓ at velocity 0.9 (target -10 dBFS, within ±1 dB), at the instrument's gain 1.00. Each layer plays under the next louder one at the same velocity, on top of the velocity curve, by as much as its recordings do (`recorded_dynamics`), less what the velocity curve gives between the layers' velocities, and never less than 0; the step is the median over the keys both have of the difference in the zones' peaks (within ±1 dB of the step set).

| Layer | Step set | Step played |
|---|---|---|
| 1 under the loudest | 1.9 dB | 1.9 dB ✓ |
| 2 under the loudest | 0.0 dB | 0.0 dB ✓ |
| 3 under the loudest | 0.0 dB | 0.0 dB ✓ |
| v3 | 0.0 dB | 0.0 dB ✓ |

## Designed

Pieces designed rather than recorded (`designed`). Each plays its sound on its key over every velocity, which the velocity curve scales, and peaks at velocity 0.9 at the instrument's gain against -10 dBFS plus its `level_db` (within ±1 dB).

| Sound | Key | Target | Peak |
|---|---|---|---|
| `designed/bass-drum.json` | B1 | -10.0 dBFS | -10.0 dBFS ✓ |

## Ceiling

Each zone's recording resynthesised outside the engine: its measured overtones played back directly, with its noise whichever of three ways comes closest: 3 bands at its measured level frame by frame (MVP design §5.6), or 3 or 8 bands each at its own measured level. Measured as the renders are, it shows how close any fit could come with the analysis as it stands.

A drum's strike changes faster than the windows that measure it (100 ms for its modes and noise), so played back from its measurements it is smeared twice, while the fit undoes the smearing: a zone can come closer than its ceiling.

| Zone | Overtones | Level | Pitch | Noise |
|---|---|---|---|---|
| v2 C2 | 1.9 dB | 1.0 dB | – | 1.8 dB |
| v3 C2 | 2.2 dB | 1.1 dB | – | 0.8 dB |
| v5 C2 | 1.9 dB | 1.0 dB | – | 1.7 dB |
| v7 C2 | 2.0 dB | 0.8 dB | – | 0.7 dB |
| v3 D2 | 1.9 dB | 0.7 dB | – | 1.9 dB |
| v5 D2 | 2.8 dB | 0.6 dB | – | 1.4 dB |
| v6 D2 | 2.8 dB | 1.1 dB | – | 1.4 dB |
| v7 D2 | 2.8 dB | 0.7 dB | – | 1.5 dB |
| v9 D2 | 2.4 dB | 0.7 dB | – | 0.8 dB |
| v1 Gb2 | 3.9 dB | 1.1 dB | – | 3.0 dB |
| v2 Gb2 | 4.2 dB | 1.2 dB | – | 3.8 dB |
| v3 Gb2 | 3.5 dB | 0.8 dB | – | 2.8 dB |
| v4 Gb2 | 3.4 dB | 1.3 dB | – | 1.3 dB |
| pedal Ab2 | 1.7 dB | 0.8 dB | – | 1.3 dB |
| v2 A2 | 2.4 dB | 0.4 dB | – | 2.0 dB |
| v3 A2 | 1.7 dB | 0.4 dB | – | 0.6 dB |
| v4 A2 | 1.7 dB | 0.4 dB | – | 1.3 dB |
| open Bb2 | 2.1 dB | 0.4 dB | – | 1.4 dB |
| v2 C3 | 2.1 dB | 0.5 dB | – | 1.2 dB |
| v3 C3 | 1.5 dB | 0.4 dB | – | 0.5 dB |
| v4 C3 | 1.8 dB | 0.4 dB | – | 0.4 dB |
| pp Db3 | 3.1 dB | 1.0 dB | – | 2.6 dB |
| mp Db3 | 4.0 dB | 0.7 dB | – | 3.3 dB |
| mf Db3 | 4.3 dB | 0.9 dB | – | 1.2 dB |
| pp Eb3 | 1.3 dB | 0.6 dB | – | 1.4 dB |
| mp Eb3 | 2.8 dB | 0.8 dB | – | 1.7 dB |
| f Eb3 | 2.5 dB | 1.2 dB | – | 1.6 dB |
| pp F3 | 2.8 dB | 0.5 dB | – | 2.8 dB |
| mf F3 | 2.6 dB | 0.5 dB | – | 2.2 dB |
| fff F3 | 4.1 dB | 1.0 dB | – | 4.2 dB |

## Misses

- **v3 D2** (fits tried: 11 partials, noise fitted to all of it in 3 bands: overtones 2.8 dB, noise 2.6 dB; 11 partials that may beat, noise fitted to all of it in 3 bands: overtones 2.8 dB, noise 2.6 dB; 11 partials, noise fitted to what they leave in 3 bands: overtones 2.7 dB, noise 2.3 dB; 11 partials that may beat, noise fitted to what they leave in 3 bands: overtones 2.7 dB, noise 2.3 dB; 11 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 2.8 dB, noise 2.7 dB; 11 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 2.8 dB, noise 2.7 dB; 11 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 2.7 dB, noise 2.4 dB; 11 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 2.7 dB, noise 2.4 dB; 11 partials, noise fitted to all of it in 4 bands: overtones 2.8 dB, noise 2.5 dB; 11 partials that may beat, noise fitted to all of it in 4 bands: overtones 2.8 dB, noise 2.5 dB; 11 partials, noise fitted to what they leave in 5 bands: overtones 2.6 dB, noise 2.0 dB; 11 partials that may beat, noise fitted to what they leave in 5 bands: overtones 2.6 dB, noise 2.0 dB; 11 partials, noise fitted to all of it in 4 bands, each at its own level: overtones 2.8 dB, noise 2.7 dB; 11 partials that may beat, noise fitted to all of it in 4 bands, each at its own level: overtones 2.8 dB, noise 2.7 dB; 11 partials, noise fitted to what they leave in 5 bands, each at its own level: overtones 2.7 dB, noise 2.3 dB; 11 partials that may beat, noise fitted to what they leave in 5 bands, each at its own level: overtones 2.7 dB, noise 2.3 dB):
  - Noise bands 2.0 dB (target 2 dB, ceiling 1.9 dB): noise bands. Up to eight filters, under one level envelope or each with its own, and their gains moved by the offset common to every octave, still leave the noise this far off by octave.
- **v2 Gb2** (fits tried: 9 partials, noise fitted to all of it in 3 bands: overtones 5.0 dB, noise 2.4 dB; 9 partials that may beat, noise fitted to all of it in 3 bands: overtones 5.0 dB, noise 2.4 dB; 9 partials, noise fitted to what they leave in 3 bands: overtones 5.0 dB, noise 2.4 dB; 9 partials that may beat, noise fitted to what they leave in 3 bands: overtones 5.0 dB, noise 2.4 dB; 9 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 5.8 dB, noise 3.8 dB; 9 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 5.8 dB, noise 3.8 dB; 9 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.8 dB, noise 3.8 dB; 9 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.8 dB, noise 3.8 dB; 9 partials, noise fitted to all of it in 6 bands: overtones 5.1 dB, noise 1.4 dB; 9 partials that may beat, noise fitted to all of it in 6 bands: overtones 5.1 dB, noise 1.4 dB; 9 partials, noise fitted to what they leave in 6 bands: overtones 5.0 dB, noise 1.3 dB; 9 partials that may beat, noise fitted to what they leave in 6 bands: overtones 5.0 dB, noise 1.3 dB; 9 partials, noise fitted to all of it in 6 bands, each at its own level: overtones 5.7 dB, noise 2.5 dB; 9 partials that may beat, noise fitted to all of it in 6 bands, each at its own level: overtones 5.7 dB, noise 2.5 dB; 9 partials, noise fitted to what they leave in 6 bands, each at its own level: overtones 5.7 dB, noise 2.4 dB; 9 partials that may beat, noise fitted to what they leave in 6 bands, each at its own level: overtones 5.7 dB, noise 2.4 dB):
  - Overtones 5.0 dB (target 4 dB, ceiling 4.2 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.
- **v3 Gb2** (fits tried: 12 partials, noise fitted to all of it in 3 bands: overtones 4.5 dB, noise 2.3 dB; 12 partials that may beat, noise fitted to all of it in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials, noise fitted to what they leave in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials that may beat, noise fitted to what they leave in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials, noise fitted to all of it in 3 bands: overtones 4.5 dB, noise 2.3 dB; 12 partials that may beat, noise fitted to all of it in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials, noise fitted to what they leave in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials that may beat, noise fitted to what they leave in 3 bands: overtones 4.4 dB, noise 2.3 dB; 12 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB; 12 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.5 dB, noise 2.8 dB):
  - Overtones 4.4 dB (target 4 dB, ceiling 3.5 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.
- **v4 Gb2** (fits tried: 15 partials, noise fitted to all of it in 3 bands: overtones 5.7 dB, noise 1.3 dB; 15 partials that may beat, noise fitted to all of it in 3 bands: overtones 5.8 dB, noise 1.3 dB; 15 partials, noise fitted to what they leave in 3 bands: overtones 5.7 dB, noise 1.3 dB; 15 partials that may beat, noise fitted to what they leave in 3 bands: overtones 5.8 dB, noise 1.3 dB; 15 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 5.8 dB, noise 1.5 dB; 15 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 5.8 dB, noise 1.5 dB; 15 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.8 dB, noise 1.5 dB; 15 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.8 dB, noise 1.5 dB; 15 partials, noise fitted to all of it in 6 bands: overtones 6.1 dB, noise 1.2 dB; 15 partials that may beat, noise fitted to all of it in 6 bands: overtones 6.2 dB, noise 1.2 dB; 15 partials, noise fitted to what they leave in 6 bands: overtones 6.1 dB, noise 1.2 dB; 15 partials that may beat, noise fitted to what they leave in 6 bands: overtones 6.2 dB, noise 1.2 dB; 15 partials, noise fitted to all of it in 6 bands, each at its own level: overtones 6.2 dB, noise 1.3 dB; 15 partials that may beat, noise fitted to all of it in 6 bands, each at its own level: overtones 6.3 dB, noise 1.3 dB; 15 partials, noise fitted to what they leave in 6 bands, each at its own level: overtones 6.2 dB, noise 1.3 dB; 15 partials that may beat, noise fitted to what they leave in 6 bands, each at its own level: overtones 6.3 dB, noise 1.3 dB):
  - Overtones 5.7 dB (target 4 dB, ceiling 3.4 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.
- **open Bb2** (fits tried: 16 partials, noise fitted to all of it in 3 bands: overtones 4.5 dB, noise 1.3 dB; 16 partials that may beat, noise fitted to all of it in 3 bands: overtones 4.7 dB, noise 1.3 dB; 16 partials, noise fitted to what they leave in 3 bands: overtones 4.3 dB, noise 1.2 dB; 16 partials that may beat, noise fitted to what they leave in 3 bands: overtones 4.4 dB, noise 1.5 dB; 16 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 4.6 dB, noise 1.5 dB; 16 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 4.7 dB, noise 1.5 dB; 16 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.4 dB, noise 1.5 dB; 16 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 4.4 dB, noise 1.7 dB; 16 partials, noise fitted to all of it in 7 bands: overtones 4.5 dB, noise 0.9 dB; 16 partials that may beat, noise fitted to all of it in 7 bands: overtones 4.7 dB, noise 0.9 dB; 16 partials, noise fitted to what they leave in 6 bands: overtones 4.1 dB, noise 0.6 dB; 16 partials that may beat, noise fitted to what they leave in 7 bands: overtones 4.7 dB, noise 0.9 dB; 16 partials, noise fitted to all of it in 7 bands, each at its own level: overtones 4.5 dB, noise 1.1 dB; 16 partials that may beat, noise fitted to all of it in 7 bands, each at its own level: overtones 4.7 dB, noise 1.1 dB; 16 partials, noise fitted to what they leave in 6 bands, each at its own level: overtones 4.2 dB, noise 0.9 dB; 16 partials that may beat, noise fitted to what they leave in 7 bands, each at its own level: overtones 4.7 dB, noise 1.1 dB):
  - Overtones 4.1 dB (target 4 dB, ceiling 2.1 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.
- **mp Db3** (fits tried: 14 partials, noise fitted to all of it in 3 bands: overtones 4.8 dB, noise 1.9 dB; 14 partials that may beat, noise fitted to all of it in 3 bands: overtones 5.0 dB, noise 1.9 dB; 14 partials, noise fitted to what they leave in 3 bands: overtones 4.8 dB, noise 1.9 dB; 14 partials that may beat, noise fitted to what they leave in 3 bands: overtones 5.0 dB, noise 1.9 dB; 14 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 5.9 dB, noise 4.0 dB; 14 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 6.1 dB, noise 4.0 dB; 14 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.7 dB, noise 4.0 dB; 14 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.9 dB, noise 4.0 dB; 14 partials, noise fitted to all of it in 7 bands: overtones 5.6 dB, noise 1.8 dB; 14 partials that may beat, noise fitted to all of it in 7 bands: overtones 5.8 dB, noise 1.9 dB; 14 partials, noise fitted to what they leave in 5 bands: overtones 5.1 dB, noise 2.4 dB; 14 partials that may beat, noise fitted to what they leave in 5 bands: overtones 5.2 dB, noise 2.4 dB; 14 partials, noise fitted to all of it in 7 bands, each at its own level: overtones 5.0 dB, noise 2.5 dB; 14 partials that may beat, noise fitted to all of it in 7 bands, each at its own level: overtones 5.2 dB, noise 2.4 dB; 14 partials, noise fitted to what they leave in 5 bands, each at its own level: overtones 4.8 dB, noise 2.6 dB; 14 partials that may beat, noise fitted to what they leave in 5 bands, each at its own level: overtones 4.9 dB, noise 2.7 dB):
  - Overtones 4.8 dB (target 4 dB, ceiling 4.0 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.
- **mf Db3** (fits tried: 16 partials, noise fitted to all of it in 3 bands: overtones 5.4 dB, noise 1.0 dB; 16 partials that may beat, noise fitted to all of it in 3 bands: overtones 5.4 dB, noise 1.0 dB; 16 partials, noise fitted to what they leave in 3 bands: overtones 5.3 dB, noise 0.9 dB; 16 partials that may beat, noise fitted to what they leave in 3 bands: overtones 5.4 dB, noise 0.9 dB; 16 partials, noise fitted to all of it in 3 bands, each at its own level: overtones 5.7 dB, noise 1.4 dB; 16 partials that may beat, noise fitted to all of it in 3 bands, each at its own level: overtones 5.7 dB, noise 1.4 dB; 16 partials, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.8 dB, noise 1.3 dB; 16 partials that may beat, noise fitted to what they leave in 3 bands, each at its own level: overtones 5.9 dB, noise 1.3 dB; 16 partials, noise fitted to all of it in 5 bands: overtones 5.4 dB, noise 0.8 dB; 16 partials that may beat, noise fitted to all of it in 5 bands: overtones 5.3 dB, noise 0.8 dB; 16 partials, noise fitted to what they leave in 6 bands: overtones 5.3 dB, noise 0.6 dB; 16 partials that may beat, noise fitted to what they leave in 6 bands: overtones 5.2 dB, noise 0.6 dB; 16 partials, noise fitted to all of it in 5 bands, each at its own level: overtones 5.5 dB, noise 1.1 dB; 16 partials that may beat, noise fitted to all of it in 5 bands, each at its own level: overtones 5.5 dB, noise 1.1 dB; 16 partials, noise fitted to what they leave in 6 bands, each at its own level: overtones 5.6 dB, noise 1.0 dB; 16 partials that may beat, noise fitted to what they leave in 6 bands, each at its own level: overtones 5.6 dB, noise 1.0 dB):
  - Overtones 5.2 dB (target 4 dB, ceiling 4.3 dB): partials. Each of the drum's modes is one partial with one attack and one or two exponential decays, or a beat with one other sine, at most 64; a cymbal's modes are many and close together, beat as they decay and come and go in its noise.

## Held to the ceiling

Where a zone misses a target and its ceiling (the recording resynthesised outside the engine, *Ceiling*) misses it too, no fit within the engine's model is known to come closer, so the zone is held to the ceiling's value instead, marked * in *Zones* (#162). These zones meet those targets of their own; each line names the limit.

- **v1 Gb2**: Noise bands 2.6 dB (target 2 dB, ceiling 3.0 dB): noise bands. Up to eight filters, under one level envelope or each with its own, and their gains moved by the offset common to every octave, still leave the noise this far off by octave.
- **v3 Gb2**: Noise bands 2.3 dB (target 2 dB, ceiling 2.8 dB): noise bands. Up to eight filters, under one level envelope or each with its own, and their gains moved by the offset common to every octave, still leave the noise this far off by octave.
- **pp F3**: Noise bands 2.2 dB (target 2 dB, ceiling 2.8 dB): noise bands. Up to eight filters, under one level envelope or each with its own, and their gains moved by the offset common to every octave, still leave the noise this far off by octave.

## Fits

Gain: how far each zone's amp was scaled down to set its level (Levels), or above 0 dB its boost past amp 1; the zone that needs the most plays its loudest point at 1. Amp carries: for a zone with partials and keyframes, the keyframes' level at their least share of the partials' (*keyframes*), at the share a tenth of the frames fall under (*keyframes, 10 %*), or the partials' level (*partials*), whichever misses its targets least: by its worst miss relative to its target, the level it falls short of at amp 1 counted against the balance target; then by how many targets it holds, then by which plays louder at amp 1. Where the one chosen so misses a target, the keyframes and partials may each take a level of their own under an amp carrying the louder (*own levels*), kept if it misses less. Noise bands: how many, and *own level* where the noise plays at its own level rather than scaled by the amp; a pitched zone's noise is fitted both ways, and the way kept is chosen along with what the amp carries, as above.

| Zone | Pitch | Gain | Amp carries | Keyframes at | Noise bands | Envelope points (amp, pitch, morph, noise) |
|---|---|---|---|---|---|---|
| v2 C2 | C2 (65.4 Hz) | -3.3 dB | – | 0.00 s | 3 | 3, 2, 2, 72 |
| v3 C2 | C2 (65.4 Hz) | -4.5 dB | – | 0.00 s | 3 | 3, 2, 2, 77 |
| v5 C2 | C2 (65.4 Hz) | -5.0 dB | – | 0.00 s | 3 | 3, 2, 2, 62 |
| v7 C2 | C2 (65.4 Hz) | -4.8 dB | – | 0.00 s | 3 | 3, 2, 2, 91 |
| v3 D2 | D2 (73.4 Hz) | -2.9 dB | – | 0.00 s | 5 | 3, 2, 2, 12 |
| v5 D2 | D2 (73.4 Hz) | -17.7 dB | – | 0.00 s | 3 | 3, 2, 2, 9 |
| v6 D2 | D2 (73.4 Hz) | -3.0 dB | – | 0.00 s | 5 | 3, 2, 2, 27 |
| v7 D2 | D2 (73.4 Hz) | -6.1 dB | – | 0.00 s | 5 | 3, 2, 2, 36 |
| v9 D2 | D2 (73.4 Hz) | 0.0 dB | – | 0.00 s | 4 | 3, 2, 2, 31 |
| v1 Gb2 | Gb2 (92.5 Hz) | -21.5 dB | – | 0.00 s | 4 | 3, 2, 2, 24 |
| v2 Gb2 | Gb2 (92.5 Hz) | -12.4 dB | – | 0.00 s | 6 | 3, 2, 2, 27 |
| v3 Gb2 | Gb2 (92.5 Hz) | -19.3 dB | – | 0.00 s | 3 | 3, 2, 2, 26 |
| v4 Gb2 | Gb2 (92.5 Hz) | -11.0 dB | – | 0.00 s | 3 | 3, 2, 2, 27 |
| pedal Ab2 | Ab2 (103.8 Hz) | -16.3 dB | – | 0.00 s | 3 | 3, 2, 2, 28 |
| v2 A2 | A2 (110.0 Hz) | -6.2 dB | – | 0.00 s | 6 | 3, 2, 2, 64 |
| v3 A2 | A2 (110.0 Hz) | -11.1 dB | – | 0.00 s | 4 | 3, 2, 2, 38 |
| v4 A2 | A2 (110.0 Hz) | -15.7 dB | – | 0.00 s | 3 | 3, 2, 2, 63 |
| open Bb2 | Bb2 (116.5 Hz) | -13.4 dB | – | 0.00 s | 6 | 3, 2, 2, 66 |
| v2 C3 | C3 (130.8 Hz) | -7.7 dB | – | 0.00 s | 8 | 3, 2, 2, 47 |
| v3 C3 | C3 (130.8 Hz) | -14.1 dB | – | 0.00 s | 3 | 3, 2, 2, 65 |
| v4 C3 | C3 (130.8 Hz) | -10.9 dB | – | 0.00 s | 6 | 3, 2, 2, 50 |
| pp Db3 | Db3 (138.6 Hz) | -15.0 dB | – | 0.00 s | 7 | 3, 2, 2, 26 |
| mp Db3 | Db3 (138.6 Hz) | -15.6 dB | – | 0.00 s | 3 | 3, 2, 2, 87 |
| mf Db3 | Db3 (138.6 Hz) | 0.0 dB | – | 0.00 s | 6 | 3, 2, 2, 252 |
| pp Eb3 | Eb3 (155.6 Hz) | -8.7 dB | – | 0.00 s | 7 | 3, 2, 2, 50 |
| mp Eb3 | Eb3 (155.6 Hz) | -18.3 dB | – | 0.00 s | 6 | 3, 2, 2, 64 |
| f Eb3 | Eb3 (155.6 Hz) | 0.0 dB | – | 0.00 s | 3 | 3, 2, 2, 48 |
| pp F3 | F3 (174.6 Hz) | -11.1 dB | – | 0.00 s | 7 | 3, 2, 2, 211 |
| mf F3 | F3 (174.6 Hz) | -17.0 dB | – | 0.00 s | 6 | 3, 2, 2, 124 |
| fff F3 | F3 (174.6 Hz) | -7.6 dB | – | 0.00 s | 3 | 3, 2, 2, 164 |
