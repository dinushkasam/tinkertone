# Spike: the cello, the pipe organ and the violin made (T20.5, #81)

Status: heard blind on 2026-12-25. In every set you compared you chose the made instrument: the organ's 2, the cello's 5 and the violin's 5. Decided: into the build (T20.7, #99).

You heard the pipe organ and the cello change sound every 3 notes, and asked to try them made, then the violin too. The made path (T19.10–T19.14) made the guitar and piano even, but it draws ringing notes only. This spike draws a held one.

## What was done

A made form for a sustained note. Each key and layer gets a held note drawn from smooth curves over the keys, as the made guitar and piano do. It is then fitted in the manifest's own sustained form: its keyframes, a loop and `tune`, as the build first tries it.

### What each recording is measured at

A new `Held` on each measured note (`Rung::held`):

- **Held spectrum:** each overtone's power over the held part, against their total. The held part runs from where the level first comes within 3 dB of the sustain's median to the sustain's end.
- **Attack:** how long the level takes from 30 dB under the held level to 20, 10 and 3 dB under it. The overtones' power over that attack, against their total, is its onset spectrum.
- **Held noise:** the noise between the overtones over the held part, octave by octave from 250 Hz to 16 kHz, against the tone. This is the made ringing notes' octave measure, taken over the held part.
- **Vibrato:** its rate and depth over the held part (`pitch::vibrato`).

### How a made note is drawn

- **Held spectrum:** for each overtone, the mean in dB of its curve and T19.4's model fitted to the held spectra. The made ringing notes take the same mean for their start.
- **Attack:** the level runs straight in dB through the three attack points the curves give. The overtones hold their onset levels until the last point, then move to their held levels over as long again.
- **Vibrato:** drawn where its depth curve reaches 5 cents. It grows in with the attack.
- **Held 2 s, then stopped:** the loop finder needs that much room.
- **Noise:** shaped octave by octave and following the tone's level. Its level is set as the recordings' reads, then corrected once from its own reading.
- **Fit:** the drawn note is fitted with the manifest's first settings (`build::attempts`). A fit that finds no loop is an error; none happened.
- **Loudness:** anchored as the made path does. It plays the loudness curve at its key, plus the layer's median of how much louder today's zones play than their recordings.

### Grouping and the violin

- Every key is on one curve per layer across the strings, as the made guitar's are.
- The violin is built with the model, so today's instrument has a zone on every key, not the build's fitted zones. A made held zone's sound is drawn anew, so it starts from today's zone at its key (`lay`, `today_at`).
- For the violin, both instruments' steps are counted within the model's groups (its strings G, D, A, E), as T20.1 counts it, so its today figures match v0.4-design §2.
- The cello and organ are counted over every neighbouring key, as the made path counts them, so the cello's today figures differ from v0.4-design §2's, which count per string.

### One fix on the way

In the first runs, the attack was drawn straight in dB, from 30 dB under the held level to 3 dB under it. The violin's and cello's run notes swell slowly: they take 0.2–1.1 s to come within 3 dB. Drawn that way, a made note's first 0.4 s, where loudness is matched, played far under its held part, so the made violin's mf held part played 13 dB over today's, and its ff no louder than its mf on 16 keys. The attack is now drawn through three points. With that, no key's layers are out of order, and the held parts play at today's level: within 1.3 dB per layer at the median, the violin's ff 2.8 dB under. The tables below are from the fixed runs.

## Results

`synth-analyze ring library/<name>.json --moves made --kit DIR`, one at a time: 18 minutes for the violin, 48 for the cello and 34 for the organ on a lightly loaded machine. Most of the organ's time goes to fitting its lowest notes' noise bands, as in its build.

### Evenness as played (today → made)

Steps between neighbouring keys that pass one you'd hear. A held note has no fall, so that column is left out: the made notes read more fall steps (26–36 a layer, against 12–25 today) because their onset spectrum moving into the held one reads as falls.

| Instrument | Layer | Level >3 dB | Start >6 dB | Noise >6 dB | Loudness >3 dB | Held spectrum >6 dB |
|---|---|---|---|---|---|---|
| Organ | all | 5 → 0 | 5 → 4* | 13 → 4* | 3 → 0 | 9 → 4* |
| Cello | pp | 9 → 0 | 13 → 0 | 5 → 0 | 9 → 0 | 13 → 0 |
| Cello | mf | 3 → 0 | 9 → 0 | 4 → 0 | 6 → 0 | 9 → 0 |
| Cello | ff | 2 → 0 | 6 → 0 | 11 → 0 | 7 → 0 | 6 → 0 |
| Violin | pp | 9 → 0 | 1 → 0 | 3 → 0 | 9 → 0 | 1 → 0 |
| Violin | mf | 7 → 0 | 0 → 0 | 6 → 1 | 6 → 0 | 0 → 0 |
| Violin | ff | 3 → 0 | 0 → 0 | 4 → 0 | 9 → 0 | 0 → 0 |

\* The organ's 4 steps are the measure's, not the sound's. `ring` analyses each key with a fitted stretch, and on the made D1 and G♭1 it fits one (5.8e-3 and 1.2e-3), so it looks for the overtones in the wrong places: it reads their noise at −0.9 and −1.3 dB against the tone and their spectrum up to 25 dB off, two steps each. Measured at the harmonic places, they step less than 0.5 dB to either side.

