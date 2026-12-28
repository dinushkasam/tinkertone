//! One sounding note (design §2, §4, §6): one zone, or two crossfading by velocity, each
//! playing wave keyframes blended by its morph envelope, pitched by its pitch envelope,
//! mixed with partials, passed through the instrument's tone filter, mixed with filtered
//! noise bands, shaped by its amp envelope and placed in stereo; noise at its own level is
//! added after the amp. The keyframes may play as up to three detuned unison copies spread
//! across the stereo field, and each note's level, pitch and brightness may vary a little
//! at random, or move with the instrument's LFOs.

use std::f32::consts::{FRAC_PI_4, SQRT_2};

use crate::bake::{BakedWave, level_in};
use crate::engine::{BLOCK_LEN, key_freq};
use crate::envelope::EnvelopeClock;
use crate::instrument::{
    BakedInstrument, BakedToneFilter, BakedZone, CUTOFF_RANGE, MAX_NOISE_BANDS, MAX_UNISON,
    NoiseFilter, VARIATION_CENTS, VARIATION_DB, VARIATION_OCTAVES, VoiceSettings, ZoneChoice,
};
use crate::lfo::{LfoClock, LfoLines, LfoState};
use crate::noise::{Svf, SvfCoefficients, Xorshift32};
use crate::partials::{PartialOscillators, PartialsBlock};
use crate::tones::{Owner, ToneBanks, ToneState};

/// A voice whose amp curve ends above silence fades out over this long, in seconds.
const END_FADE: f32 = 0.005;
/// Amp levels below this count as silence when a voice ends.
const SILENT: f32 = 1e-4;
/// Most unison copies, as a length.
const UNISON: usize = MAX_UNISON as usize;
/// A legato note crossfades from the old zone to the new one, and moves to its velocity's
/// level, over this long, in seconds.
const LEGATO_FADE: f32 = 0.05;
/// Most held keys a legato voice remembers to go back to.
const HELD_KEYS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Off,
    Held,
    Released,
    /// The amp curves have ended above silence; fading out over [`END_FADE`].
    Ending,
}

#[derive(Clone, Debug)]
pub(crate) struct Voice {
    stage: Stage,
    pub(crate) slot: usize,
    pub(crate) key: u8,
    vel: f32,
    /// Note-on order, for stealing the oldest voice.
    pub(crate) started: u64,
    /// The zones it plays: the first `part_count`.
    parts: [Part; 2],
    part_count: usize,
    /// Remaining gain of the end fade.
    fade: f32,
    /// Samples until a song note's or a preview's key lets go; other audition notes wait
    /// for their note-off.
    hold: Option<u64>,
    /// A song note, mixed through its track; audition notes go to the centre.
    pub(crate) song: bool,
    /// An audition a MIDI keyboard holds, rather than the computer keyboard, a key strip
    /// or the Sound view: each lets go of its own notes only.
    pub(crate) midi: bool,
    /// Its unison copies and stereo place.
    placement: Placement,
    /// Its per-hit variation.
    variation: Variation,
    /// Its LFOs' phases and its age.
    lfo: LfoState,
    /// Let go at this very sample by a legato instrument: it releases as it next renders,
    /// unless a note joins it first.
    pending_off: bool,
    /// The note's level as a factor to its velocity's, moving to 1 at `level_rate` a
    /// second: a legato note's change of velocity, ramped.
    level: f32,
    level_rate: f32,
    /// The keys held on it, with their velocities, the newest last: a legato voice goes
    /// back to the newest still held when its key is let go.
    held: [(u8, f32); HELD_KEYS],
    held_count: usize,
}

/// How a voice plays its keyframes in unison and where it sits in stereo, fixed at note-on
/// (MVP design §4.1).
#[derive(Clone, Copy, Debug)]
struct Placement {
    /// Copies of the keyframe oscillator: 1 to [`MAX_UNISON`].
    copies: usize,
    /// Each copy's frequency, as a ratio to the note's.
    ratios: [f64; UNISON],
    /// Each copy's left and right gains, its share of the copies' sum included.
    gains: [(f32, f32); UNISON],
    /// The left and right gains of the partials and noise, and of a lone copy: the voice's
    /// own place.
    pan: (f32, f32),
    /// The voice's own place, from -1 to 1, and the outer copies' offsets from it.
    place: f32,
    spread: f32,
}

/// Where the LFOs move a zone over one block, at its start and its end: its pitch, as a
/// ratio, and its placement.
struct Moved {
    pitch: [f64; 2],
    places: [Placement; 2],
}

/// A note's per-hit variation (MVP design §3.2): factors to its level and pitch, and a
/// shift of its tone filter's cutoff in octaves.
#[derive(Clone, Copy, Debug)]
struct Variation {
    level: f32,
    pitch: f64,
    octaves: f32,
}

/// What a track's lanes do to its voices over one block: its brightness, in octaves at
/// the block's start and end, and what its LFO lanes do to its instrument's LFOs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackLines {
    pub(crate) octaves: [f32; 2],
    pub(crate) lfos: LfoLines,
}

impl TrackLines {
    /// No lane: the voices as their instrument sets them.
    pub(crate) const NONE: TrackLines = TrackLines {
        octaves: [0.0; 2],
        lfos: LfoLines::NONE,
    };
}

/// One zone's part in a voice: the zone's own envelope clocks, oscillator and filters, and
/// its weight in the voice.
#[derive(Clone, Copy, Debug)]
struct Part {
    /// The zone's place among its instrument's zones.
    zone: usize,
    /// 1, or its share of a velocity crossfade.
    weight: f32,
    /// The weight a legato crossfade moves it to, at `weight_rate` a second.
    target: f32,
    weight_rate: f32,
    /// A legato glide: semitones from the note's pitch, moving to 0 at `bend_rate` a
    /// second.
    bend: f32,
    bend_rate: f32,
    /// The onset still to play, in the zone's seconds, and how many of them play in each
    /// second (design §4); none when the onset plays as recorded.
    onset_left: f64,
    stretch: f64,
    /// The note's frequency before the pitch envelope, its variation included.
    base_freq: f64,
    /// Each unison copy's phase.
    phases: [f64; UNISON],
    /// Table level of the previous block, to crossfade when the pitch moves it.
    level: Option<usize>,
    /// Whether that level is of fine tables, which number their levels differently.
    level_fine: bool,
    amp: EnvelopeClock,
    pitch: EnvelopeClock,
    morph: EnvelopeClock,
    noise: EnvelopeClock,
    /// The keyframes' own level's envelope.
    tone: EnvelopeClock,
    /// The tone filter's envelope.
    filter: EnvelopeClock,
    /// Amp, noise and keyframe level at the end of the previous block, where this block's
    /// ramps start; the keyframes' 1 without a level of their own.
    amp_level: f32,
    noise_level: f32,
    tone_level: f32,
    /// Each noise band's source and filter.
    rng: [Xorshift32; MAX_NOISE_BANDS],
    svf: [Svf; MAX_NOISE_BANDS],
    /// Each noise band's own level envelope, if it has one, and its value at the end of
    /// the previous block.
    band_clocks: [EnvelopeClock; MAX_NOISE_BANDS],
    band_levels: [f32; MAX_NOISE_BANDS],
    /// The tone filter, on this zone's tone: left, and right when unison copies spread it.
    tone_svf: [Svf; 2],
    partials: PartialOscillators,
    /// The zone's tones, from a bank the voice borrows; and the seconds into the note they
    /// start at (a legato note's zone fades in where a held note settles), and whether its
    /// key has been let go since.
    tones: ToneState,
    tones_from: f32,
    tones_released: bool,
}

impl Voice {
    pub(crate) const OFF: Voice = Voice {
        stage: Stage::Off,
        slot: 0,
        key: 0,
        vel: 0.0,
        started: 0,
        parts: [Part::OFF; 2],
        part_count: 0,
        fade: 1.0,
        hold: None,
        song: false,
        midi: false,
        placement: Placement::CENTRE,
        variation: Variation::NONE,
        lfo: LfoState::START,
        pending_off: false,
        level: 1.0,
        level_rate: 0.0,
        held: [(0, 0.0); HELD_KEYS],
        held_count: 0,
    };

