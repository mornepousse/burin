//! Rings a distance inside shapes: the loops, tidied, what is left between two of them, the spots where
//! the tool only just fits, and the square-cornered outline outside a shape.

use super::*;

/// The spacing of points along an exactly offset ring's straight stretches, in grid cells: 16, a
/// quarter of the tool (the grid is 1/64 of it). Closer gives the same cuts with more points;
/// none leaves a ring's start only at its corners, and rings stop linking.
const EXACT_RING_SPACING_CELLS: f64 = 16.0;

/// How many levels the branch into a corner is followed through for an ear.
pub(super) const EAR_LEVELS: usize = 4;

/// The least a ring turns at a corner for it to get an ear (degrees): offset arcs turn by under
/// 30 degrees a piece.
pub(super) const EAR_CORNER_DEGREES: f64 = 35.0;

/// How far a pocket's stroke along the middle may wander from a straight line and still be
/// drawn as one, in grid cells (the grid puts it a few hundredths of a millimetre either way).
pub(super) const STROKE_THIN_CELLS: f64 = 0.3;

/// The offset engine's tolerance as a share of the toolpath's.
pub(super) const OFFSET_TOLERANCE_SHARE: f64 = 0.5;
/// Pieces shorter than this share of the engine's tolerance are tidied away before offsetting.
const TIDY_SHARE: f64 = 0.01;

/// How far off a line a contour may wander and still be going back along it, as a share of the
/// grid's cell.
const BACK_TRACK_SHARE: f64 = 0.05;

