//! The material surface while carving.

use super::{CutMove, Cutter, Grid, LEVEL, WALL};

/// Job units, single precision: how near the underside of the material a height counts as cut through.
const THROUGH: f32 = 1e-4;

/// How far, in cells, the slope standing for a wall can reach.
const WALL_CELLS: usize = 3;

/// What one move's stamps of the tool on the grid share, worked out once for the move.
struct Stamp {
    /// The grid's spacing, in job units, and the same as the cutter keeps it.
    cell: f64,
    cell32: f32,
    /// The underside of the material: nothing is cut below it.
    floor: f32,
    /// How far from its centre the tool marks the grid, and that squared.
    outer: f64,
    outer2: f32,
    /// The toolpath the cells it lowers are put down to.
    tag: u8,
}

/// The material surface while carving: 0 at the top, negative where cut.
#[derive(Clone, Debug)]
pub struct Sim {
    pub grid: Grid,
    pub thickness: f32,
    /// What each cell is: see `LEVEL`, `WALL` and `SHAPED`. The picture works out the true surface
    /// wherever a cell isn't a plain level, so it stays sharp and without stairs.
    pub walls: Vec<u8>,
    /// Every cutting move so far, from which the walls are worked out exactly when drawn.
    pub moves: Vec<CutMove>,
    pub(super) tools: Vec<Cutter>,
    /// Where the tool last marked the surface, to save marking the same spot again.
    last_mark: Option<[f64; 3]>,
}

impl Sim {
    pub fn new(width: f64, height: f64, thickness: f64, points: usize) -> Sim {
        let grid = Grid::new(width, height, points, 0.0);
        let walls = vec![LEVEL; grid.data.len()];
        Sim { grid, thickness: thickness as f32, walls, moves: Vec::new(), tools: Vec::new(), last_mark: None }
    }

