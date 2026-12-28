//! Tier 3's second chapter, Mixing (v0.3 design §4): lessons 35 to 41, from setting the
//! faders to a finished song exported at about −14 LUFS. Each starts on a two-bar loop of
//! its own, of drums, a bass, and a pad or keys and a lead where the lesson needs them,
//! mixed for what it teaches: too loud, all in the middle, dry. Their checks read the
//! Mixer through [`checks`], and the loudness of the last full play or export through
//! `Seen`. Their Listen examples play one track through its own mix, as it exports.

use std::sync::{Arc, LazyLock};

use synth_core::effects::DelayTime;
use synth_core::instrument::{Category, Instrument};
use synth_core::mix::RETURN_DB_RANGE;
use synth_core::song::{BAR, GAIN_DB_RANGE, Note, Project, Track};

use super::checks::{self, DB, HZ, PAN, PERCENT, RATIO, SEND};
use super::first_music::{
    BASS, E, H, KIT, PIANO, Q, REST, Said, beat, play, play_step, redone, tune,
};
use super::{Answer, Example, Kind, Lesson, Step, View};
use crate::actions::Action;
use crate::dock::Tab;
use crate::library;
use crate::start;
use crate::tours::{Seen, Spot, Target, keys};

pub(super) const CHAPTER: &str = "Mixing";

/// The tempo every song and example plays at: two bars take 4 s, so a full play of a
/// lesson's loop is quick to wait for.
const BPM: f64 = 120.0;
/// How long each song and example is.
const BARS: u32 = 2;

static LEAD: LazyLock<Arc<Instrument>> = LazyLock::new(|| Arc::new(start::FLUTE.instrument()));
static PAD: LazyLock<Arc<Instrument>> =
    LazyLock::new(|| Arc::new(library::built_in("Bowed string", Category::Synth)));

const C2: u8 = 36;
const F2: u8 = 41;
const G2: u8 = 43;
const C3: u8 = 48;
const F3: u8 = 53;
const G3: u8 = 55;
const C4: u8 = 60;
const E4: u8 = 64;
const A4: u8 = 69;
const D5: u8 = 74;
const E5: u8 = 76;
const G5: u8 = 79;
const A5: u8 = 81;

/// The tier's lessons, in order.
pub fn lessons() -> Vec<Lesson> {
    vec![
        balance(),
        left_and_right(),
        eq_room_for_each_sound(),
        compression(),
        space(),
        loudness(),
        finish_and_share(),
    ]
}

// ---------------------------------------------------------------------------------------
// Songs

/// Kick on 1 and 3, snare on 2 and 4, eighth-note hi-hats, for both bars.
fn drums() -> Vec<Note> {
    super::first_music::groove(BARS as usize)
}

/// Quarter notes on C, then F.
fn bass() -> Vec<Note> {
    tune(&[
        (C2, Q),
        (C2, Q),
        (C2, Q),
        (G2, Q),
        (F2, Q),
        (F2, Q),
        (F2, Q),
        (C2, Q),
    ])
}

/// C major, then F major, a bar each, from low in the pad's range.
fn chords() -> Vec<Note> {
    [(0, [C3, G3, E4]), (BAR, [F3, C4, A4])]
        .into_iter()
        .flat_map(|(at, keys)| keys.map(|key| Note::new(at, BAR, key)))
        .collect()
}

/// The lead's tune, a note on each beat.
fn melody() -> Vec<Note> {
    tune(&[(E5, Q), (G5, Q), (A5, H), (G5, Q), (E5, Q), (D5, H)])
}

/// The lead's tune in short notes with rests between, where reverb and echoes show.
fn short_melody() -> Vec<Note> {
    tune(&[
        (E5, E),
        (REST, E),
        (G5, E),
        (REST, E),
        (A5, Q),
        (REST, Q),
        (G5, E),
        (REST, E),
        (E5, E),
        (REST, E),
        (D5, Q),
        (REST, Q),
    ])
}

/// A song [`BARS`] long at [`BPM`], a track for each of `parts`, its name, instrument and
/// notes: each at 0 dB, in the middle, its sends off.
fn mix(parts: &[(&str, &Arc<Instrument>, Vec<Note>)]) -> Project {
    let mut song = Project::default();
    for (i, (name, inst, notes)) in parts.iter().enumerate() {
        let mut track = Track::new(*name, Instrument::init());
        track.instrument = Arc::clone(inst);
        for &note in notes {
            track.add_note(note).expect("the lessons' notes are valid");
        }
        if i == 0 {
            track.colour = song.tracks()[0].colour;
            *song.track_mut(0).expect("a song has a track") = track;
        } else {
            song.add_track(track).expect("room for the lesson's tracks");
        }
    }
    assert!(song.set_tempo(0, BPM) && song.set_length(BARS * BAR));
    song
}

/// `song`, going round and round, so each change is heard and measured as it plays.
fn looped(mut song: Project) -> Project {
    assert!(song.set_loop_range(Some((0, song.length()))));
    song
}

/// `song` with its track `name` changed by `change`.
fn with(mut song: Project, name: &str, change: impl FnOnce(&mut Track)) -> Project {
    let i = (song.tracks().iter())
        .position(|t| t.name == name)
        .expect("the lesson's track");
    change(song.track_mut(i).expect("the lesson's track"));
    song
}

fn drums_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Drums", &KIT, drums())
}

fn bass_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Bass", &BASS, bass())
}

fn pad_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Pad", &PAD, chords())
}

fn lead_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Lead", &LEAD, melody())
}

/// The whole band: drums, bass, pad and lead, each at 0 dB.
fn band() -> Project {
    mix(&[drums_track(), bass_track(), pad_track(), lead_track()])
}

/// A Listen example: the track `part` alone, changed by `change`, through its own mix.
fn alone(part: (&str, &Arc<Instrument>, Vec<Note>), change: impl FnOnce(&mut Track)) -> Project {
    let name = part.0;
    with(mix(std::slice::from_ref(&part)), name, change)
}

fn example(label: &'static str, song: fn() -> Project) -> Example {
    Example {
        label,
        song,
        mixed: true,
    }
}

// ---------------------------------------------------------------------------------------
// Steps

fn explain(heading: &'static str, text: &str, examples: Vec<Example>) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Explain { examples },
    }
}

fn recap(text: &str) -> Step {
    Step {
        heading: "What you learnt",
        text: text.to_owned(),
        kind: Kind::Recap,
    }
}

/// A do step in the Mixer, pointing at `spot`. Play works during every step, so each
/// change can be heard, and measured.
fn mixer_step(
    heading: &'static str,
    text: &str,
    spot: Spot,
    check: fn(&Seen, &Seen) -> Said,
) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Do {
            target: Some(Target::Spot(spot)),
            tab: Some(Tab::Mixer),
            check,
            done: None,
            open: &[],
        },
    }
}

/// A checklist's do step, with no spotlight: every control works.
fn checklist(
    heading: &'static str,
    text: &str,
    check: fn(&Seen, &Seen) -> Said,
    done: Option<&'static str>,
) -> Step {
    Step {
        heading,
        text: text.to_owned(),
        kind: Kind::Do {
            target: None,
            tab: None,
            check,
            done,
            open: &[],
        },
    }
}

/// A last step: the lesson's goal still holding, then Play.
fn hear_step(text: &str, check: fn(&Seen, &Seen) -> Said) -> Step {
    play_step(
        "Hear it",
        format!("Press {} {text}", keys(Action::PlayStop)),
        check,
    )
}

// ---------------------------------------------------------------------------------------
// What the checks share

/// How far under the loudest fader a track's may be, and still come through.
const SPREAD_DB: f32 = 12.0;

