//! LFOs (T24.2), measured on renders of a held sine: each target moving as set, the rate
//! in Hz and in note values, the fade-in, and each note's own phase against the beat's.
//!
//! Most cases use a square LFO, which holds each half of its cycle, so the sound is
//! measured in windows clear of its flips.

mod common;

use std::sync::Arc;

use synth_core::automation::Param;
use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::Command;
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{FilterMode, Instrument, InstrumentBaker, Sound, ToneFilter};
use synth_core::lfo::{self, Lfo, LfoRate, LfoShape, LfoSync, LfoTarget};
use synth_core::offline::Offline;
use synth_core::song::{Note, PPQ, Project, Track};

const SR: f32 = 48_000.0;
/// Key 69 plays 440 Hz.
const A4: f64 = 440.0;

/// A sine held at full level from the start, quiet enough that the master's clipper never
/// bends it, with `lfo` as its first LFO.
fn instrument(lfo: Lfo) -> Instrument {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.1, 1.0)],
        vec![Interp::Linear],
    )
    .unwrap();
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    sound.amp = Envelope::new(curve, Some(Sustain::Point(1))).unwrap();
    let mut inst = Instrument::new("Sine", sound);
    inst.gain = 0.05;
    inst.voice.lfos[0] = Some(lfo);
    inst
}

/// A square LFO on `target` at 1 Hz, `depth` deep: the first half second at +depth, the
/// next at -depth.
fn square(target: LfoTarget, depth: f32) -> Lfo {
    Lfo {
        shape: LfoShape::Square,
        rate: LfoRate::Hz(1.0),
        depth,
        target,
        ..Lfo::default()
    }
}

fn engine(inst: &Instrument) -> Offline {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(inst)),
    });
    offline
}

/// The left and right channels of key 69 on `inst`, struck after `wait` seconds of the
/// engine running, from note-on for `seconds`.
fn play_after(inst: &Instrument, wait: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut offline = engine(inst);
    offline.render((wait * SR) as usize);
    offline.send(Command::NoteOn {
        slot: 0,
        key: 69,
        vel: 1.0,
    });
    render(&mut offline, seconds)
}

/// The engine's next `seconds`, left and right, as it renders them: the limiter's
/// look-ahead is left out.
fn render(offline: &mut Offline, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let latency = offline.latency();
    let out = offline.render(latency + (seconds * SR) as usize);
    out.as_chunks::<2>().0[latency..]
        .iter()
        .map(|&[l, r]| (l, r))
        .unzip()
}

fn play(inst: &Instrument, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    play_after(inst, 0.0, seconds)
}

/// `signal` from `from` to `to` seconds.
fn window(signal: &[f32], from: f64, to: f64) -> &[f32] {
    let at = |t: f64| (t * f64::from(SR)) as usize;
    &signal[at(from)..at(to)]
}

/// The pitch from `from` to `to` seconds, in cents from A4.
fn cents(signal: &[f32], from: f64, to: f64) -> f64 {
    let freq = common::zero_crossing_frequency(window(signal, from, to), SR);
    1200.0 * (freq / A4).log2()
}

/// The level from `from` to `to` seconds, in dB against `reference`'s there.
fn db(signal: &[f32], reference: &[f32], from: f64, to: f64) -> f64 {
    let rms = |s| common::rms(window(s, from, to));
    20.0 * (rms(signal) / rms(reference)).log10()
}

fn assert_near(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() < tolerance,
        "{what}: {got:.4}, not {want:.4}"
    );
}

/// The halves of the square's first cycle, clear of its flips.
const HIGH: (f64, f64) = (0.05, 0.45);
const LOW: (f64, f64) = (0.55, 0.95);

#[test]
fn a_pitch_lfo_moves_the_pitch_by_its_depth_in_cents() {
    let (out, _) = play(&instrument(square(LfoTarget::Pitch, 100.0)), 1.0);
    // Measured: within 0.00002 cents.
    assert_near(cents(&out, HIGH.0, HIGH.1), 100.0, 0.05, "high half");
    assert_near(cents(&out, LOW.0, LOW.1), -100.0, 0.05, "low half");
}

