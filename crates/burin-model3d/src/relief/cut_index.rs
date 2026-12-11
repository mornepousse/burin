//! The cutting moves sorted by where they are, to work out the true carved surface at any point.

use super::{Cutter, Sim, NIL32};

/// Job units squared, single precision: a move whose length squared is no more than this goes straight down.
const NIL32_SQUARED: f32 = 1e-10;

/// More moves than this would take too much memory to sort: the grid alone has to do.
const MOST_INDEXED_MOVES: usize = 6_000_000;

/// One cutting move of a tool.
#[derive(Clone, Copy, Debug)]
pub struct CutMove {
    pub(super) a: [f32; 3],
    pub(super) b: [f32; 3],
    pub(super) tool: u16,
}

/// The moves sorted by where they are, to work out the true surface at any point. Unlike a grid it
/// has no size of its own: a wall is exactly where the tool's edge passed, at any zoom.
pub struct CutIndex {
    moves: Vec<CutMove>,
    tools: Vec<Cutter>,
    step: f32,
    nx: usize,
    ny: usize,
    /// For each square of `step`: where its list starts in `lists`.
    starts: Vec<u32>,
    lists: Vec<u32>,
    /// How many moves a look-up goes through, on average.
    pub crowding: f32,
}

impl CutIndex {
    pub fn build(sim: &Sim) -> Option<CutIndex> {
        if sim.moves.is_empty() || sim.moves.len() > MOST_INDEXED_MOVES {
            return None;
        }
        let (w, h) = ((sim.grid.nx - 1) as f32 * sim.grid.cell as f32, (sim.grid.ny - 1) as f32 * sim.grid.cell as f32);
        let smallest = sim.tools.iter().map(|t| t.radius).fold(f32::MAX, f32::min);
        let step = smallest.max((w * h / 2_000_000.0).sqrt()).max(1e-5);
        let (nx, ny) = ((w / step) as usize + 2, (h / step) as usize + 2);
        // Every square of the grid that a move's tool can reach, row by row.
        let squares = |m: &CutMove, at: &mut dyn FnMut(usize)| {
            let reach = sim.tools[m.tool as usize].reach_at(m.a[2].min(m.b[2])) + step * 0.1;
            let (y0, y1) = (m.a[1].min(m.b[1]) - reach, m.a[1].max(m.b[1]) + reach);
            let (row0, row1) = (((y0 / step).floor().max(0.0)) as usize, ((y1 / step).floor().max(0.0) as usize).min(ny - 1));
            for row in row0..=row1 {
                // Only the part of the move that comes near this row.
                let (low, high) = (row as f32 * step - reach, (row + 1) as f32 * step + reach);
                let dy = m.b[1] - m.a[1];
                let (t0, t1) = if dy.abs() < NIL32 {
                    (0.0, 1.0)
                } else {
                    let (p, q) = ((low - m.a[1]) / dy, (high - m.a[1]) / dy);
                    (p.min(q).clamp(0.0, 1.0), p.max(q).clamp(0.0, 1.0))
                };
                let (xa, xb) = (m.a[0] + (m.b[0] - m.a[0]) * t0, m.a[0] + (m.b[0] - m.a[0]) * t1);
                let (x0, x1) = (xa.min(xb) - reach, xa.max(xb) + reach);
                let (col0, col1) = (((x0 / step).floor().max(0.0)) as usize, ((x1 / step).floor().max(0.0) as usize).min(nx - 1));
                for col in col0..=col1 {
                    at(row * nx + col);
                }
            }
        };
        let mut counts = vec![0u32; nx * ny + 1];
        for m in &sim.moves {
            squares(m, &mut |square| counts[square + 1] += 1);
        }
        for i in 1..counts.len() {
            counts[i] += counts[i - 1];
        }
        let mut lists = vec![0u32; *counts.last()? as usize];
        let mut next = counts.clone();
        for (index, m) in sim.moves.iter().enumerate() {
            squares(m, &mut |square| {
                lists[next[square] as usize] = index as u32;
                next[square] += 1;
            });
        }
        // How long a look-up takes: where the moves are very dense, only the walls can afford it.
        let used = counts.windows(2).filter(|w| w[1] > w[0]).count().max(1);
        let crowding = lists.len() as f32 / used as f32;
        Some(CutIndex { moves: sim.moves.clone(), tools: sim.tools.clone(), step, nx, ny, starts: counts, lists, crowding })
    }

