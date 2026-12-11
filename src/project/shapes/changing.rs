//! Moving shapes, closing them, and putting several together.

use super::Shapes;
use crate::geometry::geom::{self, BoolOp, Path, P};
use crate::project::{spun, Prim, Vector};

impl Shapes {
    /// Moves these shapes.
    pub fn translate(&mut self, ids: &[u64], dx: f64, dy: f64) {
        for v in self.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.shift(dx, dy);
        }
    }

    /// Turns, mirrors, stretches or moves these shapes: each stays what it was drawn as.
    pub fn place(&mut self, ids: &[u64], f: impl Fn(P) -> P) {
        for v in self.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.place(&f);
        }
    }

    /// Puts shapes back as they were, then turns them about `centre`.
    pub fn turn_from(&mut self, orig: &[Vector], centre: P, degrees: f64) {
        let (s, k) = degrees.to_radians().sin_cos();
        self.place_from(orig, &|p| {
            let (x, y) = (p[0] - centre[0], p[1] - centre[1]);
            [centre[0] + x * k - y * s, centre[1] + x * s + y * k]
        });
    }

    /// Stretches shapes from how they were, each way of a box turned by `angle`; `anchor` is as if
    /// the box stood straight.
    pub fn stretch_from(&mut self, orig: &[Vector], anchor: P, by: [f64; 2], angle: f64) {
        let stretched = |p: P| {
            let q = spun(p, -angle);
            spun([anchor[0] + (q[0] - anchor[0]) * by[0], anchor[1] + (q[1] - anchor[1]) * by[1]], angle)
        };
        self.place_from(orig, &stretched);
    }

    /// Puts shapes back as they were, then turns or stretches them by `f`.
    fn place_from(&mut self, orig: &[Vector], f: &impl Fn(P) -> P) {
        for before in orig {
            if let Some(v) = self.iter_mut().find(|v| v.id == before.id) {
                *v = before.clone();
                v.place(f);
            }
        }
    }

    /// Closes the open lines of these shapes.
    pub fn close(&mut self, ids: &[u64]) {
        for v in self.iter_mut().filter(|v| ids.contains(&v.id)) {
            // Only what was open changes.
            let open: Vec<&mut Path> = v.paths.iter_mut().filter(|p| !p.closed && p.pts.len() >= 3).collect();
            if !open.is_empty() {
                open.into_iter().for_each(|p| p.closed = true);
                v.prim = Prim::Free;
            }
        }
    }
}

/// These shapes welded, or the first less the others, or what they share.
pub fn combined(items: &[Vector], op: BoolOp) -> Vec<Path> {
    let mut result = items[0].solid_outline();
    for v in &items[1..] {
        result = geom::boolean(&result, &v.solid_outline(), op);
    }
    result
}