/// The size of the circle cut where a place is only just as wide as the tool, as a share of the
/// tool's radius (estimated from one saved job: 0.015 mm with a 3 mm tool).
pub(super) const SNUG_CIRCLE_SHARE: f64 = 0.01;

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
pub(super) fn area_contours(field: &Field, level: f64, tolerance: f64, exact: Option<&[Vec<P>]>) -> Vec<Vec<P>> {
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
        return crate::geometry::geom::regions::shrunk(loops, level, arc_step)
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
        if lu < crate::geometry::geom::NIL || lv < crate::geometry::geom::NIL {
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
            if out.last().is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > crate::geometry::geom::NIL) {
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
pub(super) fn without_straight_points(pts: Vec<P>) -> Vec<P> {
    let n = pts.len();
    if n < 4 {
        return pts;
    }
    let on_line = |a: P, p: P, b: P| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        len > 0.0
            && ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / len < crate::geometry::geom::NEAR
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

/// A ring with an ear at each of its sharp corners: out along the middle line's branch into the
/// corner, away from the ring's inside, until the distance from the walls has dropped by `drop`,
/// and back. The branch is followed through the sharp corners of `between`, the exact offsets at
/// levels going down to the end of the ear, each the nearest to the point before; with none near,
/// the ear goes straight along the corner's bisector. The ring has the region on its left (outer
/// loops anticlockwise, holes clockwise), so a corner the region turns round is a left turn.
/// Corners turning less than `EAR_CORNER_DEGREES` are an offset arc's pieces and get none.
pub(super) fn with_corner_ears(
    ring: Vec<P>,
    drop: f64,
    between: &[Vec<Vec<P>>],
    pieces: &mut Vec<(Vec<P>, Vec<P>)>,
    reach_piece: f64,
    cell: f64,
) -> Vec<P> {
    let n = ring.len();
    if drop <= 0.0 || n < 3 {
        return ring;
    }
    let mut out = Vec::with_capacity(n + 16);
    for k in 0..n {
        let (a, p, b) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        out.push(p);
        let Some((u, v, turn)) = sharp_corner(a, p, b) else { continue };

        let half = (std::f64::consts::PI - turn) / 2.0;
        let (bx, by) = (u[0] - v[0], u[1] - v[1]);
        let bl = bx.hypot(by);
        if bl < crate::geometry::geom::SAME || half.sin() < crate::geometry::geom::NEAR {
            continue;
        }
        let reach = drop / half.sin();
        let straight = [p[0] + bx / bl * reach, p[1] + by / bl * reach];
        if wider_turn(&ring, k, 2.0 * (reach_piece - cell)) < EAR_CORNER_DEGREES.to_radians() {
            continue;
        }
        let mut way = branch_way(between, p, reach / between.len().max(1) as f64);
        if way.len() != between.len() || between.is_empty() {
            if let Some(ear) = ear_along_piece(pieces, &ring, p, reach_piece) {
                out.extend(ear);
                out.push(p);
                continue;
            }
            way = vec![straight];
        }
        out.extend(way.iter().copied());
        out.extend(way.iter().rev().skip(1).copied());
        out.push(p);
    }
    out
}

/// The corner at `p` coming from `a` and going on to `b`, when it turns left by `EAR_CORNER_DEGREES`
/// or more: the directions in and out, and the turn.
fn sharp_corner(a: P, p: P, b: P) -> Option<([f64; 2], [f64; 2], f64)> {
    let (la, lb) = ((p[0] - a[0]).hypot(p[1] - a[1]), (b[0] - p[0]).hypot(b[1] - p[1]));
    if la < crate::geometry::geom::SAME || lb < crate::geometry::geom::SAME {
        return None;
    }
    let (u, v) = ([(p[0] - a[0]) / la, (p[1] - a[1]) / la], [(b[0] - p[0]) / lb, (b[1] - p[1]) / lb]);
    let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
    (turn >= EAR_CORNER_DEGREES.to_radians()).then_some((u, v, turn))
}

/// How much the ring turns at its point `k`, taken from `span` along it before to `span` after.
/// Only at a real corner: a ring's way still turning by that much a tool's diameter before
/// and after. A step in a ragged side (a thin ring along a font's outline in the person's
/// logo in a saved job) goes on straight either side of it.
fn wider_turn(ring: &[P], k: usize, span: f64) -> f64 {
    let p = ring[k];
    let (before, after) = (point_along_ring(ring, k, true, span), point_along_ring(ring, k, false, span));
    let (wu, wv) = ([p[0] - before[0], p[1] - before[1]], [after[0] - p[0], after[1] - p[1]]);
    (wu[0] * wv[1] - wu[1] * wv[0]).atan2(wu[0] * wv[0] + wu[1] * wv[1])
}

/// The ring's point `length` along it from its point `from`, backwards with `back`: the first one that far.
fn point_along_ring(ring: &[P], from: usize, back: bool, length: f64) -> P {
    let n = ring.len();
    let (mut gone, mut k) = (0.0, from);
    loop {
        let next = if back { (k + n - 1) % n } else { (k + 1) % n };
        gone += (ring[next][0] - ring[k][0]).hypot(ring[next][1] - ring[k][1]);
        k = next;
        if gone >= length || k == from {
            return ring[k];
        }
    }
}

/// Along the branch: each level's sharp corner nearest the point before, no further than
/// the straight way's step would take it, twice over. Nothing when a level has none.
fn branch_way(between: &[Vec<Vec<P>>], p: P, each: f64) -> Vec<P> {
    let mut way: Vec<P> = Vec::new();
    let mut at = p;
    for level in between {
        let found = level
            .iter()
            .flat_map(|l| {
                let m = l.len();
                (0..m).filter(move |&j| sharp_corner(l[(j + m - 1) % m], l[j], l[(j + 1) % m]).is_some()).map(move |j| l[j])
            })
            .map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), q))
            .filter(|(d, _)| *d <= 2.0 * each)
            .min_by(|x, y| x.0.total_cmp(&y.0));
        match found {
            Some((_, q)) => {
                way.push(q);
                at = q;
            }
            None => {
                way.clear();
                break;
            }
        }
    }
    way
}

