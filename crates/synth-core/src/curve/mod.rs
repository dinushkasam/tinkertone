//! Curves: points joined by linear, hold or bezier segments.
//!
//! One curve type serves every editor. A wave keyframe is a curve over one cycle
//! (x = phase 0..1); an envelope is a curve over time (x = seconds).

use std::fmt;

use serde::{Deserialize, Serialize};

mod edit;
mod shapes;

pub use edit::{Domain, HandleSide, InterpKind};

/// A curve vertex.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A bezier handle, relative to the vertex it belongs to.
///
/// `t` is the fraction (0..=1) of the segment's width, measured from the vertex towards
/// the other end of the segment; `dy` is the vertical offset from the vertex.
///
/// Keeping `t` within 0..=1 keeps both inner control points inside the segment's x-span.
/// That makes the bezier's x(s) monotonic, so every x has exactly one y (the rule CSS
/// `cubic-bezier()` relies on).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Handle {
    pub t: f32,
    pub dy: f32,
}

/// How a segment joins its start point to its end point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Interp {
    /// A straight line.
    Linear,
    /// The start point's value until the end point, where the curve jumps.
    Hold,
    /// A cubic bezier. `c1` belongs to the start point, `c2` to the end point.
    Bezier { c1: Handle, c2: Handle },
}

/// Points joined by segments, one fewer segment than points.
///
/// Invariants, checked by [`Curve::new`] and kept by every edit operation:
/// at least 2 points; finite values; `x` never decreases; bezier handles have
/// `0 ≤ t ≤ 1`. Two neighbouring points may share `x`: a vertical jump.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawCurve")]
pub struct Curve {
    points: Vec<Point>,
    segs: Vec<Interp>,
}

#[derive(Deserialize)]
struct RawCurve {
    points: Vec<Point>,
    segs: Vec<Interp>,
}

impl TryFrom<RawCurve> for Curve {
    type Error = CurveError;

    fn try_from(raw: RawCurve) -> Result<Self, CurveError> {
        Curve::new(raw.points, raw.segs)
    }
}

/// Why a set of points and segments is not a valid [`Curve`].
#[derive(Clone, Debug, PartialEq)]
pub enum CurveError {
    TooFewPoints,
    SegmentCount { points: usize, segs: usize },
    NotFinite,
    Unsorted { index: usize },
    HandleOutsideSegment { seg: usize },
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewPoints => write!(f, "a curve needs at least 2 points"),
            Self::SegmentCount { points, segs } => {
                write!(
                    f,
                    "{points} points need {} segments, got {segs}",
                    points.saturating_sub(1)
                )
            }
            Self::NotFinite => write!(f, "curve values must be finite"),
            Self::Unsorted { index } => write!(f, "point {index} lies left of the point before it"),
            Self::HandleOutsideSegment { seg } => {
                write!(
                    f,
                    "a handle of segment {seg} lies outside the segment (t must be 0..=1)"
                )
            }
        }
    }
}

impl std::error::Error for CurveError {}

impl Curve {
    /// Builds a curve, checking the invariants listed on [`Curve`].
    pub fn new(points: Vec<Point>, segs: Vec<Interp>) -> Result<Self, CurveError> {
        if points.len() < 2 {
            return Err(CurveError::TooFewPoints);
        }
        if segs.len() + 1 != points.len() {
            return Err(CurveError::SegmentCount {
                points: points.len(),
                segs: segs.len(),
            });
        }
        if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Err(CurveError::NotFinite);
        }
        if let Some(index) = (1..points.len()).find(|&i| points[i].x < points[i - 1].x) {
            return Err(CurveError::Unsorted { index });
        }
        for (seg, interp) in segs.iter().enumerate() {
            if let Interp::Bezier { c1, c2 } = interp {
                if [c1.t, c1.dy, c2.t, c2.dy].iter().any(|v| !v.is_finite()) {
                    return Err(CurveError::NotFinite);
                }
                if !(0.0..=1.0).contains(&c1.t) || !(0.0..=1.0).contains(&c2.t) {
                    return Err(CurveError::HandleOutsideSegment { seg });
                }
            }
        }
        Ok(Self { points, segs })
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn segs(&self) -> &[Interp] {
        &self.segs
    }

