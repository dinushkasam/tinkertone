//! Tier 3's first chapter, Making sounds (v0.3 design §4): lessons 23 to 34, from what
//! makes a sound to a sound of your own in a song. Each starts on a song whose track
//! Synth plays a sound built here: most the plain sound (§2), a sine at full level, which
//! the learner changes in the Sound tab. Their Listen examples are such sounds too, and
//! their checks read the sound through [`checks`].

use std::sync::{Arc, LazyLock};

use synth_core::curve::{Curve, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    Category, FilterMode, Instrument, NoiseBand, NoiseFilter, NoiseLayer, Sound, ToneFilter,
    VoiceSettings,
};
use synth_core::partials::{Partial, Partials};
use synth_core::song::{BAR, Note, PPQ, Project};
use synth_core::wave::{Harmonics, Wave};

use super::checks::{
    self, BAND_HZ, CENTS, COUNT, HUNDREDTHS, HZ, LEVEL, MS, OCTAVES, PARTIAL_RATIO,
    PARTIAL_SECONDS, PERCENT, PLAIN, SECONDS,
};
use super::first_music::{BPM, E, KIT, PIANO, Q, Said, W, play, play_step, redone, tune};
use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::library;
use crate::start;
use crate::tours::{Seen, Spot, Target, keys, zoom_key};
use crate::widgets::harmonic_bars::FLOOR_DB;
use crate::widgets::partials_editor::{self, default_partials};

pub(super) const CHAPTER: &str = "Making sounds";

const C4: u8 = 60;
const E4: u8 = 64;
const F4: u8 = 65;
const G4: u8 = 67;
const A4: u8 = 69;
const C5: u8 = 72;

/// A tune to hear a sound by: C4, E4, G4 and C5, a beat each.
const PHRASE: [(u8, u32); 4] = [(C4, Q), (E4, Q), (G4, Q), (C5, Q)];

/// The tier's lessons, in order.
pub fn lessons() -> Vec<Lesson> {
    vec![
        what_makes_a_sound(),
        draw_a_wave(),
        harmonics(),
        loud_and_soft_over_time(),
        a_sound_that_changes(),
        brightness_the_tone_filter(),
        pitch_on_the_move(),
        noise_air_and_hats(),
        bells_and_metal(),
        thick_and_wide(),
        keep_your_sound(),
        a_sound_for_your_song(),
    ]
}

// ---------------------------------------------------------------------------------------
// Sounds

/// An envelope through `points`, every segment linear.
fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .expect("the lessons' envelopes are valid");
    Envelope::new(curve, sustain).expect("the lessons' envelopes are valid")
}

/// The plain sound's Amp: full level 5 ms in, so no wave starts with a click, held there
/// while the key is down (its point at 1 s gives a pluck a point to draw down), and let go
/// over 0.1 s.
fn flat() -> Envelope {
    envelope(
        &[(0.0, 0.0), (0.005, 1.0), (1.0, 1.0), (1.1, 0.0)],
        Some(Sustain::Point(2)),
    )
}

/// A sound of `wave`, at the plain sound's [`flat`] Amp.
fn sound(wave: impl Into<Wave>) -> Sound {
    let mut sound = Sound::init();
    *sound.wave_mut(0).expect("a sound has a keyframe") = wave.into();
    sound.amp = flat();
    sound
}

/// The plain sound (v0.3 design §2): a sine, at full level while the key is down.
fn plain() -> Sound {
    sound(Curve::sine())
}

/// A sound whose harmonics 1 and up are at `amps`.
fn of_harmonics(amps: &[f32]) -> Sound {
    let harmonics = Harmonics::new(amps.to_vec(), vec![0.0; amps.len()]).expect("valid");
    sound(harmonics)
}

/// `sound` with its Amp `amp`.
fn shaped(mut sound: Sound, amp: Envelope) -> Sound {
    sound.amp = amp;
    sound
}

/// A sound morphing from `from` to `to` over a second.
fn morphing(from: Curve, to: Curve) -> Sound {
    let mut sound = sound(from);
    sound.push_wave(to).expect("room for a keyframe");
    sound.morph = envelope(&[(0.0, 0.0), (1.0, 1.0)], None);
    sound
}

/// A saw through a Low-pass tone filter at `cutoff_hz`, with `resonance` and, if any,
/// the filter envelope switching on starts with, at `depth` octaves.
fn filtered(cutoff_hz: f32, resonance: f32, depth: Option<f32>) -> Instrument {
    let mut inst = Instrument::new("Filtered saw", sound(Curve::saw()));
    inst.filter = Some(ToneFilter {
        mode: FilterMode::LowPass,
        cutoff_hz,
        resonance,
        key_track: 0.5,
        velocity_octaves: 0.0,
        envelope: depth.map(|depth| (envelope(&[(0.0, 1.0), (0.5, 0.0)], None), depth)),
    });
    inst
}

/// A song of one track, Synth, playing `inst`'s `notes` at [`BPM`], a bar long.
fn synth(inst: Instrument, notes: &[(u8, u32)]) -> Project {
    let mut song = Project::default();
    let track = song.track_mut(0).expect("a song has a track");
    track.name = "Synth".to_owned();
    track.instrument = Arc::new(inst);
    for note in tune(notes) {
        track.add_note(note).expect("the lessons' notes are valid");
    }
    assert!(song.set_tempo(0, BPM) && song.set_length(BAR));
    song
}

/// A lesson's song: the Synth track playing `sound`, named `name`, with no notes; the
/// learner plays it from Sound's keys.
fn start(name: &str, sound: Sound) -> Project {
    synth(Instrument::new(name, sound), &[])
}

/// A Listen example: `sound`, named `name`, playing [`PHRASE`].
fn phrase(name: &str, sound: Sound) -> Project {
    synth(Instrument::new(name, sound), &PHRASE)
}

/// A Listen example: `sound`, named `name`, holding C4 for a bar.
fn held(name: &str, sound: Sound) -> Project {
    synth(Instrument::new(name, sound), &[(C4, W)])
}

// ---------------------------------------------------------------------------------------
// What the checks share

/// Done once a key is played, from Sound's keys or the computer keyboard.
fn heard(now: &Seen, base: &Seen) -> Said {
    if now.played() > base.played() {
        return Ok(());
    }
    Err(
        "Play a few keys: A, S and D on your computer keyboard, or the keys along Sound's \
         bottom edge."
            .into(),
    )
}

/// A do step in the Sound tab, pointing at `spot`, whose keys play meanwhile so the
/// learner hears each change.
fn sound_step(
    heading: &'static str,
    text: String,
    spot: Spot,
    check: fn(&Seen, &Seen) -> Said,
) -> Step {
    Step {
        heading,
        text,
        kind: Kind::Do {
            target: Some(Target::Spot(spot)),
            tab: Some(Tab::Sound),
            check,
            done: None,
            open: &[Target::Spot(Spot::SoundKeys)],
        },
    }
}

/// A step to play the sound from Sound's keys, while `spot` stays spotlit.
fn hear_step(heading: &'static str, text: &str, spot: Spot) -> Step {
    sound_step(heading, text.to_owned(), spot, heard)
}

/// A do step pointing at `spot` in `tab`.
fn step_at(
    heading: &'static str,
    text: &str,
    spot: Spot,
    tab: Tab,
    check: fn(&Seen, &Seen) -> Said,
) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Do {
            target: Some(Target::Spot(spot)),
            tab: Some(tab),
            check,
            done: None,
            open: &[],
        },
    }
}

/// A checklist's do step, with no spotlight: every control works.
fn checklist(heading: &'static str, text: &str, check: fn(&Seen, &Seen) -> Said) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Do {
            target: None,
            tab: None,
            check,
            done: None,
            open: &[],
        },
    }
}

/// The level an Amp's peak is loud at.
const LOUD: f32 = 0.8;

/// The Amp peaks loud, within 0.05 s, and stays silent from `by` seconds on with the key
/// held.
fn dies_away(amp: &Envelope, by: f32) -> Said {
    let top = checks::peak(amp);
    checks::over("Amp's peak", top.y, LOUD, 0.0, LEVEL)?;
    checks::under("Amp's peak", top.x, 0.05, 0.0, SECONDS)?;
    let after = checks::highest_from(amp, by);
    checks::under(&format!("Amp after {by} s"), after, 0.01, 0.0, LEVEL)
}

fn recap(text: &str) -> Step {
    Step {
        heading: "What you learnt",
        text: text.to_owned(),
        kind: Kind::Recap,
    }
}

fn explain(heading: &'static str, text: &str, examples: Vec<Example>) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Explain { examples },
    }
}

// ---------------------------------------------------------------------------------------
// 23, What makes a sound

/// Classic synth's instruments, as the Library gives them.
static CLASSIC: LazyLock<Vec<Instrument>> = LazyLock::new(|| library::classic_synth().collect());

/// The Synth track plays Classic synth's `name`, used from the Library: that preset
/// itself, not a sound of the same name.
fn uses(now: &Seen, name: &str) -> Said {
    let inst = now.instrument().expect("a track is selected");
    if inst.name == name {
        if CLASSIC.iter().any(|preset| preset == inst) {
            return Ok(());
        }
        return Err(format!(
            "The Synth track plays another {name}, not Classic synth's. Click {name} under \
             Classic synth in the Library, then click Use."
        )
        .into());
    }
    Err(format!(
        "The Synth track plays {}. Click {name} under Classic synth in the Library, then \
         click Use.",
        inst.name
    )
    .into())
}

/// A step using Classic synth's `name` from the Library.
fn use_step(heading: &'static str, name: &str, check: fn(&Seen, &Seen) -> Said) -> Step {
    Step {
        heading,
        text: format!(
            "In the Library, scroll down to Classic synth and click {name} to hear it. Then \
             click Use: the Synth track plays it."
        ),
        kind: Kind::Do {
            target: Some(Target::Spot(Spot::Library)),
            tab: Some(Tab::Library),
            check,
            done: None,
            open: &[],
        },
    }
}