/// The branch bends too much to follow level by level: the leftover piece at this
/// corner, if there is one, is the ear, all along its middle (a corner meeting an arc
/// in the person's saved jobs: the saved ear runs 5 mm round the curve). The piece is taken out
/// of `pieces`.
fn ear_along_piece(pieces: &mut Vec<(Vec<P>, Vec<P>)>, ring: &[P], p: P, reach_piece: f64) -> Option<Vec<P>> {
    let n = ring.len();
    let found = pieces
        .iter()
        .enumerate()
        .filter_map(|(k, (_, m))| {
            m.iter().enumerate().map(|(j, q)| ((q[0] - p[0]).hypot(q[1] - p[1]), k, j)).min_by(|a, b| a.0.total_cmp(&b.0))
        })
        .filter(|(d, _, _)| *d <= reach_piece)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let (_, k, _) = found?;
    let (_, middle) = pieces.swap_remove(k);
    // Not the piece's corners on the edge of what this ring clears: those are spurs
    // off its middle, within the ring's reach already.
    let reached = |q: &P| (0..n).any(|t| crate::geometry::geom::dist2_seg(*q, ring[t], ring[(t + 1) % n]) <= reach_piece * reach_piece);
    let middle: Vec<P> = middle.into_iter().filter(|q| !reached(q)).collect();
    let m = middle.len();
    let j = (0..m)
        .min_by(|a, b| (middle[*a][0] - p[0]).hypot(middle[*a][1] - p[1]).total_cmp(&(middle[*b][0] - p[0]).hypot(middle[*b][1] - p[1])))?;
    Some((0..=m).map(|t| middle[(j + t) % m]).collect())
}

/// What lies past the reach of a ring at `level` (its level and the tool's `radius` in) and out
/// of reach of the next, at `next_level` (its region grown by the radius): each piece's outline
/// and its middle line, out and back. Slivers thinner than a grid cell are left out.
pub(super) fn leftover_pieces(
    field: &Field,
    loops: &[Vec<P>],
    level: f64,
    next_level: f64,
    radius: f64,
    tolerance: f64,
) -> Vec<(Vec<P>, Vec<P>)> {
    let engine = tolerance * OFFSET_TOLERANCE_SHARE;
    let arc = |l: f64| (8.0 * engine / l.max(field.cell)).sqrt().clamp(0.02, 0.5);
    let beyond = crate::geometry::geom::regions::shrunk(loops, level + radius, arc(level + radius));
    let inner = crate::geometry::geom::regions::shrunk(loops, next_level, arc(next_level));
    if beyond.is_empty() {
        return Vec::new();
    }
    let reached = if inner.is_empty() { Vec::new() } else { crate::geometry::geom::regions::shrunk(&inner, -radius, arc(radius)) };
    let pieces = crate::geometry::geom::regions::overlay(&beyond, &reached, i_overlay::core::overlay_rule::OverlayRule::Difference);
    let mut out = Vec::new();
    for piece in pieces {
        let Some(outline) = piece.first() else { continue };
        let n = outline.len();
        let perimeter: f64 = (0..n).map(|k| (outline[(k + 1) % n][0] - outline[k][0]).hypot(outline[(k + 1) % n][1] - outline[k][1])).sum();
        if n < 3 || signed_area(outline).abs() <= field.cell * perimeter {
            continue;
        }
        // Climbing the field can leave a small piece on its high side: what is outside the piece
        // (by more than a grid cell) is not its middle.
        let around = [Path::closed(outline.clone())];
        let inside = |q: &P| {
            inside_even_odd(around.iter(), *q)
                || (0..n).any(|k| crate::geometry::geom::dist2_seg(*q, outline[k], outline[(k + 1) % n]) <= field.cell * field.cell)
        };
        let middle: Vec<P> = middle_line_of(field, outline, true).into_iter().filter(inside).collect();
        if middle.len() < 2 {
            continue;
        }
        out.push((
            outline.clone(),
            without_repeats(crate::geometry::geom::simplify_loop(&middle, field.cell * STROKE_THIN_CELLS), field.cell),
        ));
    }
    out
}

