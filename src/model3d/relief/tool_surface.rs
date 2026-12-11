//! The surface a tool's tip may follow over a grid of heights without gouging it.

use super::cutter::tool_lift;
use super::{Grid, ToolKind};

/// Cells around the tool centre as (dx, dy, lift).
fn tool_kernel(kind: ToolKind, dia: f64, angle: f64, cell: f64) -> Vec<(i32, i32, f32)> {
    let radius = dia / 2.0;
    let reach = (radius / cell).ceil() as i32;
    let mut out = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let r = ((dx * dx + dy * dy) as f64).sqrt() * cell;
            if r <= radius {
                out.push((dx, dy, tool_lift(kind, dia, angle, r) as f32));
            }
        }
    }
    if out.is_empty() {
        out.push((0, 0, 0.0));
    }
    out
}

/// The lowest height the tool tip may reach over each cell without gouging `surface`.
pub(crate) fn tool_surface(surface: &Grid, kind: ToolKind, dia: f64, angle: f64) -> Grid {
    let kernel = tool_kernel(kind, dia, angle, surface.cell);
    let mut out = surface.clone();
    let (nx, ny) = (surface.nx, surface.ny);
    let threads = crate::base::platform::threads(false);
    let rows_per = ny.div_ceil(threads).max(1);
    crate::base::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let kernel = &kernel;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    let y = (ci * rows_per + r) as i32;
                    for (x, v) in row.iter_mut().enumerate() {
                        let mut top = f32::MIN;
                        for (dx, dy, lift) in kernel {
                            let (px, py) = (x as i32 + dx, y + dy);
                            if px >= 0 && py >= 0 && (px as usize) < nx && (py as usize) < ny {
                                top = top.max(surface.data[py as usize * nx + px as usize] - lift);
                            }
                        }
                        *v = top;
                    }
                }
            });
        }
    });
    out
}
