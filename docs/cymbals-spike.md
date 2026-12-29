# Cymbals spike (T24.5)

Status: done (2026-12-27). Blind, you never found the dense modes (C) noisy, and chose them for the crash and the ride, each cymbal playing as one object, with the hi-hats tried too (T24.7, [#142](https://github.com/dinushkasam/tinkertone/issues/142)). Nothing in the engine or the analysis has changed here.

The spike asks why you hear noise in the drum kit's crash and ride ([#107](https://github.com/dinushkasam/tinkertone/issues/107)). The crash is Db3 (VCSL Suspended Cymbal 2, layers pp, mp and mf), the ride Eb3 (Suspended Cymbal 1, stick, layers pp, mp and f). The build report has the ride meeting every target, so the spike measures what the report doesn't.

## What was done

- **Rendered** today's six crash and ride zones through the engine at their checked velocities, 6 s at 44.1 kHz: whole, their partials alone and their noise alone. Each is set against its recording from the strike, level-matched over the first 3 s.
- **Measured** three things:
  - *noise against partials:* the noise alone over the partials alone, by span of time;
  - *spectrum over time:* each octave's level against the recording's, over spans from the strike to 4 s, and the share of power above 14.4 kHz;
  - *how tonal:* the share of each octave's power that stands above its noise floor, read off a fine spectrum (0.3 s at the start, 1 s later). White noise reads 1–6 %; a few hundred sines read 100 %.
- **Rebuilt** the cymbals with 32 and 64 partials (`synth-analyze build`, the manifest's `partials` raised). A rebuild at 16 gives today's zones exactly.
- **Tried four models offline,** in Python, none in the engine:
  - *L, top cut:* today's zone, its noise through a low-pass at 14 kHz (8th order);
  - *B8, darkening noise:* today's partials, and noise in 8 octave bands, each band's level following what the recording has there over its partials, 11.6 ms at a time;
  - *D8, metallic source:* as B8, but the source is three ring-modulated pairs of square waves (at the TR-808 cymbal's six frequencies, 205–800 Hz) instead of white noise;
  - *C, dense modes:* 500–660 sines at the peaks picked from the recording's spectrum, each third-octave following the recording's level, with noise for the share that isn't tonal. No engine partials.
- **Built a blind kit** in `~/Projects/zz_listen/cymbals/`: the crash at mp and mf, the ride at mp and f. Each set has six files in random order: the recording, today's zone, and L, B8, D8 and C. Each file is one hit, 6 s, faded over its last 0.5 s, and matched to −30 LUFS by the engine's loudness meter: at −23 some strikes would clip. The answers are in `answers.md` there.

B8, D8 and C take their band levels straight from the recording, so their spectra match it by construction. They test the noise's source and how its colour moves, not a fit: an engine version would draw those levels from a fit. The probes stay out of the repository.

## Results

### Noise against partials

Today's noise over its partials, each rendered alone, dB:

| Zone | 0–50 ms | 50–200 ms | 0.2–0.5 s | 0.5–1 s | 1–2 s | 2–4 s |
|---|---|---|---|---|---|---|
| Crash pp | +2.8 | +6.8 | +8.0 | +8.8 | +8.8 | +10.2 |
| Crash mp | +4.9 | +6.5 | +6.4 | +8.9 | +7.7 | +19.7 |
| Crash mf | +4.2 | +4.4 | +4.8 | +6.6 | +10.4 | +13.3 |
| Ride pp | −0.2 | −0.6 | −2.2 | −0.1 | +2.2 | +1.1 |
| Ride mp | +3.4 | +1.1 | +0.6 | +1.7 | +2.2 | −1.8 |
| Ride f | +2.3 | +0.4 | +1.0 | +0.1 | −4.4 | −13.2 |

The crash is mostly noise: 3–20 dB over its partials throughout. The ride's noise is about as loud as its partials.

### The noise doesn't darken

Today's 5.7–11.3 kHz octave against the recording's, dB:

| Zone | 0–50 ms | 50–200 ms | 0.2–0.5 s | 0.5–1 s | 1–2 s | 2–4 s |
|---|---|---|---|---|---|---|
| Crash pp | −1 | 0 | +3 | +9 | +14 | −21 |
| Crash mp | −1 | −2 | −1 | +6 | +15 | +34 |
| Crash mf | −2 | −2 | +1 | +7 | +14 | +27 |
| Ride pp | −3 | −1 | +1 | +9 | +22 | +21 |
| Ride mp | −1 | 0 | +2 | +7 | +17 | +27 |
| Ride f | −1 | −1 | +3 | +8 | +15 | +17 |

At the strike the two match. After that a cymbal darkens: in the ride f, the 10 kHz third-octave falls from 3 dB over the 4 kHz one at 50–200 ms to 35 dB under it at 1–2 s. Today's noise keeps its colour, as its bands share one level, so it is 6–9 dB too bright by 0.5 s and 14–34 dB by 1–4 s. (The crash pp's zone ends at 2.15 s, so its last span is quiet.)

The top is worse. The power above 14.4 kHz, against the whole note's:

| Zone | Recording, 0.2–1 s | Today, 0.2–1 s | Recording, 1–2 s | Today, 1–2 s |
|---|---|---|---|---|
| Crash pp | −39 dB | −9 dB | −32 dB | −9 dB |
| Crash mp | −50 dB | −5 dB | −44 dB | −5 dB |
| Crash mf | −54 dB | −13 dB | −57 dB | −12 dB |
| Ride pp | −46 dB | −11 dB | −40 dB | −9 dB |
| Ride mp | −51 dB | −9 dB | −45 dB | −9 dB |
| Ride f | −55 dB | −8 dB | −50 dB | −12 dB |

Today's zones play 5–32 % of their power above 14.4 kHz, where the recordings have under 0.1 %. Every one of the six zones' 3–7 noise bands is a high-pass or a band-pass filter, none a low-pass, and none has a level of its own. The high-passes let white noise through to half the sample rate.

### Why the report doesn't see it

- **Nothing above 14.4 kHz is measured.** An unpitched note's noise is read in third-octaves up to `MODE_SPAN`'s 16 kHz, so the last is 12.8 kHz (11.4–14.4 kHz) (`at_modes`). The noise bands are fitted to the same readings, so the fit never sees the top it fills.
- **Only the loudest part is compared.** The noise is compared over the recording's sustain, from the first to the last frame within 15 dB of its loudest (`SUSTAIN_DB`): here the first 0.36–1.82 s. The mean over them follows the loudest frames, where the two match. The excess grows later.
- **Nothing reads how tonal it is** (below).

### How tonal

The share of power that stands above the noise floor, mean of the four octaves from 1 to 16 kHz:

| | 0.05–0.35 s | 0.5–1.5 s |
|---|---|---|
| Recordings | 86–97 % | 94–99 % |
| Today | 12–39 % | 9–23 % |
| 32 partials | 28–47 % | 12–24 % |
| 64 partials | 34–69 % | 12–39 % |

A cymbal over 1 kHz is almost all modes, close together. Peaks standing 10 dB over the local floor, from 100 Hz to 16 kHz, number 319–404 at the start of each recording and 463–777 at 0.5–1.5 s, when a longer window parts them. Today's zones play 14–16 of them, and white noise for the rest.

### More partials

Rebuilt with up to 32 partials, the crash and ride zones used 27–32; with up to 64, 54–60. Both builds meet every target in all six zones (the crash mp held to its ceiling), where today's misses the crash's overtones at mp and mf. But they keep the noise as it was: still 10–36 dB too bright in the decay, and still 12–39 % tonal at 0.5–1.5 s. 64 partials of 400–800 modes leave most of the cymbal to the noise.

### The candidates

Ranges over the six zones. Spectrum error: the mean distance from the recording, by octave from 250 Hz to 11.3 kHz, over the spans from 50 ms to 4 s. Worst: the most any octave from 1.4 to 11.3 kHz plays too loud in any span.

| | Spectrum error | Worst | Tonal, 0.05–0.35 s | Tonal, 0.5–1.5 s | Over 14.4 kHz, 0.2–1 s |
|---|---|---|---|---|---|
| Recording | – | – | 86–97 % | 94–99 % | −55 to −39 dB |
| Today | 2.8–10.5 dB | +14 to +34 dB | 12–39 % | 9–23 % | −13 to −5 dB |
| 32 partials | 3.0–10.0 dB | +16 to +36 dB | 28–47 % | 12–24 % | −25 to −9 dB |
| 64 partials | 2.0–8.4 dB | +10 to +36 dB | 34–69 % | 12–39 % | −27 to −8 dB |
| L, top cut | 2.8–10.4 dB | +15 to +36 dB | 12–40 % | 9–24 % | −24 to −15 dB |
| B8, darkening noise | 0.7–1.6 dB | +2 to +8 dB | 11–44 % | 10–30 % | −44 to −32 dB |
| D8, metallic source | 0.6–1.4 dB | +2 to +8 dB | 89–94 % | 96–97 % | −45 to −32 dB |
| C, dense modes | 0.4–1.0 dB | +1 to +3 dB | 73–90 % | 90–97 % | −59 to −44 dB |

The top cut takes 10 dB off the top but leaves the decay too bright. Darkening the noise fixes the colour and leaves it noise. The metallic source and the dense modes fix both, as far as these measures go. The metallic source is denser than the recording up high (538 peaks from 8 to 16 kHz, against 32–272), so it reads tonal while not being a cymbal's own modes: only listening can tell whether it sounds like one.

## What each would need

- **L, top cut:** no engine change. The analysis would read an unpitched note's noise up to 20 kHz and fit bands that stop where the recording does, then the kit rebuilt. Costs nothing to play.
- **B8, darkening noise:** the engine already has 8 noise bands, each with a level of its own over the note (`NoiseBand::level`), and the build already tries them. It didn't choose them here: its noise measure, over the sustain and up to 14.4 kHz only, doesn't reward them. The analysis would compare the noise over the whole decay and up to 20 kHz, and fit bands that tile the spectrum. The engine's bands are two-pole filters that overlap, not the clean octaves tried here, so a fit would come out less exact. Costs nothing more to play.
- **D8, metallic source:** what the engine can't do yet. The noise layer would take a second source: six square-wave oscillators multiplied in pairs, through the same bands. It would need a field in the file (so a version-3 save), a choice in the Sound tab, and the build choosing it for cymbals, plus B8's analysis. To play, six phase counters and three multiplies per sample per voice: about what one noise band's filter costs.
- **C, dense modes:** what the engine can't do yet.
  - *Engine:* a zone would need 500–700 partials, against `MAX_PARTIALS` of 64.
  - *Analysis:* it would pick modes more finely (it now needs them 40 Hz apart, from a 0.1 s window) and fit each one's fall; here each band followed the recording instead.
  - *File:* such an instrument would have to save as version 3, and so would a song carrying it. Version 2 checks a sound's partials against `MAX_PARTIALS`, so 0.4 would refuse one with 500–700 as invalid, not with v0.5-design §6's version-3 message. If C is chosen, §6 gains that condition. Each zone would also grow by 50–80 KB, at the 90–130 bytes a partial takes in today's.
  - *Cost:* it's the dearest to play. The bench's 32 piano voices play at velocity 0.5, in the middle of a crossfade, so each sounds two zones of 64 beating partials: 4,096 partials in all, with their keyframes, filters and noise, take 41.2 % of a buffer (design §13). By that measure, one 600-partial cymbal voice would take up to 6 %. That is an upper bound, scaled from the bench, not measured: C plays plain sines, without beats. Today's ride zones end after 2.67, 2.85 and 3.70 s, so a ride in eighths at 120 bpm, four hits a second, would have about 11–15 voices sounding at once.

## Findings

1. **The noise you hear is the noise layer's colour.** Today's crash and ride keep their noise bright as the cymbal darkens: 6–9 dB too bright in the octave from 5.7 to 11.3 kHz by 0.5 s, 14–34 dB by 1–4 s. They also play 5–32 % of their power above 14.4 kHz, where the recordings have under 0.1 %.
2. **The report can't see it.** It reads the noise up to 14.4 kHz only, and only from the first to the last frame within 15 dB of the peak.
3. **A cymbal is modes, not noise.** Its recordings are 86–99 % tonal over 1 kHz, with 300–800 modes; today's zones are 9–39 % tonal.
4. **More partials don't fix it.** With 32 or 64, every zone meets its targets, but the noise stays as bright, and the zones stay mostly noise.
5. **Two fixes need no engine change:** cutting the top (L), or the noise darkening (B8), each from changes to the analysis. Two need the engine: a metallic source (D8), cheap to play; or hundreds of partials (C), probably too dear for a ride played in a pattern.

## What you heard

On 2026-12-27 you listened blind to the four sets. In each, you picked the most real one and marked any whose noise you disliked.

| Version | Crash mp | Crash mf | Ride mp | Ride f | Found noisy |
|---|---|---|---|---|---|
| The recording | most real | most real | most real | most real | 0 of 4 |
| C, dense modes | | | | | 0 of 4 |
| D8, metallic source | | | | noisy | 1 of 4 |
| B8, darkening noise | noisy | noisy | | noisy | 3 of 4 |
| L, top cut | noisy | noisy | noisy | noisy | 4 of 4 |
| Today's | noisy | noisy | noisy | noisy | 4 of 4 |

## Decided

You chose C for the crash and the ride (T24.7, [#142](https://github.com/dinushkasam/tinkertone/issues/142)):
- each cymbal plays as one object: a new hit takes over its own ringing voice, so a ride in a pattern costs one or two voices, not 11–15;
- the bench measures the real cost, and the fewest tones you can't tell from all of them is found blind;
- if the ride is still too dear, it takes the metallic source (D8);
- the hi-hats try the same model, blind.

Undone for the crash and ride on 2026-12-29 (T27.4, [#162](https://github.com/dinushkasam/tinkertone/issues/162)): played in songs, the tone-made crash and ride rang like bells. Blind, in Iron Engine and Late Set you chose 0.4's kit over every tone-made one, so the library's crash, ride and ride bell are 0.4's again. The hi-hats keep their tones.
