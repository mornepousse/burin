//! A rail: a line that cross sections are carried along.

use crate::geometry::geom::{Path, P};

/// A rail's points, closed rails ending where they began, and the distance along it to each.
pub struct Rail {
    pub(super) pts: Vec<P>,
    pub(super) along: Vec<f64>,
    pub(super) closed: bool,
}

impl Rail {
    pub fn new(path: &Path) -> Rail {
        let mut pts = path.pts.clone();
        if path.closed && pts.first() != pts.last() {
            if let Some(&first) = pts.first() {
                pts.push(first);
            }
        }
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        Rail { pts, along, closed: path.closed }
    }

    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The point a share `t` of the way along.
    pub(super) fn at(&self, t: f64) -> P {
        let d = t.clamp(0.0, 1.0) * self.length();
        let i = self.along.partition_point(|a| *a < d).clamp(1, self.pts.len().max(2) - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let span = self.along[i] - self.along[i - 1];
        let k = if span > 0.0 { (d - self.along[i - 1]) / span } else { 0.0 };
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
    }

    /// The way the rail runs from its point `k` to the next, as a length of 1.
    pub(super) fn heading(&self, k: usize) -> P {
        let (a, b) = (self.pts[k], self.pts[k + 1]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geometry::geom::NIL);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    }
}
