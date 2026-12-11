//! The part of a pocket's floor the tool has been over, kept on a grid: what is still uncut, and where the tool fits to cut it.

use super::*;

/// The cells of a pocket's floor the tool has been over, on a grid of their own laid over the
/// pocket's distance field.
pub(super) struct Covered<'a> {
    field: &'a Field,
    cell: f64,
    nx: usize,
    ny: usize,
    /// How far from its middle the tool cuts, with a touch of leeway.
    reach: f64,
    /// The cells the tool may cover, from the one its middle is on.
    disc: Vec<(i64, i64)>,
    covered: Vec<bool>,
}

impl<'a> Covered<'a> {
    /// The grid for a tool of radius `tool`, with nothing covered yet.
    pub(super) fn new(field: &'a Field, tool: f64) -> Self {
        let cell = field.cell.max(tool / 24.0);
        let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
        let (nx, ny) = ((width / cell) as usize + 1, (height / cell) as usize + 1);
        // A touch of leeway, or the very edge of every pass would count as left behind.
        let reach = tool + cell * 0.15;
        let cells = (reach / cell).ceil() as i64 + 1;
        let disc: Vec<(i64, i64)> = (-cells..=cells)
            .flat_map(|y| (-cells..=cells).map(move |x| (x, y)))
            .filter(|(x, y)| ((x * x + y * y) as f64).sqrt() * cell <= reach + cell * 1.5)
            .collect();
        Self { field, cell, nx, ny, reach, disc, covered: vec![false; nx * ny] }
    }

    /// The middle of cell `(ix, iy)`.
    pub(super) fn at(&self, ix: usize, iy: usize) -> P {
        [self.field.x0 + ix as f64 * self.cell, self.field.y0 + iy as f64 * self.cell]
    }

    /// Whether the tool has been over cell `(ix, iy)`.
    pub(super) fn is_covered(&self, ix: usize, iy: usize) -> bool {
        self.covered[iy * self.nx + ix]
    }

    /// Takes as gone whatever a larger tool cleared: all that lies within its radius `big` of a
    /// place its centre reaches, `big_at` or more from the walls.
    pub(super) fn clear_by_larger(&mut self, big: f64, big_at: f64) {
        let (nx, ny, cell) = (self.nx, self.ny, self.cell);
        let reached: Vec<bool> = (0..nx * ny)
            .map(|i| {
                let p = self.at(i % nx, i / nx);
                self.field.sample(p[0], p[1]) >= big_at
            })
            .collect();
        if reached.iter().any(|r| *r) {
            let d = squared_distances(&reached, nx, ny);
            let limit = (big / cell) * (big / cell);
            for (c, dist) in self.covered.iter_mut().zip(&d) {
                *c = *dist <= limit;
            }
        }
    }

    /// Marks what the tool covers with its middle at `p`.
    pub(super) fn stamp(&mut self, p: P) {
        let (nx, ny, cell, reach) = (self.nx, self.ny, self.cell, self.reach);
        // Measured from where the tool really is, not the nearest cell: slivers are smaller than cells.
        let (ox, oy) = ((p[0] - self.field.x0) / cell, (p[1] - self.field.y0) / cell);
        let (fx, fy) = (ox.round() as i64, oy.round() as i64);
        let limit = (reach / cell) * (reach / cell);
        for (dx, dy) in &self.disc {
            let (x, y) = (fx + dx, fy + dy);
            let (ax, ay) = (x as f64 - ox, y as f64 - oy);
            if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny && ax * ax + ay * ay <= limit {
                self.covered[y as usize * nx + x as usize] = true;
            }
        }
    }

    /// Marks what the tool covers along every cutting move, a point every `spacing`.
    pub(super) fn stamp_moves(&mut self, moves: &[Move], spacing: f64) {
        for w in moves.windows(2) {
            if w[1].rapid {
                continue;
            }
            let (a, b) = ([w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]);
            let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / spacing).ceil() as usize).max(1);
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                self.stamp([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
    }

    /// The cells not covered that lie further from the walls than the allowance and a cell, each
    /// with how far, the deepest in the pocket first.
    pub(super) fn uncut(&self, allowance: f64) -> Vec<(usize, usize, f64)> {
        let wall = allowance + self.cell;
        let mut left: Vec<(usize, usize, f64)> = Vec::new();
        for iy in 0..self.ny {
            for ix in 0..self.nx {
                if !self.covered[iy * self.nx + ix] {
                    let p = self.at(ix, iy);
                    let inside = self.field.sample(p[0], p[1]);
                    if inside > wall {
                        left.push((ix, iy, inside));
                    }
                }
            }
        }
        left.sort_by(|a, b| b.2.total_cmp(&a.2));
        left
    }

    /// The nearest place to `p` where the tool fits, its middle `centre_at` from the walls, if any
    /// is close enough for a tool of radius `tool` to reach `p` from it.
    pub(super) fn fit_near(&self, p: P, tool: f64, centre_at: f64) -> Option<P> {
        let cell = self.cell;
        let tool_cells = (tool - cell * 0.5) / cell;
        self.disc
            .iter()
            .filter(|(dx, dy)| (((dx * dx + dy * dy) as f64).sqrt()) <= tool_cells)
            .map(|(dx, dy)| ([p[0] + *dx as f64 * cell, p[1] + *dy as f64 * cell], dx * dx + dy * dy))
            .filter(|(q, _)| self.field.sample(q[0], q[1]) >= centre_at)
            .min_by_key(|(_, far)| *far)
            .map(|(q, _)| q)
    }
}
