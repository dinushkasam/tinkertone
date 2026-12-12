//! Wave keyframes (MVP design §3.2): one cycle drawn as a curve, or given by the levels
//! and phases of its harmonics.

use std::fmt;

use serde::{Deserialize, Serialize, Serializer};

use crate::curve::{Curve, CurveError, Handle, Interp, Point};
use crate::rdp;

/// Most harmonics a harmonics keyframe holds.
pub const MAX_HARMONICS: usize = 512;
/// The spectral error weighs the harmonics within this many dB of the strongest.
pub const SPECTRAL_RANGE_DB: f32 = 40.0;

/// One wave keyframe. Files keep a curve as its points and segments, as before
/// harmonics existed, and harmonics as their amplitudes and phases.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "RawWave")]
pub enum Wave {
    /// A cycle drawn over phase 0..1.
    Curve(Curve),
    Harmonics(Harmonics),
}

/// A cycle as the sum of its harmonics: harmonic k (1 first) adds
/// `amps[k − 1] · sin(2π·k·x + phases[k − 1])` at phase x. Amplitudes are in a curve's
/// units, phases in radians. Bakes scale every keyframe to the same peak, so only the
/// amplitudes' ratios matter.
///
/// Invariants, checked by [`Harmonics::new`]: 1 to [`MAX_HARMONICS`] harmonics, as many
/// phases as amplitudes, amplitudes finite and not negative, phases finite.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Harmonics {
    amps: Vec<f32>,
    phases: Vec<f32>,
}

/// Why amplitudes and phases are not valid [`Harmonics`].
#[derive(Clone, Debug, PartialEq)]
pub enum HarmonicsError {
    Count(usize),
    Lengths {
        amps: usize,
        phases: usize,
    },
    /// A harmonic's amplitude, by its place, is negative or not finite.
    Amplitude(usize),
    /// A harmonic's phase, by its place, is not finite.
    Phase(usize),
}

impl fmt::Display for HarmonicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(n) => write!(
                f,
                "a harmonics keyframe needs 1 to {MAX_HARMONICS} harmonics, not {n}"
            ),
            Self::Lengths { amps, phases } => {
                write!(
                    f,
                    "{amps} harmonic amplitudes need as many phases, not {phases}"
                )
            }
            Self::Amplitude(i) => write!(
                f,
                "harmonic {}'s amplitude must be a number, 0 or more",
                i + 1
            ),
            Self::Phase(i) => write!(f, "harmonic {}'s phase must be a number", i + 1),
        }
    }
}

impl std::error::Error for HarmonicsError {}

impl Harmonics {
    /// Harmonics with `amps` and `phases`, harmonic 1 first, checking the invariants
    /// listed on [`Harmonics`].
    pub fn new(amps: Vec<f32>, phases: Vec<f32>) -> Result<Self, HarmonicsError> {
        if !(1..=MAX_HARMONICS).contains(&amps.len()) {
            return Err(HarmonicsError::Count(amps.len()));
        }
        if phases.len() != amps.len() {
            return Err(HarmonicsError::Lengths {
                amps: amps.len(),
                phases: phases.len(),
            });
        }
        if let Some(i) = amps.iter().position(|a| !(a.is_finite() && *a >= 0.0)) {
            return Err(HarmonicsError::Amplitude(i));
        }
        if let Some(i) = phases.iter().position(|p| !p.is_finite()) {
            return Err(HarmonicsError::Phase(i));
        }
        Ok(Self { amps, phases })
    }

    pub fn amps(&self) -> &[f32] {
        &self.amps
    }

    pub fn phases(&self) -> &[f32] {
        &self.phases
    }

    /// Sets the amplitude of the harmonic at place `i` (harmonic 1 at 0), keeping its
    /// phase. Harmonics past the last one up to it are added, silent, at phase 0.
    pub fn set_amp(&mut self, i: usize, amp: f32) -> Result<(), HarmonicsError> {
        if i >= MAX_HARMONICS {
            return Err(HarmonicsError::Count(i + 1));
        }
        if !(amp.is_finite() && amp >= 0.0) {
            return Err(HarmonicsError::Amplitude(i));
        }
        if i >= self.amps.len() {
            self.amps.resize(i + 1, 0.0);
            self.phases.resize(i + 1, 0.0);
        }
        self.amps[i] = amp;
        Ok(())
    }

