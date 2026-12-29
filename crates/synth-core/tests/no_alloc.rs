//! The audio path must not allocate or free memory.

use std::sync::Arc;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use synth_core::automation::{BusParam, EffectParam, Param};
use synth_core::bake::Baker;
use synth_core::curve::{Curve, Interp, Point};
use synth_core::effects::{
    Compressor, CompressorCoefficients, CompressorParams, Delay, DelayCoefficients, DelayParams,
    DelayTime, Eq, EqCoefficients, EqParams, Limiter, LimiterCoefficients, LimiterParams, LowCut,
    Peak, Reverb, ReverbCoefficients, ReverbParams, Rotary, RotaryCoefficients, RotaryParams,
};
use synth_core::engine::{
    Command, Engine, MidiEvent, PREVIEW_SLOT, PreviewMix, Retired, SPECTRUM_CAPACITY, Strip, Tap,
};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    BakedInstrument, FilterMode, Instrument, InstrumentBaker, NoiseBand, NoiseFilter, NoiseLayer,
    Sound, ToneFilter, VoiceSettings, Zone,
};
use synth_core::lfo::{Lfo, LfoRate, LfoShape, LfoSync, LfoTarget};
use synth_core::loudness::Metered;
use synth_core::mix::{CompressorSettings, ExtraReturn, MasterBus, Returns};
use synth_core::partials::{Beat, MAX_PARTIALS, Partial, Partials};
use synth_core::song::{BAR, Event, Note, Project, TimeSignature, Track};
use synth_core::tones::{MAX_TONE_GROUPS, MAX_TONES, Tone, ToneGroup, Tones};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Two keyframes morphing back and forth, a looping pitch envelope (vibrato), four
/// filtered noise bands that release with the note, one with a level of its own and a
/// gain over 1, a tone filter that follows the key, the velocity and an envelope, and
/// three unison copies spread around a place set by the key, varying from note to note,
/// with two LFOs: a random one on the pitch fading in on each note, and a saw on the
/// cutoff following the beat at a note value.
fn moving_instrument() -> Instrument {
    let linear = |points: &[(f32, f32)]| {
        let pts = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        Curve::new(pts, vec![Interp::Linear; points.len() - 1]).unwrap()
    };
    let mut sound = Sound::init();
    sound.push_wave(Curve::square()).unwrap();
    sound.morph = Envelope::new(
        linear(&[(0.0, 0.0), (0.01, 1.0), (0.02, 0.0)]),
        Some(Sustain::Loop(0, 2)),
    )
    .unwrap();
    sound.pitch = Envelope::new(
        linear(&[(0.0, 0.0), (0.005, 1.0), (0.01, -1.0), (0.1, 0.0)]),
        Some(Sustain::Loop(1, 2)),
    )
    .unwrap();
    let band = |mode, cutoff_hz, gain| NoiseBand {
        filter: NoiseFilter {
            mode,
            cutoff_hz,
            q: 0.7,
        },
        gain,
        level: None,
    };
    let level = Envelope::new(
        linear(&[(0.0, 0.0), (0.01, 0.5), (0.05, 0.0)]),
        Some(Sustain::Point(1)),
    )
    .unwrap();
    let own = Envelope::new(
        linear(&[(0.0, 1.0), (0.02, 0.2), (0.04, 0.6)]),
        Some(Sustain::Point(2)),
    )
    .unwrap();
    let bands = vec![
        band(FilterMode::HighPass, 7_000.0, 1.0),
        band(FilterMode::BandPass, 2_000.0, 0.5),
        band(FilterMode::LowPass, 300.0, 0.25),
        NoiseBand {
            level: Some(own),
            ..band(FilterMode::BandPass, 4_000.0, 4.0)
        },
    ];
    sound.noise = Some(NoiseLayer::new(level, bands).unwrap());
    let mut inst = Instrument::new("Moving", sound);
    inst.filter = Some(ToneFilter {
        mode: FilterMode::LowPass,
        cutoff_hz: 1_000.0,
        resonance: 0.5,
        key_track: 1.0,
        velocity_octaves: 2.0,
        envelope: Some((
            Envelope::new(
                linear(&[(0.0, 1.0), (0.1, 0.3), (0.2, 0.0)]),
                Some(Sustain::Point(1)),
            )
            .unwrap(),
            3.0,
        )),
    });
    inst.voice = VoiceSettings {
        unison: 3,
        detune_cents: 15.0,
        spread: 0.8,
        key_pan: 0.7,
        velocity_curve: 2.0,
        variation: 0.5,
        lfos: [
            Some(Lfo {
                shape: LfoShape::Random,
                rate: LfoRate::Hz(20.0),
                depth: 50.0,
                fade_in: 0.01,
                target: LfoTarget::Pitch,
                sync: LfoSync::Note,
            }),
            Some(Lfo {
                shape: LfoShape::Saw,
                rate: LfoRate::Note(1.0 / 16.0),
                depth: 2.0,
                fade_in: 0.0,
                target: LfoTarget::Filter,
                sync: LfoSync::Beat,
            }),
        ],
        ..VoiceSettings::default()
    };
    inst
}