    pub(crate) fn is_off(&self) -> bool {
        self.stage == Stage::Off
    }

    /// The key is still down.
    pub(crate) fn is_held(&self) -> bool {
        self.stage == Stage::Held && !self.pending_off
    }

    /// Whether a legato note on `slot`, from a MIDI keyboard (`midi`) or not, joins it:
    /// its key is down, or was let go at this very sample.
    pub(crate) fn can_join(&self, slot: usize, midi: bool) -> bool {
        self.stage == Stage::Held && self.slot == slot && self.midi == midi
    }

    pub(crate) fn is_released(&self) -> bool {
        matches!(self.stage, Stage::Released | Stage::Ending)
    }

    /// What is left of the end fade: 1 until the voice starts fading out.
    pub(crate) fn fade(&self) -> f32 {
        self.fade
    }

    /// Ends the voice over [`END_FADE`] from where it is, whatever its envelopes say: for
    /// a stolen voice, which plays its tail out of the way of the note that took it, and a
    /// choked one.
    pub(crate) fn fade_out(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Ending;
            self.hold = None;
        }
    }

    /// The choke groups of the zones it plays.
    pub(crate) fn choke_groups(&self, inst: &BakedInstrument) -> [Option<u8>; 2] {
        std::array::from_fn(|i| {
            let part = self.parts[..self.part_count].get(i)?;
            inst.zones().get(part.zone)?.choke
        })
    }

    /// Whether it plays a zone of `inst` in one of `groups`.
    pub(crate) fn in_choke_groups(&self, inst: &BakedInstrument, groups: [Option<u8>; 2]) -> bool {
        self.choke_groups(inst)
            .iter()
            .any(|group| group.is_some() && groups.contains(group))
    }

    /// Starts a note on `key` playing `inst`'s zones in `choice`. Its unison copies, stereo
    /// place and variation are fixed here, from the instrument's voice settings and the
    /// note's number `started`, which orders voices by age. Its variation and noise are
    /// seeded from `seed`, a slot and a note's number: its own, unless it plays as another
    /// engine would (a mixed preview, as its export). With an attack set, each zone plays
    /// its onset in the note's attack time if that is quicker (design §4).
    pub(crate) fn start(
        &mut self,
        (slot, key, vel): (usize, u8, f32),
        started: u64,
        (seed_slot, seed_note): (usize, u64),
        inst: &BakedInstrument,
        choice: ZoneChoice,
    ) {
        let placement = Placement::new(&inst.voice, key);
        let variation = Variation::draw(seed_slot, seed_note, inst.voice.variation);
        let copies = placement.copies;
        let attack = inst.voice.attack * (1.0 + 4.0 * (1.0 - vel));
        let mut parts = [Part::OFF; 2];
        let mut part_count = 0;
        for &(index, weight) in choice.zones() {
            let Some(zone) = inst.zones().get(index) else {
                continue;
            };
            let onset = zone.amp.onset();
            let quicker = attack > 0.0 && onset > attack;
            parts[part_count] = Part {
                zone: index,
                weight,
                target: weight,
                onset_left: if quicker { f64::from(onset) } else { 0.0 },
                stretch: if quicker {
                    f64::from(onset / attack)
                } else {
                    1.0
                },
                base_freq: zone.freq(key) * variation.pitch,
                // Copy k starts k/n of a cycle on, so the copies don't start in step.
                phases: std::array::from_fn(|k| {
                    if k < copies {
                        k as f64 / copies as f64
                    } else {
                        0.0
                    }
                }),
                amp_level: EnvelopeClock::START.value(&zone.amp),
                tone_level: zone
                    .tone_level
                    .as_ref()
                    .map_or(1.0, |e| EnvelopeClock::START.value(e)),
                noise_level: zone
                    .noise
                    .as_ref()
                    .map_or(0.0, |n| EnvelopeClock::START.value(&n.level)),
                band_levels: band_starts(zone),
                // Crossfading zones share the note's noise, so the crossfade blends one
                // noise rather than mixing two.
                rng: std::array::from_fn(|band| Xorshift32::for_band(seed_slot, seed_note, band)),
                ..Part::OFF
            };
            part_count += 1;
        }
        *self = Voice {
            stage: Stage::Held,
            slot,
            key,
            vel,
            started,
            parts,
            part_count,
            placement,
            variation,
            lfo: LfoState::new(seed_slot, seed_note),
            held: [(key, vel); HELD_KEYS],
            held_count: 1,
            ..Voice::OFF
        };
    }

    /// A legato note on `key` at `vel` joins the voice, which plays `inst`'s zones in
    /// `choice` from now on (design §4): it carries on with no new attack and no release,
    /// gliding from its pitch to the new key's over the instrument's glide and moving to
    /// the new velocity's level over [`LEGATO_FADE`]. A zone it plays already carries on
    /// at its new weight; a zone it doesn't fades in from its sustain over the same time
    /// as the zones it leaves fade out. With room for two zones, the zones it leaves fold
    /// into one, into a zone it keeps if there is one; if two new zones still don't fit,
    /// the heavier plays alone.
    pub(crate) fn join(
        &mut self,
        (key, vel): (u8, f32),
        inst: &BakedInstrument,
        choice: ZoneChoice,
        sample_rate: f32,
    ) {
        self.pending_off = false;
        self.hold = None;
        // Capped: a velocity far under MIDI's softest (only a file holds one) overflowed it
        // into NaN. The note's gain, level × velocity^curve, stays at most 1, so with MIDI's
        // velocities the level stays under 127^4 and the cap never applies.
        self.level = (self.level * (self.vel / vel).powf(inst.voice.velocity_curve)).min(1e9);
        self.level_rate = (self.level - 1.0).abs() / LEGATO_FADE;
        let parts = &mut self.parts[..self.part_count];
        // Where the glide starts: the pitch heard now, the heaviest zone's.
        let from = *parts
            .iter()
            .max_by(|a, b| a.weight.total_cmp(&b.weight))
            .unwrap_or(&Part::OFF);
        let from_freq = inst.zones().get(from.zone).map_or_else(
            || from.base_freq * f64::from(from.bend / 12.0).exp2(),
            |zone| from.freq(zone),
        );
        let new = choice.zones();
        for part in parts.iter_mut() {
            part.target = new.iter().find(|z| z.0 == part.zone).map_or(0.0, |z| z.1);
        }
        let mut incoming = [(0, 0.0); 2];
        let mut count = 0;
        for &zone in new {
            if !parts.iter().any(|p| p.zone == zone.0) {
                incoming[count] = zone;
                count += 1;
            }
        }
        if parts.len() + count > 2 {
            // Every other part is leaving: fold them into one, a kept one if there is one.
            let keep = parts
                .iter()
                .max_by(|a, b| {
                    (a.target > 0.0)
                        .cmp(&(b.target > 0.0))
                        .then(a.weight.total_cmp(&b.weight))
                })
                .copied()
                .unwrap_or(Part::OFF);
            let weight = parts.iter().map(|p| p.weight).sum();
            self.parts[0] = Part { weight, ..keep };
            self.part_count = 1;
        }
        if self.part_count + count > 2 {
            let heavier = if incoming[1].1 > incoming[0].1 {
                incoming[1]
            } else {
                incoming[0]
            };
            incoming[0] = (heavier.0, 1.0);
            count = 1;
        }
        let fresh = self.part_count;
        for &(index, weight) in &incoming[..count] {
            if let Some(zone) = inst.zones().get(index) {
                let part = Part::settled(index, zone, inst.filter.as_ref(), &from, sample_rate);
                self.parts[self.part_count] = Part {
                    target: weight,
                    ..part
                };
                self.part_count += 1;
            }
        }
        let glide = inst.voice.glide;
        for (i, part) in self.parts[..self.part_count].iter_mut().enumerate() {
            part.weight_rate = (part.target - part.weight).abs() / LEGATO_FADE;
            let Some(zone) = inst.zones().get(part.zone) else {
                continue;
            };
            // A zone fading in starts at the pitch heard, its bend making up for its own
            // pitch envelope; a zone carrying on keeps its envelope's place.
            let (at, envelope) = if i < fresh {
                (part.base_freq * f64::from(part.bend / 12.0).exp2(), 0.0)
            } else {
                (from_freq, part.pitch.value(&zone.pitch))
            };
            part.base_freq = zone.freq(key) * self.variation.pitch;
            if glide > 0.0 {
                part.bend = 12.0 * (at / part.base_freq).log2() as f32 - envelope;
                part.bend_rate = part.bend.abs() / glide;
            } else {
                part.bend = 0.0;
            }
        }
        self.key = key;
        self.vel = vel;
        if let Some(i) = self.held[..self.held_count].iter().position(|h| h.0 == key) {
            self.held.copy_within(i + 1..self.held_count, i);
            self.held_count -= 1;
        }
        if self.held_count == HELD_KEYS {
            self.held.copy_within(1.., 0);
            self.held_count -= 1;
        }
        self.held[self.held_count] = (key, vel);
        self.held_count += 1;
    }

    /// A key held on a legato voice is let go: it no longer goes back to it. Returns
    /// whether the voice held it.
    pub(crate) fn let_go_of(&mut self, key: u8) -> bool {
        let Some(i) = self.held[..self.held_count].iter().position(|h| h.0 == key) else {
            return false;
        };
        self.held.copy_within(i + 1..self.held_count, i);
        self.held_count -= 1;
        true
    }

    /// The newest key still held on the voice, with its velocity.
    pub(crate) fn newest_held(&self) -> Option<(u8, f32)> {
        self.held[..self.held_count].last().copied()
    }

    /// A legato voice let go at this very sample: it releases as it next renders, unless a
    /// note joins it first.
    pub(crate) fn let_go_now(&mut self) {
        self.hold = None;
        if self.stage == Stage::Held {
            self.pending_off = true;
        }
    }

    /// Makes a started note a song note, which lets go of its key after `samples`.
    pub(crate) fn hold_for(&mut self, samples: u64) {
        self.hold = Some(samples);
        self.song = true;
    }

    /// Makes a started audition note let go of its key after `samples`, as a preview's
    /// notes do; it stays an audition, at the centre.
    pub(crate) fn let_go_after(&mut self, samples: u64) {
        self.hold = Some(samples);
    }

    /// Counts a song note's or a preview's hold down by `samples` rendered; it lets go at
    /// zero. A legato instrument's note let go at the block's very end may be joined by a
    /// note starting there.
    pub(crate) fn count_down(&mut self, samples: u64, inst: Option<&BakedInstrument>) {
        match self.hold {
            Some(left) if left > samples => self.hold = Some(left - samples),
            Some(left) if left == samples && inst.is_some_and(|i| i.voice.legato) => {
                self.let_go_now();
            }
            Some(_) => self.release(inst),
            None => {}
        }
    }

    /// Note-off: every envelope of every zone moves to its release (design §4). A voice
    /// whose instrument is gone just stops.
    pub(crate) fn release(&mut self, inst: Option<&BakedInstrument>) {
        self.hold = None;
        self.pending_off = false;
        if self.stage != Stage::Held {
            return;
        }
        let Some(inst) = inst else {
            self.stage = Stage::Off;
            return;
        };
        self.stage = Stage::Released;
        for part in &mut self.parts[..self.part_count] {
            if let Some(zone) = inst.zones().get(part.zone) {
                part.release(zone, inst.filter.as_ref());
            }
        }
    }

    /// Adds the voice's next `left.len()` samples (one engine block) to `left` and `right`,
    /// placed in stereo: a voice at the centre adds the same to each. Each zone adds its
    /// output times its weight, and the note's level is its velocity to the instrument's
    /// velocity curve, times its variation.
    ///
    /// Control values come from the envelopes at the block's start; amp and noise level
    /// ramp across the block, and each partial's level too, and a legato note's level and
    /// zone weights. The LFOs, from `clock` for those that follow the beat, move the pitch,
    /// level, tone filter and place from their values at the block's start to those at its
    /// end; the partials take the pitch at the start, as they take the pitch envelope's.
    /// The track's `lines` move it too: its brightness, in octaves at the block's start and
    /// end, adds to the tone filter's cutoff as the LFOs' octaves do, and its LFO lanes
    /// move its LFOs ([`LfoLines`]).
    /// The zones plan their partials first, so that each skips those more than 90 dB below
    /// the voice's loudest. The voice ends when every zone's amp curve
    /// has, and the level curve of any noise playing at its own level, fading out over
    /// [`END_FADE`] if one ends above silence, and straight away if its instrument is gone.
    /// A zone that an edit has taken away is silent and counts as ended; a voice whose
    /// zones are all gone stops at once, fading out or not. A zone a legato note has faded
    /// out is dropped.
    pub(crate) fn render(
        &mut self,
        inst: Option<&BakedInstrument>,
        (sample_rate, clock, banks, lines): (f32, LfoClock, &mut ToneBanks, &TrackLines),
        left: &mut [f32],
        right: &mut [f32],
    ) {
        if self.pending_off {
            self.release(inst);
        }
        let Some(inst) = inst else {
            self.stage = Stage::Off;
            return;
        };
        let ending = self.stage == Stage::Ending;
        let n = left.len();
        let level = self.level;
        self.level = move_to(level, 1.0, self.level_rate * n as f32 / sample_rate);
        let moves = self.lfo.block(
            &inst.voice.lfos,
            clock,
            n as f64 / f64::from(sample_rate),
            &lines.lfos,
        );
        let gain = self.vel.powf(inst.voice.velocity_curve) * inst.gain * self.variation.level;
        // 10^0 is exactly 1, so without an LFO on the volume every sample is as it was.
        let db = moves.db.map(|db| 10.0_f32.powf(db / 20.0));
        let gain = (gain * level * db[0], gain * self.level * db[1]);
        let filter = inst.filter.as_ref().map(|filter| {
            let shift = filter.velocity_octaves * self.vel + self.variation.octaves;
            let octaves = [0, 1].map(|end| moves.octaves[end] + lines.octaves[end]);
            (filter, octaves.map(|octaves| shift + octaves))
        });
        let moved = Moved {
            pitch: moves.cents.map(|cents| f64::from(cents / 1200.0).exp2()),
            places: if moves.pan == [0.0; 2] {
                [self.placement; 2]
            } else {
                moves.pan.map(|shift| self.placement.moved(shift))
            },
        };
        let fade = self.fade;
        let mut steps = [0.0; 2];
        let mut partials: [Option<PartialsBlock>; 2] = [None; 2];
        let parts = self.parts[..self.part_count].iter_mut();
        for ((part, block), step) in parts.zip(&mut partials).zip(&mut steps) {
            *step = part.warp(n, sample_rate);
            if let Some(zone) = inst.zones().get(part.zone) {
                *block = part.plan_partials(zone, ending, sample_rate, *step, moved.pitch[0]);
            }
        }
        let loudest = partials
            .iter()
            .flatten()
            .map(PartialsBlock::loudest)
            .fold(0.0, f32::max);
        let mut block_end = None;
        let (mut finished, mut silent) = (true, true);
        let note = self.started;
        let parts = self.parts[..self.part_count].iter_mut();
        for ((part, block), step) in parts.zip(&mut partials).zip(steps) {
            let Some(zone) = inst.zones().get(part.zone) else {
                continue;
            };
            if let Some(block) = block {
                part.partials.settle(block, loudest);
            }
            let mut tones = [0.0; BLOCK_LEN];
            let tones = zone.tones.as_ref().map(|baked| {
                let owner = Owner {
                    note,
                    zone: part.zone,
                };
                // The zone's seconds a second: above 1 while its onset plays quicker.
                let pace = step / n as f64;
                // At the pitch the LFOs move the note to at the block's start, as the
                // partials take it.
                let freq = part.freq(zone) * moved.pitch[0];
                let start = (freq, pace, part.tones_from);
                let out = &mut tones[..n];
                banks.play(
                    &mut part.tones,
                    owner,
                    baked,
                    start,
                    part.tones_released,
                    out,
                );
                &*out
            });
            // Every part steps the same fade, so each returns where it ends.
            block_end = Some(part.render(
                zone,
                gain,
                (fade, ending),
                (sample_rate, step),
                (block.as_ref(), tones),
                filter,
                &moved,
                left,
                right,
            ));
            finished &= part.amp.finished(&zone.amp);
            silent &= part.amp_level.abs() < SILENT;
            if let Some(noise) = zone.noise.as_ref().filter(|n| !n.follows_amp) {
                finished &= part.noise.finished(&noise.level);
                silent &= part.noise_level.abs() < SILENT;
            }
        }
        let mut kept = 0;
        for i in 0..self.part_count {
            let part = self.parts[i];
            if part.target > 0.0 || part.weight > 0.0 {
                self.parts[kept] = part;
                kept += 1;
            }
        }
        self.part_count = kept;
        // Every zone it played is gone: nothing is left to fade.
        let Some((fade, stopped)) = block_end else {
            self.stage = Stage::Off;
            return;
        };
        self.fade = fade;
        if stopped {
            self.stage = Stage::Off;
            return;
        }
        if !ending && finished {
            self.stage = if silent { Stage::Off } else { Stage::Ending };
        }
    }
}

