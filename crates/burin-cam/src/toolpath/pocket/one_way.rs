//! A stroke out and back along one line, cut one way only.

use super::*;

/// How far apart, as a share of the tool's diameter, the way out and the way back may be to clear
/// the same material.
const SAME_LINE_SHARE: f64 = 0.02;
/// The places looked at along a stroke.
const PLACES: usize = 800;
/// The way back is left out when it is longer than this many of the tool's diameter.
const WORTH_LEAVING_OUT: f64 = 2.0;

/// A closed stroke without its longest stretch that only goes over another again: an open line that
/// clears as much. None when there is no such stretch worth leaving out.
pub(super) fn one_way(stroke: &[P], dia: f64) -> Option<Vec<P>> {
    let along = Along::new(stroke);
    let step = along.total / PLACES as f64;
    let tolerance = SAME_LINE_SHARE * dia;
    let twins: Vec<Option<f64>> = (0..PLACES).map(|k| along.twin(k as f64 * step, tolerance)).collect();
    let (from, steps) = (0..PLACES).map(|i| (i, steps_again(&twins, i, step))).max_by_key(|(i, n)| (*n, std::cmp::Reverse(*i)))?;
    let (a, length) = (from as f64 * step, steps as f64 * step);
    (length > WORTH_LEAVING_OUT * dia).then(|| along.stretch(a + length, along.total - length))
}

/// How many places from `i` on go over another stretch again, none of them over one another.
fn steps_again(twins: &[Option<f64>], i: usize, step: f64) -> usize {
    let n = twins.len();
    // How far on from `i` the nearest place gone over is.
    let mut nearest = n as f64;
    for k in 0..n {
        let Some(twin) = twins[(i + k) % n] else { return k.saturating_sub(1) };
        nearest = nearest.min((twin / step - i as f64).rem_euclid(n as f64));
        if nearest <= (k + 1) as f64 {
            return k.saturating_sub(1);
        }
    }
    0
}

/// A closed line, with how far along it each of its points is.
struct Along<'a> {
    pts: &'a [P],
    at: Vec<f64>,
    total: f64,
}

impl<'a> Along<'a> {
    fn new(pts: &'a [P]) -> Self {
        let mut total = 0.0;
        let mut at = Vec::with_capacity(pts.len());
        for k in 0..pts.len() {
            at.push(total);
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            total += (b[0] - a[0]).hypot(b[1] - a[1]);
        }
        Self { pts, at, total }
    }

    /// The side that starts with point `k`: its ends and its length.
    fn side(&self, k: usize) -> (P, P, f64) {
        let next = self.at.get(k + 1).copied().unwrap_or(self.total);
        (self.pts[k], self.pts[(k + 1) % self.pts.len()], next - self.at[k])
    }

    /// The point this far along.
    fn point(&self, s: f64) -> P {
        let s = s.rem_euclid(self.total);
        let k = self.at.partition_point(|a| *a <= s).max(1) - 1;
        let (a, b, len) = self.side(k);
        let t = if len > 0.0 { ((s - self.at[k]) / len).min(1.0) } else { 0.0 };
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// How far along the line comes back within `tolerance` of its point at `s`, at its nearest.
    fn twin(&self, s: f64, tolerance: f64) -> Option<f64> {
        let p = self.point(s);
        let mut best: Option<(f64, f64)> = None;
        for k in 0..self.pts.len() {
            let (a, b, len) = self.side(k);
            if len <= 0.0 {
                continue;
            }
            let d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]).clamp(0.0, len);
            let off = (a[0] + d[0] * t - p[0]).hypot(a[1] + d[1] * t - p[1]);
            let round = (self.at[k] + t - s).abs();
            // Not the place itself, nor right by it.
            if off <= tolerance && round.min(self.total - round) > 4.0 * tolerance && best.is_none_or(|(o, _)| off < o) {
                best = Some((off, self.at[k] + t));
            }
        }
        best.map(|(_, at)| at)
    }

    /// The line from `s` on, this long.
    fn stretch(&self, s: f64, length: f64) -> Vec<P> {
        let start = s.rem_euclid(self.total);
        let mut between: Vec<(f64, P)> = self
            .at
            .iter()
            .zip(self.pts)
            .map(|(at, p)| ((at - start).rem_euclid(self.total), *p))
            .filter(|(at, _)| *at > burin_geometry::geom::NEAR && *at < length - burin_geometry::geom::NEAR)
            .collect();
        between.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = vec![self.point(start)];
        out.extend(between.into_iter().map(|(_, p)| p));
        out.push(self.point(start + length));
        out
    }
}
