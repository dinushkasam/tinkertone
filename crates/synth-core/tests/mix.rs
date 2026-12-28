//! The mix's effects through the engine (MVP design §4.3): each track's EQ, compressor
//! and sends, the reverb and delay returns, and the master's EQ, compressor and limiter.

mod common;

use std::sync::Arc;

use synth_core::automation::Param;
use synth_core::curve::Curve;
use synth_core::effects::{DelayTime, LowCut};
use synth_core::engine::{Command, GLIDE_SECONDS, RETURNS, ReturnParams, soft_clip};
use synth_core::instrument::{Instrument, InstrumentBaker, Sound};
use synth_core::mix::ExtraReturn;
use synth_core::offline::Offline;
use synth_core::song::{BAR, Note, PPQ, Project, Track};

const SR: f32 = 48_000.0;

/// Init with a saw's every harmonic: 5 ms attack, 100 ms release.
fn saw() -> Instrument {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = Curve::saw().into();
    Instrument::new("Saw", sound)
}

/// A project of `keys.len()` saw tracks at 120 BPM, each holding its key from the start
/// for `len` ticks.
fn project(keys: &[u8], len: u32) -> Project {
    let mut p = Project::default();
    for (i, &key) in keys.iter().enumerate() {
        let mut track = Track::new(format!("Saw {i}"), saw());
        track.add_note(Note::new(0, len, key)).unwrap();
        if i == 0 {
            *p.track_mut(0).unwrap() = track;
        } else {
            p.add_track(track).unwrap();
        }
    }
    p
}

/// An offline engine with `p`'s instruments, strips, returns, master and song, playing.
fn playing(p: &Project) -> Offline {
    let mut offline = Offline::new(SR);
    let any_solo = p.any_solo();
    for (slot, track) in p.tracks().iter().enumerate() {
        let inst = Arc::new(InstrumentBaker::new().bake(&track.instrument));
        offline.send(Command::SetInstrument { slot, inst });
        let strip = track.strip(any_solo, SR);
        offline.send(Command::SetStrip { track: slot, strip });
    }
    for (bus, params) in p.return_params(SR).into_iter().enumerate() {
        offline.send(Command::SetReturn { bus, params });
    }
    let params = p.master_params(SR);
    offline.send(Command::SetMaster { params });
    offline.send(Command::SetSong(Arc::new(p.compile(SR))));
    offline.send(Command::Play);
    offline
}

