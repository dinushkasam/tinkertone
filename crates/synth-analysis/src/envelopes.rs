//! Measured envelopes thinned to the points they need (MVP design §5.2, step 6), with
//! the error measured as the engine draws them.

use synth_core::curve::{Curve, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::rdp;

/// Indices of the points of a level envelope, given as (time, plain amplitude), to keep
/// so that the envelope the engine draws through them stays within `tolerance_db` of
/// every point dropped. Both ends are kept, and so is each of `anchors`.
///
/// The engine joins points with straight lines in plain amplitude, so the error is
/// measured on that line, in dB, with levels under `floor` counting as `floor`. Thinning
/// in dB instead, as the analysis spike did, keeps a fall that is straight in dB as one
/// segment, which the engine then draws above the measured level, the more so the
/// deeper the fall (the M4 review).
pub fn thin_level(
    points: &[(f32, f32)],
    tolerance_db: f32,
    floor: f32,
    anchors: &[usize],
) -> Vec<usize> {
    let db = |v: f32| 20.0 * v.max(floor).log10();
    thin_spans(
        points,
        anchors,
        tolerance_db,
        |(x0, y0), (x1, y1), (x, y)| {
            let line = if x1 > x0 {
                y0 + (y1 - y0) * (x - x0) / (x1 - x0)
            } else {
                y0
            };
            (db(line) - db(y)).abs()
        },
    )
}

/// Indices of the points of `points` to keep so that the polyline through them passes
/// within `tolerance` (in y) of every point dropped ([`rdp::simplify`]), keeping both
/// ends and each of `anchors`.
pub fn thin(points: &[(f32, f32)], tolerance: f32, anchors: &[usize]) -> Vec<usize> {
    let mut kept = Vec::new();
    for (a, b) in spans(points.len(), anchors) {
        let part = rdp::simplify(&points[a..=b], tolerance);
        kept.extend(part.into_iter().map(|i| a + i));
    }
    kept.dedup();
    kept
}

/// The spans between neighbouring anchors, both ends included as anchors.
fn spans(len: usize, anchors: &[usize]) -> Vec<(usize, usize)> {
    if len == 0 {
        return Vec::new();
    }
    let mut cuts: Vec<usize> = anchors.iter().copied().filter(|&a| a < len).collect();
    cuts.extend([0, len - 1]);
    cuts.sort_unstable();
    cuts.dedup();
    if cuts.len() == 1 {
        return vec![(0, 0)];
    }
    cuts.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Ramer–Douglas–Peucker over each span between anchors: while some point of a span is
/// more than `tolerance` from the line joining its ends, by `error(start, end, point)`,
/// the worst is kept and the span split there.
fn thin_spans(
    points: &[(f32, f32)],
    anchors: &[usize],
    tolerance: f32,
    error: impl Fn((f32, f32), (f32, f32), (f32, f32)) -> f32,
) -> Vec<usize> {
    let n = points.len();
    let mut keep = vec![false; n];
    let mut stack = spans(n, anchors);
    for &(a, b) in &stack {
        keep[a] = true;
        keep[b] = true;
    }
    while let Some((a, b)) = stack.pop() {
        let worst = (a + 1..b)
            .map(|i| (i, error(points[a], points[b], points[i])))
            .max_by(|p, q| p.1.total_cmp(&q.1));
        if let Some((i, e)) = worst
            && e > tolerance
        {
            keep[i] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

/// An envelope through `points` in straight segments, with `sustain` on point indices.
pub fn envelope(points: &[(f32, f32)], sustain: Option<Sustain>) -> Result<Envelope, String> {
    let segs = vec![Interp::Linear; points.len().saturating_sub(1)];
    let curve = Curve::new(
        points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        segs,
    )
    .map_err(|e| format!("{e:?}"))?;
    Envelope::new(curve, sustain).map_err(|e| format!("{e:?}"))
}

/// `env` with every point's level scaled by `gain`, its sustain kept.
pub fn scaled(env: &Envelope, gain: f32) -> Result<Envelope, String> {
    let points: Vec<(f32, f32)> = env
        .curve()
        .points()
        .iter()
        .map(|p| (p.x, p.y * gain))
        .collect();
    envelope(&points, env.sustain())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line through the kept points at `x`, in plain amplitude, as the engine draws
    /// it.
    fn drawn(points: &[(f32, f32)], kept: &[usize], x: f32) -> f32 {
        let seg = kept
            .windows(2)
            .find(|w| points[w[1]].0 >= x)
            .unwrap_or(&kept[kept.len() - 2..]);
        let ((x0, y0), (x1, y1)) = (points[seg[0]], points[seg[1]]);
        y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    }

    /// A note's level: a 30 ms rise, a hold, and a 60 dB fall over 0.3 s, frame by frame.
    fn swell_and_fall() -> Vec<(f32, f32)> {
        (0..100)
            .map(|j| {
                let t = j as f32 * 0.01;
                let level = if t < 0.03 {
                    t / 0.03
                } else if t < 0.5 {
                    1.0
                } else {
                    10.0_f32.powf(-3.0 * ((t - 0.5) / 0.3).min(1.0))
                };
                (t, level)
            })
            .collect()
    }

    #[test]
    fn a_level_envelope_stays_within_half_a_decibel_as_the_engine_draws_it() {
        let points = swell_and_fall();
        let kept = thin_level(&points, 0.5, 1e-4, &[]);
        let mut worst = 0.0_f32;
        for &(x, y) in &points {
            let error = 20.0 * (drawn(&points, &kept, x).max(1e-4) / y.max(1e-4)).log10();
            worst = worst.max(error.abs());
        }
        // Measured: 0.49 dB, with 19 of the 100 points.
        assert!(worst <= 0.5, "{worst} dB over {} points", kept.len());
        assert!(kept.len() < 30, "{} points", kept.len());
        // Thinned in dB, as the spike did, the fall is one straight segment in dB, which
        // the engine draws straight in amplitude, far above the measured level: measured
        // 35 dB at worst.
        let in_db: Vec<(f32, f32)> = points
            .iter()
            .map(|&(x, y)| (x, 20.0 * y.max(1e-4).log10()))
            .collect();
        let spike = rdp::simplify(&in_db, 0.5);
        let spike_worst = points
            .iter()
            .map(|&(x, y)| {
                (20.0 * (drawn(&points, &spike, x).max(1e-4) / y.max(1e-4)).log10()).abs()
            })
            .fold(0.0_f32, f32::max);
        assert!(spike_worst > 10.0, "{spike_worst} dB");
    }

    #[test]
    fn anchors_are_kept() {
        let flat: Vec<(f32, f32)> = (0..50).map(|j| (j as f32, 0.5)).collect();
        assert_eq!(thin_level(&flat, 0.5, 1e-4, &[]), vec![0, 49]);
        assert_eq!(thin_level(&flat, 0.5, 1e-4, &[10, 30]), vec![0, 10, 30, 49]);
        assert_eq!(thin(&flat, 0.01, &[10, 30]), vec![0, 10, 30, 49]);
    }
}
