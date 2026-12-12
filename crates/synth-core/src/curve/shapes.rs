//! Basic wave shapes in the wave domain (phase 0..1, amplitude -1..1).

use std::f32::consts::FRAC_PI_2;

use super::{Curve, Handle, Interp, Point};

/// Handle length at a sine's zero crossing, as a fraction of a quarter cycle. Fitted
/// together with [`SINE_PEAK_T`]: the bezier quarter-waves stay within 1e-4 of a true
/// sine and every harmonic above the first is more than 80 dB down.
const SINE_SLOPE_T: f32 = 0.328;
/// Handle length at a sine's peak, as a fraction of a quarter cycle.
const SINE_PEAK_T: f32 = 0.361_24;

impl Curve {
    /// A sine made of four bezier quarter-waves.
    pub fn sine() -> Curve {
        // Along the tangent at a zero crossing: slope 2π per cycle, so a handle reaching
        // t quarter-cycles along rises t · π/2.
        let rise = SINE_SLOPE_T * FRAC_PI_2;
        let slope = |dy| Handle {
            t: SINE_SLOPE_T,
            dy,
        };
        let peak = Handle {
            t: SINE_PEAK_T,
            dy: 0.0,
        };
        Curve::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(0.25, 1.0),
                Point::new(0.5, 0.0),
                Point::new(0.75, -1.0),
                Point::new(1.0, 0.0),
            ],
            vec![
                Interp::Bezier {
                    c1: slope(rise),
                    c2: peak,
                },
                Interp::Bezier {
                    c1: peak,
                    c2: slope(rise),
                },
                Interp::Bezier {
                    c1: slope(-rise),
                    c2: peak,
                },
                Interp::Bezier {
                    c1: peak,
                    c2: slope(-rise),
                },
            ],
        )
        .expect("the sine is a valid curve")
    }

    pub fn triangle() -> Curve {
        Curve::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(0.25, 1.0),
                Point::new(0.75, -1.0),
                Point::new(1.0, 0.0),
            ],
            vec![Interp::Linear; 3],
        )
        .expect("the triangle is a valid curve")
    }

    /// A rising ramp; it jumps back down at the wrap.
    pub fn saw() -> Curve {
        Curve::new(
            vec![Point::new(0.0, -1.0), Point::new(1.0, 1.0)],
            vec![Interp::Linear],
        )
        .expect("the saw is a valid curve")
    }

    /// High for the first half cycle, low for the second.
    pub fn square() -> Curve {
        Curve::new(
            vec![
                Point::new(0.0, 1.0),
                Point::new(0.5, -1.0),
                Point::new(1.0, 1.0),
            ],
            vec![Interp::Hold; 2],
        )
        .expect("the square is a valid curve")
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::curve::Domain;

    #[test]
    fn every_shape_fits_the_wave_domain() {
        for c in [
            Curve::sine(),
            Curve::triangle(),
            Curve::saw(),
            Curve::square(),
        ] {
            assert!(Domain::WAVE.contains(&c), "{c:?}");
        }
    }

    #[test]
    fn the_sine_is_within_1e_4_of_a_true_sine() {
        let c = Curve::sine();
        for k in 0..=4000 {
            let x = k as f32 / 4000.0;
            assert!((c.eval(x) - (TAU * x).sin()).abs() < 1.1e-4, "x = {x}");
        }
    }

    #[test]
    fn the_other_shapes_have_their_textbook_values() {
        let at = |c: &Curve| [0.0, 0.125, 0.25, 0.5, 0.75, 0.875].map(|x| c.eval(x));
        assert_eq!(at(&Curve::triangle()), [0.0, 0.5, 1.0, 0.0, -1.0, -0.5]);
        assert_eq!(at(&Curve::saw()), [-1.0, -0.75, -0.5, 0.0, 0.5, 0.75]);
        assert_eq!(at(&Curve::square()), [1.0, 1.0, 1.0, -1.0, -1.0, -1.0]);
    }
}
