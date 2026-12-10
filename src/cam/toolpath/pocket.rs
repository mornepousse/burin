//! Pockets: offset rings, raster rows, adaptive clearing, and what is left after them.

use super::*;

/// One straight line of a raster: start, direction and length.
pub(super) fn scan_rows(lo: P, hi: P, angle: f64, step: f64) -> Vec<(P, P, f64)> {
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let reach = (hi[0] - lo[0]).hypot(hi[1] - lo[1]) / 2.0;
    let (s, k) = angle.to_radians().sin_cos();
    let (dir, normal) = ([k, s], [-s, k]);
    let mut rows = Vec::new();
    let mut v = -reach;
    while v <= reach + crate::geom::SAME {
        let start = [c[0] + normal[0] * v - dir[0] * reach, c[1] + normal[1] * v - dir[1] * reach];
        rows.push((start, dir, reach * 2.0));
        v += step.max(1e-5);
    }
    rows
}

/// A pocket's rows: a grid over everything the toolpath clears, reaching a little past its corners
/// whatever the angle, with the first row beyond them.
pub(super) fn pocket_rows(lo: P, hi: P, angle: f64, step: f64) -> Vec<(P, P, f64)> {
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

/// How much short of the distance from the walls raster rows may go, in cells of the pocket's distance
/// grid: half a cell (0.025 mm for a 3.175 mm tool), which matches saved jobs' rows and lifts.
pub(super) const RASTER_TOLERANCE_CELLS: f64 = 0.5;

/// How far past the corners of what's being cleared a pocket's rows reach.
pub(super) const POCKET_ROW_REACH: f64 = 1.05;

/// The stretches of a raster row for which `inside` holds.
pub(super) fn row_spans(row: (P, P, f64), sample: f64, inside: &dyn Fn(f64, f64) -> bool) -> Vec<(P, P)> {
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

/// The stretches of a row inside `loops` (even-odd), from where it crosses their sides: exact
/// to the offsets, clipped to the offset outline, where
/// samples a grid cell apart would end a row up to a cell short.
pub(super) fn row_spans_exact(row: (P, P, f64), loops: &[Vec<P>]) -> Vec<(P, P)> {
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
        .filter(|(u0, u1)| u1 - u0 > crate::geom::SAME)
        .map(|(u0, u1)| (at(u0), at(u1)))
        .collect()
}

/// Cuts every row back and forth at height `z`.
/// With `ramp` (the height the pass starts from, and the ramp's length), each region is entered
/// down a slope along its first row and back, instead of straight down.
// Hatching calls this from another file with these same arguments, each one thing about the rows: they stay apart.
#[allow(clippy::too_many_arguments)]
pub(super) fn cut_rows(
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
            match walk.take() {
                Some(points) if down => {
                    for q in points {
                        e.join(q[0], q[1], z);
                    }
                    e.join(from[0], from[1], z);
                }
                _ => match ramp {
                    Some((top, distance)) if top > z + crate::geom::SAME => {
                        // Down a slope toward the row's end, then back along it at depth.
                        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
                        let share = if length > crate::geom::NIL { distance.min(length) / length } else { 0.0 };
                        e.go_to(from[0], from[1], top);
                        e.feed(from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share, z);
                        e.feed(from[0], from[1], z);
                    }
                    _ => e.go_to(from[0], from[1], z),
                },
            }
            e.feed(to[0], to[1], z);
            done[r][k] = true;
            down = true;
            forward = !forward;
            // The next row's stretch reached along the edge from here, with no other row end on the way.
            let Some(next) = rows.get(r + 1) else { break };
            let found = next
                .iter()
                .enumerate()
                .filter(|(j, _)| !done[r + 1][*j])
                .find_map(|(j, (a, b))| [(*a, *b), (*b, *a)].into_iter().find_map(|(s, t)| edge.walk(to, s).map(|w| (j, s, t, w))));
            let Some((j, s, t, w)) = found else { break };
            r += 1;
            k = j;
            from = s;
            to = t;
            walk = Some(w);
        }
    }
    e.retract();
}

/// The outlines raster rows end on, with where each row end sits along them, for going from one
/// row to the next along the edge.
pub(super) struct Edge<'a> {
    loops: &'a [Vec<P>],
    /// Each loop's length, and its points' distance along it from its first point.
    lengths: Vec<(f64, Vec<f64>)>,
    /// Row ends that sit on an outline: which one, and how far along.
    ends: Vec<(usize, f64)>,
    near: f64,
}

impl<'a> Edge<'a> {
    fn new(loops: &'a [Vec<P>], ends: impl Iterator<Item = P>, near: f64) -> Self {
        let lengths = loops
            .iter()
            .map(|l| {
                let mut along = Vec::with_capacity(l.len());
                let mut total = 0.0;
                for (i, p) in l.iter().enumerate() {
                    along.push(total);
                    let q = l[(i + 1) % l.len()];
                    total += (q[0] - p[0]).hypot(q[1] - p[1]);
                }
                (total, along)
            })
            .collect();
        let mut edge = Self { loops, lengths, ends: Vec::new(), near };
        edge.ends = ends.filter_map(|p| edge.place(p)).collect();
        edge
    }

    /// Which outline a point is on, within reach, and how far along it.
    fn place(&self, p: P) -> Option<(usize, f64)> {
        let mut best: Option<(f64, usize, f64)> = None;
        for (k, l) in self.loops.iter().enumerate() {
            if l.len() < 2 {
                continue;
            }
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let d = (a[0] + dx * t - p[0]).hypot(a[1] + dy * t - p[1]);
                if best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, k, self.lengths[k].1[i] + t * len2.sqrt()));
                }
            }
        }
        best.filter(|(d, _, _)| *d <= self.near).map(|(_, k, s)| (k, s))
    }

    /// The corners of the outline met going from one row end to the next the shorter way that has
    /// no other row end on it, or None when both ways do or the two aren't on one outline.
    fn walk(&self, from: P, to: P) -> Option<Vec<P>> {
        let (k, a) = self.place(from)?;
        let (k2, b) = self.place(to)?;
        if k != k2 {
            return None;
        }
        let (total, along) = &self.lengths[k];
        let tiny = (self.near * 0.01).max(crate::geom::SAME);
        // How far along from `a` going forward, round the loop.
        let ahead = |s: f64| (s - a).rem_euclid(*total);
        let forward_len = ahead(b);
        let backward_len = *total - forward_len;
        let clear = |forward: bool| {
            self.ends.iter().filter(|(kk, _)| *kk == k).all(|(_, s)| {
                let d = if forward { ahead(*s) } else { (*total - ahead(*s)).rem_euclid(*total) };
                let len = if forward { forward_len } else { backward_len };
                d <= tiny || d >= len - tiny
            })
        };
        let mut ways = [(forward_len, true), (backward_len, false)];
        ways.sort_by(|x, y| x.0.total_cmp(&y.0));
        let (_, forward) = *ways.iter().find(|(_, f)| clear(*f))?;
        let l = &self.loops[k];
        let n = l.len();
        let mut corners: Vec<(f64, P)> = (0..n)
            .map(|i| {
                let d = if forward { ahead(along[i]) } else { (*total - ahead(along[i])).rem_euclid(*total) };
                (d, l[i])
            })
            .filter(|(d, _)| *d > tiny && *d < if forward { forward_len } else { backward_len } - tiny)
            .collect();
        corners.sort_by(|x, y| x.0.total_cmp(&y.0));
        Some(corners.into_iter().map(|(_, p)| p).collect())
    }
}

/// How far, in stepovers, the next ring's start may be for the tool to go straight there
/// whatever lies between (the distance under the stepover times 1.001).
pub const RING_LINK_STEPS: f64 = 1.001;

/// An innermost pocket ring smaller than this share of the tool's diameter, across its widest, is
/// left to the passes around it. Burin's choice: its distance grid made such specks where a
/// stroke's middle just touches a level. Its rings now come from exact offsets,
/// which keep a real small ring: a round pocket's last ring is a circle of a few tenths at its
/// middle (the saved lock pockets: 0.21 mm). So only true specks, under 2% of the tool, are left
/// (it was 25%: those circles went uncut).
pub const TINY_RING_SHARE: f64 = 0.02;

/// A loop just inside an outline drawn onto the shape's middle line: each point climbs straight
/// in, away from the outline, and stops where its way turns, on the middle line, so the points
/// near a corner land along the line into that corner instead of sliding on to the deepest part.
pub(super) fn onto_middle_line(field: &Field, ring: &[P]) -> Vec<P> {
    middle_line_of(field, ring, false)
}