fn what_makes_a_sound() -> Lesson {
    let square = || phrase("Square", sound(Curve::square()));
    let sine = || phrase("Sine", plain());
    Lesson {
        chapter: CHAPTER,
        name: "What makes a sound",
        about: "Hear a sound's wave, its loudness over time and its pitch",
        song: || start("Sine", plain()),
        slug: "what-makes-a-sound",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Three parts",
                "Every sound has three parts you can change. Its wave is the shape it \
                 repeats, hundreds of times a second: a round wave sounds soft, one with \
                 corners bright. Its loudness can change over time: a note can fade at \
                 once, or swell in slowly. And its pitch is how high or low it plays.",
                vec![
                    Example {
                        mixed: false,
                        label: "a round wave",
                        song: sine,
                    },
                    Example {
                        mixed: false,
                        label: "a wave with corners",
                        song: square,
                    },
                    Example {
                        mixed: false,
                        label: "a quick fade",
                        song: || {
                            let fade = envelope(&[(0.0, 0.0), (0.005, 1.0), (0.3, 0.0)], None);
                            phrase("Fading sine", shaped(plain(), fade))
                        },
                    },
                    Example {
                        mixed: false,
                        label: "a slow swell",
                        song: || {
                            let swell = envelope(
                                &[(0.0, 0.0), (1.5, 1.0), (1.6, 0.0)],
                                Some(Sustain::Point(1)),
                            );
                            held("Swelling sine", shaped(plain(), swell))
                        },
                    },
                ],
            ),
            Step {
                heading: "Which wave has corners?",
                text: "Both play the same notes. Which one's wave has corners?".to_owned(),
                kind: Kind::Question {
                    examples: vec![
                        Example {
                            mixed: false,
                            label: "first",
                            song: square,
                        },
                        Example {
                            mixed: false,
                            label: "second",
                            song: sine,
                        },
                    ],
                    answers: vec![
                        Answer {
                            text: "The first",
                            right: true,
                            why: "It's a square wave: it jumps from top to bottom and back, \
                                  which sounds bright and buzzy. The second is a sine, round \
                                  and soft.",
                        },
                        Answer {
                            text: "The second",
                            right: false,
                            why: "Listen again: the second sounds soft and pure, a round \
                                  wave. The first is brighter and buzzier.",
                        },
                    ],
                },
            },
            use_step("Try the Organ", "Organ", |now, _| uses(now, "Organ")),
            hear_step(
                "The Organ's wave",
                "Sound shows the Organ's wave: round, with small bumps on it. Each bump adds \
                 a little brightness. Play a few keys to hear it: A, S and D on your \
                 computer keyboard, or the keys along Sound's bottom edge.",
                Spot::Wave,
            ),
            use_step("Try the Bowed string", "Bowed string", |now, _| {
                uses(now, "Bowed string")
            }),
            hear_step(
                "The Bowed string's wave",
                "This wave slopes from the top all the way to the bottom, then jumps back \
                 up: a ramp, often called a saw. Its long slope and its jump make it \
                 brighter than the Organ. Play a few keys to hear it.",
                Spot::Wave,
            ),
            use_step("Try the Chip square", "Chip square", |now, _| {
                uses(now, "Chip square")
            }),
            hear_step(
                "The Chip square's wave",
                "A square: it stays at the top for half the wave, then jumps to the bottom. \
                 Its sharp corners make it the buzziest of the three. Play a few keys to \
                 hear it.",
                Spot::Wave,
            ),
            recap(
                "A sound has a wave, a loudness that changes over time, and a pitch. The \
                 wave's shape sets its tone: round waves sound soft, waves with slopes and \
                 corners bright. The Library's sounds each have their own, and the Sound tab \
                 shows them.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 24, Draw a wave

/// The points the plain sound's sine has.
fn sine_points() -> usize {
    Curve::sine().points().len()
}

/// Keyframe 1 has a point more than the sine.
fn added_a_point(now: &Seen) -> Said {
    checks::points(checks::curve(now, 0)?, sine_points() + 1)
}

/// Keyframe 1 has a point more than the sine, and its shape is the sine's no more.
fn sharpened(now: &Seen) -> Said {
    added_a_point(now)?;
    let curve = checks::curve(now, 0)?;
    let sine = Wave::Curve(Curve::sine());
    if checks::differ(&Wave::Curve(curve.clone()), &sine, 0.25) {
        return Ok(());
    }
    Err("Your wave is still close to the sine. Drag a point further up or down.".into())
}

fn draw_a_wave() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Draw a wave",
        about: "Draw a wave's points, from soft and round to bright and sharp",
        song: || start("Sine", plain()),
        slug: "draw-a-wave",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "One cycle",
                "The wave editor in the Sound tab shows one cycle of a wave, from left to \
                 right. A note plays it over and over, 262 times a second for C4. The \
                 smoothest wave, the sine, sounds softest. Slopes and corners make a wave \
                 brighter.",
                vec![
                    Example {
                        mixed: false,
                        label: "sine",
                        song: || phrase("Sine", plain()),
                    },
                    Example {
                        mixed: false,
                        label: "triangle",
                        song: || phrase("Triangle", sound(Curve::triangle())),
                    },
                    Example {
                        mixed: false,
                        label: "saw",
                        song: || phrase("Saw", sound(Curve::saw())),
                    },
                    Example {
                        mixed: false,
                        label: "square",
                        song: || phrase("Square", sound(Curve::square())),
                    },
                ],
            ),
            sound_step(
                "Add a point",
                "This sound's wave is a sine, drawn with 5 points. Double-click on the wave, \
                 between two points, to add one."
                    .to_owned(),
                Spot::Wave,
                |now, _| added_a_point(now),
            ),
            sound_step(
                "Sharpen it",
                "Drag the points up and down to give the wave corners: pull the new one up \
                 to the top, or a peak down. Play a few keys as you go to hear it get \
                 brighter."
                    .to_owned(),
                Spot::Wave,
                |now, _| sharpened(now),
            ),
            hear_step(
                "Hear your wave",
                "Play a few keys to hear your wave: A, S and D on your computer keyboard, or \
                 the keys along Sound's bottom edge.",
                Spot::Wave,
            ),
            recap(
                "A wave is one cycle of a shape, played over and over. You draw it in the \
                 wave editor: double-click to add a point, drag a point to move it. Round \
                 waves sound soft, and slopes and corners make them brighter.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 25, Harmonics

/// Harmonics 1, 3, 5 and 7 sound, and 2, 4 and 6 don't.
fn odd_harmonics(now: &Seen) -> Said {
    checks::sounding(
        checks::harmonics(now, 0)?,
        &[1, 3, 5, 7],
        &[2, 4, 6],
        FLOOR_DB,
    )
}

fn harmonics() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Harmonics",
        about: "Build a hollow sound from odd harmonics",
        song: || start("Sine", plain()),
        slug: "harmonics",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Waves made of sines",
                "Every wave can be built from sines, its harmonics. Harmonic 1 plays the \
                 note. Harmonic 2 is twice as fast, an octave higher; harmonic 3 three times \
                 as fast, and so on. The more harmonics a sound has, and the higher they go, \
                 the brighter it is.",
                vec![
                    Example {
                        mixed: false,
                        label: "harmonic 1 alone",
                        song: || phrase("Harmonic 1", of_harmonics(&[1.0])),
                    },
                    Example {
                        mixed: false,
                        label: "harmonics 1 to 8",
                        song: || {
                            let amps: Vec<f32> = (1..=8).map(|n| 1.0 / n as f32).collect();
                            phrase("Harmonics 1 to 8", of_harmonics(&amps))
                        },
                    },
                    Example {
                        mixed: false,
                        label: "odd harmonics",
                        song: || {
                            let odd = [1.0, 0.0, 1.0 / 3.0, 0.0, 0.2, 0.0, 1.0 / 7.0];
                            phrase("Odd harmonics", of_harmonics(&odd))
                        },
                    },
                ],
            ),
            Step {
                heading: "Switch to Harmonics",
                text: format!(
                    "Click {} above the wave. The sine becomes a row of bars, one for each \
                     harmonic: it has only harmonic 1.",
                    Action::ConvertToHarmonics.label()
                ),
                kind: Kind::Do {
                    target: Some(Target::Action(Action::ConvertToHarmonics)),
                    tab: Some(Tab::Sound),
                    check: |now, _| checks::harmonics(now, 0).map(|_| ()),
                    done: None,
                    open: &[Target::Spot(Spot::SoundKeys)],
                },
            },
            sound_step(
                "Odd harmonics only",
                format!(
                    "Drag the bars of harmonics 3, 5 and 7 up, leaving 2, 4 and 6 at the \
                     bottom. Each bar's number is under it. To make the bars wider, hold {} \
                     and turn the mouse wheel up over the first bar. Play a few keys as you \
                     go: the sound turns hollow, like a clarinet.",
                    zoom_key()
                ),
                Spot::Harmonics,
                |now, _| odd_harmonics(now),
            ),
            hear_step(
                "Hear it",
                "Play a few keys to hear your hollow sound, then press Next.",
                Spot::Harmonics,
            ),
            recap(
                "A wave is made of harmonics: sines at whole numbers of times the note's \
                 speed. Harmonics shows them as bars, from harmonic 1, the note itself. \
                 Odd harmonics alone, 1, 3, 5 and 7, sound hollow.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 26, Loud and soft over time

/// The Amp, its key held, peaks loud after 0.3 s.
fn swells(now: &Seen) -> Said {
    let top = checks::peak(&checks::sound(now).amp);
    checks::over("Amp's peak", top.x, 0.3, 0.0, SECONDS)?;
    checks::over("Amp's peak", top.y, LOUD, 0.0, LEVEL)
}

/// The Amp peaks loud, within 0.05 s, and stays silent from 1 s on with the key held.
fn plucks(now: &Seen) -> Said {
    dies_away(&checks::sound(now).amp, 1.0)
}

fn loud_and_soft_over_time() -> Lesson {
    let pad = || {
        let swell = envelope(
            &[(0.0, 0.0), (0.8, 1.0), (1.0, 1.0), (1.6, 0.0)],
            Some(Sustain::Point(2)),
        );
        held("Pad", shaped(plain(), swell))
    };
    let pluck = || {
        let fade = envelope(&[(0.0, 0.0), (0.005, 1.0), (0.6, 0.0)], None);
        phrase("Pluck", shaped(plain(), fade))
    };
    Lesson {
        chapter: CHAPTER,
        name: "Loud and soft over time",
        about: "Shape the Amp envelope into a pad that swells in and a pluck that dies away",
        song: || start("Sine", plain()),
        slug: "loud-and-soft-over-time",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "The Amp envelope",
                "How loud a note is over time is its envelope. In the Sound tab, Amp under \
                 Envelopes draws it, from the moment you press a key, left to right. The \
                 point on the dashed line marked Sustain is where the note holds while you \
                 keep the key down; the rest plays once you let go. A pad swells in slowly; \
                 a pluck starts loud and dies away.",
                vec![
                    Example {
                        mixed: false,
                        label: "a pad",
                        song: pad,
                    },
                    Example {
                        mixed: false,
                        label: "a pluck",
                        song: pluck,
                    },
                ],
            ),
            sound_step(
                "A pad",
                "This sound is flat: full level at once, held while the key is down. Drag \
                 the Amp's top point at the start, near 0 s, to the right, past 0.3 s: the \
                 note now takes that long to swell in. Hold a key down to hear it."
                    .to_owned(),
                Spot::AmpEnvelope,
                |now, _| swells(now),
            ),
            sound_step(
                "A pluck",
                "Now a pluck. Drag that point back to the left, to the start, so the note \
                 begins loud. Then drag the Sustain point, at 1 s, down to the bottom: held, \
                 the note dies away over that second."
                    .to_owned(),
                Spot::AmpEnvelope,
                |now, _| plucks(now),
            ),
            hear_step(
                "Hear it",
                "Hold a key down, and hear the note die away while you hold it.",
                Spot::AmpEnvelope,
            ),
            recap(
                "The Amp envelope is a note's loudness over time: up as you press the key, \
                 holding at its sustain point while you keep it down, then down once you let \
                 go. A slow rise makes a pad, a quick fall a pluck.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 27, A sound that changes

/// Keyframe 2 is brighter than keyframe 1, by a quarter or more of its
/// [`checks::brightness`].
fn two_keyframes(now: &Seen) -> Said {
    let first = &checks::sound(now).waves()[0];
    let second = checks::keyframe(now, 1)?;
    if !checks::differ(first, second, 0.1) {
        return Err(
            "Keyframe 2 is the same as keyframe 1. Right-click its tile and pick Saw.".into(),
        );
    }
    if checks::brightness(second) < 1.25 * checks::brightness(first) {
        return Err(
            "Keyframe 2 isn't brighter than keyframe 1. Right-click keyframe 1's \
                    tile and pick Sine, then keyframe 2's and pick Saw."
                .into(),
        );
    }
    Ok(())
}

/// Two keyframes that differ, and the Morph envelope, its key held, starting at the first
/// and reaching the second within 1 s, as the card says.
fn morphs(now: &Seen) -> Said {
    two_keyframes(now)?;
    let sound = checks::sound(now);
    let morph = &sound.morph;
    // Morph runs from 0 at keyframe 1 to 1 at the last; keyframe 2 is a step along.
    let second = 1.0 / (sound.waves().len() - 1) as f32;
    if checks::value_at(morph, 0.0) > 0.01 {
        return Err(
            "The Morph envelope doesn't start at keyframe 1. Drag its first point, on the \
             left, down to the bottom."
                .into(),
        );
    }
    if checks::peak(morph).y < second - 0.01 {
        return Err(
            "The Morph envelope doesn't reach keyframe 2. Drag its last point up to the line \
             marked 2."
                .into(),
        );
    }
    // By 1 s as the readout shows it, in hundredths.
    if checks::highest_until(morph, 1.005) < second - 0.01 {
        return Err(
            "The Morph envelope reaches keyframe 2 only after 1 s. Drag its last point left, \
             to 1 s."
                .into(),
        );
    }
    Ok(())
}

fn a_sound_that_changes() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "A sound that changes",
        about: "Morph from one keyframe to a brighter one over each note",
        song: || start("Sine", plain()),
        slug: "a-sound-that-changes",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Keyframes and Morph",
                "A sound can hold several waves, its keyframes. The Morph envelope, under \
                 them, moves from one to the next over each note: at the bottom it plays \
                 keyframe 1, at the top the last. So a note can start round and turn bright, \
                 or the other way round.",
                vec![
                    Example {
                        mixed: false,
                        label: "round to bright",
                        song: || held("Sine to saw", morphing(Curve::sine(), Curve::saw())),
                    },
                    Example {
                        mixed: false,
                        label: "bright to round",
                        song: || held("Saw to sine", morphing(Curve::saw(), Curve::sine())),
                    },
                ],
            ),
            sound_step(
                "Add a keyframe",
                "Click + beside keyframe 1 to add a second keyframe. It starts as a sine, as \
                 keyframe 1 is."
                    .to_owned(),
                Spot::Keyframes,
                |now, _| checks::keyframe(now, 1).map(|_| ()),
            ),
            sound_step(
                "Make it brighter",
                "Right-click keyframe 2's tile and pick Saw: its wave becomes a ramp, \
                 brighter than the sine."
                    .to_owned(),
                Spot::Keyframes,
                |now, _| two_keyframes(now),
            ),
            sound_step(
                "Draw the Morph",
                "The Morph envelope is flat at keyframe 1, so you hear only that. Drag its \
                 last point, on the right, up to the line marked 2: each note now turns \
                 from the sine to the saw over a second."
                    .to_owned(),
                Spot::Morph,
                |now, _| morphs(now),
            ),
            hear_step(
                "Hear it change",
                "Hold a key down for a second or two, and hear the note turn bright.",
                Spot::Morph,
            ),
            recap(
                "Keyframes are the waves a sound holds, and the Morph envelope moves from one \
                 to the next over each note. With a round keyframe and a bright one, a note \
                 changes its tone as it plays.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 28, Brightness: the tone filter

// Each tolerance is half the last place its knob shows, so a value it shows as the one
// asked for passes: the Cutoff above 1 kHz in tenths of a kHz, Resonance in hundredths,
// Env depth in tenths of an octave.

/// The Tone filter on, Low-pass, its Cutoff at 1.0 kHz or under.
fn low_pass(now: &Seen) -> Said {
    let filter = checks::filter(now)?;
    checks::filter_mode(filter, FilterMode::LowPass)?;
    checks::under("Cutoff", filter.cutoff_hz, 1_000.0, 50.0, HZ)
}

/// [`low_pass`], with Resonance at 0.50 or more.
fn resonant(now: &Seen) -> Said {
    low_pass(now)?;
    let resonance = checks::filter(now)?.resonance;
    checks::over("Resonance", resonance, 0.5, 0.005, HUNDREDTHS)
}

/// [`resonant`], with the filter's Envelope on, 2.0 octaves deep or more, as the card
/// says it opens.
fn opens(now: &Seen) -> Said {
    resonant(now)?;
    let (_, depth) = checks::filter_envelope(checks::filter(now)?)?;
    checks::over("Env depth", depth, 2.0, 0.05, OCTAVES)
}

/// A saw at the plain sound's Amp, bright and buzzy.
fn saw() -> Instrument {
    Instrument::new("Saw", sound(Curve::saw()))
}

fn brightness_the_tone_filter() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Brightness: the tone filter",
        about: "Darken a bright sound with the Low-pass filter, then make it pluck",
        song: || synth(saw(), &[]),
        slug: "brightness-the-tone-filter",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "The tone filter",
                "A filter takes part of a sound away. The Low-pass filter keeps the lows and \
                 takes off the highs above its Cutoff, so a lower Cutoff sounds darker. \
                 Resonance makes the filter ring at its Cutoff.",
                vec![
                    Example {
                        mixed: false,
                        label: "a saw, no filter",
                        song: || synth(saw(), &PHRASE),
                    },
                    Example {
                        mixed: false,
                        label: "Cutoff at 500 Hz",
                        song: || synth(filtered(500.0, 0.0, None), &PHRASE),
                    },
                    Example {
                        mixed: false,
                        label: "with Resonance",
                        song: || synth(filtered(500.0, 0.8, None), &PHRASE),
                    },
                ],
            ),
            sound_step(
                "Darker",
                "This sound is a saw, bright and buzzy. Switch on Tone filter, under \
                 Instrument: its Type is Low-pass. Then drag the Cutoff knob down, to \
                 1.0 kHz or under, as you play a few keys."
                    .to_owned(),
                Spot::ToneFilter,
                |now, _| low_pass(now),
            ),
            sound_step(
                "Resonance",
                "Drag the Resonance knob up, to 0.50 or over: the sound rings at the Cutoff."
                    .to_owned(),
                Spot::ToneFilter,
                |now, _| resonant(now),
            ),
            sound_step(
                "Open and close",
                "Switch on the filter's Envelope. With Env depth at 2.0 oct, each note \
                 opens the Cutoff 2 octaves as it starts, then closes it over half a second: \
                 bright, then dark, like a plucked string. Keep Env depth at 2.0 oct or more."
                    .to_owned(),
                Spot::ToneFilter,
                |now, _| opens(now),
            ),
            hear_step(
                "Hear it",
                "Play a few keys, and hear each note open and close.",
                Spot::ToneFilter,
            ),
            recap(
                "The tone filter shapes a sound's brightness. Low-pass keeps what's under the \
                 Cutoff, Resonance makes it ring there, and the filter's Envelope moves the \
                 Cutoff over each note, as a pluck opens and closes.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 29, Pitch on the move

/// The plain sound, its Pitch falling an octave over its first 0.2 s and staying there.
fn falling() -> Sound {
    let mut sound = plain();
    sound.pitch = envelope(&[(0.0, 0.0), (0.2, -12.0)], None);
    sound
}

/// The plain sound played legato, each note gliding to its pitch over `glide` seconds.
fn legato(glide: f32) -> Instrument {
    let mut inst = Instrument::new("Legato sine", plain());
    inst.voice.legato = true;
    inst.voice.glide = glide;
    inst
}

/// In its first 0.2 s, the Pitch falls 12 st or more from where it starts, a key held.
fn falls(now: &Seen) -> Said {
    let pitch = &checks::sound(now).pitch;
    let fall = checks::value_at(pitch, 0.0) - checks::lowest_until(pitch, 0.2);
    // Half the last place of the readout by the pointer, which shows hundredths.
    if fall >= 12.0 - 0.005 {
        return Ok(());
    }
    Err(format!(
        "In its first 0.2 s, the Pitch falls {} st. Draw it down 12 st or more.",
        PLAIN.text(fall.max(0.0))
    )
    .into())
}

/// Legato on, and Glide at 200 ms or more.
fn glides(now: &Seen) -> Said {
    let voice = &now.instrument().expect("a track is selected").voice;
    checks::on("Legato", voice.legato)?;
    checks::over("Glide", voice.glide, 0.2, 0.0005, MS)
}

fn pitch_on_the_move() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Pitch on the move",
        about: "Make a note swoop down an octave, then glide from note to note",
        song: || start("Sine", plain()),
        slug: "pitch-on-the-move",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Pitch over time",
                "A note's pitch can move as it plays. In the Sound tab, Pitch, at the bottom \
                 of Envelopes, draws it in semitones, st: a semitone is one key up or down, \
                 and 12 make an octave. At 0 st a note plays the key you press; drawn down, \
                 it plays lower, so a note can swoop down as it starts.",
                vec![Example {
                    label: "a note falling an octave",
                    song: || held("Falling sine", falling()),
                    mixed: false,
                }],
            ),
            sound_step(
                "Fall an octave",
                "This sound's Pitch is flat at 0 st. Drag its last point, at 1 s, to the left \
                 and down, past the lane's bottom edge, until the readout by the pointer says \
                 0.200 s · -12.00: an octave down by 0.2 s. Hold a key down to hear it swoop."
                    .to_owned(),
                Spot::PitchEnvelope,
                |now, _| falls(now),
            ),
            explain(
                "Legato and Glide",
                "Legato plays one note at a time: a note that starts as the last one ends, or \
                 while you still hold it, carries it on instead of starting afresh. Glide then \
                 slides the pitch from one note to the next, over as long as you set.",
                vec![
                    Example {
                        label: "legato, no Glide",
                        song: || synth(legato(0.0), &PHRASE),
                        mixed: false,
                    },
                    Example {
                        label: "Glide at 200 ms",
                        song: || synth(legato(0.2), &PHRASE),
                        mixed: false,
                    },
                ],
            ),
            sound_step(
                "Slide between notes",
                "Under Instrument, in Voice, switch Legato on. Then drag the Glide knob up, to \
                 200 ms or more."
                    .to_owned(),
                Spot::Voice,
                |now, _| glides(now),
            ),
            hear_step(
                "Hear it slide",
                "Hold A, then press S before you let go of A: the note slides up from C4 to \
                 D4.",
                Spot::Voice,
            ),
            recap(
                "The Pitch envelope moves a note's pitch as it plays, in semitones: 12 make \
                 an octave. Legato carries one note on into the next, and Glide slides from \
                 one pitch to the next.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 30, Noise: air and hats

/// A band letting noise through `mode` at `hz`, at full gain.
fn noise_band(mode: FilterMode, hz: f32) -> NoiseBand {
    let filter = NoiseFilter {
        mode,
        cutoff_hz: hz,
        q: 1.0,
    };
    NoiseBand::new(filter, 1.0)
}

/// Noise alone, with no wave, through `band`, shaped by `amp`.
fn noise(band: NoiseBand, amp: Envelope) -> Sound {
    let mut sound = shaped(plain(), amp);
    sound.tone_gain = 0.0;
    let level = envelope(
        &[(0.0, 1.0), (0.1, 1.0), (0.2, 0.0)],
        Some(Sustain::Point(1)),
    );
    sound.noise = Some(NoiseLayer::new(level, vec![band]).expect("a valid band"));
    sound
}

/// A hi-hat's Amp: loud at once, silent 0.1 s later.
fn tick() -> Envelope {
    envelope(&[(0.0, 0.0), (0.002, 1.0), (0.1, 0.0)], None)
}

/// The highest High-pass band at 6.0 kHz or over, no other band sounding under it, and
/// the noise following the Amp, which the next step shapes.
fn hisses(now: &Seen) -> Said {
    let high = checks::band(now, FilterMode::HighPass)?;
    // Half a tenth of a kHz, the last place the readout shows.
    checks::over(
        "High-pass band",
        high.filter.cutoff_hz,
        6_000.0,
        50.0,
        BAND_HZ,
    )?;
    let noise = checks::noise(now)?;
    let low = (noise.bands().iter()).position(|band| {
        checks::band_sounds(noise, band)
            && (band.filter.mode == FilterMode::LowPass || band.filter.cutoff_hz < 5_950.0)
    });
    if let Some(i) = low {
        return Err(format!(
            "Band {} lets through the noise under 6 kHz. Drag it right, past 6.0 kHz, or \
             right-click it and pick Delete band.",
            i + 1
        )
        .into());
    }
    if checks::noise(now)?.follows_amp {
        return Ok(());
    }
    Err(
        "Follows amp is off, so the Amp won't shape the noise. Switch it on, under the noise \
         bands."
            .into(),
    )
}

/// [`hisses`], and the noise, shaped by the Amp, silent from 0.3 s on with the key held.
fn ticks(now: &Seen) -> Said {
    hisses(now)?;
    dies_away(&checks::sound(now).amp, 0.3)
}

fn noise_air_and_hats() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Noise: air and hats",
        about: "Make a hi-hat from noise, its highs alone, made short",
        song: || {
            let band = noise_band(FilterMode::BandPass, 2_000.0);
            start("Noise", noise(band, flat()))
        },
        slug: "noise-air-and-hats",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Noise",
                "Noise is a hiss, like air rushing: pitches all jumbled at random, with no \
                 note. A sound can hold noise as well as a wave, or noise alone. In the Sound \
                 tab, Noise's bands each let part of it through, the low pitches on the left \
                 and the high on the right. Low noise sounds dark, like wind. The highs alone, \
                 above 6 kHz (6,000 times a second), sound bright and thin, and made short, \
                 they tick like a hi-hat.",
                vec![
                    Example {
                        label: "low noise, around 500 Hz",
                        song: || {
                            let band = noise_band(FilterMode::BandPass, 500.0);
                            held("Low noise", noise(band, flat()))
                        },
                        mixed: false,
                    },
                    Example {
                        label: "high noise, over 8 kHz",
                        song: || {
                            let band = noise_band(FilterMode::HighPass, 8_000.0);
                            held("High noise", noise(band, flat()))
                        },
                        mixed: false,
                    },
                    Example {
                        label: "a hi-hat",
                        song: || {
                            let band = noise_band(FilterMode::HighPass, 8_000.0);
                            synth(
                                Instrument::new("Hi-hat", noise(band, tick())),
                                &[(C4, E); 8],
                            )
                        },
                        mixed: false,
                    },
                ],
            ),
            sound_step(
                "Keep the highs",
                "This sound is noise alone, through one band around 2 kHz. Right-click the \
                 band, the hump in Noise's plot, and pick High-pass: it keeps only the noise \
                 above the band's frequency."
                    .to_owned(),
                Spot::Noise,
                |now, _| checks::band(now, FilterMode::HighPass).map(|_| ()),
            ),
            sound_step(
                "Over 6 kHz",
                "Drag the band's dot to the right, past 6.0 kHz: the readout by the pointer \
                 shows its frequency. Play a few keys as you go: the hiss turns thin and \
                 bright."
                    .to_owned(),
                Spot::Noise,
                |now, _| hisses(now),
            ),
            sound_step(
                "Short",
                "A hi-hat is short. Drag the Amp's Sustain point, at 1 s, down to the bottom \
                 and left, to 0.1 s: the hiss dies away at once, even with a key held."
                    .to_owned(),
                Spot::AmpEnvelope,
                |now, _| ticks(now),
            ),
            hear_step(
                "Hear it tick",
                "Play A, S, D and F quickly, one after another, for a hi-hat's ticking.",
                Spot::AmpEnvelope,
            ),
            recap(
                "Noise is a hiss of pitches at random. Its bands keep part of it: High-pass \
                 keeps what's above its frequency. The highs alone, made short by the Amp, \
                 are a hi-hat.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 31, Bells and metal

/// A sine struck: full level at once, dying away over 3 s, held or not.
fn struck() -> Sound {
    shaped(
        plain(),
        envelope(&[(0.0, 0.0), (0.005, 1.0), (3.0, 0.0)], None),
    )
}

/// [`struck`], with a partial at each of `partials`' ratios at −6 dB, falling 60 dB over
/// its decay in seconds.
fn ringing(partials: &[(f32, f32)]) -> Sound {
    let mut sound = struck();
    let partials = (partials.iter())
        .map(|&(ratio, decay)| Partial {
            ratio,
            gain: 0.5,
            attack: 0.0,
            decay,
            knee: None,
            decay2: None,
            beat: None,
        })
        .collect();
    let partials = Partials::new(default_partials().level, partials).expect("valid partials");
    sound.partials = Some(partials);
    sound
}

/// The partials sounding, over the plot's floor, at ratios 0.1 or more off every whole
/// number, lowest first; none while the partials' level, its key held, stays at the floor.
fn bell_partials(now: &Seen) -> Result<Vec<Partial>, std::borrow::Cow<'static, str>> {
    let floor = 10.0_f32.powf(partials_editor::FLOOR_DB / 20.0);
    let partials = checks::partials(now)?;
    let level = &checks::sound(now)
        .partials
        .as_ref()
        .expect("partials on")
        .level;
    if checks::peak(level).y <= floor {
        return Err(
            "The partials' level is drawn down to nothing. Drag its points up, under the plot."
                .into(),
        );
    }
    let mut bell: Vec<Partial> = (partials.iter())
        .filter(|p| p.gain > floor && checks::off_whole(p.ratio, 0.1))
        .copied()
        .collect();
    bell.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
    Ok(bell)
}

/// Two partials or more sound off the whole numbers.
fn inharmonic(now: &Seen) -> Said {
    match bell_partials(now)?.len() {
        0 => Err(
            "No partial is off the whole numbers. Click the Ratio field, under the plot, and \
             type 2.76."
                .into(),
        ),
        1 => Err(
            "Only one partial is off the whole numbers. Double-click the plot between 5 and \
             6 to add another, then type 5.4 as its Ratio."
                .into(),
        ),
        _ => Ok(()),
    }
}

/// [`inharmonic`], each partial off the whole numbers dying away faster than the one
/// below it, as the field shows its Decay.
fn rings(now: &Seen) -> Said {
    inharmonic(now)?;
    for pair in bell_partials(now)?.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        // Shorter by the field's last place, a thousandth.
        if high.decay < low.decay - 0.0005 {
            continue;
        }
        return Err(format!(
            "The partial at {} decays over {}, no faster than the one at {}, over {}. Click \
             its bar and type a shorter Decay.",
            PARTIAL_RATIO.text(high.ratio),
            PARTIAL_SECONDS.text(high.decay),
            PARTIAL_RATIO.text(low.ratio),
            PARTIAL_SECONDS.text(low.decay)
        )
        .into());
    }
    Ok(())
}

fn bells_and_metal() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Bells and metal",
        about: "Add partials off the whole numbers, each dying away at its own speed",
        song: || start("Struck sine", struck()),
        slug: "bells-and-metal",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Partials",
                "A string's or a pipe's overtones are its harmonics, at whole numbers of \
                 times the note's speed: 2, 3, 4. A bell's and a metal bar's aren't: they sit \
                 at ratios such as 2.76 or 5.4, which makes them clang. In the Sound tab, \
                 Partials adds such overtones: each is a sine at its own ratio to the note, \
                 dying away over its own Decay.",
                vec![
                    Example {
                        label: "at 2 and 3",
                        song: || phrase("Whole ratios", ringing(&[(2.0, 1.5), (3.0, 1.5)])),
                        mixed: false,
                    },
                    Example {
                        label: "a bell, at 2.76 and 5.4",
                        song: || phrase("Bell", ringing(&[(2.76, 2.5), (5.4, 1.0)])),
                        mixed: false,
                    },
                ],
            ),
            sound_step(
                "Switch Partials on",
                "This sound is a sine struck, dying away over 3 s. Switch on Partials: it adds \
                 one partial, a bar at 2, an octave above the note, a whole number."
                    .to_owned(),
                Spot::Partials,
                |now, _| checks::partials(now).map(|_| ()),
            ),
            sound_step(
                "Off the whole numbers",
                "Click the partial's Ratio field, under the plot, and type 2.76. Then \
                 double-click the plot between 5 and 6 to add a second partial, and type 5.4 \
                 as its Ratio. Play a few keys: the note clangs like a bell."
                    .to_owned(),
                Spot::Partials,
                |now, _| inharmonic(now),
            ),
            sound_step(
                "Each its own Decay",
                "A bell's higher partials die away first. Click the bar at 2.76 and type 3 \
                 in its Decay field: it rings for 3 s. Keep the one at 5.4 shorter, at 1 s."
                    .to_owned(),
                Spot::Partials,
                |now, _| rings(now),
            ),
            hear_step(
                "Hear it ring",
                "Play a few keys, and hear the high clang die away before the low ring.",
                Spot::Partials,
            ),
            recap(
                "Partials are overtones at any ratio to the note, each dying away over its \
                 own Decay. At whole numbers they sound like harmonics; off them, like a \
                 bell or metal, the higher ones dying away first.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 32, Thick and wide

/// A saw pad, swelling in over 0.3 s: `unison` copies, `detune` cents apart, spread
/// `spread`.
fn pad(unison: u8, detune: f32, spread: f32) -> Instrument {
    let swell = envelope(
        &[(0.0, 0.0), (0.3, 1.0), (1.0, 1.0), (1.5, 0.0)],
        Some(Sustain::Point(2)),
    );
    let mut inst = Instrument::new("Saw pad", shaped(sound(Curve::saw()), swell));
    inst.voice.unison = unison;
    inst.voice.detune_cents = detune;
    inst.voice.spread = spread;
    inst
}

/// Unison at 3.
fn three(now: &Seen) -> Said {
    let voice = &now.instrument().expect("a track is selected").voice;
    checks::near("Unison", f32::from(voice.unison), 3.0, 0.0, COUNT)
}

/// [`three`], Detune at 10 ct or more.
fn thick(now: &Seen) -> Said {
    three(now)?;
    let voice = &now.instrument().expect("a track is selected").voice;
    checks::over("Detune", voice.detune_cents, 10.0, 0.5, CENTS)
}

/// [`thick`], Spread at 50 % or more.
fn wide(now: &Seen) -> Said {
    thick(now)?;
    let voice = &now.instrument().expect("a track is selected").voice;
    checks::over("Spread", voice.spread, 0.5, 0.005, PERCENT)
}

fn thick_and_wide() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Thick and wide",
        about: "Play each note as three copies, detuned and spread, for a wide pad",
        song: || synth(pad(1, 0.0, 0.0), &[]),
        slug: "thick-and-wide",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Unison",
                "Unison plays each note as several copies of its wave at once. Detune tunes \
                 them a little apart, in cents, hundredths of a semitone: they drift in and \
                 out against each other, and the note sounds thick, like many players rather \
                 than one. Spread then sets the copies apart, left and right, so the note \
                 sounds wide.",
                vec![
                    Example {
                        label: "one copy",
                        song: || synth(pad(1, 0.0, 0.0), &[(C4, W)]),
                        mixed: false,
                    },
                    Example {
                        label: "three, detuned",
                        song: || synth(pad(3, 15.0, 0.0), &[(C4, W)]),
                        mixed: false,
                    },
                    Example {
                        label: "three, detuned and spread",
                        song: || synth(pad(3, 15.0, 1.0), &[(C4, W)]),
                        mixed: false,
                    },
                ],
            ),
            sound_step(
                "Three copies",
                "This sound is a saw pad. Under Instrument, in Voice, click 3 beside Unison: \
                 each note now plays three copies. With Detune at 0 they play as one, so \
                 nothing changes yet."
                    .to_owned(),
                Spot::Voice,
                |now, _| three(now),
            ),
            sound_step(
                "Thick",
                "Drag the Detune knob up, to 10 ct or more, as you hold a key: the note turns \
                 thick and shimmering."
                    .to_owned(),
                Spot::Voice,
                |now, _| thick(now),
            ),
            sound_step(
                "Wide",
                "Drag the Spread knob up, to 50 % or more: the copies move apart, left and \
                 right."
                    .to_owned(),
                Spot::Voice,
                |now, _| wide(now),
            ),
            hear_step(
                "Hear it wide",
                "Hold A, D and G together, best with headphones, and hear the chord fill the \
                 space from left to right.",
                Spot::Voice,
            ),
            recap(
                "Unison plays each note as copies of its wave. Detune tunes them apart, \
                 which makes the note thick; Spread sets them left and right, which makes \
                 it wide.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 33, Keep your sound

/// The name lesson 33's sound starts with.
const KEPT: &str = "Wide pad";

/// Lesson 33's Synth track's instrument.
fn kept<'s>(now: &'s Seen) -> Result<&'s Instrument, std::borrow::Cow<'static, str>> {
    Ok(&*checks::track(now, "Synth")?.instrument)
}

/// The Synth track's sound has a name of its own.
fn named(now: &Seen) -> Said {
    let name = kept(now)?.name.trim();
    if !name.is_empty() && name != KEPT {
        return Ok(());
    }
    Err(format!(
        "Your sound is still called {KEPT}. Click its name, at the top of Sound, and type a \
         name of your own."
    )
    .into())
}

/// [`named`], and its Category picked.
fn categorised(now: &Seen) -> Said {
    named(now)?;
    if kept(now)?.category != Category::Mine {
        return Ok(());
    }
    Err(format!(
        "Its Category is {}. Click it, right of the name, and pick the kind of sound it is, \
         such as {}.",
        Category::Mine.name(),
        Category::Synth.name()
    )
    .into())
}

/// The Chords track plays the sound saved last into My instruments, as the Library reads
/// it back, and that is the Synth track's sound as it is now: not one saved before.
fn uses_kept(now: &Seen) -> Said {
    let chords = &*checks::track(now, "Chords")?.instrument;
    let name = &chords.name;
    match now.saved.as_deref() {
        Some(saved) if *saved == *chords && *chords == *kept(now)? => Ok(()),
        Some(saved) if *saved == *chords => Err(format!(
            "The Chords track plays the {name} you saved before, not your sound as it is now. \
             Save it again with Save as…, then click it under My instruments and click Use."
        )
        .into()),
        Some(saved) if saved.name == *name => Err(format!(
            "The Chords track plays another {name}, not the one you saved. Click the {name} \
             saved last under My instruments, then click Use."
        )
        .into()),
        _ => Err(format!(
            "The Chords track plays {name}. Click your sound under My instruments in the \
             Library, then click Use."
        )
        .into()),
    }
}

/// Lesson 33's song: the Synth track's wide pad, which the learner plays from Sound's
/// keys, and C and F on the piano, a bar each, on Chords.
fn kept_song() -> Project {
    let mut inst = pad(3, 15.0, 0.6);
    inst.name = KEPT.to_owned();
    let mut song = synth(inst, &[]);
    let mut chords = start::PIANO.track(Arc::clone(&PIANO));
    chords.name = "Chords".to_owned();
    for (bar, keys) in [(0, [C4, E4, G4]), (1, [C4, F4, A4])] {
        for key in keys {
            let note = Note::new(bar * BAR, BAR, key);
            chords.add_note(note).expect("the lessons' notes are valid");
        }
    }
    song.add_track(chords).expect("room for a second track");
    assert!(song.set_length(2 * BAR));
    song
}

fn keep_your_sound() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Keep your sound",
        about: "Name a sound, save it into My instruments and use it on another track",
        song: kept_song,
        slug: "keep-your-sound",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "My instruments",
                "A sound you make belongs to its track, in this one song. Saved into My \
                 instruments, the Library lists it, for any track of any song. This song's \
                 Synth track plays a wide pad, from the last lesson; its Chords track plays \
                 C and F on the piano. Keep the pad, then let Chords play it.",
                Vec::new(),
            ),
            sound_step(
                "Name it",
                format!(
                    "Click the sound's name, {KEPT}, at the top of Sound, and type a name of \
                     your own. Press Enter when done."
                ),
                Spot::SoundName,
                |now, _| named(now),
            ),
            sound_step(
                "Its Category",
                format!(
                    "Right of the name, its Category says {}. Click it and pick the kind of \
                     sound yours is: {} for this pad.",
                    Category::Mine.name(),
                    Category::Synth.name()
                ),
                Spot::SoundName,
                |now, _| categorised(now),
            ),
            sound_step(
                "Save it",
                "Click Save as…, right of the name. The window that opens is in the folder of \
                 My instruments; keep the name it offers, and click Save."
                    .to_owned(),
                Spot::SoundName,
                |now, base| {
                    categorised(now)?;
                    checks::saved(now, base).map(|_| ())
                },
            ),
            step_at(
                "Pick the Chords track",
                "Click the Chords track's lane in Arrange, the second row, to select it.",
                Spot::Lanes,
                Tab::Arrange,
                |now, _| match now.selected {
                    1 => Ok(()),
                    _ => Err(
                        "Select the Chords track: click its lane in Arrange, the second \
                              row."
                            .into(),
                    ),
                },
            ),
            step_at(
                "Use it",
                "In the Library, scroll down to My instruments, at the bottom, and click your \
                 sound to hear it. Then click Use: the Chords track plays it.",
                Spot::Library,
                Tab::Library,
                |now, _| uses_kept(now),
            ),
            play_step(
                "Hear it",
                format!(
                    "Press {} to hear the chords on your sound.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(uses_kept(now)).and(play(now, base)),
            ),
            recap(
                "Name a sound and pick its Category, then Save as… keeps it in My \
                 instruments. The Library lists it there, for any track of any song.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 34, A sound for your song

/// What of `inst`'s sound differs from the plain sound's, out of its wave, its Amp
/// envelope, its Tone filter and its Voice, in words, and what doesn't.
fn changes(inst: &Instrument) -> (Vec<&'static str>, Vec<&'static str>) {
    let sound = &inst.zones()[0].sound;
    let sine = Wave::Curve(Curve::sine());
    let plain = flat();
    let wave = sound.waves().len() > 1 || checks::differ(&sound.waves()[0], &sine, 0.1);
    // Drawn 5 % or more away anywhere over its first 3 s.
    let drawn = (0..=300).any(|i| {
        let t = i as f32 / 100.0;
        (sound.amp.curve().eval(t) - plain.curve().eval(t)).abs() > 0.05
    });
    // Where the held key waits: from and to, in seconds, past the readout's last place.
    let held = |amp: &Envelope| {
        let x = |i: usize| amp.curve().points()[i].x;
        amp.sustain().map(|sustain| match sustain {
            Sustain::Point(i) => (x(i), x(i)),
            Sustain::Loop(a, b) => (x(a), x(b)),
        })
    };
    let waits = match (held(&sound.amp), held(&plain)) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() > 0.0005 || (a.1 - b.1).abs() > 0.0005,
        (a, b) => a.is_some() != b.is_some(),
    };
    let amp = drawn || waits;
    // Each knob past half its last place; Spread and Detune do nothing at Unison 1.
    let (voice, plain) = (inst.voice, VoiceSettings::default());
    let voice = voice.legato
        || voice.attack >= 0.0005
        || (voice.key_pan - plain.key_pan).abs() >= 0.005
        || (voice.velocity_curve - plain.velocity_curve).abs() >= 0.005
        || voice.variation >= 0.005
        || voice.unison > 1 && voice.detune_cents >= 0.5;
    let parts = [
        (wave, "wave"),
        (amp, "Amp envelope"),
        (inst.filter.is_some(), "Tone filter"),
        (voice, "Voice"),
    ];
    let pick = |want| {
        (parts.iter())
            .filter(|p| p.0 == want)
            .map(|p| p.1)
            .collect()
    };
    (pick(true), pick(false))
}

/// The Synth track's sound can be heard, its waves as playback plays them and its Amp, and
/// differs from the plain sound's in two parts or more.
fn own_sound(now: &Seen) -> Said {
    let inst = &checks::track(now, "Synth")?.instrument;
    let sound = &inst.zones()[0].sound;
    checks::over("Waves level", sound.tone_gain, 0.01, 0.005, PERCENT)?;
    if let Some(level) = &sound.tone_level {
        let top = checks::peak(level).y;
        checks::over("Keyframes level's peak", top, 0.01, 0.0, LEVEL)?;
    }
    // The keyframes the Morph plays sound over the bars' floor, against the peak of 1
    // each bakes to.
    if checks::morphed_peak(sound) <= 10_f32.powf(FLOOR_DB / 20.0) {
        return Err(match sound.waves().len() {
            1 => {
                "The Synth's wave is silent. Draw a wave, or drag a harmonic's bar up, so it \
                  sounds."
            }
            _ => {
                "The keyframes the Morph envelope plays are silent. Draw a wave in them, or \
                  drag a harmonic's bar up, so they sound."
            }
        }
        .into());
    }
    checks::over("Amp's peak", checks::peak(&sound.amp).y, 0.01, 0.0, LEVEL)?;
    let (changed, same) = changes(inst);
    match changed.as_slice() {
        [] => Err(
            "It's the plain sine. Change two of its wave, Amp envelope, Tone filter and Voice."
                .into(),
        ),
        [one] => Err(format!(
            "Only its {one} differs from the plain sine. Change one more: its {}.",
            or_list(&same)
        )
        .into()),
        _ => Ok(()),
    }
}

/// `items` as "a, b or c".
fn or_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// [`own_sound`], and notes on the Synth track sounding in each of bars 1 to 4.
fn four_bars(now: &Seen) -> Said {
    own_sound(now)?;
    let notes = checks::track(now, "Synth")?.notes();
    for bar in 0..4 {
        let (from, to) = (bar * BAR, (bar + 1) * BAR);
        if !notes.iter().any(|n| n.start < to && n.start + n.len > from) {
            return Err(format!(
                "Nothing plays on the Synth track in bar {} yet. Write notes there in the \
                 Piano roll.",
                bar + 1
            )
            .into());
        }
    }
    Ok(())
}

/// [`four_bars`], and four hits or more on the Drums track.
fn with_drums(now: &Seen) -> Said {
    four_bars(now)?;
    let hits = checks::track(now, "Drums")?.notes().len();
    if hits >= 4 {
        return Ok(());
    }
    Err(
        format!("The Drums track has {hits} of 4 hits. Select it, and add hits in the Drum grid.")
            .into(),
    )
}

/// Loop is on.
fn looping(now: &Seen) -> Said {
    if now.project.loop_range().is_some() {
        return Ok(());
    }
    Err(format!(
        "Press {} or click {} beside Play.",
        keys(Action::Loop),
        Action::Loop.label()
    )
    .into())
}

fn a_sound_for_your_song() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "A sound for your song",
        about: "Make a lead, a pad or a bass of your own, and play it in a loop with drums",
        song: || {
            let mut song = synth(Instrument::new("Sine", plain()), &[]);
            song.add_track(start::DRUMS.track(Arc::clone(&KIT)))
                .expect("room for the drums");
            assert!(song.set_length(4 * BAR));
            song
        },
        slug: "a-sound-for-your-song",
        page: None,
        view: View {
            top: 72.5,
            bars: 4,
            note_len: PPQ,
            chord_helper: false,
        },
        steps: vec![
            explain(
                "Your own sound",
                "Time to make a sound of your own and play it in a song: a lead for a tune, \
                 a pad for long chords, or a bass. This lesson starts a new song of four \
                 bars, with two tracks: Synth, playing the plain sine, and Drums, empty. If \
                 the song you had open has changes, you're asked to save it first. The \
                 checklist: your own sound, notes in all four bars, drums, and the loop on.",
                Vec::new(),
            ),
            // Its card, in the window's corner, keeps short, clear of the Tone filter's
            // switch at the default window.
            checklist(
                "1. Your own sound",
                "In the Sound tab, change two or more of the Synth track's wave, Amp \
                 envelope, Tone filter and Voice.",
                |now, _| own_sound(now),
            ),
            checklist(
                "2. Four bars",
                "Write notes on the Synth track in each of the four bars, in the Piano roll: \
                 a tune for a lead, long chords for a pad, or a low line for a bass.",
                |now, _| four_bars(now),
            ),
            checklist(
                "3. Drums",
                "Select the Drums track, and add four hits or more in the Drum grid: kicks, \
                 snares or hi-hats.",
                |now, _| with_drums(now),
            ),
            Step {
                heading: "4. Loop it",
                text: format!(
                    "Press {} or click {} beside Play: your four bars will play over and \
                     over.",
                    keys(Action::Loop),
                    Action::Loop.label()
                ),
                kind: Kind::Do {
                    target: Some(Target::Action(Action::Loop)),
                    tab: None,
                    check: |now, _| redone(with_drums(now)).and(looping(now)),
                    done: None,
                    open: &[],
                },
            },
            play_step(
                "Play your loop",
                format!(
                    "Press {} to hear your sound in your loop. Press it again to stop.",
                    keys(Action::PlayStop)
                ),
                |now, base| {
                    redone(with_drums(now))
                        .and(looping(now))
                        .and(play(now, base))
                },
            ),
            recap(&format!(
                "You've made a sound of your own and played it in a song. That's all of \
                 Making sounds: waves, envelopes, the tone filter, noise, partials and unison. \
                 Press {} to save the song, and Save as… in Sound keeps your sound in My \
                 instruments.",
                keys(Action::Save)
            )),
        ],
    }
}

