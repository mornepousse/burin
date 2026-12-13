//! The distance field: a grid of how far each place is from a shape's outline, and its level lines.

use super::seg_grid::SegGrid;
use super::{bbox, dist2_seg, simplify_loop, Path, NEAR, P, ROUNDING};
use std::collections::HashMap;

/// The side, in cells, of the square blocks a distance field is worked out by.
const FIELD_BLOCK: usize = 8;
/// From this many segments the nearest are looked up in a grid of them; with fewer, measuring
/// them all is quicker.
const GRID_FROM: usize = 4096;

/// A regular grid of signed distances: positive inside the shape, negative outside.
#[derive(Clone, Debug)]
pub struct Field {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    pub d: Vec<f32>,
}

impl Field {
    /// Exact signed distance to the closed paths, with `margin` of room around them.
    pub fn build(paths: &[Path], margin: f64, max_cells: usize) -> Option<Field> {
        Self::build_to(paths, margin, max_cells, 0.0)
    }

    /// The grid holds about `max_cells` squared cells whatever its shape, so a long thin slot is
    /// seen as finely as a square of the same area; none is smaller than `finest`.
    pub fn build_to(paths: &[Path], margin: f64, max_cells: usize, finest: f64) -> Option<Field> {
        let closed: Vec<&Path> = paths.iter().filter(|p| p.closed && p.pts.len() >= 3).collect();
        let (lo, hi) = bbox(closed.iter().copied())?;
        let (wide, tall) = (hi[0] - lo[0] + 2.0 * margin, hi[1] - lo[1] + 2.0 * margin);
        let coarsest = wide.max(tall) / 12_000.0;
        let cell = ((wide.max(NEAR) * tall.max(NEAR)).sqrt() / max_cells as f64).max(finest).max(coarsest).max(NEAR);
        let x0 = lo[0] - margin - cell * 2.0;
        let y0 = lo[1] - margin - cell * 2.0;
        let nx = ((hi[0] - lo[0] + 2.0 * margin) / cell).ceil() as usize + 5;
        let ny = ((hi[1] - lo[1] + 2.0 * margin) / cell).ceil() as usize + 5;
        let segs: Vec<(P, P)> = closed.iter().flat_map(|p| p.segments()).collect();
        let grid = (segs.len() >= GRID_FROM).then(|| SegGrid::of(&segs, 2.0 * FIELD_BLOCK as f64 * cell));
        let mut d = vec![0f32; nx * ny];
        // One core is left for the window, so it stays alive on a modest computer. Each worker
        // takes whole blocks of rows.
        let threads = burin_base::platform::threads(true);
        let rows_per = ny.div_ceil(FIELD_BLOCK).div_ceil(threads).max(1) * FIELD_BLOCK;
        burin_base::platform::scope(|s| {
            for (ci, chunk) in d.chunks_mut(nx * rows_per).enumerate() {
                let (segs, grid) = (&segs, grid.as_ref());
                s.spawn(move || {
                    let mut near: Vec<Vec<u32>> = Vec::new();
                    for (r, row) in chunk.chunks_mut(nx).enumerate() {
                        let iy = ci * rows_per + r;
                        let y = y0 + iy as f64 * cell;
                        // The segments that can be nearest somewhere in each block of this band
                        // of rows, worked out from the block's middle once for the whole band.
                        if iy.is_multiple_of(FIELD_BLOCK) {
                            near = nearest_candidates(segs, grid, (x0, y0, cell), nx, iy);
                        }
                        fill_row(row, y, x0, cell, segs, &near);
                    }
                });
            }
        });
        Some(Field { x0, y0, cell, nx, ny, d })
    }

    pub(super) fn at(&self, ix: usize, iy: usize) -> f32 {
        self.d[iy * self.nx + ix]
    }

    /// Interpolated value at a point; far negative outside the grid.
    pub fn sample(&self, x: f64, y: f64) -> f64 {
        let (fx, fy) = ((x - self.x0) / self.cell, (y - self.y0) / self.cell);
        if fx < 0.0 || fy < 0.0 || fx >= (self.nx - 1) as f64 || fy >= (self.ny - 1) as f64 {
            return -1e9;
        }
        let (ix, iy) = (fx as usize, fy as usize);
        let (tx, ty) = ((fx - ix as f64) as f32, (fy - iy as f64) as f32);
        let a = self.at(ix, iy) * (1.0 - tx) + self.at(ix + 1, iy) * tx;
        let b = self.at(ix, iy + 1) * (1.0 - tx) + self.at(ix + 1, iy + 1) * tx;
        (a * (1.0 - ty) + b * ty) as f64
    }