    /// How far `other`'s spectrum is from this one's, in dB. Each is scaled so its
    /// strongest harmonic is at 0 dB. The error is the largest change in level of a
    /// harmonic within [`SPECTRAL_RANGE_DB`] of this one's strongest, or rise of a quieter
    /// one above that range. A harmonic only one of them has counts as silent in the
    /// other. Two silent spectra are 0 dB apart, a silent and a sounding one infinitely.
    pub fn spectral_error_db(&self, other: &Harmonics) -> f32 {
        let strongest = |h: &Harmonics| h.amps.iter().copied().fold(0.0_f32, f32::max);
        let (ours, theirs) = (strongest(self), strongest(other));
        if ours == 0.0 || theirs == 0.0 {
            return if ours == theirs { 0.0 } else { f32::INFINITY };
        }
        let level = |h: &Harmonics, k: usize, peak: f32| {
            let amp = h.amps.get(k).copied().unwrap_or(0.0);
            20.0 * (amp / peak).max(1e-12).log10()
        };
        (0..self.amps.len().max(other.amps.len()))
            .map(|k| {
                let (want, got) = (level(self, k, ours), level(other, k, theirs));
                if want >= -SPECTRAL_RANGE_DB {
                    (got - want).abs()
                } else {
                    (got + SPECTRAL_RANGE_DB).max(0.0)
                }
            })
            .fold(0.0, f32::max)
    }
}

impl From<Curve> for Wave {
    fn from(curve: Curve) -> Self {
        Wave::Curve(curve)
    }
}

impl From<Harmonics> for Wave {
    fn from(harmonics: Harmonics) -> Self {
        Wave::Harmonics(harmonics)
    }
}

impl Serialize for Wave {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Wave::Curve(curve) => curve.serialize(serializer),
            Wave::Harmonics(harmonics) => harmonics.serialize(serializer),
        }
    }
}

/// A keyframe as files hold it: a curve's fields or harmonics', never both.
#[derive(Deserialize)]
struct RawWave {
    points: Option<Vec<Point>>,
    segs: Option<Vec<Interp>>,
    amps: Option<Vec<f32>>,
    phases: Option<Vec<f32>>,
}

/// Why a keyframe in a file is not a valid [`Wave`].
#[derive(Clone, Debug, PartialEq)]
pub enum WaveError {
    Curve(CurveError),
    Harmonics(HarmonicsError),
    /// Neither a curve's fields nor harmonics', or some of both.
    Shape,
}

impl fmt::Display for WaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Curve(e) => e.fmt(f),
            Self::Harmonics(e) => e.fmt(f),
            Self::Shape => write!(
                f,
                "a wave keyframe needs points and segments, or amplitudes and phases"
            ),
        }
    }
}

impl std::error::Error for WaveError {}

impl TryFrom<RawWave> for Wave {
    type Error = WaveError;

    fn try_from(raw: RawWave) -> Result<Self, WaveError> {
        match raw {
            RawWave {
                points: Some(points),
                segs: Some(segs),
                amps: None,
                phases: None,
            } => Curve::new(points, segs)
                .map(Wave::Curve)
                .map_err(WaveError::Curve),
            RawWave {
                points: None,
                segs: None,
                amps: Some(amps),
                phases: Some(phases),
            } => Harmonics::new(amps, phases)
                .map(Wave::Harmonics)
                .map_err(WaveError::Harmonics),
            _ => Err(WaveError::Shape),
        }
    }
}

/// A curve through one cycle given as `samples` at phases k / n, each within −1..=1,
/// that passes through the samples it keeps and stays within `tolerance` of the others.
///
/// Ramer–Douglas–Peucker picks the vertices a polyline would need; then, from each kept
/// vertex, one segment reaches as far along them as it can: a line if that is close
/// enough, else a bezier fitted by least squares. Fewer, curved segments keep the curve
/// easy to edit.
pub(crate) fn fit_curve(samples: &[f32], tolerance: f32) -> Curve {
    let n = samples.len();
    let points: Vec<(f32, f32)> = (0..=n)
        .map(|i| (i as f32 / n as f32, samples[i % n]))
        .collect();
    let vertices = rdp::simplify(&points, tolerance);
    let point = |i: usize| Point::new(points[i].0, points[i].1);
    let mut kept = vec![point(0)];
    let mut segs = Vec::new();
    let mut from = 0;
    while from + 1 < vertices.len() {
        // RDP's own line to the next vertex always fits.
        let mut reach = (from + 1, Interp::Linear);
        for to in from + 2..vertices.len() {
            match fit_segment(&points[vertices[from]..=vertices[to]], tolerance) {
                Some(seg) => reach = (to, seg),
                None => break,
            }
        }
        kept.push(point(vertices[reach.0]));
        segs.push(reach.1);
        from = reach.0;
    }
    Curve::new(kept, segs).expect("samples in phase order make a valid curve")
}