    /// Absolute positions of a bezier segment's two handles (`c1`, `c2`), or `None` if
    /// the segment is not a bezier.
    pub fn handle_points(&self, seg: usize) -> Option<[Point; 2]> {
        let Some(Interp::Bezier { c1, c2 }) = self.segs.get(seg).copied() else {
            return None;
        };
        let (p0, p1) = (self.points[seg], self.points[seg + 1]);
        let w = p1.x - p0.x;
        Some([
            Point::new(p0.x + c1.t * w, p0.y + c1.dy),
            Point::new(p1.x - c2.t * w, p1.y + c2.dy),
        ])
    }

    /// The curve's value at `x`.
    ///
    /// Right-continuous: at a jump, the later point's value applies. Before the first
    /// point the curve keeps the first value, from the last point on the last value
    /// (NaN counts as "before the first point").
    pub fn eval(&self, x: f32) -> f32 {
        let pts = &self.points;
        let last = pts.len() - 1;
        // Number of points at or left of x: the segment starting at the last of them
        // contains x, so equal-x points (jumps) resolve to the later segment.
        let j = pts.partition_point(|p| p.x <= x);
        if j == 0 {
            return pts[0].y;
        }
        if j > last {
            return pts[last].y;
        }
        let i = j - 1;
        eval_segment(pts[i], pts[i + 1], self.segs[i], x)
    }

    /// The value arriving at `x` from the left: where the curve jumps at `x` (equal-x
    /// points, or a hold segment's step), the value before the jump; elsewhere the curve's
    /// own value there.
    pub fn arriving(&self, x: f32) -> f32 {
        let pts = &self.points;
        // Number of points left of x: the segment ending at the first of the rest
        // arrives at x.
        let k = pts.partition_point(|p| p.x < x);
        if k == 0 || k == pts.len() {
            return self.eval(x);
        }
        let (p0, p1) = (pts[k - 1], pts[k]);
        match self.segs[k - 1] {
            Interp::Hold => p0.y,
            // Exactly its end point's value, as `eval` gives a point.
            _ if p1.x == x => p1.y,
            interp => eval_segment(p0, p1, interp, x),
        }
    }

    /// `n` evenly spaced values over one period of the curve: x from the first point's x
    /// (inclusive) to the last point's x (exclusive). For a wave that is phases k/n.
    pub fn sample(&self, n: usize) -> Vec<f32> {
        let x0 = self.points[0].x;
        let width = self.points[self.points.len() - 1].x - x0;
        (0..n)
            .map(|k| self.eval(x0 + width * (k as f32 / n as f32)))
            .collect()
    }

    /// The curve as a polyline, for drawing: linear and hold segments exactly (a hold
    /// segment as a step), each bezier segment as `bezier_steps` straight pieces.
    pub fn polyline(&self, bezier_steps: usize) -> Vec<Point> {
        let mut out = vec![self.points[0]];
        for (i, interp) in self.segs.iter().enumerate() {
            let (p0, p1) = (self.points[i], self.points[i + 1]);
            match *interp {
                Interp::Linear => {}
                Interp::Hold => out.push(Point::new(p1.x, p0.y)),
                Interp::Bezier { c1, c2 } => {
                    let w = p1.x - p0.x;
                    let (h1, h2) = (p0.y + c1.dy, p1.y + c2.dy);
                    for k in 1..bezier_steps {
                        let s = k as f32 / bezier_steps as f32;
                        let x = p0.x + w * cubic(0.0, c1.t, 1.0 - c2.t, 1.0, s);
                        out.push(Point::new(x, cubic(p0.y, h1, h2, p1.y, s)));
                    }
                }
            }
            out.push(p1);
        }
        out
    }
}

/// Value of one segment at `x`, where `p0.x <= x < p1.x`.
fn eval_segment(p0: Point, p1: Point, interp: Interp, x: f32) -> f32 {
    let w = p1.x - p0.x;
    if w <= 0.0 {
        return p1.y;
    }
    let u = ((x - p0.x) / w).clamp(0.0, 1.0);
    match interp {
        Interp::Linear => p0.y + u * (p1.y - p0.y),
        Interp::Hold => p0.y,
        Interp::Bezier { c1, c2 } => {
            let s = solve_monotonic_x(u, c1.t, 1.0 - c2.t);
            cubic(p0.y, p0.y + c1.dy, p1.y + c2.dy, p1.y, s)
        }
    }
}

/// Cubic bezier in Bernstein form.
fn cubic(p0: f32, p1: f32, p2: f32, p3: f32, s: f32) -> f32 {
    let m = 1.0 - s;
    m * m * m * p0 + 3.0 * m * m * s * p1 + 3.0 * m * s * s * p2 + s * s * s * p3
}

