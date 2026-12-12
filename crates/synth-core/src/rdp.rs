//! Ramer–Douglas–Peucker: thinning a polyline to the points it needs. Analysis thins
//! measured envelopes and waves with it (MVP design §5.2), and harmonics become a curve
//! through it (MVP design §3.2).

/// Indices of the points of `points` to keep, in order, so that the polyline through them
/// passes within `tolerance` (measured in y) of every point dropped. Both ends are kept.
///
/// The error is vertical because curves are interpolated in x, as the engine does.
/// `points` must have increasing x.
pub fn simplify(points: &[(f32, f32)], tolerance: f32) -> Vec<usize> {
    let n = points.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut spans = vec![(0, n - 1)];
    while let Some((a, b)) = spans.pop() {
        let (x0, y0) = points[a];
        let (x1, y1) = points[b];
        let slope = if x1 > x0 { (y1 - y0) / (x1 - x0) } else { 0.0 };
        let worst = (a + 1..b)
            .map(|i| {
                let (x, y) = points[i];
                (i, (y - (y0 + slope * (x - x0))).abs())
            })
            .max_by(|p, q| p.1.total_cmp(&q.1));
        if let Some((i, err)) = worst
            && err > tolerance
        {
            keep[i] = true;
            spans.push((a, i));
            spans.push((i, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// The polyline through `kept` at `x`, by linear interpolation.
    fn at(points: &[(f32, f32)], kept: &[usize], x: f32) -> f32 {
        let seg = kept
            .windows(2)
            .find(|w| points[w[1]].0 >= x)
            .unwrap_or(&kept[kept.len() - 2..]);
        let ((x0, y0), (x1, y1)) = (points[seg[0]], points[seg[1]]);
        if x1 > x0 {
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        } else {
            y0
        }
    }

    #[test]
    fn a_straight_line_keeps_only_its_ends() {
        let line: Vec<(f32, f32)> = (0..100).map(|i| (i as f32, 2.0 * i as f32 + 1.0)).collect();
        assert_eq!(simplify(&line, 1e-3), vec![0, 99]);
    }

    #[test]
    fn a_corner_is_kept() {
        let vee = [(0.0, 1.0), (1.0, 0.5), (2.0, 0.0), (3.0, 0.5), (4.0, 1.0)];
        assert_eq!(simplify(&vee, 0.1), vec![0, 2, 4]);
    }

    proptest! {
        #[test]
        fn every_dropped_point_stays_within_the_tolerance(
            ys in prop::collection::vec(-1.0_f32..1.0, 2..200),
            tolerance in 0.001_f32..0.5,
        ) {
            let points: Vec<(f32, f32)> =
                ys.iter().enumerate().map(|(i, &y)| (i as f32, y)).collect();
            let kept = simplify(&points, tolerance);
            prop_assert_eq!(kept[0], 0);
            prop_assert_eq!(kept[kept.len() - 1], points.len() - 1);
            prop_assert!(kept.windows(2).all(|w| w[0] < w[1]));
            for &(x, y) in &points {
                prop_assert!((at(&points, &kept, x) - y).abs() <= tolerance + 1e-5);
            }
        }
    }
}
