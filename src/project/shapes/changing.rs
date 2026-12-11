//! Moving shapes, closing them, and putting several together.

use super::Shapes;
use crate::geometry::geom::{self, BoolOp, Path, P};
use crate::project::{Prim, Vector};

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