/// Every track is heard, its fader up off the bottom and no more than [`SPREAD_DB`] under
/// the loudest's, as the faders show them, to a tenth of a dB each.
fn balanced(now: &Seen) -> Said {
    let song = &now.project;
    let tracks = song.tracks();
    for track in tracks {
        checks::audible(song, track)?;
        if track.gain_db <= GAIN_DB_RANGE.start() + 0.05 {
            let name = &track.name;
            return Err(format!(
                "The {name} track's fader is all the way down. Turn the {name} up."
            )
            .into());
        }
    }
    // The first of the loudest, as the Mixer lists them.
    let loudest = (tracks.iter())
        .reduce(|a, b| if b.gain_db > a.gain_db { b } else { a })
        .expect("a song has a track");
    for track in tracks {
        let under = loudest.gain_db - track.gain_db;
        if under > SPREAD_DB + 0.1 {
            let (quiet, loud) = (&track.name, &loudest.name);
            return Err(format!(
                "The {quiet} track is {under:.1} dB under the {loud} track. Turn the {quiet} \
                 up, or the {loud} down."
            )
            .into());
        }
    }
    Ok(())
}

/// The last full play, of the song as it is now, within −15 and −13 LUFS, as Loudness
/// shows it, to a tenth.
fn about_14_lufs(now: &Seen) -> Said {
    let play = checks::full_play(now)?;
    checks::near_lufs("song's loudness", play.lufs, -14.0, 1.05)
}

/// The Limiter's Ceiling at −1 dB or under.
fn ceiling(now: &Seen) -> Said {
    let ceiling = now.project.master_bus().limiter.ceiling_db;
    checks::under("Limiter's Ceiling", ceiling, -1.0, 0.05, DB)
}

/// The Pad's and the Lead's Low cuts at 150 Hz or over.
fn lows_cut(now: &Seen) -> Said {
    for name in ["Pad", "Lead"] {
        let hz = checks::low_cut(checks::track(now, name)?)?;
        checks::over(&format!("{name}'s Low cut"), hz, 150.0, 0.5, HZ)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------
// 35, Balance

/// What the Limiter may take off, and the song still have room.
const ROOM_DB: f32 = 1.0;

/// Lesson 35's song: the drums and the bass far too loud, the lead lost under them.
fn too_loud() -> Project {
    let song = looped(mix(&[drums_track(), bass_track(), lead_track()]));
    let song = with(song, "Drums", |t| t.gain_db = 6.0);
    let song = with(song, "Bass", |t| t.gain_db = 4.0);
    with(song, "Lead", |t| t.gain_db = -18.0)
}

/// [`balanced`], and the Limiter taking off under [`ROOM_DB`] in a full play since.
fn with_room(now: &Seen) -> Said {
    balanced(now)?;
    let play = checks::full_play(now)?;
    let fix = "Turn the faders down, and let the song go round again.";
    checks::limited(play, ROOM_DB, 0.05, fix)
}

fn balance() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Balance",
        about: "Set the faders so each track comes through, with room to spare",
        song: too_loud,
        slug: "balance",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Balance",
                "Mixing is making every track sound right together. It starts with \
                 balance: how loud each track is against the others, set with its fader in \
                 the Mixer. The Master strip, on the right, sends the whole mix out through \
                 the Limiter, which turns it down wherever it would go over the top. A \
                 little is fine, but a Limiter working hard squashes the mix flat. Listen: \
                 drums turned up so far that the Limiter works hard, then the same drums \
                 with room to spare.",
                vec![
                    example("drums into the Limiter", || {
                        alone(drums_track(), |t| t.gain_db = 12.0)
                    }),
                    example("drums with room", || {
                        alone(drums_track(), |t| t.gain_db = -6.0)
                    }),
                ],
            ),
            mixer_step(
                "Hear the mix",
                &format!(
                    "This song's drums and bass are far too loud, and the lead is lost under \
                     them. Press {} to play it: it goes round and round. Each time it \
                     reaches its end, the Master strip shows its Loudness, and Largest: the \
                     most the Limiter took off.",
                    keys(Action::PlayStop)
                ),
                Spot::Loudness,
                |now, _| checks::full_play(now).map(drop),
            ),
            mixer_step(
                "Set the faders",
                "Drag the Drums and the Bass faders down and the Lead's up, until you hear \
                 all three and the Limiter takes off under 1 dB. Keep the song playing: each \
                 time it goes round, this card says how much it took off.",
                Spot::Fader,
                |now, _| with_room(now),
            ),
            recap(
                "Balance comes first: each track's fader sets how loud it is against the \
                 others. Turn down what's too loud before turning up what's lost, and leave \
                 the Limiter little to do, so the mix keeps its punch.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 36, Left and right

/// The tracks that stay in the middle.
const LOW: [&str; 2] = ["Bass", "Drums"];
/// Their pans, as a check names them.
const LOW_PANS: [&str; 2] = ["Bass's pan", "Drums' pan"];

/// How far off the centre a track must be to sit on a side.
const SIDE: f32 = 0.3;

fn keys_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Keys", &*PIANO, chords())
}

/// Lesson 36's song: everything in the middle, but the Bass off to the right.
fn all_in_the_middle() -> Project {
    let song = looped(mix(&[
        drums_track(),
        bass_track(),
        keys_track(),
        lead_track(),
    ]));
    with(song, "Bass", |t| t.pan = 0.4)
}

/// The piano alone, at `pan`.
fn piano_at(pan: f32) -> Project {
    alone(keys_track(), |t| t.pan = pan)
}

/// Two heard tracks besides the bass and the drums sit [`SIDE`] or more off the centre, as
/// the knobs show it, to opposite sides.
fn apart(now: &Seen) -> Said {
    let song = &now.project;
    let mut sides = [false; 2];
    for track in song.tracks() {
        if LOW.contains(&track.name.as_str()) || track.pan.abs() < SIDE - 0.005 {
            continue;
        }
        checks::audible(song, track)?;
        sides[usize::from(track.pan > 0.0)] = true;
    }
    let side = |side: &str, to: f32| {
        Err(format!(
            "Nothing sits on the {side} yet. Turn the Keys or the Lead {side}, to {} or \
             further.",
            crate::tracks::pan_label(to)
        )
        .into())
    };
    match sides {
        [true, true] => Ok(()),
        [false, _] => side("left", -SIDE),
        [true, false] => side("right", SIDE),
    }
}

/// [`apart`], with the bass and the drums heard, within 10 % of the centre.
fn centred(now: &Seen) -> Said {
    apart(now)?;
    for (name, what) in LOW.into_iter().zip(LOW_PANS) {
        let track = checks::track(now, name)?;
        checks::audible(&now.project, track)?;
        checks::near(what, track.pan, 0.0, 0.1 + 0.005, PAN)?;
    }
    Ok(())
}

fn left_and_right() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Left and right",
        about: "Spread your tracks between the speakers, the bass and the kick in the middle",
        song: all_in_the_middle,
        slug: "left-and-right",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Left and right",
                "Each track's Pan knob, in the Mixer, sets where it sits between your left \
                 and right speakers: L for left, R for right, and C for the centre. Tracks \
                 spread apart each get a place of their own, so each is easier to hear. Low \
                 sounds, the bass and the kick, stay in the middle, where both speakers \
                 share them. Listen with headphones, or between two speakers.",
                vec![
                    example("the piano on the left", || piano_at(-0.8)),
                    example("in the middle", || piano_at(0.0)),
                    example("on the right", || piano_at(0.8)),
                ],
            ),
            Step {
                heading: "Where is it?",
                text: "Where does this piano sit?".to_owned(),
                kind: Kind::Question {
                    examples: vec![example("the piano", || piano_at(-0.5))],
                    answers: vec![
                        Answer {
                            text: "On the left",
                            right: true,
                            why: "It's panned to L50: louder in your left ear than in your \
                                  right.",
                        },
                        Answer {
                            text: "In the middle",
                            right: false,
                            why: "Listen again: one ear hears it louder than the other. \
                                  Which one?",
                        },
                        Answer {
                            text: "On the right",
                            right: false,
                            why: "Listen again: it's louder in your left ear.",
                        },
                    ],
                },
            },
            mixer_step(
                "Spread them",
                "Turn the Keys' Pan left and the Lead's right, to L30 and R30 or further: \
                 drag a knob down to turn it left, up to turn it right.",
                Spot::Pan,
                |now, _| apart(now),
            ),
            mixer_step(
                "Low in the middle",
                "The Bass sits off to the right. Bring it back to the middle, within 10 % \
                 of C, and keep the Drums there too.",
                Spot::Pan,
                |now, _| centred(now),
            ),
            hear_step("to hear your mix spread out.", |now, base| {
                redone(centred(now)).and(play(now, base))
            }),
            recap(
                "Pan sets where a track sits, from left to right. Spread the tracks apart so \
                 each has a place, and keep the bass and the kick in the middle.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 37, EQ: room for each sound

/// The Pad's Peak cut 3 dB or more, between 300 Hz and 2 kHz, where the Lead plays.
fn dipped(now: &Seen) -> Said {
    lows_cut(now)?;
    let peak = checks::eq(checks::track(now, "Pad")?)?.peak;
    checks::under("Pad's Peak gain", peak.gain_db, -3.0, 0.05, DB)?;
    let what = "Pad's Peak frequency";
    checks::over(what, peak.freq_hz, 300.0, 0.5, HZ)?;
    checks::under(what, peak.freq_hz, 2_000.0, 0.5, HZ)
}

fn eq_room_for_each_sound() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "EQ: room for each sound",
        about: "Cut the lows the bass needs, and dip where two sounds clash",
        song: || looped(band()),
        slug: "eq-room-for-each-sound",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "EQ",
                "EQ, short for equaliser, turns parts of a sound up or down by pitch: its \
                 lows, its middle or its highs. Click a track's EQ curve in the Mixer to set \
                 it. Low cut turns down everything under its frequency: the pad and the lead \
                 don't need their lows, where they only muddy the bass and the kick. The \
                 Peak turns one band up or down: dip it where two sounds clash, to make \
                 room for one of them.",
                vec![
                    example("the pad", || alone(pad_track(), |_| {})),
                    example("its lows cut at 150 Hz", || {
                        alone(pad_track(), |t| {
                            t.eq.low_cut.on = true;
                            t.eq.low_cut.freq_hz = 150.0;
                        })
                    }),
                    example("dipped 6 dB at 1 kHz", || {
                        alone(pad_track(), |t| t.eq.peak.gain_db = -6.0)
                    }),
                ],
            ),
            mixer_step(
                "Cut the lows",
                "Click the Pad's EQ curve, tick Low cut, and drag Low cut frequency to \
                 150 Hz or over. Then do the same on the Lead's.",
                Spot::Eq,
                |now, _| lows_cut(now),
            ),
            mixer_step(
                "Dip the clash",
                "The pad's chords crowd the lead, which plays around 600 to 900 Hz. In the \
                 Pad's EQ, drag Peak gain down to −3 dB or under, with Peak frequency \
                 between 300 and 2000 Hz.",
                Spot::Eq,
                |now, _| dipped(now),
            ),
            hear_step("to hear each sound in its own room.", |now, base| {
                redone(dipped(now)).and(play(now, base))
            }),
            recap(
                "EQ shapes a sound by pitch. Cut the lows of everything but the bass and the \
                 drums, so the low end stays clear, and dip a band where two sounds clash, \
                 so each is heard.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 38, Compression

/// Drums played unevenly: loud kicks and snares on the beats, soft ones between.
fn uneven_drums() -> Vec<Note> {
    use super::first_music::{HAT, KICK, SNARE};
    beat(&[
        (KICK, &"X.......X.x.....".repeat(BARS as usize)),
        (SNARE, &"....X..x....X..x".repeat(BARS as usize)),
        (HAT, &"x.x.x.x.x.x.x.x.".repeat(BARS as usize)),
    ])
}

fn uneven_drums_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Drums", &KIT, uneven_drums())
}

