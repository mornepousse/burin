//! The part of a pocket's floor the tool has been over, kept on a grid: what is still uncut, and where the tool fits to cut it.

use super::*;

/// The side, in cells of the distance field, of the blocks whose highest value is kept to rule out
/// at once a place where the tool can't fit.
const BLOCK: usize = 8;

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
    /// The same cells, nearest first; among cells as near, in the order of `disc`.
    nearest_first: Vec<(i64, i64)>,
    covered: Vec<bool>,
    /// The highest value of the distance field in each block of `BLOCK` by `BLOCK` of its cells.
    block_most: Vec<f32>,
    blocks_x: usize,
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
        let (block_most, blocks_x) = block_most(field);
        let mut nearest_first = disc.clone();
        // A stable sort: cells as near keep their order, so the first that fits is the one the
        // nearest of all would be.
        nearest_first.sort_by_key(|(x, y)| x * x + y * y);
        Self { field, cell, nx, ny, reach, disc, nearest_first, covered: vec![false; nx * ny], block_most, blocks_x }
    }

    /// No more than the distance field anywhere within `r` of `p`: a sample is a blend of the four
    /// values round it, so none goes above the highest of them (but for a hair of rounding).
    fn most_within(&self, p: P, r: f64) -> f64 {
        let f = self.field;
        let index = |v: f64, origin: f64, cells: usize| (((v - origin) / f.cell).floor().max(0.0) as usize).min(cells - 1);
        let (x0, x1) = (index(p[0] - r, f.x0, f.nx) / BLOCK, (index(p[0] + r, f.x0, f.nx) + 1).min(f.nx - 1) / BLOCK);
        let (y0, y1) = (index(p[1] - r, f.y0, f.ny) / BLOCK, (index(p[1] + r, f.y0, f.ny) + 1).min(f.ny - 1) / BLOCK);
        let mut most = f32::MIN;
        for by in y0..=y1 {
            for bx in x0..=x1 {
                most = most.max(self.block_most[by * self.blocks_x + bx]);
            }
        }
        most as f64 + (most.abs() as f64) * 1e-5 + 1e-9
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
        // Nowhere near high enough: the search below would find nothing, and is long.
        if self.most_within(p, tool) < centre_at {
            return None;
        }
        let tool_cells = (tool - cell * 0.5) / cell;
        // Nearest first, so the first that fits is the answer: the rest need not be looked at.
        self.nearest_first
            .iter()
            .take_while(|(dx, dy)| (((dx * dx + dy * dy) as f64).sqrt()) <= tool_cells)
            .map(|(dx, dy)| [p[0] + *dx as f64 * cell, p[1] + *dy as f64 * cell])
            .find(|q| self.field.sample(q[0], q[1]) >= centre_at)
    }
}

/// The highest value of the field in each block of `BLOCK` by `BLOCK` cells, row by row, and how
/// many blocks a row has.
fn block_most(field: &Field) -> (Vec<f32>, usize) {
    let (bx, by) = (field.nx.div_ceil(BLOCK), field.ny.div_ceil(BLOCK));
    let mut most = vec![f32::MIN; bx * by];
    for iy in 0..field.ny {
        for ix in 0..field.nx {
            let at = (iy / BLOCK) * bx + ix / BLOCK;
            most[at] = most[at].max(field.d[iy * field.nx + ix]);
        }
    }
    (most, bx)
}
