//! Where the cut of a shape starts: moved near a point, onto the shape as drawn, or to a corner.

use super::*;

/// A closed loop started `s` along it from its first point (the point put in there).
pub(in crate::cam::toolpath) fn restart_at(pts: &[P], s: f64) -> Vec<P> {
    let n = pts.len();
    let mut acc = 0.0;
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if acc + len >= s && len > 0.0 {
            let t = ((s - acc) / len).clamp(0.0, 1.0);
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let near = |q: P| (q[0] - p[0]).hypot(q[1] - p[1]) < crate::geometry::geom::SAME;
            let first = if near(a) { k } else { (k + 1) % n };
            let mut out: Vec<P> = Vec::with_capacity(n + 1);
            if !near(a) && !near(b) {
                out.push(p);
            }
            out.extend((0..n).map(|j| pts[(first + j) % n]));
            return out;
        }
        acc += len;
    }
    pts.to_vec()
}

/// Starts a closed loop at the one of its points nearest to where the tool is.
pub(in crate::cam::toolpath) fn start_near(pts: &mut Vec<P>, at: P) {
    let far = |p: P| (p[0] - at[0]).hypot(p[1] - at[1]);
    // A round loop's nodes are its quarter points: a circle, and its offset,
    // are kept as four arcs, and the start is picked among the spans' starts (the first nearest).
    if let Some((c, r)) = round_loop(pts) {
        let quarters = [[c[0] + r, c[1]], [c[0], c[1] + r], [c[0] - r, c[1]], [c[0], c[1] - r]];
        if let Some(q) = quarters.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))) {
            start_loop_near_point(pts, q);
        }
        return;
    }
    let best = (0..pts.len()).min_by(|a, b| far(pts[*a]).total_cmp(&far(pts[*b])));
    if let Some(best) = best {
        pts.rotate_left(best);
    }
}

