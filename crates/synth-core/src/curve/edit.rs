//! Edit operations on curves, constrained to a [`Domain`].
//!
//! Every operation expects a curve that satisfies its domain and keeps it that way, along
//! with the invariants listed on [`Curve`]. Non-finite input is ignored.

use super::{Curve, Handle, Interp, Point};

/// Where a curve's points and handles may go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Domain {
    pub x_min: f32,
    pub x_max: f32,
    pub y_min: f32,
    pub y_max: f32,
    /// The last point's x is fixed at `x_max` (waves). Otherwise the last point may sit
    /// anywhere up to `x_max` and sets the curve's length (envelopes).
    pub fixed_end: bool,
}

impl Domain {
    /// One wave cycle: phase 0..1, amplitude -1..1, both ends fixed.
    pub const WAVE: Domain = Domain {
        x_min: 0.0,
        x_max: 1.0,
        y_min: -1.0,
        y_max: 1.0,
        fixed_end: true,
    };

    pub fn clamp_y(&self, y: f32) -> f32 {
        y.clamp(self.y_min, self.y_max)
    }

    /// Whether `curve` satisfies this domain: the first point at `x_min`; the last point
    /// at `x_max` (fixed end) or not beyond it; every point and bezier handle within the
    /// y range. Keeping handles in range keeps the whole curve in range: a bezier stays
    /// inside the hull of its control points.
    pub fn contains(&self, curve: &Curve) -> bool {
        // Handle heights are stored as offsets, so allow for rounding.
        const EPS: f32 = 1e-5;
        let pts = curve.points();
        let (first, last) = (pts[0], pts[pts.len() - 1]);
        let ends = first.x == self.x_min
            && if self.fixed_end {
                last.x == self.x_max
            } else {
                last.x <= self.x_max
            };
        let points = pts.iter().all(|p| (self.y_min..=self.y_max).contains(&p.y));
        let handles = (0..curve.segs().len())
            .filter_map(|seg| curve.handle_points(seg))
            .flatten()
            .all(|h| h.y >= self.y_min - EPS && h.y <= self.y_max + EPS);
        ends && points && handles
    }
}

/// The interpolation a segment can be switched to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpKind {
    Linear,
    Hold,
    Bezier,
}

impl Interp {
    pub fn kind(&self) -> InterpKind {
        match self {
            Interp::Linear => InterpKind::Linear,
            Interp::Hold => InterpKind::Hold,
            Interp::Bezier { .. } => InterpKind::Bezier,
        }
    }
}

/// One of a bezier segment's two handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleSide {
    /// `c1`, belonging to the segment's start point.
    Start,
    /// `c2`, belonging to the segment's end point.
    End,
}

/// Handles a third of the way along the straight line from `y0` to `y1`: the bezier
/// is then exactly that line.
fn straight_handles(y0: f32, y1: f32) -> (Handle, Handle) {
    let d = (y1 - y0) / 3.0;
    (
        Handle {
            t: 1.0 / 3.0,
            dy: d,
        },
        Handle {
            t: 1.0 / 3.0,
            dy: -d,
        },
    )
}