#[test]
fn a_volume_lfo_dips_the_level_by_its_depth_in_db() {
    let still = play(&instrument(square(LfoTarget::Volume, 0.0)), 1.0).0;
    let (out, _) = play(&instrument(square(LfoTarget::Volume, 6.0)), 1.0);
    // It dips, never boosts: the high half is the note's own level. Measured: within
    // 0.000001 dB.
    assert_near(db(&out, &still, HIGH.0, HIGH.1), 0.0, 0.01, "high half");
    assert_near(db(&out, &still, LOW.0, LOW.1), -6.0, 0.01, "low half");
}

#[test]
fn a_filter_lfo_moves_the_cutoff_by_its_depth_in_octaves() {
    // A Butterworth low-pass at the note's own frequency, moved an octave either way:
    // 1/√(1 + (f/fc)⁴) at f/fc of 1/2 and 2.
    let filtered = |depth| {
        let mut inst = instrument(square(LfoTarget::Filter, depth));
        inst.filter = Some(ToneFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: A4 as f32,
            resonance: 0.0,
            key_track: 0.0,
            velocity_octaves: 0.0,
            envelope: None,
        });
        play(&inst, 1.0).0
    };
    let open = {
        let mut inst = instrument(square(LfoTarget::Filter, 0.0));
        inst.voice.lfos[0] = None;
        play(&inst, 1.0).0
    };
    let out = filtered(1.0);
    let butterworth = |ratio: f64| -10.0 * (1.0 + ratio.powi(4)).log10();
    // Measured: within 0.0034 dB, the bilinear transform's warping.
    assert_near(
        db(&out, &open, HIGH.0, HIGH.1),
        butterworth(0.5),
        0.02,
        "up an octave",
    );
    assert_near(
        db(&out, &open, LOW.0, LOW.1),
        butterworth(2.0),
        0.02,
        "down an octave",
    );
    // Without depth it stays at the cutoff: 3 dB down.
    let still = filtered(0.0);
    assert_near(
        db(&still, &open, LOW.0, LOW.1),
        -3.01,
        0.02,
        "at the cutoff",
    );
}

#[test]
fn a_pan_lfo_moves_the_voice_by_its_depth_by_the_placement_law() {
    let (centre_l, centre_r) = play(&instrument(square(LfoTarget::Pan, 0.0)), 1.0);
    let (left, right) = play(&instrument(square(LfoTarget::Pan, 0.5)), 1.0);
    for ((from, to), place) in [(HIGH, 0.5_f64), (LOW, -0.5)] {
        let theta = (place + 1.0) * std::f64::consts::FRAC_PI_4;
        let law = |gain: f64| 20.0 * (std::f64::consts::SQRT_2 * gain).log10();
        // Measured: within 0.000001 dB.
        let what = format!("left at {place}");
        assert_near(
            db(&left, &centre_l, from, to),
            law(theta.cos()),
            0.01,
            &what,
        );
        let what = format!("right at {place}");
        assert_near(
            db(&right, &centre_r, from, to),
            law(theta.sin()),
            0.01,
            &what,
        );
    }
}

#[test]
fn a_rate_in_note_values_follows_the_songs_tempo() {
    // A quarter note at 90 bpm is 2/3 s: the square flips every 1/3 s. At the default
    // 120 bpm it would flip every 1/4 s, inside these windows.
    let mut project = Project::default();
    assert!(project.set_tempo(0, 90.0));
    let lfo = Lfo {
        rate: LfoRate::Note(0.25),
        ..square(LfoTarget::Pitch, 100.0)
    };
    let mut offline = engine(&instrument(lfo));
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::NoteOn {
        slot: 0,
        key: 69,
        vel: 1.0,
    });
    let (out, _) = render(&mut offline, 1.0);
    for (from, to, want) in [(0.03, 0.3, 100.0), (0.37, 0.63, -100.0), (0.7, 0.97, 100.0)] {
        assert_near(cents(&out, from, to), want, 0.05, &format!("from {from} s"));
    }
}