/// The Drums' compressor on, its Threshold at −15 dB or under and its Ratio 4:1 or over,
/// its Make-up gain left at 0 dB, so it can't turn the hits back up past what it took off.
fn squeezed(now: &Seen) -> Said {
    let drums = checks::compressor(checks::track(now, "Drums")?)?;
    checks::under("Drums' Threshold", drums.threshold_db, -15.0, 0.05, DB)?;
    checks::over("Drums' Ratio", drums.ratio, 4.0, 0.05, RATIO)?;
    checks::near("Drums' Make-up gain", drums.makeup_db, 0.0, 0.05, DB)
}

fn compression() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Compression",
        about: "Even out the drums with a compressor, and watch it work",
        song: || {
            let song = looped(mix(&[uneven_drums_track(), bass_track()]));
            with(song, "Drums", |t| {
                t.compressor.params.threshold_db = -6.0;
                t.compressor.params.ratio = 2.0;
            })
        },
        slug: "compression",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Compression",
                "A compressor turns a track down while it's louder than its Threshold. Its \
                 Ratio says how far: at 4:1, a hit 4 dB over the Threshold comes out only \
                 1 dB over. The loud hits come down towards the soft ones, so the drums \
                 sound even and solid. GR, gain reduction, shows how many dB it takes off as \
                 they play.",
                vec![
                    example("drums as played", || {
                        alone(uneven_drums_track(), |t| t.gain_db = -6.0)
                    }),
                    example("drums compressed", || {
                        alone(uneven_drums_track(), |t| {
                            t.gain_db = -6.0;
                            t.compressor.on = true;
                            t.compressor.params.threshold_db = -20.0;
                            t.compressor.params.ratio = 4.0;
                            t.compressor.params.attack_ms = 1.0;
                            t.compressor.params.makeup_db = 4.0;
                        })
                    }),
                ],
            ),
            mixer_step(
                "Switch it on",
                "On the Drums strip, click the switch beside Compressor to turn it on.",
                Spot::Compressor,
                |now, _| checks::compressor(checks::track(now, "Drums")?).map(drop),
            ),
            mixer_step(
                "Set it",
                "Click the Drums compressor's GR row to open its settings. Set Threshold to \
                 −15 dB or under, and Ratio to 4:1 or over. Leave Make-up gain at 0 dB, so \
                 you hear what it takes off.",
                Spot::Compressor,
                |now, _| squeezed(now),
            ),
            play_step(
                "Watch its GR",
                format!(
                    "Press {} and watch GR on the Drums strip: it dips as each loud hit \
                     comes, and springs back between them.",
                    keys(Action::PlayStop)
                ),
                |now, base| redone(squeezed(now)).and(play(now, base)),
            ),
            recap(
                "A compressor evens a track out: over its Threshold, it turns the sound down \
                 by its Ratio, and GR shows how much it takes off. Drums often get one, so \
                 every hit sounds as solid as the next.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 39, Space

/// The dotted 1/8 note, as a fraction of a whole note.
const DOTTED_EIGHTH: f32 = 3.0 / 16.0;

fn short_lead_track() -> (&'static str, &'static Arc<Instrument>, Vec<Note>) {
    ("Lead", &LEAD, short_melody())
}

/// The returns, as their strips name them: the Reverb, then the Delay.
const RETURNS: [&str; 2] = ["Reverb", "Delay"];

/// The Lead's send to return `bus` (0 the Reverb, 1 the Delay) at −20 dB or over, as its
/// knob shows it, into that return heard: its fader not all the way down, where it is
/// silent. The cards leave the returns' levels alone, so any other level will do.
fn sends_to(now: &Seen, bus: usize) -> Said {
    let send = checks::track(now, "Lead")?.sends_db[bus];
    let name = RETURNS[bus];
    checks::over(&format!("Lead's {name} send"), send, -20.0, 0.5, SEND)?;
    let returns = now.project.returns();
    let level = [returns.reverb.level_db, returns.delay.level_db][bus];
    if level > RETURN_DB_RANGE.start() + 0.05 {
        return Ok(());
    }
    Err(format!(
        "The {name}'s fader is all the way down, so nothing comes back from it. Drag it up."
    )
    .into())
}

/// The Lead heard, sent to the Reverb and the Delay, both heard ([`sends_to`]).
fn sent(now: &Seen) -> Said {
    checks::audible(&now.project, checks::track(now, "Lead")?)?;
    (0..RETURNS.len()).try_for_each(|bus| sends_to(now, bus))
}

/// [`sent`], and the Delay at a dotted 1/8, its Feedback over 0 and at 50 % or under, as
/// its knob shows it, so each repeat comes back quieter.
fn timed(now: &Seen) -> Said {
    sent(now)?;
    checks::delay_note(now, DOTTED_EIGHTH, 1e-4)?;
    let feedback = now.project.returns().delay.params.feedback;
    checks::over("Delay's Feedback", feedback, 0.01, 0.005, PERCENT)?;
    checks::under("Delay's Feedback", feedback, 0.5, 0.005, PERCENT)
}

fn space() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Space",
        about: "Send the lead to the reverb and a delay in time with the beat",
        song: || {
            let mut song = looped(mix(&[drums_track(), bass_track(), short_lead_track()]));
            let mut returns = *song.returns();
            returns.delay.params.time = DelayTime::Note(0.25);
            returns.delay.params.feedback = 0.7;
            assert!(song.set_returns(returns));
            song
        },
        slug: "space",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Space",
                "A dry sound seems right in front of you. Reverb puts it in a room: a tail \
                 of echoes too close together to hear apart, dying away. Delay repeats it, \
                 each repeat quieter, like an echo off a far wall. A track's two sends, \
                 Reverb and Delay, pass some of it to the Reverb and Delay strips, which \
                 play their effect back into the mix.",
                vec![
                    example("the lead, dry", || alone(short_lead_track(), |_| {})),
                    example("with reverb", || {
                        alone(short_lead_track(), |t| t.sends_db[0] = -6.0)
                    }),
                    example("with a dotted 1/8 delay", || {
                        alone(short_lead_track(), |t| t.sends_db[1] = -6.0)
                    }),
                ],
            ),
            mixer_step(
                "Send the lead",
                "Turn the Lead's Reverb and Delay sends up to −20 dB or over: drag each \
                 knob up.",
                Spot::Sends,
                |now, _| sent(now),
            ),
            mixer_step(
                "Time the delay",
                "A delay sounds best in time with the beat. Pick the dotted 1/8, shown as \
                 1/8., from the Delay's Time menu: each repeat comes three 16ths later. \
                 Then turn its Feedback down to 50 % or under, but not to 0 %, so each \
                 repeat comes back quieter than the last.",
                Spot::Delay,
                |now, _| timed(now),
            ),
            hear_step("to hear the lead in its space.", |now, base| {
                redone(timed(now)).and(play(now, base))
            }),
            recap(
                "Reverb and delay give a sound space. Each track sends some of itself to \
                 them, and a little goes a long way. A delay timed to the beat, such as a \
                 dotted 1/8, stays in the groove.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 40, Loudness

/// The band, balanced, but quiet: the Master fader at −12 dB, and the Limiter's Ceiling
/// at the top.
fn quiet_band() -> Project {
    let song = with(band(), "Drums", |t| t.gain_db = 1.0);
    let song = with(song, "Bass", |t| t.gain_db = 1.5);
    let song = with(song, "Pad", |t| t.gain_db = -4.0);
    let mut song = looped(song);
    song.set_master_gain_db(-12.0);
    let mut master = *song.master_bus();
    master.limiter.ceiling_db = 0.0;
    assert!(song.set_master_bus(master));
    song
}

fn loudness() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Loudness",
        about: "Read the song's loudness, and bring it to about −14 LUFS",
        song: quiet_band,
        slug: "loudness",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "Loudness",
                "How loud a song sounds isn't how high its peaks go: it's how much sound \
                 there is over time. It's measured in LUFS, loudness units: −20 LUFS is \
                 quieter than −14. Many streaming services play songs at about −14 LUFS, \
                 and turn louder ones down, though it varies by service and setting. On \
                 those, a song at −14 holds its own beside the others. Listen: the same pad \
                 at −20 LUFS, then at −14.",
                vec![
                    example("at −20 LUFS", || alone(pad_track(), |t| t.gain_db = -8.0)),
                    example("at −14 LUFS", || alone(pad_track(), |t| t.gain_db = -2.0)),
                ],
            ),
            mixer_step(
                "Measure it",
                &format!(
                    "Press {} to play the song. Each time it reaches its end, the Master \
                     strip's Loudness shows how loud it was, in LUFS.",
                    keys(Action::PlayStop)
                ),
                Spot::Loudness,
                |now, _| checks::full_play(now).map(drop),
            ),
            mixer_step(
                "Set the Ceiling",
                "The Limiter's Ceiling is the highest the mix may peak. Some players go a \
                 little over as they play a file, so drag the Ceiling down to −1 dB, \
                 leaving them room.",
                Spot::Limiter,
                |now, _| ceiling(now),
            ),
            mixer_step(
                "About −14 LUFS",
                "Now drag the Master fader up until Loudness reads about −14 LUFS: between \
                 −15 and −13. Let the song go round after each change: Loudness measures it \
                 each time it reaches its end.",
                Spot::Master,
                |now, _| ceiling(now).and_then(|()| about_14_lufs(now)),
            ),
            recap(
                "Loudness, in LUFS, is how loud a song sounds over time. Bring a finished \
                 song to about −14 LUFS with the Master fader, the Limiter's Ceiling at −1 \
                 dB, and it plays at its best wherever it's streamed.",
            ),
        ],
    }
}

