//! One straight piece of a rail, and where a place of the grid stands beside it.

use super::Rail;
use crate::geometry::geom::P;

/// A straight piece of a rail: its ends, the way it runs, its length, and the way the pieces
/// before and after it run, when there are any.
pub(super) struct Stretch {
    pub(super) a: P,
    pub(super) b: P,
    t: P,
    len: f64,
    prev: Option<P>,
    next: Option<P>,
    /// Whether the rail goes on before its start and after its end, so each is a corner.
    joint_before: bool,
    joint_after: bool,
}

impl Stretch {
    /// The piece from the rail's point `k` to the next; none when it has no length.
    pub(super) fn of(rail: &Rail, k: usize) -> Option<Stretch> {
        let segs = rail.pts.len() - 1;
        let (a, b) = (rail.pts[k], rail.pts[k + 1]);
        let t = rail.heading(k);
        let len = rail.along[k + 1] - rail.along[k];
        if len <= crate::geometry::geom::NIL {
            return None;
        }
        // The lines halving the corners at each end, for sharp corners.
        let prev = if k > 0 {
            Some(rail.heading(k - 1))
        } else if rail.closed {
            Some(rail.heading(segs - 1))
        } else {
            None
        };
        let next = if k + 1 < segs {
            Some(rail.heading(k + 1))
        } else if rail.closed {
            Some(rail.heading(0))
        } else {
            None
        };
        Some(Stretch { a, b, t, len, prev, next, joint_before: k > 0 || rail.closed, joint_after: k + 1 < segs || rail.closed })
    }

    /// Where the place `at` stands beside this piece: its offset across it and its distance
    /// along it. None when it is further than half of `widest` to the side, or past an end
    /// that this piece doesn't fill.
    pub(super) fn place(&self, at: P, widest: f64, sharp: bool) -> Option<(f64, f64)> {
        let (a, b, t, len) = (self.a, self.b, self.t, self.len);
        let nrm = [-t[1], t[0]];
        let p = [at[0] - a[0], at[1] - a[1]];
        let along = p[0] * t[0] + p[1] * t[1];
        let off = p[0] * nrm[0] + p[1] * nrm[1];
        if off.abs() > widest / 2.0 {
            return None;
        }
        let inside = if sharp { self.between_corners(p, along) } else { along >= 0.0 && along <= len };
        if inside {
            return Some((off, along.clamp(0.0, len)));
        }
        if sharp {
            return None;
        }
        // Round corners: the distance to the corner point itself, on joints only.
        let (q, joint) = if along < 0.0 && self.joint_before {
            (a, 0.0)
        } else if along > len && self.joint_after {
            (b, len)
        } else {
            return None;
        };
        let d = (at[0] - q[0]).hypot(at[1] - q[1]);
        Some((d * off.signum(), joint))
    }

    /// Ahead of the halving line at the start, behind the one at the end. `p` is the place
    /// counted from the piece's start, `along` its distance along the piece.
    fn between_corners(&self, p: P, along: f64) -> bool {
        let (a, b, t) = (self.a, self.b, self.t);
        let start_ok = match self.prev {
            Some(pd) => {
                let h = [t[0] + pd[0], t[1] + pd[1]];
                p[0] * h[0] + p[1] * h[1] >= 0.0
            }
            None => along >= 0.0,
        };
        let pe = [p[0] - (b[0] - a[0]), p[1] - (b[1] - a[1])];
        let end_ok = match self.next {
            Some(nd) => {
                let h = [t[0] + nd[0], t[1] + nd[1]];
                pe[0] * h[0] + pe[1] * h[1] <= 0.0
            }
            None => along <= self.len,
        };
        start_ok && end_ok
    }
}
