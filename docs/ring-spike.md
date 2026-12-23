# Ringing instruments' spike (T19.7)

Status: done (2026-12-21). Blind, you preferred today's instrument in 9 of 10 sets and heard no gain in evenness. The recordings themselves sound mostly even; today's instruments jump every 2–3 notes. You chose to give every guitar and piano note partials next (T19.9). The spike asks whether smooth curves over the keys, fitted from all of an instrument's recordings, make the guitar and piano even from key to key ([#59](https://github.com/dinushkasam/tinkertone/issues/59)). You heard piano notes that sound played with a different force, and guitar notes that sound plucked where their neighbours sound struck.

## What was done

- **Notes:** every note the guitar's and the piano's manifests give, cut as the build cuts them. The guitar has 113, of which today's 44 zones use 44. The piano has 126, every one a zone's, so each is tested left out, against the nearest other zone of its layer.
- **Measures,** each note as the build analyses it:
  - *level:* its loudest 10 ms frame, dBFS;
  - *start:* its overtones over the 30 ms from that frame, dB against their total;
  - *fall:* how fast each of its first 8 overtones falls over its first second, dB/s, from the frames within 40 dB of that overtone's loudest;
  - *attack noise:* its noise against its tone over the same 30 ms, dB.
- **Curves,** per layer and string: the guitar's six strings, named in its files (`sul_E`, `sulB` and so on; its B string's single notes and runs are one string), and the piano as one.
  - The level, each overtone's fall and the attack noise each follow a straight line, fitted to the notes within 6 keys, or to the 6 nearest where those reach further, the nearer weighing more (tricube). Without the 6 nearest, a sparsely recorded string's line passed close to two neighbours far apart.
  - The start follows T19.4's model (the body's level at each frequency, the player's for each overtone, layer and string, and the note's own), fitted to the start spectra rather than the sustain.
- **The zones:** on every key, a zone for each layer: the zone playing that layer there today, moved at that key to that layer's curves, over the layer's own velocities.
  - Its overtones, keyframes and partials alike, move to the start's model there, by at most 20 dB.
  - Each partial's fall, both stages and its beat, moves to the curve's for its overtone, by at most twice.
  - Its level, read as its loudest frame as played, is set to the zone's at its root plus the level curve's change from its recording, by at most 24 dB.
  - Its noise is left as it is (below).

  Where a layer wasn't recorded at a key, the zone playing it there today is another layer's. On the guitar's A5–B5, pp is played by the mf B♭5, about 20 dB over its pp neighbours; the model gives pp its own zones there, moved 24 dB down, the limit. The guitar takes 135 zones and the piano 255, one under the 256 allowed.