#[test]
fn a_rate_in_note_values_follows_a_tempo_ramp_from_the_note_or_the_beat() {
    // 60 BPM gliding to 180 over bar 1: an 8th-note square flips on every 8th, where the
    // tempo map puts it, whether it counts from the note or takes the song's position.
    let mut project = Project::default();
    assert!(project.set_tempo(0, 60.0) && project.set_tempo(4 * PPQ, 180.0));
    assert!(project.set_tempo_ramp(0, true));
    let map = project.tempo().map(SR);
    let seconds = |tick: u32| map.exact_sample(f64::from(tick)) / f64::from(SR);
    for sync in [LfoSync::Note, LfoSync::Beat] {
        let lfo = Lfo {
            rate: LfoRate::Note(0.25),
            sync,
            ..square(LfoTarget::Pitch, 100.0)
        };
        let mut song = project.clone();
        let track = song.track_mut(0).unwrap();
        track.instrument = Arc::new(instrument(lfo));
        track.add_note(Note::new(0, 8 * PPQ, 69)).unwrap();
        let mut offline = engine(&song.tracks()[0].instrument);
        offline.send(Command::SetSong(Arc::new(song.compile(SR))));
        offline.send(Command::Play);
        let (out, _) = render(&mut offline, seconds(5 * PPQ) as f32);
        for eighth in 0..9 {
            let (from, to) = (seconds(eighth * PPQ / 2), seconds((eighth + 1) * PPQ / 2));
            let margin = 0.15 * (to - from);
            let want = if eighth % 2 == 0 { 100.0 } else { -100.0 };
            let got = cents(&out, from + margin, to - margin);
            assert_near(got, want, 0.5, &format!("{sync:?}, 8th {eighth}"));
        }
    }
}

#[test]
fn the_fade_in_brings_the_depth_in_over_its_time() {
    // A square at 0.05 Hz holds +depth for the first 10 s; the fade takes it there in
    // a straight line over 1 s, and the pitch's cents follow.
    let lfo = Lfo {
        rate: LfoRate::Hz(0.05),
        fade_in: 1.0,
        ..square(LfoTarget::Pitch, 1200.0)
    };
    let (out, _) = play(&instrument(lfo), 1.5);
    // Over 10 ms windows the pitch moves 12 cents, about their middles. Measured: within
    // 0.24 cents.
    for (at, want) in [(0.25, 300.0), (0.5, 600.0), (1.3, 1200.0)] {
        let got = cents(&out, at - 0.005, at + 0.005);
        assert_near(got, want, 1.0, &format!("at {at} s"));
    }
}

#[test]
fn each_note_starts_its_own_lfo_or_all_follow_the_beat() {
    // Struck 0.3 s after the engine starts: its own LFO starts high and flips half a
    // second later; one following the engine's clock, as the song is stopped, flips when
    // the clock reaches 0.5 s, 0.2 s into the note.
    let own = instrument(square(LfoTarget::Pitch, 100.0));
    let beat = instrument(Lfo {
        sync: LfoSync::Beat,
        ..square(LfoTarget::Pitch, 100.0)
    });
    let (own_out, _) = play_after(&own, 0.3, 1.0);
    assert_near(cents(&own_out, 0.05, 0.45), 100.0, 0.05, "own, first half");
    assert_near(
        cents(&own_out, 0.55, 0.95),
        -100.0,
        0.05,
        "own, second half",
    );
    // Its own LFO plays the same however long the engine has run.
    assert!(own_out == play(&own, 1.0).0);
    let (beat_out, _) = play_after(&beat, 0.3, 1.0);
    assert_near(
        cents(&beat_out, 0.02, 0.18),
        100.0,
        0.05,
        "beat, before 0.5 s",
    );
    assert_near(cents(&beat_out, 0.22, 0.68), -100.0, 0.05, "beat, to 1 s");
    assert_near(cents(&beat_out, 0.72, 0.98), 100.0, 0.05, "beat, after 1 s");
}

