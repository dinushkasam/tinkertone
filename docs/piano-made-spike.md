# Made piano spike (T19.12)

Status: done (2026-12-23). In all three rounds you chose the made piano in all five sets. Only today's piano changes every 2 keys. Once the made notes' attack noise was shaped like the recordings', you found the made piano's clarity and evenness the best so far, and you approved it for the Library's build. You chose to find out first what distorts the lowest notes (T19.13), then to put the made piano into the build (T19.14).

The spike asks whether T19.10's made notes, which T19.11's build gives the guitar, play the piano evenly too ([#69](https://github.com/dinushkasam/tinkertone/issues/69)). Today's piano changes every 2 keys, a zone's width, though its recordings are mostly even (T19.7).

## What was done

- **Notes, curves and made zones** as for the guitar (`docs/made-spike.md`), from the piano's 126 recorded notes: one every two keys, at three layers. The made piano has a zone on every key and layer, 255 in all.
- **What the piano has and the guitar hasn't:**
  - *one recording every two keys:* the curves run through them as they do through the guitar's notes. Every made key, recorded or not, is drawn from the curves alone.
  - *long rings:* the made notes hold `ring` as today's do. Each overtone falls at its early curve over the first second, then at its late curve.
  - *a two-string unison:* the made zones don't draw it. Their keyframe is silent, so the voice's unison has nothing to copy, and the strings' beating is lost.
- **The attack noise, shaped like the recordings':** in the first kit, a made note's attack noise was white noise darkened above 2 kHz, 6 dB an octave, and you heard a tap apart from the note. Each recording's attack noise is now measured octave by octave, from 250 Hz to 16 kHz. It is read from the gaps between the overtones over the same 30 ms, against the tone. A made note's noise is shaped so that each octave holds the power its curve gives at the key. Per Hz, it runs straight in dB between the octaves' middles. Its level is still today's as played. The made guitar's pluck changes with it, so the guitar is rebuilt here.
- **Tool:** `synth-analyze ring library/piano.json --recordings DIR --moves made --kit DIR`, as for the guitar. A run takes about 25 minutes.

## Results

### Notes left out

Every recorded piano note is a zone's. So each is compared with the nearest other zone and with the curves fitted without it. The table gives the medians of the differences, and how many notes the curves come as close to or closer.

| Level | Start | Fall | Attack noise |
|---|---|---|---|
| 2.2 → 1.7 dB, 79 of 126 | 6.2 → 5.5 dB, 70 | 9.7 → 8.4 dB/s, 85 | 7.5 → 5.6 dB, 75 |

A made overtone's start is the mean, in dB, of T19.4's model and its own curve. That holds for the piano too. With each note left out, octave by octave, the mean is 3.7 dB off, against the curves' 3.8 and the model's 5.3. Over 1 kHz the mean is off by 0.0 dB at the median, the model by +0.7.

### Evenness as played

Every key is played alone at each layer's velocity and measured as a recording is. As for the guitar, the table counts the steps between neighbouring keys that pass one you'd hear: 3 dB of level, 6 dB of start, 10 dB/s of fall, 6 dB of attack noise and 3 dB of loudness. Today → made.

| Layer | Level | Start | Fall | Attack noise | Loudness |
|---|---|---|---|---|---|
| pp | 19 → 0 | 21 → 1 | 24 → 1 | 17 → 27 | 20 → 0 |
| mf | 17 → 1 | 25 → 4 | 12 → 4 | 28 → 20 | 17 → 0 |
| ff | 16 → 1 | 26 → 4 | 15 → 3 | 25 → 19 | 14 → 0 |

The largest level step falls from 15.5, 11.4 and 10.5 dB to 2.0, 3.3 and 3.6 dB. As on the guitar, the attack noise steps don't fall. T19.7 found that measure jumping between neighbouring keys by more than any step you'd hear.

### Against the recordings

Measured on the third kit's scales, over each note's first 0.3 s.

- **The climb:** A-weighted, the made scales get quieter as they climb, about as the recordings do: by 0.6, 1.9 and 2.2 dB an octave at pp, mf and ff, against the recordings' 0.8, 1.8 and 2.1 and today's 1.8, 2.4 and 2.7.
- **The tap:** the energy between the overtones over the first 40 ms, against all of it, dB, at 4–8 kHz and 8–16 kHz, at mf:

  | Note | Recording | Today | First kit | Second kit | Third kit |
  |---|---|---|---|---|---|
  | C3 | −56 / −75 | −57 / −62 | −43 / −42 | −54 / −65 | −53 / −64 |
  | E3 | −54 / −68 | −50 / −64 | −46 / −46 | −55 / −67 | −55 / −67 |
  | A♭3 | −53 / −69 | −55 / −67 | −50 / −51 | −61 / −73 | −61 / −73 |
  | B♭3 | −35 / −64 | −36 / −67 | −37 / −40 | −55 / −68 | −57 / −70 |
  | C4 | −47 / −74 | −41 / −53 | −35 / −41 | −40 / −54 | −41 / −58 |
  | E4 | −48 / −78 | −52 / −58 | −40 / −44 | −40 / −57 | −40 / −60 |

  Shaped like the recordings', the made notes up to B♭3 now carry less than their recordings there, or at most 11 dB more. C4 and E4 still carry 6–18 dB more. The second kit's noise was drawn 3 dB an octave too bright: each octave's power had been read as power per Hz. The review found it, and the third kit has it fixed. Played, the fix moves these figures by at most 4 dB, since the fitted noise only follows the drawn noise roughly.
- **Above 5 kHz,** the made piano is darker than its recordings from C2 up, octave by octave: by 31–45 dB at pp, 13–39 at mf and up to 20 at ff. Its top octave, C7–A7, is brighter by 7–14 dB, and its lowest, A0–B0, by 23–25 dB at mf and ff.
- **The lowest notes:** what they carry over 5 kHz is their noise. Played without it, the made A0, B♭0, B0, C1, D1, E1, G♭1 and B♭1 carry nothing there, and nor do today's up to G♭1. The made A0 and B♭0 carry 7–10 dB more there than today's. At mf and ff, the lowest notes' noise is fitted mostly with band-pass filters around 100–200 Hz, whose sides fall only 6 dB an octave. Their partials also start peakier than the recordings'. On the mf scale, the made notes from B♭0 to A♭2 peak 11.5–14 dB over their mean, against 9–11 dB for most of their recordings and 10–13 dB for today's.
- **The ring,** from the first kit (the attack noise has died 70 dB away by 0.5 s). Over the notes recorded 3.2 s or longer, at mf, the level under the peak, dB:

  | At | 0.5 s | 1 s | 2 s | 3 s |
  |---|---|---|---|---|
  | Recordings | −10.8 | −17.0 | −24.8 | −30.1 |
  | Today | −10.9 | −17.1 | −25.1 | −31.2 |
  | Made | −8.3 | −15.4 | −20.2 | −25.0 |

  The made notes ring 2–5 dB louder than their recordings.

### Cost

| | Zones | File |
|---|---|---|
| Piano today | 126 | 5.20 MB |
| Piano, made | 255 | 1.69 MB |
| Guitar, made, with the new pluck | 135 | 0.88 MB |

## Findings

1. **It's even.** You heard only today's piano change every 2 keys. As played, level steps over 3 dB fall from 16–19 a layer to 0–1, and loudness steps over 3 dB from 14–20 to 0.
2. **You prefer it.** You chose the made piano in all five sets, in all three rounds.
3. **The tap was the made attack noise.** White noise darkened 6 dB an octave carried up to 34 dB more over 4 kHz than the hammers do. Shaped like the recordings', it carries at most 11 dB more up to B♭3, and you heard the tap left in only a few notes.
4. **The lowest notes still distort,** less than before. Everything they carry over 5 kHz is noise, which no partial reaches. Their partials start peakier than the recordings'. Either may be what you hear; T19.13 finds out which.
5. **The made notes' start holds for the piano:** between the model and the curves, it is closest to the notes left out.
6. **Not reached:** the strings' beating, which the made zones don't draw; the ring, 2–5 dB louder than the recordings; and the lowest notes' distortion.

## Listening

The kits are in `~/Projects/zz_piano_made_kit/piano/`, `zz_piano_made_kit2/piano/` and `zz_piano_made_kit3/piano/` (rounds 1 to 3), not committed. Each has the guitar's five sets, each as X and Y, matched in loudness. Each set's order is drawn afresh when the kit is made, and `answers.md` gives it. The guitar's new pluck against its old is in `~/Projects/zz_guitar_compare_kit/guitar/` (round 2) and `zz_guitar_compare_kit2/guitar/` (round 3).

### What you heard

| Round | Made chosen | You heard | Then |
|---|---|---|---|
| 1 | 5 of 5 | Only today's piano changes every 2 keys; the made one sounds even. Heavy distortion in the lowest notes, in today's piano too. A tap apart from the note, in the low-middle notes, most on A3. | The attack noise shaped like the recordings'. |
| 2 | 5 of 5 | Far better than any result so far, its clarity and evenness by far the best. The tap much less, left in a few notes. The distortion still there, much less, in fewer notes. The guitar's new pluck: mostly the same (chosen in 2 of 5). | Decided. Then the review's fix: the noise had been drawn 3 dB an octave too bright. |
| 3 | 5 of 5 | You approved the made piano for the Library's build. The guitar's corrected pluck: a small gain at pp, chosen there; in the other four sets you couldn't tell. You approved it for the Library. | The guitar rebuilt with it. |

## Decision

On 2026-12-23 you chose to find out first what distorts the lowest notes, and to fix it if that's possible (T19.13, [#71](https://github.com/dinushkasam/tinkertone/issues/71)). Then the made piano goes into the build (T19.14, [#72](https://github.com/dinushkasam/tinkertone/issues/72)); after the third round you approved it for the Library's build. The guitar takes the new pluck. This spike changes how the build makes every made note's attack noise, so the Library's guitar is rebuilt here rather than in T19.14, to match what its build makes. You approved it after the third round.
