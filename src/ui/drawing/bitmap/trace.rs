//! The outlines of one colour of a sorted picture.

use super::sorted::Sorted;
use crate::geom::{signed_area, Field, Path, P};

/// Where to put the traced loops, and how closely to follow the picture.
#[derive(Clone, Copy, Debug)]
pub(super) struct TraceFit {
    pub(super) at: P,
    pub(super) width: f64,
    /// 0 (loose) to 1 (tight).
    pub(super) corner: f64,
    /// Patches smaller than this many pixels across are ignored.
    pub(super) noise: f64,
}

/// The outlines of one colour of a sorted picture, as closed loops in job units.
pub(super) fn trace_color(sorted: &Sorted, label: u8, fit: TraceFit) -> Vec<Path> {
    let (w, h) = (sorted.w, sorted.h);
    let cell = fit.width / w as f64;
    // A margin of two empty cells, so shapes touching the picture's edge still close.
    let (nx, ny) = (w + 4, h + 4);
    let mut raw = vec![0f32; nx * ny];
    for y in 0..h {
        for x in 0..w {
            if sorted.labels[y * w + x] == label {
                raw[(h - 1 - y + 2) * nx + x + 2] = 1.0;
            }
        }
    }
    // A slight blur turns pixel steps into smooth edges.
    let mut d = vec![0f32; nx * ny];
    for y in 1..ny - 1 {
        for x in 1..nx - 1 {
            let mut sum = 0.0;
            for (dy, dx, weight) in [
                (0, 0, 4.0f32),
                (0, 1, 2.0),
                (0, -1, 2.0),
                (1, 0, 2.0),
                (-1, 0, 2.0),
                (1, 1, 1.0),
                (1, -1, 1.0),
                (-1, 1, 1.0),
                (-1, -1, 1.0),
            ] {
                sum += raw[((y as i32 + dy) as usize) * nx + (x as i32 + dx) as usize] * weight;
            }
            d[y * nx + x] = sum / 16.0;
        }
    }
    let field = Field { x0: fit.at[0] + (0.5 - 2.0) * cell, y0: fit.at[1] + (0.5 - 2.0) * cell, cell, nx, ny, d };
    let tol = cell * (1.6 - 1.5 * fit.corner.clamp(0.0, 1.0));
    let smallest = (fit.noise.max(1.0) * cell).powi(2);
    field.contours(0.5).into_iter().filter(|l| signed_area(l).abs() >= smallest).map(|l| Path::closed(thin_loop(&l, tol))).collect()
}

/// Fewer points on a loop: drops those within `tol` of the line through their neighbours.
fn thin_loop(pts: &[P], tol: f64) -> Vec<P> {
    if pts.len() < 4 || tol <= 0.0 {
        return pts.to_vec();
    }
    // Cut the loop at its two farthest points, then simplify each half.
    let far = (1..pts.len())
        .max_by(|a, b| {
            let d = |i: usize| (pts[i][0] - pts[0][0]).hypot(pts[i][1] - pts[0][1]);
            d(*a).total_cmp(&d(*b))
        })
        .unwrap_or(1);
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, pts.len())];
    while let Some((a, b)) = stack.pop() {
        if b - a < 2 {
            continue;
        }
        let (pa, pb) = (pts[a], pts[b % pts.len()]);
        let mut worst = (0.0, a);
        for (i, p) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = crate::geom::dist2_seg(*p, pa, pb);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tol * tol {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    let out: Vec<P> = pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    if out.len() >= 3 {
        out
    } else {
        pts.to_vec()
    }
}