/// Each noise band's own level at a note's start, 1 for bands without one.
fn band_starts(zone: &BakedZone) -> [f32; MAX_NOISE_BANDS] {
    let mut levels = [1.0; MAX_NOISE_BANDS];
    if let Some(noise) = &zone.noise {
        for (l, level) in levels.iter_mut().zip(&noise.band_levels) {
            if let Some(level) = level {
                *l = EnvelopeClock::START.value(level);
            }
        }
    }
    levels
}

impl Part {
    const OFF: Part = Part {
        zone: 0,
        weight: 0.0,
        target: 0.0,
        weight_rate: 0.0,
        bend: 0.0,
        bend_rate: 0.0,
        onset_left: 0.0,
        stretch: 1.0,
        base_freq: 0.0,
        phases: [0.0; UNISON],
        level: None,
        level_fine: false,
        amp: EnvelopeClock::START,
        pitch: EnvelopeClock::START,
        morph: EnvelopeClock::START,
        noise: EnvelopeClock::START,
        tone: EnvelopeClock::START,
        filter: EnvelopeClock::START,
        amp_level: 0.0,
        noise_level: 0.0,
        tone_level: 1.0,
        rng: [Xorshift32::IDLE; MAX_NOISE_BANDS],
        svf: [Svf::RESET; MAX_NOISE_BANDS],
        band_clocks: [EnvelopeClock::START; MAX_NOISE_BANDS],
        band_levels: [1.0; MAX_NOISE_BANDS],
        tone_svf: [Svf::RESET; 2],
        partials: PartialOscillators::START,
        tones: ToneState::Waiting,
        tones_from: 0.0,
        tones_released: false,
    };

