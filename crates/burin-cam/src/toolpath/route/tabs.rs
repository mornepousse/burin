//! Tabs: where they sit along a shape, kept off its corners, spread evenly or carried from the drawing.

use super::*;

/// The stretches of a closed loop `total` long the tool stays up over for its tabs, measured from
/// a start `shift` further on than the one they were spaced from (each also a loop before and
/// after, for one across the start).
pub(in crate::toolpath) fn tab_spans(pts: &[P], total: f64, op: &Op, shift: f64) -> Vec<(f64, f64)> {
    let mids: Vec<f64> = if !op.placed_tabs() {
        let even: Vec<f64> = (0..op.tab_count)
            .map(|i| (total * (i as f64 + 0.5) / op.tab_count as f64 - shift).rem_euclid(total.max(burin_geometry::geom::NIL)))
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

/// How far along its path the tool stays up to leave a tab of the length asked for: its width takes
/// half of itself out of the material at each end.
fn tab_reach(op: &Op) -> f64 {
    op.tab_length + op.tool.dia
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

/// Evenly spaced tab places (`even`, distances round the closed loop `pts`) moved to the nearest
/// place on a straight side, clear of its corners by `clear` and long enough for the tab: a tab
/// on a corner or a curve holds badly and is hard to clean off. Sides that run on in nearly the
/// same direction count as one. A place with no straight side near enough (a circle) stays.
pub(in crate::toolpath) fn off_corners(pts: &[P], total: f64, even: &[f64], tab: f64, clear: f64) -> Vec<f64> {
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

/// Where a toolpath's tabs are on its shapes, to show them: those put by hand, or else where
/// Burin spreads them (kept off corners when asked), measured on the shapes themselves.
pub fn tabs_to_show(op: &Op) -> Vec<P> {
    if op.placed_tabs() {
        return op.tab_spots.clone();
    }
    let mut out = Vec::new();
    for path in op.paths.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let mut route = path.pts.clone();
        route.push(path.pts[0]);
        let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        let even: Vec<f64> = (0..op.tab_count).map(|i| total * (i as f64 + 0.5) / op.tab_count as f64).collect();
        let stations = if op.tabs_off_corners { off_corners(&path.pts, total, &even, tab_reach(op), op.tool.dia) } else { even };
        out.extend(stations.into_iter().map(|s| along(&route, s.rem_euclid(total.max(burin_geometry::geom::NIL)))));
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
                    let share = gone / length(old).max(burin_geometry::geom::NIL);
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
pub fn tabs_wanted(op: &Op) -> bool {
    !op.tab_spots.is_empty() || (!op.tabs_by_hand && op.tab_count > 0)
}

impl Op {
    /// Whether the tabs are those put on the drawing (maybe none yet) rather than spread by Burin.
    pub fn placed_tabs(&self) -> bool {
        self.tabs_by_hand || !self.tab_spots.is_empty()
    }
}
