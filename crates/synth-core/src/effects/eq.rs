//! The EQ: a low cut, a low shelf, a peak and a high shelf, in that order, each a TPT
//! state-variable filter (Simper / Zavalishin) like the noise's, its output a mix of the
//! filter's input, band-pass and low-pass. Coefficients fade by their analogue
//! parameters, so every filter on the way is a stable one.

use std::f32::consts::{FRAC_1_SQRT_2, PI};

use serde::{Deserialize, Serialize};

use super::{Fade, QUIET_LEVEL, flush, lerp};

/// The lowest frequency a band can be set to, in Hz.
const MIN_HZ: f32 = 10.0;

/// The EQ's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqParams {
    /// Off, every band passes its input as if flat; the settings are kept.
    #[serde(default = "switched_on")]
    pub on: bool,
    pub low_cut: LowCut,
    pub low_shelf: Shelf,
    pub peak: Peak,
    pub high_shelf: Shelf,
}

/// Files from before the EQ could be switched off have it on.
fn switched_on() -> bool {
    true
}

/// A 12 dB/octave Butterworth high-pass.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LowCut {
    pub on: bool,
    /// Where it is 3 dB down.
    pub freq_hz: f32,
}

/// A shelf with the slope of a Butterworth filter, which never overshoots its gain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    /// Where the shelf has half its gain in dB.
    pub freq_hz: f32,
    pub gain_db: f32,
}

/// A peak (bell).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peak {
    pub freq_hz: f32,
    pub gain_db: f32,
    /// The frequency over the bandwidth between the points with half the gain in dB.
    /// Above 0.
    pub q: f32,
}

impl Default for EqParams {
    /// Flat and on: the low cut off and every gain at 0 dB.
    fn default() -> Self {
        Self {
            on: true,
            low_cut: LowCut {
                on: false,
                freq_hz: 80.0,
            },
            low_shelf: Shelf {
                freq_hz: 200.0,
                gain_db: 0.0,
            },
            peak: Peak {
                freq_hz: 1_000.0,
                gain_db: 0.0,
                q: 1.0,
            },
            high_shelf: Shelf {
                freq_hz: 5_000.0,
                gain_db: 0.0,
            },
        }
    }
}

impl EqParams {
    /// The settings as they sound: switched off, the low cut is off and every gain 0 dB,
    /// at the same frequencies, so switching fades only the gains.
    fn heard(self) -> Self {
        if self.on {
            return self;
        }
        let flat = |shelf: Shelf| Shelf {
            gain_db: 0.0,
            ..shelf
        };
        Self {
            low_cut: LowCut {
                on: false,
                ..self.low_cut
            },
            low_shelf: flat(self.low_shelf),
            peak: Peak {
                gain_db: 0.0,
                ..self.peak
            },
            high_shelf: flat(self.high_shelf),
            ..self
        }
    }
}

