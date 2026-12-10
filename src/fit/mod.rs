//! Smoothing shapes made of many short lines (a traced picture, a scanned outline): into
//! circular arcs, smooth curves or straight lines kept within a tolerance of the shape, sharp
//! corners kept sharp if asked. Shapes are points, so arcs and curves come as points close
//! enough along them. The window that uses this is in curvefit.rs.

use crate::geom::{Path, P};
use arcs::arcs_through;
pub(crate) use corners::sharp_corners;
use lines::simplified;
use smooth::{fitted, spline};

mod arcs;
mod corners;
mod lines;
mod smooth;

/// What a fit makes of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FitKind {
    Arcs,
    Bezier,
    Lines,
}

/// The shape fitted the chosen way: `corners` (degrees) keeps turns sharper than that as corners.
pub fn fitted_with(path: &Path, tol: f64, kind: FitKind, corners: Option<f64>) -> Path {
    let mut pts = path.pts.clone();
    if path.closed && pts.len() > 3 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 3 {
        return path.clone();
    }
    // Runs between the sharp corners, each fitted on its own so the corners stay where they are.
    let mut cuts = corners.map_or_else(Vec::new, |a| sharp_corners(&pts, path.closed, tol, a));
    let runs: Vec<Vec<P>> = if path.closed {
        if cuts.is_empty() {
            cuts.push(0);
        }
        let n = pts.len();
        (0..cuts.len())
            .map(|k| {
                let (from, to) = (cuts[k], cuts[(k + 1) % cuts.len()]);
                let len = if to > from { to - from } else { to + n - from };
                (0..=len).map(|i| pts[(from + i) % n]).collect()
            })
            .collect()
    } else {
        let mut bounds = vec![0];
        bounds.extend(cuts.iter().copied().filter(|c| *c > 0 && *c < pts.len() - 1));
        bounds.push(pts.len() - 1);
        bounds.windows(2).map(|w| pts[w[0]..=w[1]].to_vec()).collect()
    };
    let mut out: Vec<P> = Vec::new();
    for run in runs {
        let done = match kind {
            FitKind::Lines => simplified(&run, tol),
            FitKind::Bezier => spline(&simplified(&run, tol), false, 8),
            FitKind::Arcs => arcs_through(&run, tol),
        };
        if out.is_empty() {
            out = done;
        } else {
            out.extend(done.into_iter().skip(1));
        }
    }
    if path.closed && out.len() > 3 && out.first() == out.last() {
        out.pop();
    }
    if path.closed && corners.is_none() && kind == FitKind::Bezier {
        // A loop with no corners comes round smooth, the way the plain fit makes it.
        return fitted(path, tol);
    }
    Path { pts: out, closed: path.closed }
}

#[cfg(test)]
mod tests;