The largest made steps: level 0.9 dB (organ), 1.7 (cello) and 2.1 (violin); loudness 0.4, 1.7 and 2.1 dB; held spectrum 1.4 dB (cello) and 2.0 (violin). Today's largest loudness steps are 4.7, 10.6 and 18.2 dB.

### Notes left out (the curves against the nearest zone)

| | Level, dB | Start, dB | Curves as close or closer (start) |
|---|---|---|---|
| Organ (21 notes, every one a zone's) | 1.5 → 1.4 | 7.6 → 5.0 | 20 of 21 |
| Cello (80 notes no zone plays) | 2.2 → 1.8 | 6.5 → 4.8 | 66 of 80 |
| Violin (76) | 2.9 → 2.8 | 7.2 → 5.2 | 61 of 76 |

These test `start` (30 ms from the loudest frame), not the held spectrum.

### Cost

| | Zones today → made | File today → made |
|---|---|---|
| Organ | 21 → 63 | 0.85 → 1.05 MB |
| Cello | 48 → 144 | 0.67 → 1.97 MB |
| Violin | 144 → 144 | 2.98 → 1.47 MB |

The three files together stay about 4.5 MB.

### What was measured to listen for

Each key alone, at its layer's velocity, held 2.5 s, over 0.5–2.4 s.

- **Loop clicks:** no made note jumps more than 3 dB in any 25 ms block against the 4 blocks either side. Today's do in places, by up to 6 dB at their loop points: the organ's D5–D♭6, the cello's ff D4–E4, the violin's pp E♭6–F7.
- **Layers in order:** no key has a layer louder than the one above, made or today. The narrowest made gap is mf → ff: 5.0 dB on the cello (today 4.7) and 3.6 dB held on the violin (today 6.0).
- **Pitch:** made notes are within 0.4 cents of their key (the violin within 0.7). Today's are within 0.6 (organ), 3.8 (cello) and 11.7 cents (violin; 9 keys over 5 cents).
- **A held spectrum that doesn't move: the main risk.** Each overtone's spread over the held part (the median over the first 10 overtones, std in dB), and the level's move:

  | | Recordings | Today | Made |
  |---|---|---|---|
  | Organ, spectrum | 3.0 | 1.7 | 0.2 |
  | Organ, level | 6.6 | 8.2 | 0.6 |
  | Cello ff, spectrum | 5.0 | 2.6 | 0.2 |
  | Violin pp / mf, spectrum | 3.8 / 2.7 | 3.1 / 2.3 | 1.0 / 0.6 |
  | Violin pp / mf, level | 9.6 / 7.1 | 10.6 / 7.9 | 4.2 / 1.9 |

  The made notes hold still: the recordings' slow swells and beating are gone.
- **Vibrato:** the Iowa cello has none to measure (under 5 cents on 125 of its 127 notes), and the violin has it on 10 of 119. So the made cello has none, and the made violin draws it on 3 keys. The drawing is tested only on a synthetic note.
- **Noise louder than today's:** read between the overtones at the attack's peak, the made organ reads −17 to −42 dB against the tone, against today's −36 to −45, loudest in the bass; the recordings range from −16 to −49. The made cello's ff reads −14 to −36 dB, against today's −12 to −48. The made noise follows the recordings' held noise, which counts the room and the bow; today's was held to its layer's level (T19.1).

## Left out

- **Slow changes over the held note:** swells, beating, bow pressure. The made held spectrum and level are fixed once the attack ends.
- **The attack's own noise:** the bow's scrape and the pipe's chiff. The noise follows the tone's level at its held shape.
- **The overtones' timing in the attack:** one onset spectrum is held for the whole rise.
- **The strings' own timbres:** one curve per layer runs across them, as on the guitar.
- **A held-spectrum test on notes left out:** only `start` is tested that way.
- **The release:** each instrument keeps its manifest's.

## The code

- `crates/synth-analysis/src/ring/held.rs` (new): `Held` and `measure`; `draw` and `with_noise`; `make_zone`, `settings` and `as_held`; `steps`, the held spectrum's line in the `ring` output; and the test.
- `crates/synth-analysis/src/ring.rs`: `Rung::held`, filled by `measure_as`. `lay` sends a looping manifest's made zones to `held::make_zone`, fitting the model to the held spectra; with a modelled instrument it starts each zone from today's zone at its key (`today_at`). `run` lets a modelled looping manifest be made.
- `crates/synth-analysis/src/build.rs`: `attempts` is `pub(crate)`.

The made ringing path (`make_zone`, its overtone choice and its noise) is untouched.

`ring::held::tests::a_drawn_held_note_reads_back_as_drawn` draws an A3 and reads it back: the held spectrum within 1 dB, the three attack points within 20 ms, the onset 7.5 ± 1.5 dB brighter at the 11th overtone, the vibrato at 6 ± 0.3 Hz and 20 ± 3 cents, and the noise at −30 dB in each middle octave within 3 dB. It failed under each of five mutations: the attack drawn straight, every attack point read at 3 dB under, the onset spectrum moved over the rise itself, the noise set by power alone, and no vibrato drawn.
