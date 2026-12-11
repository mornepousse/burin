//! Anchors found for a line drawn as points: through every point, or a few fitted close to a hand-drawn line.

use super::sampling::at;
use super::vectors::{add, dot, len, mul, sub, unit};
use super::Anchor;
use crate::geometry::geom::P;

/// A curve of anchors for a line drawn as points: corners where it turns sharply, smooth curves
/// where it bends gently (a circle drawn as many short sides becomes a few smooth anchors).
pub fn from_points(points: &[P], closed: bool) -> Vec<Anchor> {
    // Drawn as straight sides meeting at real corners (a rectangle, a polygon): a corner at each.
    let n = points.len();
    let turn_at = |i: usize| {
        let (a, c, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let (u, w) = (sub(c, a), sub(b, c));
        (u[0] * w[1] - u[1] * w[0]).atan2(dot(u, w)).abs().to_degrees()
    };
    let inner = if closed { 0..n } else { 1..n.saturating_sub(1) };
    if n >= 2 && inner.clone().all(|i| turn_at(i) > 30.0) {
        return points.iter().map(|p| Anchor::corner(*p)).collect();
    }
    let size = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]).min(p[1]), hi.max(p[0]).max(p[1])));
    // Close enough not to be seen, loose enough not to follow every short side.
    let tol = ((size.1 - size.0).abs() * 1.5e-3).max(crate::geometry::geom::NEAR);
    fit(points, closed, tol, 30.0)
}

/// Anchors for a smooth curve through `points` (each one an anchor), handles along the line from
/// its neighbours, as the curve tool draws.
pub fn through(points: &[P], closed: bool) -> Vec<Anchor> {
    let n = points.len();
    if n < 2 {
        return points.iter().map(|p| Anchor::corner(*p)).collect();
    }
    (0..n)
        .map(|i| {
            let p = points[i];
            let (prev, next) = if closed {
                (points[(i + n - 1) % n], points[(i + 1) % n])
            } else {
                (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)])
            };
            let ends = !closed && (i == 0 || i == n - 1);
            let tangent = mul(sub(next, prev), 1.0 / 6.0);
            if ends {
                // The ends: a third of the way to the neighbour.
                let other = if i == 0 { points[1] } else { points[n - 2] };
                let h = add(p, mul(sub(other, p), 1.0 / 3.0));
                return if i == 0 {
                    Anchor { at: p, back: p, on: h, smooth: false, smart: false }
                } else {
                    Anchor { at: p, back: h, on: p, smooth: false, smart: false }
                };
            }
            Anchor { at: p, back: sub(p, tangent), on: add(p, tangent), smooth: true, smart: false }
        })
        .collect()
}

/// Few anchors for a line drawn by hand (`points`), the curve kept within `tol` of it; turns of more
/// than `corner_degrees` stay corners. After Philip J. Schneider's curve fitting (Graphics Gems, 1990).
pub fn fit(points: &[P], closed: bool, tol: f64, corner_degrees: f64) -> Vec<Anchor> {
    let pts = distinct_points(points, closed);
    if pts.len() < 2 {
        return pts.iter().map(|p| Anchor::corner(*p)).collect();
    }
    if pts.len() == 2 {
        return vec![Anchor::corner(pts[0]), Anchor::corner(pts[1])];
    }
    let (bounds, smooth_splits) = run_bounds(&pts, closed, tol, corner_degrees);
    let (pieces, corner_after) = fitted_pieces(&pts, &bounds, &smooth_splits, tol);
    let mut anchors = anchors_of(&pieces, &corner_after);
    if closed && anchors.len() > 2 {
        // The last anchor is the first again: one anchor, a corner where the line began and ended.
        // More than two anchors, checked just above.
        let last = anchors.pop().unwrap();
        anchors[0].back = last.back;
    }
    handles_in_line(&mut anchors);
    anchors
}

/// The points without those that repeat the one before; a loop gets its first point again at the end.
fn distinct_points(points: &[P], closed: bool) -> Vec<P> {
    let mut pts: Vec<P> = Vec::with_capacity(points.len());
    for p in points {
        if pts.last().is_none_or(|q: &P| len(sub(*p, *q)) > crate::geometry::geom::SAME) {
            pts.push(*p);
        }
    }
    if closed && pts.len() > 2 {
        pts.push(pts[0]);
    }
    pts
}

