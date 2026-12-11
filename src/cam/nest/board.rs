//! The room for boxes on one sheet, and finding the first free place on it.

use crate::geometry::geom::P;

/// The rounding slack when a box is tried against the board's edge or against another box, in the board's unit of length.
const FIT_SLACK: f64 = 1e-9;

/// Room for boxes on a sheet, seen from the corner nesting starts in: along the rows, then across
/// them.
pub(super) struct Board {
    pub(super) run: f64,
    pub(super) depth: f64,
    pub(super) taken: Vec<(P, P)>,
}

impl Board {
    pub(super) fn spot(&self, run: f64, depth: f64, clear: f64) -> Option<P> {
        // A box sits on the edge, or just past another one.
        let mut rows: Vec<f64> = std::iter::once(0.0).chain(self.taken.iter().map(|t| t.1[1] + clear)).filter(|v| *v >= 0.0).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        for v in rows {
            if v + depth > self.depth + FIT_SLACK {
                break;
            }
            let beside: Vec<&(P, P)> =
                self.taken.iter().filter(|(lo, hi)| lo[1] < v + depth + clear - FIT_SLACK && hi[1] + clear > v + FIT_SLACK).collect();
            let mut u = 0.0;
            while u + run <= self.run + FIT_SLACK {
                match beside.iter().find(|(lo, hi)| lo[0] < u + run + clear - FIT_SLACK && hi[0] + clear > u + FIT_SLACK) {
                    Some((_, hi)) => u = hi[0] + clear,
                    None => return Some([u, v]),
                }
            }
        }
        None
    }
}