/// One segment from the first of `points` to the last within `tolerance` (in y) of every
/// point between: a line if one is, else a bezier with handles a third of the way along,
/// fitted by least squares and kept within −1..=1. `None` if neither is.
fn fit_segment(points: &[(f32, f32)], tolerance: f32) -> Option<Interp> {
    let ((x0, y0), (x1, y1)) = (points[0], points[points.len() - 1]);
    let (y0, y1, w) = (f64::from(y0), f64::from(y1), f64::from(x1 - x0));
    let inner = || {
        points[1..points.len() - 1].iter().map(move |&(x, y)| {
            let u = f64::from(x - x0) / w;
            (u, f64::from(y))
        })
    };
    let within =
        |f: &dyn Fn(f64) -> f64| inner().all(|(u, y)| (f(u) - y).abs() <= f64::from(tolerance));
    if within(&|u| y0 + u * (y1 - y0)) {
        return Some(Interp::Linear);
    }
    // With both handles a third along, x runs evenly with the bezier's parameter u:
    // y(u) = (1 − u)³·y0 + b1(u)·(y0 + d1) + b2(u)·(y1 + d2) + u³·y1.
    let (mut s11, mut s12, mut s22, mut r1, mut r2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (u, y) in inner() {
        let (b1, b2) = (3.0 * (1.0 - u).powi(2) * u, 3.0 * (1.0 - u) * u * u);
        let rest = y - ((1.0 - u).powi(3) + b1) * y0 - (b2 + u.powi(3)) * y1;
        s11 += b1 * b1;
        s12 += b1 * b2;
        s22 += b2 * b2;
        r1 += b1 * rest;
        r2 += b2 * rest;
    }
    let det = s11 * s22 - s12 * s12;
    if det.abs() < 1e-12 {
        return None;
    }
    let d1 = ((r1 * s22 - r2 * s12) / det + y0).clamp(-1.0, 1.0) - y0;
    let d2 = ((r2 * s11 - r1 * s12) / det + y1).clamp(-1.0, 1.0) - y1;
    let bezier = |u: f64| {
        let m = 1.0 - u;
        m * m * m * y0 + 3.0 * m * m * u * (y0 + d1) + 3.0 * m * u * u * (y1 + d2) + u * u * u * y1
    };
    within(&bezier).then_some(Interp::Bezier {
        c1: Handle {
            t: 1.0 / 3.0,
            dy: d1 as f32,
        },
        c2: Handle {
            t: 1.0 / 3.0,
            dy: d2 as f32,
        },
    })
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use proptest::prelude::*;

    use super::*;
    use crate::curve::Domain;

    fn harmonics(amps: &[f32]) -> Harmonics {
        Harmonics::new(amps.to_vec(), vec![0.0; amps.len()]).unwrap()
    }

    #[test]
    fn harmonics_keep_their_invariants() {
        assert_eq!(
            Harmonics::new(vec![], vec![]),
            Err(HarmonicsError::Count(0))
        );
        let many = vec![0.1; MAX_HARMONICS + 1];
        assert_eq!(
            Harmonics::new(many.clone(), many),
            Err(HarmonicsError::Count(513))
        );
        assert!(Harmonics::new(vec![0.1; 512], vec![0.0; 512]).is_ok());
        assert_eq!(
            Harmonics::new(vec![1.0, 0.5], vec![0.0]),
            Err(HarmonicsError::Lengths { amps: 2, phases: 1 })
        );
        assert_eq!(
            Harmonics::new(vec![1.0, -0.5], vec![0.0; 2]),
            Err(HarmonicsError::Amplitude(1))
        );
        assert_eq!(
            Harmonics::new(vec![f32::NAN], vec![0.0]),
            Err(HarmonicsError::Amplitude(0))
        );
        assert_eq!(
            Harmonics::new(vec![1.0, 1.0], vec![0.0, f32::INFINITY]),
            Err(HarmonicsError::Phase(1))
        );
        let mut set = Harmonics::new(vec![1.0, 0.5], vec![0.25, 1.5]).unwrap();
        assert_eq!(set.set_amp(1, 0.25), Ok(()));
        assert_eq!(set.set_amp(0, -1.0), Err(HarmonicsError::Amplitude(0)));
        assert_eq!(set.set_amp(512, 1.0), Err(HarmonicsError::Count(513)));
        // A harmonic past the last one adds silent harmonics up to it.
        assert_eq!(set.set_amp(3, 0.125), Ok(()));
        assert_eq!(set.amps(), [1.0, 0.25, 0.0, 0.125]);
        assert_eq!(set.phases(), [0.25, 1.5, 0.0, 0.0]);
    }

    #[test]
    fn a_curve_keyframe_saves_as_before_and_harmonics_as_amplitudes_and_phases() {
        let curve = Wave::Curve(Curve::saw());
        assert_eq!(
            serde_json::to_value(&curve).unwrap(),
            serde_json::to_value(Curve::saw()).unwrap()
        );
        let bars = Wave::Harmonics(Harmonics::new(vec![1.0, 0.25], vec![0.0, 1.5]).unwrap());
        let json = serde_json::to_string(&bars).unwrap();
        assert_eq!(json, r#"{"amps":[1.0,0.25],"phases":[0.0,1.5]}"#);
        for wave in [curve, bars] {
            let json = serde_json::to_string(&wave).unwrap();
            assert_eq!(serde_json::from_str::<Wave>(&json).unwrap(), wave);
        }
    }

    #[test]
    fn a_keyframe_file_that_is_neither_kind_is_refused_in_plain_words() {
        let refused = |json: &str| serde_json::from_str::<Wave>(json).unwrap_err().to_string();
        let neither = "a wave keyframe needs points and segments, or amplitudes and phases";
        assert!(refused("{}").contains(neither));
        let both = r#"{"points":[{"x":0,"y":0},{"x":1,"y":0}],"segs":["Linear"],
            "amps":[1],"phases":[0]}"#;
        assert!(refused(both).contains(neither));
        assert!(refused(r#"{"amps":[1,-1],"phases":[0,0]}"#).contains("harmonic 2's amplitude"));
        assert!(refused(r#"{"amps":[1],"phases":[]}"#).contains("need as many phases"));
        let unsorted = r#"{"points":[{"x":0.5,"y":0},{"x":0,"y":0}],"segs":["Linear"]}"#;
        assert!(refused(unsorted).contains("left of the point before it"));
    }

    #[test]
    fn the_spectral_error_weighs_levels_within_40_db_and_rises_from_below() {
        let target = harmonics(&[1.0, 0.5, 0.001]);
        // Scale doesn't count.
        assert!(target.spectral_error_db(&harmonics(&[2.0, 1.0, 0.002])) < 1e-5);
        // Harmonic 2 at −6 dB moved to −12 dB.
        let moved = target.spectral_error_db(&harmonics(&[1.0, 0.25, 0.001]));
        assert!((moved - 6.02).abs() < 0.01, "{moved}");
        // Harmonic 3 at −60 dB is out of range: it may move below −40 dB, not above.
        assert!(target.spectral_error_db(&harmonics(&[1.0, 0.5, 0.005])) < 1e-5);
        let risen = target.spectral_error_db(&harmonics(&[1.0, 0.5, 0.02, 0.02]));
        assert!((risen - 6.02).abs() < 0.01, "{risen}");
        // A harmonic in range that is missing is far off.
        assert!(target.spectral_error_db(&harmonics(&[1.0])) > 100.0);
        assert_eq!(harmonics(&[0.0]).spectral_error_db(&harmonics(&[0.0])), 0.0);
        assert_eq!(harmonics(&[0.0]).spectral_error_db(&target), f32::INFINITY);
    }

    #[test]
    fn a_fitted_sine_needs_few_points() {
        let sine: Vec<f32> = (0..2048).map(|k| (TAU * k as f32 / 2048.0).sin()).collect();
        let curve = fit_curve(&sine, 1e-3);
        assert!(curve.points().len() <= 9, "{} points", curve.points().len());
        assert!(
            curve
                .segs()
                .iter()
                .all(|s| matches!(s, Interp::Bezier { .. }))
        );
    }

    proptest! {
        #[test]
        fn a_fitted_curve_stays_in_the_wave_domain_and_near_every_sample(
            harmonics in prop::collection::vec((0.0_f32..1.0, 0.0_f32..TAU), 1..24),
            tolerance in 1e-4_f32..0.05,
        ) {
            let n = 256;
            let wave: Vec<f32> = (0..n)
                .map(|k| {
                    let x = k as f32 / n as f32;
                    harmonics
                        .iter()
                        .enumerate()
                        .map(|(h, &(a, p))| a * (TAU * (h + 1) as f32 * x + p).sin())
                        .sum()
                })
                .collect();
            let peak = wave.iter().fold(1e-6_f32, |m, v| m.max(v.abs()));
            let samples: Vec<f32> = wave.iter().map(|v| v / peak).collect();
            let curve = fit_curve(&samples, tolerance);
            prop_assert!(Domain::WAVE.contains(&curve));
            for (k, &y) in samples.iter().enumerate() {
                let x = k as f32 / n as f32;
                prop_assert!((curve.eval(x) - y).abs() <= tolerance + 1e-5, "x {}", x);
            }
        }
    }
}
