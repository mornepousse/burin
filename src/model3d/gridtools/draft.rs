//! Draft added to a model's walls.

use crate::model3d::relief::Grid;

/// The largest draft angle worked out.
pub const DRAFT_MOST: f64 = 65.0;
/// How far past the model's height the draft reaches.
pub const DRAFT_REACH: f64 = 1.01;

/// The model with draft added: walls sloped `angle` degrees from upright.
pub fn draft_grid(grid: &Grid, angle: f64) -> Grid {
    let (lo, hi) = grid.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    if angle <= 0.0 || angle > DRAFT_MOST || hi <= lo {
        return grid.clone();
    }
    let t = angle.to_radians().tan();
    let reach = t * (hi - lo) as f64 * DRAFT_REACH;
    let (nx, ny, cell) = (grid.nx, grid.ny, grid.cell);
    let span = (reach / cell + 0.5) as i32 + 1;
    let mut cone = Vec::new();
    for dy in -span..=span {
        for dx in -span..=span {
            let r = (dx as f64).hypot(dy as f64) * cell;
            if r <= reach {
                cone.push((dx, dy, (r / t) as f32));
            }
        }
    }
    let mut out = grid.clone();
    let threads = crate::base::platform::threads(false);
    let rows_per = ny.div_ceil(threads).max(1);
    crate::base::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let cone = &cone;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    let y = (ci * rows_per + r) as i32;
                    for (x, v) in row.iter_mut().enumerate() {
                        let mut best = f32::MIN;
                        for (dx, dy, drop) in cone {
                            let (px, py) = (x as i32 + dx, y + dy);
                            if px < 0 || py < 0 || px as usize >= nx || py as usize >= ny {
                                continue;
                            }
                            let h = grid.data[py as usize * nx + px as usize];
                            if h > 0.0 {
                                best = best.max(h - drop);
                            }
                        }
                        if best >= lo && best <= hi {
                            *v = best;
                        }
                    }
                }
            });
        }
    });
    out
}
