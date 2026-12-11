//! A vector turned about the line between its ends, or spun about its left end.

use crate::base::i18n::tr;
use crate::geometry::geom::{Path, P};
use crate::model3d::relief::Grid;

/// The profile is sampled every cell divided by this.
const TURN_SAMPLES_PER_CELL: f64 = 3.0;

/// The shape made by turning a vector about the line between its ends, or spinning it about its left end.
pub fn turned_grid(path: &Path, turn: bool, width: f64, height: f64, points: usize) -> Result<Grid, String> {
    let mut g = Grid::new(width, height, points, 0.0);
    let (Some(&first), Some(&last)) = (path.pts.first(), path.pts.last()) else {
        return Err(tr("Select a vector to turn or spin.").into());
    };
    let (mut start, mut end) = (first, last);
    let mut route = path.clone();
    if !turn && start[0] > end[0] {
        std::mem::swap(&mut start, &mut end);
        route.pts.reverse();
    }
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length <= 2.0 * g.cell {
        return Err(tr("The vector's ends are too close together to turn or spin it.").into());
    }
    let (table, length) = profile_of(&route, start, end, g.cell / TURN_SAMPLES_PER_CELL);
    let (ax, ay) = ((end[0] - start[0]) / length, (end[1] - start[1]) / length);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let p = [ix as f64 * g.cell, iy as f64 * g.cell];
            let (dx, dy) = (p[0] - start[0], p[1] - start[1]);
            let h = if turn {
                let along = dx * ax + dy * ay;
                if !(0.0..=length).contains(&along) {
                    continue;
                }
                let away = dy * ax - dx * ay;
                let r = profile_at(&table, along / length).abs();
                if r * r > away * away {
                    (r * r - away * away).sqrt()
                } else {
                    continue;
                }
            } else {
                let rho = dx.hypot(dy);
                if rho > length {
                    continue;
                }
                profile_at(&table, rho / length)
            };
            if h > 0.0 {
                g.data[iy * g.nx + ix] = h as f32;
            }
        }
    }
    Ok(g)
}

/// A vector read as a profile along the line between its ends: its offset from that line every `step`.
fn profile_of(path: &Path, start: P, end: P, step: f64) -> (Vec<f64>, f64) {
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let (ax, ay) =
        ((end[0] - start[0]) / length.max(crate::geometry::geom::NIL), (end[1] - start[1]) / length.max(crate::geometry::geom::NIL));
    let local = |p: P| ((p[0] - start[0]) * ax + (p[1] - start[1]) * ay, (p[1] - start[1]) * ax - (p[0] - start[0]) * ay);
    let pts: Vec<(f64, f64)> = path.pts.iter().map(|p| local(*p)).collect();
    let n = ((length / step).ceil() as usize).max(1);
    let table = (0..=n)
        .map(|i| {
            let x = length * i as f64 / n as f64;
            let mut best: Option<f64> = None;
            for w in pts.windows(2) {
                let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                if (x0 - x) * (x1 - x) <= 0.0 && (x1 - x0).abs() > crate::geometry::geom::NIL {
                    let y = y0 + (y1 - y0) * (x - x0) / (x1 - x0);
                    if best.is_none_or(|b| y.abs() > b.abs()) {
                        best = Some(y);
                    }
                }
            }
            best.unwrap_or(0.0)
        })
        .collect();
    (table, length)
}

/// The profile at a share of its length, blended between samples.
fn profile_at(table: &[f64], t: f64) -> f64 {
    let n = table.len() - 1;
    let f = t.clamp(0.0, 1.0) * n as f64;
    let i = (f as usize).min(n.saturating_sub(1));
    let k = f - i as f64;
    table[i] + (table[(i + 1).min(n)] - table[i]) * k
}
