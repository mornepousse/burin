//! Segments sorted into the squares of a grid laid over them, to find those near a point without
//! measuring them all. What it finds is the same as measuring every one would find.

use super::{dist2_seg, P, ROUNDING};

/// The most squares along a side of the grid, however finely it was asked for.
const MOST_SQUARES: usize = 256;

/// The segments that touch each square of a grid.
pub(super) struct SegGrid {
    x0: f64,
    y0: f64,
    size: f64,
    nx: usize,
    ny: usize,
    /// For each square, row by row, the segments whose box reaches into it.
    squares: Vec<Vec<u32>>,
}

impl SegGrid {
    /// The grid of squares about `size` wide over `segs`.
    pub(super) fn of(segs: &[(P, P)], size: f64) -> SegGrid {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for (a, b) in segs {
            lo = [lo[0].min(a[0]).min(b[0]), lo[1].min(a[1]).min(b[1])];
            hi = [hi[0].max(a[0]).max(b[0]), hi[1].max(a[1]).max(b[1])];
        }
        if segs.is_empty() {
            (lo, hi) = ([0.0; 2], [0.0; 2]);
        }
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let size = size.max(extent / MOST_SQUARES as f64).max(f64::MIN_POSITIVE);
        let nx = (((hi[0] - lo[0]) / size).floor() as usize + 1).min(MOST_SQUARES + 1);
        let ny = (((hi[1] - lo[1]) / size).floor() as usize + 1).min(MOST_SQUARES + 1);
        let mut grid = SegGrid { x0: lo[0], y0: lo[1], size, nx, ny, squares: vec![Vec::new(); nx * ny] };
        for (k, (a, b)) in segs.iter().enumerate() {
            let (i0, i1) = (grid.column(a[0].min(b[0])), grid.column(a[0].max(b[0])));
            let (j0, j1) = (grid.row(a[1].min(b[1])), grid.row(a[1].max(b[1])));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    grid.squares[j * nx + i].push(k as u32);
                }
            }
        }
        grid
    }

    /// The distance from `c` to the nearest segment, as measuring every one would give it.
    pub(super) fn nearest(&self, c: P, segs: &[(P, P)]) -> f64 {
        let (ci, cj) = (self.column(c[0]), self.row(c[1]));
        let mut best = f64::MAX;
        for ring in 0..=self.nx.max(self.ny) {
            for (i, j) in self.ring(ci, cj, ring) {
                for k in &self.squares[j * self.nx + i] {
                    let (a, b) = segs[*k as usize];
                    best = best.min(dist2_seg(c, a, b).sqrt());
                }
            }
            // Squares further out are all more than `ring` squares away: none can hold a nearer one.
            if best + ROUNDING * (1.0 + best) <= ring as f64 * self.size {
                break;
            }
        }
        best
    }

    /// Every segment with a square within `reach` of `c` (and a hair more), each once, in order.
    pub(super) fn within(&self, c: P, reach: f64, seen: &mut [u32], mark: u32) -> Vec<u32> {
        let reach = reach + ROUNDING * (1.0 + reach);
        let (i0, i1) = (self.column(c[0] - reach), self.column(c[0] + reach));
        let (j0, j1) = (self.row(c[1] - reach), self.row(c[1] + reach));
        let mut out = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                for k in &self.squares[j * self.nx + i] {
                    if seen[*k as usize] != mark {
                        seen[*k as usize] = mark;
                        out.push(*k);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.x0) / self.size).floor().max(0.0) as usize).min(self.nx - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.y0) / self.size).floor().max(0.0) as usize).min(self.ny - 1)
    }

    /// The squares `ring` squares away from square `(ci, cj)`, around it, that are on the grid.
    fn ring(&self, ci: usize, cj: usize, ring: usize) -> Vec<(usize, usize)> {
        let (ci, cj, r) = (ci as i64, cj as i64, ring as i64);
        let on = |i: i64, j: i64| i >= 0 && j >= 0 && (i as usize) < self.nx && (j as usize) < self.ny;
        let mut out = Vec::new();
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                if ((i - ci).abs() == r || (j - cj).abs() == r) && on(i, j) {
                    out.push((i as usize, j as usize));
                }
            }
        }
        out
    }
}