/// Where the line is split into runs, each fitted on its own: at its ends, at its corners, and for
/// a loop where it is farthest from its start. The second list is the splits that are no corners.
fn run_bounds(pts: &[P], closed: bool, tol: f64, corner_degrees: f64) -> (Vec<usize>, Vec<usize>) {
    // Split at the corners; each run fitted on its own.
    let corners = crate::geometry::geom::sharp_corners(pts, false, tol * 3.0, corner_degrees);
    let mut bounds = vec![0];
    bounds.extend(corners.iter().copied().filter(|c| *c > 0 && *c < pts.len() - 1));
    // A loop is split where it is farthest from its start too (smoothly): one piece of curve can't
    // go all the way round.
    let mut smooth_splits: Vec<usize> = Vec::new();
    if closed && pts.len() > 4 {
        let far = (1..pts.len() - 1).max_by(|a, b| len(sub(pts[*a], pts[0])).total_cmp(&len(sub(pts[*b], pts[0])))).unwrap_or(1);
        if !bounds.contains(&far) {
            bounds.push(far);
            smooth_splits.push(far);
        }
        bounds.sort_unstable();
    }
    bounds.push(pts.len() - 1);
    (bounds, smooth_splits)
}

/// The pieces of curve fitted to each run, and for each piece whether it ends on a corner.
fn fitted_pieces(pts: &[P], bounds: &[usize], smooth_splits: &[usize], tol: f64) -> (Vec<[P; 4]>, Vec<bool>) {
    let mut pieces: Vec<[P; 4]> = Vec::new();
    let mut corner_after: Vec<bool> = Vec::new();
    for (k, w) in bounds.windows(2).enumerate() {
        let run = &pts[w[0]..=w[1]];
        let before = pieces.len();
        fit_run(run, tol, &mut pieces);
        let made = pieces.len() - before;
        for j in 0..made {
            // The last piece of a run ends on a corner (unless it ends the line, or the run was only
            // split to go round a loop).
            corner_after.push(j == made - 1 && k + 2 < bounds.len() && !smooth_splits.contains(&w[1]));
        }
    }
    (pieces, corner_after)
}

/// An anchor at each end of each piece, its handles the piece's controls.
fn anchors_of(pieces: &[[P; 4]], corner_after: &[bool]) -> Vec<Anchor> {
    let mut anchors = vec![Anchor { at: pieces[0][0], back: pieces[0][0], on: pieces[0][1], smooth: false, smart: false }];
    for (i, piece) in pieces.iter().enumerate() {
        let next = pieces.get(i + 1);
        anchors.push(Anchor {
            at: piece[3],
            back: piece[2],
            on: next.map_or(piece[3], |n| n[1]),
            smooth: next.is_some() && !corner_after[i],
            smart: false,
        });
    }
    anchors
}

/// A smooth anchor's handles in one straight line through it.
fn handles_in_line(anchors: &mut [Anchor]) {
    for a in anchors.iter_mut().filter(|a| a.smooth) {
        let dir = unit(sub(a.on, a.back));
        if len(dir) > 0.5 {
            let (lb, lo) = (len(sub(a.back, a.at)), len(sub(a.on, a.at)));
            a.back = sub(a.at, mul(dir, lb));
            a.on = add(a.at, mul(dir, lo));
        }
    }
}

/// Pieces of curve for one run between corners.
fn fit_run(d: &[P], tol: f64, out: &mut Vec<[P; 4]>) {
    let run = crate::geometry::geom::polyline_length(d);
    let span = (tol * 8.0).min(run / 3.0);
    let t1 = end_direction(d.iter().copied(), span);
    let t2 = end_direction(d.iter().rev().copied(), span);
    fit_cubic(d, t1, t2, tol * tol, out, 0);
}

/// Pieces of curve along `d`, within `tol` of its points, leaving its first point towards `t1` and
/// its last one towards `t2` (both pointing into the line).
pub(crate) fn fit_between(d: &[P], t1: P, t2: P, tol: f64) -> Vec<[P; 4]> {
    let mut out = Vec::new();
    fit_cubic(d, t1, t2, tol * tol, &mut out, 0);
    out
}

/// The direction a line leaves its first point in, read over its first `span` of length: a small
/// parabola laid through those points (by least squares, from the first point), whose slope at the
/// start is the answer. A hand's shake and the line's bend both fool the next point alone.
pub(crate) fn end_direction(pts: impl Iterator<Item = P>, span: f64) -> P {
    let mut pts = pts;
    let Some(first) = pts.next() else { return [1.0, 0.0] };
    let (mut s, mut prev) = (0.0, first);
    // Sums for the two unknowns b and c of  p(s) - first = b s + c s².
    let (mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0);
    let (mut xs, mut xs2) = ([0.0; 2], [0.0; 2]);
    let mut count = 0;
    let mut nearest = first;
    for p in pts {
        s += len(sub(p, prev));
        prev = p;
        if count == 0 {
            nearest = p;
        }
        if count >= 2 && s > span {
            break;
        }
        let q = sub(p, first);
        s2 += s * s;
        s3 += s * s * s;
        s4 += s * s * s * s;
        for k in 0..2 {
            xs[k] += q[k] * s;
            xs2[k] += q[k] * s * s;
        }
        count += 1;
    }
    let det = s2 * s4 - s3 * s3;
    if count >= 2 && det.abs() > 1e-18 * s4.max(1e-300) {
        let b = [(xs[0] * s4 - xs2[0] * s3) / det, (xs[1] * s4 - xs2[1] * s3) / det];
        if len(b) > crate::geometry::geom::NIL {
            return unit(b);
        }
    }
    unit(sub(nearest, first))
}

