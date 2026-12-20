# Instrument model spike (T19.4)

Status: done on 2026-12-20. You listened blind and chose C, the model on every key, for the violin and the flute ([#48](https://github.com/dinushkasam/tinkertone/issues/48)); [Decision](#decision) has your words and what follows.

The spike asks whether one model per instrument, fitted from all its recordings, sounds better than today's zones. It covers the violin and the flute, and only their overtones: their noise, vibrato and onsets stay today's.

## What was done

- **Notes:** every note the violin's and the flute's manifests give, cut as the build cuts them. The violin has 124, of which today's 48 zones use 48; the flute has 114, of which today's 39 zones use 39.
- **Measure:** each note's overtones averaged over its sustain, in dB against their total (`measure::mean_spectrum_db`). Two spectra differ by the mean of their overtones' differences within 40 dB of the recording's strongest (`measure::spectrum_difference_db`).
- **The model:** each overtone's level is the sum of three parts:
  - the body's level at its frequency, fixed in Hz: one level every sixth of an octave from 100 Hz, each averaged 1:2:1 with its neighbours;
  - the player's level for its number, the dynamic (the manifest's layer) and the string or register. The violin's strings follow its sources' keys (G3–F4, G♭4–B5, C6–A♭6, A6–E7); the flute's registers start at D5 and D6;
  - a level of the note's own.

  Each part is fitted in turn to what the other two leave, over 40 rounds. Where a layer and string or register has no level for an overtone, it takes the mean of the layer's other strings or registers that have one, or failing those, of every layer's.
- **Three versions of each instrument:**
  - **A:** today's, with #46's fix, as #51 shipped it.
  - **B:** today's zones, each zone's keyframes moved to the model's overtones at its root. The bake scales every keyframe to the same peak, so each zone keeps its level.
  - **C:** a zone on every key: today's zone there, moved to the model's overtones at that key.

  The dial (#48) is at 1, all the way to the model; no overtone moves more than 20 dB.
- **Tool:** `synth-analyze model library/violin.json library/flute.json --recordings recordings --kit DIR`, in `crates/synth-analysis/src/bin/synth-analyze/model.rs`. A run took under a minute. T19.6 moved the model into the build (`model.rs`) and removed the command.

## Results

### Notes the zones don't use

Each note today's zones don't play, against today's zone at its key (A) and the model built without that note, predicted at its key's pitch, as B and C play it. Medians of the spectrum differences:

| | Notes | A | The model | The model without it | As close as A or closer |
|---|---|---|---|---|---|
| Violin | 76 | 5.3 dB | 3.8 dB | 4.4 dB | 60 of 76 |
| Flute | 73 | 3.7 dB | 2.5 dB | 3.0 dB | 54 of 73 |

The flute's other two notes have no zone at their key today, so they're left out.

By dynamic and string or register:
- **The model helps most** on the violin's G string (A's 5.5–6.6 dB against 3.8–5.5) and the flute's top register at pp (7.0 dB against 3.2).
- **It helps least** on the flute's middle register at ff (3 of 8 as close) and the violin's E string at ff (2 of 5).

### Evenness, from the measured spectra

Each key's spectrum against the next key's.
- **A** keeps one note across each zone, then steps at the zone's edge: at most 8.6–10.5 dB on the violin and 6.3–9.5 dB on the flute.
- **The model at every key** steps 0.6–0.9 dB a key at the median, and over 3 dB only where a string or register changes. On the violin that's at most 3.8 dB (pp, B5–C6, the D to A string). On the flute it's 4.9–9.7 dB at its two register changes, where its tone really changes.

### Evenness as played

Each scale rendered through the engine, its notes measured, against the next key's. The table counts steps over 3 dB within a string or register:
- **Held** notes, 1.2 s long, are measured over their sustain, from 0.4 s on.
- **Short** notes, 0.3 s long, are mostly their onsets.

| | Layer | A held | B held | C held | A short | C short |
|---|---|---|---|---|---|---|
| Violin | pp | 11 | 8 | 4 | 12 | 9 |
| Violin | mf | 11 | 4 | 3 | 12 | 7 |
| Violin | ff | 12 | 11 | 8 | 12 | 11 |
| Flute | pp | 9 | 6 | 4 | 10 | 10 |
| Flute | mf | 11 | 5 | 3 | 10 | 4 |
| Flute | ff | 10 | 6 | 2 | 11 | 10 |

### How far the overtones moved

Over the overtones each recording counts:

| | B: median, most | C: median, most |
|---|---|---|
| Violin | 3.3 dB, 18.5 dB | 3.5 dB, 20.0 dB (1 of 1,697 at the limit) |
| Flute | 1.9 dB, 13.0 dB | 2.1 dB, 17.1 dB |

### Cost

| | Zones | File | Bake |
|---|---|---|---|
| Violin A | 48 | 1.00 MB | 46 ms |
| Violin B | 48 | 0.99 MB | 77 ms |
| Violin C | 144, over the 128 allowed | 2.98 MB | 195 ms |
| Flute A | 39 | 0.54 MB | 37 ms |
| Flute B | 39 | 0.54 MB | 35 ms |
| Flute C | 117 | 1.63 MB | 73 ms |

The bake times come from one run while other builds shared the machine, so they're only a rough guide.

### The violin's body

The fitted body rises 3–4 dB around 280–320 Hz, near a violin's main air resonance. It peaks +8.4 dB at 2.3 kHz, the "bridge hill" violin makers measure on real instruments, and falls away past 5 kHz. The model found these from the recordings alone. It shows no clear peak where a violin's main wood modes sit, around 450–550 Hz: one level every sixth of an octave, smoothed, may be too coarse for them.

## Findings

1. **The model learns the instrument.** On notes it never saw, it comes as close as today's nearest zone or closer for 60 of 76 violin notes and 54 of 73 flute notes.
2. **The sustain evens out.** As played, steps over 3 dB within a string fall from 11–12 to 3–8 on the violin and from 9–11 to 2–4 on the flute with C; B gets part of the way.
3. **Onsets are still each recording's.** Short notes, which are mostly onset, stay nearly as uneven: on the violin 12 becomes 7–11. Modelling the onset, as #48 planned (the attack time as a curve over the keys), would be the next step.
4. **C costs three times the file.** The violin's C needs 144 zones, over the 128 allowed; B costs nothing.
5. **Not modelled yet in B and C:** the noise (#46's hold stays), vibrato and onsets.

## Listening

In `~/Projects/zz_model/kit/`, not committed: `violin/` and `flute/`, five sets each, each as X, Y and Z, matched in loudness:
- `scale-pp`, `scale-mf`, `scale-ff`: the whole range at each dynamic, 0.3 s a note;
- `held-mf`: an octave held, 1.2 s a note, for the sustain;
- `melody-mf`: an arpeggio up an octave and the scale down.

Each set has its own order; `answers.md` in each folder gives it. Open it only after choosing.

For each set: which do you prefer, and does any sound lifeless or organ-like (#48's risk)? Then, overall: is C better than B, and either better than A?

## Decision

**C, for the violin and the flute** (2026-12-20): "the model sounds surprisingly great on all scenarios". On the violin you heard no artifacts.

On the flute you heard a scratchy sound towards the end of the release on its three highest notes, in all of X, Y and Z. A plays it too, and the three versions share the flute's top zone's noise and release, so it isn't the model's; it's followed up apart (T19.8, [#60](https://github.com/dinushkasam/tinkertone/issues/60)).

A task follows to put the model into the build, as #48 planned: opt-in per instrument, the violin and the flute first (T19.6, [#56](https://github.com/dinushkasam/tinkertone/issues/56)). C's violin needs 144 zones, over the 128 allowed, so that task starts by deciding the limit.