    fn release(&mut self, zone: &BakedZone, filter: Option<&BakedToneFilter>) {
        self.amp.release(&zone.amp, true);
        self.pitch.release(&zone.pitch, false);
        self.morph.release(&zone.morph, false);
        if let Some(partials) = &zone.partials {
            self.partials.release(partials);
        }
        self.tones_released = true;
        if let Some(noise) = &zone.noise {
            self.noise.release(&noise.level, true);
            for (clock, level) in self.band_clocks.iter_mut().zip(&noise.band_levels) {
                if let Some(level) = level {
                    clock.release(level, true);
                }
            }
        }
        if let Some(tone_level) = &zone.tone_level {
            self.tone.release(tone_level, true);
        }
        if let Some((envelope, _)) = filter.and_then(|f| f.envelope.as_ref()) {
            self.filter.release(envelope, true);
        }
    }

    /// How many of the zone's samples its next `n` play, and how much of its onset is left
    /// after them: its onset plays `stretch` times as fast, the rest as recorded.
    fn warp(&mut self, n: usize, sample_rate: f32) -> f64 {
        if self.onset_left <= 0.0 {
            return n as f64;
        }
        let seconds = n as f64 / f64::from(sample_rate);
        let quick = seconds * self.stretch;
        let zone = if quick < self.onset_left {
            self.onset_left -= quick;
            quick
        } else {
            let left = std::mem::take(&mut self.onset_left);
            left + (seconds - left / self.stretch)
        };
        zone * f64::from(sample_rate)
    }

    /// Zone `index` fading in on a legato note from `from`, the voice's heaviest part: its
    /// clocks where a held note settles (design §4), and the oscillators' phases and the
    /// noise and tone filter's state carried on from `from`, so the crossfade blends rather
    /// than starting afresh.
    fn settled(
        index: usize,
        zone: &BakedZone,
        filter: Option<&BakedToneFilter>,
        from: &Part,
        sample_rate: f32,
    ) -> Part {
        let at = zone.amp.settle();
        let mut part = Part {
            zone: index,
            phases: from.phases,
            rng: from.rng,
            svf: from.svf,
            tone_svf: from.tone_svf,
            ..Part::OFF
        };
        part.amp.advance(&zone.amp, at);
        part.pitch.advance(&zone.pitch, at);
        part.morph.advance(&zone.morph, at);
        part.amp_level = part.amp.value(&zone.amp);
        if let Some(noise) = &zone.noise {
            part.noise.advance(&noise.level, at);
            part.noise_level = part.noise.value(&noise.level);
            for (b, level) in noise.band_levels.iter().enumerate() {
                if let Some(level) = level {
                    part.band_clocks[b].advance(level, at);
                    part.band_levels[b] = part.band_clocks[b].value(level);
                }
            }
        }
        if let Some(tone_level) = &zone.tone_level {
            part.tone.advance(tone_level, at);
            part.tone_level = part.tone.value(tone_level);
        }
        if let Some((envelope, _)) = filter.and_then(|f| f.envelope.as_ref()) {
            part.filter.advance(envelope, at);
        }
        if let Some(partials) = &zone.partials {
            part.partials.skip(partials, at, sample_rate);
        }
        part.tones_from = at;
        part
    }

    /// The tone filter's coefficients for this zone's next block, at frequency `freq`, with
    /// the note's own cutoff `shift` in octaves (from its velocity and variation), from its
    /// envelope at the block's start.
    fn tone_coefficients(
        &self,
        filter: &BakedToneFilter,
        shift: f32,
        zone: &BakedZone,
        freq: f64,
        sample_rate: f32,
    ) -> SvfCoefficients {
        let key_ratio = (freq / key_freq(zone.root)) as f32;
        let envelope = filter
            .envelope
            .as_ref()
            .map_or(0.0, |(envelope, depth)| depth * self.filter.value(envelope));
        let cutoff =
            filter.cutoff_hz * key_ratio.powf(filter.key_track) * (shift + envelope).exp2();
        let filter = NoiseFilter {
            mode: filter.mode,
            cutoff_hz: cutoff.clamp(*CUTOFF_RANGE.start(), *CUTOFF_RANGE.end()),
            q: filter.q,
        };
        SvfCoefficients::new(filter, sample_rate)
    }

    /// The note's frequency at the block's start, after the pitch envelope and any glide.
    fn freq(&self, zone: &BakedZone) -> f64 {
        let semitones = self.pitch.value(&zone.pitch) + self.bend;
        self.base_freq * f64::from(semitones / 12.0).exp2()
    }

    /// Plans the zone's partials for its next block, which plays `step` of the zone's
    /// samples, if it has any, at `pitch` times the note's frequency. They are scaled in
    /// the voice by the zone's weight and its amp level, the higher of the block's start
    /// and end.
    fn plan_partials(
        &mut self,
        zone: &BakedZone,
        ending: bool,
        sample_rate: f32,
        step: f64,
        pitch: f64,
    ) -> Option<PartialsBlock> {
        let partials = zone.partials.as_ref()?;
        let amp_end = if ending {
            self.amp_level
        } else {
            let mut amp = self.amp;
            amp.advance(&zone.amp, step as f32 / sample_rate);
            amp.value(&zone.amp)
        };
        let scale = self.weight.max(self.target) * self.amp_level.max(amp_end);
        let freq = self.freq(zone) * pitch;
        Some(self.partials.plan(partials, freq, scale, sample_rate, step))
    }