impl Curve {
    /// Adds a point at (`x`, `y`) and returns its index.
    ///
    /// The point splits the segment containing `x`; both halves keep that segment's
    /// interpolation. For a bezier, the outer handles stay with their points and the new
    /// point gets straight handles. On a free-end domain an `x` past the last point
    /// appends a linear segment.
    pub fn insert_point(&mut self, domain: &Domain, x: f32, y: f32) -> Option<usize> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let y = domain.clamp_y(y);
        let last = self.points.len() - 1;
        let (first_x, last_x) = (self.points[0].x, self.points[last].x);
        if !domain.fixed_end && x.min(domain.x_max) > last_x {
            self.points.push(Point::new(x.min(domain.x_max), y));
            self.segs.push(Interp::Linear);
            return Some(last + 1);
        }
        let x = x.clamp(first_x, last_x);
        // After every point at or left of x, but between the first and the last point.
        let j = self.points.partition_point(|p| p.x <= x).clamp(1, last);
        let split = self.segs[j - 1];
        self.points.insert(j, Point::new(x, y));
        let (left, right) = match split {
            Interp::Bezier { c1, c2 } => {
                let (_, new_c2) = straight_handles(self.points[j - 1].y, y);
                let (new_c1, _) = straight_handles(y, self.points[j + 1].y);
                (
                    Interp::Bezier { c1, c2: new_c2 },
                    Interp::Bezier { c1: new_c1, c2 },
                )
            }
            other => (other, other),
        };
        self.segs[j - 1] = left;
        self.segs.insert(j, right);
        Some(j)
    }

    /// Removes point `i`, merging its two segments into one with the left segment's
    /// interpolation (a merged bezier keeps the outer handles). The first and last points
    /// cannot be removed, and indices past the end are refused; returns whether the point
    /// was removed.
    pub fn remove_point(&mut self, i: usize) -> bool {
        if i == 0 || i >= self.points.len() - 1 {
            return false;
        }
        let (left, right) = (self.segs[i - 1], self.segs[i]);
        self.points.remove(i);
        self.segs.remove(i);
        self.segs[i - 1] = match (left, right) {
            (Interp::Bezier { c1, .. }, Interp::Bezier { c2, .. }) => Interp::Bezier { c1, c2 },
            (Interp::Bezier { c1, .. }, _) => {
                let (_, c2) = straight_handles(self.points[i - 1].y, self.points[i].y);
                Interp::Bezier { c1, c2 }
            }
            (other, _) => other,
        };
        true
    }

    /// Moves point `i` towards (`x`, `y`). `x` stays between the neighbouring points; the
    /// first point keeps `x_min`, and on a fixed-end domain the last point keeps `x_max`.
    /// The point's own handles move with it and stay within the domain.
    pub fn move_point(&mut self, domain: &Domain, i: usize, x: f32, y: f32) {
        if i >= self.points.len() || !x.is_finite() || !y.is_finite() {
            return;
        }
        let last = self.points.len() - 1;
        let x = if i == 0 {
            domain.x_min
        } else if i == last && domain.fixed_end {
            domain.x_max
        } else {
            let hi = if i == last {
                domain.x_max
            } else {
                self.points[i + 1].x
            };
            x.clamp(self.points[i - 1].x, hi)
        };
        let y = domain.clamp_y(y);
        self.points[i] = Point::new(x, y);
        if i > 0
            && let Interp::Bezier { c2, .. } = &mut self.segs[i - 1]
        {
            c2.dy = domain.clamp_y(y + c2.dy) - y;
        }
        if i < last
            && let Interp::Bezier { c1, .. } = &mut self.segs[i]
        {
            c1.dy = domain.clamp_y(y + c1.dy) - y;
        }
    }

    /// Switches segment `seg` to `kind`. A segment that becomes a bezier starts with
    /// straight handles, so a linear segment keeps its shape.
    pub fn set_interp_kind(&mut self, seg: usize, kind: InterpKind) {
        let Some(current) = self.segs.get(seg) else {
            return;
        };
        if current.kind() == kind {
            return;
        }
        self.segs[seg] = match kind {
            InterpKind::Linear => Interp::Linear,
            InterpKind::Hold => Interp::Hold,
            InterpKind::Bezier => {
                let (c1, c2) = straight_handles(self.points[seg].y, self.points[seg + 1].y);
                Interp::Bezier { c1, c2 }
            }
        };
    }

    /// Moves a handle of bezier segment `seg` towards (`x`, `y`): `x` is kept within the
    /// segment's span and `y` within the domain. Does nothing for other segments.
    pub fn move_handle(&mut self, domain: &Domain, seg: usize, side: HandleSide, x: f32, y: f32) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let Some(Interp::Bezier { c1, c2 }) = self.segs.get_mut(seg) else {
            return;
        };
        let (p0, p1) = (self.points[seg], self.points[seg + 1]);
        let w = p1.x - p0.x;
        let y = domain.clamp_y(y);
        let (handle, vertex, along) = match side {
            HandleSide::Start => (c1, p0, x - p0.x),
            HandleSide::End => (c2, p1, p1.x - x),
        };
        if w > 0.0 {
            handle.t = (along / w).clamp(0.0, 1.0);
        }
        handle.dy = y - vertex.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const ENVELOPE: Domain = Domain {
        x_min: 0.0,
        x_max: 30.0,
        y_min: 0.0,
        y_max: 1.0,
        fixed_end: false,
    };

    fn curve(points: &[(f32, f32)], segs: &[Interp]) -> Curve {
        Curve::new(
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            segs.to_vec(),
        )
        .unwrap()
    }

    fn xs(c: &Curve) -> Vec<f32> {
        c.points().iter().map(|p| p.x).collect()
    }

    #[test]
    fn insert_splits_the_segment_and_keeps_its_interpolation() {
        let mut c = curve(
            &[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)],
            &[Interp::Linear, Interp::Hold],
        );
        assert_eq!(c.insert_point(&Domain::WAVE, 0.75, -0.5), Some(2));
        assert_eq!(xs(&c), [0.0, 0.5, 0.75, 1.0]);
        assert_eq!(c.segs(), [Interp::Linear, Interp::Hold, Interp::Hold]);
    }

    #[test]
    fn insert_into_a_bezier_keeps_the_outer_handles() {
        let (c1, c2) = (Handle { t: 0.5, dy: 0.4 }, Handle { t: 0.25, dy: -0.2 });
        let mut c = curve(&[(0.0, 0.0), (1.0, 0.0)], &[Interp::Bezier { c1, c2 }]);
        c.insert_point(&Domain::WAVE, 0.5, 0.6);
        let [
            Interp::Bezier { c1: left_c1, .. },
            Interp::Bezier { c2: right_c2, .. },
        ] = c.segs()
        else {
            panic!("both halves should be beziers: {:?}", c.segs());
        };
        assert_eq!((*left_c1, *right_c2), (c1, c2));
    }

    #[test]
    fn insert_clamps_y_and_appends_past_a_free_end() {
        let mut c = curve(&[(0.0, 0.0), (0.5, 1.0)], &[Interp::Linear]);
        assert_eq!(c.insert_point(&ENVELOPE, 2.0, 3.0), Some(2));
        assert_eq!(c.points()[2], Point::new(2.0, 1.0));
        assert_eq!(c.segs()[1], Interp::Linear);
    }

    #[test]
    fn end_points_and_missing_points_cannot_be_removed() {
        let mut c = curve(
            &[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)],
            &[Interp::Hold, Interp::Linear],
        );
        assert!(!c.remove_point(0));
        assert!(!c.remove_point(2));
        assert!(!c.remove_point(3));
        assert!(!c.remove_point(usize::MAX));
        assert!(c.remove_point(1));
        assert_eq!(xs(&c), [0.0, 1.0]);
        assert_eq!(c.segs(), [Interp::Hold]);
    }

    #[test]
    fn moving_keeps_x_between_neighbours_and_ends_fixed() {
        let mut c = curve(
            &[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)],
            &[Interp::Linear, Interp::Linear],
        );
        c.move_point(&Domain::WAVE, 1, 3.0, 0.2);
        assert_eq!(c.points()[1], Point::new(1.0, 0.2));
        c.move_point(&Domain::WAVE, 0, 0.7, 5.0);
        assert_eq!(c.points()[0], Point::new(0.0, 1.0));
        c.move_point(&Domain::WAVE, 2, 0.3, -0.4);
        assert_eq!(c.points()[2], Point::new(1.0, -0.4));
    }

    #[test]
    fn a_free_end_point_sets_the_length() {
        let mut c = curve(&[(0.0, 0.0), (0.5, 1.0)], &[Interp::Linear]);
        c.move_point(&ENVELOPE, 1, 4.0, 0.5);
        assert_eq!(c.points()[1], Point::new(4.0, 0.5));
        c.move_point(&ENVELOPE, 1, 99.0, 0.5);
        assert_eq!(c.points()[1].x, 30.0);
    }

    #[test]
    fn switching_linear_to_bezier_keeps_the_shape() {
        let mut c = curve(
            &[(0.0, -0.3), (0.4, 0.9), (1.0, 0.1)],
            &[Interp::Linear, Interp::Linear],
        );
        let before: Vec<f32> = c.sample(64);
        c.set_interp_kind(0, InterpKind::Bezier);
        c.set_interp_kind(1, InterpKind::Bezier);
        for (a, b) in before.iter().zip(c.sample(64)) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn handles_stay_in_their_segment_and_the_domain() {
        let mut c = curve(&[(0.0, 0.0), (0.5, 0.5)], &[Interp::Linear]);
        c.set_interp_kind(0, InterpKind::Bezier);
        c.move_handle(&Domain::WAVE, 0, HandleSide::Start, 2.0, 7.0);
        c.move_handle(&Domain::WAVE, 0, HandleSide::End, -1.0, -7.0);
        let [h1, h2] = c.handle_points(0).unwrap();
        assert_eq!((h1, h2), (Point::new(0.5, 1.0), Point::new(0.0, -1.0)));
    }

    #[derive(Clone, Debug)]
    enum Op {
        Insert(f32, f32),
        Remove(usize),
        Move(usize, f32, f32),
        SetKind(usize, InterpKind),
        MoveHandle(usize, HandleSide, f32, f32),
    }

    /// Random edits, with x and y given as fractions of the domain (beyond it at the edges).
    fn op() -> impl Strategy<Value = Op> {
        let frac = -0.3_f32..1.3;
        let kind = prop_oneof![
            Just(InterpKind::Linear),
            Just(InterpKind::Hold),
            Just(InterpKind::Bezier)
        ];
        let side = prop_oneof![Just(HandleSide::Start), Just(HandleSide::End)];
        prop_oneof![
            (frac.clone(), frac.clone()).prop_map(|(x, y)| Op::Insert(x, y)),
            any::<usize>().prop_map(Op::Remove),
            (any::<usize>(), frac.clone(), frac.clone()).prop_map(|(i, x, y)| Op::Move(i, x, y)),
            (any::<usize>(), kind).prop_map(|(i, k)| Op::SetKind(i, k)),
            (any::<usize>(), side, frac.clone(), frac)
                .prop_map(|(i, s, x, y)| Op::MoveHandle(i, s, x, y)),
        ]
    }

    fn apply(c: &mut Curve, d: &Domain, op: &Op) {
        let x = |f: f32| d.x_min + f * (d.x_max - d.x_min);
        let y = |f: f32| d.y_min + f * (d.y_max - d.y_min);
        let (points, segs) = (c.points().len(), c.segs().len());
        match *op {
            Op::Insert(fx, fy) => {
                c.insert_point(d, x(fx), y(fy));
            }
            Op::Remove(i) => {
                c.remove_point(i % points);
            }
            Op::Move(i, fx, fy) => c.move_point(d, i % points, x(fx), y(fy)),
            Op::SetKind(i, kind) => c.set_interp_kind(i % segs, kind),
            Op::MoveHandle(i, side, fx, fy) => c.move_handle(d, i % segs, side, x(fx), y(fy)),
        }
    }

    fn check_random_edits(start: Curve, domain: Domain, ops: &[Op]) -> Result<(), TestCaseError> {
        let mut c = start;
        for (n, op) in ops.iter().enumerate() {
            apply(&mut c, &domain, op);
            let rebuilt = Curve::new(c.points().to_vec(), c.segs().to_vec());
            prop_assert!(
                rebuilt.is_ok(),
                "edit {} ({:?}) broke the curve: {:?}",
                n,
                op,
                rebuilt
            );
            prop_assert!(
                domain.contains(&c),
                "edit {} ({:?}) left the domain: {:?}",
                n,
                op,
                c
            );
        }
        Ok(())
    }

    proptest! {
        // 100 cases of 100 edits each: 10 000 random edits per domain.
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn random_wave_edits_keep_every_invariant(ops in prop::collection::vec(op(), 100)) {
            check_random_edits(Curve::sine(), Domain::WAVE, &ops)?;
        }

        #[test]
        fn random_envelope_edits_keep_every_invariant(ops in prop::collection::vec(op(), 100)) {
            let start = curve(&[(0.0, 0.0), (0.01, 1.0), (0.5, 0.0)], &[Interp::Linear, Interp::Linear]);
            check_random_edits(start, ENVELOPE, &ops)?;
        }
    }
}
