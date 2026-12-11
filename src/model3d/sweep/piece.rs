//! A component used as the cross section carried along a rail.

use super::ExtrudeForm;
use crate::model3d::relief::Grid;

/// A component used as the cross section: its heights, and the box they stand in. Its length runs
/// along the rail and its width across it.
#[derive(Clone, Debug)]
pub struct Piece {
    grid: Grid,
    x0: f64,
    y0: f64,
    pub length: f64,
    pub(super) width: f64,
}

impl Piece {
    /// The box of the cells a component raises, or nothing when it raises none.
    pub fn from_grid(grid: Grid) -> Option<Piece> {
        let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                if grid.data[iy * grid.nx + ix] > 0.0 {
                    lo = [lo[0].min(ix), lo[1].min(iy)];
                    hi = [hi[0].max(ix), hi[1].max(iy)];
                }
            }
        }
        if lo[0] == usize::MAX || hi[0] <= lo[0] || hi[1] <= lo[1] {
            return None;
        }
        let c = grid.cell;
        Some(Piece {
            x0: lo[0] as f64 * c,
            y0: lo[1] as f64 * c,
            length: (hi[0] - lo[0]) as f64 * c,
            width: (hi[1] - lo[1]) as f64 * c,
            grid,
        })
    }

    /// The height at a distance along the rail (of `total`) and an offset across it.
    pub(super) fn height_at(&self, at: f64, off: f64, total: f64, form: &ExtrudeForm) -> f64 {
        let v = off + self.width / 2.0;
        if !(0.0..=self.width).contains(&v) {
            return 0.0;
        }
        let l = self.length;
        let sample = |u: f64, mirrored: bool| {
            if !(0.0..=l).contains(&u) {
                return 0.0;
            }
            let u = if mirrored { l - u } else { u };
            self.grid.sample(self.x0 + u, self.y0 + v) as f64
        };
        if !form.tile {
            // One copy stretched over the whole rail.
            return sample(at / total.max(crate::geometry::geom::NIL) * l, false);
        }
        let step = (l - form.overlap).max(l * 0.05);
        // Exactly: stretch the copies so a whole number of them fills the rail.
        let (step, k) = if form.tile_exactly {
            let n = (total / step).round().max(1.0);
            (total / n, total / n / step)
        } else {
            (step, 1.0)
        };
        let i = (at / step).floor();
        let mut h = 0.0f64;
        for j in [i - 1.0, i] {
            if j < 0.0 {
                continue;
            }
            let u = (at - j * step) / k;
            h = h.max(sample(u, form.tile_mirror && (j as i64) % 2 == 1));
        }
        h
    }
}