    /// Closed loops where the field equals `level` (marching squares).
    pub fn contours(&self, level: f64) -> Vec<Vec<P>> {
        let level = level as f32;
        let next = self.level_segments(level);
        self.traced_loops(next, level)
    }

    /// The pieces of the level line, one or two in each cell it crosses: from one edge of the cell
    /// to another. An edge id: 2*(node index) for the horizontal edge from that node, +1 for the vertical.
    fn level_segments(&self, level: f32) -> HashMap<usize, usize> {
        let h = |ix: usize, iy: usize| 2 * (iy * self.nx + ix);
        let v = |ix: usize, iy: usize| 2 * (iy * self.nx + ix) + 1;
        let mut next: HashMap<usize, usize> = HashMap::new();
        for iy in 0..self.ny - 1 {
            for ix in 0..self.nx - 1 {
                let (a, b, c, d) = (
                    self.at(ix, iy) >= level,
                    self.at(ix + 1, iy) >= level,
                    self.at(ix + 1, iy + 1) >= level,
                    self.at(ix, iy + 1) >= level,
                );
                let (bottom, right, top, left) = (h(ix, iy), v(ix + 1, iy), h(ix, iy + 1), v(ix, iy));
                let case = a as u8 | (b as u8) << 1 | (c as u8) << 2 | (d as u8) << 3;
                // Each segment keeps the higher values on its right.
                let mut seg = |from: usize, to: usize| {
                    next.insert(from, to);
                };
                match case {
                    1 => seg(left, bottom),
                    2 => seg(bottom, right),
                    3 => seg(left, right),
                    4 => seg(right, top),
                    6 => seg(bottom, top),
                    7 => seg(left, top),
                    8 => seg(top, left),
                    9 => seg(top, bottom),
                    11 => seg(top, right),
                    12 => seg(right, left),
                    13 => seg(right, bottom),
                    14 => seg(bottom, left),
                    5 | 10 => {
                        let centre = (self.at(ix, iy) + self.at(ix + 1, iy) + self.at(ix + 1, iy + 1) + self.at(ix, iy + 1)) / 4.0 >= level;
                        for (from, to) in saddle_segments(case, centre, [bottom, right, top, left]) {
                            seg(from, to);
                        }
                    }
                    _ => {}
                }
            }
        }
        next
    }

    /// Where the level line crosses an edge of the grid.
    fn edge_point(&self, edge: usize, level: f32) -> P {
        let node = edge / 2;
        let (ix, iy) = (node % self.nx, node / self.nx);
        let a = self.at(ix, iy);
        let (b, dx, dy) = if edge.is_multiple_of(2) { (self.at(ix + 1, iy), 1.0, 0.0) } else { (self.at(ix, iy + 1), 0.0, 1.0) };
        let t = ((level - a) / (b - a)).clamp(0.0, 1.0) as f64;
        [self.x0 + (ix as f64 + dx * t) * self.cell, self.y0 + (iy as f64 + dy * t) * self.cell]
    }

    /// The pieces of the level line followed from edge to edge into closed loops.
    fn traced_loops(&self, mut next: HashMap<usize, usize>, level: f32) -> Vec<Vec<P>> {
        let mut loops = Vec::new();
        let mut starts: Vec<usize> = next.keys().copied().collect();
        starts.sort_unstable();
        for start in starts {
            if !next.contains_key(&start) {
                continue;
            }
            let mut pts = Vec::new();
            let mut at = start;
            let mut closed = false;
            while let Some(to) = next.remove(&at) {
                pts.push(self.edge_point(at, level));
                at = to;
                if at == start {
                    closed = true;
                    break;
                }
            }
            if closed && pts.len() >= 3 {
                loops.push(simplify_loop(&pts, self.cell * 0.02));
            }
        }
        loops
    }
}

/// One row of a distance field, at height `y`: each cell's distance to the nearest of the segments
/// `near` gives for its block, positive inside the shape.
fn fill_row(row: &mut [f32], y: f64, x0: f64, cell: f64, segs: &[(P, P)], near: &[Vec<u32>]) {
    // Even-odd crossings of this row, for a fast inside test.
    let mut xs: Vec<f64> =
        segs.iter().filter(|(a, b)| (a[1] > y) != (b[1] > y)).map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])).collect();
    xs.sort_by(f64::total_cmp);
    let mut crossed = 0;
    for (i, v) in row.iter_mut().enumerate() {
        let x = x0 + i as f64 * cell;
        while crossed < xs.len() && xs[crossed] <= x {
            crossed += 1;
        }
        let best = near[i / FIELD_BLOCK]
            .iter()
            .map(|k| {
                let (a, b) = segs[*k as usize];
                dist2_seg([x, y], a, b)
            })
            .fold(f64::MAX, f64::min)
            .sqrt();
        *v = if crossed % 2 == 1 { best as f32 } else { -(best as f32) };
    }
}

