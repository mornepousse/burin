//! The points of shapes that catch the pointer.

use super::SnapKind;
use crate::geom::{self, Path, P};
use crate::project::{Prim, Vector};

/// A point on the circle `c`, `r` from it, at each quarter turn.
pub(super) fn quarters(c: P, rx: f64, ry: f64) -> [P; 4] {
    [[c[0] + rx, c[1]], [c[0], c[1] + ry], [c[0] - rx, c[1]], [c[0], c[1] - ry]]
}

fn path_points(path: &Path, long_enough: f64, out: &mut Vec<(P, SnapKind)>) {
    if let Some((c, r)) = geom::as_circle(path) {
        out.push((c, SnapKind::Center));
        out.extend(quarters(c, r, r).map(|q| (q, SnapKind::Point)));
        return;
    }
    let n = path.pts.len();
    if n < 2 {
        return;
    }
    // Curves are drawn as many small sides: only real corners count as points.
    for i in 0..n {
        let ends = !path.closed && (i == 0 || i + 1 == n);
        if !ends {
            let (a, p, b) = (path.pts[(i + n - 1) % n], path.pts[i], path.pts[(i + 1) % n]);
            let (ux, uy, vx, vy) = (p[0] - a[0], p[1] - a[1], b[0] - p[0], b[1] - p[1]);
            let turn = (ux * vy - uy * vx).atan2(ux * vx + uy * vy).abs();
            if turn < 20f64.to_radians() {
                continue;
            }
        }
        out.push((path.pts[i], SnapKind::Point));
    }
    for (a, b) in path.segments() {
        if (a[0] - b[0]).hypot(a[1] - b[1]) >= long_enough {
            out.push(([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], SnapKind::Middle));
        }
    }
}

/// The spots of a shape worth catching on.
pub(super) fn shape_points(v: &Vector, long_enough: f64) -> Vec<(P, SnapKind)> {
    let mut out = Vec::new();
    match &v.prim {
        Prim::Text { at, .. } => {
            out.push((*at, SnapKind::Point));
            return out;
        }
        // The corners of a code, not those of its hundreds of squares.
        Prim::Code { .. } => {
            let Some((lo, hi)) = geom::bbox(&v.paths) else { return out };
            let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
            out.extend(corners.map(|c| (c, SnapKind::Point)));
            out.push(([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], SnapKind::Center));
            return out;
        }
        Prim::Ellipse { c, rx, ry } => {
            out.push((*c, SnapKind::Center));
            out.extend(quarters(*c, *rx, *ry).map(|q| (q, SnapKind::Point)));
            return out;
        }
        Prim::Rect { c, .. } | Prim::Polygon { c, .. } | Prim::Star { c, .. } | Prim::Spiral { c, .. } | Prim::Arc { c, .. } => {
            out.push((*c, SnapKind::Center));
        }
        _ => {}
    }
    for p in &v.paths {
        path_points(p, long_enough, &mut out);
    }
    out
}

/// Where two segments cross, if they do.
pub(super) fn crossing(a: (P, P), b: (P, P)) -> Option<P> {
    let (r, s) = ([a.1[0] - a.0[0], a.1[1] - a.0[1]], [b.1[0] - b.0[0], b.1[1] - b.0[1]]);
    let under = r[0] * s[1] - r[1] * s[0];
    if under.abs() < geom::NIL {
        return None;
    }
    let (qx, qy) = (b.0[0] - a.0[0], b.0[1] - a.0[1]);
    let t = (qx * s[1] - qy * s[0]) / under;
    let u = (qx * r[1] - qy * r[0]) / under;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| [a.0[0] + r[0] * t, a.0[1] + r[1] * t])
}

pub(super) fn nearest_on(p: P, a: P, b: P) -> P {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
    [a[0] + dx * t, a[1] + dy * t]
}
