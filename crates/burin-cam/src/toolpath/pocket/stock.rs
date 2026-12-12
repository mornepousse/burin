//! The material an adaptive pocket has left to clear, and what the cutter may take of it.

use super::grid::deepest_on;
use super::types::Bites;
use super::walls::Walls;
use super::*;

/// How many places to start again from are looked at, the nearest first.
pub(super) const MOST_STARTS: usize = 40;

/// The material an adaptive pocket has left to clear, on a grid of its own over the pocket's
/// distance field.
pub(super) struct Stock<'a> {
    field: &'a Field,
    /// How far from the walls the cutter's middle stays.
    centre_at: f64,
    /// The walls themselves, and how much nearer them than `centre_at` a cut may come.
    walls: Walls,
    slack: f64,
    pub(super) cell: f64,
    nx: usize,
    ny: usize,
    /// The cells the cutter covers, from the one its middle is on.
    pub(super) disc: Vec<(i64, i64)>,
    material: Vec<bool>,
    /// How many cells of material are left.
    pub(super) left: usize,
}

impl<'a> Stock<'a> {
    /// The material at the start: whatever a centre the cutter may reach can touch. None when
    /// the cutter can go nowhere.
    pub(super) fn new(field: &'a Field, walls: (&[Path], f64), tool: f64, centre_at: f64) -> Option<Self> {
        let (cell, nx, ny) = Self::grid(field, tool);
        // The longest straight way checked against the walls is a step, or a cell of either grid.
        let reach = centre_at + (tool / 4.0).max(cell) + field.cell;
        let (walls, slack) = (Walls::new(walls.0, field, reach), walls.1);
        let mut stock = Self { field, centre_at, walls, slack, cell, nx, ny, disc: Vec::new(), material: Vec::new(), left: 0 };
        // Material: whatever a centre the cutter may reach can touch.
        let reach: Vec<bool> = (0..nx * ny).map(|i| stock.allowed(stock.at(i % nx, i / nx))).collect();
        if !reach.iter().any(|r| *r) {
            return None;
        }
        let near = squared_distances(&reach, nx, ny);
        let r_cells = tool / cell;
        stock.material = near.iter().map(|d| *d <= r_cells * r_cells).collect();
        stock.left = stock.material.iter().filter(|m| **m).count();
        stock.disc = {
            let c = r_cells.ceil() as i64;
            (-c..=c).flat_map(|y| (-c..=c).map(move |x| (x, y))).filter(|(x, y)| ((x * x + y * y) as f64) <= r_cells * r_cells).collect()
        };
        Some(stock)
    }

    /// The grid the material is kept on: the size of its cells and how many there are each way.
    pub(super) fn grid(field: &Field, tool: f64) -> (f64, usize, usize) {
        let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
        let mut cell = field.cell.max(tool / 6.0);
        while (width / cell) * (height / cell) > 3.0e6 {
            cell *= 1.25;
        }
        (cell, (width / cell) as usize + 1, (height / cell) as usize + 1)
    }

    fn at(&self, ix: usize, iy: usize) -> P {
        [self.field.x0 + ix as f64 * self.cell, self.field.y0 + iy as f64 * self.cell]
    }

    /// Whether the cutter's middle may be there.
    fn allowed(&self, p: P) -> bool {
        self.allowed_along(p, p)
    }

    /// Whether the cutter's middle may go straight from `p`, where it may be, to `q`, no further
    /// than a step or a cell away. The grid of distances says so for `q`; it is off by less than
    /// one of its cells, so where it finds the whole way further than that from the walls it is
    /// believed, and nearer the walls the way is measured against the walls themselves.
    fn allowed_along(&self, p: P, q: P) -> bool {
        let room = self.field.sample(q[0], q[1]);
        let far = self.centre_at + (q[0] - p[0]).hypot(q[1] - p[1]) + self.field.cell;
        room >= self.centre_at && (room >= far || self.walls.clear_along(p, q, (self.centre_at - self.slack).max(0.0)))
    }

    fn index(&self, p: P) -> (i64, i64) {
        let (fx, fy) = (((p[0] - self.field.x0) / self.cell).round() as i64, ((p[1] - self.field.y0) / self.cell).round() as i64);
        (fx, fy)
    }

    /// Whether cell `(x, y)` is on the grid and still has material.
    fn has_material(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.nx && (y as usize) < self.ny && self.material[y as usize * self.nx + x as usize]
    }

    /// How many cells of material the cutter would take with its middle there.
    fn bite(&self, p: P) -> usize {
        let (fx, fy) = self.index(p);
        self.disc.iter().filter(|(dx, dy)| self.has_material(fx + dx, fy + dy)).count()
    }

