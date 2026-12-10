//! Slowing down for sharp corners: which moves go slower, and by how much.

use super::*;

/// Slowing down in tight corners: where the path turns sharply the cutter takes a wider bite, so
/// the rate drops near the corner. Off unless asked for. This is the least turn, in degrees, that
/// counts as a tight corner.
const CORNER_TURN_DEGREES: f64 = 45.0;
/// The share of the cutting rate near a tight corner, at first.
pub const CORNER_RATE_SHARE: f64 = 0.5;

/// The corner tolerance offered for LinuxCNC's `G64 P`, in millimetres (`G64 P0.03`).
pub const BLEND_TOLERANCE_MM: f64 = 0.03;

/// How far before and after the corner the rate stays down, in tool diameters.
pub const CORNER_REACH: f64 = 1.0;

/// The end points of the moves that cut slowly, and their share of the cutting rate.
#[derive(Clone, Debug, Default)]
pub struct SlowMoves {
    share: f64,
    pub(in crate::cam::toolpath) ends: std::collections::HashSet<[u64; 3]>,
}

impl SlowMoves {
    fn key(p: [f64; 3]) -> [u64; 3] {
        [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
    }

    /// The cutting rate's share for a move ending here.
    pub(in crate::cam::toolpath) fn share_at(slow: Option<&SlowMoves>, p: [f64; 3]) -> f64 {
        slow.filter(|s| s.ends.contains(&Self::key(p))).map_or(1.0, |s| s.share)
    }
}

/// Splits the cutting moves near each tight corner so they can go slower. A corner is tight where
/// the way in over one tool radius and the way out over one tool radius differ by more than
/// `CORNER_TURN_DEGREES`, which also catches small curves drawn as many short moves. Only level
/// cuts count; ramps and plunges keep their own rate.
pub fn slow_corners(moves: &[Move], dia: f64, share: f64, reach: f64) -> (Vec<Move>, SlowMoves) {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut slow = SlowMoves { share, ends: Default::default() };
    let level = |a: [f64; 3], b: &Move| {
        !b.rapid
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) >= (b.p[2] - a[2]).abs() * 4.0
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > crate::geom::SAME
    };
    let mut i = 0;
    while i < moves.len() {
        // A run of level cuts from moves[i - 1] (its start point) through moves[j - 1].
        if i == 0 || !level(moves[i - 1].p, &moves[i]) {
            out.push(moves[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < moves.len() && level(moves[j - 1].p, &moves[j]) {
            j += 1;
        }
        let pts: Vec<[f64; 3]> = moves[i - 1..j].iter().map(|m| m.p).collect();
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let at = |d: f64| {
            let d = d.clamp(0.0, along.last().copied().unwrap_or(0.0));
            let k = along.partition_point(|a| *a < d).clamp(1, pts.len() - 1);
            let t = (d - along[k - 1]) / (along[k] - along[k - 1]).max(crate::geom::NIL);
            [pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t, pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t]
        };
        let r = dia / 2.0;
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for k in 1..pts.len() - 1 {
            let (a, v, b) = (at(along[k] - r), pts[k], at(along[k] + r));
            let (u, w) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
            let (lu, lw) = (u[0].hypot(u[1]), w[0].hypot(w[1]));
            if lu < crate::geom::SAME || lw < crate::geom::SAME {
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
        if spans.is_empty() {
            out.extend_from_slice(&moves[i..j]);
            i = j;
            continue;
        }
        let inside = |d: f64| spans.iter().any(|s| d > s.0 && d < s.1);
        for k in 1..pts.len() {
            let (d0, d1) = (along[k - 1], along[k]);
            // Cut this move where a slow span starts or ends inside it.
            let mut cuts: Vec<f64> =
                spans.iter().flat_map(|s| [s.0, s.1]).filter(|c| *c > d0 + crate::geom::SAME && *c < d1 - crate::geom::SAME).collect();
            cuts.sort_by(f64::total_cmp);
            cuts.push(d1);
            let mut from = d0;
            let orig = moves[i - 1 + k];
            for c in cuts {
                let t = (c - d0) / (d1 - d0).max(crate::geom::NIL);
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
        i = j;
    }
    (out, slow)
}
