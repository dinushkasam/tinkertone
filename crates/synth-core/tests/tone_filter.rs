//! The tone filter, following the key, the velocity and its envelope, and the velocity
//! curve (T6.5). Each filter's response is measured as a harmonic's level with the filter
//! against the same note without it.

mod common;

use std::sync::Arc;

use synth_core::curve::{Curve, Interp, Point};
use synth_core::engine::{Command, key_freq};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{FilterMode, Instrument, InstrumentBaker, Sound, ToneFilter};
use synth_core::offline::Offline;

const SR: f32 = 48_000.0;
/// Samples in each measured window: a third of a second.
const WINDOW: usize = 16_384;
/// How far a measured filter gain may be from the analogue filter's, in dB: the bilinear
/// transform's warping takes the response an octave above the cutoff 0.08 dB lower.
const TOLERANCE_DB: f64 = 0.1;

fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Envelope {
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        vec![Interp::Linear; points.len() - 1],
    )
    .unwrap();
    Envelope::new(curve, sustain).unwrap()
}

/// Full level, held until note-off.
fn held() -> Envelope {
    envelope(&[(0.0, 1.0), (0.1, 1.0)], Some(Sustain::Point(1)))
}

/// `wave` held, quiet enough that the master's clipper never bends it, through `filter`.
fn instrument(wave: Curve, filter: Option<ToneFilter>) -> Instrument {
    let mut sound = Sound::init();
    *sound.wave_mut(0).unwrap() = wave.into();
    sound.amp = held();
    let mut inst = Instrument::new("Filtered", sound);
    inst.gain = 0.05;
    inst.filter = filter;
    inst
}

/// A low-pass at `cutoff_hz`, without resonance, key tracking, velocity or envelope.
fn low_pass(cutoff_hz: f32) -> ToneFilter {
    ToneFilter {
        mode: FilterMode::LowPass,
        cutoff_hz,
        resonance: 0.0,
        key_track: 0.0,
        velocity_octaves: 0.0,
        envelope: None,
    }
}

/// The left channel of `key` at `vel` on `inst`, from note-on for `seconds`.
fn play(inst: &Instrument, key: u8, vel: f32, seconds: f32) -> Vec<f32> {
    let mut offline = Offline::new(SR);
    offline.send(Command::SetInstrument {
        slot: 0,
        inst: Arc::new(InstrumentBaker::new().bake(inst)),
    });
    offline.send(Command::NoteOn { slot: 0, key, vel });
    let out = offline.render((seconds * SR) as usize);
    out.as_chunks::<2>().0.iter().map(|[l, _]| *l).collect()
}

/// The gain in dB `filter` gives harmonic `h` of `key` at `vel`, on a saw, measured over the
/// window starting `from` seconds into the note.
fn gain_db(filter: ToneFilter, key: u8, vel: f32, h: u32, from: f32) -> f64 {
    let window = |inst: &Instrument| {
        let start = (from * SR) as usize;
        play(inst, key, vel, from + 0.5)[start..start + WINDOW].to_vec()
    };
    let f0 = key_freq(key);
    let filtered = window(&instrument(Curve::saw(), Some(filter)));
    let open = window(&instrument(Curve::saw(), None));
    20.0 * (common::harmonic_magnitude(&filtered, SR, f0, h)
        / common::harmonic_magnitude(&open, SR, f0, h))
    .log10()
}

/// A second-order low-pass's gain in dB at `ratio` times its cutoff, with no resonance.
fn low_pass_db(ratio: f64) -> f64 {
    -10.0 * (1.0 + ratio.powi(4)).log10()
}

fn assert_near(measured: f64, expected: f64, what: &str) {
    assert!(
        (measured - expected).abs() < TOLERANCE_DB,
        "{what}: {measured:.2} dB, not {expected:.2} dB"
    );
}

#[test]
fn a_low_pass_is_3_db_down_at_its_cutoff() {
    let f0 = key_freq(60) as f32;
    assert_near(
        gain_db(low_pass(4.0 * f0), 60, 1.0, 4, 0.1),
        -3.01,
        "at the cutoff",
    );
    assert_near(
        gain_db(low_pass(4.0 * f0), 60, 1.0, 1, 0.1),
        low_pass_db(0.25),
        "below",
    );
}

