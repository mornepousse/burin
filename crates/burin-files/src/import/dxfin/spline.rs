//! The curve of a DXF spline.

use burin_geometry::geom::{smooth_curve, Path, NEAR, NIL, P};

/// The highest degree of a spline whose control points are followed: drawings use 2, 3 or 5; one
/// past this is damaged or made to hang the reading.
const HIGHEST_DEGREE: usize = 25;

/// Reads a DXF spline: its control points when it has them, otherwise the points it passes through.
pub(super) fn dxf_spline(fields: &[(i32, &str)]) -> Option<Path> {
    let num = |s: &str| s.parse::<f64>().unwrap_or(0.0);
    let (mut flags, mut degree) = (0i64, 3usize);
    let (mut knots, mut weights, mut control, mut fit) = (Vec::new(), Vec::new(), Vec::<P>::new(), Vec::<P>::new());
    let mut pending = None;
    for (code, value) in fields {
        match code {
            70 => flags = value.parse().unwrap_or(0),
            71 => degree = value.parse().unwrap_or(3),
            40 => knots.push(num(value)),
            41 => weights.push(num(value)),
            10 | 11 => pending = Some(num(value)),
            20 => control.extend(pending.take().map(|x| [x, num(value)])),
            21 => fit.extend(pending.take().map(|x| [x, num(value)])),
            _ => {}
        }
    }
    // A degree past the highest leaves the control points aside, not the points it passes through.
    let followed = degree <= HIGHEST_DEGREE
        && control.len() > degree
        && knots.len() == control.len() + degree + 1
        && knots.windows(2).all(|w| w[0] <= w[1]);
    let mut pts = if followed {
        spline_points(&control, &weights, &knots, degree)
    } else if fit.len() >= 2 {
        smooth_curve(&fit)
    } else {
        return None;
    };
    let first = pts[0];
    let meets = pts.last().is_some_and(|l| (l[0] - first[0]).hypot(l[1] - first[1]) < NEAR);
    if meets && pts.len() > 2 {
        pts.pop();
    }
    let closed = (flags & 1 == 1 || meets) && pts.len() >= 3;
    Some(Path { pts, closed })
}

/// Follows a spline along its knots, in steps fine enough for its number of control points. The
/// knots go up, never down.
pub(super) fn spline_points(control: &[P], weights: &[f64], knots: &[f64], degree: usize) -> Vec<P> {
    let weight = |i: usize| weights.get(i).copied().filter(|w| *w > 0.0).unwrap_or(1.0);
    let (from, to) = (knots[degree], knots[control.len()]);
    let count = (control.len() * 8).clamp(16, 1024);
    let mut out = Vec::with_capacity(count + 1);
    // The span only goes forward, as `t` does.
    let mut span = degree;
    for s in 0..=count {
        let t = from + (to - from) * s as f64 / count as f64;
        while span + 1 < control.len() && knots[span + 1] <= t {
            span += 1;
        }
        // De Boor's method, carrying each point's weight along.
        let mut d: Vec<[f64; 3]> = (0..=degree)
            .map(|j| {
                let i = span + j - degree;
                let w = weight(i);
                [control[i][0] * w, control[i][1] * w, w]
            })
            .collect();
        for r in 1..=degree {
            for j in (r..=degree).rev() {
                let i = span + j - degree;
                let under = knots[i + degree - r + 1] - knots[i];
                let a = if under.abs() < NIL { 0.0 } else { (t - knots[i]) / under };
                d[j] = std::array::from_fn(|k| (1.0 - a) * d[j - 1][k] + a * d[j][k]);
            }
        }
        let [x, y, w] = d[degree];
        out.push([x / w, y / w]);
    }
    out
}
