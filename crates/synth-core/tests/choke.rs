//! Choke groups (T6.5): a note in a group fades its track's other voices in that group to
//! silence over 5 ms, and leaves every other voice alone.

use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::Command;
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::InstrumentBaker;
use synth_core::instrument::{Instrument, Sound, Zone};
use synth_core::offline::Offline;
use synth_core::song::{BAR, Note, PPQ, Project, Track};

const SR: f32 = 48_000.0;
/// 5 ms.
const FADE: usize = 240;
/// How far the mix may be from the expected one, against a voice's peak of about 0.03
/// (measured: 2e-8, rounding).
const TOLERANCE: f32 = 1e-6;

/// A sine held at full level, with keys up to 63 in choke group 1 and the rest in group 2,
/// or in none without `chokes`.
fn kit(chokes: bool) -> Instrument {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.1, 1.0)],
        vec![Interp::Linear],
    )
    .unwrap();
    sound.amp = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
    let zone = |keys, group| Zone {
        keys,
        choke: chokes.then_some(group),
        ..Zone::everywhere(sound.clone())
    };
    let mut inst =
        Instrument::from_zones("Kit", vec![zone((0, 63), 1), zone((64, 127), 2)]).unwrap();
    inst.gain = 0.05;
    inst
}

/// A note on a track: a song note, or an audition on the track's slot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Song,
    Audition,
}

/// Where the choking note starts: a beat in, in samples.
fn choke_at() -> usize {
    Project::default().tempo().map(SR).sample(PPQ) as usize
}

/// Renders tracks 0 and 1 playing `kit(chokes)`, all notes at velocity 0.8. Track 0 holds
/// key 48 (group 1) as a `target` from the start; with `others`, it also holds key 72
/// (group 2) as a song note, and track 1 holds key 48 (group 1) as a song note and key 80
/// (group 2) as an audition. The `choker`, key 55 (group 1) on track 0, starts a beat in.
/// Returns the interleaved mix and the voices sounding at the end.
fn render(chokes: bool, others: bool, target: Kind, choker: Option<Kind>) -> (Vec<f32>, u32) {
    let mut project = Project::default();
    project.add_track(Track::new("Kit", kit(chokes))).unwrap();
    let mut offline = Offline::new(SR);
    for slot in 0..2 {
        let inst = Arc::new(InstrumentBaker::new().bake(&kit(chokes)));
        offline.send(Command::SetInstrument { slot, inst });
    }
    let mut play = |kind, track: usize, start, key| match kind {
        Kind::Song => {
            let note = Note::new(start, 4 * BAR, key);
            project.track_mut(track).unwrap().add_note(note).unwrap();
        }
        // Auditions start when sent: these at the start, the choker a beat in.
        Kind::Audition if start == 0 => offline.send(Command::NoteOn {
            slot: track,
            key,
            vel: 0.8,
        }),
        Kind::Audition => {}
    };
    play(target, 0, 0, 48);
    if others {
        play(Kind::Song, 0, 0, 72);
        play(Kind::Song, 1, 0, 48);
        play(Kind::Audition, 1, 0, 80);
    }
    if let Some(choker) = choker {
        play(choker, 0, PPQ, 55);
    }
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::Play);
    let mut out = offline.render(choke_at());
    if choker == Some(Kind::Audition) {
        offline.send(Command::NoteOn {
            slot: 0,
            key: 55,
            vel: 0.8,
        });
    }
    out.extend(offline.render(4 * FADE));
    (out, offline.active_voices())
}

#[test]
fn a_choke_fades_its_groups_voices_on_the_track_in_5_ms_and_leaves_the_rest() {
    // The mix comes out the limiter's look-ahead late.
    let at = choke_at() + Offline::new(SR).latency();
    for target in [Kind::Song, Kind::Audition] {
        // The voice to be choked, alone and never choked.
        let (choked, _) = render(false, false, target, None);
        let loudest = choked[2 * at..2 * (at + FADE)]
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(loudest > 0.02, "the choked voice sounds through the fade");
        for choker in [Kind::Song, Kind::Audition] {
            let (with, sounding) = render(true, true, target, Some(choker));
            let (without, sounding_without) = render(false, true, target, Some(choker));
            // With chokes, the mix is the one without, less the choked voice times a gain
            // falling by the same step each sample from 1 at the choking note-on to 0 5 ms
            // on.
            let mix = with.iter().zip(&without).zip(&choked);
            for (i, ((with, without), choked)) in mix.enumerate() {
                let frame = i / 2;
                let gain = 1.0 - (frame.saturating_sub(at) as f32 / FADE as f32).min(1.0);
                let expected = without - (1.0 - gain) * choked;
                assert!(
                    (with - expected).abs() < TOLERANCE,
                    "a {choker:?} choking a {target:?}, frame {frame}: {with}, not {expected}"
                );
            }
            // The choked voice is free: 5 sound without chokes, 4 with.
            assert_eq!((sounding_without, sounding), (5, 4));
        }
    }
}