/// The same, with `keep_sharp`: the loop's sharp corners (turning `EAR_CORNER_DEGREES` or more)
/// stay where they are. An exact offset's sharp corners lie on the middle line already, at the
/// ends of its branches; climbing from there runs up the branch and leaves its end uncut.
pub(super) fn middle_line_of(field: &Field, ring: &[P], keep_sharp: bool) -> Vec<P> {
    let h = field.cell * 0.5;
    let grad = |q: P| {
        let gx = field.sample(q[0] + h, q[1]) - field.sample(q[0] - h, q[1]);
        let gy = field.sample(q[0], q[1] + h) - field.sample(q[0], q[1] - h);
        let len = gx.hypot(gy);
        if len > crate::geom::NIL {
            [gx / len, gy / len]
        } else {
            [0.0, 0.0]
        }
    };
    let pace = field.cell * 0.25;
    let turned = MIDDLE_TURN_DEGREES.to_radians().cos();
    // A point every grid cell along the loop: a long straight side has none between its ends.
    let m = ring.len();
    let sharp = |k: usize| {
        let (a, p, b) = (ring[(k + m - 1) % m], ring[k], ring[(k + 1) % m]);
        let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
        keep_sharp
            && u[0].hypot(u[1]) > crate::geom::SAME
            && v[0].hypot(v[1]) > crate::geom::SAME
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
    let mut out: Vec<P> = Vec::with_capacity(dense.len());
    for &(p, stays) in &dense {
        if stays {
            out.push(p);
            continue;
        }
        let start = grad(p);
        let (mut q, mut v) = (p, field.sample(p[0], p[1]));
        for _ in 0..1_000_000 {
            let g = grad(q);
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
        if out.last().is_none_or(|l: &P| (l[0] - q[0]).hypot(l[1] - q[1]) > field.cell * 0.5) {
            out.push(q);
        }
    }
    while out.len() < 2 {
        out.push(out.last().copied().unwrap_or(ring[0]));
    }
    out
}

/// How far the way in may turn before a point counts as on the middle line.
pub(super) const MIDDLE_TURN_DEGREES: f64 = 25.0;

/// Whether the field is higher inside this level's loop than on it: a loop round a part of the
/// pocket, not round a hole in it.
pub(super) fn encloses_higher(field: &Field, ring: &[P], level: f64) -> bool {
    let (a, b) = (ring[0], ring[1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(crate::geom::NIL);
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let d = field.cell * 0.5;
    let around = [Path::closed(ring.to_vec())];
    [1.0, -1.0]
        .iter()
        .map(|s| [mid[0] - dy / len * d * s, mid[1] + dx / len * d * s])
        .find(|q| inside_even_odd(around.iter(), *q))
        .is_some_and(|q| field.sample(q[0], q[1]) > level)
}

/// How much of the way on, in stepovers, is left out at each end when looking for crossings
/// (the stepover times 0.01).
pub const RING_LINK_TRIM: f64 = 0.01;

/// When a pocket's next ring may go on from the one before without lifting.
#[derive(Clone, Copy, Debug)]
pub(super) enum Link {
    No,
    /// Only when its start is within 1.001 stepovers. Rings of one level aren't linked,
    /// but exact offsets don't split where a ring merely pinches, as Burin's grid can: a start that
    /// close is that pinch, not another branch.
    Near,
    /// Within 1.001 stepovers, or further when the straight way crosses no ring.
    Clear,
}

/// Whether the straight way from `a` to `b` crosses one of these loops anywhere but at its ends.
pub(super) fn crosses_rings(a: P, b: P, loops: &[&[P]], trim: f64) -> bool {
    let r = [b[0] - a[0], b[1] - a[1]];
    let len = r[0].hypot(r[1]);
    if len < crate::geom::SAME {
        return false;
    }
    // The ends lie on rings themselves: crossings this close to them don't count. The way
    // is shortened by 1% of the stepover at each end.
    let end = (trim.max(crate::geom::NEAR) / len).max(crate::geom::NEAR);
    loops.iter().any(|l| {
        (0..l.len()).any(|i| {
            let (c, d) = (l[i], l[(i + 1) % l.len()]);
            let s = [d[0] - c[0], d[1] - c[1]];
            let den = r[0] * s[1] - r[1] * s[0];
            if den.abs() < crate::geom::NIL {
                return false;
            }
            let q = [c[0] - a[0], c[1] - a[1]];
            let t = (q[0] * s[1] - q[1] * s[0]) / den;
            let u = (q[0] * r[1] - q[1] * r[0]) / den;
            t > end && t < 1.0 - end && (0.0..=1.0).contains(&u)
        })
    })
}

pub(super) fn step_of(op: &Op) -> f64 {
    if op.stepover > 0.0 {
        op.stepover
    } else {
        (op.tool.dia * op.tool.stepover).max(1e-4)
    }
}

/// Clears each separate pocket in turn, every one on a grid fitting just that pocket.
pub(super) fn pocket(e: &mut Emit, op: &Op) {
    // A pocket's rings grow from its walls and around its islands until they meet, so shapes one
    // inside the other stay together, however far apart.
    let mut sets = regions(&op.paths, 2.0 * op.tool.dia, true);
    if let Some(choices) = op.order_choices {
        let shapes: Vec<(Vec<P>, bool)> = sets.iter().map(|set| (op.paths[set[0]].pts.clone(), true)).collect();
        let mut ordered: Vec<Vec<usize>> = Vec::with_capacity(sets.len());
        for i in sequence_order(&shapes, wanted_order(op, choices), e.last()) {
            ordered.push(std::mem::take(&mut sets[i]));
        }
        sets = ordered;
    } else {
        let at = e.last();
        let far = |set: &Vec<usize>| {
            let shapes: Vec<&Path> = set.iter().map(|i| &op.paths[*i]).collect();
            bbox(shapes).map_or(f64::MAX, |(lo, hi)| ((lo[0] + hi[0]) / 2.0 - at[0]).hypot((lo[1] + hi[1]) / 2.0 - at[1]))
        };
        if op.order != Order::AsDrawn {
            sets.sort_by(|a, b| far(a).total_cmp(&far(b)));
        }
    }
    for set in sets {
        let mut one = op.clone();
        one.paths = set.iter().map(|i| op.paths[*i].clone()).collect();
        pocket_set(e, &one);
    }
}

/// What's ticked, or only the order of selection when that's what the form asks for.
pub(super) fn wanted_order(op: &Op, choices: OrderChoices) -> OrderChoices {
    if op.order == Order::AsDrawn && !choices.selection {
        return OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    }
    choices
}

pub(super) fn pocket_set(e: &mut Emit, op: &Op) {
    let radius = op.tool.dia / 2.0 + op.allowance;
    let step = step_of(op);
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, op.tool.dia / 64.0) else { return };
    let exact_loops: Option<Vec<Vec<P>>> = op.paths.iter().all(|p| p.closed).then(|| op.paths.iter().map(|p| p.pts.clone()).collect());
    let exact = exact_loops.as_deref();
    let zs = depths(op);
    // Places only just as wide as the tool, a hole of its own diameter say, where the first ring
    // shrinks to nothing: they are still cut (the widest
    // point is tested against the radius less the tolerance).
    let snug = if op.rest_only { Vec::new() } else { snug_spots(&field, &op.paths, radius, toolpath_tolerance(op)) };
    // The field was built, so there are closed shapes and a box round them.
    let (lo, hi) = bbox(&op.paths).unwrap();
    let rings = Rings { op, field: &field, step, radius, exact };
    let mut previous = -op.start_depth;
    let cut_from = e.moves.len();
    let mut spots: Option<Vec<P>> = None;
    let mut adaptive: Option<Vec<(Vec<P>, bool)>> = None;
    // With ramping on, where an adaptive pocket's first cut comes down and how wide a helix fits there.
    let entry = (op.adaptive && op.ramp && !op.rest_only).then(|| adaptive_helix(&field, &op.paths, op.tool.dia / 2.0, radius));
    for z in &zs {
        let depth_from = e.moves.len();
        if op.rest_only {
            rings.ring(e, radius, Pass { z: *z, from: previous });
            // Then what the larger tool couldn't reach: corners and slots too narrow for it, as
            // other CAM programs' rest machining does. Both tools are worked out in one go.
            if let Some(big) = &op.last_clearance() {
                let big_r = big.dia / 2.0;
                let rest = spots.get_or_insert_with(|| {
                    leftovers_after(
                        &field,
                        op.tool.dia / 2.0,
                        radius,
                        op.allowance,
                        &e.moves[cut_from..],
                        Some((big_r, big_r + op.allowance)),
                    )
                });
                e.retract();
                cut_spots(e, rest, *z, &field, radius);
            }
        } else if op.adaptive {
            let helix = entry.map_or(0.0, |(_, r)| r);
            // A cut may come nearer a wall than asked by half the tolerance, as the pass round the wall does.
            let walls = (op.paths.as_slice(), toolpath_tolerance(op) * ADAPTIVE_WALL_SHARE);
            let paths = adaptive.get_or_insert_with(|| adaptive_paths(&field, walls, op.tool.dia / 2.0, radius, step, op.climb, entry));
            for (k, (pts, stay_down)) in paths.iter().enumerate() {
                let Some(first) = pts.first() else { continue };
                if k == 0 && helix > field.cell {
                    // The first cut then comes down in that helix rather than straight.
                    helix_down(e, op, *first, helix, previous, *z);
                } else if *stay_down && k > 0 && (e.last()[2] - *z).abs() < crate::geom::SAME {
                    e.join(first[0], first[1], *z);
                } else {
                    e.go_to(first[0], first[1], *z);
                }
                for p in &pts[1..] {
                    e.feed(p[0], p[1], *z);
                }
            }
            // A last pass round the wall leaves it clean.
            rings.ring(e, radius, Pass { z: *z, from: *z });
        } else if op.raster {
            if op.profile_pass == ProfilePass::First {
                rings.ring(e, radius, Pass { z: *z, from: previous });
            }
            // An outline pass cleans up after the rows, so they can stop short of it.
            let extra = if op.profile_pass == ProfilePass::None { 0.0 } else { op.raster_allowance.abs() };
            let clear = radius + extra;
            // The rows' box is this pocket's own outline offset by that much, checked against saved jobs pocket by pocket.
            // Exact offsets when every shape is closed, as for the rings: the rows then end right
            // on the outline they are clipped to.
            let offset: Vec<Path> = if exact.is_some() {
                area_contours(&field, clear, toolpath_tolerance(op), exact).into_iter().map(Path::closed).collect()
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
            cut_rows(e, rows, field.cell, *z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
            // A second set of rows across the first, in the same box, added after them (the rows at
            // the angle + 90 degrees join the first set).
            if op.raster_second {
                let across = pocket_rows(box_lo, box_hi, op.raster_angle + 90.0, step);
                cut_rows(e, across, field.cell, *z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
            }
            if op.profile_pass == ProfilePass::Last {
                rings.ring(e, radius, Pass { z: *z, from: *z });
            }
        } else {
            // Clear from the middle outward, so the last ring cleans the wall.
            let mut levels = Vec::new();
            let mut level = radius;
            while !field.contours(level).is_empty() {
                levels.push(level);
                level += step;
            }
            rings.ring_tree(e, &levels, Pass { z: *z, from: previous });
        }
        // There, a circle of a hundredth of the tool's radius, as the saved test job has (a 3 mm
        // hole with a 3 mm end mill: a circle 0.015 mm round its middle). Its size is estimated
        // from that one job; it is only a plunge with a hair of movement.
        for c in &snug {
            let r = op.tool.dia / 2.0 * SNUG_CIRCLE_SHARE;
            e.go_to(c[0] + r, c[1], *z);
            for k in 1..=16 {
                let a = std::f64::consts::TAU * k as f64 / 16.0 * if op.climb { 1.0 } else { -1.0 };
                e.feed(c[0] + r * a.cos(), c[1] + r * a.sin(), *z);
            }
        }
        // What the passes above didn't reach, worked out once and cut at every depth, going on from
        // the passes without lifting. A pocket that only clears the rest of a larger tool leaves the
        // other tool's share on purpose.
        if !op.rest_only {
            let spots = spots.get_or_insert_with(|| leftovers(&field, op.tool.dia / 2.0, radius, op.allowance, &e.moves[cut_from..]));
            let missed = tuck_spots(e, spots, depth_from, *z, &field, radius, SPOT_DETOUR_STEPS * step);
            cut_spots(e, &missed, *z, &field, radius);
        }
        // Staying down for the next depth, the tool waits here: what comes next lifts if it must.
        let last_depth = zs.last().is_none_or(|l| (l - z).abs() < crate::geom::NIL);
        if !op.fewer_lifts || op.rest_only || last_depth {
            e.retract();
        }
        previous = *z;
    }
}

/// One depth of a pocket's rings: the height they are cut at, and the height the tool starts
/// down from (the depth before, or the same height when it is already there).
#[derive(Clone, Copy)]
struct Pass {
    z: f64,
    from: f64,
}

/// What cutting a pocket's rings needs: its settings, the distance field of its shapes, the
/// stepover, how far from the walls the tool's middle stays, and the exact outlines when every
/// shape is closed.
struct Rings<'a> {
    op: &'a Op,
    field: &'a Field,
    step: f64,
    radius: f64,
    exact: Option<&'a [Vec<P>]>,
}

impl Rings<'_> {
    /// Cuts one ring from its point nearest the tool. With `may_link`, the tool goes on at depth from
    /// the ring before, as a ring is linked to the next: when
    /// the start is within 1.001 stepovers, or further when the straight way crosses none of `walls`.
    /// Never closer to a wall than the tool's radius.
    /// `at`: where the ring is to start, its point nearest there; None for its point nearest the tool.
    fn cut_ring(&self, e: &mut Emit, ring: Vec<P>, pass: Pass, link: Link, walls: &[&[P]], at: Option<P>) {
        let (z, from) = (pass.z, pass.from);
        let ramp = (self.op.ramp && self.op.ramp_distance > 0.0).then_some(from);
        let last = e.last();
        let far = |q: &P| (q[0] - last[0]).hypot(q[1] - last[1]);
        let mut pts = oriented(ring, self.op.climb);
        match at {
            Some(target) => start_loop_near_point(&mut pts, target),
            None => {
                let nearest = (0..pts.len()).min_by(|a, b| far(&pts[*a]).total_cmp(&far(&pts[*b]))).unwrap_or(0);
                // Of the points about as near as the nearest (within half a stepover more),
                // one the tool can go on to without crossing a ring: worked-out rings put their
                // corners a hair apart on either side of a straight slot, and the nearest by a
                // hair can be the one across the ring just cut.
                let tie = far(&pts[nearest]) + 0.5 * self.step;
                // Of those, a node if there is one: the rings are lines and arcs, and a
                // ring starts where one of them does (it picks among span starts). The
                // points only put in along a straight stretch are passed over.
                let n = pts.len();
                let node = |k: usize| {
                    let (a, p, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                    len <= 0.0 || ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / len >= crate::geom::NEAR
                };
                let candidates: Vec<usize> = (0..n)
                    .filter(|k| far(&pts[*k]) <= tie && !matches!(link, Link::No))
                    .filter(|k| !crosses_rings([last[0], last[1]], pts[*k], walls, self.step * RING_LINK_TRIM))
                    .collect();
                let closest = |ks: &mut dyn Iterator<Item = usize>| ks.min_by(|a, b| far(&pts[*a]).total_cmp(&far(&pts[*b])));
                // A node only where the tool still goes on to it without lifting.
                let goes_on = |k: usize| !matches!(link, Link::Near) || far(&pts[k]) <= self.step * RING_LINK_STEPS;
                let reachable = closest(&mut candidates.iter().copied().filter(|k| node(*k) && goes_on(*k)))
                    .or_else(|| closest(&mut candidates.iter().copied()));
                pts.rotate_left(reachable.unwrap_or(nearest));
            }
        }
        let across = far(&pts[0]);
        let to = [pts[0][0], pts[0][1]];
        let near = across <= self.step * RING_LINK_STEPS;
        let linked = match link {
            Link::No => false,
            Link::Near => near,
            Link::Clear => near || !crosses_rings([last[0], last[1]], to, walls, self.step * RING_LINK_TRIM),
        };
        let stays_down = ramp.is_none() && (last[2] - z).abs() < crate::geom::SAME && linked && {
            let steps = ((across / self.field.cell).ceil() as usize).max(1);
            (0..=steps).all(|k| {
                let t = k as f64 / steps as f64;
                self.field.sample(last[0] + (pts[0][0] - last[0]) * t, last[1] + (pts[0][1] - last[1]) * t)
                    >= self.radius - self.field.cell * 0.5
            })
        };
        // Starting the next depth down: the depth above has just been cleared, so a way that stays
        // inside what the tool reaches goes across at that depth, then down, without lifting.
        let clear_way = |at_z: f64| {
            let steps = ((across / self.field.cell).ceil() as usize).max(1);
            (last[2] - at_z).abs() < crate::geom::SAME
                && (0..=steps).all(|k| {
                    let t = k as f64 / steps as f64;
                    self.field.sample(last[0] + (pts[0][0] - last[0]) * t, last[1] + (pts[0][1] - last[1]) * t)
                        >= self.radius - self.field.cell * 0.5
                })
        };
        let next_depth = self.op.fewer_lifts && !self.op.rest_only && from > z + crate::geom::SAME && clear_way(from);
        if stays_down {
            e.feed(pts[0][0], pts[0][1], z);
        } else if next_depth {
            e.feed(pts[0][0], pts[0][1], from);
            if ramp.is_none() {
                e.feed(pts[0][0], pts[0][1], z);
            }
        } else {
            e.go_to(pts[0][0], pts[0][1], ramp.unwrap_or(z));
        }
        // The points only put in to choose the start from go again, its start kept.
        let pts = without_straight_points(pts);
        walk(e, &pts, true, z, self.op, ramp, None);
    }

    /// One level's rings, nearest first; only the first may go on from what came before.
    fn ring(&self, e: &mut Emit, level: f64, pass: Pass) {
        let mut rings = area_contours(self.field, level, toolpath_tolerance(self.op), self.exact);
        let inner = area_contours(self.field, level + self.step, toolpath_tolerance(self.op), self.exact);
        // Kept apart from `rings`, which empties as they're cut.
        let owned: Vec<Vec<P>> = rings.iter().chain(&inner).cloned().collect();
        let walls: Vec<&[P]> = owned.iter().map(|w| w.as_slice()).collect();
        let mut first = true;
        while !rings.is_empty() {
            let i = nearest_of(e, &rings.iter().collect::<Vec<_>>());
            self.cut_ring(e, rings.swap_remove(i), pass, if first { Link::Clear } else { Link::No }, &walls, None);
            first = false;
        }
    }

    /// Every level at once, as a tree: each ring's parent is the ring of the level around it that
    /// turns the same way and lies nearest. Each branch is cut from the inside out and a ring right
    /// after one of its own, so the tool goes on from the last child to its parent and lifts only to
    /// start another branch, as rings chain from parent to child.
    fn ring_tree(&self, e: &mut Emit, levels: &[f64], pass: Pass) {
        let (mut rings, leftovers) = self.rings_with_ears(levels);
        let stroke_from = self.add_middle_strokes(&mut rings, &leftovers, levels);
        let (children, after) = ring_parents(&rings, &stroke_from);
        if rings.is_empty() {
            return;
        }
        let starts = self.branch_starts(&rings, &children);
        let tree = Tree { rings, children, after, starts };
        let top = &tree.rings[0];
        let mut roots: Vec<usize> = (0..top.len()).collect();
        while !roots.is_empty() {
            let r = roots.swap_remove(nearest_of(e, &roots.iter().map(|k| &top[*k]).collect::<Vec<_>>()));
            self.cut_branch(e, &tree, r, pass);
        }
    }

    /// The rings at each level, and the pieces each ring after the first leaves for strokes of
    /// their own.
    /// Each ring after the first reaches into its sharp corners, out to where the ring before
    /// stopped clearing (saved jobs: ears 1.96 mm long at the corners of a slot's second ring
    /// with a 94% stepover, their tips 3.18 from the walls, the first ring's level and the
    /// tool's radius).
    fn rings_with_ears(&self, levels: &[f64]) -> (RingLevels, Vec<LeftPieces>) {
        let mut rings: Vec<Vec<Vec<P>>> =
            levels.iter().map(|l| area_contours(self.field, *l, toolpath_tolerance(self.op), self.exact)).collect();
        // The pieces each ring after the first leaves for strokes of their own.
        let mut leftovers: Vec<Vec<(Vec<P>, Vec<P>)>> = vec![Vec::new(); levels.len()];
        if let Some(loops) = self.exact {
            let tolerance = toolpath_tolerance(self.op);
            for i in 1..levels.len() {
                let target = levels[i - 1] + self.op.tool.dia / 2.0;
                if target >= levels[i] {
                    continue;
                }
                // The middle line's branch into a corner, where it bends (a corner meeting a round
                // end): the sharp corners of the exact offsets at levels between, outermost last.
                let between: Vec<Vec<Vec<P>>> = (1..=EAR_LEVELS)
                    .map(|j| {
                        let level = levels[i] - (levels[i] - target) * j as f64 / EAR_LEVELS as f64;
                        let engine = tolerance * OFFSET_TOLERANCE_SHARE;
                        crate::model3d::solid::shrunk(loops, level, (8.0 * engine / level.max(self.field.cell)).sqrt().clamp(0.02, 0.5))
                    })
                    .collect();
                let mut pieces = leftover_pieces(self.field, loops, levels[i - 1], levels[i], self.op.tool.dia / 2.0, tolerance);
                for r in rings[i].iter_mut() {
                    *r = with_corner_ears(
                        std::mem::take(r),
                        levels[i] - target,
                        &between,
                        &mut pieces,
                        self.op.tool.dia / 2.0 + self.field.cell,
                        self.field.cell,
                    );
                }
                leftovers[i] = pieces;
            }
        }
        (rings, leftovers)
    }

    /// Adds the strokes along the middle to the rings, each among the rings of the level after
    /// the one that leaves it. Returns, per level, where the strokes begin among its rings.
    /// Where a ring leaves material, further from the walls than its level and the tool's
    /// radius, in a part too narrow for the next ring, the tool runs along the middle of
    /// what's left, out and back (saved jobs: a bend in a band, rings at 1.59 and 4.55 mm from
    /// the walls, a 16 mm stroke where the middle is 3.18 to 3.44 mm in; the meeting of three
    /// arms in a logo, a 0.8 mm stroke where they're 5.18 to 5.39 mm in; a single plunge in
    /// the middle of a round pocket). That level's loops with no next ring inside give it,
    /// drawn in onto the middle line; it is cut as one of the next level's rings, so the tree
    /// chains it as it does them.
    fn add_middle_strokes(&self, rings: &mut RingLevels, leftovers: &[LeftPieces], levels: &[f64]) -> Vec<usize> {
        // Per level, where the strokes along the middle begin among its rings.
        let mut stroke_from: Vec<usize> = vec![usize::MAX; rings.len()];
        for i in 0..levels.len() {
            let half = levels[i] + self.op.tool.dia / 2.0;
            let whole = self.loops_left_whole(half, rings.get(i + 1));
            let strokes = self.strokes_along(&whole);
            // Where there is a next ring: the pieces the ring before leaves and the next ring's
            // tool doesn't reach either, each cut along its middle (a desk drawn by
            // the person: a curved stroke 8 mm long in a slot's rounded corner, where the second
            // ring doesn't go, its ends 3.20 from the walls). The pieces at the next ring's
            // corners are left to its ears, which clear them.
            let mut strokes = strokes;
            if let (Some(next), Some(pieces)) = (rings.get(i + 1).filter(|_| self.exact.is_some()), leftovers.get(i + 1)) {
                strokes.extend(leftover_strokes(self.field, pieces, self.op.tool.dia / 2.0, next, &whole));
            }
            if strokes.is_empty() {
                continue;
            }
            if i + 1 == rings.len() {
                rings.push(Vec::new());
            }
            stroke_from.resize(rings.len(), usize::MAX);
            stroke_from[i + 1] = stroke_from[i + 1].min(rings[i + 1].len());
            rings[i + 1].extend(strokes);
        }
        stroke_from
    }

    /// The loops a ring's tool leaves uncut inside it (`half`: the ring's level and the tool's
    /// radius), with none of the next level's rings (`next`) inside or round them.
    fn loops_left_whole(&self, half: f64, next: Option<&Vec<Vec<P>>>) -> Vec<Vec<P>> {
        // Exact when the shapes are closed: the loop's corners, where the strokes' ears end,
        // are sharp there and rounded off on the grid (a desk drawn by the person: a
        // stroke round a corner of the slot 0.35 and 0.53 mm short at its two ends).
        area_contours(self.field, half, toolpath_tolerance(self.op), self.exact)
            .into_iter()
            .filter(|l| l.len() >= 3 && encloses_higher(self.field, l, half))
            .filter(|l| {
                let around = [Path::closed(l.clone())];
                // No next ring inside it, nor round it (with a stepover under the tool's
                // radius the next ring lies between this one and the loop, and clears it).
                next.is_none_or(|next| {
                    !next
                        .iter()
                        .any(|n| inside_even_odd(around.iter(), n[0]) || inside_even_odd(std::iter::once(&Path::closed(n.clone())), l[0]))
                })
            })
            .collect()
    }

    /// Those loops drawn in onto the middle line, each a stroke out and back.
    fn strokes_along(&self, whole: &[Vec<P>]) -> Vec<Vec<P>> {
        whole
            .iter()
            .map(|l| {
                // Into the corners too, as the saved jobs' strokes do: the loop's corners lie on the
                // middle line's branches into the corners, where the ring before stops
                // clearing (its level and the tool's radius in), and stay there.
                without_repeats(
                    crate::geom::simplify_loop(&middle_line_of(self.field, l, self.exact.is_some()), self.field.cell * STROKE_THIN_CELLS),
                    self.field.cell,
                )
            })
            .collect()
    }

    /// Where a branch's first ring starts, as in the saved jobs: the start of the shape is carried
    /// in from ring to ring (each at its point nearest the start of the one around it), so the
    /// innermost ring starts on the side of the shape's start. The rings cut after it start where
    /// the tool is, so the starts run in a line from the middle out to the shape's start.
    fn branch_starts(&self, rings: &[Vec<Vec<P>>], children: &[Vec<Vec<usize>>]) -> Vec<Vec<P>> {
        let shape_starts: Vec<P> = self.op.paths.iter().filter(|p| p.closed && !p.pts.is_empty()).map(|p| p.pts[0]).collect();
        let nearest_point = |ring: &[P], q: P| {
            let mut pts = ring.to_vec();
            if pts.len() >= 2 {
                start_loop_near_point(&mut pts, q);
            }
            pts.first().copied().unwrap_or(q)
        };
        let mut starts: Vec<Vec<P>> = rings.iter().map(|r| vec![[0.0, 0.0]; r.len()]).collect();
        for (j, ring) in rings[0].iter().enumerate() {
            let line = Path::closed(ring.clone());
            let target = shape_starts
                .iter()
                .copied()
                .min_by(|a, b| distance_to_path(*a, &line).total_cmp(&distance_to_path(*b, &line)))
                .unwrap_or(ring[0]);
            starts[0][j] = nearest_point(ring, target);
        }
        for i in 0..rings.len().saturating_sub(1) {
            for j in 0..rings[i].len() {
                for &c in &children[i][j] {
                    starts[i + 1][c] = nearest_point(&rings[i + 1][c], starts[i][j]);
                }
            }
        }
        starts
    }

    /// One branch of the tree, from the top ring `r` down: its rings from the inside out, each
    /// after its own inner rings and strokes, then the plunges left waiting.
    fn cut_branch(&self, e: &mut Emit, tree: &Tree, r: usize, pass: Pass) {
        let (rings, children) = (&tree.rings, &tree.children);
        let mut stack: Vec<(usize, usize, Vec<usize>)> = vec![(0, r, children[0][r].clone())];
        let mut first_ring = true;
        // The branch's strokes, cut once all its rings are.
        let mut waiting: Vec<(usize, usize)> = Vec::new();
        while let Some(at) = stack.len().checked_sub(1) {
            let (i, j) = (stack[at].0, stack[at].1);
            if stack[at].2.is_empty() {
                stack.pop();
                // What the way on mustn't cross: this ring and its own inner rings, the last of
                // which was just cut (the two rings and the outer one's
                // other inner rings are looked at).
                let walls: Vec<&[P]> =
                    std::iter::once(&rings[i][j]).chain(children[i][j].iter().map(|c| &rings[i + 1][*c])).map(|w| w.as_slice()).collect();
                let (strokes, plunges) = self.strokes_and_plunges(tree, i, j);
                waiting.extend(plunges.iter().map(|s| (i + 1, *s)));
                self.cut_strokes(e, tree, i + 1, &strokes, pass);
                let link = if !strokes.is_empty() || children[i][j].is_empty() { Link::Near } else { Link::Clear };
                if !self.is_speck(tree, i, j) {
                    // Only the first ring of a branch starts on the side of the shape's start;
                    // every ring after it starts where the tool is.
                    let at = first_ring.then_some(tree.starts[i][j]);
                    first_ring = false;
                    self.cut_ring(e, rings[i][j].clone(), pass, link, &walls, at);
                }
            } else {
                let rest = &stack[at].2;
                let pick = nearest_of(e, &rest.iter().map(|c| &rings[i + 1][*c]).collect::<Vec<_>>());
                let c = stack[at].2.swap_remove(pick);
                stack.push((i + 1, c, children[i + 1][c].clone()));
            }
        }
        while !waiting.is_empty() {
            let k = nearest_of(e, &waiting.iter().map(|(i, j)| &rings[*i][*j]).collect::<Vec<_>>());
            let (i, j) = waiting.swap_remove(k);
            self.cut_ring(e, rings[i][j].clone(), pass, Link::Near, &[rings[i][j].as_slice()], None);
        }
    }

    /// The strokes along the middle that follow ring `j` of level `i`, in two lots: those with
    /// some length, and the single plunges.
    /// Only a parent's last child goes on into it (no next sibling,
    /// the parent not taken yet, both closed and turning the same way). A ring
    /// with a stroke along its middle has that stroke as its last child, so its
    /// inner ring lifts before it, as in the saved band pockets.
    /// A stroke along the middle with some length is the ring's last child: it is
    /// cut now, after the ring's other children, and the ring goes on from it. A
    /// single plunge isn't a closed ring and never goes on into one: it waits for
    /// the end of the branch.
    fn strokes_and_plunges(&self, tree: &Tree, i: usize, j: usize) -> (Vec<usize>, Vec<usize>) {
        tree.after[i][j].iter().partition(|s| {
            let ring = &tree.rings[i + 1][**s];
            ring.iter().any(|q| (q[0] - ring[0][0]).hypot(q[1] - ring[0][1]) > self.field.cell)
        })
    }

    /// Cuts these strokes among the rings of level `i`, the nearest to the tool first, each on its own.
    fn cut_strokes(&self, e: &mut Emit, tree: &Tree, i: usize, strokes: &[usize], pass: Pass) {
        let rings = &tree.rings;
        let mut left = strokes.to_vec();
        while !left.is_empty() {
            let k = left.swap_remove(nearest_of(e, &left.iter().map(|s| &rings[i][*s]).collect::<Vec<_>>()));
            self.cut_ring(e, rings[i][k].clone(), pass, Link::No, &[rings[i][k].as_slice()], None);
        }
    }

    /// An innermost ring that is hardly more than a point, where the grid meets a level
    /// at the very middle of a stroke, isn't cut on its own: the passes around it
    /// reach it, and whatever they leave is cleaned from them afterwards (`tuck_spots`).
    /// Not the first ring at the wall, which has no passes around it: in a hole
    /// hardly wider than the tool it is the whole pocket (the saved lock pockets'
    /// 3.6 mm holes with a 3.175 mm tool: a circle of 0.21 mm at each depth).
    fn is_speck(&self, tree: &Tree, i: usize, j: usize) -> bool {
        i > 0
            && tree.children[i][j].is_empty()
            && crate::geom::bbox(std::iter::once(&Path::closed(tree.rings[i][j].clone())))
                .is_some_and(|(lo, hi)| (hi[0] - lo[0]).max(hi[1] - lo[1]) < TINY_RING_SHARE * self.op.tool.dia)
    }
}

/// A pocket's rings, level by level from the walls in.
type RingLevels = Vec<Vec<Vec<P>>>;

/// For each ring of each level, some rings of the level inside it, by their places there.
type RingKin = Vec<Vec<Vec<usize>>>;

/// The pieces one level's rings leave uncut, as `leftover_pieces` gives them.
type LeftPieces = Vec<(Vec<P>, Vec<P>)>;

/// A pocket's rings at every level with how they hang together: per ring, the rings of the next
/// level it is the parent of (`children`), the strokes along the middle cut after it (`after`),
/// and where it starts when it is the first of its branch (`starts`).
struct Tree {
    rings: RingLevels,
    children: RingKin,
    after: RingKin,
    starts: Vec<Vec<P>>,
}

/// Each ring's parent, the ring of the level around it that turns the same way and lies nearest,
/// as two lists per parent: its inner rings, and the strokes along the middle that follow it.
/// The strokes are cut once the ring is: after the rings round
/// a round pocket's centre, after the ring round a band's bend, as in the saved jobs (the
/// tree of rings is walked from the outside in, a stroke starting
/// a chain of its own).
fn ring_parents(rings: &[Vec<Vec<P>>], stroke_from: &[usize]) -> (RingKin, RingKin) {
    let is_stroke = |i: usize, j: usize| stroke_from.get(i).is_some_and(|from| j >= *from);
    let mut children: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    let mut after: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    for i in 1..rings.len() {
        let turns: Vec<bool> = rings[i - 1].iter().map(|r| signed_area(r) > 0.0).collect();
        for (j, ring) in rings[i].iter().enumerate() {
            let p = ring[0];
            let gap = |k: &usize| rings[i - 1][*k].iter().map(|q| (q[0] - p[0]).hypot(q[1] - p[1])).fold(f64::MAX, f64::min);
            let turn = signed_area(ring) > 0.0;
            let all = (0..rings[i - 1].len()).filter(|k| !is_stroke(i - 1, *k));
            let parent = all
                .clone()
                .filter(|k| turns[*k] == turn)
                .min_by(|a, b| gap(a).total_cmp(&gap(b)))
                .or_else(|| all.min_by(|a, b| gap(a).total_cmp(&gap(b))));
            if let Some(k) = parent {
                if is_stroke(i, j) {
                    after[i - 1][k].push(j);
                } else {
                    children[i - 1][k].push(j);
                }
            }
        }
    }
    (children, after)
}

/// The nearest of these rings to where the tool is.
fn nearest_of(e: &Emit, rings: &[&Vec<P>]) -> usize {
    let last = e.last();
    let near = |pts: &Vec<P>| pts.iter().map(|q| (q[0] - last[0]).hypot(q[1] - last[1])).fold(f64::MAX, f64::min);
    (0..rings.len()).min_by(|a, b| near(rings[*a]).total_cmp(&near(rings[*b]))).unwrap_or(0)
}

/// Where the tool has to go to clear what the given moves left in a pocket: the middle of a bend or
/// a point, say, too far from any pass. A spot the tool can't reach without cutting into a wall is
/// left: a round tool can't get into a sharp corner.
pub(super) fn leftovers(field: &Field, tool: f64, centre_at: f64, allowance: f64, moves: &[Move]) -> Vec<P> {
    leftovers_after(field, tool, centre_at, allowance, moves, None)
}

/// The radius of the helix an adaptive pocket comes down in: half the cutter's radius, less where
/// the pocket is too tight round its deepest point. Burin's choice.
pub const ADAPTIVE_HELIX_SHARE: f64 = 0.5;

/// The middle and the radius of the helix an adaptive pocket comes down in. The middle is where
/// the adaptive paths start, the deepest point of their grid, when the whole helix fits round it.
/// When it doesn't, the middle moves to where there is more room, as far as it needs to (in a
/// slot, onto the slot's middle line), and the helix is as small as the room left there. The room
/// is measured on the shapes themselves, so that the cutter's middle stays `centre_at` from every
/// wall and island all the way round. A radius of nothing when no helix fits.
pub(super) fn adaptive_helix(field: &Field, shapes: &[Path], tool: f64, centre_at: f64) -> (P, f64) {
    let walls: Vec<&Path> = shapes.iter().filter(|p| p.closed && p.pts.len() >= 3).collect();
    // How far the nearest wall is; less than nothing outside the pocket.
    let room = |q: P| -> f64 {
        if !inside_even_odd(walls.iter().copied(), q) {
            return -1.0;
        }
        walls.iter().map(|p| distance_to_path(q, p)).fold(f64::MAX, f64::min)
    };
    let wanted = tool * ADAPTIVE_HELIX_SHARE;
    let (cell, nx, ny) = Stock::grid(field, tool);
    let mut p = deepest_on(field, cell, nx, ny);
    let mut d = room(p);
    // Each stride is shorter than the cutter's radius, the least there is to a wall from where
    // the cutter may be: the middle can't step over a wall into another part of the pocket.
    let mut stride = field.cell.min(centre_at / 2.0);
    let finest = stride * 1e-4;
    let mut tries = 0;
    while d < centre_at + wanted && stride > finest && tries < 10_000 {
        tries += 1;
        let moved = (0..8)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 8.0;
                let q = [p[0] + stride * a.cos(), p[1] + stride * a.sin()];
                (q, room(q))
            })
            .filter(|(_, dq)| *dq > d)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match moved {
            Some((q, dq)) => (p, d) = (q, dq),
            None => stride *= 0.5,
        }
    }
    (p, wanted.min(d - centre_at).max(0.0))
}

/// Where the pocket is deepest, among the points of a grid of `nx` by `ny` cells of size `cell`
/// laid over the field from its corner.
fn deepest_on(field: &Field, cell: f64, nx: usize, ny: usize) -> P {
    let (mut best, mut start) = (f64::MIN, [0.0, 0.0]);
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [field.x0 + ix as f64 * cell, field.y0 + iy as f64 * cell];
            let f = field.sample(p[0], p[1]);
            if f > best {
                best = f;
                start = p;
            }
        }
    }
    start
}

/// Comes down round a circle from `from` to `z`, over the ramp's length (once round when it has
/// none, as a spiral ramp goes the whole way round), then goes once round at depth and back to
/// the middle.
pub(super) fn helix_down(e: &mut Emit, op: &Op, centre: P, r: f64, from: f64, z: f64) {
    let round = std::f64::consts::TAU * r;
    let length = ramp_distance(op, from, z).min(round * 50.0).max(round);
    let turns = length / round;
    let n = ((turns * 48.0).ceil() as usize).max(12);
    e.go_to(centre[0] + r, centre[1], from);
    for k in 1..=n {
        let t = k as f64 / n as f64;
        let a = std::f64::consts::TAU * turns * t;
        e.feed(centre[0] + r * a.cos(), centre[1] + r * a.sin(), from + (z - from) * t);
    }
    let a0 = std::f64::consts::TAU * turns;
    for k in 1..=48 {
        let a = a0 + std::f64::consts::TAU * k as f64 / 48.0;
        e.feed(centre[0] + r * a.cos(), centre[1] + r * a.sin(), z);
    }
    e.feed(centre[0], centre[1], z);
}

/// How much of the stepover's width an adaptive step may bite, at most: the angle search stops at
/// the first direction that would take more.
pub const ADAPTIVE_STEP_SHARE: f64 = 0.5;

/// Adaptive clearing: the material left is kept on a grid, and the cutter moves on in small
/// steps, each time turning to the direction where it removes no more than `load` across its
/// path, keeping the material on its right for climb cutting (left for conventional). When
/// nothing is left within reach it goes on to the nearest place where material starts. Returns
/// the paths in order, each with whether the way to it from the end of the one before stays in
/// cleared ground. `entry` is the middle and the radius of the helix the first cut comes down in
/// (`adaptive_helix`); with none the first cut starts where the grid is deepest. `walls` are the
/// pocket's shapes and how much nearer them than `centre_at` the cutter's middle may come: the
/// grid of distances says where the cutter may be, and near a wall the shapes themselves have
/// the last word, all along each step and not only where it ends.
pub(super) fn adaptive_paths(
    field: &Field,
    walls: (&[Path], f64),
    tool: f64,
    centre_at: f64,
    load: f64,
    climb: bool,
    entry: Option<(P, f64)>,
) -> Vec<(Vec<P>, bool)> {
    let Some(mut stock) = Stock::new(field, walls, tool, centre_at) else { return Vec::new() };
    let cell = stock.cell;
    let step = (tool / 4.0).max(cell);
    // Cells a step may take: the load across the step's length, plus the front of the cutter.
    let target = ((load.min(tool * 2.0) * step) / (cell * cell)).max(1.0) * (1.0 + ADAPTIVE_STEP_SHARE);
    let side = if climb { -1.0 } else { 1.0 };
    let mut out: Vec<(Vec<P>, bool)> = Vec::new();
    // Start where the pocket is deepest: the most room around the first cut.
    let mut p = entry.map_or_else(|| stock.deepest(), |(middle, _)| middle);
    let mut heading = 0.0f64;
    stock.clear(p);
    // A helix down has already cleared the ring round the start.
    if let Some((_, helix)) = entry.filter(|(_, helix)| *helix > 0.0) {
        stock.clear_circle(p, helix);
    }
    let mut path = vec![p];
    let mut stay_down = false;
    let floor = (stock.disc.len() as f64 * 0.01).max(1.0) as usize;
    let bites = Bites { step, target, floor, side };
    let mut guard = 0usize;
    while guard < 400_000 {
        guard += 1;
        if let Some((a, q, _)) = stock.next_step(p, heading, &bites, path.len() < 3) {
            // Clear along the step, not only at its end.
            let n = ((step / cell).ceil() as usize).max(1);
            stock.clear_between(p, q, 1, n);
            p = q;
            heading = a;
            path.push(p);
            continue;
        }
        // Nothing to take here: on to the nearest place where material starts.
        if !path.is_empty() {
            out.push((std::mem::take(&mut path), stay_down));
        }
        path.clear();
        if stock.left < floor {
            break;
        }
        let starts = stock.starts_from(p, &bites);
        if starts.is_empty() {
            break;
        }
        // Of the nearest few, the first the cutter can reach without lifting, else the nearest.
        let nearest = starts[0];
        let found =
            starts.iter().take(40).take_while(|s| s.0 <= nearest.0 * 4.0 + tool * 2.0).find(|s| stock.way_clear(p, s.1, target)).copied();
        let (d, q) = found.unwrap_or(nearest);
        stay_down = found.is_some();
        let n = ((d / cell).ceil() as usize).max(1);
        if stay_down {
            stock.clear_between(p, q, 0, n);
        }
        // Head along the edge of the material, with it on the cutting side.
        heading = stock.towards_material(q) - side * std::f64::consts::FRAC_PI_2;
        p = q;
        // Coming down here takes what's in reach, so the search always moves on.
        stock.clear(p);
        path = vec![p];
    }
    if !path.is_empty() {
        out.push((path, stay_down));
    }
    out
}

/// How much of the toolpath's tolerance a cut of an adaptive pocket may come nearer a wall than
/// asked. Burin's choice: the pass round the wall keeps about as close.
pub const ADAPTIVE_WALL_SHARE: f64 = 0.5;

/// The walls of a pocket, sorted into squares so that the ones near a place are found at once.
struct Walls {
    x0: f64,
    y0: f64,
    /// The side of a square.
    side: f64,
    nx: usize,
    ny: usize,
    /// For each square, every wall that comes within `reach` of some point of it.
    near: Vec<Vec<(P, P)>>,
}

impl Walls {
    /// The closed shapes' sides, each listed in every square it comes within `reach` of.
    fn new(shapes: &[Path], field: &Field, reach: f64) -> Self {
        let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
        // Squares about as wide as the reach, and no more than a few hundred each way.
        let side = (reach * 2.0).max(width.max(height) / 400.0).max(crate::geom::NEAR);
        let (nx, ny) = ((width / side) as usize + 1, (height / side) as usize + 1);
        let mut walls = Self { x0: field.x0, y0: field.y0, side, nx, ny, near: vec![Vec::new(); nx * ny] };
        for (a, b) in shapes.iter().filter(|p| p.closed && p.pts.len() >= 3).flat_map(|p| p.segments()) {
            let (lo, hi) = ([a[0].min(b[0]) - reach, a[1].min(b[1]) - reach], [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach]);
            let (ix0, iy0) = walls.square(lo);
            let (ix1, iy1) = walls.square(hi);
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    walls.near[iy * nx + ix].push((a, b));
                }
            }
        }
        walls
    }

    /// The square a point is in, the nearest one for a point off the grid.
    fn square(&self, p: P) -> (usize, usize) {
        let at = |v: f64, n: usize| ((v / self.side).max(0.0) as usize).min(n - 1);
        (at(p[0] - self.x0, self.nx), at(p[1] - self.y0, self.ny))
    }

    /// Whether the straight way from `p` to `q` stays at least `clear` from every wall. The way
    /// must be no longer than the reach the walls were sorted for, and `clear` no more than it.
    fn clear_along(&self, p: P, q: P, clear: f64) -> bool {
        let (ix, iy) = self.square([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]);
        self.near[iy * self.nx + ix].iter().all(|(a, b)| {
            let near = crate::geom::dist2_seg;
            let apart = near(p, *a, *b).min(near(q, *a, *b)).min(near(*a, p, q)).min(near(*b, p, q));
            apart >= clear * clear && !segments_meet(p, q, *a, *b)
        })
    }
}