#[test]
fn an_lfo_following_the_beat_takes_its_phase_from_the_songs_position() {
    // A whole note at 120 bpm is 2 s. Played from the second beat, half a whole note in,
    // a note starting there finds the square in its low half until the bar's end.
    let lfo = Lfo {
        rate: LfoRate::Note(1.0),
        sync: LfoSync::Beat,
        ..square(LfoTarget::Pitch, 100.0)
    };
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    track.instrument = Arc::new(instrument(lfo));
    track.add_note(Note::new(2 * PPQ, 4 * PPQ, 69)).unwrap();
    let mut offline = engine(&project.tracks()[0].instrument);
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::Seek(SR as u64));
    offline.send(Command::Play);
    let (out, _) = render(&mut offline, 2.0);
    assert_near(cents(&out, 0.05, 0.95), -100.0, 0.05, "to the bar's end");
    assert_near(cents(&out, 1.05, 1.95), 100.0, 0.05, "the next bar");
}

// LFO lanes (T25.6) ------------------------------------------------------------------------

/// Ticks at 120 BPM in `seconds`.
fn ticks(seconds: f64) -> u32 {
    (seconds * 2.0 * f64::from(PPQ)).round() as u32
}

/// A song of one track, `inst`, holding key 69 from the start for `seconds`, and the
/// notes `others` (start and length in seconds).
fn song_of(inst: Instrument, seconds: f64, others: &[(f64, f64)]) -> Project {
    let mut project = Project::default();
    let mut track = Track::new("Sine", inst);
    track.add_note(Note::new(0, ticks(seconds), 69)).unwrap();
    for &(start, len) in others {
        track
            .add_note(Note::new(ticks(start), ticks(len), 76))
            .unwrap();
    }
    *project.track_mut(0).unwrap() = track;
    assert!(project.set_length(ticks(seconds).div_ceil(4 * PPQ) * 4 * PPQ));
    project
}

/// An offline engine playing `project`, its strip and instrument sent, `seek`ed to, if
/// given, after `before` seconds of playing.
fn playing(project: &Project, seek: Option<(f64, f64)>) -> Offline {
    let track = &project.tracks()[0];
    let mut offline = engine(&track.instrument);
    let strip = track.strip(false, SR);
    offline.send(Command::SetStrip { track: 0, strip });
    offline.send(Command::SetSong(Arc::new(project.compile(SR))));
    offline.send(Command::Play);
    if let Some((before, at)) = seek {
        offline.render((before * f64::from(SR)) as usize);
        offline.send(Command::Seek((at * f64::from(SR)) as u64));
    }
    offline
}

/// The gain of `out` against `plain` at `seconds`: the ratio of their samples where
/// `plain` is loud, near there.
fn gain_at(out: &[f32], plain: &[f32], seconds: f64) -> f64 {
    let at = (seconds * f64::from(SR)) as usize;
    let k = (at..).find(|&k| plain[k].abs() > 0.02).unwrap();
    f64::from(out[k] / plain[k])
}

