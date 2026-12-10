//! Going along one shape: where the cut starts, where the tabs stand, and the walk round with its ramp.

use super::*;

/// The point a distance along a route.
pub(super) fn along(route: &[P], mut s: f64) -> P {
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if s <= len && len > 0.0 {
            let t = s / len;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        s -= len;
    }
    *route.last().unwrap_or(&[0.0, 0.0])
}

/// The stretches of a closed loop `total` long the tool stays up over for its tabs, measured from
/// a start `shift` further on than the one they were spaced from (each also a loop before and
/// after, for one across the start).
pub(super) fn tab_spans(pts: &[P], total: f64, op: &Op, shift: f64) -> Vec<(f64, f64)> {
    let mids: Vec<f64> = if op.tab_spots.is_empty() {
        let even: Vec<f64> = (0..op.tab_count)
            .map(|i| (total * (i as f64 + 0.5) / op.tab_count as f64 - shift).rem_euclid(total.max(crate::geom::NIL)))
            .collect();
        if op.tabs_off_corners {
            off_corners(pts, total, &even, tab_reach(op), op.tool.dia)
        } else {
            even
        }
    } else {
        // The drawing's tabs on this loop: those no further from it than the cut is from its
        // shape, at the place on the loop nearest each.
        let reach = op.tool.dia / 2.0 + op.allowance.abs() + op.last_allowance.abs() + op.tool.dia * 0.01;
        op.tab_spots.iter().filter_map(|spot| nearest_station(pts, *spot).filter(|(_, d)| *d <= reach).map(|(s, _)| s)).collect()
    };
    let mut out = Vec::new();
    for mid in mids {
        for m in [mid - total, mid, mid + total] {
            out.push((m - tab_reach(op) / 2.0, m + tab_reach(op) / 2.0));
        }
    }
    out
}

/// Evenly spaced tab places (`even`, distances round the closed loop `pts`) moved to the nearest
/// place on a straight side, clear of its corners by `clear` and long enough for the tab: a tab
/// on a corner or a curve holds badly and is hard to clean off. Sides that run on in nearly the
/// same direction count as one. A place with no straight side near enough (a circle) stays.
/// Other CAM programs place their tabs this way.
pub(super) fn off_corners(pts: &[P], total: f64, even: &[f64], tab: f64, clear: f64) -> Vec<f64> {
    let n = pts.len();
    if n < 3 || total <= 0.0 {
        return even.to_vec();
    }
    // The straight stretches: runs of pieces turning less than 3 degrees from one to the next.
    let dir = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        (b[1] - a[1]).atan2(b[0] - a[0])
    };
    let turn = |i: usize| {
        let d = dir(i) - dir((i + n - 1) % n);
        (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let len = |i: usize| (pts[(i + 1) % n][0] - pts[i][0]).hypot(pts[(i + 1) % n][1] - pts[i][1]);
    let mut start_at = vec![0.0; n + 1];
    for i in 0..n {
        start_at[i + 1] = start_at[i] + len(i);
    }
    let mut good: Vec<(f64, f64)> = Vec::new();
    let mut i = 0;
    while i < n {
        let (from, mut length) = (start_at[i], len(i));
        let mut j = i + 1;
        while j < n && turn(j).abs() < 3f64.to_radians() {
            length += len(j);
            j += 1;
        }
        let (a, b) = (from + clear + tab / 2.0, from + length - clear - tab / 2.0);
        if b >= a {
            good.push((a, b));
        }
        i = j;
    }
    if good.is_empty() {
        return even.to_vec();
    }
    let gap = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(total);
        d.min(total - d)
    };
    let mut placed: Vec<f64> = Vec::new();
    for &want in even {
        // The nearest place on a straight stretch, then whether it's free of the tabs already placed.
        let mut options: Vec<f64> = good.iter().flat_map(|&(a, b)| [want.clamp(a, b), a, b]).collect();
        options.sort_by(|x, y| gap(*x, want).total_cmp(&gap(*y, want)));
        let pick = options
            .into_iter()
            .find(|s| placed.iter().all(|p| gap(*p, *s) > tab * 1.5))
            .filter(|s| gap(*s, want) < total / even.len().max(1) as f64 / 2.0);
        placed.push(pick.unwrap_or(want));
    }
    placed
}

