# Brightness: the tone filter

**Lesson 28 of Making sounds.** In TinkerTone, open the **Learn** tab and click **Brightness: the tone filter** under **Making sounds**. In the lesson you darken a bright saw with a Low-pass filter, make it ring, then make each note open and close like a plucked string.

## Filters

A **filter** takes part of a sound away. The bright part of a sound is its high [harmonics](../harmonics/index.md); take them away, and the sound turns darker.

**Listen: a saw, no filter.** C4, E4, G4 and C5 on a [saw](../draw-a-wave/index.md#four-waves), bright and buzzy.

<audio controls preload="none" src="/learn/brightness-the-tone-filter/a-saw-no-filter.ogg" aria-label="A saw, no filter"></audio>

## Low-pass and Cutoff

A **Low-pass** filter lets the lows pass and takes off the highs. Where it starts taking them off is its **Cutoff**, a frequency in [Hz](../draw-a-wave/index.md#one-cycle). The lower the Cutoff, the more highs go, and the darker the sound.

**Listen: Cutoff at 500 Hz.** The same saw through a Low-pass filter, its Cutoff at 500 Hz. It sounds much darker.

<audio controls preload="none" src="/learn/brightness-the-tone-filter/cutoff-at-500-hz.ogg" aria-label="Cutoff at 500 Hz"></audio>

## Resonance

**Resonance** makes the filter ring at its Cutoff: it lifts the sound just there, so the filter adds a tone of its own.

**Listen: with Resonance.** The same filter, with Resonance turned up. The part of the sound near 500 Hz rings out.

<audio controls preload="none" src="/learn/brightness-the-tone-filter/with-resonance.ogg" aria-label="With Resonance"></audio>

## The filter's Envelope

The filter has an **Envelope** of its own, which moves the Cutoff over each note. With **Env depth** at 2.0 oct, each note opens the Cutoff 2 octaves higher as it starts, four times the frequency, then closes it again over half a second. The note starts bright and turns dark, like a plucked string.

## In TinkerTone

In the lesson, the Synth track plays a saw. In the **Sound** tab, under **Instrument**:

1. Switch on **Tone filter**. Its **Type** is Low-pass.
2. Drag the **Cutoff** knob down to 1.0 kHz (1,000 Hz) or under, as you play a few keys.
3. Drag the **Resonance** knob up to 0.50 or over: the sound rings at the Cutoff.
4. Switch on the filter's **Envelope**, and keep **Env depth** at 2.0 oct or more. Play a few keys, and hear each note open and close.

**Words on this page:** [filter](../glossary.md#filter), [low-pass](../glossary.md#low-pass), [cutoff](../glossary.md#cutoff), [resonance](../glossary.md#resonance), [harmonic](../glossary.md#harmonic).