/// What an adaptive step may take: its length, the most cells it may bite, the fewest worth
/// taking, and the side the material is kept on (-1 for climb cutting, 1 for conventional).
struct Bites {
    step: f64,
    target: f64,
    floor: usize,
    side: f64,
}

/// The material an adaptive pocket has left to clear, on a grid of its own over the pocket's
/// distance field.
struct Stock<'a> {
    field: &'a Field,
    /// How far from the walls the cutter's middle stays.
    centre_at: f64,
    /// The walls themselves, and how much nearer them than `centre_at` a cut may come.
    walls: Walls,
    slack: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    /// The cells the cutter covers, from the one its middle is on.
    disc: Vec<(i64, i64)>,
    material: Vec<bool>,
    /// How many cells of material are left.
    left: usize,
}

impl<'a> Stock<'a> {
    /// The material at the start: whatever a centre the cutter may reach can touch. None when
    /// the cutter can go nowhere.
    fn new(field: &'a Field, walls: (&[Path], f64), tool: f64, centre_at: f64) -> Option<Self> {
        let (cell, nx, ny) = Self::grid(field, tool);
        // The longest straight way checked against the walls is a step, or a cell of either grid.
        let reach = centre_at + (tool / 4.0).max(cell) + field.cell;
        let (walls, slack) = (Walls::new(walls.0, field, reach), walls.1);
        let mut stock = Self { field, centre_at, walls, slack, cell, nx, ny, disc: Vec::new(), material: Vec::new(), left: 0 };
        // Material: whatever a centre the cutter may reach can touch.
        let reach: Vec<bool> = (0..nx * ny).map(|i| stock.allowed(stock.at(i % nx, i / nx))).collect();
        if !reach.iter().any(|r| *r) {
            return None;
        }
        let near = squared_distances(&reach, nx, ny);
        let r_cells = tool / cell;
        stock.material = near.iter().map(|d| *d <= r_cells * r_cells).collect();
        stock.left = stock.material.iter().filter(|m| **m).count();
        stock.disc = {
            let c = r_cells.ceil() as i64;
            (-c..=c).flat_map(|y| (-c..=c).map(move |x| (x, y))).filter(|(x, y)| ((x * x + y * y) as f64) <= r_cells * r_cells).collect()
        };
        Some(stock)
    }