/// `count` partials stretched like a piano string's, each quieter and shorter than the
/// last, under a level envelope that releases with the note.
fn partials(count: usize) -> Partials {
    let level = Envelope::new(
        Curve::new(
            vec![
                Point::new(0.0, 1.0),
                Point::new(0.1, 0.8),
                Point::new(0.2, 0.0),
            ],
            vec![Interp::Linear; 2],
        )
        .unwrap(),
        Some(Sustain::Point(1)),
    )
    .unwrap();
    let partials = (1..=count)
        .map(|n| {
            let n = n as f32;
            Partial {
                ratio: n * (1.0 + 0.0004 * n * n).sqrt(),
                gain: 1.0 / n,
                attack: 0.002 * n,
                decay: 2.0 / n,
                knee: Some(12.0),
                decay2: Some(4.0 / n),
                // Every other partial beats, so the beats' path runs too.
                beat: (n as usize).is_multiple_of(2).then_some(Beat {
                    hz: 1.5,
                    depth: 0.5,
                    decay: 3.0 / n,
                    phase: 90.0,
                }),
            }
        })
        .collect();
    Partials::new(level, partials).unwrap()
}

/// Two velocity layers over every key, crossfading between 0.4 and 0.6, in two choke
/// groups: the moving sound with every partial it can have softly, a saw with a few
/// partials, its own keyframe level, a boost and fine tables loudly. Each note chokes the
/// notes before it. Its LFOs move the volume and the pan, following the beat in Hz.
fn crossfading_instrument() -> Instrument {
    let mut soft = moving_instrument().zones()[0].clone();
    soft.sound.partials = Some(partials(MAX_PARTIALS));
    let mut loud = Sound::init();
    *loud.wave_mut(0).unwrap() = Curve::saw().into();
    loud.partials = Some(partials(5));
    loud.tone_level = Some(partials(1).level);
    loud.boost = 1.5;
    loud.fine_tables = true;
    let zones = vec![
        Zone {
            velocities: (0.0, 0.6),
            choke: Some(1),
            ..soft
        },
        Zone {
            velocities: (0.4, 1.0),
            choke: Some(2),
            ..Zone::everywhere(loud)
        },
    ];
    let mut inst = Instrument::from_zones("Crossfading", zones).unwrap();
    let lfo = |shape, target, depth| Lfo {
        shape,
        rate: LfoRate::Hz(7.0),
        depth,
        fade_in: 0.0,
        target,
        sync: LfoSync::Beat,
    };
    inst.voice.lfos = [
        Some(lfo(LfoShape::Triangle, LfoTarget::Volume, 12.0)),
        Some(lfo(LfoShape::Square, LfoTarget::Pan, 1.0)),
    ];
    inst
}

/// A track's strip, and the returns' and master's settings, with every effect on: the
/// rotary speaker, a resonant EQ, compressors working hard, four returns with every send
/// up and the limiter's ceiling low. `shift` moves each setting, and swaps returns 3 and
/// 4 between a delay and a reverb, for a second set to change to.
fn effects_on(project: &mut Project, shift: f32) -> (Strip, [Command; 5]) {
    let rate = 48_000.0;
    let mut eq = EqParams {
        low_cut: LowCut {
            on: true,
            freq_hz: 60.0 + 20.0 * shift,
        },
        peak: Peak {
            freq_hz: 900.0,
            gain_db: 9.0 - 12.0 * shift,
            q: 2.0,
        },
        ..EqParams::default()
    };
    eq.high_shelf.gain_db = -6.0;
    let compressor = CompressorSettings {
        on: true,
        params: CompressorParams {
            threshold_db: -30.0 + 6.0 * shift,
            makeup_db: 6.0,
            ..CompressorParams::default()
        },
    };
    let mut track = Track::new("Effects", Instrument::init());
    (track.eq, track.compressor) = (eq, compressor);
    track.rotary = RotaryParams {
        on: true,
        fast: shift > 0.5,
    };
    track.sends_db = [-3.0 * shift, -6.0 + 3.0 * shift];
    track.extra_sends_db = [-6.0, -9.0];
    let mut returns = Returns::default();
    returns.reverb.params.size = 0.3 + 0.5 * shift;
    returns.delay.params.time = DelayTime::Note(0.125 + 0.0625 * shift);
    returns.delay.params.ping_pong = shift > 0.5;
    returns.delay.level_db = -3.0 * shift;
    let (reverb, delay) = (
        ExtraReturn::Reverb(returns.reverb),
        ExtraReturn::Delay(returns.delay),
    );
    let extra = if shift > 0.5 {
        [reverb, delay]
    } else {
        [delay, reverb]
    };
    assert!(extra.into_iter().all(|bus| returns.add(bus)));
    assert!(project.set_returns(returns));
    let master = MasterBus {
        eq,
        compressor,
        limiter: LimiterParams {
            ceiling_db: -6.0 - 3.0 * shift,
        },
    };
    assert!(project.set_master_bus(master));
    assert!(project.set_tempo(0, 100.0 + 20.0 * f64::from(shift)));
    let [a, b, c, d] = project.return_params(rate);
    let commands = [
        Command::SetReturn { bus: 0, params: a },
        Command::SetReturn { bus: 1, params: b },
        Command::SetReturn { bus: 2, params: c },
        Command::SetReturn { bus: 3, params: d },
        Command::SetMaster {
            params: project.master_params(rate),
        },
    ];
    (track.strip(false, rate), commands)
}

