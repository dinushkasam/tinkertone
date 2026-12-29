//! The engine's real-time budget (MVP design §4.7). Each case renders through
//! [`Engine::process`] in 512-frame buffers at 48 kHz and times every buffer.
//!
//! The bench thread has no real-time priority, so the system can stop it part way
//! through a buffer, and one such interruption could fail a case on its own. Every pass
//! renders the same song the same way, so each buffer does the same work in every pass:
//! the engine's own time for a buffer is its fastest of the counted passes. The budget is
//! judged on those: the worst buffer's must stay under half of the buffer's 10.67 ms. The
//! report gives the worst, the 99th percentile and the mean of them, as shares of a
//! buffer, and the slowest buffer of any pass as it was, the system's interruptions
//! included.
//!
//! `cargo bench -p synth-core` runs every case; `cargo bench -p synth-core -- demo` runs
//! those whose names contain "demo". It fails if a case misses the budget.

use std::f32::consts::TAU;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use synth_core::automation::{BusParam, EffectParam, Param};
use synth_core::curve::{Curve, Interp, Point};
use synth_core::effects::{
    CompressorParams, EqParams, LimiterParams, LowCut, Peak, RotaryParams, Shelf,
};
use synth_core::engine::{Command, Engine, Shared};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::file::{instrument_from_json, project_from_bytes};
use synth_core::instrument::{
    FilterMode, Instrument, InstrumentBaker, NoiseBand, NoiseFilter, NoiseLayer, Sound, ToneFilter,
    VoiceSettings, Zone,
};
use synth_core::lfo::{Lfo, LfoRate, LfoShape, LfoSync, LfoTarget};
use synth_core::mix::{CompressorSettings, ExtraReturn, MasterBus, Returns};
use synth_core::partials::{Beat, MAX_PARTIALS, Partial, Partials};
use synth_core::song::{BAR, Note, PPQ, Project, Track};
use synth_core::wave::Harmonics;

const RATE: f32 = 48_000.0;
/// Frames in each buffer, as the audio device asks for them.
const FRAMES: usize = 512;
/// The share of a buffer's time the worst buffer's engine time may take.
const BUDGET: f64 = 0.5;
/// Times each case is rendered and counted, each by a new engine, after one more that
/// warms up the processor and its caches and isn't counted.
const PASSES: usize = 5;
/// How long the looping cases play in each pass, in seconds.
const LOOP_SECONDS: usize = 64;
/// How long the effects may ring on after a demo song's end, in seconds, as in an export.
const MAX_TAIL_SECONDS: usize = 10;

/// What a case plays: a song that loops for [`LOOP_SECONDS`], or one played once from
/// its start until its notes and effects have died away.
enum Length {
    Looping,
    Whole,
}

struct Case {
    name: String,
    project: Project,
    length: Length,
    /// The delay's return plays the reverb's settings instead: a song's second return is
    /// always the delay, and a reverb costs more.
    four_reverbs: bool,
}