    /// Adds the zone's next block, times its weight and a gain ramping across `gain`, to
    /// `left` and `right`, the zone's clocks moving on `step` of its samples:
    /// its tone, its partials as `partials` plans them and its tones' samples `tones`,
    /// which play as the partials do, through the instrument's tone `filter` with the
    /// note's cutoff shift at the block's start and end if it has one, and its noise bands,
    /// placed in stereo, its pitch and placement moving as `moved` says. While `ending`, the
    /// end fade steps down from `fade` each sample. Returns the fade reached, and whether it
    /// reached silence, where the zone stops mid-block.
    ///
    /// A lone copy of the keyframes leaves the whole zone at one place, so it renders as
    /// one signal and is placed at the end. Several copies make the tone stereo: each copy
    /// adds at its own place, the partials at the voice's, the tone filter runs on each
    /// side, and the noise adds at the voice's place after it.
    #[expect(clippy::too_many_arguments)]
    fn render(
        &mut self,
        zone: &BakedZone,
        gain: (f32, f32),
        (mut fade, ending): (f32, bool),
        (sample_rate, step): (f32, f64),
        (partials, tones): (Option<&PartialsBlock>, Option<&[f32]>),
        filter: Option<(&BakedToneFilter, [f32; 2])>,
        moved: &Moved,
        left: &mut [f32],
        right: &mut [f32],
    ) -> (f32, bool) {
        let n = left.len();
        let note = self.freq(zone);
        let (freq, freq_end) = (note * moved.pitch[0], note * moved.pitch[1]);
        let (k0, k1, blend) = keyframes(zone.waves.len(), self.morph.value(&zone.morph));
        let (wave0, wave1) = (&*zone.waves[k0], &*zone.waves[k1]);
        // A cutoff the LFOs move ramps across the block, rather than stepping each block.
        let tone_filter = filter.map(|(filter, [shift, shift_end])| {
            let start = self.tone_coefficients(filter, shift, zone, freq, sample_rate);
            let end = (shift_end != shift)
                .then(|| self.tone_coefficients(filter, shift_end, zone, freq_end, sample_rate));
            (start, end)
        });
        let [placement, placement_end] = &moved.places;

        let real = n as f32 / sample_rate;
        let weight = self.weight;
        self.weight = move_to(weight, self.target, self.weight_rate * real);
        self.bend = move_to(self.bend, 0.0, self.bend_rate * real);
        let dt = step as f32 / sample_rate;
        for (clock, envelope) in [
            (&mut self.amp, &zone.amp),
            (&mut self.pitch, &zone.pitch),
            (&mut self.morph, &zone.morph),
        ] {
            clock.advance(envelope, dt);
        }
        if let Some((envelope, _)) = filter.and_then(|(f, _)| f.envelope.as_ref()) {
            self.filter.advance(envelope, dt);
        }
        let amp_start = self.amp_level;
        let amp_end = if ending {
            amp_start
        } else {
            self.amp.value(&zone.amp)
        };
        self.amp_level = amp_end;
        let tone_start = self.tone_level;
        self.tone_level = match &zone.tone_level {
            Some(tone_level) => {
                self.tone.advance(tone_level, dt);
                self.tone.value(tone_level)
            }
            // Without one the keyframes play at 1, ramping there if it was switched off.
            None => 1.0,
        };
        let tone_end = self.tone_level;
        // The sound's boost; 1 leaves every sample as it was.
        let gain = (gain.0 * zone.boost, gain.1 * zone.boost);

        let noise = zone.noise.as_ref().map(|noise| {
            self.noise.advance(&noise.level, dt);
            let start = self.noise_level;
            self.noise_level = self.noise.value(&noise.level);
            let bands = &noise.bands;
            let mut coefficients =
                [SvfCoefficients::new(bands[0].filter, sample_rate); MAX_NOISE_BANDS];
            for (c, band) in coefficients.iter_mut().zip(bands).skip(1) {
                *c = SvfCoefficients::new(band.filter, sample_rate);
            }
            // Each band's gain at the block's start and end: its own level scales it.
            let mut gains = [(0.0, 0.0); MAX_NOISE_BANDS];
            for (b, (band, level)) in bands.iter().zip(&noise.band_levels).enumerate() {
                gains[b] = match level {
                    Some(level) => {
                        self.band_clocks[b].advance(level, dt);
                        let start = self.band_levels[b];
                        self.band_levels[b] = self.band_clocks[b].value(level);
                        (band.gain * start, band.gain * self.band_levels[b])
                    }
                    None => (band.gain, band.gain),
                };
            }
            let level = (start, self.noise_level);
            (coefficients, gains, bands.len(), level, noise.follows_amp)
        });

        // Above half the sample rate the tone is silent for now; noise and envelopes go on.
        // Below the zone's lowest kept level, it plays that level: fewer harmonics, never
        // aliasing. Unison copies share the level of the highest.
        let lowest = wave0.first_level().max(wave1.first_level());
        let top = (freq.max(freq_end) * placement.top_ratio()) as f32;
        let fine = wave0.fine();
        let level = level_in(top, sample_rate, fine).map(|level| level.max(lowest));
        // A level of the other kind of tables (Fine tables switched while the note sounds)
        // numbers them differently, so the tone doesn't crossfade from it.
        let same_kind = std::mem::replace(&mut self.level_fine, fine) == fine;
        let previous = std::mem::replace(&mut self.level, level).filter(|_| same_kind);
        let tone = level.map(|level| {
            let from = previous.map(|p| p.max(lowest)).filter(|&p| p != level);
            (level, from)
        });
        // The keyframes at `phase`, `w` of the way through the block.
        let keyframe = |(level, crossfade_from): (usize, Option<usize>), phase: f64, w: f32| {
            let wave = blended(wave0, wave1, blend, level, phase);
            match crossfade_from {
                Some(old) => {
                    let old_wave = blended(wave0, wave1, blend, old, phase);
                    old_wave + w * (wave - old_wave)
                }
                None => wave,
            }
        };

        // Whole cycles leave a phase where it was. Dropping them keeps it in 0..1 with one
        // wrap per sample, even while the pitch is above the sample rate (and silent).
        let copies = placement.copies;
        // An LFO on the pitch ramps each copy's step across the block; without one the
        // ramp adds exactly 0.
        let inc =
            |freq: f64, k: usize| (freq * placement.ratios[k] / f64::from(sample_rate)).fract();
        let incs: [f64; UNISON] = std::array::from_fn(|k| inc(freq, k));
        let inc_moves: [f64; UNISON] = std::array::from_fn(|k| inc(freq_end, k) - incs[k]);
        let fade_step = 1.0 / (END_FADE * sample_rate);
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let w = (i + 1) as f32 / n as f32;
            let (pan_l, pan_r) = between(placement.pan, placement_end.pan, w);
            let tone_coefficients = tone_filter.as_ref().map(|(start, end)| match end {
                Some(end) => start.between(end, w),
                None => *start,
            });
            let partial = partials.map(|block| self.partials.next(block, w));
            let partial = match tones {
                Some(tones) => Some(partial.unwrap_or(0.0) + tones[i]),
                None => partial,
            };
            let noise =
                noise
                    .as_ref()
                    .map(|(coefficients, gains, count, (start, end), follows_amp)| {
                        let level = start + w * (end - start);
                        let gain = |(from, to): (f32, f32)| from + w * (to - from);
                        // Band 1 first, so one band at gain 1 adds exactly what the POC's noise did.
                        let mut bands = gain(gains[0])
                            * self.svf[0].process(&coefficients[0], self.rng[0].next());
                        for b in 1..*count {
                            bands += gain(gains[b])
                                * self.svf[b].process(&coefficients[b], self.rng[b].next());
                        }
                        (level * bands, *follows_amp)
                    });
            // Noise at its own level is added after the amp, not scaled by it.
            let (noise, own_noise) = match noise {
                Some((noise, true)) => (Some(noise), None),
                Some((noise, false)) => (None, Some(noise)),
                None => (None, None),
            };
            let amp = amp_start + w * (amp_end - amp_start);
            // Exactly the tone gain without a keyframe level: 1 + w · 0 is 1.
            let tone_gain = zone.tone_gain * (tone_start + w * (tone_end - tone_start));
            let gain = gain.0 + w * (gain.1 - gain.0);
            let weight = weight + w * (self.weight - weight);
            if copies == 1 {
                let mut s = 0.0;
                if let Some(tone) = tone {
                    s += tone_gain * keyframe(tone, self.phases[0], w);
                }
                if let Some(partial) = partial {
                    s += partial;
                }
                if let Some(coefficients) = &tone_coefficients {
                    s = self.tone_svf[0].process(coefficients, s);
                }
                if let Some(noise) = noise {
                    s += noise;
                }
                let mut out = s * amp;
                if let Some(noise) = own_noise {
                    out += noise;
                }
                let out = weight * (out * gain * fade);
                *l += out * pan_l;
                *r += out * pan_r;
            } else {
                let (mut sl, mut sr) = (0.0, 0.0);
                if let Some(tone) = tone {
                    let gains = placement.gains.iter().zip(&placement_end.gains);
                    for (&phase, (&from, &to)) in self.phases[..copies].iter().zip(gains) {
                        let (gain_l, gain_r) = between(from, to, w);
                        let wave = keyframe(tone, phase, w);
                        sl += gain_l * wave;
                        sr += gain_r * wave;
                    }
                    sl *= tone_gain;
                    sr *= tone_gain;
                }
                if let Some(partial) = partial {
                    sl += pan_l * partial;
                    sr += pan_r * partial;
                }
                if let Some(coefficients) = &tone_coefficients {
                    sl = self.tone_svf[0].process(coefficients, sl);
                    sr = self.tone_svf[1].process(coefficients, sr);
                }
                if let Some(noise) = noise {
                    sl += pan_l * noise;
                    sr += pan_r * noise;
                }
                let scale = weight * amp * gain * fade;
                *l += sl * scale;
                *r += sr * scale;
                if let Some(noise) = own_noise {
                    let own = weight * gain * fade * noise;
                    *l += pan_l * own;
                    *r += pan_r * own;
                }
            }
            let w64 = f64::from(w);
            for ((phase, inc), moves) in self.phases[..copies].iter_mut().zip(&incs).zip(&inc_moves)
            {
                *phase += inc + w64 * moves;
                if *phase >= 1.0 {
                    *phase -= 1.0;
                }
            }
            if ending {
                fade -= fade_step;
                // Within half a step of silence is silence: rounding can't add a sample.
                if fade <= 0.5 * fade_step {
                    return (fade, true);
                }
            }
        }
        (fade, false)
    }
}