/// The two pieces of the level line in a cell whose opposite corners are above it (cases 5 and
/// 10): which way they pair up depends on whether the cell's middle is above the level too.
fn saddle_segments(case: u8, centre: bool, [bottom, right, top, left]: [usize; 4]) -> [(usize, usize); 2] {
    match (case, centre) {
        (5, true) => [(left, top), (right, bottom)],
        (5, false) => [(left, bottom), (right, top)],
        (_, true) => [(bottom, right), (top, left)],
        (_, false) => [(bottom, left), (top, right)],
    }
}

/// For each block of `FIELD_BLOCK` by `FIELD_BLOCK` cells in the band of rows starting at `iy`, the segments
/// that can be the nearest one to some point of it. A point lies within half the block's diagonal
/// `h` of its middle, so its nearest segment is no further from the middle than the middle's
/// nearest plus `2h`: every other segment is left out, and the distances found are exactly the
/// ones measuring against every segment would give.
/// With `grid`, the segments are looked up near each block's middle only: the same ones as
/// measuring every segment keeps, in the same order.
fn nearest_candidates(segs: &[(P, P)], grid: Option<&SegGrid>, (x0, y0, cell): (f64, f64, f64), nx: usize, iy: usize) -> Vec<Vec<u32>> {
    let half = FIELD_BLOCK as f64 * cell * std::f64::consts::FRAC_1_SQRT_2;
    let cy = y0 + (iy as f64 + (FIELD_BLOCK - 1) as f64 / 2.0) * cell;
    let mut out = Vec::with_capacity(nx.div_ceil(FIELD_BLOCK));
    let mut far: Vec<f64> = vec![0.0; segs.len()];
    let mut seen: Vec<u32> = vec![0; segs.len()];
    for bx in 0..nx.div_ceil(FIELD_BLOCK) {
        let c = [x0 + ((bx * FIELD_BLOCK) as f64 + (FIELD_BLOCK - 1) as f64 / 2.0) * cell, cy];
        let Some(grid) = grid else {
            let mut nearest = f64::MAX;
            for (k, (a, b)) in segs.iter().enumerate() {
                far[k] = dist2_seg(c, *a, *b).sqrt();
                nearest = nearest.min(far[k]);
            }
            // A hair more, so rounding can never leave the nearest out.
            let reach = nearest + 2.0 * half + ROUNDING * (1.0 + nearest);
            out.push((0..segs.len() as u32).filter(|k| far[*k as usize] <= reach).collect());
            continue;
        };
        let nearest = grid.nearest(c, segs);
        let reach = nearest + 2.0 * half + ROUNDING * (1.0 + nearest);
        let near = grid.within(c, reach, &mut seen, bx as u32 + 1).into_iter().filter(|k| {
            let (a, b) = segs[*k as usize];
            dist2_seg(c, a, b).sqrt() <= reach
        });
        out.push(near.collect());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_keeps_the_very_segments_measuring_them_all_keeps() {
        // Small rings scattered at random: thousands of segments, some far from every block.
        let mut seed = 11u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut segs = Vec::new();
        for _ in 0..400 {
            let (cx, cy, r) = (next() * 300.0, next() * 200.0, 0.5 + next() * 4.0);
            let pts: Vec<P> = (0..12)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / 12.0;
                    [cx + r * a.cos(), cy + r * a.sin()]
                })
                .collect();
            segs.extend((0..12).map(|i| (pts[i], pts[(i + 1) % 12])));
        }
        assert!(segs.len() >= GRID_FROM);
        let cell = 0.4;
        let grid = SegGrid::of(&segs, 2.0 * FIELD_BLOCK as f64 * cell);
        let (x0, y0, nx) = (-20.0, -20.0, 850);
        for iy in (0..600).step_by(FIELD_BLOCK * 7) {
            let all = nearest_candidates(&segs, None, (x0, y0, cell), nx, iy);
            let by_grid = nearest_candidates(&segs, Some(&grid), (x0, y0, cell), nx, iy);
            assert_eq!(all, by_grid, "row {iy}");
        }
    }
}