    /// The grid the material is kept on: the size of its cells and how many there are each way.
    fn grid(field: &Field, tool: f64) -> (f64, usize, usize) {
        let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
        let mut cell = field.cell.max(tool / 6.0);
        while (width / cell) * (height / cell) > 3.0e6 {
            cell *= 1.25;
        }
        (cell, (width / cell) as usize + 1, (height / cell) as usize + 1)
    }

    fn at(&self, ix: usize, iy: usize) -> P {
        [self.field.x0 + ix as f64 * self.cell, self.field.y0 + iy as f64 * self.cell]
    }

    /// Whether the cutter's middle may be there.
    fn allowed(&self, p: P) -> bool {
        self.allowed_along(p, p)
    }

    /// Whether the cutter's middle may go straight from `p`, where it may be, to `q`, no further
    /// than a step or a cell away. The grid of distances says so for `q`; it is off by less than
    /// one of its cells, so where it finds the whole way further than that from the walls it is
    /// believed, and nearer the walls the way is measured against the walls themselves.
    fn allowed_along(&self, p: P, q: P) -> bool {
        let room = self.field.sample(q[0], q[1]);
        let far = self.centre_at + (q[0] - p[0]).hypot(q[1] - p[1]) + self.field.cell;
        room >= self.centre_at && (room >= far || self.walls.clear_along(p, q, (self.centre_at - self.slack).max(0.0)))
    }