/// Finds s in 0..=1 with x(s) = u, where x(s) is the bezier with x control points
/// 0, `a1`, `a2`, 1. Both inner points lie in 0..=1, so x(s) never decreases and
/// bisection always converges; 24 steps reach f32 precision. The ends are exact, so a
/// segment evaluates to its own points there.
fn solve_monotonic_x(u: f32, a1: f32, a2: f32) -> f32 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if cubic(0.0, a1, a2, 1.0, mid) < u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn curve(points: &[(f32, f32)], segs: &[Interp]) -> Curve {
        Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            segs.to_vec(),
        )
        .unwrap()
    }

    fn straight(y0: f32, y1: f32) -> Interp {
        let d = (y1 - y0) / 3.0;
        Interp::Bezier {
            c1: Handle {
                t: 1.0 / 3.0,
                dy: d,
            },
            c2: Handle {
                t: 1.0 / 3.0,
                dy: -d,
            },
        }
    }

    #[test]
    fn linear_interpolates() {
        let c = curve(&[(0.0, 0.0), (1.0, 2.0)], &[Interp::Linear]);
        assert_eq!(c.eval(0.25), 0.5);
    }

    #[test]
    fn hold_keeps_the_start_value_until_the_next_point() {
        let c = curve(
            &[(0.0, 1.0), (0.5, -1.0), (1.0, 1.0)],
            &[Interp::Hold, Interp::Hold],
        );
        assert_eq!(c.eval(0.0), 1.0);
        assert_eq!(c.eval(0.499), 1.0);
        assert_eq!(c.eval(0.5), -1.0);
        assert_eq!(c.eval(0.999), -1.0);
    }

    #[test]
    fn a_jump_takes_the_later_points_value() {
        let c = curve(
            &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)],
            &[Interp::Linear, Interp::Linear, Interp::Linear],
        );
        assert_eq!(c.eval(0.4999), 0.0);
        assert_eq!(c.eval(0.5), 1.0);
    }

    #[test]
    fn a_bezier_evaluates_exactly_to_its_points() {
        let c1 = Handle { t: 0.3, dy: 0.6 };
        let c2 = Handle { t: 0.3, dy: 0.0 };
        // A jump into a bezier whose start handle is not flat.
        let c = curve(
            &[(0.0, 0.0), (0.5, 0.0), (0.5, 0.25), (1.0, 1.0)],
            &[Interp::Linear, Interp::Linear, Interp::Bezier { c1, c2 }],
        );
        assert_eq!(c.eval(0.5), 0.25);
        let sine = Curve::sine();
        assert_eq!([0.25, 0.5, 0.75].map(|x| sine.eval(x)), [1.0, 0.0, -1.0]);
    }

    #[test]
    fn outside_the_points_the_end_values_hold() {
        let c = curve(&[(0.0, -0.5), (1.0, 0.5)], &[Interp::Linear]);
        assert_eq!(c.eval(-1.0), -0.5);
        assert_eq!(c.eval(1.0), 0.5);
        assert_eq!(c.eval(7.0), 0.5);
        assert_eq!(c.eval(f32::NAN), -0.5);
    }

    #[test]
    fn a_bezier_with_handles_on_the_line_is_the_line() {
        let line = curve(&[(0.0, -0.8), (0.6, 0.4)], &[Interp::Linear]);
        let bez = curve(&[(0.0, -0.8), (0.6, 0.4)], &[straight(-0.8, 0.4)]);
        for k in 0..=60 {
            let x = k as f32 / 100.0;
            assert!((line.eval(x) - bez.eval(x)).abs() < 1e-5, "x = {x}");
        }
    }

    #[test]
    fn a_bezier_passes_through_its_parametric_points() {
        let (c1, c2) = (Handle { t: 0.6, dy: 0.9 }, Handle { t: 0.2, dy: -0.3 });
        let c = curve(&[(0.2, -0.5), (0.7, 0.25)], &[Interp::Bezier { c1, c2 }]);
        for k in 0..=20 {
            let s = k as f32 / 20.0;
            let x = 0.2 + 0.5 * cubic(0.0, c1.t, 1.0 - c2.t, 1.0, s);
            let y = cubic(-0.5, -0.5 + c1.dy, 0.25 + c2.dy, 0.25, s);
            assert!((c.eval(x) - y).abs() < 1e-4, "s = {s}");
        }
    }

    #[test]
    fn sampling_covers_one_period_and_stops_before_the_wrap() {
        let saw = curve(&[(0.0, -1.0), (1.0, 1.0)], &[Interp::Linear]);
        assert_eq!(saw.sample(4), vec![-1.0, -0.5, 0.0, 0.5]);
    }

    #[test]
    fn the_polyline_draws_holds_as_steps_and_beziers_on_the_curve() {
        let (c1, c2) = (Handle { t: 0.5, dy: 0.4 }, Handle { t: 0.5, dy: 0.0 });
        let c = curve(
            &[(0.0, 0.0), (0.5, 0.5), (1.0, -0.5)],
            &[Interp::Hold, Interp::Bezier { c1, c2 }],
        );
        let line = c.polyline(8);
        // The hold's step, 7 inner bezier points, the end point.
        assert_eq!(line.len(), 3 + 7 + 1);
        assert_eq!(
            line[..3],
            [
                Point::new(0.0, 0.0),
                Point::new(0.5, 0.0),
                Point::new(0.5, 0.5)
            ]
        );
        assert_eq!(line[10], Point::new(1.0, -0.5));
        for p in &line[3..10] {
            assert!((c.eval(p.x) - p.y).abs() < 1e-4, "{p:?}");
        }
    }

    #[test]
    fn new_rejects_invalid_curves() {
        let p = |x, y| Point::new(x, y);
        let bad_handle = Interp::Bezier {
            c1: Handle { t: 1.5, dy: 0.0 },
            c2: Handle { t: 0.0, dy: 0.0 },
        };
        assert_eq!(
            Curve::new(vec![p(0.0, 0.0)], vec![]),
            Err(CurveError::TooFewPoints)
        );
        assert_eq!(
            Curve::new(vec![p(0.0, 0.0), p(1.0, 0.0)], vec![]),
            Err(CurveError::SegmentCount { points: 2, segs: 0 })
        );
        assert_eq!(
            Curve::new(vec![p(0.0, 0.0), p(1.0, f32::NAN)], vec![Interp::Linear]),
            Err(CurveError::NotFinite)
        );
        assert_eq!(
            Curve::new(vec![p(0.5, 0.0), p(0.2, 0.0)], vec![Interp::Linear]),
            Err(CurveError::Unsorted { index: 1 })
        );
        assert_eq!(
            Curve::new(vec![p(0.0, 0.0), p(1.0, 0.0)], vec![bad_handle]),
            Err(CurveError::HandleOutsideSegment { seg: 0 })
        );
    }

    #[test]
    fn json_round_trips_and_rejects_invalid_curves() {
        let c = curve(
            &[(0.0, 0.0), (0.5, 1.0), (1.0, -1.0)],
            &[straight(0.0, 1.0), Interp::Hold],
        );
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Curve>(&json).unwrap(), c);

        let unsorted = r#"{"points":[{"x":0.5,"y":0.0},{"x":0.1,"y":0.0}],"segs":["Linear"]}"#;
        assert!(serde_json::from_str::<Curve>(unsorted).is_err());
    }

    proptest! {
        #[test]
        fn random_bezier_handles_are_monotonic_and_finite(
            t1 in 0.0_f32..=1.0, t2 in 0.0_f32..=1.0,
            dy1 in -2.0_f32..2.0, dy2 in -2.0_f32..2.0,
            y0 in -1.0_f32..=1.0, y1 in -1.0_f32..=1.0,
            u in 0.0_f32..=1.0,
        ) {
            // x(s) never decreases.
            let (a1, a2) = (t1, 1.0 - t2);
            let mut prev = 0.0_f32;
            for k in 0..=200 {
                let x = cubic(0.0, a1, a2, 1.0, k as f32 / 200.0);
                prop_assert!(x >= prev - 1e-6, "x(s) decreased at step {}", k);
                prev = x;
            }
            // The solver inverts x(s).
            let s = solve_monotonic_x(u, a1, a2);
            prop_assert!((cubic(0.0, a1, a2, 1.0, s) - u).abs() < 1e-5);
            // Evaluation stays finite.
            let c = curve(&[(0.0, y0), (1.0, y1)], &[Interp::Bezier {
                c1: Handle { t: t1, dy: dy1 },
                c2: Handle { t: t2, dy: dy2 },
            }]);
            prop_assert!(c.eval(u).is_finite());
        }
    }
}
