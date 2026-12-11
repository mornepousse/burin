//! The middle line of a pocket's shapes: loops drawn in onto it, and which loops go round higher ground.

use super::*;

/// How far the way in may turn before a point counts as on the middle line.
const MIDDLE_TURN_DEGREES: f64 = 25.0;

/// A loop just inside an outline drawn onto the shape's middle line: each point climbs straight
/// in, away from the outline, and stops where its way turns, on the middle line, so the points
/// near a corner land along the line into that corner instead of sliding on to the deepest part.
pub(in crate::cam::toolpath) fn onto_middle_line(field: &Field, ring: &[P]) -> Vec<P> {
    middle_line_of(field, ring, false)
}

/// The same, with `keep_sharp`: the loop's sharp corners (turning `EAR_CORNER_DEGREES` or more)
/// stay where they are. An exact offset's sharp corners lie on the middle line already, at the
/// ends of its branches; climbing from there runs up the branch and leaves its end uncut.
pub(in crate::cam::toolpath) fn middle_line_of(field: &Field, ring: &[P], keep_sharp: bool) -> Vec<P> {
    let dense = points_along(field, ring, keep_sharp);
    let mut out: Vec<P> = Vec::with_capacity(dense.len());
    for &(p, stays) in &dense {
        if stays {
            out.push(p);
            continue;
        }
        let q = climb_to_middle(field, p);
        if out.last().is_none_or(|l: &P| (l[0] - q[0]).hypot(l[1] - q[1]) > field.cell * 0.5) {
            out.push(q);
        }
    }
    while out.len() < 2 {
        out.push(out.last().copied().unwrap_or(ring[0]));
    }
    out
}

/// The loop's points with one more every grid cell along it, each with whether it is a sharp
/// corner that stays where it is (none does without `keep_sharp`).
fn points_along(field: &Field, ring: &[P], keep_sharp: bool) -> Vec<(P, bool)> {
    // A point every grid cell along the loop: a long straight side has none between its ends.
    let m = ring.len();
    let sharp = |k: usize| {
        let (a, p, b) = (ring[(k + m - 1) % m], ring[k], ring[(k + 1) % m]);
        let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
        keep_sharp
            && u[0].hypot(u[1]) > crate::geometry::geom::SAME
            && v[0].hypot(v[1]) > crate::geometry::geom::SAME
            && (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]).abs() >= EAR_CORNER_DEGREES.to_radians()
    };
    let mut dense: Vec<(P, bool)> = Vec::with_capacity(ring.len());
    for k in 0..m {
        let (a, b) = (ring[k], ring[(k + 1) % m]);
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / field.cell).ceil().max(1.0) as usize;
        let corner = sharp(k);
        dense.extend((0..n).map(|i| {
            let t = i as f64 / n as f64;
            ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], i == 0 && corner)
        }));
    }
    dense
}

/// Where a point ends up climbing straight in, away from the outline: it stops where its way
/// turns, on the middle line, or where the distance from the outline stops growing.
fn climb_to_middle(field: &Field, p: P) -> P {
    let pace = field.cell * 0.25;
    let turned = MIDDLE_TURN_DEGREES.to_radians().cos();
    let start = uphill(field, p);
    let (mut q, mut v) = (p, field.sample(p[0], p[1]));
    for _ in 0..1_000_000 {
        let g = uphill(field, q);
        if g[0] * start[0] + g[1] * start[1] < turned {
            break;
        }
        let next = [q[0] + g[0] * pace, q[1] + g[1] * pace];
        let w = field.sample(next[0], next[1]);
        if w <= v {
            break;
        }
        (q, v) = (next, w);
    }
    q
}

/// The direction in which the distance from the outline grows fastest at a point, or nothing
/// where it is level.
fn uphill(field: &Field, q: P) -> P {
    let h = field.cell * 0.5;
    let gx = field.sample(q[0] + h, q[1]) - field.sample(q[0] - h, q[1]);
    let gy = field.sample(q[0], q[1] + h) - field.sample(q[0], q[1] - h);
    let len = gx.hypot(gy);
    if len > crate::geometry::geom::NIL {
        [gx / len, gy / len]
    } else {
        [0.0, 0.0]
    }
}

/// Whether the field is higher inside this level's loop than on it: a loop round a part of the
/// pocket, not round a hole in it.
pub(in crate::cam::toolpath) fn encloses_higher(field: &Field, ring: &[P], level: f64) -> bool {
    let (a, b) = (ring[0], ring[1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(crate::geometry::geom::NIL);
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let d = field.cell * 0.5;
    let around = [Path::closed(ring.to_vec())];
    [1.0, -1.0]
        .iter()
        .map(|s| [mid[0] - dy / len * d * s, mid[1] + dx / len * d * s])
        .find(|q| inside_even_odd(around.iter(), *q))
        .is_some_and(|q| field.sample(q[0], q[1]) > level)
}
