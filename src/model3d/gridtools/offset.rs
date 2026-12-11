//! A grid of heights offset the way a ball would see it.

use crate::model3d::relief::Grid;

/// A height grid offset by `d` the way a ball of that radius would see it: outward (`d > 0`) every place gets the
/// highest `h + sqrt(d² - r²)` of the heights within `d`, and grows by `d` round its edge; inward (`d < 0`) every
/// place with heights gets the lowest `h - sqrt(d² - r²)`, nothing counting as 0, and what goes down to 0 or under
/// becomes nothing.
pub fn offset_grid(grid: &Grid, d: f64) -> Grid {
    let reach = d.abs();
    let (nx, ny, cell) = (grid.nx, grid.ny, grid.cell);
    let span = (reach / cell + 0.5) as i32 + 1;
    let mut ball = Vec::new();
    for dy in -span..=span {
        for dx in -span..=span {
            let r = (dx as f64).hypot(dy as f64) * cell;
            if r <= reach {
                ball.push((dx, dy, (reach * reach - r * r).max(0.0).sqrt() as f32));
            }
        }
    }
    let outward = d > 0.0;
    let mut out = grid.clone();
    let threads = crate::base::platform::threads(false);
    let rows_per = ny.div_ceil(threads).max(1);
    crate::base::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let ball = &ball;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    let y = (ci * rows_per + r) as i32;
                    for (x, v) in row.iter_mut().enumerate() {
                        let here = grid.data[y as usize * nx + x];
                        if !outward && here <= 0.0 {
                            continue;
                        }
                        let mut best = if outward { 0.0f32 } else { f32::MAX };
                        for (dx, dy, lift) in ball {
                            let (px, py) = (x as i32 + dx, y + dy);
                            if px < 0 || py < 0 || px as usize >= nx || py as usize >= ny {
                                continue;
                            }
                            let h = grid.data[py as usize * nx + px as usize];
                            if outward {
                                if h > 0.0 {
                                    best = best.max(h + lift);
                                }
                            } else {
                                best = best.min(h - lift);
                            }
                        }
                        *v = best.max(0.0);
                    }
                }
            });
        }
    });
    out
}
