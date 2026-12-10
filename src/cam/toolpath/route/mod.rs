//! Going along one shape: where the cut starts, where the tabs stand, and the walk round with its ramp.

use super::*;
pub(super) use starts::*;
pub(super) use tabs::*;
pub use tabs::{carry_tabs, nearest_on_paths, spread_tabs};

mod starts;
mod tabs;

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
