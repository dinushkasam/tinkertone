# Lowest piano notes spike (T19.13)

Status: done (2026-12-24). The distortion in the made piano's lowest notes was their attack noise. With it taken off, you heard them "crystal clear". You chose a made piano with no attack noise on any key (T19.14), to leave the made guitar as it is, and to leave the partials' phases as they are.

The spike asks what distorts the lowest piano notes ([#71](https://github.com/dinushkasam/tinkertone/issues/71)). You heard it in today's piano and the made one; only the made one was tested, as T19.14 builds it to replace today's. T19.12 left two suspects: every partial starting in the same phase at the same instant, and the notes' noise.

## What was done

- **Measured** the lowest notes against their recordings: how peaky their waves are over their first 160 ms, and what lies between their partials, octave by octave. A blind kit plays through the engine 36 dB down and is brought back up after, clear of the master's limiter and soft clipper, so neither can distort it.
- **Tried three changes** on the made piano, each heard blind against it on its lowest notes:
  - *phases:* each partial starts at a phase of its own, a fixed scramble by its number, rather than every one as a sine from zero;
  - *noise darker:* the noise's fit counts what lies up to 70 dB under its loudest, not 40. It then shapes the noise with low-pass filters rather than band-pass ones, and the octaves from 4 to 16 kHz mostly fall 5–19 dB;
  - *both.*
- **Then took the noise off,** with the phases spread on both sides; then off on every key, over the whole range.
- **Each low kit** has four sets: scales from A0 to B2 at mf and ff, 0.3 s a note, and A0, C1, E1, G1, B1 and E2 held 1.5 s at mf and ff. None of the changes went into the code; the probes stay out of the repository.

## Results

### How peaky

How far each note's wave peaks over its mean, dB, in 40 ms windows over its first 160 ms, at mf:

| Note | Recording | Today | Made | Made, phases spread |
|---|---|---|---|---|
| B♭0 | 8.2 | 9.5 | 8.6 | 8.2 |
| D1 | 7.9 | 10.8 | 11.2 | 8.9 |
| E1 | 9.3 | 10.9 | 11.5 | 9.2 |
| G♭1 | 7.6 | 10.4 | 11.5 | 8.9 |
| B♭1 | 8.9 | 10.7 | 11.0 | 8.3 |
| D2 | 8.3 | 9.8 | 10.6 | 7.9 |
| A♭2 | 8.1 | 8.9 | 9.5 | 7.0 |

Spread, the made notes peak about as their recordings do. Their spectrum is unchanged within 0.5 dB.

### The attack noise

The noise against the tone as each note starts, the two rendered apart (`check::noise_against_tone`), dB: today's at the median, and how much more the made piano plays.

| Keys | pp | mf | ff |
|---|---|---|---|
| A0–B1 | −24.9, +16.4 | −23.6, +17.0 | −23.8, +18.2 |
| C2–B2 | −20.4, +8.9 | −14.2, +5.4 | −14.2, +5.8 |
| C3–B3 | −21.1, +4.2 | −15.5, +3.1 | −14.8, +3.0 |
| C4–B4 | −26.4, −13.5 | −20.3, −9.7 | −18.4, −8.8 |
| C5–C8 | −34.0, −19.1 | −30.1, −16.5 | −27.1, −13.4 |

The made piano's lowest notes carry 16–18 dB more attack noise than today's. On the mf B♭0, the noise is fitted with a band-pass filter at 100 Hz at a gain of 11 and seven low-pass ones. It is still within 1.4 dB of its start at 50 ms, where the drawn noise is 14.5 dB down. Rendered apart in the same way, the made guitar's noise is close to today's guitar's: from E2 to B3 it plays from 8 dB quieter to 2.5 dB louder at the median, depending on the layer, and above that 7–19 dB quieter.

The made notes' noise level is set by the noise measure that T19.7 uses, reading between the overtones. On a made note, that measure mostly reads the note's own tone: played without their noise, many made guitar notes read the same, and the made piano's notes read −11 dB at the lowest keys and −16 to −24 dB above. This spike first took those readings as the noise, and wrongly found the made guitar's noise louder than meant.

### Blind

| Kit | You chose | Against | Couldn't tell |
|---|---|---|---|
| Phases spread | 4 of 4 | 0 | 0 |
| Noise darker | 2 | 1 | 1 |
| Both | 2 | 1 | 1 |
| Noise off, phases spread on both sides | 4 of 4 | 0 | 0 |
| Noise off on every key, the whole range | 2 | 0 | 3 |

With the phases spread you heard the distortion slightly better. With the noise off you heard it completely gone, the notes "crystal clear, which is exactly the result I wanted". Over the whole range, you heard a considerable improvement in the mf and ff scales, and couldn't tell in the pp scale, the held octave or the melody.

## Findings

1. **The distortion is the made piano's attack noise** on its lowest notes, 16–18 dB louder than today's from A0 to B1. Taken off, the distortion goes.
2. **Nothing is lost without it** over the whole range: you never chose the made piano with its noise over the one without.
3. **The partials' phases** make a low note's wave peakier than its recording's. Spread, you heard a slight gain, and chose to leave them as they are for now. Every instrument with partials would change: the guitar, the piano, the bass, the electric piano and the drums.
4. **Darker noise over 4 kHz** didn't clearly help: the noise is loud as a whole, not only bright.
5. **The noise measure can't tell a made note's noise from its tone.** Rendered apart, the made guitar's noise is at most 2.5 dB louder than today's at the median, from E2 to B3, and quieter above, so the guitar needs nothing.

## Decision

On 2026-12-24 you chose:
- the made piano with no attack noise on any key (T19.14, [#72](https://github.com/dinushkasam/tinkertone/issues/72));
- to leave the made guitar as it is;
- to leave the partials' phases as they are.