impl Placement {
    /// One copy at the centre.
    const CENTRE: Placement = Placement {
        copies: 1,
        ratios: [1.0; UNISON],
        gains: [(1.0, 1.0); UNISON],
        pan: (1.0, 1.0),
        place: 0.0,
        spread: 0.0,
    };

    /// The copies and place of a note on `key` with `settings` (MVP design §4.1). Key-to-pan
    /// puts the voice at `key_pan × (key − 64) / 63.5`, within the field. Two copies sit
    /// at half the detune either side of the note and the spread either side of the voice;
    /// three at the whole detune and spread either side, and at the note and the voice.
    /// Each copy adds at 1/√n of its level, so n copies out of phase keep the power of one.
    /// Without detune the note plays one copy at the voice's place: copies tuned alike
    /// would stay apart in phase all note long, cancelling a sine and thinning other waves,
    /// and in phase they would only add level.
    fn new(settings: &VoiceSettings, key: u8) -> Self {
        let place = (settings.key_pan * (f32::from(key) - 64.0) / 63.5).clamp(-1.0, 1.0);
        let copies = if settings.detune_cents == 0.0 {
            1
        } else {
            usize::from(settings.unison.clamp(1, MAX_UNISON))
        };
        let detune = settings.detune_cents;
        // Each copy's tuning in cents.
        let cents = match copies {
            2 => [-0.5 * detune, 0.5 * detune, 0.0],
            3 => [-detune, 0.0, detune],
            _ => [0.0; UNISON],
        };
        Self {
            copies,
            ratios: cents.map(|cents| f64::from(cents / 1200.0).exp2()),
            place,
            spread: settings.spread,
            ..Self::CENTRE
        }
        .moved(0.0)
    }

    /// The same copies with the voice's place moved by `shift`, as an LFO moves it: the
    /// copies keep their offsets from it, each clamped within the field.
    fn moved(&self, shift: f32) -> Self {
        let (place, spread) = (self.place + shift, self.spread);
        // Each copy's offset from the voice's place.
        let offsets = match self.copies {
            2 => [-spread, spread, 0.0],
            3 => [-spread, 0.0, spread],
            _ => [0.0; UNISON],
        };
        let share = (self.copies as f32).sqrt().recip();
        Self {
            gains: offsets.map(|offset| {
                let (l, r) = placed(place + offset);
                (share * l, share * r)
            }),
            pan: placed(place),
            ..*self
        }
    }

    /// The highest copy's frequency, as a ratio to the note's.
    fn top_ratio(&self) -> f64 {
        self.ratios[..self.copies]
            .iter()
            .copied()
            .fold(1.0, f64::max)
    }
}

