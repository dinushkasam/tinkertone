# Spike: the electric piano made, and the electric bass (T20.4, #80; T20.6, #98)

Status: heard blind on 2026-12-24 and 25. Decided: the electric piano made with all five layers at its recorded notes, and the electric bass made on every key, both with no attack noise. The made guitar loses its attack noise too (T20.3).

The electric piano was the Library's least even instrument: 4–7 loudness steps you'd hear per layer, from 15 recorded notes 3–6 keys apart in up to five layers. Made on every key, as the guitar (T19.11) and piano (T19.14) are, it would take 365 zones, past the 256 an instrument holds. You then asked for the electric bass made too, for its unevenness.

## What was tried

Two ways to fit the electric piano in 256 zones, each made with `synth-analyze ring MANIFEST --moves made --kit DIR`:

1. **Five layers, made at the roots:** `library/epiano.json` as it is; past 256 zones, the made path moves each zone at its root instead of making one on every key. 65 zones.
2. **Three layers, made on every key:** the same manifest with only pp, mf and ff (the recordings' `5`, `3` and `1`), their velocities widened to cover 0–1. 219 zones. Its "today" was today's electric piano with the p and f zones taken out.

The electric bass rings, as the guitar does: made on every key it takes 4 x 42 = 168 zones.

## What the spike found in the made path

- **A swelling overtone was left out.** `make_zone` dropped every overtone whose early fall rises, as the guitar's noisy high overtones did. A Rhodes' low overtones really swell, up to 5.0 dB/s on its curves (6.0 on the recordings), so its made notes lost their fundamental from D1 to G3 at ff, and the measure misread their pitch (a 37.5 dB start step at G♯1–A1). An overtone rising up to 5.5 dB/s is now drawn at the slowest fall (`MADE_STEEPEST_RISE`); a steeper one is still left out (the guitar's noisy ones rise 5.8 and 41). On the guitar nothing changes; on the piano 18 overtones in 14 of its lowest made zones are now drawn.
- **The made attack noise landed about 10 dB under what it was set to.** The fit kept a made note's noise in its own units while the partials went in as drawn. T20.3 now sets it again once the zone is built, and fits its bands to the burst's own octaves.
- **Set right, the made attack noise overpowered low notes.** The noise is shaped from the recordings' noise read between their overtones. From B0 to A♯2 the overtones are only 31–110 Hz apart, and that reading tracks the tone itself, 3–16 dB under it in each octave. So the made noise sat in 250 Hz–2 kHz, where a bass's tone is weak: as loud as today's in raw power, but 5–9 dB louder A-weighted, as heard. The electric piano's soft low notes (pp D1–B2, p D1–D3) had the same: 6 dB or more over today's, A-weighted.
- **`ring::kit` took `layers[1]` as mf,** which is p on a five-layer instrument. It takes the layer named mf now.

## Results

Steps between neighbouring keys that pass one you'd hear, per layer, today → made, with every fix in:

| Instrument | Zones | File | Level >3 dB | Start >6 dB | Loudness >3 dB |
|---|---|---|---|---|---|
| Electric piano, five layers at the roots | 65 | 1.44 → 0.36 MB | 2–4 → 0–1 | 4–7 → 0–2 | 4–7 → 0–3 |
| Electric piano, three layers on every key | 219 | → 1.23 MB | 3–4 → 0 | 5–7 → 1–2 | 3–5 → 0 |
| Electric bass | 168 | 0.94 → 1.03 MB | 0–2 → 0 | 6–10 → 0 | 0 → 0 |

Each layer plays louder than the one under it on every key, made or today. The three-layer piano's layers jump further apart (20.3 dB pp → mf, 11.8 dB mf → ff at the median).

## What you heard, blind

- **Electric piano:** made over today's in every set you heard a difference in, five layers (6 of 6, one the same) and three (5 of 5). The two made ones against each other: five layers in 4 sets, three layers in 2, one the same. Five layers it is: a third of the size, and every layer kept. You heard "a bit of distortion and attack noise in the lowest few pitches"; without its attack noise, you chose that one.
- **Electric bass:** made over today's in all 6 sets. Its attack noise "overpowers the instrument itself". From six versions (today's; made as it was; no attack noise; the noise 6 dB down; set to today's as heard, A-weighted; today's own noise bands) you chose no attack noise, the only one you'd accept: "crystal clear notes".
- **Acoustic guitar (T20.3):** rebuilt with its noise set right, it lost every set to the guitar you'd approved ("a very heavy attack noise that overpowers the instrument"). From five versions (the approved guitar; as built; 6 and 10 dB down; none) you chose none, the only one you'd accept.

So every ringing made instrument now plays no attack noise (`made_noise` off): the piano since T19.14, and the guitar, electric piano and electric bass since 0.4.