#[test]
fn applying_commands_and_rendering_do_not_allocate() {
    let (mut engine, mut tx, mut rx) = Engine::with_queues(48_000.0, Arc::default());
    let saw = Arc::new(BakedInstrument::from_wave(
        Baker::new().bake_curve(&Curve::saw()),
    ));
    let moving = Arc::new(InstrumentBaker::new().bake(&moving_instrument()));
    // A preview of the moving instrument played legato with a quicker attack: a phrase of
    // overlapping notes joining one voice, then another in its place.
    let mut legato = moving_instrument();
    legato.voice.legato = true;
    legato.voice.attack = 0.01;
    tx.push(Command::SetInstrument {
        slot: PREVIEW_SLOT,
        inst: Arc::new(InstrumentBaker::new().bake(&legato)),
    })
    .unwrap();
    let phrase = |key: u8| -> Arc<[Event]> {
        (0..8)
            .map(|i| Event {
                at: 100 * i,
                hold: 250,
                key: key + i as u8,
                vel: 0.8,
            })
            .collect()
    };
    let (first_phrase, second_phrase) = (phrase(60), phrase(48));
    tx.push(Command::SetInstrument { slot: 0, inst: saw })
        .unwrap();
    tx.push(Command::SetInstrument {
        slot: 0,
        inst: moving,
    })
    .unwrap();
    // Track 1 crossfades two zones, legato with a quicker attack; the MIDI keyboard below
    // plays it at 0.5, and the computer keyboard joins zones and goes back.
    let mut crossfading = crossfading_instrument();
    crossfading.voice.legato = true;
    crossfading.voice.attack = 0.01;
    let crossfading = Arc::new(InstrumentBaker::new().bake(&crossfading));
    tx.push(Command::SetInstrument {
        slot: 1,
        inst: crossfading,
    })
    .unwrap();
    tx.push(Command::NoteOn {
        slot: 1,
        key: 64,
        vel: 0.5,
    })
    .unwrap();
    let mut project = Project::default();
    let (strip, commands) = effects_on(&mut project, 0.0);
    tx.push(Command::SetStrip { track: 0, strip }).unwrap();
    tx.push(Command::SetStrip { track: 1, strip }).unwrap();
    for command in commands {
        tx.push(command).unwrap();
    }
    let (changed_strip, changed) = effects_on(&mut project, 1.0);
    // A preview's own mixes, every part of them on.
    let mix = |strip| {
        Arc::new(PreviewMix {
            strip,
            returns: project.return_params(48_000.0),
            master: project.master_params(48_000.0),
        })
    };
    let (first_mix, second_mix) = (mix(strip), mix(changed_strip));
    let (first_mixed, second_mixed) = (phrase(72), phrase(36));
    // 20 notes on 16 voices: four steals.
    for key in 40..60 {
        tx.push(Command::NoteOn {
            slot: 0,
            key,
            vel: 0.8,
        })
        .unwrap();
    }
    tx.push(Command::NoteOff { key: 50 }).unwrap();
    // A song of 40 overlapping notes on 32 voices (steals again), looping every 1000
    // samples or so, through a tempo ramp and change, which time the delay again, its gain,
    // pan, sends, brightness, LFOs' rates (one following the beat) and depth, and effects
    // automated across the change, as are the master's volume and effects and the returns',
    // and with a time signature change, which the metronome looks up.
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    for i in 0..40 {
        track.add_note(Note::new(i, 40, 50 + i as u8)).unwrap();
    }
    assert!(project.set_loop_range(Some((0, 40))));
    assert!(project.set_tempo(20, 90.0) && project.set_tempo_ramp(0, true));
    for (tick, db, pan) in [(5, -12.0, -1.0), (30, 0.0, 0.5), (35, -6.0, 1.0)] {
        assert!(project.set_point(0, Param::Gain, tick, db));
        assert!(project.set_point(0, Param::Pan, tick, pan));
        assert!(project.set_point(0, Param::Send(0), tick, db));
        assert!(project.set_point(0, Param::Send(1), tick, db - 6.0));
        assert!(project.set_point(0, Param::Brightness, tick, 2.0 * pan));
        let place = 0.5 + 0.4 * pan;
        assert!(project.set_point(0, Param::LfoRate(0), tick, place));
        assert!(project.set_point(0, Param::LfoRate(1), tick, place));
        assert!(project.set_point(0, Param::LfoDepth(0), tick, place));
        assert!(project.set_bus_point(synth_core::automation::BusParam::MasterGain, tick, db));
        // Every one of the track's effect settings, from a quarter of its range to three
        // quarters and back, so each is worked out again every block.
        for (i, e) in EffectParam::ALL[..EffectParam::TRACK].iter().enumerate() {
            let range = Param::Effect(*e).range();
            let share = 0.5 + 0.25 * pan * if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let value = range.start() + (range.end() - range.start()) * share;
            assert!(project.set_point(0, Param::Effect(*e), tick, value));
        }
        // And the master's and the returns' (the reverb's and the delay's).
        let buses: Vec<BusParam> = (BusParam::ALL.into_iter())
            .filter(|&p| p != BusParam::MasterGain && project.has_bus_param(p))
            .collect();
        for (i, param) in buses.into_iter().enumerate() {
            let range = param.range();
            let share = 0.5 + 0.25 * pan * if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let value = range.start() + (range.end() - range.start()) * share;
            assert!(project.set_bus_point(param, tick, value));
        }
    }
    let three_four = TimeSignature { beats: 3, unit: 4 };
    assert!(project.set_time_signature(BAR, three_four));
    tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
        .unwrap();
    tx.push(Command::SetLoop(project.loop_samples(48_000.0)))
        .unwrap();
    tx.push(Command::Play).unwrap();
    let swapped = Arc::new(project.compile(48_000.0));
    let without_track = Arc::new(project.compile(48_000.0));
    let moved = Arc::new(project.compile(48_000.0));
    // Not a whole number of blocks.
    let mut out = vec![0.0_f32; 2 * 1000];
    let mut midi = engine.midi_queue();
    let mut played = engine.played_queue();

    assert_no_alloc(|| {
        // Recording with the metronome, while a MIDI keyboard on track 1 plays notes, one
        // held by the pedal, and the lift; each note joins the one before. The computer
        // keyboard's note on track 1 is joined by a louder one, which is let go.
        tx.push(Command::Metronome(true)).unwrap();
        tx.push(Command::Record { count_in: false }).unwrap();
        tx.push(Command::MidiTarget(1)).unwrap();
        tx.push(Command::NoteOn {
            slot: 1,
            key: 76,
            vel: 1.0,
        })
        .unwrap();
        tx.push(Command::NoteOff { key: 76 }).unwrap();
        let events = [
            MidiEvent::Pedal(true),
            MidiEvent::NoteOn { key: 70, vel: 0.5 },
            MidiEvent::NoteOff { key: 70 },
            MidiEvent::NoteOn { key: 72, vel: 1.0 },
            MidiEvent::Pedal(false),
        ];
        for event in events {
            midi.push(event).unwrap();
        }
        engine.process(&mut out);
        // A preview plays over it, gives way to another, and stops.
        tx.push(Command::Preview(Some(first_phrase))).unwrap();
        engine.process(&mut out);
        tx.push(Command::Preview(Some(second_phrase))).unwrap();
        engine.process(&mut out);
        tx.push(Command::Preview(None)).unwrap();
        engine.process(&mut out);
        // A preview through a mix of its own, another taking over as it glides, and a
        // stop, its tail ringing on.
        tx.push(Command::MixedPreview {
            phrase: first_mixed,
            mix: first_mix,
        })
        .unwrap();
        engine.process(&mut out);
        tx.push(Command::MixedPreview {
            phrase: second_mixed,
            mix: second_mix,
        })
        .unwrap();
        engine.process(&mut out);
        tx.push(Command::Preview(None)).unwrap();
        engine.process(&mut out);
        // Gains, sends and every effect gliding and fading to new settings.
        tx.push(Command::SetStrip {
            track: 0,
            strip: changed_strip,
        })
        .unwrap();
        for command in changed {
            tx.push(command).unwrap();
        }
        tx.push(Command::SetSong(swapped)).unwrap();
        tx.push(Command::Seek(100)).unwrap();
        engine.process(&mut out);
        tx.push(Command::MoveTrack {
            from: 0,
            to: 3,
            song: moved,
        })
        .unwrap();
        engine.process(&mut out);
        tx.push(Command::RemoveTrack {
            track: 0,
            song: without_track,
        })
        .unwrap();
        engine.process(&mut out);
        tx.push(Command::Stop).unwrap();
        engine.process(&mut out);
        // The effects' tails ring on.
        engine.process(&mut out);
        // A count-in's clicks.
        tx.push(Command::Record { count_in: true }).unwrap();
        engine.process(&mut out);
        tx.push(Command::Stop).unwrap();
        engine.process(&mut out);
    });

    assert!(played.pop().is_ok(), "notes were recorded");

    let retired: Vec<Retired> = std::iter::from_fn(|| rx.pop().ok()).collect();
    assert!(matches!(retired[0], Retired::Instrument(_)));
    let phrases = retired.iter().filter(|r| matches!(r, Retired::Phrase(_)));
    assert_eq!(phrases.count(), 4, "every phrase came back");
    let mixes = retired.iter().filter(|r| matches!(r, Retired::Mix(_)));
    assert_eq!(mixes.count(), 2, "both mixes came back");
    assert!(retired.iter().any(|r| matches!(r, Retired::Song(_))));
    assert!(out.iter().any(|&s| s != 0.0));
}