// ---------------------------------------------------------------------------------------
// 41, Finish and share

/// The Lead heard, and sent to the Reverb or the Delay, that return heard ([`sends_to`]):
/// else what keeps a send turned up from being heard, or what to turn up.
fn spaced(now: &Seen) -> Said {
    let lead = checks::track(now, "Lead")?;
    checks::audible(&now.project, lead)?;
    let tried: Vec<Said> = (0..RETURNS.len()).map(|bus| sends_to(now, bus)).collect();
    if tried.iter().any(Result::is_ok) {
        return Ok(());
    }
    match (0..RETURNS.len()).find(|&bus| lead.sends_db[bus] >= -20.5) {
        Some(bus) => tried[bus].clone(),
        None => Err("Turn the Lead's Reverb or Delay send up over −20 dB.".into()),
    }
}

/// Lesson 41's checklist up to its export: balance, EQ, space, and the Ceiling.
fn finished(now: &Seen) -> Said {
    balanced(now)?;
    lows_cut(now)?;
    spaced(now)?;
    ceiling(now)
}

/// An export since the step began, within −15 and −13 LUFS, as it says.
fn exported(now: &Seen, base: &Seen) -> Said {
    let lufs = now.export_loudness.filter(|_| now.exports > base.exports);
    let Some(lufs) = lufs else {
        return Err("Click File, then Export audio…, to save your song as a sound file.".into());
    };
    checks::near_lufs("export", lufs, -14.0, 1.05)
        .map_err(|said| format!("{said} Then export it again.").into())
}