    /// Cuts along a straight move and records which toolpath touched each cell.
    pub fn cut_move(&mut self, cutter: &Cutter, tags: &mut [u8], a: [f64; 3], b: [f64; 3], tag: u8) {
        if a[2] < 0.0 || b[2] < 0.0 {
            self.keep_move(cutter, a, b);
        }
        let cell = self.grid.cell;
        let stamp = Stamp {
            cell,
            floor: -self.thickness,
            outer: cutter.outer() as f64,
            outer2: cutter.outer() * cutter.outer(),
            cell32: cutter.cell,
            tag,
        };
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        // Under a cell at a time: the small scallops between stops are far finer than the grid.
        let steps = ((len / (cell * 0.75)).ceil() as usize).max(1);
        // Long paths are often many tiny moves: spots a fraction of a cell apart add nothing.
        let close = |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]) < cell * 0.4 && (p[2] - q[2]).abs() < cell * 0.05;
        if self.last_mark.is_some_and(|m| close(m, b) && close(m, a)) {
            return;
        }
        let continues = self.last_mark == Some(a);
        self.last_mark = Some(b);
        for i in usize::from(continues)..=steps {
            let t = i as f64 / steps as f64;
            let (x, y, z) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t);
            if z >= 0.0 {
                continue;
            }
            self.stamp_at(cutter, &stamp, tags, [x, y], z as f32);
        }
    }

    /// Keeps a cutting move, with its tool, for the walls to be worked out from exactly.
    fn keep_move(&mut self, cutter: &Cutter, a: [f64; 3], b: [f64; 3]) {
        let tool = match self.tools.iter().rposition(|t| t.made_from == cutter.made_from) {
            Some(i) => i,
            None => {
                self.tools.push(cutter.clone());
                self.tools.len() - 1
            }
        };
        self.moves.push(CutMove { a: a.map(|v| v as f32), b: b.map(|v| v as f32), tool: tool as u16 });
    }

    /// Lowers the cells under the tool standing at `(x, y)` with its tip at `z`.
    fn stamp_at(&mut self, cutter: &Cutter, stamp: &Stamp, tags: &mut [u8], [x, y]: [f64; 2], z: f32) {
        let g = &mut self.grid;
        let (cell, floor, outer) = (stamp.cell, stamp.floor, stamp.outer);
        let lowest = z.max(floor);
        let range = |v: f64, n: usize| {
            let from = ((v - outer) / cell).ceil().max(0.0) as usize;
            let to = ((v + outer) / cell).floor();
            (from, if to < 0.0 { None } else { Some((to as usize).min(n - 1)) })
        };
        let ((x0, x1), (y0, y1)) = (range(x, g.nx), range(y, g.ny));
        let (Some(x1), Some(y1)) = (x1, y1) else { return };
        // Where the tool is, in cells; distances stay small and exact enough for 32 bits.
        let (fx, fy) = ((x / cell) as f32, (y / cell) as f32);
        for iy in y0..=y1 {
            let dy = (iy as f32 - fy) * stamp.cell32;
            for ix in x0..=x1 {
                let at = iy * g.nx + ix;
                // Already as low as this tool can go: the common case, and the quickest.
                if g.data[at] <= lowest {
                    continue;
                }
                let dx = (ix as f32 - fx) * stamp.cell32;
                let r2 = dx * dx + dy * dy;
                if r2 > stamp.outer2 {
                    continue;
                }
                let (wanted, wall) = cutter.height(r2.sqrt(), z);
                let wanted = wanted.max(floor);
                // A wall can pass here without lowering this cell, beside a level almost as deep.
                if wall == WALL && cutter.flat {
                    self.walls[at] = WALL;
                }
                if wanted < g.data[at] {
                    g.data[at] = wanted;
                    self.walls[at] = wall;
                    if let Some(t) = tags.get_mut(at) {
                        *t = stamp.tag;
                    }
                }
            }
        }
    }

    pub fn is_through(&self, ix: usize, iy: usize) -> bool {
        self.grid.data[iy * self.grid.nx + ix] <= -self.thickness + THROUGH
    }

    /// Removes the loose piece at `(x, y)`; refuses when nothing has been cut free.
    pub fn remove_waste(&mut self, x: f64, y: f64) -> bool {
        let g = &self.grid;
        let (nx, ny) = (g.nx, g.ny);
        let (ix, iy) = ((x / g.cell).round() as isize, (y / g.cell).round() as isize);
        if ix < 0 || iy < 0 || ix >= nx as isize || iy >= ny as isize {
            return false;
        }
        let start = iy as usize * nx + ix as usize;
        if self.is_through(ix as usize, iy as usize) {
            return false;
        }
        let mut seen = vec![false; nx * ny];
        seen[start] = true;
        let mut stack = vec![start];
        let mut piece = Vec::new();
        while let Some(i) = stack.pop() {
            piece.push(i);
            let (cx, cy) = (i % nx, i / nx);
            let mut visit = |j: usize, seen: &mut Vec<bool>| {
                if !seen[j] && self.grid.data[j] > -self.thickness + THROUGH {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if cx > 0 {
                visit(i - 1, &mut seen);
            }
            if cx + 1 < nx {
                visit(i + 1, &mut seen);
            }
            if cy > 0 {
                visit(i - nx, &mut seen);
            }
            if cy + 1 < ny {
                visit(i + nx, &mut seen);
            }
        }
        let solid = self.grid.data.iter().filter(|v| **v > -self.thickness + THROUGH).count();
        if piece.len() == solid {
            return false;
        }
        for i in piece {
            self.grid.data[i] = -self.thickness;
            self.walls[i] = LEVEL;
            // The wall this piece stood behind is gone too: left marked, the picture would work out
            // the surface there from the tool's moves and put back slivers of the piece.
            let (cx, cy) = (i % nx, i / nx);
            for y in cy.saturating_sub(WALL_CELLS)..=(cy + WALL_CELLS).min(ny - 1) {
                for x in cx.saturating_sub(WALL_CELLS)..=(cx + WALL_CELLS).min(nx - 1) {
                    let j = y * nx + x;
                    if self.grid.data[j] <= -self.thickness + THROUGH {
                        self.walls[j] = LEVEL;
                    }
                }
            }
        }
        true
    }
}
