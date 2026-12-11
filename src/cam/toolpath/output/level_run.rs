//! A run of level cuts, where it turns tightly, and its moves split there.

use super::*;

/// Slowing down in tight corners: where the path turns sharply the cutter takes a wider bite, so
/// the rate drops near the corner. Off unless asked for. This is the least turn, in degrees, that
/// counts as a tight corner.
const CORNER_TURN_DEGREES: f64 = 45.0;

/// A run of level cuts: its moves, the first being where it starts from, their points and how far
/// along the run each one is.
pub(super) struct LevelRun<'a> {
    moves: &'a [Move],
    pts: Vec<[f64; 3]>,
    along: Vec<f64>,
}

impl<'a> LevelRun<'a> {
    pub(super) fn new(moves: &'a [Move]) -> Self {
        let pts: Vec<[f64; 3]> = moves.iter().map(|m| m.p).collect();
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        Self { moves, pts, along }
    }

    /// The point a distance `d` along the run.
    fn at(&self, d: f64) -> [f64; 2] {
        let (pts, along) = (&self.pts, &self.along);
        let d = d.clamp(0.0, along.last().copied().unwrap_or(0.0));
        let k = along.partition_point(|a| *a < d).clamp(1, pts.len() - 1);
        let t = (d - along[k - 1]) / (along[k] - along[k - 1]).max(crate::geometry::geom::NIL);
        [pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t, pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t]
    }

    /// The stretches of the run to go slowly along, from where to where: `reach` tool diameters
    /// either side of each tight corner, those that touch made one.
    pub(super) fn tight_spans(&self, dia: f64, reach: f64) -> Vec<(f64, f64)> {
        let (pts, along) = (&self.pts, &self.along);
        let r = dia / 2.0;
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for k in 1..pts.len() - 1 {
            let (a, v, b) = (self.at(along[k] - r), pts[k], self.at(along[k] + r));
            let (u, w) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
            let (lu, lw) = (u[0].hypot(u[1]), w[0].hypot(w[1]));
            if lu < crate::geometry::geom::SAME || lw < crate::geometry::geom::SAME {
                continue;
            }
            let cos = ((u[0] * w[0] + u[1] * w[1]) / (lu * lw)).clamp(-1.0, 1.0);
            if cos.acos().to_degrees() > CORNER_TURN_DEGREES {
                let span = (along[k] - reach * dia, along[k] + reach * dia);
                match spans.last_mut() {
                    Some(last) if span.0 <= last.1 => last.1 = span.1,
                    _ => spans.push(span),
                }
            }
        }
        spans
    }

    /// Adds the run's moves to `out`, each cut where a slow span starts or ends inside it, and
    /// marks in `slow` those that lie in a span.
    pub(super) fn split_at(&self, spans: &[(f64, f64)], out: &mut Vec<Move>, slow: &mut SlowMoves) {
        let (pts, along) = (&self.pts, &self.along);
        let inside = |d: f64| spans.iter().any(|s| d > s.0 && d < s.1);
        for k in 1..pts.len() {
            let (d0, d1) = (along[k - 1], along[k]);
            // Cut this move where a slow span starts or ends inside it.
            let mut cuts: Vec<f64> = spans
                .iter()
                .flat_map(|s| [s.0, s.1])
                .filter(|c| *c > d0 + crate::geometry::geom::SAME && *c < d1 - crate::geometry::geom::SAME)
                .collect();
            cuts.sort_by(f64::total_cmp);
            cuts.push(d1);
            let mut from = d0;
            let orig = self.moves[k];
            for c in cuts {
                let t = (c - d0) / (d1 - d0).max(crate::geometry::geom::NIL);
                let p = if c >= d1 {
                    orig.p
                } else {
                    [
                        pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t,
                        pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t,
                        pts[k - 1][2] + (pts[k][2] - pts[k - 1][2]) * t,
                    ]
                };
                let m = Move { p, ..orig };
                if inside((from + c) / 2.0) {
                    slow.ends.insert(SlowMoves::key(p));
                }
                out.push(m);
                from = c;
            }
        }
    }
}