/// The left channel of `frames` frames of `offline`.
fn left(offline: &mut Offline, frames: usize) -> Vec<f32> {
    let out = offline.render(frames);
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

/// The left channel of `seconds` of `p`.
fn render(p: &Project, seconds: f32) -> Vec<f32> {
    left(&mut playing(p), (seconds * SR) as usize)
}

/// 16 384 samples from 0.3 s in: the notes held and steady.
fn steady(out: &[f32]) -> &[f32] {
    let start = (0.3 * SR) as usize;
    &out[start..start + 16_384]
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The first sample after which `out` is silent.
fn silent_from(out: &[f32]) -> usize {
    out.iter().rposition(|&s| s != 0.0).map_or(0, |i| i + 1)
}

/// The glide's share at engine sample `i` of a change sent before sample `at`.
fn along(i: usize, at: usize) -> f32 {
    let glide = (GLIDE_SECONDS * SR).round() as usize;
    (i + 1).saturating_sub(at).min(glide) as f32 / glide as f32
}

#[test]
fn a_tracks_eq_changes_its_spectrum() {
    // A2 is 110 Hz: a 12 dB peak on its 10th harmonic, narrow enough to leave the 2nd.
    let plain = project(&[45], 4 * PPQ);
    let mut peaked = plain.clone();
    let eq = &mut peaked.track_mut(0).unwrap().eq;
    (eq.peak.freq_hz, eq.peak.gain_db, eq.peak.q) = (1_100.0, 12.0, 4.0);
    let (plain_out, peaked_out) = (render(&plain, 1.0), render(&peaked, 1.0));
    let level = |out: &[f32], h| common::harmonic_db(steady(out), SR, 110.0, h);
    let tenth = level(&peaked_out, 10) - level(&plain_out, 10);
    assert!((tenth - 12.0).abs() < 0.5, "10th harmonic up {tenth:.2} dB");
    let second = level(&peaked_out, 2) - level(&plain_out, 2);
    assert!(second.abs() < 0.5, "2nd harmonic moved {second:.2} dB");
    // A low cut at 220 Hz, an octave above the fundamental, takes it well down.
    let mut cut = plain.clone();
    cut.track_mut(0).unwrap().eq.low_cut = LowCut {
        on: true,
        freq_hz: 220.0,
    };
    let fundamental = |out: &[f32]| common::harmonic_magnitude(steady(out), SR, 110.0, 1);
    let drop = db(fundamental(&render(&cut, 1.0)) / fundamental(&plain_out));
    assert!(drop < -10.0, "fundamental {drop:.1} dB");
}

#[test]
fn a_tracks_compressor_lowers_loud_passages_and_its_meter_shows_how_far() {
    let plain = project(&[45, 64], 4 * PPQ);
    let mut squeezed = plain.clone();
    let compressor = &mut squeezed.track_mut(0).unwrap().compressor;
    compressor.on = true;
    compressor.params.threshold_db = -40.0;
    compressor.params.ratio = 8.0;
    let mut offline = playing(&squeezed);
    left(&mut offline, (0.6 * SR) as usize);
    let reduction = offline.shared().track_gain_reduction_db(0);
    assert!(reduction > 15.0, "track 0 turned down {reduction:.1} dB");
    assert_eq!(offline.shared().track_gain_reduction_db(1), 0.0);
    // Track 0 alone, squeezed and not.
    let alone = |p: &Project| {
        let mut p = p.clone();
        p.track_mut(1).unwrap().mute = true;
        render(&p, 1.0)
    };
    let lower = db(common::rms(steady(&alone(&squeezed))) / common::rms(steady(&alone(&plain))));
    assert!(lower < -12.0, "{lower:.1} dB");
    // Switched off, it leaves the track as it was.
    squeezed.track_mut(0).unwrap().compressor.on = false;
    assert!(render(&squeezed, 1.0) == render(&plain, 1.0));
}

#[test]
fn a_reverb_send_leaves_a_tail_after_the_note_that_the_return_level_scales() {
    let dry = project(&[57], PPQ / 4);
    let dry_out = render(&dry, 2.0);
    let end = silent_from(&dry_out);
    assert!(
        end < SR as usize / 2,
        "the note and its release end by 0.5 s"
    );
    let mut wet = dry.clone();
    wet.track_mut(0).unwrap().sends_db[0] = 0.0;
    let wet_out = render(&wet, 2.0);
    assert!(
        wet_out[..end] != dry_out[..end],
        "the reverb joins the note"
    );
    let tail = &wet_out[end..end + SR as usize / 2];
    assert!(common::rms(tail) > 1e-3, "a tail after the note");
    // The return at −6 dB: past the note, the output is the tail at that gain.
    let mut quieter = wet.clone();
    let mut returns = *quieter.returns();
    returns.reverb.level_db = -6.0;
    assert!(quieter.set_returns(returns));
    let gain = quieter.return_params(SR)[0].gain;
    let quieter_out = render(&quieter, 2.0);
    for (q, w) in quieter_out[end..].iter().zip(&wet_out[end..]) {
        assert_eq!(*q, gain * w);
    }
}

#[test]
fn a_rotary_speakers_tail_rings_until_it_has_played_out() {
    let mut p = project(&[57], PPQ / 4);
    p.track_mut(0).unwrap().rotary.on = true;
    let mut offline = playing(&p);
    offline.leave_out_master();
    // A block at a time, until neither a voice nor an effect sounds: export stops there.
    let mut blocks = 0;
    while offline.active_voices() > 0 || offline.effects_ringing() || blocks == 0 {
        offline.render(32);
        blocks += 1;
        assert!(blocks < 3_000, "it stopped ringing within 2 s");
    }
    // Its delay lines and crossover held the note's last moment: all of it came out.
    let after = left(&mut offline, SR as usize / 10);
    assert!(after.iter().all(|&s| s == 0.0), "nothing came after");
}

#[test]
fn a_reverbs_tail_rings_until_it_dies_away() {
    let mut p = project(&[57], PPQ / 4);
    p.track_mut(0).unwrap().sends_db[0] = 0.0;
    let mut returns = *p.returns();
    returns.reverb.params.decay_s = 0.2;
    assert!(p.set_returns(returns));
    let mut offline = playing(&p);
    let out = left(&mut offline, SR as usize / 2);
    assert!(offline.effects_ringing() && offline.active_voices() == 0);
    assert!(out[out.len() - 100..].iter().any(|&s| s != 0.0));
    // 60 dB per 0.2 s: far below −140 dBFS within a few seconds.
    let out = left(&mut offline, 5 * SR as usize);
    assert!(!offline.effects_ringing());
    assert!(out[out.len() - 100..].iter().all(|&s| s == 0.0));
}

#[test]
fn a_delay_send_echoes_at_the_set_time_and_the_return_level_scales_it() {
    // A note, its release over by 0.25 s, echoed 0.5 s later, once.
    let mut p = project(&[57], PPQ / 4);
    p.track_mut(0).unwrap().sends_db[1] = 0.0;
    let mut returns = *p.returns();
    returns.delay.params.time = DelayTime::Ms(500.0);
    returns.delay.params.feedback = 0.0;
    assert!(p.set_returns(returns));
    let out = render(&p, 1.5);
    let delay = SR as usize / 2;
    let end = silent_from(&out[..delay]);
    assert!(end > 0 && end < delay / 2);
    assert!(
        out[..delay] == out[delay..2 * delay],
        "the echo is the note"
    );
    assert!(out[2 * delay..].iter().all(|&s| s == 0.0), "and comes once");
    // As a note value: an eighth note at 120 BPM is a quarter of a second.
    returns.delay.params.time = DelayTime::Note(0.125);
    returns.delay.level_db = -6.0;
    assert!(p.set_returns(returns));
    let gain = p.return_params(SR)[1].gain;
    let out = render(&p, 1.0);
    let eighth = delay / 2;
    for i in 0..end {
        assert_eq!(out[eighth + i], gain * out[i], "sample {i}");
    }
}

#[test]
fn a_returns_meter_shows_what_it_adds_to_the_mix() {
    // A note over by 0.25 s, echoed once 0.5 s later, 6 dB down.
    let mut p = project(&[57], PPQ / 4);
    p.track_mut(0).unwrap().sends_db[1] = 0.0;
    let mut returns = *p.returns();
    returns.delay.params.time = DelayTime::Ms(500.0);
    returns.delay.params.feedback = 0.0;
    returns.delay.level_db = -6.0;
    assert!(p.set_returns(returns));
    let mut offline = playing(&p);
    left(&mut offline, SR as usize / 2);
    let note = offline.shared().track_peaks(0);
    assert!(note[0] > 0.1 && note[1] > 0.1);
    assert_eq!(
        offline.shared().return_peaks(1),
        [0.0; 2],
        "before the echo"
    );
    left(&mut offline, SR as usize / 2);
    let gain = p.return_params(SR)[1].gain;
    assert_eq!(
        offline.shared().return_peaks(1),
        note.map(|side| gain * side)
    );
    assert_eq!(
        offline.shared().return_peaks(0),
        [0.0; 2],
        "the reverb gets nothing"
    );
}

#[test]
fn four_returns_each_play_what_their_own_send_gives_them() {
    // The reverb, the delay at 0.5 s, a delay at 0.25 s and another reverb.
    let mut p = project(&[57], 4 * PPQ);
    let mut returns = *p.returns();
    returns.delay.params.time = DelayTime::Ms(500.0);
    let mut short = returns.delay;
    short.params.time = DelayTime::Ms(250.0);
    assert!(returns.add(ExtraReturn::Delay(short)));
    assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
    assert!(p.set_returns(returns));
    let heard = |offline: &Offline| -> Vec<bool> {
        (0..RETURNS)
            .map(|bus| offline.shared().return_peaks(bus)[0] > 0.0)
            .collect()
    };
    // Each through its send alone: a reverb sounds at once, a delay at its time.
    for (bus, sounds_at) in [(0, 0.0), (1, 0.5), (2, 0.25), (3, 0.0)] {
        let mut sent = p.clone();
        *sent.track_mut(0).unwrap().send_db_mut(bus) = 0.0;
        let mut offline = playing(&sent);
        if sounds_at > 0.0 {
            left(&mut offline, ((sounds_at - 0.01) * SR) as usize);
            assert_eq!(heard(&offline), [false; RETURNS], "before return {bus}");
        }
        left(&mut offline, (0.1 * SR) as usize);
        let mut only = [false; RETURNS];
        only[bus] = true;
        assert_eq!(heard(&offline), only, "return {bus}");
    }
}

/// The largest change from one sample to the next in `out`.
fn largest_step(out: &[f32]) -> f32 {
    out.windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_removed_return_fades_out_as_itself() {
    // A held triangle sent to a reverb and an echoing delay after the first two. Removing
    // the delay turns its slot into a reverb at no level; removing the reverb moves the
    // delay into its slot. Either way, what rang fades out without a step. Each is removed
    // at four points a quarter of the note's cycle apart, so one is far from a zero crossing.
    let mut p = Project::default();
    let track = p.track_mut(0).unwrap();
    track.add_note(Note::new(0, 8 * PPQ, 57)).unwrap();
    let mut returns = *p.returns();
    let mut delay = returns.delay;
    delay.params.time = DelayTime::Ms(100.0);
    delay.params.feedback = 0.5;
    assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
    assert!(returns.add(ExtraReturn::Delay(delay)));
    assert!(p.set_returns(returns));
    p.track_mut(0).unwrap().extra_sends_db = [0.0, 0.0];
    let quarter = SR / 220.0 / 4.0;
    let cases = [3, 2]
        .into_iter()
        .flat_map(|bus| (0..4).map(move |k| (bus, k)));
    for (bus, k) in cases {
        let mut offline = playing(&p);
        let before = left(&mut offline, SR as usize + (k as f32 * quarter) as usize);
        let mut removed = p.clone();
        assert!(removed.remove_return(bus));
        let strip = removed.tracks()[0].strip(false, SR);
        offline.send(Command::SetStrip { track: 0, strip });
        for (bus, params) in removed.return_params(SR).into_iter().enumerate() {
            offline.send(Command::SetReturn { bus, params });
        }
        let after = left(&mut offline, SR as usize / 5);
        let steady = largest_step(&before[before.len() - SR as usize / 5..]);
        let step = largest_step(&after);
        assert!(
            step < 2.0 * steady,
            "return {}, cut {k}: {step} after, {steady} before",
            bus + 1
        );
    }
}

#[test]
fn a_removed_return_fades_out_on_its_own_tail_not_the_next_ones_sound() {
    // Track 1 rings Delay 2, 5 ms and echoing; track 2 starts at 1 s, sending to Reverb 3
    // or not. Delay 2 is removed at 1 s, and Reverb 3 moves into its slot, its sends with
    // it, while Delay 2 fades out over 20 ms. Fed Reverb 3's sound, its echoes would carry
    // it within the fade.
    let mut p = project(&[57], 4 * PPQ);
    let mut next = Track::new("Next", saw());
    next.add_note(Note::new(2 * PPQ, 2 * PPQ, 64)).unwrap();
    p.add_track(next).unwrap();
    let mut returns = *p.returns();
    let mut delay = returns.delay;
    delay.params.time = DelayTime::Ms(5.0);
    delay.params.feedback = 0.5;
    assert!(returns.add(ExtraReturn::Delay(delay)));
    assert!(returns.add(ExtraReturn::Reverb(returns.reverb)));
    assert!(p.set_returns(returns));
    p.track_mut(0).unwrap().extra_sends_db[0] = 0.0;
    let run = |sent: bool| {
        let mut p = p.clone();
        if sent {
            p.track_mut(1).unwrap().extra_sends_db[1] = 0.0;
        }
        let mut offline = playing(&p);
        left(&mut offline, SR as usize);
        assert!(p.remove_return(2));
        for (track, strip) in p.tracks().iter().map(|t| t.strip(false, SR)).enumerate() {
            offline.send(Command::SetStrip { track, strip });
        }
        for (bus, params) in p.return_params(SR).into_iter().enumerate() {
            offline.send(Command::SetReturn { bus, params });
        }
        let fade = left(&mut offline, (0.015 * SR) as usize);
        let fading = offline.shared().return_peaks(2)[0];
        // The meters' peaks are each buffer's: the rest of the fade goes in the first.
        left(&mut offline, SR as usize / 10);
        left(&mut offline, SR as usize / 10);
        (fade, fading, offline.shared().return_peaks(2)[0])
    };
    let (sent, fading, after) = run(true);
    let (unsent, _, quiet) = run(false);
    assert!(fading > 0.0, "Delay 2's tail rings on");
    assert!(sent == unsent, "Delay 2 takes nothing of Reverb 3's sound");
    // Once Delay 2 has faded, Reverb 3 plays its sends in the slot.
    assert!(after > 0.0 && quiet == 0.0, "{after}, {quiet}");
}

/// Sends `p`'s first track's strip and every return to `offline`, as the app does after
/// a return is added or removed.
fn send_returns(offline: &mut Offline, p: &Project) {
    let strip = p.tracks()[0].strip(false, SR);
    offline.send(Command::SetStrip { track: 0, strip });
    for (bus, params) in p.return_params(SR).into_iter().enumerate() {
        offline.send(Command::SetReturn { bus, params });
    }
}

#[test]
fn a_return_replaced_by_another_of_its_effect_starts_afresh() {
    // A short note sent to Reverb 2, a long reverb, which rings on after it; Reverb 3,
    // fed nothing, is silent.
    let mut p = Project::default();
    p.track_mut(0)
        .unwrap()
        .add_note(Note::new(0, PPQ / 4, 57))
        .unwrap();
    let mut returns = *p.returns();
    let mut long = returns.reverb;
    long.params.decay_s = 5.0;
    assert!(returns.add(ExtraReturn::Reverb(long)));
    assert!(returns.add(ExtraReturn::Reverb(long)));
    assert!(p.set_returns(returns));
    p.track_mut(0).unwrap().extra_sends_db[0] = 0.0;
    let ringing = |offline: &mut Offline| {
        left(offline, SR as usize / 2);
        assert!(offline.shared().return_peaks(2)[0] > 1e-3, "Reverb 2 rings");
    };
    // The meters' peaks are each buffer's: the 20 ms fade-out goes in the first.
    let quiet_after = |offline: &mut Offline, what: &str| {
        left(offline, SR as usize / 10);
        left(offline, SR as usize / 10);
        assert_eq!(offline.shared().return_peaks(2), [0.0; 2], "{what}");
    };

    // Reverb 2 removed: Reverb 3, fed nothing, moves into its slot, and is silent there.
    let mut offline = playing(&p);
    ringing(&mut offline);
    let mut removed = p.clone();
    assert!(removed.remove_return(2));
    send_returns(&mut offline, &removed);
    quiet_after(&mut offline, "Reverb 3 doesn't take Reverb 2's tail");

    // The last reverb removed, and another added before its tail has faded out.
    let mut one = p.clone();
    assert!(one.remove_return(3));
    let mut offline = playing(&one);
    ringing(&mut offline);
    let mut removed = one.clone();
    assert!(removed.remove_return(2));
    send_returns(&mut offline, &removed);
    left(&mut offline, 240);
    let mut added = removed.clone();
    let mut returns = *added.returns();
    assert!(returns.add(ExtraReturn::Reverb(long)));
    assert!(added.set_returns(returns));
    send_returns(&mut offline, &added);
    quiet_after(
        &mut offline,
        "the new reverb doesn't take the old one's tail",
    );
}

#[test]
fn sends_and_return_levels_glide_without_a_step() {
    let mut p = project(&[57], PPQ / 4);
    p.track_mut(0).unwrap().sends_db[1] = 0.0;
    let mut returns = *p.returns();
    returns.delay.params.time = DelayTime::Ms(500.0);
    returns.delay.params.feedback = 0.0;
    assert!(p.set_returns(returns));
    let delay = SR as usize / 2;
    let latency = Offline::new(SR).latency();
    let steady = render(&p, 1.0);
    // The send falls to −6 dB 2 400 samples into the note: the echo follows it.
    let mut lower = p.clone();
    lower.track_mut(0).unwrap().sends_db[1] = -6.0;
    let strip = lower.tracks()[0].strip(false, SR);
    let mut offline = playing(&p);
    let mut changed = left(&mut offline, 2_400);
    offline.send(Command::SetStrip { track: 0, strip });
    changed.extend(left(&mut offline, SR as usize - 2_400));
    let send = strip.sends[1];
    let end = silent_from(&steady[..delay]);
    for k in latency..end {
        let share = along(k - latency, 2_400);
        let expected = (1.0 + share * (send - 1.0)) * steady[k];
        let got = changed[delay + k];
        if share < 1.0 {
            assert!(
                (got - expected).abs() < 1e-5,
                "sample {k}: {got}, not {expected}"
            );
        } else {
            assert_eq!(got, send * steady[k], "sample {k}, after the glide");
        }
    }
    // The delay's return falls to −6 dB in the middle of the echo.
    let at = delay + 1_200;
    let [_, params, ..] = p.return_params(SR);
    let params = ReturnParams {
        gain: 0.5,
        ..params
    };
    let mut offline = playing(&p);
    let mut changed = left(&mut offline, at);
    offline.send(Command::SetReturn { bus: 1, params });
    changed.extend(left(&mut offline, SR as usize - at));
    for k in delay + latency..delay + end {
        let share = along(k - latency, at);
        let expected = (1.0 + share * (0.5 - 1.0)) * steady[k];
        if share < 1.0 {
            assert!((changed[k] - expected).abs() < 1e-5, "sample {k}");
        } else {
            assert_eq!(changed[k], 0.5 * steady[k], "sample {k}, after the glide");
        }
    }
}

#[test]
fn the_masters_eq_and_compressor_act_on_the_sum() {
    let plain = project(&[45, 64], 4 * PPQ);
    let plain_out = render(&plain, 1.0);
    let mut peaked = plain.clone();
    let mut master = *peaked.master_bus();
    (
        master.eq.peak.freq_hz,
        master.eq.peak.gain_db,
        master.eq.peak.q,
    ) = (1_100.0, 12.0, 4.0);
    assert!(peaked.set_master_bus(master));
    let level = |out: &[f32], h| common::harmonic_db(steady(out), SR, 110.0, h);
    let tenth = level(&render(&peaked, 1.0), 10) - level(&plain_out, 10);
    assert!((tenth - 12.0).abs() < 0.5, "10th harmonic up {tenth:.2} dB");

    let mut squeezed = plain.clone();
    let mut master = *squeezed.master_bus();
    master.compressor.on = true;
    master.compressor.params.threshold_db = -40.0;
    master.compressor.params.ratio = 8.0;
    assert!(squeezed.set_master_bus(master));
    let mut offline = playing(&squeezed);
    let out = left(&mut offline, SR as usize);
    let reduction = offline.shared().master_gain_reduction_db();
    assert!(reduction > 15.0, "turned down {reduction:.1} dB");
    let lower = db(common::rms(steady(&out)) / common::rms(steady(&plain_out)));
    assert!(lower < -12.0, "{lower:.1} dB");
}

#[test]
fn the_limiter_holds_the_sum_under_its_ceiling() {
    // Four saws 12 dB up, far past full scale, under a −3 dBFS ceiling.
    let mut p = project(&[45, 52, 57, 64], 4 * PPQ);
    p.set_master_gain_db(12.0);
    let mut master = *p.master_bus();
    master.limiter.ceiling_db = -3.0;
    assert!(p.set_master_bus(master));
    let ceiling = 10_f32.powf(-3.0 / 20.0);
    let mut offline = playing(&p);
    let out = offline.render(SR as usize);
    assert!(out.iter().all(|s| s.abs() <= ceiling));
    let loudest = out.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(loudest > 0.99 * ceiling, "{loudest}");
    assert!(offline.shared().master_peak() <= ceiling);
    assert!(offline.shared().limiter_gain_reduction_db() > 6.0);
    // At its default ceiling, −1 dBFS, where the clipper's knee is, nothing is bent.
    master.limiter.ceiling_db = -1.0;
    assert!(p.set_master_bus(master));
    let ceiling = 10_f32.powf(-1.0 / 20.0);
    let out = playing(&p).render(SR as usize);
    assert!(out.iter().all(|&s| s.abs() <= ceiling && soft_clip(s) == s));
}

/// `p` rendered in three buffers of 0.1 s, with `between` sent after the first.
fn with_between(p: &Project, between: Option<Command>) -> Vec<f32> {
    let mut offline = playing(p);
    let buffer = SR as usize / 10;
    let mut out = offline.render(buffer);
    if let Some(command) = between {
        offline.send(command);
    }
    out.extend(offline.render(2 * buffer));
    out
}

/// Track 0 with a resonant EQ and a compressor working hard, as one track among others.
fn with_effects_on_track_0(mut p: Project) -> Project {
    let track = p.track_mut(0).unwrap();
    (
        track.eq.peak.freq_hz,
        track.eq.peak.gain_db,
        track.eq.peak.q,
    ) = (900.0, 12.0, 8.0);
    track.compressor.on = true;
    track.compressor.params.threshold_db = -40.0;
    p
}

#[test]
fn a_tracks_effects_move_with_it() {
    let p = with_effects_on_track_0(project(&[45, 64], 4 * PPQ));
    let mut moved = p.clone();
    assert!(moved.move_track(0, 1));
    let song = Arc::new(moved.compile(SR));
    let command = Command::MoveTrack {
        from: 0,
        to: 1,
        song,
    };
    let out = with_between(&p, Some(command));
    assert!(out.iter().any(|&s| s != 0.0));
    assert!(
        out == with_between(&p, None),
        "the move changed nothing heard"
    );
}

#[test]
fn a_tracks_effects_move_down_when_a_track_before_it_goes() {
    // Track 0 is silent; track 1 has the effects and moves into its place.
    let mut p = with_effects_on_track_0(project(&[45, 64], 4 * PPQ));
    assert!(p.move_track(0, 1));
    let empty = Track::new("Empty", saw());
    *p.track_mut(0).unwrap() = empty;
    let mut removed = p.clone();
    removed.remove_track(0).unwrap();
    let song = Arc::new(removed.compile(SR));
    let out = with_between(&p, Some(Command::RemoveTrack { track: 0, song }));
    assert!(out.iter().any(|&s| s != 0.0));
    assert!(
        out == with_between(&p, None),
        "the removal changed nothing heard"
    );
}

#[test]
fn automation_reaches_each_points_value_on_its_sample_through_a_tempo_change() {
    // A held A2 at 120 BPM, then 60 from bar 2, at the fader's 0 dB in the centre; and
    // the same with its gain and pan automated, the fader's own −30 dB and 0.9 left
    // aside. Each point lies off the blocks' edges, the second past the change.
    let mut plain = project(&[45], 3 * BAR);
    assert!(plain.set_tempo(BAR, 60.0));
    let mut automated = plain.clone();
    let track = automated.track_mut(0).unwrap();
    (track.gain_db, track.pan) = (-30.0, 0.9);
    let points = [
        (PPQ + 100, -12.0, -0.5),
        (BAR + PPQ + 100, 0.0, 0.75),
        (BAR + 3 * PPQ + 50, -20.0, 0.0),
    ];
    for (tick, db, pan) in points {
        assert!(automated.set_point(0, Param::Gain, tick, db));
        assert!(automated.set_point(0, Param::Pan, tick, pan));
    }
    let map = plain.tempo().map(SR);
    let at = |tick| map.sample(tick) as usize;
    let latency = Offline::new(SR).latency();
    let frames = at(points[2].0) + 2_000 + latency;
    let stereo = |p: &Project| playing(p).render(frames).as_chunks::<2>().0.to_vec();
    let (plain, automated) = (stereo(&plain), stereo(&automated));
    // The line is straight in ticks, so at the tempo change it is three quarters of the
    // way from the first point to the second.
    let along = (BAR - points[0].0) as f32 / (points[1].0 - points[0].0) as f32;
    let between = |a: f32, b: f32| a + along * (b - a);
    let change = (between(-12.0, 0.0), between(-0.5, 0.75));
    // Between knots, straight in samples, as gains glide.
    let (from, to) = (at(points[0].0), at(BAR));
    let middle = from + (to - from) / 3;
    let share = (middle - from) as f32 / (to - from) as f32;
    let third = (
        -12.0 + share * (change.0 + 12.0),
        -0.5 + share * (change.1 + 0.5),
    );
    let checks = [
        ("the first samples, at once", 100, (-12.0, -0.5)),
        ("before the first point", 1_000, (-12.0, -0.5)),
        ("the first point", at(points[0].0), (-12.0, -0.5)),
        ("a third of the way to the tempo change", middle, third),
        ("the tempo change", at(BAR), change),
        ("the second point", at(points[1].0), (0.0, 0.75)),
        ("the third point", at(points[2].0), (-20.0, 0.0)),
        (
            "after the last point",
            at(points[2].0) + 1_500,
            (-20.0, 0.0),
        ),
    ];
    for (name, sample, (db, pan)) in checks {
        // Against the plain track's centre, −3 dB each side.
        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let level = 10_f32.powf(db / 20.0) * std::f32::consts::SQRT_2;
        let expected = [level * angle.cos(), level * angle.sin()];
        let (plain, automated) = (plain[sample + latency], automated[sample + latency]);
        for side in 0..2 {
            assert!(plain[side].abs() > 1e-3, "{name}: the note sounds");
            let ratio = automated[side] / plain[side];
            assert!(
                (ratio - expected[side]).abs() < 1e-5,
                "{name}, side {side}: {ratio}, not {}",
                expected[side]
            );
        }
    }
}

#[test]
fn automation_glides_where_the_loop_wraps_from_a_low_point_to_a_high_one() {
    // A held A2 looping over two bars, its gain line falling from 0 dB at bar 2 to −60 dB
    // at the loop's end, and back at 0 dB from the start. The note's release, still
    // sounding as the loop wraps, and the new note rise over the glide, not in one sample.
    let mut plain = project(&[45], 3 * BAR);
    assert!(plain.set_loop_range(Some((0, 2 * BAR))));
    let mut automated = plain.clone();
    for (tick, db) in [(BAR, 0.0), (2 * BAR, -60.0)] {
        assert!(automated.set_point(0, Param::Gain, tick, db));
    }
    let wrap = plain.tempo().map(SR).sample(2 * BAR) as usize;
    let glide = (GLIDE_SECONDS * SR).round() as usize;
    let latency = Offline::new(SR).latency();
    let render = |p: &Project| {
        let mut offline = playing(p);
        offline.send(Command::SetLoop(p.loop_samples(SR)));
        left(&mut offline, wrap + 2 * glide + latency)
    };
    let (plain, automated) = (render(&plain), render(&automated));
    let low = 10_f32.powf(-3.0);
    for i in [
        0,
        1,
        glide / 4,
        glide / 2,
        3 * glide / 4,
        glide,
        2 * glide - 1,
    ] {
        let k = wrap + i + latency;
        assert!(
            plain[k].abs() > 1e-3,
            "{i} samples after the wrap: it sounds"
        );
        let ratio = automated[k] / plain[k];
        let expected = 1.0 + (low - 1.0) * glide.saturating_sub(i) as f32 / glide as f32;
        assert!(
            (ratio - expected).abs() < 1e-4,
            "{i} samples after the wrap: {ratio}, not {expected}"
        );
    }
}

#[test]
fn automation_follows_its_line_while_the_track_is_silent() {
    // Silent for a bar, then a held A2, while the gain line climbs from −40 dB to 0 dB
    // over two bars: the note starts on the line, not where it was when the track fell
    // silent.
    let mut plain = Project::default();
    let mut track = Track::new("Saw", saw());
    track.add_note(Note::new(BAR, BAR, 45)).unwrap();
    *plain.track_mut(0).unwrap() = track;
    let mut automated = plain.clone();
    for (tick, db) in [(0, -40.0), (2 * BAR, 0.0)] {
        assert!(automated.set_point(0, Param::Gain, tick, db));
    }
    let map = plain.tempo().map(SR);
    let (onset, end) = (map.sample(BAR) as usize, map.sample(2 * BAR) as usize);
    let latency = Offline::new(SR).latency();
    let render = |p: &Project| left(&mut playing(p), onset + 1_000 + latency);
    let (plain, automated) = (render(&plain), render(&automated));
    for i in [1, 100, 500] {
        let k = onset + i + latency;
        assert!(
            plain[k].abs() > 1e-4,
            "{i} samples into the note: it sounds"
        );
        let db = -40.0 + 40.0 * (onset + i) as f32 / end as f32;
        let expected = 10_f32.powf(db / 20.0);
        let ratio = automated[k] / plain[k];
        assert!(
            (ratio / expected - 1.0).abs() < 1e-4,
            "{i} samples into the note: {ratio}, not {expected}"
        );
    }
}

#[test]
fn automation_runs_straight_in_ticks_through_a_tempo_ramp() {
    // A held A2 while 60 BPM glides to 120 over bar 1, its gain line from −30 dB at the
    // start to 0 dB at bar 2: at each sample, the line's value at that sample's tick.
    // Straight in samples, it would be 2.5 dB louder halfway.
    let mut plain = project(&[45], 2 * BAR);
    assert!(plain.set_tempo(0, 60.0) && plain.set_tempo(BAR, 120.0));
    assert!(plain.set_tempo_ramp(0, true));
    let mut automated = plain.clone();
    for (tick, db) in [(0, -30.0), (BAR, 0.0)] {
        assert!(automated.set_point(0, Param::Gain, tick, db));
    }
    let map = plain.tempo().map(SR);
    let latency = Offline::new(SR).latency();
    let frames = map.sample(BAR) as usize + latency + 1_000;
    let left = |p: &Project| left(&mut playing(p), frames);
    let (plain, automated) = (left(&plain), left(&automated));
    for tick in [PPQ / 2, PPQ + 100, 2 * PPQ, 3 * PPQ + 333] {
        // The first sample from the tick's on where the note is well away from 0.
        let from = map.sample(tick) as usize;
        let sample = (from..).find(|&i| plain[i + latency].abs() > 0.05).unwrap();
        let want = -30.0 + 30.0 * map.tick(sample as u64) / f64::from(BAR);
        let got = db(f64::from(
            automated[sample + latency] / plain[sample + latency],
        ));
        assert!(
            (got - want).abs() < 1e-3,
            "tick {tick}: {got} dB, not {want}"
        );
    }
}