    /// Takes away what the cutter covers with its middle there.
    pub(super) fn clear(&mut self, p: P) {
        let (fx, fy) = self.index(p);
        let (nx, ny) = (self.nx, self.ny);
        for (dx, dy) in &self.disc {
            let (x, y) = (fx + dx, fy + dy);
            if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny && self.material[y as usize * nx + x as usize] {
                self.material[y as usize * nx + x as usize] = false;
                self.left -= 1;
            }
        }
    }

    /// Takes away what the cutter covers on the straight way from `p` to `q`, in `n` steps from
    /// the step `first`.
    pub(super) fn clear_between(&mut self, p: P, q: P, first: usize, n: usize) {
        for k in first..=n {
            let t = k as f64 / n as f64;
            self.clear([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }

    /// Takes away what the cutter covers going round a circle.
    pub(super) fn clear_circle(&mut self, centre: P, radius: f64) {
        let n = ((std::f64::consts::TAU * radius / self.cell).ceil() as usize).max(8);
        for k in 0..n {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            self.clear([centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]);
        }
    }

    /// Where the pocket is deepest, among the grid's points.
    pub(super) fn deepest(&self) -> P {
        deepest_on(self.field, self.cell, self.nx, self.ny)
    }

    /// The next step from `p`: turning from the cleared side towards the material until the
    /// bite reaches the load. Its direction, where it ends and what it bites.
    pub(super) fn next_step(&self, p: P, heading: f64, bites: &Bites, at_start: bool) -> Option<(f64, P, usize)> {
        let (step, target, floor, side) = (bites.step, bites.target, bites.floor, bites.side);
        let mut chosen: Option<(f64, P, usize)> = None;
        let mut fallback: Option<(f64, P, usize)> = None;
        for k in 0..=48 {
            let a = heading - side * 2.4 + side * 4.8 * k as f64 / 48.0;
            let q = [p[0] + step * a.cos(), p[1] + step * a.sin()];
            if !self.allowed_along(p, q) {
                continue;
            }
            let b = self.bite(q);
            if (b as f64) <= target {
                if b >= floor {
                    chosen = Some((a, q, b));
                }
            } else {
                if fallback.is_none() {
                    fallback = Some((a, q, b));
                }
                break;
            }
        }
        if chosen.is_none() {
            // Hemmed in (all bites too big) only right at the start: take the smallest bite.
            if at_start {
                chosen = fallback;
            }
        }
        chosen
    }

    /// Places where material starts, nearest to `p` first, each with how far it is: the nearest
    /// `MOST_STARTS` at most, as no more are looked at.
    pub(super) fn starts_from(&self, p: P, bites: &Bites) -> Vec<(f64, P)> {
        let mut free: Vec<(f64, P)> = Vec::new();
        for iy in (0..self.ny).step_by(2) {
            for ix in (0..self.nx).step_by(2) {
                let q = self.at(ix, iy);
                if self.allowed(q) && !self.material[iy * self.nx + ix] {
                    free.push(((q[0] - p[0]).hypot(q[1] - p[1]), q));
                }
            }
        }
        // Nearest first, then the bite counted only until enough are found: counting it is what
        // takes the time. A stable sort, so places as near keep the order they were found in.
        free.sort_by(|a, b| a.0.total_cmp(&b.0));
        free.into_iter()
            .filter(|(_, q)| {
                let b = self.bite(*q);
                b >= bites.floor && (b as f64) <= bites.target * 2.0
            })
            .take(MOST_STARTS)
            .collect()
    }

    /// Whether the cutter can go straight from `p` to `q` at depth, taking no more than `target`
    /// anywhere on the way.
    pub(super) fn way_clear(&self, p: P, q: P, target: f64) -> bool {
        let d = (q[0] - p[0]).hypot(q[1] - p[1]);
        let n = ((d / self.cell).ceil() as usize).max(1);
        let at = |k: usize| {
            let t = k as f64 / n as f64;
            [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
        };
        (0..=n).all(|k| self.allowed_along(at(k.saturating_sub(1)), at(k)) && (self.bite(at(k)) as f64) <= target)
    }

    /// The direction from `q` towards the material the cutter covers there.
    pub(super) fn towards_material(&self, q: P) -> f64 {
        let (fx, fy) = self.index(q);
        let (mut sx, mut sy) = (0.0, 0.0);
        for (dx, dy) in &self.disc {
            if self.has_material(fx + dx, fy + dy) {
                sx += *dx as f64;
                sy += *dy as f64;
            }
        }
        sy.atan2(sx)
    }
}