/// `count` tabs on each closed shape, spread evenly along it from its start, as Burin spaces them
/// when none are put by hand: the places to put on the drawing to start from.
pub fn spread_tabs(paths: &[Path], count: usize) -> Vec<P> {
    let mut out = Vec::new();
    for path in paths.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let mut route = path.pts.clone();
        route.push(path.pts[0]);
        let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        out.extend((0..count).map(|i| along(&route, total * (i as f64 + 0.5) / count as f64)));
    }
    out
}

/// Tabs on shapes `before` carried onto the same shapes changed (`after`): each at the same
/// piece of its shape and the same share along it when the shape has as many points as before,
/// else at the same share of the way round it; when the shapes aren't the same number, at the
/// place on them nearest where it was.
pub fn carry_tabs(before: &[Path], after: &[Path], tabs: &[P]) -> Vec<P> {
    let length = |p: &Path| p.segments().map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum::<f64>();
    tabs.iter()
        .map(|spot| {
            // Where it is on the shapes before: which shape, which piece, how far along it.
            let mut best: Option<(f64, usize, usize, f64, f64)> = None;
            for (i, path) in before.iter().enumerate() {
                let mut gone = 0.0;
                for (k, (a, b)) in path.segments().enumerate() {
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 0.0 { (((spot[0] - a[0]) * dx + (spot[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let d = (a[0] + dx * t - spot[0]).hypot(a[1] + dy * t - spot[1]);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, i, k, t, gone + t * len2.sqrt()));
                    }
                    gone += len2.sqrt();
                }
            }
            let Some((_, i, k, t, gone)) = best else { return *spot };
            match (before.len() == after.len(), before.get(i), after.get(i)) {
                (true, Some(old), Some(new)) if old.pts.len() == new.pts.len() && old.closed == new.closed => {
                    let (a, b) = new.segments().nth(k).unwrap_or((new.pts[0], new.pts[0]));
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                }
                (true, Some(old), Some(new)) => {
                    let share = gone / length(old).max(crate::geom::NIL);
                    let mut route = new.pts.clone();
                    if new.closed {
                        route.push(new.pts[0]);
                    }
                    along(&route, share * length(new))
                }
                _ => nearest_on_paths(after, *spot).map_or(*spot, |(q, _)| q),
            }
        })
        .collect()
}

/// The point of these shapes nearest `at`, and how far it is.
pub fn nearest_on_paths(paths: &[Path], at: P) -> Option<(P, f64)> {
    paths
        .iter()
        .flat_map(|p| p.segments())
        .map(|(a, b)| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + dx * t, a[1] + dy * t];
            (q, (q[0] - at[0]).hypot(q[1] - at[1]))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// Whether a toolpath leaves tabs on its loops: some counted, or some put on the drawing.
pub(super) fn tabs_wanted(op: &Op) -> bool {
    op.tab_count > 0 || !op.tab_spots.is_empty()
}

/// A closed loop started `s` along it from its first point (the point put in there).
pub(super) fn restart_at(pts: &[P], s: f64) -> Vec<P> {
    let n = pts.len();
    let mut acc = 0.0;
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if acc + len >= s && len > 0.0 {
            let t = ((s - acc) / len).clamp(0.0, 1.0);
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let near = |q: P| (q[0] - p[0]).hypot(q[1] - p[1]) < crate::geom::SAME;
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

/// The route's points from its start up to `s` along it, ending at that place.
pub(super) fn route_to(route: &[P], s: f64) -> Vec<(P, f64)> {
    let mut out = vec![(route[0], 0.0)];
    let mut acc = 0.0;
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if acc + len >= s {
            out.push((along(route, s), s));
            return out;
        }
        acc += len;
        out.push((w[1], acc));
    }
    out
}

/// Starts a closed loop at the one of its points nearest to where the tool is.
pub(super) fn start_near(pts: &mut Vec<P>, at: P) {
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

/// Starts a closed loop at its point nearest to `target`, adding one there if need be.
pub(super) fn start_loop_near_point(pts: &mut Vec<P>, target: P) {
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
    if (first[0] - best.2[0]).hypot(first[1] - best.2[1]) > crate::geom::SAME
        && (last[0] - best.2[0]).hypot(last[1] - best.2[1]) > crate::geom::SAME
    {
        pts.insert(0, best.2);
    } else if (last[0] - best.2[0]).hypot(last[1] - best.2[1]) <= crate::geom::SAME {
        pts.rotate_right(1);
    }
}

/// Starts each worked-out loop level with the start of the shape it came from.
pub(super) fn start_from_shapes(items: &mut [(Vec<P>, bool)], paths: &[Path], reach: f64) {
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

/// A point on the box around a shape, counted round from the top left.
pub(super) fn spot_on_box(pts: &[P], place: u8) -> Option<P> {
    let (lo, hi) = bbox([&Path::closed(pts.to_vec())])?;
    let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    Some(
        [[lo[0], hi[1]], [mx, hi[1]], [hi[0], hi[1]], [hi[0], my], [hi[0], lo[1]], [mx, lo[1]], [lo[0], lo[1]], [lo[0], my]]
            [place.min(7) as usize],
    )
}

/// An open line starts from whichever end is nearer the chosen point.
pub(super) fn start_line_at(pts: &mut [P], place: u8) {
    let Some(target) = spot_on_box(pts, place) else { return };
    let far = |p: P| (p[0] - target[0]).hypot(p[1] - target[1]);
    if far(pts[pts.len() - 1]) < far(pts[0]) {
        pts.reverse();
    }
}

/// Cuts along a loop at depth `z`, optionally ramping in and leaving tabs.
/// How far along its path the tool stays up to leave a tab of the length asked for: its width takes
/// half of itself out of the material at each end.
pub(super) fn tab_reach(op: &Op) -> f64 {
    op.tab_length + op.tool.dia
}

pub(super) fn walk(e: &mut Emit, pts: &[P], closed: bool, z: f64, op: &Op, ramp_from: Option<f64>, tab_z: Option<f64>) {
    walk_from(e, pts, closed, z, op, ramp_from, tab_z, 0.0, true);
}

/// Cuts along a loop as `walk` does, its tabs where they stand on the loop started `shift` further
/// back, and with `recut` false leaving out the cut at depth along a ramp's stretch.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_from(
    e: &mut Emit,
    pts: &[P],
    closed: bool,
    z: f64,
    op: &Op,
    ramp_from: Option<f64>,
    tab_z: Option<f64>,
    shift: f64,
    recut: bool,
) {
    let ramp_length = ramp_from.map_or(0.0, |from| ramp_distance(op, from, z));
    if pts.len() < 2 {
        return;
    }
    let mut route: Vec<P> = pts.to_vec();
    if closed {
        route.push(pts[0]);
    }
    let mut stations = vec![0.0];
    for w in route.windows(2) {
        stations.push(stations.last().copied().unwrap_or(0.0) + ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt());
    }
    let total = stations.last().copied().unwrap_or(0.0);
    if total <= 0.0 {
        return;
    }
    let tabs: Vec<(f64, f64)> = match tab_z {
        Some(_) if tabs_wanted(op) => tab_spans(pts, total, op, shift),
        _ => Vec::new(),
    };
    let ramp_len = ramp_length.min(total);
    let height = |s: f64, after_tab_edge: bool| -> f64 {
        let mut h = z;
        if let Some(from) = ramp_from {
            if s < ramp_len {
                h = from + (z - from) * s / ramp_len.max(crate::geom::SAME);
            }
        }
        if let Some(top) = tab_z {
            let eps = if after_tab_edge { 1e-9 } else { -1e-9 };
            if tabs.iter().any(|(a, b)| s + eps > *a && s + eps < *b) {
                h = h.max(top);
            }
        }
        h
    };
    let mut breaks: Vec<f64> = stations.clone();
    for (a, b) in &tabs {
        breaks.extend([*a, *b].into_iter().filter(|s| *s > 0.0 && *s < total));
    }
    if ramp_len > 0.0 {
        breaks.push(ramp_len);
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() < crate::geom::SAME);
    let position = |s: f64| -> P {
        let i = stations.partition_point(|v| *v < s).clamp(1, route.len() - 1);
        let (a, b) = (route[i - 1], route[i]);
        let span = (stations[i] - stations[i - 1]).max(crate::geom::NIL);
        let t = ((s - stations[i - 1]) / span).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    // When following a model, keep steps short enough to trace its surface.
    let step = e.project.map(|g| g.cell);
    let mut prev: Option<f64> = None;
    for s in breaks.iter().copied() {
        let p = position(s);
        if let (Some(cell), Some(prev)) = (step, prev) {
            let n = ((s - prev) / cell).floor() as usize;
            for k in 1..=n {
                let si = prev + (s - prev) * k as f64 / (n + 1) as f64;
                let q = position(si);
                e.feed(q[0], q[1], height(si, true));
            }
        }
        let (before, after) = (height(s, false), height(s, true));
        if prev.is_some() {
            e.feed(p[0], p[1], before);
        }
        if prev.is_none() || (after - before).abs() > crate::geom::NIL {
            e.feed(p[0], p[1], after);
        }
        prev = Some(s);
    }
    // A ramp on a closed loop leaves its first stretch shallow, so cut it again at depth, tabs left standing.
    if recut && closed && ramp_len > 0.0 {
        let flat = |s: f64, after_tab_edge: bool| -> f64 {
            let eps = if after_tab_edge { 1e-9 } else { -1e-9 };
            match tab_z {
                Some(top) if tabs.iter().any(|(a, b)| s + eps > *a && s + eps < *b) => z.max(top),
                _ => z,
            }
        };
        for s in breaks.into_iter().filter(|s| *s > 0.0 && *s <= ramp_len + crate::geom::NIL) {
            let p = position(s);
            let (before, after) = (flat(s, false), flat(s, true));
            e.feed(p[0], p[1], before);
            if (after - before).abs() > crate::geom::NIL {
                e.feed(p[0], p[1], after);
            }
        }
    }
}

/// How far along a closed loop the place nearest `spot` is, and how far that place is from it.
fn nearest_station(pts: &[P], spot: P) -> Option<(f64, f64)> {
    let n = pts.len();
    let mut acc = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 { (((spot[0] - a[0]) * dx + (spot[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (a[0] + dx * t - spot[0]).hypot(a[1] + dy * t - spot[1]);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((acc + t * len2.sqrt(), d));
        }
        acc += len2.sqrt();
    }
    best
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
    if d.abs() < crate::geom::NIL {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let centre = [a[0] + (cy * b2 - by * c2) / d, a[1] + (bx * c2 - cx * b2) / d];
    let r = (a[0] - centre[0]).hypot(a[1] - centre[1]);
    let tol = (r * 1e-3).max(crate::geom::NEAR);
    pts.iter().all(|p| ((p[0] - centre[0]).hypot(p[1] - centre[1]) - r).abs() <= tol).then_some((centre, r))
}

/// Where a shape starts at a corner, its offset loop goes round that corner on an arc, and
/// every point of the arc is as near the start. The loop starts where the arc
/// begins, in the direction of travel, as the saved jobs show on a keyhole whose start is the
/// corner where the round part meets the neck.
fn start_at_corner_arc(pts: &mut Vec<P>, start: P, before: P, after: P) {
    let unit = |a: P, b: P| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        (l > crate::geom::SAME).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
    };
    let (Some(din), Some(dout)) = (unit(before, start), unit(start, after)) else { return };
    let turn = (din[0] * dout[1] - din[1] * dout[0]).atan2(din[0] * dout[0] + din[1] * dout[1]);
    if turn.abs() < 5f64.to_radians() || pts.len() < 3 {
        return;
    }
    let d = (pts[0][0] - start[0]).hypot(pts[0][1] - start[1]);
    if d < crate::geom::NEAR {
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
    if (e1[0] - e2[0]).hypot(e1[1] - e2[1]) < crate::geom::NEAR
        || distance_to_path(e1, &line) > d * 0.05 + 1e-3
        || distance_to_path(e2, &line) > d * 0.05 + 1e-3
    {
        return;
    }
    // Along the loop from its start to the point nearest `q`.
    let along_to = |pts: &[P], q: P| {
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
    };
    // Both ends are as near the start: on two copies of one shape (the 80 cm plates' accessory
    // holes, 200 mm apart) a saved job starts one at each end, so the choice can't be told.
    for (first, second) in [(e1, e2), (e2, e1)] {
        let mut trial = pts.clone();
        start_loop_near_point(&mut trial, first);
        if along_to(&trial, second) <= arc * 1.5 + d * 0.05 {
            *pts = trial;
            return;
        }
    }
}
