//! Partials: recursive oscillators at any ratio to the note, each with its own attack and
//! decay, scaled by the level envelope and added to the tone (T6.4).

mod common;

use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{Instrument, InstrumentBaker, Sound, Zone};
use synth_core::offline::Offline;
use synth_core::partials::{Beat, Partial, Partials};

const SR: f32 = 48_000.0;
/// What a partial of gain 1 peaks at in the mix: full velocity, the instrument's default
/// gain of 0.5, and −3 dB at the centre.
const SCALE: f32 = 0.5 * FRAC_1_SQRT_2;
/// Half the samples of a window measured around a moment.
const HALF: usize = 4_096;

fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap();
    Envelope::new(curve, sustain).unwrap()
}

/// Full level, held until note-off, then gone at once.
fn held() -> Envelope {
    envelope(&[(0.0, 1.0), (0.1, 1.0)], Some(Sustain::Point(1)))
}

fn partial(ratio: f32, gain: f32, attack: f32, decay: f32) -> Partial {
    Partial {
        ratio,
        gain,
        attack,
        decay,
        knee: None,
        decay2: None,
        beat: None,
    }
}

/// `partials` alone, at full level while the note is held: no tone.
fn sound(partials: Vec<Partial>) -> Sound {
    let mut sound = Sound::init();
    sound.tone_gain = 0.0;
    sound.amp = held();
    sound.partials = Some(Partials::new(held(), partials).unwrap());
    sound
}

/// `seconds` of the left channel of `key` played at `vel` on `instrument`, from the
/// note-on as heard: the limiter's look-ahead is rendered and dropped first.
fn play(instrument: &Instrument, key: u8, vel: f32, seconds: f32) -> Vec<f32> {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(instrument)),
    });
    offline.send(Command::NoteOn { slot: 0, key, vel });
    let latency = offline.latency();
    left(&offline.render(latency + at(seconds)))[latency..].to_vec()
}

/// `seconds` of `key` held on `sound` at full velocity.
fn render(sound: &Sound, key: u8, seconds: f32) -> Vec<f32> {
    play(
        &Instrument::new("Partials", sound.clone()),
        key,
        1.0,
        seconds,
    )
}

