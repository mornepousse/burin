//! The rings themselves: contours of the distance grid or exact offsets, tidied of short pieces,
//! back tracks, straight points and repeats.

use super::*;

/// A pocket's rings at `level`, as exact offsets make them: the outside
/// geometry engine works to half the toolpath's tolerance (`× 0.5`),
/// after each contour is tidied of pieces shorter than 1% of that
/// (a piece's ends merged into its neighbours, over and over while any is removed and two or more
/// are left; a contour that is one whole circle is left as it is). Where the shape is exactly twice
/// the level wide, the offset has no width and gives nothing. The distance grid's contour runs out
/// along such a ridge and back the same way; those runs are taken out, and a loop thinner than
/// the engine's tolerance (mean half-width, area over perimeter) is dropped. Seen in the person's
/// islands job: two bars 30 mm high joined by a 7 mm neck, the ring at 15 mm in is only the bump
/// at the neck (x 149 to 156), not the whole middle line of each bar.
pub(in crate::toolpath) fn area_contours(field: &Field, level: f64, tolerance: f64, exact: Option<&[Vec<P>]>) -> Vec<Vec<P>> {
    // Shapes all closed: offset them exactly, so the corners
    // where two offsets meet are sharp where the grid would round them off (the person's islands
    // job: a ring meeting the offset of a round island at 7.6 degrees, 0.65 mm along the line short
    // on the grid). The arcs are drawn within the engine's tolerance; points are put a quarter of
    // a tool apart along straight stretches, so a ring can be started near the tool anywhere.
    if let Some(loops) = exact {
        // Further in than any point of the shape, nothing is left; found out from the grid, as
        // offsetting a loop past its own middle tangles it and takes a hundred times as long.
        let deepest = field.d.iter().copied().fold(f32::MIN, f32::max) as f64;
        if level > deepest + 2.0 * field.cell {
            return Vec::new();
        }
        let engine = tolerance * OFFSET_TOLERANCE_SHARE;
        let arc_step = (8.0 * engine / level.max(field.cell)).sqrt().clamp(0.02, 0.5);
        return burin_geometry::geom::regions::shrunk(loops, level, arc_step)
            .into_iter()
            .map(|r| densify_loop(&r, field.cell * EXACT_RING_SPACING_CELLS))
            .collect();
    }
    let engine = tolerance * OFFSET_TOLERANCE_SHARE;
    let tidy = engine * TIDY_SHARE;
    let tol = field.cell * BACK_TRACK_SHARE;
    let thinnest = tol.max(engine);
    field
        .contours(level)
        .into_iter()
        .map(|l| without_short_pieces(without_back_tracks(l, tol), tidy))
        .filter(|l| {
            let n = l.len();
            let perimeter: f64 = (0..n).map(|k| (l[(k + 1) % n][0] - l[k][0]).hypot(l[(k + 1) % n][1] - l[k][1])).sum();
            n >= 3 && signed_area(l).abs() > thinnest * perimeter
        })
        .collect()
}

/// A closed loop with points put in along its pieces, no further apart than `step`.
fn densify_loop(l: &[P], step: f64) -> Vec<P> {
    let n = l.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (l[k], l[(k + 1) % n]);
        let m = (((b[0] - a[0]).hypot(b[1] - a[1]) / step).ceil() as usize).max(1);
        for i in 0..m {
            let t = i as f64 / m as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// A closed loop with its pieces shorter than `shortest` taken out, as a contour is
/// tidied: each such piece's ends are merged, again and again while any goes and at least three
/// points are left.
fn without_short_pieces(mut l: Vec<P>, shortest: f64) -> Vec<P> {
    loop {
        let n = l.len();
        if n <= 3 {
            return l;
        }
        let Some(k) = (0..n).find(|&k| (l[(k + 1) % n][0] - l[k][0]).hypot(l[(k + 1) % n][1] - l[k][1]) < shortest) else { return l };
        l.remove((k + 1) % n);
    }
}

/// A closed loop with the stretches where it goes out and comes straight back taken out: a point
/// where the way turns right round (within `tol`) goes, again and again, all the way round.
fn without_back_tracks(l: Vec<P>, tol: f64) -> Vec<P> {
    let back = |a: P, p: P, b: P| {
        let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu < burin_geometry::geom::NIL || lv < burin_geometry::geom::NIL {
            return true;
        }
        (u[0] * v[1] - u[1] * v[0]).abs() <= tol * lu.max(lv) && u[0] * v[0] + u[1] * v[1] < 0.0
    };
    let pass = |pts: Vec<P>| -> Vec<P> {
        let mut out: Vec<P> = Vec::with_capacity(pts.len());
        for p in pts {
            while out.len() >= 2 && back(out[out.len() - 2], out[out.len() - 1], p) {
                out.pop();
            }
            if out.last().is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > burin_geometry::geom::NIL) {
                out.push(p);
            }
        }
        out
    };
    // Twice, the second time from halfway round, so a run across the loop's start goes too.
    let mut once = pass(l);
    let half = once.len() / 2;
    once.rotate_left(half);
    let mut out = pass(once);
    // The joint where it closes.
    while out.len() >= 3 && back(out[out.len() - 1], out[0], out[1]) {
        out.remove(0);
    }
    while out.len() >= 3 && back(out[out.len() - 2], out[out.len() - 1], out[0]) {
        out.pop();
    }
    out
}

/// A closed loop without the points that lie on the straight line through their neighbours
/// (within a millionth of a millimetre), its first point kept.
pub(in crate::toolpath) fn without_straight_points(pts: Vec<P>) -> Vec<P> {
    let n = pts.len();
    if n < 4 {
        return pts;
    }
    let on_line = |a: P, p: P, b: P| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        len > 0.0
            && ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / len < burin_geometry::geom::NEAR
            && (p[0] - a[0]) * (b[0] - p[0]) + (p[1] - a[1]) * (b[1] - p[1]) >= 0.0
    };
    let mut out = vec![pts[0]];
    for k in 1..n {
        // `out` starts with the first point, so it is never empty.
        if !on_line(*out.last().unwrap(), pts[k], pts[(k + 1) % n]) {
            out.push(pts[k]);
        }
    }
    out
}

/// A stroke with the trips it makes twice taken out: out to a point and back, then out to the
/// same point and back again (the loop's two sides of a corner both land on the branch into it),
/// is one trip. Points within `same` count as one place.
pub(in crate::toolpath) fn without_repeats(pts: Vec<P>, same: f64) -> Vec<P> {
    let near = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]) <= same;
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    for p in pts {
        // Here again where the tool was two points ago, having just gone out and back: the trip
        // out and back is done again from here, so the last two points go.
        let n = out.len();
        if n >= 3 && near(p, out[n - 2]) && near(out[n - 1], out[n - 3]) {
            out.truncate(n - 1);
            continue;
        }
        if out.last().is_none_or(|q| !near(*q, p)) {
            out.push(p);
        }
    }
    out
}
