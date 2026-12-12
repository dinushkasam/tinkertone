//! The sequencer plays a song's notes on their exact samples (T2.3). The output comes the
//! limiter's look-ahead later, which the tests allow for with [`heard`].

mod common;

use std::sync::{Arc, LazyLock};

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::Command;
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    FilterMode, Instrument, InstrumentBaker, NoiseFilter, NoiseLayer, Sound,
};
use synth_core::offline::Offline;
use synth_core::song::{BAR, Note, PPQ, Project};
use synth_core::tempo::Tempo;

const SR: f32 = 44_100.0;

/// The limiter's look-ahead at [`SR`], in samples.
static LATENCY: LazyLock<usize> = LazyLock::new(|| Offline::new(SR).latency());

/// Where the engine's sample `sample` comes out.
fn heard(sample: usize) -> usize {
    sample + *LATENCY
}

fn linear(points: &[(f32, f32)]) -> Curve {
    Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap()
}

/// Sounds from a note's very first sample: a triangle starting at its peak, an instant
/// attack, and a 1 ms release.
fn click() -> Instrument {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = linear(&[(0.0, 1.0), (0.5, -1.0), (1.0, 1.0)]).into();
    sound.amp = Envelope::new(
        linear(&[(0.0, 1.0), (0.001, 1.0), (0.002, 0.0)]),
        Some(Sustain::Point(1)),
    )
    .unwrap();
    Instrument::new("Click", sound)
}

/// Two keyframes, a morph and a noise layer: anything that could notice a change.
fn rich() -> Instrument {
    let mut sound = Sound::init();
    sound.push_wave(Curve::square()).unwrap();
    sound.morph = Envelope::new(linear(&[(0.0, 0.0), (0.3, 1.0)]), None).unwrap();
    sound.noise = Some(NoiseLayer::single(
        Envelope::new(
            linear(&[(0.0, 0.0), (0.02, 0.4), (0.1, 0.0)]),
            Some(Sustain::Point(1)),
        )
        .unwrap(),
        NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 2_000.0,
            q: 1.0,
        },
    ));
    Instrument::new("Rich", sound)
}

/// One track playing `inst` at 173 BPM, where a beat is 15 294.8 samples.
fn project(inst: Instrument, notes: &[(u32, u32, u8)]) -> Project {
    let mut p = Project::default();
    assert!(p.set_tempo(0, 173.0));
    let track = p.track_mut(0).unwrap();
    track.instrument = Arc::new(inst);
    for &(start, len, key) in notes {
        track.add_note(Note::new(start, len, key)).unwrap();
    }
    p
}

/// The sample where `tick` falls at 173 BPM.
fn at(tick: u32) -> usize {
    Tempo::new(173.0).map(SR).sample(tick) as usize
}

/// An offline engine with `p`'s instrument, song and loop, playing.
fn playing(p: &Project) -> Offline {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&p.tracks()[0].instrument)),
    });
    offline.send(Command::SetSong(Arc::new(p.compile(SR))));
    offline.send(Command::SetLoop(p.loop_samples(SR)));
    offline.send(Command::Play);
    offline
}

/// The left channel of `frames` more frames, rendered `buffer` frames at a time.
fn render_in(offline: &mut Offline, frames: usize, buffer: usize) -> Vec<f32> {
    let mut left = Vec::with_capacity(frames);
    while left.len() < frames {
        let out = offline.render((frames - left.len()).min(buffer));
        left.extend(out.as_chunks::<2>().0.iter().map(|[l, _]| *l));
    }
    left
}

/// In buffers of 100 frames: not a whole number of 32-frame blocks.
fn render(offline: &mut Offline, frames: usize) -> Vec<f32> {
    render_in(offline, frames, 100)
}

/// Whether the note at sample `first` starts there, after silence, as heard.
fn starts_at(out: &[f32], first: usize) -> bool {
    let first = heard(first);
    out[first] != 0.0 && out[first - 1] == 0.0
}