/// One band's filter: the SVF's prewarped cutoff `g` and damping `k`, and how much of its
/// input (`m0`), band-pass (`m1`) and low-pass (`m2`) it puts out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    g: f32,
    k: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl Band {
    /// `tan(π f / sample rate)`, the cutoff prewarped for the bilinear transform; just
    /// below half the sample rate at most, where tan() runs away.
    fn prewarped(freq_hz: f32, sample_rate: f32) -> f32 {
        (PI * freq_hz.clamp(MIN_HZ, 0.49 * sample_rate) / sample_rate).tan()
    }

    fn low_cut(cut: LowCut, sample_rate: f32) -> Self {
        let g = Self::prewarped(cut.freq_hz, sample_rate);
        let k = 1.0 / FRAC_1_SQRT_2;
        // Off, it passes its input; switching it fades between the two.
        let (m1, m2) = if cut.on { (-k, -1.0) } else { (0.0, 0.0) };
        Self {
            g,
            k,
            m0: 1.0,
            m1,
            m2,
        }
    }

    fn low_shelf(shelf: Shelf, sample_rate: f32) -> Self {
        let a = 10.0_f32.powf(shelf.gain_db / 40.0);
        let k = 1.0 / FRAC_1_SQRT_2;
        Self {
            g: Self::prewarped(shelf.freq_hz, sample_rate) / a.sqrt(),
            k,
            m0: 1.0,
            m1: k * (a - 1.0),
            m2: a * a - 1.0,
        }
    }

    fn peak(peak: Peak, sample_rate: f32) -> Self {
        let a = 10.0_f32.powf(peak.gain_db / 40.0);
        let k = 1.0 / (peak.q * a);
        Self {
            g: Self::prewarped(peak.freq_hz, sample_rate),
            k,
            m0: 1.0,
            m1: k * (a * a - 1.0),
            m2: 0.0,
        }
    }

    fn high_shelf(shelf: Shelf, sample_rate: f32) -> Self {
        let a = 10.0_f32.powf(shelf.gain_db / 40.0);
        let k = 1.0 / FRAC_1_SQRT_2;
        Self {
            g: Self::prewarped(shelf.freq_hz, sample_rate) * a.sqrt(),
            k,
            m0: a * a,
            m1: k * (1.0 - a) * a,
            m2: 1.0 - a * a,
        }
    }

    fn between(from: &Self, to: &Self, t: f32) -> Self {
        Self {
            g: lerp(from.g, to.g, t),
            k: lerp(from.k, to.k, t),
            m0: lerp(from.m0, to.m0, t),
            m1: lerp(from.m1, to.m1, t),
            m2: lerp(from.m2, to.m2, t),
        }
    }

    /// The band's gain in dB at `w`, the prewarped frequency `tan(π f / sample rate)`. The
    /// TPT filter is the bilinear transform of its analogue prototype, so this is the
    /// prototype's `m0 + (m1 s + m2) / (s² + k s + 1)` at `s = j w / g`.
    fn gain_db(&self, w: f32) -> f32 {
        let x = w / self.g;
        let (dr, di) = (1.0 - x * x, self.k * x);
        let (nr, ni) = (self.m0 * dr + self.m2, self.m0 * di + self.m1 * x);
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()
    }

    /// Whether the band passes its input exactly, whatever its state.
    fn is_flat(&self) -> bool {
        self.m0 == 1.0 && self.m1 == 0.0 && self.m2 == 0.0
    }

    /// The per-sample form: one division, and no trigonometry.
    fn running(&self) -> Running {
        let a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        let a2 = self.g * a1;
        Running {
            a1,
            a2,
            a3: self.g * a2,
            m0: self.m0,
            m1: self.m1,
            m2: self.m2,
        }
    }
}

/// A Butterworth low-pass at `freq_hz`, or a high-pass if `high`, as the rotary speaker's
/// crossover uses.
pub(super) fn butterworth(freq_hz: f32, sample_rate: f32, high: bool) -> Running {
    let k = 1.0 / FRAC_1_SQRT_2;
    let (m0, m1, m2) = if high {
        (1.0, -k, -1.0)
    } else {
        (0.0, 0.0, 1.0)
    };
    let g = Band::prewarped(freq_hz, sample_rate);
    Band { g, k, m0, m1, m2 }.running()
}

/// A band's coefficients as each sample uses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Running {
    a1: f32,
    a2: f32,
    a3: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

/// One channel's state in one band.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    ic1: f32,
    ic2: f32,
}

impl State {
    /// Whether it holds nothing louder than [`QUIET_LEVEL`].
    pub(super) fn is_quiet(&self) -> bool {
        self.ic1.abs() < QUIET_LEVEL && self.ic2.abs() < QUIET_LEVEL
    }

    pub(super) fn tick(&mut self, c: &Running, v0: f32) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        c.m0 * v0 + c.m1 * v1 + c.m2 * v2
    }
}

/// [`Eq`] coefficients for one setting at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqCoefficients {
    bands: [Band; 4],
}

impl EqCoefficients {
    /// Each band's frequency is kept within 10 Hz and 0.49 × the sample rate.
    pub fn new(params: EqParams, sample_rate: f32) -> Self {
        let params = params.heard();
        Self {
            bands: [
                Band::low_cut(params.low_cut, sample_rate),
                Band::low_shelf(params.low_shelf, sample_rate),
                Band::peak(params.peak, sample_rate),
                Band::high_shelf(params.high_shelf, sample_rate),
            ],
        }
    }

    /// The EQ's gain at `freq_hz` (above 0, below half `sample_rate`, the rate these
    /// coefficients were made for), in dB: what a response curve draws.
    pub fn gain_db(&self, freq_hz: f32, sample_rate: f32) -> f32 {
        let w = (PI * freq_hz / sample_rate).tan();
        self.bands.iter().map(|band| band.gain_db(w)).sum()
    }

