//! The grid a carving is worked out on: its cells' size, how far in the middle line is, and marks grown over it.

use super::*;

/// The grid's cells no wider than half the stepover: a large V-bit with a fine stepover (31.75
/// mm and 0.41 mm in the person's flat V-Carve test) would otherwise have rings closer than a
/// cell.
pub(super) fn finest_cell(op: &Op) -> f64 {
    (op.tool.dia / 64.0).min(op.tool.dia * op.tool.stepover / 2.0).max(op.tool.dia / 400.0)
}

/// For each grid point between `from` and `limit` from the outline: how far from the outline the
/// middle line is, straight inwards from the outline through that point (the radius of the
/// middle-line edge it belongs to in the Voronoi diagram). The distance grows by as
/// much as one moves inwards until the middle line is reached, where it stops growing. Points
/// outside that band get `limit` or more when deeper in, `from` minus one when nearer the edge.
pub(super) fn middle_reach(field: &Field, from: f64, limit: f64) -> Vec<f32> {
    let (nx, cell) = (field.nx, field.cell);
    let mut out = vec![0f32; field.d.len()];
    for (i, o) in out.iter_mut().enumerate() {
        let v = field.d[i] as f64;
        if v >= limit {
            *o = v as f32;
            continue;
        }
        if v < from - 2.0 * cell {
            *o = (from - 1.0) as f32;
            continue;
        }
        let (x, y) = (field.x0 + (i % nx) as f64 * cell, field.y0 + (i / nx) as f64 * cell);
        let gx = field.sample(x + cell, y) - field.sample(x - cell, y);
        let gy = field.sample(x, y + cell) - field.sample(x, y - cell);
        let len = gx.hypot(gy);
        if len < crate::geom::SAME {
            *o = v as f32;
            continue;
        }
        let (ux, uy) = (gx / len, gy / len);
        let tol = 0.35 * cell;
        let mut t = 0.0;
        let step = cell * 0.5;
        while v + t < limit {
            let next = field.sample(x + ux * (t + step), y + uy * (t + step));
            if next < v + t + step - tol {
                break;
            }
            t += step;
        }
        *o = (v + t) as f32;
    }
    out
}

/// Straight cutting lines across the model, back and forth.
/// Machines the 3D model: raster rows or rings, in levels when roughing.
/// Marks cells within `reach` cells of a marked one (a square around each), row then column.
pub(in crate::cam::toolpath) fn grow_marks(mark: &[bool], nx: usize, ny: usize, reach: usize) -> Vec<bool> {
    let spread = |line: &[bool]| -> Vec<bool> {
        let n = line.len();
        let mut count = vec![0usize; n + 1];
        for i in 0..n {
            count[i + 1] = count[i] + usize::from(line[i]);
        }
        (0..n).map(|i| count[(i + reach + 1).min(n)] > count[i.saturating_sub(reach)]).collect()
    };
    let mut rows = vec![false; nx * ny];
    for y in 0..ny {
        rows[y * nx..(y + 1) * nx].copy_from_slice(&spread(&mark[y * nx..(y + 1) * nx]));
    }
    let mut out = vec![false; nx * ny];
    for x in 0..nx {
        let column: Vec<bool> = (0..ny).map(|y| rows[y * nx + x]).collect();
        for (y, v) in spread(&column).into_iter().enumerate() {
            out[y * nx + x] = v;
        }
    }
    out
}