#[cfg(test)]
mod tests {
    use synth_core::engine::{Command, key_freq};
    use synth_core::instrument::InstrumentBaker;
    use synth_core::offline::Offline;

    use super::*;

    const RATE: f32 = 48_000.0;

    /// The left channel of `inst` playing C4 at full velocity, before the master, for
    /// `seconds`, the key let go after `held` seconds.
    fn note(inst: &Instrument, held: f32, seconds: f32) -> Vec<f32> {
        left(&keys_played(inst, &[(C4, 0.0, held)], seconds))
    }

    /// Both channels of `inst`, before the master, interleaved, for `seconds`, as `keys`
    /// play at full velocity: each a key, and when it goes down and is let go, in seconds.
    fn keys_played(inst: &Instrument, keys: &[(u8, f32, f32)], seconds: f32) -> Vec<f32> {
        let mut offline = Offline::new(RATE);
        offline.leave_out_master();
        let baked = Arc::new(InstrumentBaker::new().bake(inst));
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: baked,
        });
        let frame = |s: f32| (s * RATE) as usize;
        // Each key let go before the next goes down at the same moment, as a song's notes.
        let mut events: Vec<(usize, bool, u8)> = (keys.iter())
            .flat_map(|&(key, on, off)| [(frame(on), true, key), (frame(off), false, key)])
            .collect();
        events.sort_by_key(|&(at, down, _)| (at, down));
        let (mut out, mut at) = (Vec::new(), 0);
        for (when, down, key) in events {
            out.extend(offline.render(when - at));
            at = when;
            offline.send(match down {
                true => Command::NoteOn {
                    slot: 0,
                    key,
                    vel: 1.0,
                },
                false => Command::NoteOff { key },
            });
        }
        out.extend(offline.render(frame(seconds) - at));
        out
    }

    /// The left channel of `frames`.
    fn left(frames: &[f32]) -> Vec<f32> {
        frames.iter().step_by(2).copied().collect()
    }

    /// The right channel of `frames`.
    fn right(frames: &[f32]) -> Vec<f32> {
        frames.iter().skip(1).step_by(2).copied().collect()
    }

    /// The pitch of `samples`, a sine, in Hz: how often it crosses zero going up.
    fn pitch(samples: &[f32]) -> f32 {
        let ups: Vec<f32> = (1..samples.len())
            .filter(|&i| samples[i - 1] < 0.0 && samples[i] >= 0.0)
            .map(|i| i as f32 - samples[i] / (samples[i] - samples[i - 1]))
            .collect();
        let (first, last) = (ups[0], ups[ups.len() - 1]);
        (ups.len() - 1) as f32 * RATE / (last - first)
    }

    /// The instrument of the Listen example `label` in lesson `name`.
    fn example(name: &str, label: &str) -> Instrument {
        let lessons = lessons();
        let lesson = lessons.iter().find(|l| l.name == name).unwrap();
        let example = (lesson.steps.iter())
            .find_map(|step| match &step.kind {
                Kind::Explain { examples } => examples.iter().find(|e| e.label == label),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name} has {label}"));
        inst(&(example.song)())
    }

    /// The first track's instrument of `song`.
    fn inst(song: &Project) -> Instrument {
        (*song.tracks()[0].instrument).clone()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    /// `samples` from `from` to `to` seconds.
    fn span(samples: &[f32], from: f32, to: f32) -> &[f32] {
        &samples[(from * RATE) as usize..(to * RATE) as usize]
    }

    /// How bright `samples` sound: the level of their slope against their own, which
    /// grows with the harmonics' number and height.
    fn brightness(samples: &[f32]) -> f32 {
        let slope: Vec<f32> = samples.windows(2).map(|w| w[1] - w[0]).collect();
        rms(&slope) / rms(samples)
    }

    /// The brightness of `inst` held, over 0.2 to 0.4 s.
    fn held_brightness(inst: &Instrument) -> f32 {
        brightness(span(&note(inst, 0.5, 0.5), 0.2, 0.4))
    }

    #[test]
    fn the_lessons_words_about_sound_hold_for_their_sounds() {
        let lessons = lessons();
        let lesson = |name: &str| lessons.iter().find(|l| l.name == name).unwrap();
        // The plain sound: full level 5 ms in, held, silent 0.1 s after it is let go.
        let sine_wave = Instrument::new("Sine", plain());
        let out = note(&sine_wave, 1.5, 1.7);
        assert!((rms(span(&out, 0.01, 0.5)) - rms(span(&out, 1.0, 1.5))).abs() < 1e-3);
        assert!(rms(span(&out, 1.61, 1.7)) < 1e-4);

        // 23: the square, with corners, is brighter than the sine; the fade is silent by
        // 0.3 s, and the swell louder at 1.4 s than at 0.2 s.
        let sine = held_brightness(&sine_wave);
        let square = held_brightness(&Instrument::new("Square", sound(Curve::square())));
        assert!(square > 3.0 * sine, "{square} against {sine}");
        // The Library's Organ, Bowed string and Chip square, each brighter than the last.
        let classic = |name: &str| {
            let inst = crate::library::built_in(name, Category::Synth);
            held_brightness(&inst)
        };
        let (organ, bowed, chip) = (
            classic("Organ"),
            classic("Bowed string"),
            classic("Chip square"),
        );
        assert!(organ < bowed && bowed < chip, "{organ}, {bowed}, {chip}");
        let fade = envelope(&[(0.0, 0.0), (0.005, 1.0), (0.3, 0.0)], None);
        let out = note(&Instrument::new("Fade", shaped(plain(), fade)), 1.0, 1.0);
        assert!(rms(span(&out, 0.3, 0.5)) < 1e-4);
        let swell = inst(&held(
            "",
            shaped(
                plain(),
                envelope(
                    &[(0.0, 0.0), (1.5, 1.0), (1.6, 0.0)],
                    Some(Sustain::Point(1)),
                ),
            ),
        ));
        let out = note(&swell, 2.0, 2.0);
        assert!(rms(span(&out, 1.3, 1.5)) > 4.0 * rms(span(&out, 0.1, 0.3)));

        // 24: C4 repeats 262 times a second, and the sine is the softest of the four, the
        // saw and the square, with a jump, the brightest.
        assert_eq!(key_freq(C4).round(), 262.0);
        let shape = |curve| held_brightness(&Instrument::new("", sound(curve)));
        let (triangle, saw) = (shape(Curve::triangle()), shape(Curve::saw()));
        assert!(sine < triangle && triangle < saw && triangle < square);
        assert_eq!(
            Curve::sine().points().len(),
            5,
            "the words count its points"
        );

        // 25: more harmonics are brighter, and the odd ones alone than harmonic 1.
        let harmonics = |amps: &[f32]| held_brightness(&Instrument::new("", of_harmonics(amps)));
        let one = harmonics(&[1.0]);
        let eight = harmonics(&(1..=8).map(|n| 1.0 / n as f32).collect::<Vec<_>>());
        let odd = harmonics(&[1.0, 0.0, 1.0 / 3.0, 0.0, 0.2, 0.0, 1.0 / 7.0]);
        assert!(one < odd && one < eight, "{one}, {odd}, {eight}");

        // 26: the pad is quiet at first and full by 0.8 s; the pluck silent by 0.6 s.
        let explained = |name: &str, label: &str| {
            let step = &lesson(name).steps[0];
            let Kind::Explain { examples } = &step.kind else {
                panic!("{name} opens with an explanation");
            };
            inst(&(examples.iter().find(|e| e.label == label).unwrap().song)())
        };
        let out = note(&explained("Loud and soft over time", "a pad"), 1.5, 1.5);
        assert!(rms(span(&out, 0.8, 1.0)) > 4.0 * rms(span(&out, 0.0, 0.2)));
        let out = note(&explained("Loud and soft over time", "a pluck"), 1.0, 1.0);
        assert!(rms(span(&out, 0.6, 0.8)) < 1e-4);

        // 27: round to bright turns bright, and bright to round the other way.
        let turn = |label| {
            let out = note(&explained("A sound that changes", label), 1.5, 1.5);
            (
                brightness(span(&out, 0.0, 0.1)),
                brightness(span(&out, 1.2, 1.4)),
            )
        };
        let (start, end) = turn("round to bright");
        assert!(end > 3.0 * start, "{start} to {end}");
        let (start, end) = turn("bright to round");
        assert!(start > 3.0 * end, "{start} to {end}");

        // 28: a Cutoff of 500 Hz darkens the saw; the filter's Envelope opens it as each
        // note starts and closes it over half a second.
        let filter = "Brightness: the tone filter";
        let open = held_brightness(&explained(filter, "a saw, no filter"));
        let dark = held_brightness(&explained(filter, "Cutoff at 500 Hz"));
        assert!(dark < open / 2.0, "{dark} against {open}");
        let out = note(&filtered(500.0, 0.6, Some(2.0)), 1.0, 1.0);
        let (first, after) = (
            brightness(span(&out, 0.0, 0.05)),
            brightness(span(&out, 0.6, 0.8)),
        );
        assert!(first > 1.5 * after, "{first} then {after}");
        assert!((after - held_brightness(&filtered(500.0, 0.6, None))).abs() < 0.1 * after);
        // Resonance rings at the Cutoff: near 500 Hz, at C4's harmonic 2, it is louder
        // against the note than without.
        let ring = |label| {
            let out = note(&explained(filter, label), 0.5, 0.5);
            let held = span(&out, 0.2, 0.4);
            level_at(held, 2.0 * key_freq(C4) as f32) / level_at(held, key_freq(C4) as f32)
        };
        let (plain, resonant) = (ring("Cutoff at 500 Hz"), ring("with Resonance"));
        assert!(resonant > 2.0 * plain, "{resonant} against {plain}");
    }

    /// The level of `samples` at `hz`, through a Hann window.
    fn level_at(samples: &[f32], hz: f32) -> f32 {
        use std::f64::consts::TAU;
        let n = samples.len() as f64;
        let step = TAU * f64::from(hz) / f64::from(RATE);
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &s) in samples.iter().enumerate() {
            let i = i as f64;
            let windowed = f64::from(s) * (0.5 - 0.5 * (TAU * i / n).cos());
            re += windowed * (step * i).cos();
            im += windowed * (step * i).sin();
        }
        (f64::hypot(re, im) / n) as f32
    }

    /// What a check sees of a lesson's song playing `inst`.
    fn seen(inst: Instrument) -> Seen<'static> {
        seen_song(synth(inst, &[]), &[])
    }

    /// What a check sees of `song`, its first track selected, `saved` saved so far.
    fn seen_song(song: Project, saved: &[Instrument]) -> Seen<'static> {
        use std::borrow::Cow;

        use crate::tours::Heard;

        Seen {
            project: Cow::Owned(song),
            selected: 0,
            heard: Cow::Owned(Heard::default()),
            plays: 0,
            playing: false,
            range: None,
            exports: 0,
            export_loudness: None,
            last_play: None,
            unsaved: false,
            keyboards: 0,
            saves: saved.len() as u64,
            saved: saved.last().cloned().map(Arc::new),
            sevenths: false,
        }
    }

    /// What a check sees of a lesson's song playing `sound`.
    fn with(sound: Sound) -> Seen<'static> {
        seen(Instrument::new("Sine", sound))
    }

    #[test]
    fn lesson_23_wants_classic_synths_preset_not_a_sound_of_its_name() {
        let organ = crate::library::built_in("Organ", Category::Synth);
        assert_eq!(uses(&seen(organ), "Organ"), Ok(()));
        // A sound of your own in My instruments, named Organ in the Synth category.
        let mut own = Instrument::new("Organ", plain());
        own.category = Category::Synth;
        assert_eq!(
            uses(&seen(own), "Organ").unwrap_err(),
            "The Synth track plays another Organ, not Classic synth's. Click Organ under \
             Classic synth in the Library, then click Use."
        );
    }

    #[test]
    fn a_pad_and_a_pluck_are_read_along_the_path_a_held_key_takes() {
        let amp = |points: &[(f32, f32)], sustain| with(shaped(plain(), envelope(points, sustain)));
        // A higher point after the sustain point plays only once the key is let go: the
        // held note peaks at once.
        let released = amp(
            &[
                (0.0, 0.0),
                (0.005, 0.9),
                (1.0, 0.9),
                (1.05, 1.0),
                (1.15, 0.0),
            ],
            Some(Sustain::Point(2)),
        );
        assert_eq!(
            swells(&released).unwrap_err(),
            "The Amp's peak is at 0 s. Move it later than 0.3 s."
        );
        // Round a loop the peak counts; past the loop's end it doesn't.
        let looped = |points| amp(points, Some(Sustain::Loop(1, 2)));
        let swell = looped(&[(0.0, 0.0), (0.5, 1.0), (0.8, 0.6), (1.0, 0.0)]);
        assert_eq!(swells(&swell), Ok(()));
        let after_loop = looped(&[(0.0, 0.0), (0.1, 0.7), (0.6, 0.5), (0.8, 1.0), (1.0, 0.0)]);
        assert_eq!(
            swells(&after_loop).unwrap_err(),
            "The Amp's peak is at 0.1 s. Move it later than 0.3 s."
        );

        // A loop back at nothing exactly at 1 s, rising again on every pass, is no pluck.
        let rising = envelope(
            &[
                (0.0, 0.0),
                (0.005, 1.0),
                (0.5, 0.0),
                (0.75, 0.8),
                (1.0, 0.0),
                (1.1, 0.0),
            ],
            Some(Sustain::Loop(2, 4)),
        );
        assert!(
            checks::value_at(&rising, 1.0) < 0.01,
            "silent at 1 s itself"
        );
        assert_eq!(
            plucks(&with(shaped(plain(), rising))).unwrap_err(),
            "The Amp after 1 s is at 80 %. Draw it down under 1 %."
        );
        // Nor is a sustain point past 1 s, rising on the way to it.
        let late = amp(
            &[(0.0, 0.0), (0.005, 1.0), (0.9, 0.0), (1.2, 0.4), (1.5, 0.0)],
            Some(Sustain::Point(4)),
        );
        assert_eq!(
            plucks(&late).unwrap_err(),
            "The Amp after 1 s is at 40 %. Draw it down under 1 %."
        );
        // A silent loop is, and so is a pluck with a point after its sustain point.
        let quiet = amp(
            &[(0.0, 0.0), (0.005, 1.0), (0.8, 0.0), (0.9, 0.0), (1.1, 0.0)],
            Some(Sustain::Loop(2, 3)),
        );
        assert_eq!(plucks(&quiet), Ok(()));
        let tail = amp(
            &[
                (0.0, 0.0),
                (0.005, 1.0),
                (1.0, 0.0),
                (1.05, 0.5),
                (1.1, 0.0),
            ],
            Some(Sustain::Point(2)),
        );
        assert_eq!(plucks(&tail), Ok(()));

        // What the clock holds, not what the curve jumps to (`checks::peak`): an Amp
        // silent while held is no pad, whether a release point sits at its sustain point's
        // own time, or its loop ends in a Hold up to full level, which the clock wraps from
        // before reading.
        let with_holds = |points: &[(f32, f32)], hold: usize, sustain| {
            let segs = (0..points.len() - 1)
                .map(|i| {
                    if i == hold {
                        Interp::Hold
                    } else {
                        Interp::Linear
                    }
                })
                .collect();
            let points = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
            let amp = Envelope::new(Curve::new(points, segs).unwrap(), sustain).unwrap();
            with(shaped(plain(), amp))
        };
        let silent = "The Amp's peak is at 0 s. Move it later than 0.3 s.";
        let jump = &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.6, 0.0)];
        let jump = with_holds(jump, usize::MAX, Some(Sustain::Point(1)));
        assert_eq!(swells(&jump).unwrap_err(), silent);
        let hold = &[(0.0, 0.0), (0.5, 0.0), (1.0, 1.0), (1.2, 0.0)];
        let hold = with_holds(hold, 1, Some(Sustain::Loop(1, 2)));
        assert_eq!(swells(&hold).unwrap_err(), silent);
        // And a pluck whose silent loop ends so is still one.
        let pluck = &[
            (0.0, 0.0),
            (0.005, 1.0),
            (0.5, 0.0),
            (0.9, 0.0),
            (1.0, 1.0),
            (1.1, 0.0),
        ];
        let pluck = with_holds(pluck, 3, Some(Sustain::Loop(2, 4)));
        assert_eq!(plucks(&pluck), Ok(()));
    }

    #[test]
    fn keyframe_2_must_be_brighter_than_keyframe_1() {
        assert_eq!(
            two_keyframes(&with(morphing(Curve::saw(), Curve::sine()))).unwrap_err(),
            "Keyframe 2 isn't brighter than keyframe 1. Right-click keyframe 1's tile and \
             pick Sine, then keyframe 2's and pick Saw."
        );
        assert_eq!(
            morphs(&with(morphing(Curve::square(), Curve::sine()))).unwrap_err(),
            "Keyframe 2 isn't brighter than keyframe 1. Right-click keyframe 1's tile and \
             pick Sine, then keyframe 2's and pick Saw."
        );
        assert_eq!(
            two_keyframes(&with(morphing(Curve::saw(), Curve::saw()))).unwrap_err(),
            "Keyframe 2 is the same as keyframe 1. Right-click its tile and pick Saw."
        );
        assert_eq!(
            two_keyframes(&with(morphing(Curve::sine(), Curve::saw()))),
            Ok(())
        );
        assert_eq!(
            two_keyframes(&with(morphing(Curve::sine(), Curve::square()))),
            Ok(())
        );
        // Harmonics, however quiet, play at full level: these are a sine and a saw.
        let quiet = |amps: &[f32]| {
            let amps = amps.iter().map(|a| a * 1e-7).collect::<Vec<_>>();
            Harmonics::new(amps.clone(), vec![0.0; amps.len()]).unwrap()
        };
        let mut sound = of_harmonics(&[1.0]);
        *sound.wave_mut(0).unwrap() = quiet(&[1.0]).into();
        sound
            .push_wave(quiet(&[1.0, 0.5, 1.0 / 3.0, 0.25]))
            .unwrap();
        assert_eq!(two_keyframes(&with(sound)), Ok(()));
    }

    #[test]
    fn a_pad_peaks_loud_not_only_late() {
        let faint = envelope(
            &[(0.0, 0.0), (0.5, 0.05), (1.0, 0.05), (1.1, 0.0)],
            Some(Sustain::Point(2)),
        );
        assert_eq!(
            swells(&with(shaped(plain(), faint))).unwrap_err(),
            "The Amp's peak is at 5 %. Draw it up over 80 %."
        );
    }

    #[test]
    fn the_tone_filter_checks_ask_for_what_the_cards_say_as_the_knobs_show_it() {
        let check = |check: fn(&Seen) -> Said, cutoff, resonance, depth| {
            check(&seen(filtered(cutoff, resonance, depth)))
        };
        assert_eq!(
            check(low_pass, 2_000.0, 0.2, None).unwrap_err(),
            "The Cutoff is at 2.0 kHz. Turn it down under 1.0 kHz."
        );
        // 1.05 kHz shows as 1.0 kHz; a little more as 1.1.
        assert_eq!(check(low_pass, 1_050.0, 0.2, None), Ok(()));
        assert_eq!(
            check(low_pass, 1_060.0, 0.2, None).unwrap_err(),
            "The Cutoff is at 1.1 kHz. Turn it down under 1.0 kHz."
        );
        assert_eq!(
            check(resonant, 800.0, 0.2, None).unwrap_err(),
            "The Resonance is at 0.20. Turn it up over 0.50."
        );
        assert_eq!(check(resonant, 800.0, 0.495, None), Ok(()));
        // The card says the Envelope opens the Cutoff 2 octaves: 1 isn't enough.
        assert_eq!(
            check(opens, 800.0, 0.6, Some(1.0)).unwrap_err(),
            "The Env depth is at 1.0 oct. Turn it up over 2.0 oct."
        );
        assert_eq!(
            check(opens, 800.0, 0.6, Some(1.9)).unwrap_err(),
            "The Env depth is at 1.9 oct. Turn it up over 2.0 oct."
        );
        assert_eq!(check(opens, 800.0, 0.6, Some(1.95)), Ok(()));
    }

    #[test]
    fn the_morph_starts_at_keyframe_1_and_reaches_keyframe_2_within_a_second() {
        let morphed = |points: &[(f32, f32)]| {
            let mut sound = morphing(Curve::sine(), Curve::saw());
            sound.morph = envelope(points, None);
            morphs(&with(sound))
        };
        assert_eq!(morphed(&[(0.0, 0.0), (1.0, 1.0)]), Ok(()));
        // 1.004 s shows as 1.00 s.
        assert_eq!(morphed(&[(0.0, 0.0), (1.004, 1.0)]), Ok(()));
        // Raised to sit on keyframe 2 from the start.
        assert_eq!(
            morphed(&[(0.0, 1.0), (1.0, 1.0)]).unwrap_err(),
            "The Morph envelope doesn't start at keyframe 1. Drag its first point, on the \
             left, down to the bottom."
        );
        // Reaching it seconds later.
        assert_eq!(
            morphed(&[(0.0, 0.0), (3.0, 1.0)]).unwrap_err(),
            "The Morph envelope reaches keyframe 2 only after 1 s. Drag its last point left, \
             to 1 s."
        );
    }

    #[test]
    fn each_lessons_song_starts_with_its_checks_unmet_and_the_lessons_goals_meet_them() {
        let plain_seen = with(plain());
        for check in [
            added_a_point,
            sharpened,
            odd_harmonics,
            swells,
            plucks,
            morphs,
        ] {
            assert!(check(&plain_seen).is_err());
        }
        assert!(low_pass(&seen(saw())).is_err());
        // The sounds the lessons ask for pass.
        let mut odd = plain();
        *odd.wave_mut(0).unwrap() = Wave::Harmonics(
            Harmonics::new(vec![1.0, 0.0, 0.3, 0.0, 0.2, 0.0, 0.1], vec![0.0; 7]).unwrap(),
        );
        assert_eq!(odd_harmonics(&with(odd)), Ok(()));
        assert_eq!(morphs(&with(morphing(Curve::sine(), Curve::saw()))), Ok(()));
        let pad = envelope(
            &[(0.0, 0.0), (0.5, 1.0), (1.0, 1.0), (1.1, 0.0)],
            Some(Sustain::Point(2)),
        );
        assert_eq!(swells(&with(shaped(plain(), pad))), Ok(()));
        let pluck = envelope(
            &[(0.0, 0.0), (0.01, 1.0), (1.0, 0.0), (1.1, 0.0)],
            Some(Sustain::Point(2)),
        );
        assert_eq!(plucks(&with(shaped(plain(), pluck.clone()))), Ok(()));
        // A pluck needs a loud start: an Amp drawn down to nothing is silence, not one.
        let silent = envelope(
            &[(0.0, 0.0), (1.0, 0.0), (1.1, 0.0)],
            Some(Sustain::Point(1)),
        );
        assert_eq!(
            plucks(&with(shaped(plain(), silent))).unwrap_err(),
            "The Amp's peak is at 0 %. Draw it up over 80 %."
        );
        assert_eq!(opens(&seen(filtered(500.0, 0.6, Some(2.0)))), Ok(()));
    }

    /// The mean level of `samples` at ten frequencies from `from` to `to` Hz.
    fn band_level(samples: &[f32], from: f32, to: f32) -> f32 {
        (0..10)
            .map(|i| level_at(samples, from + (to - from) * i as f32 / 9.0))
            .sum::<f32>()
            / 10.0
    }

    #[test]
    fn the_words_of_lessons_29_to_32_hold_for_their_sounds() {
        let c4 = key_freq(C4) as f32;
        let e4 = key_freq(E4) as f32;
        let near = |hz: f32, want: f32| (hz / want - 1.0).abs() < 0.01;

        // 29: the fall starts at C4 and is an octave down from 0.2 s on.
        let out = note(
            &example("Pitch on the move", "a note falling an octave"),
            1.0,
            1.0,
        );
        let start = pitch(span(&out, 0.0, 0.03));
        assert!(start > 0.9 * c4, "{start}");
        let low = pitch(span(&out, 0.25, 0.95));
        assert!(near(low, c4 / 2.0), "{low}");
        // Legato from C4 to E4: at once without Glide; with 200 ms, between them 30 to
        // 100 ms in, and at E4 once the glide is over.
        let glide = |label| {
            let keys = [(C4, 0.0, 0.5), (E4, 0.5, 1.0)];
            let out = left(&keys_played(
                &example("Pitch on the move", label),
                &keys,
                1.0,
            ));
            (pitch(span(&out, 0.53, 0.6)), pitch(span(&out, 0.75, 0.95)))
        };
        let (during, after) = glide("legato, no Glide");
        assert!(near(during, e4) && near(after, e4), "{during}, {after}");
        let (during, after) = glide("Glide at 200 ms");
        assert!(during > 1.03 * c4 && during < 0.97 * e4, "{during}");
        assert!(near(after, e4), "{after}");

        // 30: the low noise is darker than the high; each keeps its own part of the noise.
        let noise = |label| note(&example("Noise: air and hats", label), 1.0, 1.0);
        let (low, high) = (
            noise("low noise, around 500 Hz"),
            noise("high noise, over 8 kHz"),
        );
        let (low, high) = (span(&low, 0.2, 0.8), span(&high, 0.2, 0.8));
        assert!(brightness(high) > 3.0 * brightness(low));
        assert!(band_level(low, 400.0, 600.0) > 10.0 * band_level(low, 7_000.0, 9_000.0));
        assert!(band_level(high, 9_000.0, 12_000.0) > 10.0 * band_level(high, 1_000.0, 2_000.0));
        // The hi-hat starts loud and is silent from 0.1 s on, its key held.
        let hat = note(&example("Noise: air and hats", "a hi-hat"), 0.5, 0.5);
        assert!(rms(span(&hat, 0.0, 0.02)) > 0.01 && rms(span(&hat, 0.1, 0.5)) < 1e-4);
        // So is the hi-hat the lesson asks for, from 0.3 s on.
        let learnt = hi_hat(flat_dropped(0.1));
        assert_eq!(ticks(&with(learnt.clone())), Ok(()));
        let out = note(&Instrument::new("Hat", learnt), 1.0, 1.0);
        assert!(rms(span(&out, 0.0, 0.05)) > 0.01 && rms(span(&out, 0.3, 1.0)) < 1e-4);

        // 31: the struck sine is silent after 3 s, held or not. The bell's partials sound at
        // 2.76 and 5.4 times the note, and not at 3 or 5; the whole ratios at 2 and 3.
        let out = note(&Instrument::new("Struck", struck()), 4.0, 4.0);
        assert!(rms(span(&out, 0.0, 0.5)) > 0.1 && rms(span(&out, 3.0, 4.0)) < 1e-4);
        assert_eq!(
            default_partials().partials()[0].ratio,
            2.0,
            "Partials on adds 2"
        );
        let at = |out: &[f32], ratio: f32, from, to| level_at(span(out, from, to), ratio * c4);
        let bell = note(
            &example("Bells and metal", "a bell, at 2.76 and 5.4"),
            1.5,
            1.5,
        );
        let whole = note(&example("Bells and metal", "at 2 and 3"), 1.5, 1.5);
        let early = |out: &[f32], ratio| at(out, ratio, 0.05, 0.45);
        assert!(early(&bell, 2.76) > 5.0 * early(&bell, 3.0));
        assert!(early(&bell, 5.4) > 5.0 * early(&bell, 5.0));
        assert!(early(&whole, 2.0) > 5.0 * early(&whole, 2.76));
        assert!(early(&whole, 3.0) > 5.0 * early(&whole, 2.76));
        // The high one dies away first, in the example and in the bell the lesson asks for.
        let learnt = ringing(&[(2.76, 3.0), (5.4, 1.0)]);
        assert_eq!(rings(&with(learnt.clone())), Ok(()));
        for bell in [bell, note(&Instrument::new("Bell", learnt), 1.5, 1.5)] {
            let fall = |ratio| at(&bell, ratio, 0.8, 1.2) / early(&bell, ratio);
            assert!(
                fall(5.4) < fall(2.76) / 2.0,
                "{} against {}",
                fall(5.4),
                fall(2.76)
            );
        }

        // 32: three copies at Detune 0 play as one. Detuned, the level beats; spread, the
        // copies part left and right.
        let pad_out = |inst: &Instrument| keys_played(inst, &[(C4, 0.0, 1.5)], 1.5);
        let one = pad_out(&example("Thick and wide", "one copy"));
        let as_one = pad_out(&pad(3, 0.0, 0.0));
        assert!(one.iter().zip(&as_one).all(|(a, b)| (a - b).abs() < 1e-5));
        let detuned = pad_out(&example("Thick and wide", "three, detuned"));
        let spread = pad_out(&example("Thick and wide", "three, detuned and spread"));
        let beating = |out: &[f32]| {
            let levels: Vec<f32> = (0..50)
                .map(|i| {
                    rms(span(
                        &left(out),
                        0.4 + 0.02 * i as f32,
                        0.42 + 0.02 * i as f32,
                    ))
                })
                .collect();
            let (low, high) = levels
                .iter()
                .fold((f32::MAX, 0.0_f32), |(l, h), &v| (l.min(v), h.max(v)));
            (high - low) / high
        };
        let (thick, thin) = (beating(&detuned), beating(&one));
        assert!(thick > 4.0 * thin, "{thick} against {thin}");
        let width = |out: &[f32]| {
            let (l, r) = (left(out), right(out));
            let side: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
            let mid: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l + r).collect();
            rms(span(&side, 0.4, 1.4)) / rms(span(&mid, 0.4, 1.4))
        };
        assert!(width(&one) < 1e-4 && width(&detuned) < 1e-4);
        assert!(width(&spread) > 0.2, "{}", width(&spread));
    }

    /// The plain sound's Amp, its sustain point drawn down to nothing at `at` seconds.
    fn flat_dropped(at: f32) -> Envelope {
        envelope(
            &[(0.0, 0.0), (0.005, 1.0), (at, 0.0), (1.1, 0.0)],
            Some(Sustain::Point(2)),
        )
    }

    /// High noise alone, over 9 kHz, at `amp`.
    fn hi_hat(amp: Envelope) -> Sound {
        noise(noise_band(FilterMode::HighPass, 9_000.0), amp)
    }

    /// `sound` with `band` added to its noise.
    fn plus_band(mut sound: Sound, band: NoiseBand) -> Sound {
        sound.noise.as_mut().unwrap().push_band(band).unwrap();
        sound
    }

    /// The struck sine with partials of `partials`' ratio, gain and decay.
    fn partialled(partials: &[(f32, f32, f32)]) -> Seen<'static> {
        let mut sound = ringing(&partials.iter().map(|&(r, _, d)| (r, d)).collect::<Vec<_>>());
        let list = sound.partials.as_mut().unwrap();
        for (i, &(_, gain, _)) in partials.iter().enumerate() {
            let partial = Partial {
                gain,
                ..list.partials()[i]
            };
            list.set(i, partial).unwrap();
        }
        with(sound)
    }

    #[test]
    fn the_checks_of_lessons_29_to_32_ask_for_what_their_cards_say() {
        // 29: an octave's fall within 0.2 s, from wherever the Pitch starts, back up after
        // or not; 11 st, or an octave by 0.4 s, isn't.
        let pitched = |points: &[(f32, f32)]| {
            let mut sound = plain();
            sound.pitch = envelope(points, None);
            falls(&with(sound))
        };
        let short = |by| {
            format!("In its first 0.2 s, the Pitch falls {by} st. Draw it down 12 st or more.")
        };
        assert_eq!(falls(&with(plain())).unwrap_err(), short("0"));
        assert_eq!(falls(&with(falling())), Ok(()));
        assert_eq!(pitched(&[(0.0, 12.0), (0.2, 0.0)]), Ok(()));
        assert_eq!(pitched(&[(0.0, 0.0), (0.1, -12.0), (0.4, 0.0)]), Ok(()));
        assert_eq!(
            pitched(&[(0.0, 0.0), (0.2, -11.0)]).unwrap_err(),
            short("11")
        );
        assert_eq!(
            pitched(&[(0.0, 0.0), (0.4, -12.0)]).unwrap_err(),
            short("6")
        );
        assert_eq!(
            pitched(&[(0.0, 0.0), (0.2, -11.996)]),
            Ok(()),
            "shown as −12.00"
        );
        // Legato, and Glide at 200 ms as the knob shows it.
        assert_eq!(
            glides(&with(plain())).unwrap_err(),
            "Legato is off. Switch it on."
        );
        assert_eq!(
            glides(&seen(legato(0.19))).unwrap_err(),
            "The Glide is at 190 ms. Turn it up over 200 ms."
        );
        assert_eq!(glides(&seen(legato(0.1996))), Ok(()));

        // 30: a High-pass band at 6.0 kHz as the readout shows it, and no band sounding
        // under it; then silent from 0.3 s, through the Amp.
        let start = noise(noise_band(FilterMode::BandPass, 2_000.0), flat());
        assert_eq!(
            hisses(&with(start)).unwrap_err(),
            "No noise band is High-pass. Right-click a band and pick High-pass."
        );
        let high = |hz| noise(noise_band(FilterMode::HighPass, hz), flat());
        assert_eq!(hisses(&with(high(5_960.0))), Ok(()));
        assert_eq!(
            hisses(&with(high(5_940.0))).unwrap_err(),
            "The High-pass band is at 5.9 kHz. Drag it right past 6.0 kHz."
        );
        let lows = "Band 2 lets through the noise under 6 kHz. Drag it right, past 6.0 kHz, or \
                    right-click it and pick Delete band.";
        let low_band = noise_band(FilterMode::BandPass, 1_000.0);
        assert_eq!(
            hisses(&with(plus_band(high(9_000.0), low_band.clone()))).unwrap_err(),
            lows
        );
        let silent = NoiseBand {
            gain: 0.0,
            ..low_band
        };
        assert_eq!(hisses(&with(plus_band(high(9_000.0), silent))), Ok(()));
        // A High-pass band dragged down to the floor is silent, alone or beside a high
        // Band-pass band that sounds.
        let mut floored = high(9_000.0);
        floored.noise.as_mut().unwrap().bands_mut()[0].gain = 0.0;
        let quiet = "The High-pass band is silent. Drag it up off the floor, and the levels \
                     under the bands up.";
        assert_eq!(hisses(&with(floored.clone())).unwrap_err(), quiet);
        let beside = plus_band(floored, noise_band(FilterMode::BandPass, 9_000.0));
        assert_eq!(hisses(&with(beside)).unwrap_err(), quiet);
        // So is one whose own level, or the whole noise's level, is drawn down to nothing,
        // as the engine scales each band by both.
        let nothing = || {
            envelope(
                &[(0.0, 0.0), (0.1, 0.0), (0.2, 0.0)],
                Some(Sustain::Point(1)),
            )
        };
        let mut own_muted = high(9_000.0);
        own_muted.noise.as_mut().unwrap().bands_mut()[0].level = Some(nothing());
        assert_eq!(hisses(&with(own_muted)).unwrap_err(), quiet);
        let mut all_muted = high(9_000.0);
        all_muted.noise.as_mut().unwrap().level = nothing();
        assert_eq!(hisses(&with(all_muted)).unwrap_err(), quiet);
        // A low band muted by its own level lets nothing through under 6 kHz; one whose
        // own level rises later in the note does.
        let mut low_muted = plus_band(high(9_000.0), noise_band(FilterMode::BandPass, 1_000.0));
        low_muted.noise.as_mut().unwrap().bands_mut()[1].level = Some(nothing());
        assert_eq!(hisses(&with(low_muted.clone())), Ok(()));
        low_muted.noise.as_mut().unwrap().bands_mut()[1].level = Some(envelope(
            &[(0.0, 0.0), (0.1, 0.0), (0.15, 0.5), (0.2, 0.0)],
            None,
        ));
        assert_eq!(hisses(&with(low_muted)).unwrap_err(), lows);
        let low_pass = noise_band(FilterMode::LowPass, 12_000.0);
        assert_eq!(
            hisses(&with(plus_band(high(9_000.0), low_pass))).unwrap_err(),
            lows
        );
        assert_eq!(
            ticks(&with(high(9_000.0))).unwrap_err(),
            "The Amp after 0.3 s is at 100 %. Draw it down under 1 %."
        );
        assert_eq!(
            ticks(&with(hi_hat(flat_dropped(0.4)))).unwrap_err(),
            "The Amp after 0.3 s is at 25 %. Draw it down under 1 %."
        );
        let mut free = high(9_000.0);
        free.noise.as_mut().unwrap().follows_amp = false;
        assert_eq!(
            hisses(&with(free)).unwrap_err(),
            "Follows amp is off, so the Amp won't shape the noise. Switch it on, under the \
             noise bands."
        );

        // 31: two partials sounding off the whole numbers, the higher dying away first.
        assert_eq!(
            inharmonic(&with(struck())).unwrap_err(),
            "Partials are off. Switch Partials on."
        );
        let mut switched = struck();
        switched.partials = Some(default_partials());
        let none = "No partial is off the whole numbers. Click the Ratio field, under the plot, \
                    and type 2.76.";
        assert_eq!(inharmonic(&with(switched)).unwrap_err(), none);
        assert_eq!(
            inharmonic(&partialled(&[(2.05, 0.5, 1.0)])).unwrap_err(),
            none
        );
        let one = "Only one partial is off the whole numbers. Double-click the plot between 5 \
                   and 6 to add another, then type 5.4 as its Ratio.";
        assert_eq!(
            inharmonic(&partialled(&[(2.76, 0.5, 3.0), (3.0, 0.5, 1.0)])).unwrap_err(),
            one
        );
        // The partials' level drawn down to nothing mutes them all.
        let mut muted = ringing(&[(2.76, 3.0), (5.4, 1.0)]);
        muted.partials.as_mut().unwrap().level = envelope(
            &[(0.0, 0.0), (0.1, 0.0), (0.2, 0.0)],
            Some(Sustain::Point(1)),
        );
        assert_eq!(
            rings(&with(muted)).unwrap_err(),
            "The partials' level is drawn down to nothing. Drag its points up, under the plot."
        );
        // A partial at the plot's floor is silent.
        assert_eq!(
            inharmonic(&partialled(&[(2.76, 0.5, 3.0), (5.4, 0.01, 1.0)])).unwrap_err(),
            one
        );
        assert_eq!(
            rings(&partialled(&[(5.4, 0.5, 1.0), (2.76, 0.5, 3.0)])),
            Ok(())
        );
        // A thousandth shorter shows in the field, so it counts.
        assert_eq!(
            rings(&partialled(&[(2.76, 0.5, 1.0), (5.4, 0.5, 0.999)])),
            Ok(())
        );
        assert_eq!(
            rings(&partialled(&[(2.76, 0.5, 1.0), (5.4, 0.5, 1.0)])).unwrap_err(),
            "The partial at 5.40 decays over 1.00 s, no faster than the one at 2.76, over 1.00 s. \
             Click its bar and type a shorter Decay."
        );
        assert_eq!(
            rings(&partialled(&[(2.76, 0.5, 1.0), (5.4, 0.5, 2.5)])).unwrap_err(),
            "The partial at 5.40 decays over 2.50 s, no faster than the one at 2.76, over 1.00 s. \
             Click its bar and type a shorter Decay."
        );

        // 32: Unison 3, Detune 10 ct and Spread 50 % as their controls show them.
        assert_eq!(
            three(&seen(pad(1, 0.0, 0.0))).unwrap_err(),
            "The Unison is at 1. Set it to 3."
        );
        assert_eq!(
            thick(&seen(pad(3, 9.4, 0.0))).unwrap_err(),
            "The Detune is at 9 ct. Turn it up over 10 ct."
        );
        assert_eq!(thick(&seen(pad(3, 9.6, 0.0))), Ok(()));
        assert_eq!(
            wide(&seen(pad(3, 15.0, 0.49))).unwrap_err(),
            "The Spread is at 49 %. Turn it up over 50 %."
        );
        assert_eq!(wide(&seen(pad(3, 15.0, 0.6))), Ok(()));
    }

    #[test]
    fn keeping_a_sound_and_using_it_in_a_song_ask_for_what_their_cards_say() {
        // 33: a name of its own, a Category, then the Chords track on a sound saved.
        let renamed = |name: &str, category, saved: &[Instrument]| {
            let mut song = kept_song();
            let synth = song.track_mut(0).unwrap();
            let inst = Arc::make_mut(&mut synth.instrument);
            inst.name = name.to_owned();
            inst.category = category;
            seen_song(song, saved)
        };
        let unnamed = "Your sound is still called Wide pad. Click its name, at the top of \
                       Sound, and type a name of your own.";
        assert_eq!(named(&seen_song(kept_song(), &[])).unwrap_err(), unnamed);
        assert_eq!(
            named(&renamed("  ", Category::Mine, &[])).unwrap_err(),
            unnamed
        );
        assert_eq!(
            categorised(&renamed("Glow pad", Category::Mine, &[])).unwrap_err(),
            "Its Category is My instruments. Click it, right of the name, and pick the kind \
             of sound it is, such as Classic synth."
        );
        assert_eq!(
            categorised(&renamed("Glow pad", Category::Synth, &[])),
            Ok(())
        );
        // The pad as saved, and an older sound of the same name, a sine.
        let glow = {
            let mut inst = (*kept_song().tracks()[0].instrument).clone();
            inst.name = "Glow pad".to_owned();
            inst.category = Category::Synth;
            inst
        };
        let older = Instrument::new("Glow pad", plain());
        // The Synth track playing the pad as saved, and the Chords track `inst`.
        let on_chords = |inst: &Instrument, saved: &[Instrument]| {
            let mut song = kept_song();
            song.track_mut(0).unwrap().instrument = Arc::new(glow.clone());
            song.track_mut(1).unwrap().instrument = Arc::new(inst.clone());
            uses_kept(&seen_song(song, saved))
        };
        assert_eq!(
            uses_kept(&seen_song(kept_song(), std::slice::from_ref(&glow))).unwrap_err(),
            "The Chords track plays Grand piano. Click your sound under My instruments in \
             the Library, then click Use."
        );
        assert!(on_chords(&glow, &[]).is_err(), "not saved");
        assert_eq!(on_chords(&glow, std::slice::from_ref(&glow)), Ok(()));
        // Saved twice, the same sound: either copy is it.
        assert_eq!(on_chords(&glow, &[glow.clone(), glow.clone()]), Ok(()));
        // An older Glow pad, saved before or already in My instruments, isn't.
        let another = "The Chords track plays another Glow pad, not the one you saved. Click \
                       the Glow pad saved last under My instruments, then click Use.";
        assert_eq!(
            on_chords(&older, &[older.clone(), glow.clone()]).unwrap_err(),
            another
        );
        assert_eq!(
            on_chords(&older, std::slice::from_ref(&glow)).unwrap_err(),
            another
        );
        // A Glow pad saved in an earlier run of the lesson, the one saved last, isn't the
        // Synth's sound as it is now.
        assert_eq!(
            on_chords(&older, std::slice::from_ref(&older)).unwrap_err(),
            "The Chords track plays the Glow pad you saved before, not your sound as it is \
             now. Save it again with Save as…, then click it under My instruments and click \
             Use."
        );

        // 34: two of the wave, the Amp, the filter and the voice changed; a nudge isn't a
        // change.
        let lessons = lessons();
        let lesson = lessons
            .iter()
            .find(|l| l.name == "A sound for your song")
            .unwrap();
        let song = (lesson.song)();
        assert_eq!(song.tracks().len(), 2);
        assert_eq!(song.length(), 4 * BAR);
        let changed = |change: &dyn Fn(&mut Instrument)| {
            let mut song = (lesson.song)();
            change(Arc::make_mut(&mut song.track_mut(0).unwrap().instrument));
            song
        };
        let filter = |inst: &mut Instrument| inst.filter = filtered(500.0, 0.0, None).filter;
        assert_eq!(
            own_sound(&seen_song(song, &[])).unwrap_err(),
            "It's the plain sine. Change two of its wave, Amp envelope, Tone filter and Voice."
        );
        assert_eq!(
            own_sound(&seen_song(changed(&filter), &[])).unwrap_err(),
            "Only its Tone filter differs from the plain sine. Change one more: its wave, Amp \
             envelope or Voice."
        );
        let nudged = |inst: &mut Instrument| {
            filter(inst);
            inst.zone_mut(0).unwrap().sound.amp = envelope(
                &[(0.0, 0.0), (0.005, 0.97), (1.0, 0.97), (1.1, 0.0)],
                Some(Sustain::Point(2)),
            );
            inst.voice.spread = 1.0;
        };
        assert!(own_sound(&seen_song(changed(&nudged), &[])).is_err());
        let detuned = |inst: &mut Instrument| {
            nudged(inst);
            inst.voice.unison = 3;
            inst.voice.detune_cents = 12.0;
        };
        // The held key's wait moved or gone is a change to the Amp, though its curve stays.
        let points = [(0.0, 0.0), (0.005, 1.0), (1.0, 1.0), (1.1, 0.0)];
        for sustain in [None, Some(Sustain::Point(1)), Some(Sustain::Loop(1, 2))] {
            let waits = |inst: &mut Instrument| {
                filter(inst);
                inst.zone_mut(0).unwrap().sound.amp = envelope(&points, sustain);
            };
            assert_eq!(
                own_sound(&seen_song(changed(&waits), &[])),
                Ok(()),
                "{sustain:?}"
            );
        }
        // Each Voice knob that changes playback counts; Detune at Unison 1 doesn't.
        let voiced = |change: fn(&mut VoiceSettings)| {
            let mut inst = Instrument::new("Sine", plain());
            filter(&mut inst);
            change(&mut inst.voice);
            changes(&inst).0
        };
        for change in [
            (|v: &mut VoiceSettings| v.key_pan = -0.4) as fn(&mut VoiceSettings),
            |v| v.velocity_curve = 2.0,
            |v| v.variation = 0.3,
            |v| v.attack = 0.02,
            |v| v.legato = true,
        ] {
            assert_eq!(voiced(change), ["Tone filter", "Voice"]);
        }
        assert_eq!(voiced(|v| v.detune_cents = 20.0), ["Tone filter"]);
        assert_eq!(
            voiced(|v| v.variation = 0.004),
            ["Tone filter"],
            "shown as 0 %"
        );
        let plucked = |inst: &mut Instrument| {
            filter(inst);
            inst.zone_mut(0).unwrap().sound.amp = flat_dropped(0.5);
        };
        assert_eq!(own_sound(&seen_song(changed(&detuned), &[])), Ok(()));
        assert_eq!(own_sound(&seen_song(changed(&plucked), &[])), Ok(()));
        // Notes sounding in each bar, one held across bars 3 and 4 included; then drums.
        let with_notes = |notes: &[(u32, u32)], hits: usize| {
            let mut song = changed(&detuned);
            for &(start, len) in notes {
                song.track_mut(0)
                    .unwrap()
                    .add_note(Note::new(start, len, C4))
                    .unwrap();
            }
            for i in 0..hits {
                let hit = Note::new(i as u32 * PPQ, PPQ / 4, 36);
                song.track_mut(1).unwrap().add_note(hit).unwrap();
            }
            seen_song(song, &[])
        };
        assert_eq!(
            four_bars(&with_notes(&[(0, PPQ), (BAR, PPQ), (2 * BAR, PPQ)], 0)).unwrap_err(),
            "Nothing plays on the Synth track in bar 4 yet. Write notes there in the Piano \
             roll."
        );
        let filled = [(0, PPQ), (BAR, PPQ), (2 * BAR, 2 * BAR)];
        assert_eq!(four_bars(&with_notes(&filled, 0)), Ok(()));
        assert_eq!(
            with_drums(&with_notes(&filled, 3)).unwrap_err(),
            "The Drums track has 3 of 4 hits. Select it, and add hits in the Drum grid."
        );
        assert_eq!(with_drums(&with_notes(&filled, 4)), Ok(()));
    }

    #[test]
    fn a_sound_of_your_own_must_be_heard_before_its_changes_count() {
        // Each with the Tone filter on, and one more change that leaves it silent.
        let silent = |change: fn(&mut Sound)| {
            let mut inst = Instrument::new("Sine", plain());
            inst.filter = filtered(500.0, 0.0, None).filter;
            change(&mut inst.zone_mut(0).unwrap().sound);
            own_sound(&seen(inst)).unwrap_err()
        };
        assert_eq!(
            silent(|s| {
                s.amp = envelope(
                    &[(0.0, 0.0), (1.0, 0.0), (1.1, 0.0)],
                    Some(Sustain::Point(1)),
                );
            }),
            "The Amp's peak is at 0 %. Draw it up over 1 %."
        );
        assert_eq!(
            silent(|s| *s.wave_mut(0).unwrap() = of_harmonics(&[0.0; 8]).waves()[0].clone()),
            "The Synth's wave is silent. Draw a wave, or drag a harmonic's bar up, so it sounds."
        );
        assert_eq!(
            silent(|s| s.tone_gain = 0.0),
            "The Waves level is at 0 %. Turn it up over 1 %."
        );
        assert_eq!(
            silent(|s| s.tone_level = Some(envelope(&[(0.0, 0.0), (1.0, 0.0)], None))),
            "The Keyframes level's peak is at 0 %. Draw it up over 1 %."
        );
        // Only the keyframes the Morph plays count: a silent keyframe 1 with the Morph at
        // 0, beside a keyframe 2 it never reaches, is silence.
        let unplayed = "The keyframes the Morph envelope plays are silent. Draw a wave in \
                        them, or drag a harmonic's bar up, so they sound.";
        let quiet_first = |s: &mut Sound| {
            *s.wave_mut(0).unwrap() = of_harmonics(&[0.0; 8]).waves()[0].clone();
            s.push_wave(Curve::sine()).unwrap();
        };
        assert_eq!(silent(quiet_first), unplayed);
        let mut inst = Instrument::new("Sine", plain());
        inst.filter = filtered(500.0, 0.0, None).filter;
        let sound = &mut inst.zone_mut(0).unwrap().sound;
        quiet_first(sound);
        sound.morph = envelope(&[(0.0, 0.0), (1.0, 1.0)], None);
        assert_eq!(
            own_sound(&seen(inst)),
            Ok(()),
            "the Morph reaching keyframe 2"
        );
        // Halfway between a wave and its upside-down copy, as playback blends them, the
        // two cancel.
        assert_eq!(
            silent(|s| {
                let half = |phase| Harmonics::new(vec![1.0], vec![phase]).unwrap();
                *s.wave_mut(0).unwrap() = half(0.0).into();
                s.push_wave(half(std::f32::consts::PI)).unwrap();
                s.morph = envelope(&[(0.0, 0.5), (1.0, 0.5)], None);
            }),
            unplayed
        );
        // Keyframes silent, sounding and silent: a Morph that holds at 0 and then jumps
        // to 1 plays only the silent two, as a Morph drawn from 0 to 1 doesn't.
        let three = |morph: Envelope| {
            let mut inst = Instrument::new("Sine", plain());
            inst.filter = filtered(500.0, 0.0, None).filter;
            let sound = &mut inst.zone_mut(0).unwrap().sound;
            *sound.wave_mut(0).unwrap() = of_harmonics(&[0.0; 8]).waves()[0].clone();
            sound.push_wave(Curve::sine()).unwrap();
            sound
                .push_wave(of_harmonics(&[0.0; 8]).waves()[0].clone())
                .unwrap();
            sound.morph = morph;
            own_sound(&seen(inst))
        };
        let points = [(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)];
        let points = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        let jump = Curve::new(points, vec![Interp::Hold, Interp::Linear]).unwrap();
        assert_eq!(
            three(Envelope::new(jump, None).unwrap()).unwrap_err(),
            unplayed
        );
        // So does one jumping between two points at one time.
        let jump = envelope(&[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)], None);
        assert_eq!(three(jump).unwrap_err(), unplayed);
        assert_eq!(three(envelope(&[(0.0, 0.0), (1.0, 1.0)], None)), Ok(()));
        // Harmonics play at full level however small, as the bake scales them.
        let quiet = |s: &mut Sound| {
            let harmonics = Harmonics::new(vec![1e-7, 5e-8], vec![0.0; 2]).unwrap();
            *s.wave_mut(0).unwrap() = harmonics.into();
        };
        let mut inst = Instrument::new("Sine", plain());
        inst.filter = filtered(500.0, 0.0, None).filter;
        quiet(&mut inst.zone_mut(0).unwrap().sound);
        assert_eq!(own_sound(&seen(inst)), Ok(()));
    }
}