#[test]
fn a_depth_lane_sets_the_lfos_depth_at_its_points_between_them_and_after_a_seek() {
    // A square volume LFO at 1 Hz, following the beat, its knob's 6 dB left aside: in each
    // second's second half it dips the note by its depth. The lane's points lie in those
    // halves; a second note from 2.5 s sounds after the seek.
    let lfo = Lfo {
        sync: LfoSync::Beat,
        ..square(LfoTarget::Volume, 6.0)
    };
    let others = [(2.5, 2.5)];
    let still = song_of(instrument(square(LfoTarget::Volume, 0.0)), 5.0, &others);
    let mut p = song_of(instrument(lfo), 5.0, &others);
    let points = [(0.75, 0.25), (2.75, 1.0), (3.75, 0.5)];
    for (at, place) in points {
        assert!(p.set_point(0, Param::LfoDepth(0), ticks(at), place));
    }
    let depth = |place: f64| lfo::depth_at(place as f32, LfoTarget::Volume) as f64;
    let want = |seconds: f64| {
        let place = match seconds {
            t if t <= 0.75 => 0.25,
            t if t <= 2.75 => 0.25 + 0.75 * (t - 0.75) / 2.0,
            t if t <= 3.75 => 1.0 - 0.5 * (t - 2.75),
            _ => 0.5,
        };
        10_f64.powf(-depth(place) / 20.0)
    };
    let render = |p: &Project, seek| render(&mut playing(p, seek), 5.0).0;
    let (plain, out) = (render(&still, None), render(&p, None));
    for at in [0.6, 0.75, 1.75, 2.75, 3.6, 3.75, 4.75] {
        let got = gain_at(&out, &plain, at);
        assert_near(got / want(at), 1.0, 1e-3, &format!("{at} s"));
    }
    // From 4.9 s back to 2.4 s: the depth glides to the line there and follows it.
    let seek = Some((4.9, 2.4));
    let (plain, out) = (render(&still, seek), render(&p, seek));
    for at in [2.75, 3.6, 3.75, 4.75] {
        let got = gain_at(&out, &plain, at - 2.4);
        assert_near(
            got / want(at),
            1.0,
            1e-3,
            &format!("after the seek, {at} s"),
        );
    }
}

/// When `out`'s level, against `plain`'s, falls from full to under half, and climbs back,
/// in seconds: a square volume LFO's flips.
fn flips(out: &[f32], plain: &[f32]) -> Vec<f64> {
    let mut flips = Vec::new();
    let mut high = true;
    for (k, (&o, &p)) in out.iter().zip(plain).enumerate() {
        if p.abs() < 0.02 {
            continue;
        }
        let now = o / p > 0.6;
        if now != high {
            flips.push(k as f64 / f64::from(SR));
            high = now;
        }
    }
    flips
}

#[test]
fn a_rate_lane_speeds_the_lfo_up_along_its_line_without_a_step_in_its_phase() {
    // A square volume LFO, 12 dB deep, each note's own, its rate line from 2 Hz at the
    // start to 8 Hz at 2 s, then held: straight in place, so the rate doubles each half
    // second, 2 · 4^(t/2) Hz, and it has turned 4 (4^(t/2) − 1) / ln 4 cycles by t. It
    // flips each half cycle, where the integral says, and no more.
    let lfo = |rate| Lfo {
        rate,
        ..square(LfoTarget::Volume, 12.0)
    };
    let still = song_of(instrument(square(LfoTarget::Volume, 0.0)), 3.0, &[]);
    let mut p = song_of(instrument(lfo(LfoRate::Hz(1.0))), 3.0, &[]);
    for (at, hz) in [(0.0, 2.0), (2.0, 8.0)] {
        assert!(p.set_point(
            0,
            Param::LfoRate(0),
            ticks(at),
            lfo::rate_place(LfoRate::Hz(hz))
        ));
    }
    let cycles = |t: f64| {
        let ln4 = 4_f64.ln();
        if t <= 2.0 {
            4.0 * (4_f64.powf(t / 2.0) - 1.0) / ln4
        } else {
            12.0 / ln4 + 8.0 * (t - 2.0)
        }
    };
    let render = |p: &Project| render(&mut playing(p, None), 3.0).0;
    let got = flips(&render(&p), &render(&still));
    let mut want = Vec::new();
    let (mut t, mut half) = (0.0, 1);
    while t < 2.99 {
        t += 1e-5;
        if cycles(t) >= f64::from(half) / 2.0 {
            want.push(t);
            half += 1;
        }
    }
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (got, want) in got.iter().zip(&want) {
        assert_near(*got, *want, 0.002, "a flip");
    }
}