fn left(out: &[f32]) -> Vec<f32> {
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

/// The sample index `seconds` into the note.
fn at(seconds: f32) -> usize {
    (seconds * SR) as usize
}

/// The window of `out` centred `seconds` into the note.
fn around(out: &[f32], seconds: f32) -> &[f32] {
    &out[at(seconds) - HALF..at(seconds) + HALF]
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The peak amplitude of a sine at 480 Hz around `seconds`, from the mean square of a
/// 100-sample cycle: the sum of two cycles' mean squares, a quarter cycle apart, so that
/// the slope of a changing level cancels out between them.
fn amplitude_480(out: &[f32], seconds: f32) -> f64 {
    let mean_square = |start: usize| common::rms(&out[start..start + 100]).powi(2);
    let centre = at(seconds);
    (mean_square(centre - 62) + mean_square(centre - 37)).sqrt()
}

#[test]
fn each_partial_sounds_at_its_ratio_and_decays_60_db_in_its_decay_time() {
    // A struck bar's first modes over A3, each dying away at its own speed.
    let settings = [
        partial(1.0, 1.0, 0.0, 3.0),
        partial(2.756, 0.6, 0.0, 1.5),
        partial(5.404, 0.4, 0.0, 0.8),
        partial(8.933, 0.3, 0.0, 0.5),
    ];
    let out = render(&sound(settings.to_vec()), 57, 0.8);
    let (early, late) = (0.15, 0.55);
    for p in settings {
        let freq = key_freq(57) * f64::from(p.ratio);
        let (found, before) = common::peak(around(&out, early), SR, freq, 50.0);
        let (_, after) = common::peak(around(&out, late), SR, freq, 50.0);
        let slope = db(after / before) / f64::from(late - early);
        let want = -60.0 / f64::from(p.decay);
        assert!(
            (found - freq).abs() < 0.05,
            "ratio {}: {found} Hz, not {freq}",
            p.ratio
        );
        assert!(
            (slope / want - 1.0).abs() < 0.001,
            "ratio {}: {slope} dB/s, not {want}",
            p.ratio
        );
    }
}

#[test]
fn a_two_stage_partial_falls_at_its_first_rate_to_the_knee_then_at_its_second() {
    // 60 dB in 1.5 s to the knee 30 dB down, at 0.75 s; then 60 dB in 4 s.
    let two_stage = Partial {
        knee: Some(30.0),
        decay2: Some(4.0),
        ..partial(480.0 / 440.0, 1.0, 0.0, 1.5)
    };
    let out = render(&sound(vec![two_stage]), 69, 1.8);
    let slope = |early: f32, late: f32| {
        db(amplitude_480(&out, late) / amplitude_480(&out, early)) / f64::from(late - early)
    };
    for ((early, late), want) in [((0.1, 0.7), -40.0), ((0.8, 1.7), -15.0)] {
        let got = slope(early, late);
        assert!(
            (got / want - 1.0).abs() < 0.001,
            "{early}–{late} s: {got} dB/s, not {want}"
        );
    }
    // The knee itself: 30 dB below the peak, where the first stage ends.
    let peak = f64::from(SCALE);
    let knee = db(amplitude_480(&out, 0.75) / peak);
    assert!((knee + 30.0).abs() < 0.03, "{knee} dB at the knee");

    // A knee the partial never reaches plays bit for bit as no second stage.
    let unreached = Partial {
        knee: Some(80.0),
        decay2: Some(0.1),
        ..partial(1.0, 0.5, 0.01, 2.0)
    };
    let one_stage = partial(1.0, 0.5, 0.01, 2.0);
    assert_eq!(
        render(&sound(vec![unreached]), 60, 1.0),
        render(&sound(vec![one_stage]), 60, 1.0)
    );
}

#[test]
fn a_beat_is_a_second_sine_its_hz_above_falling_at_its_own_decay() {
    // 480 Hz falling 60 dB in 6 s, and its beat 30 Hz above at half its gain, falling 60
    // dB in 2 s: the two apart by five of the window's bins, beyond its main lobe.
    let beating = Partial {
        beat: Some(Beat {
            hz: 30.0,
            depth: 0.5,
            decay: 2.0,
            phase: 0.0,
        }),
        ..partial(480.0 / 440.0, 0.8, 0.0, 6.0)
    };
    let out = render(&sound(vec![beating]), 69, 0.8);
    let (early, late) = (0.2, 0.6);
    for (freq, decay) in [(480.0, 6.0), (510.0, 2.0)] {
        let (found, before) = common::peak(around(&out, early), SR, freq, 10.0);
        let (_, after) = common::peak(around(&out, late), SR, freq, 10.0);
        let slope = db(after / before) / f64::from(late - early);
        let want = -60.0 / decay;
        assert!((found - freq).abs() < 0.05, "{found} Hz, not {freq}");
        assert!(
            (slope / want - 1.0).abs() < 0.001,
            "{freq} Hz: {slope} dB/s, not {want}"
        );
    }
    // At 0.4 s the beat lies its 6 dB under the partial, and 8 dB more for falling faster.
    let window = around(&out, 0.4);
    let (_, first) = common::peak(window, SR, 480.0, 10.0);
    let (_, second) = common::peak(window, SR, 510.0, 10.0);
    let want = db(0.5) - 0.4 * (30.0 - 10.0);
    let got = db(second / first);
    assert!((got - want).abs() < 0.05, "{got} dB, not {want}");
}

#[test]
fn a_beating_partial_swells_and_dips_at_its_beats_rate_from_its_phase() {
    // 480 Hz and its beat 2 Hz above, a quarter turn ahead at the start, at half its
    // gain, neither falling: the partial's level is its gain times |1 + ½·e^(iθ)|, θ a
    // quarter turn plus two turns a second.
    let gain = 0.8;
    let beating = Partial {
        beat: Some(Beat {
            hz: 2.0,
            depth: 0.5,
            decay: 1e6,
            phase: 90.0,
        }),
        ..partial(480.0 / 440.0, gain, 0.0, 1e6)
    };
    let out = render(&sound(vec![beating]), 69, 0.8);
    for t in [0.05, 0.125, 0.2, 0.3, 0.375, 0.45, 0.6, 0.7] {
        let theta = std::f64::consts::TAU * (0.25 + 2.0 * t);
        let swing = (1.0 + 0.5 * theta.cos()).hypot(0.5 * theta.sin());
        let want = f64::from(SCALE * gain) * swing;
        let got = amplitude_480(&out, t as f32);
        assert!(
            (got / want - 1.0).abs() < 0.002,
            "at {t} s: {got}, not {want}"
        );
    }
}

#[test]
fn stretched_ratios_give_a_piano_like_inharmonic_spectrum() {
    // A stiff string's overtones: n·√(1 + B·n²), relative to the first.
    let b = 0.0005_f64;
    let stretched = |n: f64| n * (1.0 + b * n * n).sqrt() / (1.0 + b).sqrt();
    let settings: Vec<Partial> = (1..=16)
        .map(|n| partial(stretched(f64::from(n)) as f32, 1.0 / n as f32, 0.0, 4.0))
        .collect();
    let f0 = key_freq(45);
    let out = render(&sound(settings), 45, 0.5);
    let window = &out[at(0.5) - 4 * HALF..at(0.5)];
    let (_, first) = common::peak(window, SR, f0, 20.0);
    for n in 1..=16 {
        let freq = f0 * stretched(f64::from(n));
        let (found, magnitude) = common::peak(window, SR, freq, 0.25 * f0);
        let level = db(magnitude / first) - db(1.0 / f64::from(n));
        assert!(
            (found - freq).abs() < 0.05,
            "overtone {n}: {found} Hz, not {freq}"
        );
        assert!(level.abs() < 0.05, "overtone {n}: {level} dB off");
    }
}

#[test]
fn a_partial_held_for_20_seconds_keeps_its_level() {
    // Rounding in each turn changes a phasor's length a little every sample; setting it
    // back to 1 once a block keeps the level within 0.001 dB over 20 s (measured 0.00002
    // dB). Without that, these drift 0.014 to 0.23 dB. The decays are so long that they
    // fall only 0.0012 dB in the 20 s, which is allowed for.
    let decay = 1e6;
    let ratios = [1.0, 2.37, 5.91, 13.3];
    let settings: Vec<Partial> = ratios
        .iter()
        .map(|&ratio| partial(ratio, 0.5, 0.01, decay))
        .collect();
    let seconds = 20.0;
    for key in [33, 57, 81] {
        let out = render(&sound(settings.clone()), key, seconds);
        let (early, late) = (0.5, seconds - 0.1);
        for ratio in ratios {
            let freq = key_freq(key) * f64::from(ratio);
            let (_, before) = common::peak(around(&out, early), SR, freq, 20.0);
            let (_, after) = common::peak(around(&out, late), SR, freq, 20.0);
            let want = -60.0 * f64::from(late - early) / f64::from(decay);
            let drift = db(after / before) - want;
            assert!(
                drift.abs() < 0.001,
                "key {key}, ratio {ratio}: {drift} dB off"
            );
        }
    }
}

#[test]
fn a_partial_rises_in_a_straight_line_over_its_attack_then_decays() {
    // 480 Hz from A4, so a cycle is 100 samples.
    let (gain, attack, decay) = (0.8, 0.1, 20.0);
    let out = render(
        &sound(vec![partial(480.0 / 440.0, gain, attack, decay)]),
        69,
        0.3,
    );
    for t in [0.025, 0.05, 0.075, 0.09, 0.15, 0.25] {
        let rise = (t / attack).min(1.0);
        let fall = 10_f32.powf(-3.0 * (t - attack).max(0.0) / decay);
        let want = f64::from(SCALE * gain * rise * fall);
        let got = amplitude_480(&out, t);
        assert!(
            (got / want - 1.0).abs() < 0.002,
            "at {t} s: {got}, not {want}"
        );
    }
}

#[test]
fn the_keyframes_own_level_moves_them_apart_from_the_partials() {
    // A sine keyframe on A3 (220 Hz), falling to a quarter over 0.6 s under its own level,
    // with a partial at 660 Hz that holds.
    let mut sound = sound(vec![partial(3.0, 0.5, 0.0, 1000.0)]);
    *sound.wave_mut(0).unwrap() = Curve::sine().into();
    sound.tone_gain = 1.0;
    sound.tone_level = Some(envelope(
        &[(0.0, 1.0), (0.6, 0.25)],
        Some(Sustain::Point(1)),
    ));
    let out = render(&sound, 57, 0.6);
    let (early, late) = (0.15, 0.5);
    let level = |t: f32| 1.0 - 0.75 * t / 0.6;
    let change = |freq: f64| {
        let (_, before) = common::peak(around(&out, early), SR, freq, 20.0);
        let (_, after) = common::peak(around(&out, late), SR, freq, 20.0);
        db(after / before)
    };
    let keyframe = change(220.0);
    let want = db(f64::from(level(late) / level(early)));
    assert!((keyframe - want).abs() < 0.1, "{keyframe} dB, not {want}");
    let partial = change(660.0);
    assert!(partial.abs() < 0.1, "the partial moved {partial} dB");
}

#[test]
fn a_partial_more_than_90_db_below_the_loudest_is_skipped() {
    // The loudest falls 60 dB in 0.6 s, so for its first 0.1 s it is more than 90 dB above
    // the faint partial at −100 dB; the quiet one, at −80 dB, sounds all along.
    let loud = partial(1.0, 1.0, 0.0, 0.6);
    let quiet = partial(2.5, 1e-4, 0.0, 10.0);
    let faint = partial(4.5, 1e-5, 0.0, 10.0);
    let with = render(&sound(vec![loud, quiet, faint]), 57, 0.7);
    let without = render(&sound(vec![loud, quiet]), 57, 0.7);
    let loud_only = render(&sound(vec![loud]), 57, 0.7);
    let early = at(0.09);
    assert_eq!(
        with[..early],
        without[..early],
        "the faint partial is skipped"
    );
    assert_ne!(
        without[..early],
        loud_only[..early],
        "the quiet partial sounds"
    );
    // Alone, the faint partial is the loudest, and sounds.
    let alone = render(&sound(vec![faint]), 57, 0.1);
    let peak = alone.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.99 * SCALE * 1e-5, "alone: peak {peak}");
    // Once the loudest has fallen within 90 dB of it, it sounds again, 20 dB below the quiet one.
    let window = around(&with, 0.55);
    let f0 = key_freq(57);
    let (_, faint_level) = common::peak(window, SR, 4.5 * f0, 20.0);
    let (_, quiet_level) = common::peak(window, SR, 2.5 * f0, 20.0);
    let level = db(faint_level / quiet_level);
    assert!((level + 20.0).abs() < 0.05, "{level} dB");
}

#[test]
fn a_partial_at_or_above_half_the_sample_rate_is_silent() {
    // A4's 60th partial is at 26.4 kHz, past 24 kHz.
    let low = partial(1.0, 1.0, 0.0, 2.0);
    let high = partial(60.0, 1.0, 0.0, 2.0);
    let both = render(&sound(vec![low, high]), 69, 0.3);
    assert_eq!(both, render(&sound(vec![low]), 69, 0.3));
    assert!(
        render(&sound(vec![high]), 69, 0.3)
            .iter()
            .all(|&s| s == 0.0)
    );
    // Pushed past it by the pitch envelope from 0.1 s to 0.2 s, a 15 kHz partial fades out
    // within a few blocks, and comes back after. The baked pitch takes 1 ms to jump.
    let mut sound = sound(vec![partial(15_000.0 / 440.0, 1.0, 0.0, 30.0)]);
    sound.pitch = envelope(
        &[
            (0.0, 0.0),
            (0.1, 0.0),
            (0.1, 12.0),
            (0.2, 12.0),
            (0.2, 0.0),
            (1.0, 0.0),
        ],
        None,
    );
    let out = render(&sound, 69, 0.3);
    let peak = |part: &[f32]| part.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(peak(&out[at(0.05)..at(0.1)]) > 0.95 * SCALE);
    assert_eq!(peak(&out[at(0.1) + 128..at(0.199)]), 0.0);
    assert!(peak(&out[at(0.25)..]) > 0.9 * SCALE);
}

#[test]
fn the_level_envelope_scales_every_partial() {
    let settings = vec![partial(1.0, 1.0, 0.0, 5.0), partial(3.3, 0.5, 0.02, 2.0)];
    let full = render(&sound(settings.clone()), 57, 0.5);
    // A step from full level to a quarter at 0.3 s.
    let mut stepped = sound(settings);
    stepped.partials.as_mut().unwrap().level =
        envelope(&[(0.0, 1.0), (0.3, 1.0), (0.3, 0.25), (1.0, 0.25)], None);
    let out = render(&stepped, 57, 0.5);
    assert_eq!(out[..at(0.29)], full[..at(0.29)]);
    let quarter: Vec<f32> = full[at(0.31)..].iter().map(|s| 0.25 * s).collect();
    assert_eq!(out[at(0.31)..], quarter);
}

#[test]
fn a_fixed_pitch_zone_tunes_its_partials_to_its_root() {
    let drum = Zone {
        keys: (40, 80),
        root: 60,
        fixed_pitch: true,
        ..Zone::everywhere(sound(vec![
            partial(1.0, 1.0, 0.0, 2.0),
            partial(1.593, 0.7, 0.0, 1.0),
        ]))
    };
    let instrument = Instrument::from_zones("Drum", vec![drum]).unwrap();
    for key in [40, 72, 80] {
        let out = play(&instrument, key, 1.0, 0.3);
        for ratio in [1.0, 1.593] {
            let freq = key_freq(60) * ratio;
            let (found, _) = common::peak(around(&out, 0.15), SR, freq, 50.0);
            assert!(
                (found - freq).abs() < 0.05,
                "key {key}: {found} Hz, not {freq}"
            );
        }
    }
}

#[test]
fn partials_add_to_the_tone() {
    let mut both = sound(vec![
        partial(2.41, 0.5, 0.01, 1.0),
        partial(3.7, 0.3, 0.0, 0.5),
    ]);
    *both.wave_mut(0).unwrap() = Curve::sine().into();
    both.tone_gain = 0.8;
    let mut tone = both.clone();
    tone.partials = None;
    let mut partials = both.clone();
    partials.tone_gain = 0.0;
    let (sum, tone, partials) = (
        render(&both, 57, 0.3),
        render(&tone, 57, 0.3),
        render(&partials, 57, 0.3),
    );
    let worst = sum
        .iter()
        .zip(tone.iter().zip(&partials))
        .map(|(s, (t, p))| (s - (t + p)).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-6, "{worst}");
    assert!(partials.iter().any(|&s| s.abs() > 0.1));
}

#[test]
fn partials_release_with_the_amp_envelope() {
    // Amp falls from full to silence over 0.1 s after note-off; 480 Hz decays slowly.
    let (gain, decay) = (1.0, 30.0);
    let mut sound = sound(vec![partial(480.0 / 440.0, gain, 0.0, decay)]);
    sound.amp = envelope(
        &[(0.0, 1.0), (0.1, 1.0), (0.2, 0.0)],
        Some(Sustain::Point(1)),
    );
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(&Instrument::new("Release", sound))),
    });
    offline.send(Command::NoteOn {
        slot: 0,
        key: 69,
        vel: 1.0,
    });
    let held = left(&offline.render(at(0.3)));
    offline.send(Command::NoteOff { key: 69 });
    let released = left(&offline.render(at(0.15)));
    // Both heard the limiter's look-ahead late.
    let latency = offline.latency();
    let late = latency as f32 / SR;
    let before = amplitude_480(&held, 0.29 + late);
    let half_way = amplitude_480(&released, 0.05 + late);
    let want = 0.5 * 10_f64.powf(-3.0 * 0.06 / f64::from(decay));
    assert!(
        (half_way / before / want - 1.0).abs() < 0.002,
        "{half_way} after {before}"
    );
    assert!(released[at(0.1) + latency..].iter().all(|&s| s == 0.0));
    assert_eq!(offline.active_voices(), 0);
}