#[test]
fn the_loudness_meter_does_not_allocate() {
    let rate = 48_000.0;
    let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
    let saw = Arc::new(BakedInstrument::from_wave(
        Baker::new().bake_curve(&Curve::saw()),
    ));
    tx.push(Command::SetInstrument { slot: 0, inst: saw })
        .unwrap();
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    track.add_note(Note::new(0, 2 * BAR, 60)).unwrap();
    assert!(project.set_length(2 * BAR));
    assert!(project.set_loop_range(Some((0, BAR))));
    let song = Arc::new(project.compile(rate));
    let end = song.end() as usize;
    tx.push(Command::SetSong(song)).unwrap();
    let looped = project.loop_samples(rate);
    let mut out = vec![0.0_f32; 2 * 1000];
    let mut metered = engine.loudness_queue();
    let mut render = |engine: &mut Engine, frames: usize| {
        for _ in 0..frames.div_ceil(1000) {
            engine.process(&mut out);
        }
    };

    assert_no_alloc(|| {
        // Passes of the loop, a revision of the song during one, a seek into it, then
        // the song to its end without it.
        tx.push(Command::SetLoop(looped)).unwrap();
        tx.push(Command::Revision(1)).unwrap();
        tx.push(Command::Play).unwrap();
        render(&mut engine, end);
        tx.push(Command::Revision(2)).unwrap();
        render(&mut engine, end);
        tx.push(Command::Seek(1000)).unwrap();
        render(&mut engine, end / 4);
        tx.push(Command::SetLoop(None)).unwrap();
        tx.push(Command::Stop).unwrap();
        tx.push(Command::Seek(0)).unwrap();
        tx.push(Command::ResetLoudness).unwrap();
        tx.push(Command::Play).unwrap();
        render(&mut engine, end + 2000);
    });

    let events: Vec<Metered> = std::iter::from_fn(|| metered.pop().ok()).collect();
    let ends = (events.iter())
        .filter(|m| matches!(m, Metered::End { .. }))
        .count();
    assert!(ends >= 4, "loop passes and the song's end: {ends}");
    assert!(events.contains(&Metered::Broken), "the seek broke a pass");
    assert!(events.contains(&Metered::Reset));
    let steps = events.iter().filter(|m| matches!(m, Metered::Step { .. }));
    assert!(steps.count() > 20);
}

