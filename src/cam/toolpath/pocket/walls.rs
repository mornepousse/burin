//! A pocket's walls, sorted into squares so that the ones near a place are found at once.

use super::*;

/// The walls of a pocket, sorted into squares so that the ones near a place are found at once.
pub(super) struct Walls {
    x0: f64,
    y0: f64,
    /// The side of a square.
    side: f64,
    nx: usize,
    ny: usize,
    /// For each square, every wall that comes within `reach` of some point of it.
    near: Vec<Vec<(P, P)>>,
}

impl Walls {
    /// The closed shapes' sides, each listed in every square it comes within `reach` of.
    pub(super) fn new(shapes: &[Path], field: &Field, reach: f64) -> Self {
        let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
        // Squares about as wide as the reach, and no more than a few hundred each way.
        let side = (reach * 2.0).max(width.max(height) / 400.0).max(crate::geometry::geom::NEAR);
        let (nx, ny) = ((width / side) as usize + 1, (height / side) as usize + 1);
        let mut walls = Self { x0: field.x0, y0: field.y0, side, nx, ny, near: vec![Vec::new(); nx * ny] };
        for (a, b) in shapes.iter().filter(|p| p.closed && p.pts.len() >= 3).flat_map(|p| p.segments()) {
            let (lo, hi) = ([a[0].min(b[0]) - reach, a[1].min(b[1]) - reach], [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach]);
            let (ix0, iy0) = walls.square(lo);
            let (ix1, iy1) = walls.square(hi);
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    walls.near[iy * nx + ix].push((a, b));
                }
            }
        }
        walls
    }

    /// The square a point is in, the nearest one for a point off the grid.
    fn square(&self, p: P) -> (usize, usize) {
        let at = |v: f64, n: usize| ((v / self.side).max(0.0) as usize).min(n - 1);
        (at(p[0] - self.x0, self.nx), at(p[1] - self.y0, self.ny))
    }

    /// Whether the straight way from `p` to `q` stays at least `clear` from every wall. The way
    /// must be no longer than the reach the walls were sorted for, and `clear` no more than it.
    pub(super) fn clear_along(&self, p: P, q: P, clear: f64) -> bool {
        let (ix, iy) = self.square([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]);
        self.near[iy * self.nx + ix].iter().all(|(a, b)| {
            let near = crate::geometry::geom::dist2_seg;
            let apart = near(p, *a, *b).min(near(q, *a, *b)).min(near(*a, p, q)).min(near(*b, p, q));
            apart >= clear * clear && !segments_meet(p, q, *a, *b)
        })
    }
}
