//! Grids laid over a pocket: distances to marked cells, and its deepest point.

use super::*;

/// A squared distance, in cells, greater than any grid holds: what a cell has before a marked cell is found for it.
const BEYOND_ANY_GRID: f64 = 1e20;

/// Squared distances to the nearest marked cell, in cells (an exact Euclidean distance transform,
/// one pass along rows then one along columns).
pub(in crate::cam::toolpath) fn squared_distances(marked: &[bool], nx: usize, ny: usize) -> Vec<f64> {
    let mut d: Vec<f64> = marked.iter().map(|m| if *m { 0.0 } else { BEYOND_ANY_GRID }).collect();
    let mut buf = vec![0.0; nx.max(ny)];
    for y in 0..ny {
        let row = d[y * nx..(y + 1) * nx].to_vec();
        line(&row, &mut buf[..nx]);
        d[y * nx..(y + 1) * nx].copy_from_slice(&buf[..nx]);
    }
    let mut col = vec![0.0; ny];
    for x in 0..nx {
        for y in 0..ny {
            col[y] = d[y * nx + x];
        }
        line(&col, &mut buf[..ny]);
        for y in 0..ny {
            d[y * nx + x] = buf[y];
        }
    }
    d
}

// The lower envelope of parabolas along one line.
fn line(f: &[f64], out: &mut [f64]) {
    let n = f.len();
    let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
    let mut k = 0usize;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                v[0] = q;
                z[1] = f64::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
            break;
        }
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - v[k] as f64;
        *o = d * d + f[v[k]];
    }
}

/// Where the pocket is deepest, among the points of a grid of `nx` by `ny` cells of size `cell`
/// laid over the field from its corner.
pub(super) fn deepest_on(field: &Field, cell: f64, nx: usize, ny: usize) -> P {
    let (mut best, mut start) = (f64::MIN, [0.0, 0.0]);
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [field.x0 + ix as f64 * cell, field.y0 + iy as f64 * cell];
            let f = field.sample(p[0], p[1]);
            if f > best {
                best = f;
                start = p;
            }
        }
    }
    start
}
