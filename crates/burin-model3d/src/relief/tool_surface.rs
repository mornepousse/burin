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

/// The cells under the tool, row by row: each row of the tool is a run of cells along X, so a run
/// is a first offset and the lift at each cell along it.
struct KernelRow {
    dy: i32,
    dx0: i32,
    lifts: Vec<f32>,
}

/// The kernel as rows. Its cells lie inside a circle, so each row is one run.
fn kernel_rows(kernel: &[(i32, i32, f32)]) -> Vec<KernelRow> {
    let mut rows: Vec<KernelRow> = Vec::new();
    for &(dx, dy, lift) in kernel {
        match rows.last_mut() {
            Some(row) if row.dy == dy && row.dx0 + row.lifts.len() as i32 == dx => row.lifts.push(lift),
            _ => rows.push(KernelRow { dy, dx0: dx, lifts: vec![lift] }),
        }
    }
    rows
}

/// One row of the result: the highest of each surface cell under the tool, less its lift, for
/// every cell of row `y`. Kept a function of its own, called row after row: a browser's engine
/// gives a function its quickest code only from its next call on, never to a call under way.
#[inline(never)]
fn surface_row(surface: &Grid, rows: &[KernelRow], y: usize, out: &mut [f32]) {
    let (nx, ny) = (surface.nx as i32, surface.ny as i32);
    out.fill(f32::MIN);
    for row in rows {
        let py = y as i32 + row.dy;
        if py < 0 || py >= ny {
            continue;
        }
        let src = &surface.data[py as usize * nx as usize..(py as usize + 1) * nx as usize];
        let len = row.lifts.len() as i32;
        for (x, v) in out.iter_mut().enumerate() {
            // The run's cells that fall on the surface, found once instead of cell by cell.
            let first = x as i32 + row.dx0;
            let (from, to) = (first.max(0), (first + len).min(nx));
            if from >= to {
                continue;
            }
            let (cells, lifts) = (&src[from as usize..to as usize], &row.lifts[(from - first) as usize..(to - first) as usize]);
            let mut top = *v;
            // A plain comparison rather than `max`: the same here (a height is never "not a
            // number"), and in a browser `max` is a call at every cell.
            for (h, lift) in cells.iter().zip(lifts) {
                let c = h - lift;
                if c > top {
                    top = c;
                }
            }
            *v = top;
        }
    }
}

/// The lowest height the tool tip may reach over each cell without gouging `surface`.
pub fn tool_surface(surface: &Grid, kind: ToolKind, dia: f64, angle: f64) -> Grid {
    let rows = kernel_rows(&tool_kernel(kind, dia, angle, surface.cell));
    let mut out = surface.clone();
    let nx = surface.nx;
    let threads = burin_base::platform::threads(false);
    let rows_per = surface.ny.div_ceil(threads).max(1);
    burin_base::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let rows = &rows;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    surface_row(surface, rows, ci * rows_per + r, row);
                }
            });
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The way it was first worked out: every cell under the tool, one by one.
    fn cell_by_cell(surface: &Grid, kind: ToolKind, dia: f64, angle: f64) -> Grid {
        let kernel = tool_kernel(kind, dia, angle, surface.cell);
        let mut out = surface.clone();
        let (nx, ny) = (surface.nx, surface.ny);
        for y in 0..ny {
            for x in 0..nx {
                let mut top = f32::MIN;
                for (dx, dy, lift) in &kernel {
                    let (px, py) = (x as i32 + dx, y as i32 + dy);
                    if px >= 0 && py >= 0 && (px as usize) < nx && (py as usize) < ny {
                        top = top.max(surface.data[py as usize * nx + px as usize] - lift);
                    }
                }
                out.data[y * nx + x] = top;
            }
        }
        out
    }

    #[test]
    fn row_by_row_gives_the_very_same_heights_as_cell_by_cell() {
        let mut g = Grid::new(10.0, 7.0, 20_000, 0.0);
        for (i, v) in g.data.iter_mut().enumerate() {
            // Hills, a step and a hole: every kind of slope.
            let (x, y) = ((i % 170) as f32 * 0.06, (i / 170) as f32 * 0.06);
            *v = (x * 1.7).sin() * 0.3 + (y * 0.9).cos() * 0.2 + if x > 5.0 { 0.4 } else { 0.0 }
                - if (x - 2.0).hypot(y - 3.0) < 0.5 { 0.6 } else { 0.0 };
        }
        for (kind, dia, angle) in
            [(ToolKind::BallNose, 0.5, 0.0), (ToolKind::EndMill, 0.3, 0.0), (ToolKind::VBit, 0.6, 90.0), (ToolKind::EndMill, 0.01, 0.0)]
        {
            let (now, before) = (tool_surface(&g, kind, dia, angle), cell_by_cell(&g, kind, dia, angle));
            assert!(now.data.iter().zip(&before.data).all(|(a, b)| a.to_bits() == b.to_bits()), "{kind:?} {dia}");
        }
    }
}
