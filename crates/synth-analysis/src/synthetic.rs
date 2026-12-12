//! Made-up notes whose overtones, stretch, vibrato, noise and decays are known, for the
//! tests to recover.

use std::f64::consts::TAU;

use synth_core::instrument::{FilterMode, NoiseFilter};

use crate::noise::Band;
use crate::resynth;

pub const SR: f32 = 44_100.0;

/// A sustained note like a flute's: `harmonics` falling 4 dB each, a vibrato of
/// ±`vibrato_cents` at 5 Hz, a 80 ms attack, held until `release` seconds, then a 0.25 s
/// release; plus noise in `bands` following the level. `seconds` long. As a player's
/// does, it drifts while held: its pitch rises `drift_cents`, its level `swell_db` and
/// its vibrato's depth `deepen_cents` from start to release.
#[derive(Clone, Debug)]
pub struct Sustained {
    pub f0: f32,
    pub harmonics: usize,
    pub vibrato_cents: f32,
    pub drift_cents: f32,
    pub swell_db: f32,
    pub deepen_cents: f32,
    pub release: f32,
    pub seconds: f32,
    pub bands: Vec<Band>,
}

impl Sustained {
    /// A4 with 10 harmonics, ±10 cents of vibrato, drifting up 8 cents and 2 dB, let go
    /// at 1.5 s, 2 s long, with a little breath noise.
    pub fn flute() -> Sustained {
        Sustained {
            f0: 440.0,
            harmonics: 10,
            vibrato_cents: 10.0,
            drift_cents: 8.0,
            swell_db: 2.0,
            deepen_cents: 0.0,
            release: 1.5,
            seconds: 2.0,
            bands: vec![Band {
                filter: NoiseFilter {
                    mode: FilterMode::BandPass,
                    cutoff_hz: 3000.0,
                    q: 1.0,
                },
                gain: 0.004,
            }],
        }
    }

    /// How far through its hold the note is at `t`, 0 to 1.
    fn held(&self, t: f32) -> f32 {
        (t / self.release).min(1.0)
    }

    /// The note's level at `t`, 0 to 1.
    pub fn level(&self, t: f32) -> f32 {
        let attack = (t / 0.08).min(1.0);
        let swell = 10.0_f32.powf(self.swell_db * (self.held(t) - 1.0) / 20.0);
        let release = if t < self.release {
            1.0
        } else {
            10.0_f32.powf(-3.0 * (t - self.release) / 0.25)
        };
        attack * swell * release
    }

    pub fn signal(&self) -> Vec<f32> {
        let len = (self.seconds * SR) as usize;
        let mut phase = 0.0_f64;
        let tone: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / SR;
                let depth = self.vibrato_cents + self.deepen_cents * self.held(t);
                let cents = depth * (std::f32::consts::TAU * 5.0 * t).sin()
                    + self.drift_cents * self.held(t);
                phase += f64::from(self.f0 * (cents / 1200.0).exp2() / SR);
                let sum: f64 = (1..=self.harmonics)
                    .map(|k| {
                        let amp = 10.0_f64.powf(-4.0 * (k - 1) as f64 / 20.0);
                        amp * (TAU * k as f64 * phase).sin()
                    })
                    .sum();
                0.2 * self.level(t) * sum as f32
            })
            .collect();
        let hop = 441;
        let levels: Vec<f32> = (0..len / hop + 1)
            .map(|j| self.level((j * hop) as f32 / SR))
            .collect();
        let noise = resynth::noise(&self.bands, &levels, hop, SR, len, 3);
        tone.iter().zip(&noise).map(|(t, n)| t + n).collect()
    }
}

/// A plucked string: `partials` overtones of a note at `f0`, stretched by `stretch`,
/// overtone k at amplitude 0.2 / k decaying 60 dB in `decay(k)` seconds, after a 5 ms
/// attack. `seconds` long.
pub fn plucked(
    f0: f32,
    stretch: f32,
    partials: usize,
    decay: impl Fn(usize) -> f32,
    seconds: f32,
) -> Vec<f32> {
    let fall = |k: usize, t: f64| 1000.0_f64.ln() / f64::from(decay(k)) * t;
    struck(f0, stretch, partials, fall, seconds)
}

/// A struck string as [`plucked`], overtone k fallen `fall(k, t)` nepers by `t` seconds.
pub fn struck(
    f0: f32,
    stretch: f32,
    partials: usize,
    fall: impl Fn(usize, f64) -> f64,
    seconds: f32,
) -> Vec<f32> {
    let len = (seconds * SR) as usize;
    let mut out = vec![0.0_f32; len];
    for k in 1..=partials {
        let freq = f64::from(crate::spectrum::overtone_freq(k, f0, stretch));
        for (i, o) in out.iter_mut().enumerate() {
            let t = i as f64 / f64::from(SR);
            let attack = (t / 0.005).min(1.0);
            *o += (0.2 / k as f64 * attack * (-fall(k, t)).exp() * (TAU * freq * t).sin()) as f32;
        }
    }
    out
}

/// A drum: sines at `modes` (Hz) decaying 60 dB in their `decays` (seconds), struck after
/// 20 ms of silence, `seconds` long.
pub fn drum(modes: &[(f32, f32)], seconds: f32) -> Vec<f32> {
    let len = (seconds * SR) as usize;
    let start = (0.02 * SR) as usize;
    let mut out = vec![0.0_f32; len];
    for (m, &(freq, decay)) in modes.iter().enumerate() {
        let rate = 1000.0_f64.ln() / f64::from(decay);
        let amp = 0.3 / (m + 1) as f64;
        for (i, o) in out.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f64 / f64::from(SR);
            let attack = (t / 0.002).min(1.0);
            *o += (amp * attack * (-rate * t).exp() * (TAU * f64::from(freq) * t).sin()) as f32;
        }
    }
    out
}