- **Tool:** `synth-analyze ring library/guitar.json library/piano.json --recordings DIR --moves level,start,fall --kit DIR`, in `crates/synth-analysis/src/ring.rs` (in the binary's folder until T19.11). A run takes about 4 minutes.

## Results

### How uneven the recordings are

From one recorded note to the next on the same string (the guitar's runs are chromatic; the piano's notes are a whole tone apart): the median step and the most.

| | Layer | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | pp | 6.8, 28.3 dB | 9.8, 21.3 dB | 12.0, 27.5 dB/s | 8.3, 32.7 dB |
| Guitar | mf | 3.4, 11.0 dB | 8.0, 15.5 dB | 11.4, 191.3 dB/s | 5.1, 23.7 dB |
| Guitar | ff | 2.7, 18.9 dB | 7.3, 30.5 dB | 13.8, 63.0 dB/s | 6.3, 27.2 dB |
| Piano | pp | 2.4, 8.8 dB | 5.3, 23.1 dB | 7.4, 13.9 dB/s | 8.8, 26.0 dB |
| Piano | mf | 2.1, 6.4 dB | 6.4, 15.6 dB | 9.5, 124.4 dB/s | 6.6, 24.5 dB |
| Piano | ff | 2.2, 8.0 dB | 6.3, 12.9 dB | 9.3, 82.4 dB/s | 7.1, 22.4 dB |

### Notes the zones don't use

Each note against the zone that plays its key today (the piano's: the nearest other zone, as if the note were missing) and against the curves fitted without it: the medians of the differences, and how many notes the curves come as close to or closer.

| | Notes | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | 69 | 3.5 → 2.2 dB, 38 | 8.9 → 5.4 dB, 59 | 12.0 → 10.4 dB/s, 43 | 4.6 → 4.9 dB, 36 |
| Piano | 126 | 2.2 → 1.7 dB, 78 | 6.2 → 5.5 dB, 70 | 8.7 → 7.1 dB/s, 90 | 7.5 → 5.6 dB, 73 |

### Evenness as played

Every key played alone at each layer's velocity, held 1.5 s, measured as a recording is. The table counts the steps between neighbouring keys on the same string that pass one you'd hear: 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise. Today → the model.

| | Layer | Level | Start | Fall | Attack noise |
|---|---|---|---|---|---|
| Guitar | pp | 4 → 3 | 5 → 2 | 4 → 6 | 3 → 3 |
| Guitar | mf | 5 → 6 | 8 → 3 | 7 → 8 | 4 → 3 |
| Guitar | ff | 5 → 4 | 6 → 4 | 5 → 3 | 4 → 5 |
| Piano | pp | 21 → 5 | 23 → 22 | 22 → 18 | 19 → 29 |
| Piano | mf | 16 → 1 | 24 → 17 | 19 → 13 | 28 → 28 |
| Piano | ff | 14 → 2 | 26 → 23 | 24 → 16 | 25 → 26 |

The largest level step on the guitar falls from 22.0, 17.1 and 13.9 dB to 6.1, 6.8 and 5.9 dB. On the piano it falls from 8.1 and 8.6 dB to 3.5 and 4.2 dB at mf and ff; at pp it stays at 10.9 dB (10.7 today).

### Cost

| | Zones | File |
|---|---|---|
| Guitar today | 44 | 0.89 MB |
| Guitar, the model | 135 | 2.69 MB |
| Piano today | 126 | 5.50 MB |
| Piano, the model | 255 | 11.21 MB |

The Library's instruments would grow from 15.8 MB to 23.3 MB, inside the app's 25 MB budget for them.

## Findings

1. **The piano's level evens.** Steps over 3 dB fall from 14–21 a layer to 1–5. This is the unevenness you described as notes played with a different force.
2. **The guitar's start evens.** Its brightness steps over 6 dB fall from 5, 8 and 6 to 2, 3 and 4, and on its unused notes the start's model comes closer than today's zone in 59 of 69. That is where plucked and struck differ.
3. **The piano's falls even; the guitar's don't.** Steps over 10 dB/s fall from 19–24 to 13–18 on the piano. On the guitar they go from 4, 7 and 5 to 6, 8 and 3.
4. **The guitar's largest level steps shrink; their number barely changes.** The largest fall to under half, A5–B5's at pp among them, but steps over 3 dB go from 4, 5 and 5 to 3, 6 and 4. Today each zone plays one level over its three keys and jumps at their edges; with the model every key has its own level along the curve.
5. **The piano's start barely evens:** 23–26 steps over 6 dB a layer today, 17–23 with the model. On its notes left out, the model comes closer than the nearest zone in only 70 of 126.
6. **Attack noise isn't modelled.** On the guitar's unused notes its curves came out slightly worse than today's zones (4.9 against 4.6 dB). Its measure also jumps up to 40 dB between neighbouring piano keys, more than any audible step. Left as it is, it steps much as before, but more on the piano's pp (19 → 29): the level and start moves change the tone it's read against.
7. **Not reached:** keyframes' falls (only partials' move), and the attack's shape beyond its first 30 ms.

## Listening

In `~/Projects/zz_ring_kit/`, not committed: `guitar/` and `piano/`, five sets each, each as X and Y, matched in loudness:
- `scale-pp`, `scale-mf`, `scale-ff`: the whole range at each layer's velocity, 0.3 s a note;
- `held-mf`: an octave around the middle, 1.2 s a note, for the falls;
- `melody-mf`: an arpeggio up an octave and a scale down.

Each set's order is drawn afresh when the kit is made; `answers.md` in each folder gives it. Open it only after choosing. Each folder also holds the model's instrument file, should you want to play it in the app.

For each set: which do you prefer, and does either sound uneven: piano notes played with a different force, or guitar notes plucked against struck? Then, overall: put it into the build, change course, or stop?

### What you heard

You preferred today's instrument in 9 of 10 sets: all five on the piano, and four of five on the guitar (the model only in `held-mf`). You heard no gain in evenness:
- the guitar's scales go in groups of three, in both versions: three notes alike, the next three different;
- the piano still sounds struck with different forces, with large differences in its lowest notes.

Today each guitar zone plays three keys. The model gives every key its own zone, but each is a copy of the zone that played it today, moved only in level, the first 30 ms of brightness and the overtones' falls. What makes three keys alike survives the move, so it lies beyond those measures: perhaps the attack after its first 30 ms, or the noise, which the model doesn't move. That isn't checked.

### The recordings themselves

You chose to find where the unevenness lives first. The same run writes, in each kit folder's `recordings/`, every layer's recorded notes played as a scale, each from its onset held 0.3 s and faded over the instrument's release, beside today's instrument playing the same keys: `recordings-pp.wav` and `today-pp.wav`, and so on. Each file is matched in loudness as a whole, so its notes keep their levels against each other. The notes are as the build cuts them, the guitar's high-passed against its rumble, and those recorded at 96 kHz are converted to 44.1 kHz. The guitar has nearly every key at each layer; the piano has one every two keys.

If the recordings sound even, the build adds the unevenness, and a new task can go after it. If they don't, it lies in the recordings.

### What the recordings showed

You heard the recordings as mostly even: they change too, but gradually from note to note, so you mostly don't feel it. Today's instruments jump every 2–3 notes, a zone's width, most in the piano's lowest notes. On the piano, `today-*.wav` plays only the recorded keys, each a zone at its own recording's pitch, so its jumps don't come from shifting a recording's pitch onto its neighbours. They come from how each recording is rebuilt.

One difference in the rebuilds lines up with that. The build gives a note partials, each overtone with its own level, fall and beating, only when it measures the note as stretched: a strong overtone more than 5 cents from its harmonic place (`PARTIAL_CENTS`). Every guitar and piano string is stretched, but in some notes the overtones strong enough to count are stretched too little to pass. Those notes get keyframes alone: exact harmonics, their spectrum morphing over time under one shared level envelope, without each overtone's own fall or beating. On the piano they are mostly quiet notes; on the guitar, mostly mf.

| | Zones | Without partials, pp / mf / ff |
|---|---|---|
| Piano | 126 | 13 / 5 / 4 |
| Guitar | 44 | 6 / 9 / 2 |

On the guitar at mf, E♭2–B2 have none, C3–D3 have them, E♭3–D4 none, E♭4–A♭4 have them, A4–D5 none, and E♭5–A♭5 have them: the instrument switches between two kinds of sound at zone edges.

## Decision

Change course (2026-12-21): every note of the guitar and the piano gets partials, whether or not it measures as stretched, and both are rebuilt and tested blind against today's (T19.9, [#64](https://github.com/dinushkasam/tinkertone/issues/64)). The model of this spike stays out of the build. If T19.9 brings no gain, a model making every note, without the recordings' own recipes, stays open.
