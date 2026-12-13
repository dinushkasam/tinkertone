# Bells and metal

**Lesson 31 of Making sounds.** In TinkerTone, open the **Learn** tab and click **Bells and metal** under **Making sounds**. In the lesson you add overtones off the whole numbers to a struck note, each dying away at its own speed, for a bell.

## Overtones

A note's **overtones** are the sines above the note itself that give it its tone. A string's or a pipe's are its [harmonics](../harmonics/index.md), at whole numbers of times the note's speed: 2, 3, 4 and on. They blend into the note.

A bell's and a metal bar's overtones aren't at whole numbers. They sit at **ratios** such as 2.76 or 5.4 times the note, between the harmonics. That's what makes them clang.

## Partials

In the **Sound** tab, **Partials** adds such overtones to a sound. Each **partial** is a sine at its own ratio to the note: at 2, it plays an octave above the note, a harmonic; at 2.76, between harmonics 2 and 3.

**Listen: at 2 and 3.** C4, E4, G4 and C5 struck, each note with two partials, at 2 and 3 times the note. Whole numbers: they blend in, as harmonics.

<audio controls preload="none" src="/learn/bells-and-metal/at-2-and-3.ogg" aria-label="At 2 and 3"></audio>

**Listen: a bell, at 2.76 and 5.4.** The same notes, with partials at 2.76 and 5.4 times the note instead. They clang, like a bell.

<audio controls preload="none" src="/learn/bells-and-metal/a-bell-at-2-76-and-5-4.ogg" aria-label="A bell, at 2.76 and 5.4"></audio>

## Each its own Decay

Each partial dies away over its own **Decay**, in seconds. In a bell, the higher partials die away first, so the clang fades and the low ring is left. In the bell above, the partial at 5.4 dies away over 1 second, the one at 2.76 over 2.5.

## In TinkerTone

In the lesson, the Synth track plays a sine struck: loud at once, dying away over 3 seconds, whether you hold the key or not.

1. Switch on **Partials**. It adds one partial, a bar at 2, an octave above the note.
2. Click the partial's **Ratio** field, under the plot, and type 2.76. Then double-click the plot between 5 and 6 to add a second partial, and type 5.4 as its Ratio. Play a few keys: the note clangs like a bell.
3. Click the bar at 2.76 and type 3 in its **Decay** field: it rings for 3 seconds. Keep the one at 5.4 shorter, at 1 second.

Play a few keys, and hear the high clang die away before the low ring.

**Words on this page:** [overtone](../glossary.md#overtone), [partial](../glossary.md#partial), [harmonic](../glossary.md#harmonic).
