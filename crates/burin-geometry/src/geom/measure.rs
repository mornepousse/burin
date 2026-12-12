//! Measuring lines: their box, length, area, how far a point is from them and whether it is inside.

use super::{Path, FARTHEST, NEAR, P, SAME};

/// Whether a number is nothing, so it needn't be written in a file.
pub fn is_nought(v: &f64) -> bool {
    *v == 0.0
}

/// Whether every point is a real number no farther than `FARTHEST`.
pub fn sane(pts: &[P]) -> bool {
    pts.iter().all(|p| p[0].is_finite() && p[1].is_finite() && p[0].abs() <= FARTHEST && p[1].abs() <= FARTHEST)
}

pub fn bbox<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<(P, P)> {
    let mut out: Option<(P, P)> = None;
    for p in paths.into_iter().flat_map(|path| path.pts.iter()) {
        let (lo, hi) = out.get_or_insert((*p, *p));
        lo[0] = lo[0].min(p[0]);
        lo[1] = lo[1].min(p[1]);
        hi[0] = hi[0].max(p[0]);
        hi[1] = hi[1].max(p[1]);
    }
    out
}

/// The length of a line through the points, in order.
pub fn polyline_length(pts: &[P]) -> f64 {
    length_through(pts.iter().copied())
}

/// The same for points that come one at a time, out of a list that holds more than points.
pub fn length_through(pts: impl IntoIterator<Item = P>) -> f64 {
    let mut pts = pts.into_iter().fuse();
    let mut from = pts.next().unwrap_or_default();
    pts.map(|to| {
        let piece = (to[0] - from[0]).hypot(to[1] - from[1]);
        from = to;
        piece
    })
    .sum()
}

pub fn dist2_seg(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    let (ex, ey) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    ex * ex + ey * ey
}

pub fn inside_even_odd<'a>(paths: impl IntoIterator<Item = &'a Path>, p: P) -> bool {
    let mut inside = false;
    for path in paths {
        if !path.closed {
            continue;
        }
        for (a, b) in path.segments() {
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                inside = !inside;
            }
        }
    }
    inside
}

/// Positive when counter-clockwise.
pub fn signed_area(pts: &[P]) -> f64 {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        * 0.5
}

/// The area a line encloses, whichever way round it goes.
pub fn area_of(path: &Path) -> f64 {
    let n = path.pts.len();
    (0..n).map(|i| path.pts[i][0] * path.pts[(i + 1) % n][1] - path.pts[(i + 1) % n][0] * path.pts[i][1]).sum::<f64>().abs() / 2.0
}

/// The next round number (1, 2 or 5 times a power of ten) at or above `v`.
pub fn nice_step(v: f64) -> f64 {
    let p = 10f64.powf(v.max(SAME).log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * p >= v {
            return m * p;
        }
    }
    10.0 * p
}

/// How far a shape passes from `spot`, and its direction there (a unit vector in the job's
/// coordinates).
pub fn tab_direction(path: &Path, spot: P) -> Option<(f64, [f64; 2])> {
    path.segments()
        .filter_map(|(a, b)| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            (len > SAME).then(|| (dist2_seg(spot, a, b), [dx / len, dy / len]))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Whether two places are the same, to a hair (`NEAR` along each axis).
pub fn same_place(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < NEAR && (a[1] - b[1]).abs() < NEAR
}

/// The point a share `t` of the way from `a` to `b`.
pub fn lerp(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
