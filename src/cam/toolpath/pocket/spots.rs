//! Cutting the spots a pocket's passes missed: tucked into a pass that goes by, or one after the other across the floor.

use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The eight cells round a cell: how far across and up, and how far away its middle is, in cells.
const NEIGHBOURS: [(i64, i64, f32); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, std::f32::consts::SQRT_2),
    (1, -1, std::f32::consts::SQRT_2),
    (-1, 1, std::f32::consts::SQRT_2),
    (-1, -1, std::f32::consts::SQRT_2),
];

/// One detour to spots a pass missed: the move it goes before, how far along that move it leaves,
/// from where, and the spots out and back.
type Detour = (usize, f64, P, Vec<P>);

/// Cuts each spot from the pass at this depth that comes nearest it, out and back on the way round,
/// when it's within `reach` and the way keeps clear of the walls: corners a ring left are cleaned as
/// the ring goes by, rather than by crossing the pocket to them afterwards. Returns the spots left for `cut_spots`.
pub(super) fn tuck_spots(e: &mut Emit, spots: &[P], from: usize, z: f64, field: &Field, centre_at: f64, reach: f64) -> Vec<P> {
    let clear = |a: P, b: P| keeps_clear(field, centre_at, a, b);
    let mut detours: Vec<Detour> = Vec::new();
    let mut missed = Vec::new();
    for (_, row) in spot_rows(spots, 2.0 * centre_at.max(field.cell), &clear) {
        let order = from_one_end(row);
        let joined = order.windows(2).all(|w| clear(w[0], w[1]));
        match nearest_cut(e, from, z, &order) {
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
    splice_detours(e, detours, z);
    missed
}

/// Whether the straight way from `a` to `b` keeps the tool's middle `centre_at` from the walls,
/// within a tenth of a cell.
fn keeps_clear(field: &Field, centre_at: f64, a: P, b: P) -> bool {
    let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / field.cell).ceil() as usize).max(1);
    (0..=steps).all(|k| {
        let t = k as f64 / steps as f64;
        field.sample(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= centre_at - field.cell * 0.1
    })
}

/// The spots sorted into rows, each cut in one stroke.
fn spot_rows(spots: &[P], link: f64, clear: &dyn Fn(P, P) -> bool) -> std::collections::BTreeMap<usize, Vec<P>> {
    // Spots in a row, as along a strip the passes missed, are cut in one stroke: those a tool's
    // width apart or less, with a clear way between, go together, in order from one end.
    let mut group: Vec<usize> = (0..spots.len()).collect();
    for i in 0..spots.len() {
        for j in i + 1..spots.len() {
            let (a, b) = (spots[i], spots[j]);
            if (a[0] - b[0]).hypot(a[1] - b[1]) <= link && clear(a, b) {
                let (ri, rj) = (set_root(&mut group, i), set_root(&mut group, j));
                group[ri] = rj;
            }
        }
    }
    let mut rows: std::collections::BTreeMap<usize, Vec<P>> = std::collections::BTreeMap::new();
    for (i, spot) in spots.iter().enumerate() {
        let r = set_root(&mut group, i);
        rows.entry(r).or_default().push(*spot);
    }
    rows
}

/// A row's spots in the order they are cut.
fn from_one_end(mut row: Vec<P>) -> Vec<P> {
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
    order
}

/// Where the moves since `from` come nearest one of these spots: how near, the move, how far
/// along it, the point there, and the spot.
fn nearest_cut(e: &Emit, from: usize, z: f64, order: &[P]) -> Option<(f64, usize, f64, P, usize)> {
    // The nearest point of a move cutting at this depth from a point at this depth, to any spot.
    let mut best: Option<(f64, usize, f64, P, usize)> = None;
    for i in from + 1..e.moves.len() {
        let (a, b) = (e.moves[i - 1].p, e.moves[i].p);
        if e.moves[i].rapid || (a[2] - z).abs() > crate::geometry::geom::SAME || (b[2] - z).abs() > crate::geometry::geom::SAME {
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
    best
}

/// Puts each detour among the moves, before the move it leaves from, at height `z`.
fn splice_detours(e: &mut Emit, mut detours: Vec<Detour>, z: f64) {
    // From the last, so the places found stay where they are; along one move, the furthest first.
    detours.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (i, _, q, way) in detours.into_iter().rev() {
        let at = |p: P| Move { p: [p[0], p[1], z], rapid: false, join: false };
        let mut moves = vec![at(q)];
        moves.extend(way.into_iter().map(at));
        moves.push(at(q));
        moves.dedup_by(|a, b| (a.p[0] - b.p[0]).hypot(a.p[1] - b.p[1]) < crate::geometry::geom::SAME);
        e.moves.splice(i..i, moves);
    }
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
    let mut down = (last[2] - z).abs() < crate::geometry::geom::SAME;
    let clear = |a: P, b: P| keeps_clear(field, centre_at, a, b);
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
fn safe_route(field: &Field, from: P, to: P, min: f64) -> Option<Vec<P>> {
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
            return Some(chain_back(&came, start, i, to, &centre));
        }
        let (x, y) = ((i % nx) as i64, (i / nx) as i64);
        for (dx, dy, step) in NEIGHBOURS {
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

/// The way back from cell `i` along the cells each was reached from, turned round: the middles
/// of the cells after `start`, then `to` itself.
fn chain_back(came: &[u32], start: usize, i: usize, to: P, centre: &dyn Fn(usize) -> P) -> Vec<P> {
    let mut chain = vec![to];
    let mut k = came[i];
    while k != u32::MAX && k as usize != start {
        chain.push(centre(k as usize));
        k = came[k as usize];
    }
    chain.reverse();
    chain
}

/// The fewest corners of a chain that still keep each straight stretch where `clear` allows.
fn straighten(from: P, chain: &[P], clear: &dyn Fn(P, P) -> bool) -> Vec<P> {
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