#[test]
fn a_full_loudness_queue_does_not_allocate() {
    let rate = 48_000.0;
    let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
    let saw = Arc::new(BakedInstrument::from_wave(
        Baker::new().bake_curve(&Curve::saw()),
    ));
    tx.push(Command::SetInstrument { slot: 0, inst: saw })
        .unwrap();
    // A bar, 2 s at 120 BPM (20 steps of 4,800 samples), looped.
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    track.add_note(Note::new(0, BAR, 60)).unwrap();
    assert!(project.set_length(BAR));
    assert!(project.set_loop_range(Some((0, BAR))));
    tx.push(Command::SetSong(Arc::new(project.compile(rate))))
        .unwrap();
    tx.push(Command::SetLoop(project.loop_samples(rate)))
        .unwrap();
    // A queue of 4, which a play fills in 0.3 s.
    let mut metered = engine.loudness_queue_of(4);
    let mut out = vec![0.0_f32; 2 * 93_600];
    let mut drained: [Vec<Metered>; 4] = std::array::from_fn(|_| Vec::with_capacity(8));

    assert_no_alloc(|| {
        let mut render =
            |engine: &mut Engine, frames: usize| engine.process(&mut out[..2 * frames]);
        tx.push(Command::Play).unwrap();
        // To 1.95 s: the start and three steps fit, the rest are lost.
        render(&mut engine, 93_600);
        drained[0].extend(std::iter::from_fn(|| metered.pop().ok()));
        // Past the loop's end: its last step, and the pass broken, not ended.
        render(&mut engine, 4_800);
        drained[1].extend(std::iter::from_fn(|| metered.pop().ok()));
        // The next pass fills the queue again, and a reset waits for room.
        render(&mut engine, 48_000);
        tx.push(Command::ResetLoudness).unwrap();
        render(&mut engine, 32);
        drained[2].extend(std::iter::from_fn(|| metered.pop().ok()));
        // With room, it goes first, at the next step.
        render(&mut engine, 4_800);
        drained[3].extend(std::iter::from_fn(|| metered.pop().ok()));
    });

    let kinds = |events: &[Metered]| -> Vec<&'static str> {
        (events.iter())
            .map(|m| match m {
                Metered::Step { .. } => "step",
                Metered::Start => "start",
                Metered::End { .. } => "end",
                Metered::Broken => "broken",
                Metered::Reset => "reset",
            })
            .collect()
    };
    assert_eq!(kinds(&drained[0]), ["start", "step", "step", "step"]);
    assert_eq!(kinds(&drained[1]), ["step", "broken", "start"]);
    assert_eq!(kinds(&drained[2]), ["step"; 4]);
    assert_eq!(kinds(&drained[3]), ["reset", "step"]);
}