#[test]
fn a_velocity_crossfade_plays_each_zones_partials_at_its_weight() {
    let layer = |velocities, partials| Zone {
        velocities,
        ..Zone::everywhere(sound(partials))
    };
    let soft = vec![partial(1.5, 1.0, 0.0, 2.0)];
    let loud = vec![partial(2.5, 0.8, 0.005, 1.0)];
    let instrument = |zones| Instrument::from_zones("Layers", zones).unwrap();
    let crossfade = instrument(vec![
        layer((0.0, 0.75), soft.clone()),
        layer((0.25, 1.0), loud.clone()),
    ]);
    // At 0.5, each zone has half the weight.
    let both = play(&crossfade, 57, 0.5, 0.3);
    let soft_alone = play(
        &instrument(vec![layer((0.0, 1.0), soft.clone())]),
        57,
        0.5,
        0.3,
    );
    let loud_alone = play(&instrument(vec![layer((0.0, 1.0), loud)]), 57, 0.5, 0.3);
    let worst = both
        .iter()
        .zip(soft_alone.iter().zip(&loud_alone))
        .map(|(b, (s, l))| (b - 0.5 * (s + l)).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-6, "{worst}");
    // Skipping looks across both zones: the louder layer's partial 100 dB down is skipped.
    let faint = vec![partial(2.5, 1e-5, 0.0, 1.0)];
    let skipping = instrument(vec![layer((0.0, 0.75), soft), layer((0.25, 1.0), faint)]);
    let half: Vec<f32> = soft_alone.iter().map(|s| 0.5 * s).collect();
    assert_eq!(play(&skipping, 57, 0.5, 0.3), half);
}