fn finish_and_share() -> Lesson {
    Lesson {
        chapter: CHAPTER,
        name: "Finish and share",
        about: "Mix a song from start to end, and export it to share",
        song: || {
            let mut song = looped(with(band(), "Lead", |t| t.gain_db = -18.0));
            song.set_master_gain_db(-12.0);
            song
        },
        slug: "finish-and-share",
        page: None,
        view: View::FIRST_MUSIC,
        steps: vec![
            explain(
                "A whole mix",
                "Time to mix a song from start to end, with all you've learnt, then save it \
                 as a sound file to share. This lesson starts a new song: drums, a bass, a \
                 pad and a lead, not mixed yet. If the song you had open has changes, you're \
                 asked to save it first. The checklist: balance, EQ, space and loudness, \
                 then the export.",
                Vec::new(),
            ),
            checklist(
                "1. Balance",
                "In the Mixer, set the faders so you hear every track: none more than 12 dB \
                 under the loudest. The Lead is lost for now.",
                |now, _| balanced(now),
                None,
            ),
            checklist(
                "2. EQ",
                "Cut the lows of the Pad and the Lead: in each one's EQ, tick Low cut and \
                 drag its frequency to 150 Hz or over.",
                |now, _| balanced(now).and_then(|()| lows_cut(now)),
                None,
            ),
            checklist(
                "3. Space",
                "Send the Lead to the Reverb or the Delay: one of its sends at −20 dB or \
                 over.",
                |now, _| balanced(now).and(lows_cut(now)).and(spaced(now)),
                None,
            ),
            checklist(
                "4. Loudness",
                &format!(
                    "Press {} and bring the song to about −14 LUFS with the Master fader: \
                     between −15 and −13, with the Limiter's Ceiling at −1 dB or under.",
                    keys(Action::PlayStop)
                ),
                |now, _| finished(now).and_then(|()| about_14_lufs(now)),
                None,
            ),
            checklist(
                "5. Export",
                "Click File, then Export audio…, name your song and save it. Once it's \
                 done, the line beside the song's name, at the top, says where the file \
                 went and how loud it is.",
                |now, base| finished(now).and_then(|()| exported(now, base)),
                Some(
                    "Exported: beside the song's name, at the top, it says where your file \
                     went.",
                ),
            ),
            recap(
                "That's a finished mix: balanced, cleared with EQ, given space, brought to \
                 about −14 LUFS and exported as a file to share. That's all of Mixing: \
                 faders, pan, EQ, compression, reverb and delay, and loudness.",
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use synth_core::effects::{Compressor, CompressorCoefficients, CompressorParams};
    use synth_core::engine::{Command, key_freq};
    use synth_core::instrument::InstrumentBaker;
    use synth_core::loudness::FullPlay;
    use synth_core::offline::Offline;

    use super::*;
    use crate::lessons::Check;
    use crate::tours::Heard;

    const RATE: f32 = 48_000.0;

    /// What a song plays from bar 1 through its mix: its frames, its first track's
    /// compressor's gain reduction every 10 ms, and the most the Limiter took off, dB.
    struct Render {
        frames: Vec<[f32; 2]>,
        reductions: Vec<f32>,
        limiter_db: f32,
    }

    /// `song` played from bar 1 for `seconds`, as its export renders it.
    fn render(song: &Project, seconds: f32) -> Render {
        let mut offline = Offline::new(RATE);
        let mut baker = InstrumentBaker::new();
        let any_solo = song.any_solo();
        for (slot, track) in song.tracks().iter().enumerate() {
            let inst = Arc::new(baker.bake(&track.instrument));
            offline.send(Command::SetInstrument { slot, inst });
            let strip = track.strip(any_solo, RATE);
            offline.send(Command::SetStrip { track: slot, strip });
        }
        for (bus, params) in song.return_params(RATE).into_iter().enumerate() {
            offline.send(Command::SetReturn { bus, params });
        }
        let params = song.master_params(RATE);
        offline.send(Command::SetMaster { params });
        offline.send(Command::SetSong(Arc::new(song.compile(RATE))));
        offline.send(Command::Play);
        let mut out = Render {
            frames: Vec::new(),
            reductions: Vec::new(),
            limiter_db: 0.0,
        };
        for _ in 0..(seconds * 100.0) as usize {
            let chunk = offline.render(480);
            out.frames.extend_from_slice(chunk.as_chunks::<2>().0);
            let shared = offline.shared();
            out.reductions.push(shared.track_gain_reduction_db(0));
            out.limiter_db = out.limiter_db.max(shared.limiter_gain_reduction_db());
        }
        out
    }

    fn lufs(frames: &[[f32; 2]]) -> f32 {
        synth_core::loudness::of(frames, RATE) as f32
    }

    fn db(level: f32) -> f32 {
        20.0 * level.log10()
    }

    /// `frames` from `from` to `to` seconds.
    fn span(frames: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
        &frames[(from * RATE) as usize..(to * RATE) as usize]
    }

    /// The level of side `side` of `frames` (0 left, 1 right), dB.
    fn side_db(frames: &[[f32; 2]], side: usize) -> f32 {
        let power = frames.iter().map(|f| f[side] * f[side]).sum::<f32>();
        db((power / frames.len() as f32).sqrt())
    }

    fn peak_db(frames: &[[f32; 2]]) -> f32 {
        db(frames.iter().flatten().fold(0.0, |m, s| m.max(s.abs())))
    }

    /// The level of the left side of `frames` at `hz`, through a Hann window, dB.
    fn level_at(frames: &[[f32; 2]], hz: f64) -> f32 {
        use std::f64::consts::TAU;
        let n = frames.len() as f64;
        let step = TAU * hz / f64::from(RATE);
        let (mut re, mut im) = (0.0, 0.0);
        for (i, frame) in frames.iter().enumerate() {
            let i = i as f64;
            let windowed = f64::from(frame[0]) * (0.5 - 0.5 * (TAU * i / n).cos());
            re += windowed * (step * i).cos();
            im += windowed * (step * i).sin();
        }
        db((f64::hypot(re, im) / n) as f32)
    }

    /// The song of the Listen example `label` in lesson `name`.
    fn example_song(name: &str, label: &str) -> Project {
        let lessons = lessons();
        let lesson = lessons.iter().find(|l| l.name == name).unwrap();
        let song = (lesson.steps.iter())
            .find_map(|step| match &step.kind {
                Kind::Explain { examples } | Kind::Question { examples, .. } => {
                    examples.iter().find(|e| e.label == label).map(|e| e.song)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name} has {label}"));
        song()
    }

    /// Lesson `name`'s song, as it starts.
    fn song_of(name: &str) -> Project {
        let lessons = lessons();
        (lessons.iter().find(|l| l.name == name).unwrap().song)()
    }

    /// The check of lesson `name`'s step `heading`.
    fn check(name: &str, heading: &str) -> Check {
        let lessons = lessons();
        let lesson = lessons.iter().find(|l| l.name == name).unwrap();
        let step = lesson.steps.iter().find(|s| s.heading == heading).unwrap();
        let Kind::Do { check, .. } = step.kind else {
            panic!("{heading} is a do step");
        };
        check
    }

    #[test]
    fn every_example_plays_through_its_own_mix() {
        for lesson in lessons() {
            for step in &lesson.steps {
                if let Kind::Explain { examples } | Kind::Question { examples, .. } = &step.kind {
                    assert!(examples.iter().all(|e| e.mixed), "{}", lesson.name);
                }
            }
        }
    }

    #[test]
    fn balance_and_pan_sound_as_their_cards_and_examples_say() {
        // 35: drums loud enough to make the Limiter work hard, squashed: their peaks stand
        // less over their loudness than with room.
        let squashed = render(&example_song("Balance", "drums into the Limiter"), 4.0);
        let room = render(&example_song("Balance", "drums with room"), 4.0);
        assert!(squashed.limiter_db > 6.0, "{}", squashed.limiter_db);
        assert!(room.limiter_db < 0.05, "{}", room.limiter_db);
        let crest = |r: &Render| peak_db(&r.frames) - lufs(&r.frames);
        assert!(crest(&squashed) < crest(&room) - 3.0);
        // The song: the Limiter works, and the Lead is lost under the Drums. Turned down
        // to 0 dB, and the Lead up to −9 dB, the Limiter takes off under 1 dB, and each of
        // the three plays within 6 LU of the others.
        let start = too_loud();
        assert!(render(&start, 4.0).limiter_db > 3.0);
        let alone = |song: &Project, name: &str| {
            lufs(&render(&with(song.clone(), name, |t| t.solo = true), 4.0).frames)
        };
        assert!(alone(&start, "Drums") - alone(&start, "Lead") > 15.0);
        let set = with(with(start, "Drums", |t| t.gain_db = 0.0), "Bass", |t| {
            t.gain_db = 0.0
        });
        let set = with(set, "Lead", |t| t.gain_db = -9.0);
        assert!(render(&set, 4.0).limiter_db < ROOM_DB);
        let each = ["Drums", "Bass", "Lead"].map(|name| alone(&set, name));
        let (low, high) = (
            each.iter().copied().fold(f32::MAX, f32::min),
            each.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!(high - low < 6.0, "{each:?}");

        // 36: against the piano in the middle, the one on the left is louder on the left,
        // the one on the right on the right; the question's is on the left.
        let sides = |label: &str| {
            let frames = render(&example_song("Left and right", label), 4.0).frames;
            side_db(&frames, 0) - side_db(&frames, 1)
        };
        let middle = sides("in the middle");
        let (left, right, asked) = (
            sides("the piano on the left") - middle,
            sides("on the right") - middle,
            sides("the piano") - middle,
        );
        assert!(left > 10.0 && right < -10.0, "{left}, {right}");
        assert!((3.0..10.0).contains(&asked), "L50: {asked}");
    }

    #[test]
    fn eq_and_compression_sound_as_their_cards_and_examples_say() {
        // 37: the Low cut at 150 Hz takes C3, under it, down 3 dB or more, and leaves E4
        // be; the dip at 1 kHz takes E4's third harmonic down, and leaves C3 be.
        let lesson = "EQ: room for each sound";
        let chord = |label| render(&example_song(lesson, label), 2.0).frames;
        let (pad, cut, dipped) = (
            chord("the pad"),
            chord("its lows cut at 150 Hz"),
            chord("dipped 6 dB at 1 kHz"),
        );
        let at = |frames: &[[f32; 2]], hz| level_at(span(frames, 0.5, 1.5), hz);
        let (c3, e4) = (key_freq(C3), key_freq(E4));
        assert!(c3 < 150.0 && e4 > 300.0);
        assert!(at(&pad, c3) - at(&cut, c3) > 3.0);
        assert!((at(&pad, e4) - at(&cut, e4)).abs() < 1.0);
        assert!(at(&pad, 3.0 * e4) - at(&dipped, 3.0 * e4) > 4.0);
        assert!((at(&pad, c3) - at(&dipped, c3)).abs() < 1.0);
        // The lead plays around 600 to 900 Hz, between the Peak's 300 and 2000 Hz.
        for note in melody() {
            let hz = key_freq(note.key);
            assert!((580.0..900.0).contains(&hz), "{hz}");
        }

        // 38: compressed, the drums' loud hits come down nearer the soft ones, GR showing
        // 6 dB or more.
        let lesson = "Compression";
        let plain = render(&example_song(lesson, "drums as played"), 4.0);
        let squeezed = render(&example_song(lesson, "drums compressed"), 4.0);
        let most = |r: &Render| r.reductions.iter().copied().fold(0.0, f32::max);
        assert_eq!(most(&plain), 0.0);
        assert!(most(&squeezed) > 6.0, "{}", most(&squeezed));
        // Each bar's loud hits, on steps 1, 5, 9 and 13, over its soft ones: their levels
        // over the 16th each starts.
        let gap = |r: &Render| {
            let hits = |steps: &[u32]| {
                let step = 15.0 / BPM as f32;
                let levels: Vec<f32> = (0..BARS * 16)
                    .filter(|s| steps.contains(&(s % 16)))
                    .map(|s| side_db(span(&r.frames, s as f32 * step, (s + 1) as f32 * step), 0))
                    .collect();
                levels.iter().sum::<f32>() / levels.len() as f32
            };
            hits(&[0, 4, 8, 12]) - hits(&[7, 10, 15])
        };
        assert!(
            gap(&squeezed) < gap(&plain) - 3.0,
            "{} {}",
            gap(&squeezed),
            gap(&plain)
        );
        // The lesson's drums, at a Threshold of −15 dB and 4:1: GR dips as the loud hits
        // come, and springs back between them.
        let set = with(song_of(lesson), "Drums", |t| {
            t.compressor.on = true;
            t.compressor.params.threshold_db = -15.0;
            t.compressor.params.ratio = 4.0;
        });
        let set = render(&set, 4.0);
        assert!(most(&set) > 3.0, "{}", most(&set));
        // Just before each beat, 20 ms ahead of its loud hit, it has let go of the most
        // part of it.
        let before: Vec<f32> = (1..BARS as usize * 4)
            .map(|beat| set.reductions[beat * 50 - 2])
            .collect();
        let back = before.iter().sum::<f32>() / before.len() as f32;
        assert!(back < most(&set) / 3.0, "{back} against {}", most(&set));
        // At 4:1, a level 4 dB over the Threshold comes out 1 dB over.
        let params = CompressorParams {
            threshold_db: -20.0,
            ratio: 4.0,
            ..CompressorParams::default()
        };
        let mut compressor = Compressor::new(RATE, CompressorCoefficients::new(params, RATE));
        let level = 10_f32.powf(-16.0 / 20.0);
        let (mut left, mut right) = (vec![level; 48_000], vec![level; 48_000]);
        compressor.process(&mut left, &mut right);
        assert!(
            (db(left[47_999]) + 19.0).abs() < 0.05,
            "{}",
            db(left[47_999])
        );
    }

    #[test]
    fn space_and_loudness_sound_as_their_cards_and_examples_say() {
        // 39: the lead's first note, E5, ends 0.25 s in. Dry, nothing sounds at its pitch
        // from 0.38 to 0.48 s; the dotted 1/8 delay repeats it there, 0.375 s after it
        // began, three 16ths at 120 BPM.
        let lesson = "Space";
        let dry = render(&example_song(lesson, "the lead, dry"), 5.0).frames;
        let wet = render(&example_song(lesson, "with reverb"), 5.0).frames;
        let echo = render(&example_song(lesson, "with a dotted 1/8 delay"), 5.0).frames;
        assert_eq!(
            DOTTED_EIGHTH * 4.0 * 60.0 / BPM as f32,
            3.0 * 15.0 / BPM as f32
        );
        let e5 = key_freq(E5);
        let at = |frames: &[[f32; 2]], from: f32| level_at(span(frames, from, from + 0.1), e5);
        assert!(at(&echo, 0.38) - at(&dry, 0.38) > 20.0);
        // The reverb's tail rings on after the last note, D5, ends at 3.5 s.
        let tail = |frames: &[[f32; 2]]| side_db(span(frames, 3.7, 4.2), 0);
        assert!(
            tail(&wet) - tail(&dry) > 20.0,
            "{} {}",
            tail(&wet),
            tail(&dry)
        );
        // Each repeat is quieter: with Feedback under 50 %, the second 5 dB or more under
        // the first, so they die away soon; at the lesson's 70 %, by about the delay's own
        // 3.1 dB (20·log10 0.7), so they pile up. Measured: 2.8 dB, the lead's other notes
        // adding a little at E5 to the second.
        let repeats = |feedback: f32| {
            let mut song = example_song(lesson, "with a dotted 1/8 delay");
            let mut returns = *song.returns();
            returns.delay.params.feedback = feedback;
            assert!(song.set_returns(returns));
            let frames = render(&song, 2.0).frames;
            at(&frames, 0.38) - at(&frames, 0.76)
        };
        assert!(repeats(0.45) > 5.0, "{}", repeats(0.45));
        assert!(repeats(0.7) < 3.5, "{}", repeats(0.7));

        // 40: the examples are at −20 and −14 LUFS.
        let lesson = "Loudness";
        for (label, want) in [("at −20 LUFS", -20.0), ("at −14 LUFS", -14.0)] {
            let heard = lufs(&render(&example_song(lesson, label), 4.0).frames);
            assert!((heard - want).abs() < 0.3, "{label}: {heard}");
        }
        // The song starts far under −15 LUFS; the Master fader brings it to −14 within
        // its range, and the Ceiling at −1 dB keeps its peaks there.
        let start = song_of(lesson);
        let quiet = lufs(&render(&start, 4.0).frames);
        assert!(quiet < -20.0, "{quiet}");
        let mut set = start.clone();
        set.set_master_gain_db(start.master_gain_db() - 14.0 - quiet);
        assert!(set.master_gain_db() < 12.0);
        let mut master = *set.master_bus();
        master.limiter.ceiling_db = -1.0;
        assert!(set.set_master_bus(master));
        let heard = render(&set, 4.0);
        assert!((lufs(&heard.frames) + 14.0).abs() < 0.5);
        assert!(peak_db(&heard.frames) < -0.99, "{}", peak_db(&heard.frames));
    }

    /// What a check sees of `song`, its first track selected.
    fn seen(song: Project) -> Seen<'static> {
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
            saves: 0,
            saved: None,
            sevenths: false,
        }
    }

    /// What a check sees of `song` after a full play at `lufs`, the Limiter taking off
    /// `limiter_db`.
    fn played(song: Project, lufs: f64, limiter_db: f32) -> Seen<'static> {
        Seen {
            last_play: Some(FullPlay { lufs, limiter_db }),
            ..seen(song)
        }
    }

    fn said(result: Said) -> String {
        result.expect_err("it fails").into_owned()
    }

    #[test]
    fn balance_and_pan_ask_for_what_their_cards_say() {
        let hear = check("Balance", "Hear the mix");
        let start = too_loud();
        let now = seen(start.clone());
        assert_eq!(said(hear(&now, &now)), "Play the whole song to measure it.");
        let now = played(start.clone(), -13.1, 4.6);
        assert_eq!(hear(&now, &now), Ok(()));
        let set = check("Balance", "Set the faders");
        assert_eq!(
            said(set(&now, &now)),
            "The Lead track is 24.0 dB under the Drums track. Turn the Lead up, or the \
             Drums down."
        );
        // The Drums turned all the way down drop out instead; so do all three, though
        // none is under another and the Limiter rests.
        let lost = with(start.clone(), "Drums", |t| t.gain_db = -60.0);
        let now = played(lost, -20.0, 0.0);
        let down = "The Drums track's fader is all the way down. Turn the Drums up.";
        assert_eq!(said(set(&now, &now)), down);
        let silent = (["Drums", "Bass", "Lead"].into_iter()).fold(start.clone(), |song, name| {
            with(song, name, |t| t.gain_db = -60.0)
        });
        let now = played(silent, -70.0, 0.0);
        assert_eq!(said(set(&now, &now)), down);
        // A little up off the bottom, as the fader shows it, is up.
        let lifted = with(start.clone(), "Lead", |t| t.gain_db = -59.94);
        let now = played(lifted, -20.0, 0.0);
        assert_eq!(
            said(set(&now, &now)),
            "The Lead track is 65.9 dB under the Drums track. Turn the Lead up, or the Drums \
             down."
        );
        // 12 dB under, as the faders show it, comes through; the mix is measured again.
        let up = with(start.clone(), "Lead", |t| t.gain_db = -6.04);
        let now = seen(up.clone());
        assert_eq!(said(set(&now, &now)), "Play the whole song to measure it.");
        let now = played(up.clone(), -12.0, 4.6);
        assert_eq!(
            said(set(&now, &now)),
            "The Limiter took off 4.6 dB in the last full play. Turn the faders down, and \
             let the song go round again."
        );
        let now = played(up.clone(), -16.0, 0.8);
        assert_eq!(set(&now, &now), Ok(()));
        let muted = played(with(up, "Bass", |t| t.mute = true), -16.0, 0.8);
        assert_eq!(
            said(set(&muted, &muted)),
            "The Bass track is muted. Click its M to hear it."
        );

        // 36: one left and one right, of the Keys and the Lead; the Bass doesn't count.
        let spread = check("Left and right", "Spread them");
        let start = song_of("Left and right");
        let pan = |song: &Project, name: &str, pan: f32| with(song.clone(), name, |t| t.pan = pan);
        let now = seen(start.clone());
        assert_eq!(
            said(spread(&now, &now)),
            "Nothing sits on the left yet. Turn the Keys or the Lead left, to L30 or further."
        );
        let both_left = pan(&pan(&start, "Keys", -0.3), "Lead", -0.5);
        let now = seen(both_left.clone());
        assert_eq!(
            said(spread(&now, &now)),
            "Nothing sits on the right yet. Turn the Keys or the Lead right, to R30 or \
             further."
        );
        let apart = pan(&both_left, "Lead", 0.296);
        let now = seen(apart.clone());
        assert_eq!(spread(&now, &now), Ok(()), "R30, as the knob shows it");
        let muted = with(apart.clone(), "Lead", |t| t.mute = true);
        let now = seen(muted);
        assert_eq!(
            said(spread(&now, &now)),
            "The Lead track is muted. Click its M to hear it."
        );
        let middle = check("Left and right", "Low in the middle");
        let now = seen(apart.clone());
        assert_eq!(
            said(middle(&now, &now)),
            "The Bass's pan is at R40. Turn it to C."
        );
        let now = seen(pan(&pan(&apart, "Bass", 0.104), "Drums", -0.2));
        assert_eq!(
            said(middle(&now, &now)),
            "The Drums' pan is at L20. Turn it to C."
        );
        let now = seen(pan(&apart, "Bass", 0.104));
        assert_eq!(middle(&now, &now), Ok(()), "R10, as the knob shows it");
        // The Keys and the Lead soloed: the Bass and the Drums, in the middle, are silent.
        let soloed = (["Keys", "Lead"].into_iter()).fold(pan(&apart, "Bass", 0.0), |song, name| {
            with(song, name, |t| t.solo = true)
        });
        let now = seen(soloed);
        assert_eq!(spread(&now, &now), Ok(()));
        assert_eq!(
            said(middle(&now, &now)),
            "The Bass track is silent while another is soloed. Click that track's S to hear \
             them all."
        );
    }

    #[test]
    fn eq_compression_and_space_ask_for_what_their_cards_say() {
        let lesson = "EQ: room for each sound";
        let lows = check(lesson, "Cut the lows");
        let start = song_of(lesson);
        let now = seen(start.clone());
        assert_eq!(
            said(lows(&now, &now)),
            "The Pad EQ's Low cut is off. Click its EQ and tick Low cut."
        );
        let cut = |song: &Project, name: &str, hz: f32| {
            with(song.clone(), name, |t| {
                t.eq.low_cut.on = true;
                t.eq.low_cut.freq_hz = hz;
            })
        };
        let now = seen(cut(&start, "Pad", 80.0));
        assert_eq!(
            said(lows(&now, &now)),
            "The Pad's Low cut is at 80 Hz. Turn it up over 150 Hz."
        );
        let now = seen(cut(&start, "Pad", 150.0));
        assert_eq!(
            said(lows(&now, &now)),
            "The Lead EQ's Low cut is off. Click its EQ and tick Low cut."
        );
        let both = cut(&cut(&start, "Pad", 149.6), "Lead", 300.0);
        let now = seen(both.clone());
        assert_eq!(lows(&now, &now), Ok(()), "150 Hz, as the slider shows it");
        let off = seen(with(both.clone(), "Pad", |t| t.eq.on = false));
        assert_eq!(said(lows(&off, &off)), "The Pad EQ is off. Switch it on.");
        let dip = check(lesson, "Dip the clash");
        assert_eq!(
            said(dip(&now, &now)),
            "The Pad's Peak gain is at 0.0 dB. Turn it down under −3.0 dB."
        );
        let peak = |hz: f32| {
            seen(with(both.clone(), "Pad", |t| {
                t.eq.peak.gain_db = -3.04;
                t.eq.peak.freq_hz = hz;
            }))
        };
        let low = peak(80.0);
        assert_eq!(
            said(dip(&low, &low)),
            "The Pad's Peak frequency is at 80 Hz. Turn it up over 300 Hz."
        );
        let high = peak(5_000.0);
        assert_eq!(
            said(dip(&high, &high)),
            "The Pad's Peak frequency is at 5.0 kHz. Turn it down under 2.0 kHz."
        );
        let at = peak(1_000.0);
        assert_eq!(dip(&at, &at), Ok(()));

        let lesson = "Compression";
        let start = song_of(lesson);
        let on = check(lesson, "Switch it on");
        let now = seen(start.clone());
        assert_eq!(
            said(on(&now, &now)),
            "The Drums compressor is off. Switch it on."
        );
        let set = check(lesson, "Set it");
        let switched = with(start, "Drums", |t| t.compressor.on = true);
        let now = seen(switched.clone());
        assert_eq!(on(&now, &now), Ok(()));
        assert_eq!(
            said(set(&now, &now)),
            "The Drums' Threshold is at −6.0 dB. Turn it down under −15.0 dB."
        );
        let lower = with(switched, "Drums", |t| {
            t.compressor.params.threshold_db = -15.0
        });
        let now = seen(lower.clone());
        assert_eq!(
            said(set(&now, &now)),
            "The Drums' Ratio is at 2.0:1. Turn it up over 4.0:1."
        );
        let squeezed = with(lower, "Drums", |t| t.compressor.params.ratio = 3.96);
        let now = seen(squeezed.clone());
        assert_eq!(set(&now, &now), Ok(()), "4.0:1, as the slider shows it");
        // Make-up turned up hands back what it took off, and more.
        let now = seen(with(squeezed, "Drums", |t| {
            t.compressor.params.makeup_db = 24.0
        }));
        assert_eq!(
            said(set(&now, &now)),
            "The Drums' Make-up gain is at +24.0 dB. Set it to 0.0 dB."
        );

        let lesson = "Space";
        let start = song_of(lesson);
        let send = check(lesson, "Send the lead");
        let now = seen(start.clone());
        assert_eq!(
            said(send(&now, &now)),
            "The Lead's Reverb send is at −∞ dB. Turn it up over −20 dB."
        );
        let reverb = with(start, "Lead", |t| t.sends_db[0] = -20.4);
        let now = seen(reverb.clone());
        assert_eq!(
            said(send(&now, &now)),
            "The Lead's Delay send is at −∞ dB. Turn it up over −20 dB."
        );
        let sent = with(reverb, "Lead", |t| t.sends_db[1] = -12.0);
        let now = seen(sent.clone());
        assert_eq!(send(&now, &now), Ok(()), "−20 dB, as the knob shows it");
        // A send into a return turned all the way down isn't heard, nor a muted Lead's;
        // a return turned down but not off is.
        let delay_at = |db: f32| {
            let mut song = sent.clone();
            let mut returns = *song.returns();
            returns.delay.level_db = db;
            assert!(song.set_returns(returns));
            seen(song)
        };
        let now = delay_at(-60.0);
        assert_eq!(
            said(send(&now, &now)),
            "The Delay's fader is all the way down, so nothing comes back from it. Drag it up."
        );
        let now = delay_at(-21.0);
        assert_eq!(send(&now, &now), Ok(()));
        let now = seen(with(sent.clone(), "Lead", |t| t.mute = true));
        assert_eq!(
            said(send(&now, &now)),
            "The Lead track is muted. Click its M to hear it."
        );
        let now = seen(sent.clone());
        let time = check(lesson, "Time the delay");
        assert_eq!(
            said(time(&now, &now)),
            "The Delay's Time is 1/4. Pick a dotted 1/8 from its menu."
        );
        let delay = |time, feedback| {
            let mut song = sent.clone();
            let mut returns = *song.returns();
            returns.delay.params.time = time;
            returns.delay.params.feedback = feedback;
            assert!(song.set_returns(returns));
            seen(song)
        };
        let now = delay(DelayTime::Ms(375.0), 0.3);
        assert_eq!(
            said(time(&now, &now)),
            "The Delay's Time is in ms. Click Note, then pick a dotted 1/8."
        );
        let now = delay(DelayTime::Note(DOTTED_EIGHTH), 0.7);
        assert_eq!(
            said(time(&now, &now)),
            "The Delay's Feedback is at 70 %. Turn it down under 50 %."
        );
        let now = delay(DelayTime::Note(DOTTED_EIGHTH), 0.5);
        assert_eq!(time(&now, &now), Ok(()));
        // No Feedback: one repeat, none getting quieter.
        let now = delay(DelayTime::Note(DOTTED_EIGHTH), 0.0);
        assert_eq!(
            said(time(&now, &now)),
            "The Delay's Feedback is at 0 %. Turn it up over 1 %."
        );
    }

    #[test]
    fn loudness_and_the_last_checklist_ask_for_what_their_cards_say() {
        let lesson = "Loudness";
        let start = song_of(lesson);
        let measure = check(lesson, "Measure it");
        let mut now = seen(start.clone());
        assert_eq!(
            said(measure(&now, &now)),
            "Play the whole song to measure it."
        );
        now.playing = true;
        assert_eq!(
            said(measure(&now, &now)),
            "Let it play to the end to measure it."
        );
        let ceiling = check(lesson, "Set the Ceiling");
        assert_eq!(
            said(ceiling(&now, &now)),
            "The Limiter's Ceiling is at 0.0 dB. Turn it down under −1.0 dB."
        );
        let target = check(lesson, "About −14 LUFS");
        let now = played(start.clone(), -15.0, 0.0);
        assert_eq!(said(target(&now, &now)), said(ceiling(&now, &now)));
        let mut low = start.clone();
        let mut master = *low.master_bus();
        master.limiter.ceiling_db = -1.0;
        assert!(low.set_master_bus(master));
        let now = seen(low.clone());
        assert_eq!(
            said(target(&now, &now)),
            "Play the whole song to measure it."
        );
        let now = played(low.clone(), -23.4, 0.0);
        assert_eq!(
            said(target(&now, &now)),
            "The song's loudness is at −23.4 LUFS. Bring it to −14.0 LUFS."
        );
        let now = played(low.clone(), -15.06, 0.0);
        assert!(target(&now, &now).is_err());
        for lufs in [-15.04, -12.96] {
            let now = played(low.clone(), lufs, 3.0);
            assert_eq!(
                target(&now, &now),
                Ok(()),
                "{lufs} shows within −15 and −13"
            );
        }

        let lesson = "Finish and share";
        let start = song_of(lesson);
        let balance = check(lesson, "1. Balance");
        let now = seen(start.clone());
        assert_eq!(
            said(balance(&now, &now)),
            "The Lead track is 18.0 dB under the Drums track. Turn the Lead up, or the \
             Drums down."
        );
        let space = check(lesson, "3. Space");
        let mixed = with(start, "Lead", |t| {
            t.gain_db = -6.0;
            t.eq.low_cut.on = true;
            t.eq.low_cut.freq_hz = 150.0;
        });
        let mixed = with(mixed, "Pad", |t| {
            t.eq.low_cut.on = true;
            t.eq.low_cut.freq_hz = 200.0;
        });
        let now = seen(mixed.clone());
        assert_eq!(
            said(space(&now, &now)),
            "Turn the Lead's Reverb or Delay send up over −20 dB."
        );
        let mut mixed = with(mixed, "Lead", |t| t.sends_db[1] = -20.0);
        let now = seen(mixed.clone());
        assert_eq!(space(&now, &now), Ok(()), "the Delay alone will do");
        let mut unheard = mixed.clone();
        let mut returns = *unheard.returns();
        returns.delay.level_db = -60.0;
        assert!(unheard.set_returns(returns));
        let now = seen(unheard);
        assert_eq!(
            said(space(&now, &now)),
            "The Delay's fader is all the way down, so nothing comes back from it. Drag it up."
        );
        let mut master = *mixed.master_bus();
        master.limiter.ceiling_db = -1.0;
        assert!(mixed.set_master_bus(master));
        let export = check(lesson, "5. Export");
        let base = Seen {
            exports: 1,
            export_loudness: Some(-14.0),
            ..seen(mixed.clone())
        };
        assert_eq!(
            said(export(&base, &base)),
            "Click File, then Export audio…, to save your song as a sound file.",
            "an export before the step doesn't count"
        );
        let exported = |lufs| Seen {
            exports: 2,
            export_loudness: Some(lufs),
            ..seen(mixed.clone())
        };
        assert_eq!(
            said(export(&exported(-19.2), &base)),
            "The export is at −19.2 LUFS. Bring it to −14.0 LUFS. Then export it again."
        );
        assert_eq!(export(&exported(-14.3), &base), Ok(()));
    }
}
