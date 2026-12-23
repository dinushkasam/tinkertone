# Made guitar spike (T19.10)

Status: done (2026-12-23). Over six rounds you chose the made guitar in all five sets five times, and couldn't tell in the other. The groups of three are gone. You chose to put it into the build, then to try the same for the piano (T19.11, T19.12).

The spike asks whether a guitar whose every key is made from smooth curves over the keys alone, fitted from all its recordings, plays evenly from key to key ([#66](https://github.com/dinushkasam/tinkertone/issues/66)). Today's guitar, and T19.7's and T19.9's, jump every three notes, a zone's width, though the recordings are mostly even.

## What was done

- **Notes:** the guitar's 113 recorded notes, cut and analysed as the build does. Each is measured as in T19.7 (`docs/ring-spike.md`), with more:
  - *level:* its loudest 10 ms, dBFS;
  - *loudness:* its energy over its first 0.4 s, A-weighted, dB;
  - *start:* its overtones over the 30 ms from its loudest 10 ms, dB against their total;
  - *falls:* how fast each overtone falls over its first second, and after it, dB/s. Only from frames where the overtone stands 10 dB clear of the noise beside it: a low note's weak high overtones sink into the recording's noise within the first second, and read from there they seemed to hold;
  - *stretch:* its string's, as the analysis fits it;
  - *attack noise:* its noise against its tone over the same 30 ms, dB.
- **Curves,** one per layer across all six strings. By string, the made notes' levels climbed along each string and fell back where the next took over. Each curve is a straight line through the notes within 6 keys, or the 6 nearest where those reach further, the nearer weighing more. It is then fitted again with each note weighed down by how far it lies off the first line, as LOWESS does, and read no further out than the notes it weighs. One stray note had tilted a curve past all its neighbours at the bottom key.
- **A made note,** on every key at every layer, is drawn from the curves alone, then fitted in one form every made zone shares:
  - *its overtones,* up to 64, each a partial. Its start is the mean, in dB, of T19.4's model and the overtone's own curve. The model reads a low note's faint high overtones about 35 dB under its strongest, however faint they are; the curves read darker than the recordings. With each note left out, their mean came closest, octave by octave: 5.4 dB off, against the model's 6.3 and the curves' 6.0. Overtones more than 40 dB under the strongest are left out.
  - *its falls:* each overtone falls at its early curve over the first second, then its late curve. None falls slower than 2 dB/s, and none is held from falling faster. Over 2 kHz, each falls as the median of its own curve and the two either side of it: there the recordings' overtones fall fastest and are measured on the fewest notes.
  - *its attack noise:* white noise darkened above 2 kHz, dying away 1/e every 30 ms, at today's guitar's attack noise as played, smoothed over the keys. At the recordings' own level, you heard the pluck as too loud.
  - *its loudness:* the recordings' loudness curve at its key, plus its layer's offset: how much louder today's zones play at their roots than their recordings, the median.
  - The fit gives its pitch, its noise and where it ends. Its partials play exactly as drawn, its one keyframe silent. The fit's own split of a fall between the partials and their shared level failed on some drawn notes, so it isn't used.
- **Tool:** `synth-analyze ring library/guitar.json --recordings DIR --moves made --kit DIR`, in `crates/synth-analysis/src/ring.rs` (in the binary's folder until T19.11). A run takes about 10 minutes.

## Results

### Notes the zones don't use

The 69 notes no zone plays, each against the zone at its key and against the curves fitted without it: the medians of the differences, and how many notes the curves come as close to or closer. As in T19.7, the start's column tests the model alone.

| Level | Start | Fall | Attack noise |
|---|---|---|---|
| 3.5 → 2.4 dB, 43 | 8.9 → 5.1 dB, 63 | 12.8 → 9.9 dB/s, 49 | 4.6 → 5.7 dB, 33 |

### Evenness as played

Every key played alone at each layer's velocity, held 1.5 s, measured as a recording is. The table counts the steps between neighbouring keys that pass one you'd hear: 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise, 3 dB of loudness. Today → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| pp | 13 → 0 | 14 → 1 | 9 → 1 | 9 → 17 | 12 → 0 |
| mf | 9 → 0 | 13 → 0 | 11 → 8 | 6 → 15 | 7 → 0 |
| ff | 11 → 1 | 14 → 0 | 9 → 1 | 10 → 7 | 12 → 0 |

The largest level step falls from 22.0, 18.0 and 16.2 dB to 2.4, 2.6 and 3.1 dB. The attack noise steps more, at pp and mf. T19.7 found its measure jumping up to 40 dB between neighbouring keys, more than any audible step, and you found the made pluck's noise fine.

### Against the recordings

Measured on the kit's scales, each note's first 0.3 s.

- **Above 5 kHz,** no octave of the made guitar carries more than 1 dB over its recordings. At mf, the C3–B3 and C4–B4 octaves carry 15 and 7 dB less. Before the falls were freed, the top octave carried 14 dB more.
- **The ring:** the made notes fade about as their recordings do. Over the notes recorded 3.2 s or longer, at mf, the level under the peak:

  | At | 0.5 s | 1 s | 2 s | 3 s |
  |---|---|---|---|---|
  | Recordings | −11.2 | −16.6 | −25.1 | −33.7 |
  | Today | −13.2 | −19.6 | −29.6 | −56.2 |
  | Made | −8.4 | −15.6 | −25.5 | −40.4 |

  E2 fades slower than its recording: 5 to 7 dB over it from 1 to 3 s. Half its start comes from the model, which reads its fundamental 18 dB stronger than the recording has it; over its first 0.3 s, the made E2's fundamental is 12 dB stronger.
- **The climb:** A-weighted, the mf scale climbs 2.0 dB an octave, against the recordings' 1.4 and today's 1.6. At ff it climbs 1.4, against 1.0 and 0.5. Set by its loudest 10 ms, as you heard it in round five, it climbed 2.6 and 2.4; by its BS.1770 loudness, 2.6 and 2.0.

### Cost

| | Zones | File |
|---|---|---|
| Guitar today | 44 | 0.95 MB |
| Guitar, made | 135 | 0.87 MB |

Each made zone holds one silent keyframe and its partials, so the file shrinks.

## Findings

1. **The groups of three are gone.** You've heard them gone since round one. Every key is its own zone, and nothing of a recording's own detail is left in it.
2. **You prefer it.** In every round but the second you chose the made guitar in all five sets. In round two you couldn't tell them apart.
3. **It is even as played.** Level steps over 3 dB fall from 9–13 a layer to 0–1, start steps over 6 dB from 13–14 to 0–1, and loudness steps over 3 dB from 7–12 to 0.
4. **What a made note needs** came out of the rounds: falls measured only clear of the noise; high overtones free to fall as fast as measured; a start between the model and the curves; and the loudness set as the ear weighs it.
5. **It sounds a little synthetic,** you said in round one, at an acceptable level.
6. **Not reached:** the piano; overtones beating; the attack's shape beyond its noise; E2's slower fade.

## Listening

In `~/Projects/zz_made_kit12/guitar/`, not committed: five sets, each as X and Y, matched in loudness:
- `scale-pp`, `scale-mf`, `scale-ff`: the whole range at each layer's velocity, 0.3 s a note;
- `held-mf`: an octave around the middle, 1.2 s a note;
- `melody-mf`: an arpeggio up an octave and a scale down.

Each set's order is drawn afresh when the kit is made; `answers.md` gives it. Open it only after choosing. The folder also holds the made instrument's file, and `recordings/`, the recordings played as scales beside today's guitar.

### What you heard

| Round | Made chosen | You heard | Then |
|---|---|---|---|
| 1 | 5 of 5 | No groups of three. A little synthetic, acceptably. Very noisy. | The noise dies with the pluck. Each made note is measured at the stretch it was drawn with: at a smaller one, its high overtones were read as noise. |
| 2 | None: can't tell in all 5 | The attack noise. A reverb-like ring, most in the lowest notes. | The noise at today's guitar's level. Every overtone a partial, up to 64. |
| 3 | 5 of 5 | The noise fine. The ring still there. The loudness a little like it's peaking. | Falls only clear of the noise. Partials play exactly as drawn. The curves resist stray notes. |
| 4 | 5 of 5 | The ring much better, but still in the low notes. The mf and ff scales get louder as they climb. Distortion, most at pp. | High overtones fall as fast as measured. The start between the model and the curves. High falls steadied by their neighbours. |
| 5 | 5 of 5 | The distortion mostly gone, acceptable. The ring gone. Not dull. Still the climb at mf and ff. A success. | The loudness as the ear weighs it. |
| 6 | 5 of 5 | The climb less than before. | Decided. |

## Decision

Into the build, then the piano (2026-12-23). The build makes the guitar's zones as this spike does, set by a manifest option, and you approve the rebuilt guitar by ear (T19.11, [#68](https://github.com/dinushkasam/tinkertone/issues/68)). Then the same spike for the piano (T19.12, [#69](https://github.com/dinushkasam/tinkertone/issues/69)). Until T19.11, the Library's guitar stays as it is.