#[test]
fn with_key_tracking_the_cutoff_follows_the_note_and_without_it_stays() {
    // The cutoff is set at the root key, middle C, to its 4th harmonic.
    let cutoff = 4.0 * key_freq(60) as f32;
    let tracking = ToneFilter {
        key_track: 1.0,
        ..low_pass(cutoff)
    };
    // An octave up, the 4th harmonic is twice as high: still at a tracking cutoff, an
    // octave above a fixed one.
    assert_near(
        gain_db(tracking.clone(), 72, 1.0, 4, 0.1),
        -3.01,
        "tracking",
    );
    assert_near(
        gain_db(low_pass(cutoff), 72, 1.0, 4, 0.1),
        low_pass_db(2.0),
        "fixed",
    );
    // Half tracking moves the cutoff half the octave: √2 times higher.
    let half = ToneFilter {
        key_track: 0.5,
        ..low_pass(cutoff)
    };
    assert_near(
        gain_db(half, 72, 1.0, 4, 0.1),
        low_pass_db(std::f64::consts::SQRT_2),
        "half tracking",
    );
}

#[test]
fn velocity_moves_the_cutoff_by_its_octaves_times_the_velocity() {
    let f0 = key_freq(60) as f32;
    let filter = ToneFilter {
        velocity_octaves: 1.0,
        ..low_pass(2.0 * f0)
    };
    // At full velocity the cutoff is an octave up, at the 4th harmonic; at half velocity
    // half an octave up.
    assert_near(
        gain_db(filter.clone(), 60, 1.0, 4, 0.1),
        -3.01,
        "full velocity",
    );
    assert_near(
        gain_db(filter, 60, 0.5, 4, 0.1),
        low_pass_db(std::f64::consts::SQRT_2),
        "half velocity",
    );
}

#[test]
fn the_envelope_moves_the_cutoff_by_its_depth_over_time() {
    let f0 = key_freq(60) as f32;
    // Two octaves up for 0.3 s, then down to the cutoff itself by 0.35 s, held there.
    let sweep = envelope(
        &[(0.0, 1.0), (0.3, 1.0), (0.35, 0.0), (0.4, 0.0)],
        Some(Sustain::Point(3)),
    );
    let filter = ToneFilter {
        envelope: Some((sweep, 2.0)),
        ..low_pass(f0)
    };
    assert_near(
        gain_db(filter.clone(), 60, 1.0, 4, 0.0),
        -3.01,
        "early, at 4 f0",
    );
    assert_near(gain_db(filter, 60, 1.0, 1, 0.5), -3.01, "late, at f0");
}

#[test]
fn resonance_raises_the_response_at_the_cutoff_to_q() {
    let f0 = key_freq(60) as f32;
    let resonant = |resonance| ToneFilter {
        resonance,
        ..low_pass(4.0 * f0)
    };
    // Q runs from 1/√2 at resonance 0 to 10 at resonance 1: the response at the cutoff
    // is Q.
    assert_near(
        gain_db(resonant(0.0), 60, 1.0, 4, 0.1),
        -3.01,
        "resonance 0",
    );
    assert_near(gain_db(resonant(1.0), 60, 1.0, 4, 0.1), 20.0, "resonance 1");
    let q = resonant(0.5).q();
    assert_near(
        gain_db(resonant(0.5), 60, 1.0, 4, 0.1),
        20.0 * f64::from(q).log10(),
        "resonance 0.5",
    );
    // An octave below, a second-order low-pass of Q 10 is up by 1/|1 − ¼ + j/20|.
    let below = -10.0 * ((1.0_f64 - 0.25).powi(2) + (0.5_f64 / 10.0).powi(2)).log10();
    assert_near(
        gain_db(resonant(1.0), 60, 1.0, 2, 0.1),
        below,
        "resonance 1, an octave below",
    );
}

#[test]
fn a_note_s_level_is_its_velocity_to_the_velocity_curve() {
    let level = |curve: f32, vel: f32| {
        let mut inst = instrument(Curve::sine(), None);
        inst.voice.velocity_curve = curve;
        common::rms(&play(&inst, 69, vel, 0.5)[4_800..])
    };
    // Curve 0 plays every velocity at full level, as an organ does.
    for curve in [0.0, 0.5, 1.0, 2.0, 3.0] {
        for vel in [0.25, 0.3, 0.5, 0.8, 0.9] {
            let ratio = level(curve, vel) / level(curve, 1.0);
            let expected = f64::from(vel).powf(f64::from(curve));
            assert!(
                (ratio / expected - 1.0).abs() < 1e-4,
                "curve {curve}, velocity {vel}: {ratio}, not {expected}"
            );
        }
    }
    // Even at curve 0, where 0 to the power 0 is 1, a velocity of 0 plays nothing.
    assert_eq!(level(0.0, 0.0), 0.0);
}
