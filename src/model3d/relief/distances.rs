//! Which cells of a grid lie inside a shape, and how far each is from its outline.

use crate::geometry::geom::{dist2_seg, Path};

/// What an inside cell's squared distance to the outside starts at, in cells squared: farther than any grid reaches.
const UNREACHED_SQUARED: f64 = 1e18;

/// Which cells of a grid lie inside the shape, using exact row crossings.
pub fn raster_mask(paths: &[Path], nx: usize, ny: usize, cell: f64) -> Vec<bool> {
    let mut mask = vec![false; nx * ny];
    let segs: Vec<_> = paths.iter().filter(|p| p.closed).flat_map(|p| p.segments()).collect();
    for iy in 0..ny {
        let y = iy as f64 * cell;
        let mut xs: Vec<f64> =
            segs.iter().filter(|(a, b)| (a[1] > y) != (b[1] > y)).map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])).collect();
        xs.sort_by(f64::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let from = (pair[0] / cell).ceil().max(0.0) as usize;
            let to = (pair[1] / cell).floor().min(nx as f64 - 1.0);
            if to < 0.0 {
                continue;
            }
            for ix in from..=to as usize {
                mask[iy * nx + ix] = true;
            }
        }
    }
    mask
}

/// Distance from each inside cell to the nearest outside cell, in job units.
pub(super) fn inside_distance(mask: &[bool], nx: usize, ny: usize, cell: f64) -> Vec<f32> {
    let mut d2: Vec<f64> = mask.iter().map(|m| if *m { UNREACHED_SQUARED } else { 0.0 }).collect();
    let mut column = vec![0.0; ny];
    let mut out = vec![0.0; ny.max(nx)];
    for x in 0..nx {
        for y in 0..ny {
            column[y] = d2[y * nx + x];
        }
        parabola_pass(&column, &mut out);
        for y in 0..ny {
            d2[y * nx + x] = out[y];
        }
    }
    let mut row = vec![0.0; nx];
    for y in 0..ny {
        row.copy_from_slice(&d2[y * nx..(y + 1) * nx]);
        parabola_pass(&row, &mut out);
        d2[y * nx..(y + 1) * nx].copy_from_slice(&out[..nx]);
    }
    d2.iter().map(|v| (v.sqrt() * cell) as f32).collect()
}

/// One pass of the lower-envelope-of-parabolas distance transform.
fn parabola_pass(f: &[f64], out: &mut [f64]) {
    let n = f.len();
    let mut v = vec![0usize; n];
    let mut z = vec![0f64; n + 1];
    let mut k = 0;
    z[0] = f64::MIN;
    z[1] = f64::MAX;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                v[0] = q;
                z[1] = f64::MAX;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::MAX;
            }
            break;
        }
    }
    let mut k = 0;
    for (q, o) in out.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k] as f64;
        *o = (q as f64 - p).powi(2) + f[v[k]];
    }
}

/// The exact distance to the outline for cells within `reach` of it; `f32::MAX` for the others.
pub(super) fn edge_distance(paths: &[Path], nx: usize, ny: usize, cell: f64, reach: f64) -> Vec<f32> {
    let mut out = vec![f32::MAX; nx * ny];
    for (a, b) in paths.iter().filter(|p| p.closed).flat_map(|p| p.segments()) {
        let span = |p: f64, q: f64, n: usize| {
            let from = ((p.min(q) - reach) / cell).floor().max(0.0) as usize;
            let to = (((p.max(q) + reach) / cell).ceil().max(0.0) as usize).min(n.saturating_sub(1));
            (from, to)
        };
        let (x0, x1) = span(a[0], b[0], nx);
        let (y0, y1) = span(a[1], b[1], ny);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let d2 = dist2_seg([ix as f64 * cell, iy as f64 * cell], a, b);
                if d2 <= reach * reach {
                    let slot = &mut out[iy * nx + ix];
                    *slot = slot.min(d2.sqrt() as f32);
                }
            }
        }
    }
    out
}

/// Evens out the grid-sized ripples of a distance worked out cell by cell.
pub(super) fn soften(values: &[f32], nx: usize, ny: usize) -> Vec<f32> {
    let mut out = values.to_vec();
    for y in 1..ny.saturating_sub(1) {
        for x in 1..nx.saturating_sub(1) {
            let mut sum = 0.0;
            for row in [y - 1, y, y + 1] {
                sum += values[row * nx + x - 1] + values[row * nx + x] + values[row * nx + x + 1];
            }
            out[y * nx + x] = sum / 9.0;
        }
    }
    out
}
