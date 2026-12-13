//! Tier 3's first chapter, Making sounds (v0.3 design §4): lessons 23 to 28, from what
//! makes a sound to the tone filter. Each starts on a song of one track, Synth, whose
//! sound is built here: most the plain sound (§2), a sine at full level, which the
//! learner changes in the Sound tab. Their Listen examples are such sounds too, and their
//! checks read the sound through [`checks`].

use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{Category, FilterMode, Instrument, Sound, ToneFilter};
use synth_core::song::{BAR, Project};
use synth_core::wave::{Harmonics, Wave};

use super::checks::{self, HUNDREDTHS, HZ, LEVEL, OCTAVES, SECONDS};
use super::first_music::{BPM, Q, Said, W, tune};
use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::tours::{Seen, Spot, Target};
use crate::widgets::harmonic_bars::FLOOR_DB;

pub(super) const CHAPTER: &str = "Making sounds";

const C4: u8 = 60;
const E4: u8 = 64;
const G4: u8 = 67;
const C5: u8 = 72;

/// A tune to hear a sound by: C4, E4, G4 and C5, a beat each.
const PHRASE: [(u8, u32); 4] = [(C4, Q), (E4, Q), (G4, Q), (C5, Q)];

/// The tier's lessons, in order. None has a Learn page yet (T16.3).
pub fn lessons() -> Vec<Lesson> {
    vec![
        what_makes_a_sound(),
        draw_a_wave(),
        harmonics(),
        loud_and_soft_over_time(),
        a_sound_that_changes(),
        brightness_the_tone_filter(),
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

/// The Synth track plays Classic synth's `name`, used from the Library.
fn uses(now: &Seen, name: &str) -> Said {
    let inst = now.instrument().expect("a track is selected");
    if inst.name == name && inst.category == Category::Synth {
        return Ok(());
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
                "Drag the bars of harmonics 3, 5 and 7 up, leaving 2, 4 and 6 at the \
                 bottom. Each bar's number is under it. To make the bars wider, hold Ctrl \
                 and turn the mouse wheel up over the first bar. Play a few keys as you go: \
                 the sound turns hollow, like a clarinet."
                    .to_owned(),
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

/// The Amp, its key held, peaks after 0.3 s.
fn swells(now: &Seen) -> Said {
    let at = checks::peak(&checks::sound(now).amp).x;
    checks::over("Amp's peak", at, 0.3, 0.0, SECONDS)
}

/// The Amp peaks loud, within 0.05 s, and stays silent from 1 s on with the key held.
fn plucks(now: &Seen) -> Said {
    let top = checks::peak(&checks::sound(now).amp);
    checks::over("Amp's peak", top.y, 0.8, 0.0, LEVEL)?;
    checks::under("Amp's peak", top.x, 0.05, 0.0, SECONDS)?;
    let after = checks::highest_from(&checks::sound(now).amp, 1.0);
    checks::under("Amp after 1 s", after, 0.01, 0.0, LEVEL)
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

/// Two keyframes that differ, and the Morph envelope reaching the second.
fn morphs(now: &Seen) -> Said {
    two_keyframes(now)?;
    let sound = checks::sound(now);
    // Morph runs from 0 at keyframe 1 to 1 at the last; keyframe 2 is a step along.
    let second = 1.0 / (sound.waves().len() - 1) as f32;
    let top = checks::peak(&sound.morph).y;
    if top >= second - 0.01 {
        return Ok(());
    }
    Err(
        "The Morph envelope doesn't reach keyframe 2. Drag its last point up to the line \
         marked 2."
            .into(),
    )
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
        let mut offline = Offline::new(RATE);
        offline.leave_out_master();
        let baked = Arc::new(InstrumentBaker::new().bake(inst));
        offline.send(Command::SetInstrument {
            slot: 0,
            inst: baked,
        });
        offline.send(Command::NoteOn {
            slot: 0,
            key: C4,
            vel: 1.0,
        });
        let frames = |s: f32| (s * RATE) as usize;
        let mut out = offline.render(frames(held));
        offline.send(Command::NoteOff { key: C4 });
        out.extend(offline.render(frames(seconds - held)));
        out.into_iter().step_by(2).collect()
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
        use std::borrow::Cow;

        use crate::tours::Heard;

        Seen {
            project: Cow::Owned(synth(inst, &[])),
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
            saved: Cow::Owned(Vec::new()),
        }
    }

    /// What a check sees of a lesson's song playing `sound`.
    fn with(sound: Sound) -> Seen<'static> {
        seen(Instrument::new("Sine", sound))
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
}