/// The circle a closed loop runs round, if it is one: a dozen points or more, all on it within a
/// thousandth of its radius.
fn round_loop(pts: &[P]) -> Option<(P, f64)> {
    let n = pts.len();
    if n < 12 {
        return None;
    }
    let (a, b, c) = (pts[0], pts[n / 3], pts[2 * n / 3]);
    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let d = 2.0 * (bx * cy - by * cx);
    if d.abs() < crate::geometry::geom::NIL {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let centre = [a[0] + (cy * b2 - by * c2) / d, a[1] + (bx * c2 - cx * b2) / d];
    let r = (a[0] - centre[0]).hypot(a[1] - centre[1]);
    let tol = (r * 1e-3).max(crate::geometry::geom::NEAR);
    pts.iter().all(|p| ((p[0] - centre[0]).hypot(p[1] - centre[1]) - r).abs() <= tol).then_some((centre, r))
}

/// Starts a closed loop at its point nearest to `target`, adding one there if need be.
pub(in crate::cam::toolpath) fn start_loop_near_point(pts: &mut Vec<P>, target: P) {
    let n = pts.len();
    let mut best = (f64::MAX, 0, target);
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((target[0] - a[0]) * dx + (target[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
        let q = [a[0] + dx * t, a[1] + dy * t];
        let d = (q[0] - target[0]).hypot(q[1] - target[1]);
        if d < best.0 {
            best = (d, i, q);
        }
    }
    pts.rotate_left((best.1 + 1) % n);
    let first = pts[0];
    let last = pts[n - 1];
    if (first[0] - best.2[0]).hypot(first[1] - best.2[1]) > crate::geometry::geom::SAME
        && (last[0] - best.2[0]).hypot(last[1] - best.2[1]) > crate::geometry::geom::SAME
    {
        pts.insert(0, best.2);
    } else if (last[0] - best.2[0]).hypot(last[1] - best.2[1]) <= crate::geometry::geom::SAME {
        pts.rotate_right(1);
    }
}

/// Starts each worked-out loop level with the start of the shape it came from.
pub(in crate::cam::toolpath) fn start_from_shapes(items: &mut [(Vec<P>, bool)], paths: &[Path], reach: f64) {
    // Each closed shape's start, with the points before and after it.
    let starts: Vec<(P, P, P)> =
        paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| (p.pts[0], p.pts[p.pts.len() - 1], p.pts[1])).collect();
    for (pts, closed) in items.iter_mut() {
        if !*closed || pts.len() < 2 {
            continue;
        }
        let Some((lo, hi)) = bbox([&Path::closed(pts.clone())]) else { continue };
        let line = Path::closed(pts.clone());
        let near = starts
            .iter()
            .filter(|(s, _, _)| s[0] >= lo[0] - reach && s[0] <= hi[0] + reach && s[1] >= lo[1] - reach && s[1] <= hi[1] + reach);
        if let Some((start, before, after)) = near.min_by(|a, b| distance_to_path(a.0, &line).total_cmp(&distance_to_path(b.0, &line))) {
            start_loop_near_point(pts, *start);
            start_at_corner_arc(pts, *start, *before, *after);
        }
    }
}

/// Where a shape starts at a corner, its offset loop goes round that corner on an arc, and
/// every point of the arc is as near the start. The loop starts where the arc
/// begins, in the direction of travel, as the saved jobs show on a keyhole whose start is the
/// corner where the round part meets the neck.
fn start_at_corner_arc(pts: &mut Vec<P>, start: P, before: P, after: P) {
    let unit = |a: P, b: P| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        (l > crate::geometry::geom::SAME).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
    };
    let (Some(din), Some(dout)) = (unit(before, start), unit(start, after)) else { return };
    let turn = (din[0] * dout[1] - din[1] * dout[0]).atan2(din[0] * dout[0] + din[1] * dout[1]);
    if turn.abs() < 5f64.to_radians() || pts.len() < 3 {
        return;
    }
    let d = (pts[0][0] - start[0]).hypot(pts[0][1] - start[1]);
    if d < crate::geometry::geom::NEAR {
        return;
    }
    let line = Path::closed(pts.clone());
    // The ends of the arc: square off each side of the corner, on the side the loop is.
    let end_of = |dir: P| {
        let a = [start[0] - dir[1] * d, start[1] + dir[0] * d];
        let b = [start[0] + dir[1] * d, start[1] - dir[0] * d];
        if distance_to_path(a, &line) <= distance_to_path(b, &line) {
            a
        } else {
            b
        }
    };
    let (e1, e2) = (end_of(din), end_of(dout));
    let arc = d * turn.abs();
    if (e1[0] - e2[0]).hypot(e1[1] - e2[1]) < crate::geometry::geom::NEAR
        || distance_to_path(e1, &line) > d * 0.05 + 1e-3
        || distance_to_path(e2, &line) > d * 0.05 + 1e-3
    {
        return;
    }
    // Both ends are as near the start: on two copies of one shape (the 80 cm plates' accessory
    // holes, 200 mm apart) a saved job starts one at each end, so the choice can't be told.
    for (first, second) in [(e1, e2), (e2, e1)] {
        let mut trial = pts.clone();
        start_loop_near_point(&mut trial, first);
        if distance_along_to(&trial, second) <= arc * 1.5 + d * 0.05 {
            *pts = trial;
            return;
        }
    }
}

/// How far along a closed loop, from its start, its point nearest `q` is.
fn distance_along_to(pts: &[P], q: P) -> f64 {
    let n = pts.len();
    let (mut run, mut best) = (0.0, (f64::MAX, 0.0));
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (len * len).max(1e-18)).clamp(0.0, 1.0);
        let off = (a[0] + dx * t - q[0]).hypot(a[1] + dy * t - q[1]);
        if off < best.0 {
            best = (off, run + len * t);
        }
        run += len;
    }
    best.1
}

/// A point on the box around a shape, counted round from the top left.
pub(in crate::cam::toolpath) fn spot_on_box(pts: &[P], place: u8) -> Option<P> {
    let (lo, hi) = bbox([&Path::closed(pts.to_vec())])?;
    let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    Some(
        [[lo[0], hi[1]], [mx, hi[1]], [hi[0], hi[1]], [hi[0], my], [hi[0], lo[1]], [mx, lo[1]], [lo[0], lo[1]], [lo[0], my]]
            [place.min(7) as usize],
    )
}

/// An open line starts from whichever end is nearer the chosen point.
pub(in crate::cam::toolpath) fn start_line_at(pts: &mut [P], place: u8) {
    let Some(target) = spot_on_box(pts, place) else { return };
    let far = |p: P| (p[0] - target[0]).hypot(p[1] - target[1]);
    if far(pts[pts.len() - 1]) < far(pts[0]) {
        pts.reverse();
    }
}