#[test]
fn an_lfo_following_the_beat_finds_its_rate_lines_phase_after_a_seek() {
    // The same LFO following the beat, its rate line rising from 2 Hz at the start to 8 Hz
    // at 2 s: in Hz, or in Tempo from a quarter note to a 16th at 120 BPM. A note from
    // 1.25 s, heard after seeking there from 2.5 s, plays as it does playing from the
    // start: the phase there is the line's integral, not the rate times the position.
    let lfo = |rate| Lfo {
        rate,
        sync: LfoSync::Beat,
        ..square(LfoTarget::Volume, 12.0)
    };
    let units = [
        (LfoRate::Hz(1.0), LfoRate::Hz(2.0), LfoRate::Hz(8.0)),
        (
            LfoRate::Note(1.0),
            LfoRate::Note(0.25),
            LfoRate::Note(0.0625),
        ),
    ];
    for (unit, from, to) in units {
        let mut p = Project::default();
        let mut track = Track::new("Sine", instrument(lfo(unit)));
        track
            .add_note(Note::new(ticks(1.25), ticks(1.5), 69))
            .unwrap();
        *p.track_mut(0).unwrap() = track;
        for (at, rate) in [(0.0, from), (2.0, to)] {
            let place = lfo::rate_place(rate);
            assert!(p.set_point(0, Param::LfoRate(0), ticks(at), place));
        }
        // From the note's start on: before it, the note sounding at the seek fades out.
        let from_start = render(&mut playing(&p, None), 2.75).0;
        let skip = (0.05 * f64::from(SR)) as usize;
        let sought = &render(&mut playing(&p, Some((2.5, 1.2))), 1.55).0[skip..];
        let offset = (1.25 * f64::from(SR)) as usize;
        let heard = &from_start[offset..offset + sought.len()];
        let peak = heard.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.01, "{unit:?}: the note sounds");
        let apart = |a: &[f32], b: &[f32]| {
            (a.iter().zip(b)).fold(0.0_f32, |m, (a, b)| m.max((a - b).abs())) / peak
        };
        assert!(
            apart(heard, sought) < 1e-3,
            "{unit:?}: {}",
            apart(heard, sought)
        );
        // Without the line's integral (the rate times the position), the square would
        // flip elsewhere: the two would be far apart.
        let mut plain = p.clone();
        plain.track_mut(0).unwrap().instrument = Arc::new(instrument(lfo(to)));
        for at in [0.0, 2.0] {
            assert!(plain.remove_point(0, Param::LfoRate(0), ticks(at)));
        }
        let at_rate = &render(&mut playing(&plain, Some((2.5, 1.2))), 1.55).0[skip..];
        let far = apart(at_rate, sought);
        assert!(far > 0.1, "{unit:?}: the integral matters: {far}");
    }
}

#[test]
fn rate_and_depth_lanes_holding_a_value_play_as_the_knobs_set_there_in_hz_and_in_tempo() {
    // A sine LFO on the pitch, its lanes holding a rate and a depth from the start: the
    // same as its knobs set to them, each note's own and following the beat.
    for sync in [LfoSync::Note, LfoSync::Beat] {
        for (rate, set) in [
            (LfoRate::Hz(1.0), LfoRate::Hz(6.0)),
            (LfoRate::Note(1.0), LfoRate::Note(0.125)),
        ] {
            let lfo = Lfo {
                shape: LfoShape::Sine,
                rate,
                depth: 20.0,
                sync,
                target: LfoTarget::Pitch,
                ..Lfo::default()
            };
            let mut knobs = lfo;
            (knobs.rate, knobs.depth) = (set, 150.0);
            let mut lanes = song_of(instrument(lfo), 2.0, &[]);
            assert!(lanes.set_point(0, Param::LfoRate(0), 0, lfo::rate_place(set)));
            let place = lfo::depth_place(150.0, LfoTarget::Pitch);
            assert!(lanes.set_point(0, Param::LfoDepth(0), 0, place));
            let want = render(
                &mut playing(&song_of(instrument(knobs), 2.0, &[]), None),
                2.0,
            )
            .0;
            let got = render(&mut playing(&lanes, None), 2.0).0;
            let apart = (got.iter().zip(&want)).fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
            assert!(apart < 1e-4, "{sync:?}, {set:?}: {apart}");
        }
    }
}