#[test]
fn the_spectrum_tap_sends_the_strip_shown_drops_what_doesnt_fit_and_does_not_allocate() {
    let rate = 48_000.0;
    let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
    let saw = Arc::new(BakedInstrument::from_wave(
        Baker::new().bake_curve(&Curve::saw()),
    ));
    tx.push(Command::SetInstrument { slot: 0, inst: saw })
        .unwrap();
    // Track 0 plays a note for a bar; track 1 is silent.
    let mut project = Project::default();
    for name in ["Track 2", "Track 3"] {
        project
            .add_track(Track::new(name, Instrument::init()))
            .unwrap();
    }
    let track = project.track_mut(0).unwrap();
    track.add_note(Note::new(0, BAR, 60)).unwrap();
    assert!(project.set_length(BAR));
    tx.push(Command::SetSong(Arc::new(project.compile(rate))))
        .unwrap();
    // Track 0 moved last, then the first removed, then the one sounding.
    let mut moved = project.clone();
    assert!(moved.move_track(0, 2));
    let mut removed = moved.clone();
    removed.remove_track(0).unwrap();
    let mut gone = removed.clone();
    gone.remove_track(1).unwrap();
    let [moved, removed, gone] = [moved, removed, gone].map(|p| Arc::new(p.compile(rate)));
    let mut spectrum = engine.spectrum_queue();
    let mut out = vec![0.0_f32; 2 * 20_000];
    // Per tap: how many samples came, and their largest level.
    let mut heard = [(0_usize, 0.0_f32); 8];

    assert_no_alloc(|| {
        let mut hear = |engine: &mut Engine, frames: usize| {
            engine.process(&mut out[..2 * frames]);
            let mut got = (0, 0.0_f32);
            while let Ok(s) = spectrum.pop() {
                got = (got.0 + 1, got.1.max(s.abs()));
            }
            got
        };
        // Off, nothing comes.
        tx.push(Command::Play).unwrap();
        heard[0] = hear(&mut engine, 1_000);
        tx.push(Command::Tap(Some(Tap::Track(0)))).unwrap();
        heard[1] = hear(&mut engine, 1_000);
        // More than fits: the rest is dropped, and the engine plays on.
        heard[2] = hear(&mut engine, 20_000);
        tx.push(Command::Tap(Some(Tap::Master))).unwrap();
        heard[3] = hear(&mut engine, 1_000);
        // A silent track still sends its silence.
        tx.push(Command::Tap(Some(Tap::Track(1)))).unwrap();
        heard[4] = hear(&mut engine, 1_000);
        // The tap follows its track as it moves, and as a track before it goes.
        tx.push(Command::Tap(Some(Tap::Track(0)))).unwrap();
        let song = moved;
        tx.push(Command::MoveTrack {
            from: 0,
            to: 2,
            song,
        })
        .unwrap();
        heard[5] = hear(&mut engine, 1_000);
        let song = removed;
        tx.push(Command::RemoveTrack { track: 0, song }).unwrap();
        heard[6] = hear(&mut engine, 1_000);
        // Its track gone, it is off.
        let song = gone;
        tx.push(Command::RemoveTrack { track: 1, song }).unwrap();
        heard[7] = hear(&mut engine, 1_000);
    });

    assert_eq!(heard[0], (0, 0.0), "off");
    assert_eq!(heard[1].0, 1_000);
    assert!(heard[1].1 > 0.01, "track 0: {}", heard[1].1);
    assert_eq!(heard[2].0, SPECTRUM_CAPACITY, "a full queue");
    assert_eq!(heard[3].0, 1_000);
    assert!(heard[3].1 > 0.01, "the master: {}", heard[3].1);
    assert_eq!(heard[4], (1_000, 0.0), "track 1");
    assert!(heard[5].1 > 0.01, "moved to 2: {:?}", heard[5]);
    assert!(heard[6].1 > 0.01, "now 1: {:?}", heard[6]);
    assert_eq!(heard[7], (0, 0.0), "removed");
}

