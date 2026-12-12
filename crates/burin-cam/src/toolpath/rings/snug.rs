//! Places where the tool only just fits, whether a route keeps clear of the shapes, and a
//! square-cornered outline outside a shape.

use super::*;

/// The closed shapes with the box round each, to find the nearest without measuring them all.
struct Boxed<'a> {
    shapes: Vec<(&'a Path, P, P)>,
}

impl<'a> Boxed<'a> {
    fn of(paths: &'a [Path]) -> Boxed<'a> {
        let shapes = paths.iter().filter(|p| p.closed).filter_map(|p| bbox([p]).map(|(lo, hi)| (p, lo, hi))).collect();
        Boxed { shapes }
    }

    /// The distance from `q` to the nearest shape: the same as measuring every one, but those
    /// whose box is already further than the nearest found so far are left out, as no line in
    /// them can be nearer.
    fn nearest(&self, q: P) -> f64 {
        let to_box = |lo: P, hi: P| {
            let dx = (lo[0] - q[0]).max(q[0] - hi[0]).max(0.0);
            let dy = (lo[1] - q[1]).max(q[1] - hi[1]).max(0.0);
            dx.hypot(dy)
        };
        let far: Vec<f64> = self.shapes.iter().map(|(_, lo, hi)| to_box(*lo, *hi)).collect();
        // The shape whose box is nearest first, for a good guess; then only those whose box is
        // no further than the nearest found so far.
        let Some(first) = (0..far.len()).min_by(|a, b| far[*a].total_cmp(&far[*b])) else { return f64::MAX };
        let mut best = distance_to_path(q, self.shapes[first].0);
        for (i, (path, ..)) in self.shapes.iter().enumerate() {
            if i != first && far[i] <= best {
                best = best.min(distance_to_path(q, path));
            }
        }
        best
    }
}

/// The widest point of each part of the shape that is no wider than the tool but within
/// `tolerance` of it: there the first ring, a radius in, comes to nothing, yet the tool fits. The
/// grid's best point is refined on the shapes themselves.
pub(in crate::toolpath) fn snug_spots(field: &Field, paths: &[Path], radius: f64, tolerance: f64) -> Vec<P> {
    let (nx, ny, cell) = (field.nx, field.ny, field.cell);
    let shapes = Boxed::of(paths);
    let exact = |q: P| -> f64 {
        if field.sample(q[0], q[1]) <= 0.0 {
            return -1.0;
        }
        shapes.nearest(q)
    };
    let mut seen = vec![false; nx * ny];
    let mut out = Vec::new();
    for start in 0..nx * ny {
        if seen[start] || field.d[start] <= 0.0 {
            continue;
        }
        let (mut best, mut widest) = (start, field.d[start]);
        let mut todo = vec![start];
        seen[start] = true;
        while let Some(i) = todo.pop() {
            if field.d[i] > widest {
                (best, widest) = (i, field.d[i]);
            }
            let (ix, iy) = (i % nx, i / nx);
            let around = [(ix + 1 < nx).then(|| i + 1), (ix > 0).then(|| i - 1), (iy + 1 < ny).then(|| i + nx), (iy > 0).then(|| i - nx)];
            for j in around.into_iter().flatten() {
                if !seen[j] && field.d[j] > 0.0 {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        let widest = widest as f64;
        if widest >= radius || widest < radius - tolerance - 2.0 * cell {
            continue;
        }
        // Climb to the true widest point from the grid's.
        let mut p = [field.x0 + (best % nx) as f64 * cell, field.y0 + (best / nx) as f64 * cell];
        let mut d = exact(p);
        let mut stride = cell;
        while stride > cell * 1e-4 {
            let moved = (0..8)
                .map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / 8.0;
                    let q = [p[0] + stride * a.cos(), p[1] + stride * a.sin()];
                    (q, exact(q))
                })
                .filter(|(_, dq)| *dq > d)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            match moved {
                Some((q, dq)) => (p, d) = (q, dq),
                None => stride *= 0.5,
            }
        }
        if d < radius && d > radius - tolerance {
            out.push(p);
        }
    }
    out
}

/// Whether a tool of radius `radius` following a loop stays off every shape.
pub(in crate::toolpath) fn stays_clear(route: &[P], paths: &[Path], radius: f64) -> bool {
    let n = route.len();
    (0..n).all(|i| {
        let (a, b) = (route[i], route[(i + 1) % n]);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (radius / 4.0).max(burin_geometry::geom::NEAR)).ceil() as usize).clamp(1, 200);
        (0..steps).all(|k| {
            let t = k as f64 / steps as f64;
            let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            paths.iter().all(|p| distance_to_path(q, p) >= radius * 0.999) && !inside_even_odd(paths, q)
        })
    })
}

/// An outline `d` outside a closed shape whose corners stay square, not rounded by the tool.
pub(in crate::toolpath) fn sharp_offset(path: &Path, d: f64) -> Vec<P> {
    let mut pts = path.pts.clone();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (la, lb) = (
            (p[0] - a[0]).hypot(p[1] - a[1]).max(burin_geometry::geom::NIL),
            (b[0] - p[0]).hypot(b[1] - p[1]).max(burin_geometry::geom::NIL),
        );
        // Outward is to the right when going anticlockwise.
        let (n1, n2) = ([(p[1] - a[1]) / la, -(p[0] - a[0]) / la], [(b[1] - p[1]) / lb, -(b[0] - p[0]) / lb]);
        let (mx, my) = (n1[0] + n2[0], n1[1] + n2[1]);
        let len = mx.hypot(my).max(burin_geometry::geom::NIL);
        let cos_half = (len / 2.0).max(1e-3);
        // A very sharp point would run far off: past that it is cut across.
        if 1.0 / cos_half > 4.0 {
            out.push([p[0] + n1[0] * d, p[1] + n1[1] * d]);
            out.push([p[0] + n2[0] * d, p[1] + n2[1] * d]);
        } else {
            let k = d / cos_half / len;
            out.push([p[0] + mx * k, p[1] + my * k]);
        }
    }
    out
}
