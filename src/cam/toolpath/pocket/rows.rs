//! Raster rows: where they lie, their stretches inside the pocket, and cutting them back and forth.

use super::edge::Edge;
use super::rings::Rings;
use super::types::Pass;
use super::*;

/// How much short of the distance from the walls raster rows may go, in cells of the pocket's distance
/// grid: half a cell (0.025 mm for a 3.175 mm tool), which matches saved jobs' rows and lifts.
const RASTER_TOLERANCE_CELLS: f64 = 0.5;

/// How far past the corners of what's being cleared a pocket's rows reach.
const POCKET_ROW_REACH: f64 = 1.05;

/// One depth of a pocket cleared in rows: the rows over the pocket's own outline, a second set
/// across them when asked for, and the pass round the wall before or after them. `bounds`: the
/// box round the pocket's shapes.
pub(super) fn raster_pass(e: &mut Emit, rings: &Rings, pass: Pass, bounds: (P, P)) {
    let (op, field, radius, step, exact) = (rings.op, rings.field, rings.radius, rings.step, rings.exact);
    let (z, previous) = (pass.z, pass.from);
    let (lo, hi) = bounds;
    if op.profile_pass == ProfilePass::First {
        rings.ring(e, radius, Pass { z, from: previous });
    }
    // An outline pass cleans up after the rows, so they can stop short of it.
    let extra = if op.profile_pass == ProfilePass::None { 0.0 } else { op.raster_allowance.abs() };
    let clear = radius + extra;
    // The rows' box is this pocket's own outline offset by that much, checked against saved jobs pocket by pocket.
    // Exact offsets when every shape is closed, as for the rings: the rows then end right
    // on the outline they are clipped to.
    let offset: Vec<Path> = if exact.is_some() {
        area_contours(field, clear, toolpath_tolerance(op), exact).into_iter().map(Path::closed).collect()
    } else {
        field.contours(clear).into_iter().map(Path::closed).collect()
    };
    let rows_exact = exact.is_some();
    let (box_lo, box_hi) = bbox(&offset).unwrap_or(([lo[0] + clear, lo[1] + clear], [hi[0] - clear, hi[1] - clear]));
    let rows = pocket_rows(box_lo, box_hi, op.raster_angle, step);
    // Rows may come short of the full distance by a hair, as the offset is made by the distance
    // less its tolerance: a row that just touches the edge is still cut, as in saved jobs.
    let reach = clear - field.cell * RASTER_TOLERANCE_CELLS;
    let edges: Vec<Vec<P>> = offset.iter().map(|p| p.pts.clone()).collect();
    let ramp = (op.ramp && op.ramp_distance > 0.0).then_some((previous, op.ramp_distance));
    cut_rows(e, rows, field.cell, z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
    // A second set of rows across the first, in the same box, added after them (the rows at
    // the angle + 90 degrees join the first set).
    if op.raster_second {
        let across = pocket_rows(box_lo, box_hi, op.raster_angle + 90.0, step);
        cut_rows(e, across, field.cell, z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
    }
    if op.profile_pass == ProfilePass::Last {
        rings.ring(e, radius, Pass { z, from: z });
    }
}

/// One straight line of a raster: start, direction and length.
pub(in crate::cam::toolpath) fn scan_rows(lo: P, hi: P, angle: f64, step: f64) -> Vec<(P, P, f64)> {
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let reach = (hi[0] - lo[0]).hypot(hi[1] - lo[1]) / 2.0;
    let (s, k) = angle.to_radians().sin_cos();
    let (dir, normal) = ([k, s], [-s, k]);
    let mut rows = Vec::new();
    let mut v = -reach;
    while v <= reach + crate::geometry::geom::SAME {
        let start = [c[0] + normal[0] * v - dir[0] * reach, c[1] + normal[1] * v - dir[1] * reach];
        rows.push((start, dir, reach * 2.0));
        v += step.max(1e-5);
    }
    rows
}

/// A pocket's rows: a grid over everything the toolpath clears, reaching a little past its corners
/// whatever the angle, with the first row beyond them.
pub(in crate::cam::toolpath) fn pocket_rows(lo: P, hi: P, angle: f64, step: f64) -> Vec<(P, P, f64)> {
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let reach = (hi[0] - c[0]).hypot(hi[1] - c[1]) * POCKET_ROW_REACH;
    let (s, k) = angle.to_radians().sin_cos();
    let (dir, normal) = ([k, s], [-s, k]);
    let step = step.max(1e-5);
    // Each row runs down the middle of a band one stepover wide, so the first is half a step in.
    let first = -reach + step / 2.0;
    let start = [c[0] + first * normal[0] - reach * dir[0], c[1] + first * normal[1] - reach * dir[1]];
    (0..=((reach * 2.0 / step) as usize))
        .map(|i| ([start[0] + normal[0] * step * i as f64, start[1] + normal[1] * step * i as f64], dir, reach * 2.0))
        .collect()
}

/// The stretches of a raster row for which `inside` holds.
pub(in crate::cam::toolpath) fn row_spans(row: (P, P, f64), sample: f64, inside: &dyn Fn(f64, f64) -> bool) -> Vec<(P, P)> {
    let (start, dir, len) = row;
    let at = |u: f64| [start[0] + dir[0] * u, start[1] + dir[1] * u];
    let mut spans = Vec::new();
    let mut from: Option<f64> = None;
    let mut u = 0.0;
    while u <= len {
        let p = at(u);
        match (inside(p[0], p[1]), from) {
            (true, None) => from = Some(u),
            (false, Some(a)) => {
                spans.push((at(a), at(u - sample)));
                from = None;
            }
            _ => {}
        }
        u += sample;
    }
    if let Some(a) = from {
        spans.push((at(a), at(len)));
    }
    spans
}

/// Cuts every row back and forth at height `z`.
/// With `ramp` (the height the pass starts from, and the ramp's length), each region is entered
/// down a slope along its first row and back, instead of straight down.
// Hatching calls this from another file with these same arguments, each one thing about the rows: they stay apart.
#[allow(clippy::too_many_arguments)]
pub(in crate::cam::toolpath) fn cut_rows(
    e: &mut Emit,
    rows: Vec<(P, P, f64)>,
    sample: f64,
    z: f64,
    edges: &[Vec<P>],
    inside: &dyn Fn(f64, f64) -> bool,
    exact: bool,
    ramp: Option<(f64, f64)>,
) {
    // The stretches of each row, in the row's own direction: where it crosses the edges when
    // these are exact offsets, else sampled.
    let rows: Vec<Vec<(P, P)>> =
        rows.into_iter().map(|row| if exact { row_spans_exact(row, edges) } else { row_spans(row, sample, inside) }).collect();
    let edge = Edge::new(edges, rows.iter().flatten().flat_map(|(a, b)| [*a, *b]), 2.0 * sample);
    let mut done: Vec<Vec<bool>> = rows.iter().map(|r| vec![false; r.len()]).collect();
    let mut forward = true;
    let mut down = false;
    // Region by region (the rows are sorted into regions, each cut whole): start at the first
    // stretch not cut yet, then keep going to the stretch of
    // the next row the edge leads to, and lift only to start the next region.
    while let Some((mut r, mut k)) = (0..rows.len()).find_map(|r| done[r].iter().position(|d| !d).map(|k| (r, k))) {
        let (a, b) = rows[r][k];
        let (mut from, mut to) = if forward { (a, b) } else { (b, a) };
        let mut walk: Option<Vec<P>> = None;
        loop {
            enter_stretch(e, walk.take().filter(|_| down), (from, to), z, ramp);
            e.feed(to[0], to[1], z);
            done[r][k] = true;
            down = true;
            forward = !forward;
            let Some((j, s, t, w)) = next_stretch(&rows, &done, &edge, r, to) else { break };
            r += 1;
            k = j;
            from = s;
            to = t;
            walk = Some(w);
        }
    }
    e.retract();
}

/// Brings the tool to the start of a row's stretch at height `z`: round the edge (`along`) from
/// the stretch before, or else down to it, by a slope along the stretch when ramping.
fn enter_stretch(e: &mut Emit, along: Option<Vec<P>>, stretch: (P, P), z: f64, ramp: Option<(f64, f64)>) {
    let (from, to) = stretch;
    match along {
        Some(points) => {
            for q in points {
                e.join(q[0], q[1], z);
            }
            e.join(from[0], from[1], z);
        }
        None => match ramp {
            Some((top, distance)) if top > z + crate::geometry::geom::SAME => {
                // Down a slope toward the row's end, then back along it at depth.
                let length = (to[0] - from[0]).hypot(to[1] - from[1]);
                let share = if length > crate::geometry::geom::NIL { distance.min(length) / length } else { 0.0 };
                e.go_to(from[0], from[1], top);
                e.feed(from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share, z);
                e.feed(from[0], from[1], z);
            }
            _ => e.go_to(from[0], from[1], z),
        },
    }
}

/// The next row's stretch reached along the edge from `to`, the end of a stretch of row `r`, with
/// no other row end on the way: which stretch, its two ends in the order they are cut, and the
/// way round the edge.
fn next_stretch(rows: &[Vec<(P, P)>], done: &[Vec<bool>], edge: &Edge, r: usize, to: P) -> Option<(usize, P, P, Vec<P>)> {
    let next = rows.get(r + 1)?;
    next.iter()
        .enumerate()
        .filter(|(j, _)| !done[r + 1][*j])
        .find_map(|(j, (a, b))| [(*a, *b), (*b, *a)].into_iter().find_map(|(s, t)| edge.walk(to, s).map(|w| (j, s, t, w))))
}

/// The stretches of a row inside `loops` (even-odd), from where it crosses their sides: exact
/// to the offsets, clipped to the offset outline, where
/// samples a grid cell apart would end a row up to a cell short.
fn row_spans_exact(row: (P, P, f64), loops: &[Vec<P>]) -> Vec<(P, P)> {
    let (start, dir, len) = row;
    let across = |q: P| (q[0] - start[0]) * -dir[1] + (q[1] - start[1]) * dir[0];
    let along = |q: P| (q[0] - start[0]) * dir[0] + (q[1] - start[1]) * dir[1];
    let mut hits: Vec<f64> = Vec::new();
    for l in loops.iter().filter(|l| l.len() >= 3) {
        for k in 0..l.len() {
            let (a, b) = (l[k], l[(k + 1) % l.len()]);
            let (na, nb) = (across(a), across(b));
            if (na > 0.0) != (nb > 0.0) {
                let t = na / (na - nb);
                hits.push(along(a) + (along(b) - along(a)) * t);
            }
        }
    }
    hits.sort_by(f64::total_cmp);
    let at = |u: f64| [start[0] + dir[0] * u, start[1] + dir[1] * u];
    hits.chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (c[0].max(0.0), c[1].min(len)))
        .filter(|(u0, u1)| u1 - u0 > crate::geometry::geom::SAME)
        .map(|(u0, u1)| (at(u0), at(u1)))
        .collect()
}