    /// Whether every band passes its input exactly.
    fn is_flat(&self) -> bool {
        self.bands.iter().all(Band::is_flat)
    }
}

/// The EQ (MVP design §4.3). A band set flat passes its input exactly, and once the EQ is
/// settled with every band flat it leaves the signal alone without filtering it.
#[derive(Clone, Debug)]
pub struct Eq {
    fade: Fade<EqCoefficients>,
    running: [Running; 4],
    /// Left and right, each band's state.
    state: [[State; 4]; 2],
}

impl Eq {
    pub fn new(sample_rate: f32, coefficients: EqCoefficients) -> Self {
        Self {
            fade: Fade::new(coefficients, sample_rate),
            running: coefficients.bands.map(|band| band.running()),
            state: [[State::default(); 4]; 2],
        }
    }

    /// Fades to new coefficients over 20 ms. Leaving a settled flat setting, the filters
    /// start from silence, as what they held never reached the output.
    pub fn set(&mut self, coefficients: EqCoefficients) {
        if self.is_flat() {
            self.state = [[State::default(); 4]; 2];
        }
        self.fade.set(coefficients);
    }

    /// Follows automation lanes through the next `samples` samples, to `coefficients`
    /// worked out from them at the block's end, or fades there over 20 ms where a lane
    /// has `jump`ed ([`Fade::follow`]).
    pub fn follow(&mut self, coefficients: EqCoefficients, samples: u32, jump: bool) {
        if self.is_flat() {
            self.state = [[State::default(); 4]; 2];
        }
        self.fade.follow(samples, jump, |c| *c = coefficients);
        if self.fade.is_idle() {
            self.running = self.fade.to.bands.map(|band| band.running());
        }
    }

    /// Takes `coefficients` from lanes at once, as a first block does.
    pub fn take(&mut self, coefficients: EqCoefficients) {
        self.fade.take(|c| *c = coefficients);
        self.running = self.fade.to.bands.map(|band| band.running());
    }

    /// Whether it is settled with every band flat, so it passes its input untouched.
    pub fn is_flat(&self) -> bool {
        self.fade.is_idle() && self.fade.to.is_flat()
    }

    /// Whether its tail has ended, so the engine may stop running it until it is fed
    /// again: settled, and either flat or holding nothing. Settled, it forgets its
    /// filters' state once none of it is louder than [`QUIET_LEVEL`], so its tail ends
    /// there and it starts again from silence, as a new EQ would.
    pub fn is_silent(&self) -> bool {
        self.is_flat()
            || (self.fade.is_settled()
                && (self.state.iter().flatten()).all(|s| s.ic1 == 0.0 && s.ic2 == 0.0))
    }

    /// The coefficients it goes to, and whether a setting's fade is under way.
    #[cfg(test)]
    pub(crate) fn target(&self) -> (EqCoefficients, bool) {
        self.fade.target()
    }

    /// Forgets the signal, and lands on the latest coefficients at once.
    pub fn reset(&mut self) {
        self.fade.land();
        self.running = self.fade.to.bands.map(|band| band.running());
        self.state = [[State::default(); 4]; 2];
    }

    /// Filters a stereo block in place; both sides are the same length.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let [state_l, state_r] = &mut self.state;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.fade.is_idle() && self.fade.to.is_flat() {
                // Settled and flat: the rest of the block passes as it is.
                return;
            }
            if self.fade.next() {
                let (from, to, t) = (&self.fade.from, &self.fade.to, self.fade.t);
                for (running, (a, b)) in self
                    .running
                    .iter_mut()
                    .zip(from.bands.iter().zip(&to.bands))
                {
                    *running = Band::between(a, b, t).running();
                }
            }
            let (mut xl, mut xr) = (*l, *r);
            for (c, (sl, sr)) in self
                .running
                .iter()
                .zip(state_l.iter_mut().zip(state_r.iter_mut()))
            {
                xl = sl.tick(c, xl);
                xr = sr.tick(c, xr);
            }
            *l = xl;
            *r = xr;
            if self.fade.is_settled() && state_l.iter().chain(state_r.iter()).all(State::is_quiet) {
                // Its tail has ended.
                *state_l = [State::default(); 4];
                *state_r = [State::default(); 4];
            }
        }
    }
}