#[test]
fn notes_start_on_their_exact_sample() {
    let ticks = [0, 500, 961, 1_999, BAR + 333, 3 * BAR + 1];
    let p = project(click(), &ticks.map(|t| (t, 10, 69)));
    let out = render(&mut playing(&p), at(3 * BAR + 1) + 1_000);
    for tick in ticks {
        assert!(starts_at(&out, at(tick)), "tick {tick}");
    }
}

#[test]
fn a_loop_wraps_on_its_exact_end_sample() {
    let mut p = project(click(), &[(0, 10, 69), (BAR / 2, 10, 72)]);
    assert!(p.set_loop_range(Some((0, BAR))));
    // 61 179 samples: not a whole number of blocks.
    let len = at(BAR);
    let mut offline = playing(&p);
    let out = render(&mut offline, 2 * len + len / 2 + 1_000);
    for pass in 0..3 {
        assert!(starts_at(&out, pass * len), "pass {pass}");
        assert!(starts_at(&out, pass * len + at(BAR / 2)), "pass {pass}");
    }
    assert_eq!(offline.playhead(), (len / 2 + 1_000) as u64);
}

#[test]
fn swapping_in_an_identical_song_mid_render_changes_nothing() {
    let mut p = project(
        rich(),
        &[
            (0, PPQ, 60),
            (0, PPQ / 2, 64),
            (PPQ / 3, 2 * PPQ, 67),
            // At 120 BPM, tick 192 is sample 4 410: the start of buffer 10.
            (192, PPQ, 72),
            (2 * PPQ, BAR, 55),
        ],
    );
    assert!(p.set_tempo(0, 120.0));
    assert!(p.set_loop_range(Some((0, 2 * BAR))));
    let render_swapping_at = |swaps: &[usize]| {
        let mut offline = playing(&p);
        let mut left = Vec::new();
        // 4.4 s in 10 ms buffers: past the 4 s loop end.
        for buffer in 0..440 {
            if swaps.contains(&buffer) {
                offline.send(Command::SetSong(Arc::new(p.compile(SR))));
            }
            left.extend(render_in(&mut offline, 441, 441));
        }
        left
    };
    let plain = render_swapping_at(&[]);
    let swapped = render_swapping_at(&[1, 2, 10, 57, 141, 142, 400, 439]);
    assert!(plain.iter().any(|&s| s != 0.0));
    assert!(plain == swapped, "the swaps changed the output");
}

#[test]
fn stop_releases_the_song_notes_and_keeps_the_playhead() {
    // Init releases over 100 ms.
    let p = project(Instrument::init(), &[(0, 4 * BAR, 69)]);
    let mut offline = playing(&p);
    render(&mut offline, 22_050);
    offline.send(Command::Stop);
    let tail = render(&mut offline, 22_050);
    assert_eq!(offline.playhead(), 22_050);
    assert_eq!(offline.active_voices(), 0);
    assert!(common::rms(&tail[..441]) > 0.01, "the release rings");
    assert!(tail[heard(4_500)..].iter().all(|&s| s == 0.0));
    // Playing on from there: the note started in the past, so nothing sounds.
    offline.send(Command::Play);
    let after = render(&mut offline, 4_410);
    assert!(after.iter().all(|&s| s == 0.0));
    assert_eq!(offline.playhead(), 22_050 + 4_410);
}

#[test]
fn a_note_lets_go_after_its_length_even_when_its_song_is_replaced() {
    let p = project(Instrument::init(), &[(0, PPQ, 69)]);
    let mut offline = playing(&p);
    render(&mut offline, 4_410);
    offline.send(Command::SetSong(Arc::new(Project::default().compile(SR))));
    render(&mut offline, at(PPQ) - 4_410 - 100);
    assert_eq!(offline.active_voices(), 1, "still held");
    // The note's end, the 100 ms release and a block's slack.
    render(&mut offline, 100 + 4_410 + 64);
    assert_eq!(offline.active_voices(), 0);
}

