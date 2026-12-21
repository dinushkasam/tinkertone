# Ringing instruments' spike (T19.7)

Status: the kits are ready for your blind listening (2026-12-21). The spike asks whether smooth curves over the keys, fitted from all of an instrument's recordings, make the guitar and piano even from key to key ([#59](https://github.com/dinushkasam/tinkertone/issues/59)). You heard piano notes that sound played with a different force, and guitar notes that sound plucked where their neighbours sound struck.

## What was done

- **Notes:** every note the guitar's and the piano's manifests give, cut as the build cuts them. The guitar has 113, of which today's 44 zones use 44. The piano has 126, every one a zone's, so each is tested left out, against the nearest other zone of its layer.
- **Measures,** each note as the build analyses it:
  - *level:* its loudest 10 ms frame, dBFS;
  - *start:* its overtones over the 30 ms from that frame, dB against their total;
  - *fall:* how fast each of its first 8 overtones falls over its first second, dB/s, from the frames within 40 dB of that overtone's loudest;
  - *attack noise:* its noise against its tone over the same 30 ms, dB.
- **Curves,** per layer and string (the guitar's six; the piano is one):
  - the level, each overtone's fall and the attack noise each as a straight line fitted to the notes within 6 keys, the nearer weighing more (tricube);
  - the start as T19.4's model (the body's level at each frequency, the player's for each overtone, layer and string, and the note's own), fitted to the start spectra rather than the sustain.
- **The zones:** a zone on every key, each today's zone there moved at that key:
  - its overtones, keyframes and partials alike, moved to the start's model there, by at most 20 dB;
  - each partial's fall moved to the curve's for its overtone, both stages alike and by at most twice;
  - its level, read as its loudest frame as played, set to the zone's at its root plus the level curve's change from its recording, by at most 12 dB;
  - its noise left as it is (below).

  The guitar takes 132 zones and the piano 255, one under the 256 allowed.
- **Tool:** `synth-analyze ring library/guitar.json library/piano.json --recordings DIR --moves level,start,fall --kit DIR`, in `crates/synth-analysis/src/bin/synth-analyze/ring.rs`. A run takes about 4 minutes.

## Results

### How uneven the recordings are

From one recorded note to the next on the same string (the guitar's runs are chromatic; the piano's notes are a whole tone apart): the median step and the most.

| | Layer | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | pp | 6.7, 28.3 dB | 9.8, 21.3 dB | 9.5, 27.5 dB/s | 7.7, 32.7 dB |
| Guitar | mf | 3.5, 11.0 dB | 8.0, 15.5 dB | 12.3, 191.3 dB/s | 5.2, 23.7 dB |
| Guitar | ff | 2.6, 18.9 dB | 7.3, 30.5 dB | 13.8, 63.0 dB/s | 6.3, 27.2 dB |
| Piano | pp | 2.4, 8.8 dB | 5.3, 23.1 dB | 7.4, 13.9 dB/s | 8.8, 26.0 dB |
| Piano | mf | 2.1, 6.4 dB | 6.4, 15.6 dB | 9.5, 124.4 dB/s | 6.6, 24.5 dB |
| Piano | ff | 2.2, 8.0 dB | 6.3, 12.9 dB | 9.3, 82.4 dB/s | 7.1, 22.4 dB |

### Notes the zones don't use

Each note against the zone that plays its key today (the piano's: the nearest other zone, as if the note were missing) and against the curves fitted without it: the medians of the differences, and how many notes the curves come as close to or closer.

| | Notes | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | 69 | 3.5 → 2.4 dB, 34 | 8.9 → 5.4 dB, 58 | 12.0 → 9.0 dB/s, 45 | 4.6 → 6.0 dB, 32 |
| Piano | 126 | 2.2 → 1.7 dB, 82 | 6.2 → 5.5 dB, 70 | 8.7 → 7.2 dB/s, 90 | 7.5 → 5.8 dB, 75 |

### Evenness as played

Every key played alone at each layer's velocity, held 1.5 s, measured as a recording is. The table counts the steps between neighbouring keys on the same string that pass one you'd hear: 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise. Today → the model.

| | Layer | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | pp | 3 → 3 | 4 → 2 | 3 → 3 | 3 → 3 |
| Guitar | mf | 5 → 6 | 8 → 3 | 7 → 9 | 4 → 3 |
| Guitar | ff | 5 → 6 | 6 → 4 | 5 → 3 | 4 → 5 |
| Piano | pp | 21 → 5 | 23 → 23 | 22 → 18 | 19 → 30 |
| Piano | mf | 16 → 1 | 24 → 18 | 19 → 14 | 28 → 26 |
| Piano | ff | 14 → 2 | 26 → 23 | 24 → 14 | 25 → 26 |

The largest level step on the guitar falls from 22.0, 17.1 and 13.9 dB to 7.2, 6.8 and 5.9 dB. On the piano it falls from 8.1 and 8.6 dB to 4.1 and 4.3 dB at mf and ff; at pp it stays at 10.9 dB (10.7 today).

### Cost

| | Zones | File |
|---|---|---|
| Guitar today | 44 | 0.9 MB |
| Guitar, the model | 132 | 2.6 MB |
| Piano today | 126 | 5.3 MB |
| Piano, the model | 255 | 11 MB |

The Library's instruments would grow from 15.1 MiB to 22.2 MiB, inside the app's 25 MB budget for them.

## Findings

1. **The piano's level evens.** Steps over 3 dB fall from 14–21 a layer to 1–5. This is the unevenness you described as notes played with a different force.
2. **The guitar's start evens.** Its brightness steps over 6 dB fall from 4, 8 and 6 to 2, 3 and 4, and on its unused notes the start's model comes closer than today's zone in 58 of 69. That is where plucked and struck differ.
3. **The piano's falls even; the guitar's don't.** Steps over 10 dB/s fall from 19–24 to 14–18 on the piano. On the guitar they go from 3, 7 and 5 to 3, 9 and 3.
4. **The guitar's level changes shape more than it evens.** Its largest steps shrink to under half, but as many pass 3 dB as before, or one more. Today each zone plays one level over its three keys and jumps at their edges; with the model every key has its own level along the curve.
5. **The piano's start barely evens:** 23–26 steps over 6 dB a layer today, 18–23 with the model. On its notes left out, the model comes closer than the nearest zone in only 70 of 126.
6. **Attack noise isn't modelled.** On the guitar's unused notes its curves came out worse than today's zones (6.0 against 4.6 dB). Its measure also jumps up to 40 dB between neighbouring piano keys, more than any audible step. Left as it is, it steps much as before, but more on the piano's pp (19 → 30): the level and start moves change the tone it's read against.
7. **Not reached:** keyframes' falls (only partials' move), and the attack's shape beyond its first 30 ms.

## Listening

In `~/Projects/zz_ring_kit/`, not committed: `guitar/` and `piano/`, five sets each, each as X and Y, matched in loudness:
- `scale-pp`, `scale-mf`, `scale-ff`: the whole range at each layer's velocity, 0.3 s a note;
- `held-mf`: an octave around the middle, 1.2 s a note, for the falls;
- `melody-mf`: an arpeggio up an octave and a scale down.

Each set has its own order; `answers.md` in each folder gives it. Open it only after choosing. Each folder also holds the model's instrument file, should you want to play it in the app.

For each set: which do you prefer, and does either sound uneven: piano notes played with a different force, or guitar notes plucked against struck? Then, overall: put it into the build, change course, or stop?