/// Of the leftover pieces, the middles of those the next ring's path, with its ears, comes within
/// the tool's radius of somewhere but not all round.
pub(super) fn leftover_strokes(field: &Field, pieces: &[(Vec<P>, Vec<P>)], radius: f64, next: &[Vec<P>], whole: &[Vec<P>]) -> Vec<Vec<P>> {
    let segments: Vec<(P, P)> = next.iter().flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()]))).collect();
    let near_next =
        |q: P| segments.iter().any(|(a, b)| crate::geometry::geom::dist2_seg(q, *a, *b) <= (radius * 1.02 + field.cell).powi(2));
    // A whole loop the stroke along the middle before already cuts is the same piece again: the
    // same size, round the same place.
    let bounds = |l: &[P]| {
        l.iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))
    };
    let same = |a: &[P], b: &[P]| {
        let ((la, ha), (lb, hb)) = (bounds(a), bounds(b));
        (0..2).all(|k| (la[k] - lb[k]).abs() <= field.cell * 2.0 && (ha[k] - hb[k]).abs() <= field.cell * 2.0)
    };
    pieces
        .iter()
        .filter(|(outline, _)| !outline.iter().all(|q| near_next(*q)) && !whole.iter().any(|w| same(w, outline)))
        .map(|(_, middle)| middle.clone())
        .collect()
}

/// A stroke with the trips it makes twice taken out: out to a point and back, then out to the
/// same point and back again (the loop's two sides of a corner both land on the branch into it),
/// is one trip. Points within `same` count as one place.
pub(super) fn without_repeats(pts: Vec<P>, same: f64) -> Vec<P> {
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

/// The widest point of each part of the shape that is no wider than the tool but within
/// `tolerance` of it: there the first ring, a radius in, comes to nothing, yet the tool fits. The
/// grid's best point is refined on the shapes themselves.
pub(super) fn snug_spots(field: &Field, paths: &[Path], radius: f64, tolerance: f64) -> Vec<P> {
    let (nx, ny, cell) = (field.nx, field.ny, field.cell);
    let exact = |q: P| -> f64 {
        if field.sample(q[0], q[1]) <= 0.0 {
            return -1.0;
        }
        paths.iter().filter(|p| p.closed).map(|p| distance_to_path(q, p)).fold(f64::MAX, f64::min)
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
pub(super) fn stays_clear(route: &[P], paths: &[Path], radius: f64) -> bool {
    let n = route.len();
    (0..n).all(|i| {
        let (a, b) = (route[i], route[(i + 1) % n]);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (radius / 4.0).max(crate::geometry::geom::NEAR)).ceil() as usize).clamp(1, 200);
        (0..steps).all(|k| {
            let t = k as f64 / steps as f64;
            let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            paths.iter().all(|p| distance_to_path(q, p) >= radius * 0.999) && !inside_even_odd(paths, q)
        })
    })
}

/// An outline `d` outside a closed shape whose corners stay square, not rounded by the tool.
pub(super) fn sharp_offset(path: &Path, d: f64) -> Vec<P> {
    let mut pts = path.pts.clone();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (la, lb) = (
            (p[0] - a[0]).hypot(p[1] - a[1]).max(crate::geometry::geom::NIL),
            (b[0] - p[0]).hypot(b[1] - p[1]).max(crate::geometry::geom::NIL),
        );
        // Outward is to the right when going anticlockwise.
        let (n1, n2) = ([(p[1] - a[1]) / la, -(p[0] - a[0]) / la], [(b[1] - p[1]) / lb, -(b[0] - p[0]) / lb]);
        let (mx, my) = (n1[0] + n2[0], n1[1] + n2[1]);
        let len = mx.hypot(my).max(crate::geometry::geom::NIL);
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