fn fit_cubic(d: &[P], t1: P, t2: P, err: f64, out: &mut Vec<[P; 4]>, depth: usize) {
    let n = d.len();
    if n == 2 || depth > 24 {
        let dist = len(sub(d[n - 1], d[0])) / 3.0;
        out.push([d[0], add(d[0], mul(t1, dist)), add(d[n - 1], mul(t2, dist)), d[n - 1]]);
        return;
    }
    let mut u = chord_params(d);
    let mut bez = generate(d, &u, t1, t2);
    let (mut e, mut split) = worst(d, &bez, &u);
    if e < err {
        out.push(bez);
        return;
    }
    if e < err * 16.0 {
        for _ in 0..6 {
            u = d.iter().zip(&u).map(|(p, &t)| newton(&bez, *p, t)).collect();
            bez = generate(d, &u, t1, t2);
            (e, split) = worst(d, &bez, &u);
            if e < err {
                out.push(bez);
                return;
            }
        }
    }
    let split = split.clamp(1, n - 2);
    let centre = unit(sub(d[split - 1], d[split + 1]));
    let centre = if len(centre) < 0.5 { unit(sub(d[split - 1], d[split])) } else { centre };
    fit_cubic(&d[..=split], t1, centre, err, out, depth + 1);
    fit_cubic(&d[split..], mul(centre, -1.0), t2, err, out, depth + 1);
}

fn worst(d: &[P], bez: &[P; 4], u: &[f64]) -> (f64, usize) {
    let mut most = (0.0, d.len() / 2);
    for (i, (p, &t)) in d.iter().zip(u).enumerate() {
        let q = at(bez[0], bez[1], bez[2], bez[3], t);
        let e = dot(sub(q, *p), sub(q, *p));
        if e >= most.0 {
            most = (e, i);
        }
    }
    most
}

pub(super) fn chord_params(d: &[P]) -> Vec<f64> {
    let mut u = vec![0.0];
    for w in d.windows(2) {
        u.push(u.last().copied().unwrap_or(0.0) + len(sub(w[1], w[0])));
    }
    let total = u.last().copied().unwrap_or(1.0).max(crate::geometry::geom::NIL);
    u.iter().map(|x| x / total).collect()
}

pub(super) fn generate(d: &[P], u: &[f64], t1: P, t2: P) -> [P; 4] {
    let (first, last) = (d[0], d[d.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in d.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let a1 = mul(t1, b1);
        let a2 = mul(t2, b2);
        c00 += dot(a1, a1);
        c01 += dot(a1, a2);
        c11 += dot(a2, a2);
        let tmp = sub(*p, add(add(mul(first, b0 + b1), mul(last, b2 + b3)), [0.0, 0.0]));
        x0 += dot(a1, tmp);
        x1 += dot(a2, tmp);
    }
    let det = c00 * c11 - c01 * c01;
    let seg = len(sub(last, first));
    let (mut al, mut ar) =
        if det.abs() > crate::geometry::geom::NIL { ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det) } else { (0.0, 0.0) };
    if al < 1e-6 * seg || ar < 1e-6 * seg || al > seg * 4.0 || ar > seg * 4.0 {
        al = seg / 3.0;
        ar = seg / 3.0;
    }
    [first, add(first, mul(t1, al)), add(last, mul(t2, ar)), last]
}

pub(super) fn newton(bez: &[P; 4], p: P, t: f64) -> f64 {
    let q = at(bez[0], bez[1], bez[2], bez[3], t);
    let s = 1.0 - t;
    let d1 = add(add(mul(sub(bez[1], bez[0]), 3.0 * s * s), mul(sub(bez[2], bez[1]), 6.0 * s * t)), mul(sub(bez[3], bez[2]), 3.0 * t * t));
    let d2 = add(mul(add(sub(bez[2], mul(bez[1], 2.0)), bez[0]), 6.0 * s), mul(add(sub(bez[3], mul(bez[2], 2.0)), bez[1]), 6.0 * t));
    let num = dot(sub(q, p), d1);
    let den = dot(d1, d1) + dot(sub(q, p), d2);
    if den.abs() < crate::geometry::geom::NIL {
        t
    } else {
        (t - num / den).clamp(0.0, 1.0)
    }
}