    fn index(&self, p: P) -> (i64, i64) {
        let (fx, fy) = (((p[0] - self.field.x0) / self.cell).round() as i64, ((p[1] - self.field.y0) / self.cell).round() as i64);
        (fx, fy)
    }

    /// Whether cell `(x, y)` is on the grid and still has material.
    fn has_material(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.nx && (y as usize) < self.ny && self.material[y as usize * self.nx + x as usize]
    }

    /// How many cells of material the cutter would take with its middle there.
    fn bite(&self, p: P) -> usize {
        let (fx, fy) = self.index(p);
        self.disc.iter().filter(|(dx, dy)| self.has_material(fx + dx, fy + dy)).count()
    }

    /// Takes away what the cutter covers with its middle there.
    fn clear(&mut self, p: P) {
        let (fx, fy) = self.index(p);
        let (nx, ny) = (self.nx, self.ny);
        for (dx, dy) in &self.disc {
            let (x, y) = (fx + dx, fy + dy);
            if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny && self.material[y as usize * nx + x as usize] {
                self.material[y as usize * nx + x as usize] = false;
                self.left -= 1;
            }
        }
    }

    /// Takes away what the cutter covers on the straight way from `p` to `q`, in `n` steps from
    /// the step `first`.
    fn clear_between(&mut self, p: P, q: P, first: usize, n: usize) {
        for k in first..=n {
            let t = k as f64 / n as f64;
            self.clear([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }

    /// Takes away what the cutter covers going round a circle.
    fn clear_circle(&mut self, centre: P, radius: f64) {
        let n = ((std::f64::consts::TAU * radius / self.cell).ceil() as usize).max(8);
        for k in 0..n {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            self.clear([centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]);
        }
    }

    /// Where the pocket is deepest, among the grid's points.
    fn deepest(&self) -> P {
        deepest_on(self.field, self.cell, self.nx, self.ny)
    }

    /// The next step from `p`: turning from the cleared side towards the material until the
    /// bite reaches the load. Its direction, where it ends and what it bites.
    fn next_step(&self, p: P, heading: f64, bites: &Bites, at_start: bool) -> Option<(f64, P, usize)> {
        let (step, target, floor, side) = (bites.step, bites.target, bites.floor, bites.side);
        let mut chosen: Option<(f64, P, usize)> = None;
        let mut fallback: Option<(f64, P, usize)> = None;
        for k in 0..=48 {
            let a = heading - side * 2.4 + side * 4.8 * k as f64 / 48.0;
            let q = [p[0] + step * a.cos(), p[1] + step * a.sin()];
            if !self.allowed_along(p, q) {
                continue;
            }
            let b = self.bite(q);
            if (b as f64) <= target {
                if b >= floor {
                    chosen = Some((a, q, b));
                }
            } else {
                if fallback.is_none() {
                    fallback = Some((a, q, b));
                }
                break;
            }
        }
        if chosen.is_none() {
            // Hemmed in (all bites too big) only right at the start: take the smallest bite.
            if at_start {
                chosen = fallback;
            }
        }
        chosen
    }

    /// Places where material starts, nearest to `p` first, each with how far it is.
    fn starts_from(&self, p: P, bites: &Bites) -> Vec<(f64, P)> {
        let mut starts: Vec<(f64, P)> = Vec::new();
        for iy in (0..self.ny).step_by(2) {
            for ix in (0..self.nx).step_by(2) {
                let q = self.at(ix, iy);
                if !self.allowed(q) || self.material[iy * self.nx + ix] {
                    continue;
                }
                let b = self.bite(q);
                if b >= bites.floor && (b as f64) <= bites.target * 2.0 {
                    starts.push(((q[0] - p[0]).hypot(q[1] - p[1]), q));
                }
            }
        }
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        starts
    }

    /// Whether the cutter can go straight from `p` to `q` at depth, taking no more than `target`
    /// anywhere on the way.
    fn way_clear(&self, p: P, q: P, target: f64) -> bool {
        let d = (q[0] - p[0]).hypot(q[1] - p[1]);
        let n = ((d / self.cell).ceil() as usize).max(1);
        let at = |k: usize| {
            let t = k as f64 / n as f64;
            [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
        };
        (0..=n).all(|k| self.allowed_along(at(k.saturating_sub(1)), at(k)) && (self.bite(at(k)) as f64) <= target)
    }

    /// The direction from `q` towards the material the cutter covers there.
    fn towards_material(&self, q: P) -> f64 {
        let (fx, fy) = self.index(q);
        let (mut sx, mut sy) = (0.0, 0.0);
        for (dx, dy) in &self.disc {
            if self.has_material(fx + dx, fy + dy) {
                sx += *dx as f64;
                sy += *dy as f64;
            }
        }
        sy.atan2(sx)
    }
}

/// Squared distances to the nearest marked cell, in cells (an exact Euclidean distance transform,
/// one pass along rows then one along columns).
pub(super) fn squared_distances(marked: &[bool], nx: usize, ny: usize) -> Vec<f64> {
    const FAR: f64 = 1e20;
    // The lower envelope of parabolas along one line.
    fn line(f: &[f64], out: &mut [f64]) {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
        let mut k = 0usize;
        z[0] = f64::NEG_INFINITY;
        z[1] = f64::INFINITY;
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64);
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s <= z[k] {
                    v[0] = q;
                    z[1] = f64::INFINITY;
                    break;
                }
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
        k = 0;
        for (q, o) in out.iter_mut().enumerate() {
            while z[k + 1] < q as f64 {
                k += 1;
            }
            let d = q as f64 - v[k] as f64;
            *o = d * d + f[v[k]];
        }
    }
    let mut d: Vec<f64> = marked.iter().map(|m| if *m { 0.0 } else { FAR }).collect();
    let mut buf = vec![0.0; nx.max(ny)];
    for y in 0..ny {
        let row = d[y * nx..(y + 1) * nx].to_vec();
        line(&row, &mut buf[..nx]);
        d[y * nx..(y + 1) * nx].copy_from_slice(&buf[..nx]);
    }
    let mut col = vec![0.0; ny];
    for x in 0..nx {
        for y in 0..ny {
            col[y] = d[y * nx + x];
        }
        line(&col, &mut buf[..ny]);
        for y in 0..ny {
            d[y * nx + x] = buf[y];
        }
    }
    d
}

/// The same, after a larger tool has cleared all it could: `cleared` is its radius and how far
/// from the walls its centre may go. Whatever lies within its radius of a place its centre reaches
/// is taken as gone; what's left (corners and slots too narrow for it) is what this tool clears.
pub(super) fn leftovers_after(
    field: &Field,
    tool: f64,
    centre_at: f64,
    allowance: f64,
    moves: &[Move],
    cleared: Option<(f64, f64)>,
) -> Vec<P> {
    let cell = field.cell.max(tool / 24.0);
    let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
    let (nx, ny) = ((width / cell) as usize + 1, (height / cell) as usize + 1);
    let at = |ix: usize, iy: usize| [field.x0 + ix as f64 * cell, field.y0 + iy as f64 * cell];
    // A touch of leeway, or the very edge of every pass would count as left behind.
    let reach = tool + cell * 0.15;
    let cells = (reach / cell).ceil() as i64 + 1;
    let disc: Vec<(i64, i64)> = (-cells..=cells)
        .flat_map(|y| (-cells..=cells).map(move |x| (x, y)))
        .filter(|(x, y)| ((x * x + y * y) as f64).sqrt() * cell <= reach + cell * 1.5)
        .collect();
    let mut covered = vec![false; nx * ny];
    if let Some((big, big_at)) = cleared {
        let reached: Vec<bool> = (0..nx * ny)
            .map(|i| {
                let p = at(i % nx, i / nx);
                field.sample(p[0], p[1]) >= big_at
            })
            .collect();
        if reached.iter().any(|r| *r) {
            let d = squared_distances(&reached, nx, ny);
            let limit = (big / cell) * (big / cell);
            for (c, dist) in covered.iter_mut().zip(&d) {
                *c = *dist <= limit;
            }
        }
    }
    let stamp = |covered: &mut Vec<bool>, p: P| {
        // Measured from where the tool really is, not the nearest cell: slivers are smaller than cells.
        let (ox, oy) = ((p[0] - field.x0) / cell, (p[1] - field.y0) / cell);
        let (fx, fy) = (ox.round() as i64, oy.round() as i64);
        let limit = (reach / cell) * (reach / cell);
        for (dx, dy) in &disc {
            let (x, y) = (fx + dx, fy + dy);
            let (ax, ay) = (x as f64 - ox, y as f64 - oy);
            if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny && ax * ax + ay * ay <= limit {
                covered[y as usize * nx + x as usize] = true;
            }
        }
    };
    let spacing = (tool / 8.0).max(crate::geom::NEAR);
    for w in moves.windows(2) {
        if w[1].rapid {
            continue;
        }
        let (a, b) = ([w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / spacing).ceil() as usize).max(1);
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            stamp(&mut covered, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    // Deepest in the pocket first, so that each spot clears as much as it can.
    let wall = allowance + cell;
    let mut left: Vec<(usize, usize, f64)> = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            if !covered[iy * nx + ix] {
                let p = at(ix, iy);
                let inside = field.sample(p[0], p[1]);
                if inside > wall {
                    left.push((ix, iy, inside));
                }
            }
        }
    }
    left.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut spots = Vec::new();
    for (ix, iy, inside) in left {
        if covered[iy * nx + ix] {
            continue;
        }
        let p = at(ix, iy);
        // The nearest place the tool fits, if any is close enough to reach this.
        let spot = if inside >= centre_at {
            Some(p)
        } else {
            let tool_cells = (tool - cell * 0.5) / cell;
            disc.iter()
                .filter(|(dx, dy)| (((dx * dx + dy * dy) as f64).sqrt()) <= tool_cells)
                .map(|(dx, dy)| ([p[0] + *dx as f64 * cell, p[1] + *dy as f64 * cell], dx * dx + dy * dy))
                .filter(|(q, _)| field.sample(q[0], q[1]) >= centre_at)
                .min_by_key(|(_, far)| *far)
                .map(|(q, _)| q)
        };
        if let Some(q) = spot {
            stamp(&mut covered, q);
            spots.push(q);
            if spots.len() >= 5000 {
                break;
            }
        }
    }
    spots
}

/// How far from a pass, in stepovers, a spot it missed may be for the pass to reach out to it on
/// the way round. Burin's choice.
pub const SPOT_DETOUR_STEPS: f64 = 2.0;

/// Cuts each spot from the pass at this depth that comes nearest it, out and back on the way round,
/// when it's within `reach` and the way keeps clear of the walls: corners a ring left are cleaned as
/// the ring goes by, rather than by crossing the pocket to them afterwards. Returns the spots left for `cut_spots`.
pub(super) fn tuck_spots(e: &mut Emit, spots: &[P], from: usize, z: f64, field: &Field, centre_at: f64, reach: f64) -> Vec<P> {
    let clear = |a: P, b: P| {
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / field.cell).ceil() as usize).max(1);
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            field.sample(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= centre_at - field.cell * 0.1
        })
    };
    // Spots in a row, as along a strip the passes missed, are cut in one stroke: those a tool's
    // width apart or less, with a clear way between, go together, in order from one end.
    let link = 2.0 * centre_at.max(field.cell);
    let mut group: Vec<usize> = (0..spots.len()).collect();
    fn root(g: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    for i in 0..spots.len() {
        for j in i + 1..spots.len() {
            let (a, b) = (spots[i], spots[j]);
            if (a[0] - b[0]).hypot(a[1] - b[1]) <= link && clear(a, b) {
                let (ri, rj) = (root(&mut group, i), root(&mut group, j));
                group[ri] = rj;
            }
        }
    }
    let mut rows: std::collections::BTreeMap<usize, Vec<P>> = std::collections::BTreeMap::new();
    for (i, spot) in spots.iter().enumerate() {
        let r = root(&mut group, i);
        rows.entry(r).or_default().push(*spot);
    }
    // Each detour: the move it goes before, how far along that move it leaves, from where, and the
    // spots out and back.
    let mut detours: Vec<(usize, f64, P, Vec<P>)> = Vec::new();
    let mut missed = Vec::new();
    for (_, mut row) in rows {
        // From one end: the spot furthest from the first, then on to the nearest each time.
        let far_from = |p: P, row: &[P]| {
            (0..row.len())
                .max_by(|a, b| (row[*a][0] - p[0]).hypot(row[*a][1] - p[1]).total_cmp(&(row[*b][0] - p[0]).hypot(row[*b][1] - p[1])))
                .unwrap_or(0)
        };
        let first = far_from(row[0], &row);
        let mut order = vec![row.swap_remove(first)];
        while !row.is_empty() {
            let at = order[order.len() - 1];
            let next = (0..row.len())
                .min_by(|a, b| (row[*a][0] - at[0]).hypot(row[*a][1] - at[1]).total_cmp(&(row[*b][0] - at[0]).hypot(row[*b][1] - at[1])))
                .unwrap_or(0);
            order.push(row.swap_remove(next));
        }
        let joined = order.windows(2).all(|w| clear(w[0], w[1]));
        // The nearest point of a move cutting at this depth from a point at this depth, to any spot.
        let mut best: Option<(f64, usize, f64, P, usize)> = None;
        for i in from + 1..e.moves.len() {
            let (a, b) = (e.moves[i - 1].p, e.moves[i].p);
            if e.moves[i].rapid || (a[2] - z).abs() > crate::geom::SAME || (b[2] - z).abs() > crate::geom::SAME {
                continue;
            }
            let d = [b[0] - a[0], b[1] - a[1]];
            let len2 = d[0] * d[0] + d[1] * d[1];
            for (k, s) in order.iter().enumerate() {
                let t = if len2 < 1e-18 { 1.0 } else { (((s[0] - a[0]) * d[0] + (s[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0) };
                let q = [a[0] + d[0] * t, a[1] + d[1] * t];
                let gap = (q[0] - s[0]).hypot(q[1] - s[1]);
                if best.is_none_or(|b| gap < b.0) {
                    best = Some((gap, i, t, q, k));
                }
            }
        }
        match best {
            Some((gap, i, t, q, k)) if joined && gap <= reach && clear(q, order[k]) => {
                // Out to the nearest spot, to one end, along to the other, and back.
                let mut way: Vec<P> = order[..=k].iter().rev().copied().collect();
                way.extend(order[1..].iter().copied());
                way.extend(order[k..order.len().saturating_sub(1)].iter().rev().copied());
                detours.push((i, t, q, way));
            }
            _ => missed.extend(order),
        }
    }
    // From the last, so the places found stay where they are; along one move, the furthest first.
    detours.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (i, _, q, way) in detours.into_iter().rev() {
        let at = |p: P| Move { p: [p[0], p[1], z], rapid: false, join: false };
        let mut moves = vec![at(q)];
        moves.extend(way.into_iter().map(at));
        moves.push(at(q));
        moves.dedup_by(|a, b| (a.p[0] - b.p[0]).hypot(a.p[1] - b.p[1]) < crate::geom::SAME);
        e.moves.splice(i..i, moves);
    }
    missed
}

/// Cuts at the spots, staying down between those with a clear way from one to the next.
pub(super) fn cut_spots(e: &mut Emit, spots: &[P], z: f64, field: &Field, centre_at: f64) {
    if spots.is_empty() {
        return;
    }
    let mut left = spots.to_vec();
    let last = e.last();
    let mut at = [last[0], last[1]];
    // Already down in the pocket, when the rings have just been cut at this depth.
    let mut down = (last[2] - z).abs() < crate::geom::SAME;
    let clear = |a: P, b: P| {
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / field.cell).ceil() as usize).max(1);
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            field.sample(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= centre_at - field.cell * 0.1
        })
    };
    while !left.is_empty() {
        let far = |p: &P| (p[0] - at[0]).hypot(p[1] - at[1]);
        let i = (0..left.len()).min_by(|a, b| far(&left[*a]).total_cmp(&far(&left[*b]))).unwrap_or(0);
        let next = left.swap_remove(i);
        // Across the pocket's floor, cleared at this depth by the rings, without lifting: straight
        // when that keeps clear of the walls, otherwise round by the cleared middle. Corners
        // are cut as part of each ring, so there is no lift for them either; this way of
        // getting there is Burin's own.
        let route = if !down {
            None
        } else if clear(at, next) {
            Some(vec![next])
        } else {
            safe_route(field, at, next, centre_at).map(|r| straighten(at, &r, &clear))
        };
        match route {
            Some(points) => {
                for q in points {
                    e.join(q[0], q[1], z);
                }
            }
            None => e.go_to(next[0], next[1], z),
        }
        at = next;
        down = true;
    }
    e.retract();
}

/// A way from `from` to `to` through the cells of the pocket at least `min` from every wall, by the
/// shortest chain of neighbouring cells, or None when there is none.
pub(super) fn safe_route(field: &Field, from: P, to: P, min: f64) -> Option<Vec<P>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let (nx, ny) = (field.nx, field.ny);
    let cell_of = |p: P| {
        let ix = ((p[0] - field.x0) / field.cell).round().clamp(0.0, (nx - 1) as f64) as usize;
        let iy = ((p[1] - field.y0) / field.cell).round().clamp(0.0, (ny - 1) as f64) as usize;
        iy * nx + ix
    };
    let centre = |i: usize| [field.x0 + (i % nx) as f64 * field.cell, field.y0 + (i / nx) as f64 * field.cell];
    let (start, goal) = (cell_of(from), cell_of(to));
    let open = |i: usize| i == start || i == goal || field.d[i] as f64 >= min;
    let g_end = centre(goal);
    let guess = |i: usize| {
        let c = centre(i);
        ((c[0] - g_end[0]).hypot(c[1] - g_end[1]) / field.cell) as f32
    };
    let mut cost = vec![f32::INFINITY; nx * ny];
    let mut came = vec![u32::MAX; nx * ny];
    let mut heap = BinaryHeap::new();
    cost[start] = 0.0;
    heap.push(Reverse((guess(start).to_bits(), start)));
    while let Some(Reverse((_, i))) = heap.pop() {
        if i == goal {
            let mut chain = vec![to];
            let mut k = came[i];
            while k != u32::MAX && k as usize != start {
                chain.push(centre(k as usize));
                k = came[k as usize];
            }
            chain.reverse();
            return Some(chain);
        }
        let (x, y) = ((i % nx) as i64, (i / nx) as i64);
        for (dx, dy, step) in [
            (1, 0, 1.0),
            (-1, 0, 1.0),
            (0, 1, 1.0),
            (0, -1, 1.0),
            (1, 1, std::f32::consts::SQRT_2),
            (1, -1, std::f32::consts::SQRT_2),
            (-1, 1, std::f32::consts::SQRT_2),
            (-1, -1, std::f32::consts::SQRT_2),
        ] {
            let (a, b) = (x + dx, y + dy);
            if a < 0 || b < 0 || a >= nx as i64 || b >= ny as i64 {
                continue;
            }
            let j = b as usize * nx + a as usize;
            if !open(j) {
                continue;
            }
            let c = cost[i] + step;
            if c < cost[j] {
                cost[j] = c;
                came[j] = i as u32;
                heap.push(Reverse(((c + guess(j)).to_bits(), j)));
            }
        }
    }
    None
}

/// The fewest corners of a chain that still keep each straight stretch where `clear` allows.
pub(super) fn straighten(from: P, chain: &[P], clear: &dyn Fn(P, P) -> bool) -> Vec<P> {
    let mut out = Vec::new();
    let mut anchor = from;
    let mut i = 0;
    while i < chain.len() {
        // The furthest point still in a straight line of sight; the next one at least.
        let mut j = i;
        let mut k = chain.len() - 1;
        while k > i {
            if clear(anchor, chain[k]) {
                j = k;
                break;
            }
            k -= 1;
        }
        out.push(chain[j]);
        anchor = chain[j];
        i = j + 1;
    }
    out
}