/// The left and right gains that place a sound at `position`, from -1 (left) to 1
/// (right), clamped there (design §6): √2·cos θ and √2·sin θ for θ = (position + 1)·π/4.
/// They keep its power wherever it goes, and are exactly 1 at the centre, so a centred
/// voice adds to each side what it always did.
fn placed(position: f32) -> (f32, f32) {
    if position == 0.0 {
        return (1.0, 1.0);
    }
    let (sin, cos) = ((position.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4).sin_cos();
    (SQRT_2 * cos, SQRT_2 * sin)
}

impl Variation {
    /// No variation.
    const NONE: Variation = Variation {
        level: 1.0,
        pitch: 1.0,
        octaves: 0.0,
    };

    /// The variation of note `note` on `slot` at `amount` (0..=1): level, pitch and cutoff
    /// shifts drawn evenly within `amount` times [`VARIATION_DB`], [`VARIATION_CENTS`] and
    /// [`VARIATION_OCTAVES`] either way, from the note's own generator, so the same note
    /// number always varies the same way.
    fn draw(slot: usize, note: u64, amount: f32) -> Self {
        if amount == 0.0 {
            return Self::NONE;
        }
        let mut rng = Xorshift32::for_variation(slot, note);
        let db = amount * VARIATION_DB * rng.next();
        let cents = amount * VARIATION_CENTS * rng.next();
        let octaves = amount * VARIATION_OCTAVES * rng.next();
        Self {
            level: 10.0_f32.powf(db / 20.0),
            pitch: f64::from(cents / 1200.0).exp2(),
            octaves,
        }
    }
}

/// Which two keyframes the morph position `morph` (0..1 across `count` keyframes) falls
/// between, and how far from the first to the second.
fn keyframes(count: usize, morph: f32) -> (usize, usize, f32) {
    if count < 2 {
        return (0, 0, 0.0);
    }
    let position = morph.clamp(0.0, 1.0) * (count - 1) as f32;
    let k0 = (position as usize).min(count - 2);
    (k0, k0 + 1, position - k0 as f32)
}

/// The two keyframes' tables at `level`, blended.
fn blended(wave0: &BakedWave, wave1: &BakedWave, blend: f32, level: usize, phase: f64) -> f32 {
    let a = lookup(wave0.table(level), phase);
    if blend == 0.0 {
        return a;
    }
    a + blend * (lookup(wave1.table(level), phase) - a)
}

/// The pair `w` of the way from `from` to `to`; exactly `from` when they are the same.
fn between(from: (f32, f32), to: (f32, f32), w: f32) -> (f32, f32) {
    (from.0 + w * (to.0 - from.0), from.1 + w * (to.1 - from.1))
}

/// `value` moved `step` towards `target`, landing on it rather than passing it.
fn move_to(value: f32, target: f32, step: f32) -> f32 {
    if (target - value).abs() <= step {
        target
    } else {
        value + step.copysign(target - value)
    }
}

/// Linear interpolation at `phase` in 0..1 in a table of any length plus a guard sample.
fn lookup(table: &[f32], phase: f64) -> f32 {
    let len = table.len() - 1;
    let pos = phase * len as f64;
    // Phases just below 1.0 can round up to the length.
    let i = (pos as usize).min(len - 1);
    let frac = (pos - i as f64) as f32;
    table[i] + frac * (table[i + 1] - table[i])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::bake::{Baker, LEVELS, TABLE_LEN};
    use crate::curve::{Curve, Interp, Point};
    use crate::envelope::{Envelope, Sustain};
    use crate::instrument::{FilterMode, Instrument, InstrumentBaker, Sound, ToneFilter, Zone};
    use crate::partials::{Partial, Partials};

    const SR: f32 = 48_000.0;
    const BLOCK: usize = 32;
    /// A stopped song at 120 bpm, for LFOs that follow the beat.
    const CLOCK: LfoClock = LfoClock {
        seconds: 0.0,
        quarters: 0.0,
        bpm: 120.0,
    };

    fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
        let curve = Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            vec![Interp::Linear; points.len() - 1],
        )
        .unwrap();
        Envelope::new(curve, sustain).unwrap()
    }

    fn baked(edit: impl FnOnce(&mut Sound)) -> BakedInstrument {
        let mut sound = Sound::init();
        edit(&mut sound);
        InstrumentBaker::new().bake(&Instrument::new("Init", sound))
    }

    /// A voice playing `key` on `inst` at full velocity.
    fn started(key: u8, inst: &BakedInstrument) -> Voice {
        let mut v = Voice::OFF;
        v.start(
            (0, key, 1.0),
            1,
            (0, 1),
            inst,
            inst.choose(key, 1.0).unwrap(),
        );
        v
    }

    /// Renders `blocks` engine blocks and returns their left side, joined.
    fn run(voice: &mut Voice, inst: &BakedInstrument, blocks: usize) -> Vec<f32> {
        let mut left = vec![0.0; blocks * BLOCK];
        let mut right = left.clone();
        for (l, r) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
            voice.render(
                Some(inst),
                (SR, CLOCK, &mut ToneBanks::new(SR), &TrackLines::NONE),
                l,
                r,
            );
        }
        left
    }

    #[test]
    fn a_voice_plays_at_the_centre_the_same_on_both_sides() {
        let inst = BakedInstrument::from_wave(Baker::new().bake_curve(&Curve::saw()));
        let mut v = started(69, &inst);
        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        v.render(
            Some(&inst),
            (SR, CLOCK, &mut ToneBanks::new(SR), &TrackLines::NONE),
            &mut left,
            &mut right,
        );
        assert!(left.iter().any(|&s| s != 0.0));
        assert_eq!(left, right);
    }

    #[test]
    fn the_init_amp_envelope_rises_in_5_ms_and_releases_in_100_ms() {
        let inst = BakedInstrument::from_wave(Baker::new().bake_curve(&Curve::saw()));
        let mut v = started(69, &inst);
        run(&mut v, &inst, 256 / BLOCK);
        assert!(v.parts[0].amp_level > 0.99, "{}", v.parts[0].amp_level);
        v.release(Some(&inst));
        assert!(v.is_released());
        run(&mut v, &inst, 4_800 / BLOCK - 2);
        assert!(!v.is_off());
        run(&mut v, &inst, 3);
        assert!(v.is_off());
    }

    #[test]
    fn an_amp_curve_ending_above_silence_fades_out_in_5_ms() {
        let inst = baked(|i| i.amp = envelope(&[(0.0, 1.0), (0.01, 1.0)], None));
        let mut v = started(69, &inst);
        let out = run(&mut v, &inst, 480 / BLOCK + 240 / BLOCK + 1);
        assert!(v.is_off());
        // The last samples before the voice stops are nearly silent.
        let tail = &out[480 + 240 - BLOCK..480 + 240];
        assert!(tail.iter().all(|s| s.abs() < 0.1), "{tail:?}");
    }

    #[test]
    fn a_faded_out_voice_falls_steadily_to_silence_within_5_ms() {
        // A held sine at full level: Init's gain of 0.5 times a peak of 1.
        let inst = baked(|i| *i.wave_mut(0).unwrap() = Curve::sine().into());
        let mut v = started(69, &inst);
        run(&mut v, &inst, 20);
        v.fade_out();
        let (mut gains, mut out) = (Vec::new(), Vec::new());
        while !v.is_off() && gains.len() < 1_000 {
            gains.push(v.fade());
            let (mut l, mut r) = ([0.0], [0.0]);
            v.render(
                Some(&inst),
                (SR, CLOCK, &mut ToneBanks::new(SR), &TrackLines::NONE),
                &mut l,
                &mut r,
            );
            out.push(l[0]);
        }
        // 5 ms is 240 samples, in which the gain falls by the same step every sample.
        assert_eq!(gains.len(), 240);
        assert_eq!(gains[0], 1.0);
        assert!(
            gains
                .windows(2)
                .all(|w| (w[0] - w[1] - 1.0 / 240.0).abs() < 1e-5)
        );
        for (k, s) in out.iter().enumerate() {
            assert!(s.abs() <= 0.5 * gains[k] + 1e-4, "sample {k}: {s}");
        }
    }

    #[test]
    fn a_voice_without_an_instrument_ends() {
        let inst = BakedInstrument::from_wave(Baker::new().bake_curve(&Curve::saw()));
        let mut v = started(69, &inst);
        v.render(
            None,
            (SR, CLOCK, &mut ToneBanks::new(SR), &TrackLines::NONE),
            &mut [0.0; BLOCK],
            &mut [0.0; BLOCK],
        );
        assert!(v.is_off());
        v = started(69, &inst);
        v.release(None);
        assert!(v.is_off());
    }

    #[test]
    fn a_pitch_above_nyquist_is_silent_but_the_note_goes_on() {
        // +24 semitones for 10 ms takes A7 (3.5 kHz) above half of 16 kHz.
        let inst = baked(|i| {
            i.pitch = envelope(&[(0.0, 24.0), (0.01, 24.0), (0.01, 0.0), (1.0, 0.0)], None)
        });
        let mut v = started(105, &inst);
        let (mut left, mut right) = (vec![0.0; 80], vec![0.0; 80]);
        v.render(
            Some(&inst),
            (
                16_000.0,
                CLOCK,
                &mut ToneBanks::new(16_000.0),
                &TrackLines::NONE,
            ),
            &mut left,
            &mut right,
        );
        assert!(left.iter().chain(&right).all(|&s| s == 0.0));
        assert!(v.is_held());
    }

    /// Whether `s` is a subnormal number, which the CPU works on slowly.
    fn subnormal(s: f32) -> bool {
        s != 0.0 && s.abs() < f32::MIN_POSITIVE
    }

    #[test]
    fn a_decayed_partial_falls_to_exact_silence_long_before_subnormal_numbers() {
        // A lone partial, no tone, falling 60 dB every 0.1 s: −400 dB, 1e-20, at 0.67 s,
        // and f32's subnormal numbers from 1.26 s.
        let inst = baked(|i| {
            i.tone_gain = 0.0;
            i.amp = envelope(&[(0.0, 1.0), (0.1, 1.0)], Some(Sustain::Point(1)));
            let partial = Partial {
                ratio: 1.0,
                gain: 1.0,
                attack: 0.0,
                decay: 0.1,
                knee: None,
                decay2: None,
                beat: None,
            };
            i.partials = Some(Partials::new(i.amp.clone(), vec![partial]).unwrap());
        });
        let mut v = started(69, &inst);
        let out = run(&mut v, &inst, 72_000 / BLOCK);
        assert!(out[..4_800].iter().any(|&s| s.abs() > 0.1));
        assert!(!out.iter().copied().any(subnormal));
        let silent = (0.7 * SR) as usize;
        assert!(out[silent..].iter().all(|&s| s == 0.0));
        assert!(v.is_held());
    }

    #[test]
    fn a_tone_filter_whose_input_stops_settles_to_exact_silence() {
        // A7 (3.5 kHz) at 16 kHz through a low-pass for 10 ms, then two octaves up, above
        // half the sample rate, where its tone is silent.
        let mut sound = Sound::init();
        sound.amp = envelope(&[(0.0, 1.0), (0.1, 1.0)], Some(Sustain::Point(1)));
        sound.pitch = envelope(&[(0.0, 0.0), (0.01, 0.0), (0.01, 24.0), (1.0, 24.0)], None);
        let mut inst = Instrument::new("Filtered", sound);
        inst.filter = Some(ToneFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 2_000.0,
            resonance: 0.0,
            key_track: 0.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        let inst = InstrumentBaker::new().bake(&inst);
        let mut v = started(105, &inst);
        let (mut left, mut right) = (vec![0.0; 8_000], vec![0.0; 8_000]);
        for (l, r) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
            v.render(
                Some(&inst),
                (
                    16_000.0,
                    CLOCK,
                    &mut ToneBanks::new(16_000.0),
                    &TrackLines::NONE,
                ),
                l,
                r,
            );
        }
        assert!(left[..160].iter().any(|&s| s.abs() > 0.01));
        assert!(!left.iter().chain(&right).copied().any(subnormal));
        assert!(left[4_000..].iter().all(|&s| s == 0.0));
        assert_eq!(v.parts[0].tone_svf, [Svf::RESET; 2]);
    }

    #[test]
    fn morph_picks_the_keyframes_around_its_position() {
        assert_eq!(keyframes(1, 0.7), (0, 0, 0.0));
        assert_eq!(keyframes(2, 0.25), (0, 1, 0.25));
        assert_eq!(keyframes(3, 0.75), (1, 2, 0.5));
        assert_eq!(keyframes(3, 1.0), (1, 2, 1.0));
        assert_eq!(keyframes(3, -1.0), (0, 1, 0.0));
    }

    #[test]
    fn a_level_change_crossfades_across_its_block() {
        // Tables holding a different constant per level make the crossfade visible.
        let levels = std::array::from_fn::<f32, LEVELS, _>(|l| 0.1 * (l + 1) as f32);
        // An octave up after 10 ms moves G2 (98 Hz) from level 3 to level 4.
        let mut inst = baked(|i| {
            i.amp = envelope(&[(0.0, 1.0), (1.0, 1.0)], Some(Sustain::Point(1)));
            i.pitch = envelope(&[(0.0, 0.0), (0.01, 0.0), (0.01, 12.0), (1.0, 12.0)], None);
        });
        inst.zone_mut(0).waves = vec![Arc::new(BakedWave::constant_levels(0, levels))];
        let gain = inst.gain;
        let mut v = started(43, &inst);
        let out = run(&mut v, &inst, 16);
        let before = &out[14 * BLOCK..15 * BLOCK];
        let during = &out[15 * BLOCK..16 * BLOCK];
        assert!(before.iter().all(|&s| (s - 0.4 * gain).abs() < 1e-6));
        assert!(
            during.windows(2).all(|w| w[1] > w[0]),
            "rises steadily across the block"
        );
        assert!(
            (during[0] - 0.4 * gain).abs() < 0.01 && (during[BLOCK - 1] - 0.5 * gain).abs() < 1e-6
        );
    }

    #[test]
    fn lookup_interpolates_and_never_reads_past_the_guard() {
        let mut table = vec![0.0; TABLE_LEN + 1];
        table[1] = 1.0;
        assert_eq!(lookup(&table, 0.5 / TABLE_LEN as f64), 0.5);
        // The largest phase below 1.0 rounds up to TABLE_LEN when scaled.
        assert_eq!(lookup(&table, 1.0 - f64::EPSILON / 2.0), 0.0);
        // A shorter table: 32 samples and its guard.
        let mut short = vec![0.0; 33];
        short[31] = 1.0;
        assert_eq!(lookup(&short, 31.5 / 32.0), 0.5);
        assert_eq!(lookup(&short, 1.0 - f64::EPSILON / 2.0), 0.0);
    }

    /// A drawn cycle with jumps and a narrow spike: harmonics up to the top of the table.
    fn rich_curve() -> Curve {
        let points = [
            (0.0, 0.0),
            (0.02, 1.0),
            (0.04, -0.2),
            (0.3, 0.5),
            (0.3, -0.7),
            (0.55, 0.1),
            (0.7, -1.0),
            (0.71, 0.9),
            (1.0, 0.0),
        ];
        let mut segs = vec![Interp::Linear; points.len() - 1];
        segs[4] = Interp::Hold;
        Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            segs,
        )
        .unwrap()
    }

    /// `key` held on `inst` for `samples` at 48 kHz, one engine block at a time.
    fn note(inst: &BakedInstrument, key: u8, samples: usize) -> Vec<f32> {
        let mut v = started(key, inst);
        run(&mut v, inst, samples / BLOCK)
    }

    #[test]
    fn culled_tables_render_like_full_ones_within_60_db() {
        // A zone over C5–C7 whose pitch envelope holds an octave down, then two octaves
        // up: at 48 kHz its notes play levels 4 to 9, every level whose table is shorter
        // than the full 2048 samples. It keeps levels 3 to 9.
        let mut sound = Sound::init();
        sound.amp = envelope(&[(0.0, 1.0), (1.0, 1.0)], Some(Sustain::Point(1)));
        sound.pitch = envelope(
            &[
                (0.0, -12.0),
                (0.05, -12.0),
                (0.05, 24.0),
                (0.1, 24.0),
                (0.1, 0.0),
                (0.15, 0.0),
            ],
            None,
        );
        for (name, wave) in [
            ("saw", Curve::saw()),
            ("square", Curve::square()),
            ("sine", Curve::sine()),
            ("drawn", rich_curve()),
        ] {
            *sound.wave_mut(0).unwrap() = wave.clone().into();
            let zone = Zone {
                keys: (72, 96),
                root: 84,
                ..Zone::everywhere(sound.clone())
            };
            let inst = Instrument::from_zones("Test", vec![zone]).unwrap();
            let culled = InstrumentBaker::new().bake(&inst);
            assert_eq!(culled.zones()[0].waves[0].first_level(), 3);
            let mut full = InstrumentBaker::new().bake(&inst);
            full.zone_mut(0).waves = vec![Arc::new(Baker::new().bake_curve_full(&wave))];
            // Lowest key, root and top key, each through both pitch extremes.
            for key in [72, 84, 96] {
                let (culled, full) = (note(&culled, key, 7200), note(&full, key, 7200));
                // The residual's RMS against the full render's peak. Worst over these
                // notes and waves: with S = 32, −56.8 dB (peak −46.4 dB); with S = 64,
                // −68.9 dB (peak −58.4 dB); with S = 128, −81.0 dB (peak −70.4 dB). The
                // worst peak comes from a wave whose energy sits at its level's top
                // harmonic, such as a lone sine at level 9, in a table of S samples.
                let peak = full.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
                let square_sum: f32 = culled.iter().zip(&full).map(|(a, b)| (a - b).powi(2)).sum();
                let rms = (square_sum / full.len() as f32).sqrt();
                let db = 20.0 * (rms / peak).log10();
                assert!(db < -60.0, "{name} on key {key}: {db:.1} dB");
            }
        }
    }

    #[test]
    fn a_note_below_its_zones_lowest_kept_level_plays_that_level() {
        // Tables holding a different constant per level tell which level the voice reads.
        let levels = std::array::from_fn::<f32, LEVELS, _>(|l| 0.1 * (l + 1) as f32);
        let inst = BakedInstrument::from_wave(BakedWave::constant_levels(5, levels));
        // A2 (110 Hz) would play level 3 at 48 kHz, which this wave doesn't keep.
        let out = note(&inst, 45, 512);
        assert!((out[511] - 0.6 * inst.gain).abs() < 1e-6, "{}", out[511]);
    }
}