#[test]
fn a_mixed_preview_coming_to_rest_does_not_allocate() {
    let rate = 48_000.0;
    let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
    let saw = Arc::new(BakedInstrument::from_wave(
        Baker::new().bake_curve(&Curve::saw()),
    ));
    tx.push(Command::SetInstrument {
        slot: PREVIEW_SLOT,
        inst: saw,
    })
    .unwrap();
    let mut project = Project::default();
    let (strip, _) = effects_on(&mut project, 0.0);
    let mix = Arc::new(PreviewMix {
        strip,
        returns: project.return_params(rate),
        master: project.master_params(rate),
    });
    let phrase: Arc<[Event]> = Arc::from([Event {
        at: 0,
        hold: 4_800,
        key: 60,
        vel: 0.8,
    }]);
    let mut out = vec![0.0_f32; 2 * 4_800];
    // Its tails ring out until 4 s come out silent: longer than the delay's longest time
    // and the mix's second of rest, so by then it rests.
    let (mut silent, mut chunks) = (0, 0);

    assert_no_alloc(|| {
        tx.push(Command::MixedPreview { phrase, mix }).unwrap();
        while silent < 40 && chunks < 1_200 {
            engine.process(&mut out);
            chunks += 1;
            silent = if out.iter().all(|&s| s == 0.0) {
                silent + 1
            } else {
                0
            };
        }
        // Resting, it is left out.
        engine.process(&mut out);
    });

    assert_eq!(silent, 40, "it came to rest in {chunks} tenths of a second");
    assert!(chunks > 50, "it rang on");
}

#[test]
fn effects_do_not_allocate_as_they_process_or_change() {
    let sr = 48_000.0;
    let eq_params = |gain_db| EqParams {
        low_cut: LowCut {
            on: true,
            freq_hz: 50.0,
        },
        peak: Peak {
            freq_hz: 900.0,
            gain_db,
            q: 2.0,
        },
        ..EqParams::default()
    };
    let compressor_params = |threshold_db| CompressorParams {
        threshold_db,
        ratio: 3.0,
        knee_db: 6.0,
        attack_ms: 5.0,
        release_ms: 60.0,
        makeup_db: 2.0,
    };
    let reverb_params = |size| ReverbParams {
        size,
        decay_s: 2.0,
        damping: 0.5,
        pre_delay_ms: 20.0,
        width: 1.0,
    };
    let delay_params = |time, ping_pong| DelayParams {
        time,
        feedback: 0.6,
        high_cut_hz: 4_000.0,
        ping_pong,
    };
    // The coefficients come from the UI thread; the processors are built with the engine.
    let eq_later = EqCoefficients::new(eq_params(-6.0), sr);
    let compressor_later = CompressorCoefficients::new(compressor_params(-30.0), sr);
    let reverb_later = ReverbCoefficients::new(reverb_params(1.0), sr);
    let delay_later = DelayCoefficients::new(delay_params(DelayTime::Note(0.25), true), 100.0, sr);
    let limiter_later = LimiterCoefficients::new(LimiterParams { ceiling_db: -3.0 }, sr);
    let rotary_params = |on, fast| RotaryParams { on, fast };
    let rotary_fast = RotaryCoefficients::new(rotary_params(true, true), sr);
    let rotary_off = RotaryCoefficients::new(rotary_params(false, true), sr);
    let rotary_on = RotaryCoefficients::new(rotary_params(true, false), sr);
    let mut rotary = Rotary::new(sr, rotary_on);
    let mut eq = Eq::new(sr, EqCoefficients::new(eq_params(6.0), sr));
    let mut compressor = Compressor::new(
        sr,
        CompressorCoefficients::new(compressor_params(-12.0), sr),
    );
    let mut reverb = Reverb::new(sr, ReverbCoefficients::new(reverb_params(0.2), sr));
    let mut delay = Delay::new(
        sr,
        DelayCoefficients::new(delay_params(DelayTime::Ms(120.0), false), 100.0, sr),
    );
    let mut limiter = Limiter::new(sr, LimiterCoefficients::new(LimiterParams::default(), sr));
    let input_l: Vec<f32> = (0..1_000)
        .map(|i| ((i * 37) % 101) as f32 / 25.0 - 2.0)
        .collect();
    let input_r: Vec<f32> = input_l.iter().rev().copied().collect();
    let (mut left, mut right) = (input_l.clone(), input_r.clone());
    let mut reduction = 0.0;

    assert_no_alloc(|| {
        // Each effect gets the same loud block, as a track's or return's bus would.
        let mut run = |process: &mut dyn FnMut(&mut [f32], &mut [f32])| {
            left.copy_from_slice(&input_l);
            right.copy_from_slice(&input_r);
            process(&mut left, &mut right);
        };
        for block in 0..8 {
            if block == 2 {
                eq.set(eq_later);
                compressor.set(compressor_later);
                reverb.set(reverb_later);
                delay.set(delay_later);
                limiter.set(limiter_later);
                rotary.set(rotary_fast);
            }
            // Switched off, then on again from silence.
            if block == 5 {
                rotary.set(rotary_off);
            }
            if block == 7 {
                rotary.set(rotary_on);
            }
            // Following automation lanes, the first a jump, as the engine moves them.
            if (3..7).contains(&block) {
                let share = block as f32 / 8.0;
                let jump = block == 3;
                let eq_lane = EqCoefficients::new(eq_params(12.0 * share - 6.0), sr);
                eq.follow(eq_lane, 1_000, jump);
                let threshold = compressor_params(-40.0 + 20.0 * share);
                let compressor_lane = CompressorCoefficients::new(threshold, sr);
                compressor.follow(compressor_lane, 1_000, jump);
                let decay = [Some(0.5 + share), Some(share), None];
                reverb.follow(&reverb_later, decay, sr, 1_000, jump);
                let feedback = [Some(0.3 + 0.5 * share), Some(2_000.0 + 4_000.0 * share)];
                delay.follow(&delay_later, feedback, sr, 1_000, jump);
                rotary.follow(Some(share));
            }
            run(&mut |l, r| rotary.process(l, r));
            rotary.skip(32);
            run(&mut |l, r| eq.process(l, r));
            run(&mut |l, r| compressor.process(l, r));
            run(&mut |l, r| reverb.process(l, r));
            run(&mut |l, r| delay.process(l, r));
            run(&mut |l, r| limiter.process(l, r));
        }
        reduction = compressor.gain_reduction_db() + limiter.gain_reduction_db();
        rotary.reset();
        eq.reset();
        compressor.reset();
        reverb.reset();
        delay.reset();
        limiter.reset();
    });

    assert!(
        reduction > 0.0,
        "the compressor and limiter turned the blocks down"
    );
}