    fn nearby(&self, x: f32, y: f32) -> impl Iterator<Item = &CutMove> {
        let (col, row) = (((x / self.step).max(0.0) as usize).min(self.nx - 1), ((y / self.step).max(0.0) as usize).min(self.ny - 1));
        let square = row * self.nx + col;
        self.lists[self.starts[square] as usize..self.starts[square + 1] as usize].iter().map(|i| &self.moves[*i as usize])
    }

    /// How a move's tool stands to a point: what it left there, if within its radius.
    fn reach(&self, m: &CutMove, x: f32, y: f32) -> Reach {
        let tool = &self.tools[m.tool as usize];
        let (dx, dy) = (m.b[0] - m.a[0], m.b[1] - m.a[1]);
        let length2 = dx * dx + dy * dy;
        let (px, py) = (x - m.a[0], y - m.a[1]);
        let along = if length2 > NIL32_SQUARED { (px * dx + py * dy) / length2 } else { 0.0 };
        let t = along.clamp(0.0, 1.0);
        let closest = [m.a[0] + dx * t, m.a[1] + dy * t];
        let distance = (x - closest[0]).hypot(y - closest[1]);
        let height = |t: f32| m.a[2] + (m.b[2] - m.a[2]) * t;
        let radius = tool.radius;
        let z = if length2 <= NIL32_SQUARED {
            // Straight down: it got as low as its lower end.
            m.a[2].min(m.b[2]) + if tool.flat { 0.0 } else { tool.lift(distance) }
        } else if tool.flat && m.a[2] != m.b[2] && distance <= radius {
            // On a slope a flat tool leaves the height of its lowest place over this point.
            let off = (px * dy - py * dx) / length2.sqrt();
            let half = ((radius * radius - off * off).max(0.0) / length2).sqrt();
            height((along - half).clamp(0.0, 1.0)).min(height((along + half).clamp(0.0, 1.0)))
        } else {
            height(t) + if tool.flat { 0.0 } else { tool.lift(distance) }
        };
        Reach { z, distance, closest }
    }

    /// The true surface at a point, and whether it is level there.
    pub fn surface(&self, x: f32, y: f32) -> (f32, bool) {
        let (mut lowest, mut level) = (0f32, true);
        for m in self.nearby(x, y) {
            let tool = &self.tools[m.tool as usize];
            let r = self.reach(m, x, y);
            if r.distance <= tool.radius && r.z < lowest {
                lowest = r.z;
                level = tool.flat;
            }
        }
        (lowest, level)
    }

    /// Which way the wall at this point faces: towards the tool that made it, from the nearest
    /// edge of a tool that went below the height `z`.
    pub fn wall_facing(&self, x: f32, y: f32, z: f32) -> Option<[f32; 2]> {
        let mut best: Option<(f32, [f32; 2])> = None;
        for m in self.nearby(x, y) {
            let tool = &self.tools[m.tool as usize];
            let r = self.reach(m, x, y);
            if r.z >= z || r.distance < NIL32 {
                continue;
            }
            let gap = (r.distance - tool.radius).abs();
            if best.is_none_or(|(g, _)| gap < g) {
                best = Some((gap, [(r.closest[0] - x) / r.distance, (r.closest[1] - y) / r.distance]));
            }
        }
        best.map(|(_, facing)| facing)
    }
}

/// Where a tool reaches at one point.
struct Reach {
    /// The height it leaves there, once it is within its radius.
    z: f32,
    distance: f32,
    closest: [f32; 2],
}