#[test]
fn a_note_added_while_looping_plays_on_the_next_pass() {
    let mut p = project(click(), &[(0, 10, 69)]);
    assert!(p.set_loop_range(Some((0, 4 * BAR))));
    let len = at(4 * BAR);
    let mut offline = playing(&p);
    // Half way through the first pass, a note goes in on beat 2, behind the playhead.
    render(&mut offline, len / 2);
    p.track_mut(0)
        .unwrap()
        .add_note(Note::new(PPQ, 10, 72))
        .unwrap();
    offline.send(Command::SetSong(Arc::new(p.compile(SR))));
    let rest = render(&mut offline, len - len / 2 + len);
    let second_pass = len - len / 2;
    assert!(rest[..heard(second_pass)].iter().all(|&s| s == 0.0));
    assert!(starts_at(&rest, second_pass));
    assert!(starts_at(&rest, second_pass + at(PPQ)));
}

#[test]
fn a_playhead_at_or_past_the_loop_end_jumps_to_the_loop_start() {
    let mut p = project(click(), &[(0, 10, 69)]);
    assert!(p.set_loop_range(Some((0, 4 * BAR))));
    let mut offline = playing(&p);
    render(&mut offline, at(3 * BAR));
    // The loop shrinks to two bars, behind the playhead: playback goes back to its start.
    offline.send(Command::SetLoop(Some((0, at(2 * BAR) as u64))));
    let out = render(&mut offline, 1_000);
    assert!(starts_at(&out, 0));
    assert_eq!(offline.playhead(), 1_000);
    // Seeking onto the loop end does the same.
    offline.send(Command::Seek(at(2 * BAR) as u64));
    let out = render(&mut offline, 1_000);
    assert!(starts_at(&out, 0));
    assert_eq!(offline.playhead(), 1_000);
}

#[test]
fn seeking_plays_from_the_new_position() {
    let p = project(click(), &[(0, 10, 69), (BAR, 10, 72)]);
    let mut offline = playing(&p);
    offline.send(Command::Seek((at(BAR) - 50) as u64));
    let out = render(&mut offline, 200);
    // The note at 0 was skipped; the one at a bar starts 50 samples in.
    assert!(out[..heard(50)].iter().all(|&s| s == 0.0));
    assert!(starts_at(&out, 50));
}

#[test]
fn playback_stops_on_the_songs_end_sample_and_plays_again_from_the_start() {
    // One bar long, with a note held to its end.
    let mut p = project(click(), &[(0, BAR, 69)]);
    assert!(p.set_length(BAR));
    let mut offline = playing(&p);
    let out = render(&mut offline, at(BAR) + 1_000);
    assert!(!offline.is_playing());
    assert_eq!(
        offline.playhead(),
        at(BAR) as u64,
        "on the end's very sample"
    );
    assert!(
        out[heard(at(BAR) + 500)..].iter().all(|&s| s == 0.0),
        "the note let go"
    );

    offline.send(Command::Play);
    let out = render(&mut offline, 1_000);
    assert!(starts_at(&out, 0), "from the start again");
    assert_eq!(offline.playhead(), 1_000);
}

#[test]
fn a_loop_plays_on_past_the_songs_end() {
    let mut p = project(click(), &[(0, BAR, 69)]);
    assert!(p.set_length(BAR));
    assert!(p.set_loop_range(Some((0, 2 * BAR))));
    let mut offline = playing(&p);
    render(&mut offline, at(BAR) + 1_000);
    assert!(offline.is_playing());
    assert_eq!(offline.playhead(), (at(BAR) + 1_000) as u64);
}

#[test]
fn a_notes_velocity_sets_its_level() {
    // The same key at full velocity, then a beat later at a quarter of it.
    let mut p = project(click(), &[]);
    let track = p.track_mut(0).unwrap();
    for (start, vel) in [(0, 1.0), (PPQ, 0.25)] {
        track.add_note(Note {
            vel,
            ..Note::new(start, PPQ / 2, 69)
        });
    }
    let out = render(&mut playing(&p), at(2 * PPQ));
    let peak = |from: usize, to: usize| out[from..to].iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let (loud, soft) = (peak(0, at(PPQ)), peak(at(PPQ), at(2 * PPQ)));
    // Under the clipper's knee, where the output is the mix itself.
    assert!(loud > 0.1 && loud < synth_core::engine::CLIP_KNEE, "{loud}");
    assert!((soft / loud - 0.25).abs() < 1e-4, "{soft} / {loud}");
}