/// Cymbals of tones, crossfading by velocity: every group a third-octave apart, all the
/// tones a sound may have between them, each group's level swelling and then falling and
/// releasing with the note.
fn cymbals() -> Instrument {
    let level = Envelope::new(
        Curve::new(
            vec![
                Point::new(0.0, 0.2),
                Point::new(0.05, 1.0),
                Point::new(0.5, 0.3),
            ],
            vec![Interp::Linear; 2],
        )
        .unwrap(),
        Some(Sustain::Point(1)),
    )
    .unwrap();
    let per_group = MAX_TONES / MAX_TONE_GROUPS;
    let groups = (0..MAX_TONE_GROUPS)
        .map(|g| ToneGroup {
            level: level.clone(),
            tones: (0..per_group)
                .map(|i| Tone {
                    ratio: 0.05 * 2.0_f32.powf((g as f32 + i as f32 / per_group as f32) / 3.0),
                    gain: 1.0 / (1 + i) as f32,
                    decay: 0.1 + 0.05 * i as f32,
                })
                .collect(),
        })
        .collect();
    let mut sound = Sound::init();
    sound.tone_gain = 0.0;
    sound.tones = Some(Tones::new(groups).unwrap());
    let zone = |velocities| Zone {
        velocities,
        fixed_pitch: true,
        ..Zone::everywhere(sound.clone())
    };
    Instrument::from_zones("Cymbals", vec![zone((0.0, 0.6)), zone((0.4, 1.0))]).unwrap()
}

#[test]
fn tones_do_not_allocate_as_they_start_run_out_of_banks_and_stop() {
    let (mut engine, mut tx, _rx) = Engine::with_queues(48_000.0, Arc::default());
    tx.push(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&cymbals())),
    })
    .unwrap();
    // Each note crossfades two zones, so 16 notes ring 32 zones of tones: as many as there
    // are banks. Then 20 more, a pattern of hits, take the oldest notes' banks.
    let mut project = Project::default();
    let track = project.track_mut(0).unwrap();
    for i in 0..36 {
        let mut note = Note::new(i * 10, 200, 40 + (i % 24) as u8);
        note.vel = 0.5;
        track.add_note(note).unwrap();
    }
    tx.push(Command::SetSong(Arc::new(project.compile(48_000.0))))
        .unwrap();
    tx.push(Command::Play).unwrap();
    let mut out = vec![0.0_f32; 2 * 4_800];
    let mut heard = false;

    assert_no_alloc(|| {
        for _ in 0..40 {
            engine.process(&mut out);
            heard |= out.iter().any(|&s| s != 0.0);
        }
    });

    assert!(heard);
}