fn main() -> ExitCode {
    let filter = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let mut cases = vec![
        Case {
            name: "32 piano voices".to_owned(),
            project: piano_song(),
            length: Length::Looping,
            four_reverbs: false,
        },
        Case {
            name: "32 piano voices, two LFOs each".to_owned(),
            project: with_lfos(piano_song()),
            length: Length::Looping,
            four_reverbs: false,
        },
        Case {
            name: "16 tracks, every effect on".to_owned(),
            project: sixteen_tracks(),
            length: Length::Looping,
            four_reverbs: false,
        },
        Case {
            name: "16 tracks, every effect on, four reverbs".to_owned(),
            project: with_four_reverbs(sixteen_tracks()),
            length: Length::Looping,
            four_reverbs: true,
        },
        Case {
            name: "16 tracks, every effect and the rotary speaker on".to_owned(),
            project: with_rotary(sixteen_tracks()),
            length: Length::Looping,
            four_reverbs: false,
        },
        Case {
            // Returns 3 and 4 are reverbs, so every return's lanes move: the delay keeps
            // its own, which a reverb in its place wouldn't have.
            name: "16 tracks, every effect on, four returns, its lanes moving".to_owned(),
            project: with_effect_lanes(with_rotary(with_four_reverbs(sixteen_tracks()))),
            length: Length::Looping,
            four_reverbs: false,
        },
    ];
    for (file, bytes) in [
        (
            "canon-in-d",
            include_bytes!("../../../examples/canon-in-d.synth.json").as_slice(),
        ),
        (
            "the-lantern-road",
            include_bytes!("../../../examples/the-lantern-road.synth.json").as_slice(),
        ),
        (
            "band-demo",
            include_bytes!("../../../examples/band-demo.synth.json").as_slice(),
        ),
        (
            "effects-tour",
            include_bytes!("../../../examples/effects-tour.synth.json").as_slice(),
        ),
    ] {
        let project = project_from_bytes(bytes).expect("a demo song");
        if file == "band-demo" {
            cases.push(Case {
                name: "band demo with tempo changes and automation".to_owned(),
                project: with_tempo_changes_and_automation(project.clone()),
                length: Length::Whole,
                four_reverbs: false,
            });
            cases.push(Case {
                name: "band demo with a ride in eighths".to_owned(),
                project: with_a_ride_in_eighths(project.clone()),
                length: Length::Whole,
                four_reverbs: false,
            });
            cases.push(Case {
                name: "band demo with a ride in eighths, sweeping".to_owned(),
                project: sweeping(with_a_ride_in_eighths(project.clone())),
                length: Length::Whole,
                four_reverbs: false,
            });
            cases.push(Case {
                name: "band demo with everything on".to_owned(),
                project: with_everything(with_a_ride_in_eighths(project.clone())),
                length: Length::Whole,
                four_reverbs: true,
            });
        }
        cases.push(Case {
            name: format!("demo song {file}"),
            project,
            length: Length::Whole,
            four_reverbs: false,
        });
    }
    cases.retain(|case| {
        filter
            .as_ref()
            .is_none_or(|f| case.name.contains(f.as_str()))
    });

    let buffer = FRAMES as f64 / f64::from(RATE);
    println!(
        "{FRAMES}-frame buffers at {RATE} Hz: {:.2} ms each. Each buffer's fastest of {PASSES} \
         passes must stay under {:.0} % in the worst buffer; \"raw worst\" is the slowest \
         buffer of any pass, the system's interruptions included.",
        buffer * 1e3,
        BUDGET * 100.0
    );
    let mut missed = false;
    for case in &cases {
        // Each buffer's fastest time over the counted passes, and the slowest of any.
        let mut fastest: Vec<Duration> = Vec::new();
        let mut raw_worst = Duration::ZERO;
        let mut voices = 0;
        for pass in 0..=PASSES {
            let (times, pass_voices) = render(case);
            if pass == 0 {
                continue;
            }
            raw_worst = times.iter().copied().fold(raw_worst, Duration::max);
            voices = voices.max(pass_voices);
            if fastest.is_empty() {
                fastest = times;
                continue;
            }
            assert_eq!(times.len(), fastest.len(), "every pass renders alike");
            for (best, time) in fastest.iter_mut().zip(times) {
                *best = (*best).min(time);
            }
        }
        let shares: Vec<f64> = fastest.iter().map(|t| t.as_secs_f64() / buffer).collect();
        let stats = Stats::of(shares);
        let pass = stats.worst < BUDGET;
        missed |= !pass;
        println!(
            "{:<43} worst {:5.1} %  p99 {:5.1} %  mean {:5.1} %  raw worst {:5.1} %  \
             {:3} voices at most, {} buffers  {}",
            case.name,
            stats.worst * 100.0,
            stats.p99 * 100.0,
            stats.mean * 100.0,
            raw_worst.as_secs_f64() / buffer * 100.0,
            voices,
            stats.count,
            if pass { "pass" } else { "FAIL" }
        );
    }
    if missed {
        println!(
            "A case's worst buffer took {:.0} % or more of its time in every pass.",
            BUDGET * 100.0
        );
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The worst, 99th percentile and mean of a case's buffer times, as shares of a buffer.
struct Stats {
    worst: f64,
    p99: f64,
    mean: f64,
    count: usize,
}

impl Stats {
    fn of(mut shares: Vec<f64>) -> Self {
        shares.sort_by(f64::total_cmp);
        let count = shares.len();
        // The smallest share that at least 99 % of the buffers stay within.
        let p99 = shares[(count * 99).div_ceil(100) - 1];
        Self {
            worst: shares[count - 1],
            p99,
            mean: shares.iter().sum::<f64>() / count as f64,
            count,
        }
    }
}

/// Renders `case` through a new engine, as the app plays it. Returns how long each
/// buffer took, and the most voices that sounded at once.
fn render(case: &Case) -> (Vec<Duration>, u32) {
    let (project, length) = (&case.project, &case.length);
    let shared = Arc::new(Shared::default());
    let (mut engine, mut tx, mut rx) = Engine::with_queues(RATE, Arc::clone(&shared));
    let mut baker = InstrumentBaker::new();
    let any_solo = project.any_solo();
    let mut send = |command| tx.push(command).expect("room in the queue");
    for (slot, track) in project.tracks().iter().enumerate() {
        let inst = Arc::new(baker.bake(&track.instrument));
        send(Command::SetInstrument { slot, inst });
        let strip = track.strip(any_solo, RATE);
        send(Command::SetStrip { track: slot, strip });
    }
    let mut returns = project.return_params(RATE);
    if case.four_reverbs {
        returns[1] = returns[0];
    }
    for (bus, params) in returns.into_iter().enumerate() {
        send(Command::SetReturn { bus, params });
    }
    send(Command::SetMaster {
        params: project.master_params(RATE),
    });
    send(Command::SetSong(Arc::new(project.compile(RATE))));
    if matches!(length, Length::Looping) {
        send(Command::SetLoop(project.loop_samples(RATE)));
    }
    send(Command::Play);

    let rate = RATE as usize;
    let most = match length {
        Length::Looping => LOOP_SECONDS * rate / FRAMES,
        Length::Whole => {
            let end = project.compile(RATE).end() as usize;
            (end + MAX_TAIL_SECONDS * rate).div_ceil(FRAMES)
        }
    };
    let mut out = vec![0.0_f32; 2 * FRAMES];
    let mut times = Vec::with_capacity(most);
    let mut voices = 0;
    for _ in 0..most {
        let start = Instant::now();
        engine.process(&mut out);
        times.push(start.elapsed());
        std::hint::black_box(&out);
        while rx.pop().is_ok() {}
        voices = voices.max(shared.active_voices());
        let ended = !shared.is_playing() && shared.active_voices() == 0;
        if matches!(length, Length::Whole) && ended && !shared.effects_ringing() {
            break;
        }
    }
    (times, voices)
}

/// An envelope through `points` in straight lines, held at point `sustain` if given.
fn envelope(points: &[(f32, f32)], sustain: Option<usize>) -> Envelope {
    let pts = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
    let curve = Curve::new(pts, vec![Interp::Linear; points.len() - 1]).expect("a curve");
    Envelope::new(curve, sustain.map(Sustain::Point)).expect("an envelope")
}

/// A harmonics keyframe of 64 harmonics falling `tilt` dB an octave, with scattered
/// phases, as analysis writes them.
fn harmonics(tilt: f32) -> Harmonics {
    let amps = (1..=64)
        .map(|n| 10_f32.powf(-tilt * (n as f32).log2() / 20.0))
        .collect();
    let phases = (1..=64).map(|n| (n as f32 * 2.4) % TAU).collect();
    Harmonics::new(amps, phases).expect("harmonics")
}

/// One velocity layer of the piano: a bright and a dark harmonics keyframe that it morphs
/// between, under a struck amp envelope that sustains while held; as many partials as a
/// sound may have, stretched like a piano string's, each quieter and a little shorter than
/// the last, and each beating with a second sine of its own; and the hammer's thump, a
/// noise band.
fn piano_layer(brightness: f32) -> Sound {
    let mut sound = Sound::init();
    *sound.wave_mut(0).expect("a keyframe") = harmonics(12.0 - 4.0 * brightness).into();
    sound.push_wave(harmonics(20.0 - 4.0 * brightness));
    sound.morph = envelope(&[(0.0, 0.0), (2.0, 1.0)], None);
    sound.amp = envelope(&[(0.0, 0.0), (0.002, 1.0), (1.0, 0.6), (1.5, 0.0)], Some(2));
    let last = (MAX_PARTIALS - 1) as f32;
    let partials = (1..=MAX_PARTIALS)
        .map(|n| {
            let n = n as f32;
            let decay = 12.0 - 6.0 * (n - 1.0) / last;
            Partial {
                ratio: n * (1.0 + 0.0004 * n * n).sqrt(),
                gain: 1.0 / n,
                attack: 0.001,
                // Long enough that none falls 90 dB below the first in a loop; the
                // second stage, from 6 dB down, slower still, and the beat between.
                decay,
                knee: Some(6.0),
                decay2: Some(1.5 * decay),
                beat: Some(Beat {
                    hz: 0.5 + 0.05 * n,
                    depth: 0.5,
                    decay: 1.25 * decay,
                    phase: 90.0,
                }),
            }
        })
        .collect();
    let level = envelope(&[(0.0, 1.0), (0.5, 1.0), (1.0, 0.0)], Some(1));
    sound.partials = Some(Partials::new(level, partials).expect("partials"));
    let thump = envelope(&[(0.0, 0.0), (0.001, 0.3), (0.05, 0.0)], None);
    let band = NoiseBand {
        filter: NoiseFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 3_000.0,
            q: 1.0,
        },
        gain: 1.0,
        level: None,
    };
    sound.noise = Some(NoiseLayer::new(thump, vec![band]).expect("a noise layer"));
    sound
}

/// The piano of MVP design §4.1's worst case: two velocity layers over every key that
/// crossfade between 0.3 and 0.7, through a tone filter that follows the key, the velocity
/// and an envelope, with three unison copies spread around a place set by the key, and
/// per-hit variation.
fn piano() -> Instrument {
    let layer = |velocities, brightness| Zone {
        velocities,
        ..Zone::everywhere(piano_layer(brightness))
    };
    let zones = vec![layer((0.0, 0.7), 0.0), layer((0.3, 1.0), 1.0)];
    let mut inst = Instrument::from_zones("Piano", zones).expect("a piano");
    inst.filter = Some(ToneFilter {
        mode: FilterMode::LowPass,
        cutoff_hz: 2_000.0,
        resonance: 0.2,
        key_track: 0.5,
        velocity_octaves: 2.0,
        envelope: Some((envelope(&[(0.0, 1.0), (1.0, 0.2)], None), 2.0)),
    });
    inst.voice = VoiceSettings {
        unison: 3,
        detune_cents: 8.0,
        spread: 0.5,
        key_pan: 0.6,
        velocity_curve: 1.5,
        variation: 0.3,
        ..VoiceSettings::default()
    };
    inst
}

/// 32 notes on the piano at velocity 0.5, in the middle of its crossfade, struck one
/// after another over a beat and held to the end of the 4-bar loop, as the pedal holds
/// them: songs never store the pedal, as a recording turns pedal-held notes into notes
/// held to the lift. Keys C1 to G3 keep every partial below half the sample rate. Each
/// time round, the new notes steal the released ones, which fade out in the tails.
fn piano_song() -> Project {
    let mut project = Project::default();
    let track = project.track_mut(0).expect("a track");
    track.instrument = Arc::new(piano());
    for i in 0..32 {
        let start = i * PPQ / 32;
        let note = Note {
            vel: 0.5,
            ..Note::new(start, 4 * BAR - start, 24 + i as u8)
        };
        track.add_note(note).expect("a note");
    }
    assert!(project.set_loop_range(Some((0, 4 * BAR))));
    project
}

/// `project` with two LFOs on its first track's instrument, on the two targets that cost
/// the most: the cutoff, which ramps the tone filter every sample, and the pan, which
/// places the voice again every block and ramps its copies' gains every sample. One
/// starts with each note, the other follows the beat.
fn with_lfos(mut project: Project) -> Project {
    let track = project.track_mut(0).expect("a track");
    let mut inst = (*track.instrument).clone();
    inst.voice.lfos = costly_lfos();
    track.instrument = Arc::new(inst);
    project
}

/// Two LFOs on the targets that cost the most, as [`with_lfos`] gives.
fn costly_lfos() -> [Option<Lfo>; 2] {
    [
        Some(Lfo {
            shape: LfoShape::Sine,
            rate: LfoRate::Hz(6.0),
            depth: 2.0,
            fade_in: 0.2,
            target: LfoTarget::Filter,
            sync: LfoSync::Note,
        }),
        Some(Lfo {
            shape: LfoShape::Triangle,
            rate: LfoRate::Note(0.125),
            depth: 0.5,
            fade_in: 0.0,
            target: LfoTarget::Pan,
            sync: LfoSync::Beat,
        }),
    ]
}

/// Every built-in preset.
fn presets() -> Vec<Instrument> {
    [
        include_str!("../../../presets/piano-ish.json"),
        include_str!("../../../presets/bowed-string.json"),
        include_str!("../../../presets/flute.json"),
        include_str!("../../../presets/organ.json"),
        include_str!("../../../presets/bass.json"),
        include_str!("../../../presets/chip-square.json"),
        include_str!("../../../presets/kick.json"),
        include_str!("../../../presets/snare.json"),
        include_str!("../../../presets/hi-hat.json"),
    ]
    .into_iter()
    .map(|json| instrument_from_json(json).expect("a preset"))
    .collect()
}

/// 16 tracks through every effect: each track's EQ (low cut, both shelves and the peak)
/// and compressor, both sends, both returns, and the master's EQ, compressor and limiter.
/// Each track plays the built-in presets in turn, a four-note chord on every beat of the
/// 4-bar loop, panned across the field.
fn sixteen_tracks() -> Project {
    let (eq, compressor) = every_effect();
    let presets = presets();
    let mut project = Project::default();
    for t in 0..16 {
        let mut track = Track::new(
            format!("Track {}", t + 1),
            presets[t % presets.len()].clone(),
        );
        (track.eq, track.compressor) = (eq, compressor);
        track.sends_db = [-6.0, -12.0];
        track.gain_db = -12.0;
        track.pan = t as f32 / 7.5 - 1.0;
        let root = 36 + 2 * t as u8;
        for beat in 0..16 {
            for key in [root, root + 4, root + 7, root + 12] {
                track
                    .add_note(Note::new(beat * PPQ, PPQ, key))
                    .expect("a note");
            }
        }
        if t == 0 {
            *project.track_mut(0).expect("a track") = track;
        } else {
            project.add_track(track).expect("room for a track");
        }
    }
    assert!(project.set_returns(Returns::default()));
    let master = MasterBus {
        eq,
        compressor,
        limiter: LimiterParams::default(),
    };
    assert!(project.set_master_bus(master));
    assert!(project.set_loop_range(Some((0, 4 * BAR))));
    project
}

/// An EQ with every band on (low cut, both shelves and the peak) and a compressor that
/// works on most of what it hears.
fn every_effect() -> (EqParams, CompressorSettings) {
    let eq = EqParams {
        on: true,
        low_cut: LowCut {
            on: true,
            freq_hz: 40.0,
        },
        low_shelf: Shelf {
            freq_hz: 200.0,
            gain_db: -2.0,
        },
        peak: Peak {
            freq_hz: 1_000.0,
            gain_db: 3.0,
            q: 1.5,
        },
        high_shelf: Shelf {
            freq_hz: 6_000.0,
            gain_db: 2.0,
        },
    };
    let compressor = CompressorSettings {
        on: true,
        params: CompressorParams {
            threshold_db: -30.0,
            makeup_db: 6.0,
            ..CompressorParams::default()
        },
    };
    (eq, compressor)
}

/// `project` with two reverbs more, every track sending to each; with
/// [`Case::four_reverbs`], four reverbs play.
fn with_four_reverbs(mut project: Project) -> Project {
    let mut returns = *project.returns();
    let reverb = ExtraReturn::Reverb(returns.reverb);
    assert!(returns.add(reverb) && returns.add(reverb));
    assert!(project.set_returns(returns));
    for t in 0..project.tracks().len() {
        project.track_mut(t).expect("a track").extra_sends_db = [-9.0, -12.0];
    }
    project
}

/// `project` with every track's rotary speaker on, turning fast.
fn with_rotary(mut project: Project) -> Project {
    for t in 0..project.tracks().len() {
        project.track_mut(t).expect("a track").rotary = RotaryParams {
            on: true,
            fast: true,
        };
    }
    project
}

/// `project` with every track's, the master's and each return's effect settings
/// automated, each lane a point on every beat swinging between a quarter and three
/// quarters of its range, so every effect's coefficients are worked out again every block.
fn with_effect_lanes(mut project: Project) -> Project {
    let swing = |range: std::ops::RangeInclusive<f32>, beat: usize, i: usize| {
        let share = if (beat + i).is_multiple_of(2) {
            0.25
        } else {
            0.75
        };
        range.start() + (range.end() - range.start()) * share
    };
    let buses: Vec<BusParam> = (BusParam::ALL.into_iter())
        .filter(|&p| p != BusParam::MasterGain && project.has_bus_param(p))
        .collect();
    for (i, param) in buses.into_iter().enumerate() {
        for beat in 0..=16 {
            let value = swing(param.range(), beat, i);
            assert!(project.set_bus_point(param, beat as u32 * PPQ, value));
        }
    }
    for t in 0..project.tracks().len() {
        for (i, e) in EffectParam::ALL[..EffectParam::TRACK].iter().enumerate() {
            let param = Param::Effect(*e);
            let range = param.range();
            for beat in 0..=16 {
                let share = if (beat + i + t).is_multiple_of(2) {
                    0.25
                } else {
                    0.75
                };
                let value = range.start() + (range.end() - range.start()) * share;
                assert!(project.set_point(t, param, beat as u32 * PPQ, value));
            }
        }
    }
    project
}

/// `project` with a tempo change every 4 bars, to 130 BPM and to 85 in turn, and every
/// track's gain and pan automated: a point on every beat, the gain swaying between its
/// fader's and 6 dB under it, the pan from side to side.
fn with_tempo_changes_and_automation(mut project: Project) -> Project {
    let sig = project.meter().at(0).signature;
    let (bar, beat) = (sig.bar(), sig.beat());
    let length = project.length();
    for (i, tick) in (4 * bar..length).step_by(4 * bar as usize).enumerate() {
        assert!(project.set_tempo(tick, if i % 2 == 0 { 130.0 } else { 85.0 }));
    }
    for track in 0..project.tracks().len() {
        let gain_db = project.tracks()[track].gain_db;
        for (i, tick) in (0..=length).step_by(beat as usize).enumerate() {
            let db = if i % 2 == 0 { gain_db } else { gain_db - 6.0 };
            let pan = (i % 5) as f32 / 2.0 - 1.0;
            assert!(project.set_point(track, Param::Gain, tick, db));
            assert!(project.set_point(track, Param::Pan, tick, pan));
        }
    }
    project
}

/// `project` at 120 BPM, its Drums track playing its own kit, and a ride in eighths from
/// start to end on top of its own part: at velocity 0.33, between the kit's soft and
/// middle ride, so each hit plays both zones. The band demo keeps the kit it took in
/// T27.2, 0.5's first Drums, whose crash, ride and bell ring their recordings' tones
/// (T24.7), each hit choking the ride's last. The library's went back to 0.4's (T27.4),
/// but four example songs keep that kit, so the case measures the tones they play.
fn with_a_ride_in_eighths(mut project: Project) -> Project {
    const RIDE: u8 = 51;
    assert!(project.set_tempo(0, 120.0));
    let length = project.length();
    let drums = (project.tracks().iter())
        .position(|t| t.name == "Drums")
        .expect("a drums track");
    let track = project.track_mut(drums).expect("the drums track");
    assert!(
        (track.instrument.zones().iter()).any(|z| z.root == RIDE && z.sound.tones.is_some()),
        "the band demo's ride rings tones"
    );
    for tick in (0..length).step_by((PPQ / 2) as usize) {
        let mut hit = Note::new(tick, PPQ / 4, RIDE);
        hit.vel = 0.33;
        track.add_note(hit).expect("room for a note");
    }
    project
}

/// `project` with everything on at once: every track's EQ and compressor, every track
/// sending to the reverb, the delay and two reverbs more (with [`Case::four_reverbs`],
/// four reverbs play), every track's rotary speaker on, turning fast, two LFOs on every
/// instrument as [`with_lfos`] gives, the master's EQ and compressor, and a tempo that
/// glides from 120 BPM to 140 over 8 bars, back over the next 8, and so on to the end.
fn with_everything(project: Project) -> Project {
    let mut project = with_rotary(with_four_reverbs(project));
    let (eq, compressor) = every_effect();
    for t in 0..project.tracks().len() {
        let track = project.track_mut(t).expect("a track");
        (track.eq, track.compressor) = (eq, compressor);
        track.sends_db = [-6.0, -12.0];
        let mut inst = (*track.instrument).clone();
        inst.voice.lfos = costly_lfos();
        track.instrument = Arc::new(inst);
    }
    let master = MasterBus {
        eq,
        compressor,
        limiter: LimiterParams::default(),
    };
    assert!(project.set_master_bus(master));
    let eight_bars = 8 * project.meter().at(0).signature.bar();
    let changes: Vec<u32> = (eight_bars..project.length())
        .step_by(eight_bars as usize)
        .collect();
    for (i, &tick) in changes.iter().enumerate() {
        assert!(project.set_tempo(tick, if i % 2 == 0 { 140.0 } else { 120.0 }));
    }
    // Every change but the last glides to the next.
    assert!(project.set_tempo(0, 120.0));
    for tick in std::iter::once(0)
        .chain(changes.iter().copied())
        .take(changes.len())
    {
        assert!(project.set_tempo_ramp(tick, true));
    }
    project
}

/// `project` with its Drums' zones with tones (its cymbals and hi-hats) sweeping up a semitone over
/// 6 s and back over the next 6, so every block of every ringing hit moves the tones'
/// pitch: the cost of a pitch that moves, where the kit's own is flat.
fn sweeping(mut project: Project) -> Project {
    let drums = (project.tracks().iter())
        .position(|t| t.name == "Drums")
        .expect("a drums track");
    let track = project.track_mut(drums).expect("the drums track");
    let mut kit = (*track.instrument).clone();
    for i in 0..kit.zones().len() {
        let zone = kit.zone_mut(i).expect("a zone");
        if zone.sound.tones.is_some() {
            zone.sound.pitch = envelope(&[(0.0, 0.0), (6.0, 1.0), (12.0, 0.0)], None);
        }
    }
    track.instrument = Arc::new(kit);
    project
}
