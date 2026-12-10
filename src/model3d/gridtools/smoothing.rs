//! A grid of heights softened.

use crate::model3d::relief::Grid;

/// How far the softening reaches, in model cells. **Estimated.**
const SMOOTH_REACH: usize = 3;

/// Softens a height grid: each cell mixed with the average round it, by `blend` from 0 to 1.
pub fn smoothed(grid: &Grid, blend: f64, keep_empty: bool) -> Grid {
    let (nx, ny, r) = (grid.nx, grid.ny, SMOOTH_REACH as isize);
    let mut out = grid.clone();
    let blend = blend.clamp(0.0, 1.0) as f32;
    for iy in 0..ny {
        for ix in 0..nx {
            let here = grid.data[iy * nx + ix];
            if keep_empty && here <= 0.0 {
                continue;
            }
            let (mut sum, mut n) = (0.0f32, 0.0f32);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (ix as isize + dx, iy as isize + dy);
                    if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny {
                        sum += grid.data[y as usize * nx + x as usize];
                        n += 1.0;
                    }
                }
            }
            out.data[iy * nx + ix] = here * (1.0 - blend) + sum / n * blend;
        }
    }
    out
}
