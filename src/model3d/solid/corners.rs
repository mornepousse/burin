//! The corners of a part's faces and slabs, to put the same points on every edge through them.

use super::types::Face;
use crate::geometry::geom::regions::{drop_spikes, Shapes, SNAP_GRID};
use crate::geometry::geom::{dist2_seg, P};
use std::collections::HashMap;

/// Every corner of every face and slab, sorted into square cells, to put the same points on
/// every edge through them.
pub(super) struct Corners {
    corners: Vec<P>,
    lo: P,
    bucket: f64,
    grid: HashMap<(i64, i64), Vec<usize>>,
}

impl Corners {
    pub(super) fn of(faces: &[Face], slabs: &[Shapes]) -> Corners {
        let mut corners: Vec<P> = Vec::new();
        let mut seen: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
        for p in faces.iter().flat_map(|(_, s, _)| s.iter().flatten().flatten()).chain(slabs.iter().flatten().flatten().flatten()) {
            if seen.insert(snap_key(*p)) {
                corners.push(*p);
            }
        }
        let (lo, hi) = corners
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
        let bucket = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / (corners.len() as f64).sqrt().max(1.0)).max(SNAP_GRID * 100.0);
        let mut found = Corners { corners, lo, bucket, grid: HashMap::new() };
        for i in 0..found.corners.len() {
            let cell = found.cell(found.corners[i]);
            found.grid.entry(cell).or_default().push(i);
        }
        found
    }

    fn cell(&self, p: P) -> (i64, i64) {
        (((p[0] - self.lo[0]) / self.bucket).floor() as i64, ((p[1] - self.lo[1]) / self.bucket).floor() as i64)
    }

    /// The corners lying on the edge from `a` to `b`, between its ends, in order along it.
    fn on_edge(&self, a: P, b: P) -> Vec<P> {
        let len2 = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2);
        let steps = (len2.sqrt() / self.bucket).ceil() as usize + 1;
        let mut cells: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let c = self.cell([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((c.0 + dx, c.1 + dy));
                }
            }
        }
        let mut found: Vec<(f64, P)> = Vec::new();
        for c in cells {
            for &i in self.grid.get(&c).into_iter().flatten() {
                let q = self.corners[i];
                if snap_key(q) == snap_key(a) || snap_key(q) == snap_key(b) || dist2_seg(q, a, b) > (SNAP_GRID * 3.0).powi(2) {
                    continue;
                }
                let t = ((q[0] - a[0]) * (b[0] - a[0]) + (q[1] - a[1]) * (b[1] - a[1])) / len2.max(1e-30);
                if t > 0.0 && t < 1.0 {
                    found.push((t, q));
                }
            }
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        found.dedup_by(|x, y| snap_key(x.1) == snap_key(y.1));
        found.into_iter().map(|(_, q)| q).collect()
    }

    /// An outline with the shared points put on its edges, then cleared of the slivers that can
    /// show up only then (a line run out to a point and back past where it started).
    pub(super) fn refine(&self, ring: &[P]) -> Vec<P> {
        let mut full: Vec<P> = Vec::new();
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            full.push(a);
            full.extend(self.on_edge(a, b));
        }
        drop_spikes(full)
    }
}

/// The place of a point on the grid coordinates are kept on.
fn snap_key(p: P) -> (i64, i64) {
    ((p[0] / SNAP_GRID).round() as i64, (p[1] / SNAP_GRID).round() as i64)
}
