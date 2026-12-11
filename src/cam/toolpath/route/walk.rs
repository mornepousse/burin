//! One walk along a route: where its tabs and its ramp stand, and the cut through them.

use super::*;

/// A route to cut along at the depth `z`: its points and how far along each one is, the tabs'
/// spans along it and the height of their tops, and the ramp it starts with.
pub(super) struct Walk {
    route: Vec<P>,
    stations: Vec<f64>,
    total: f64,
    tabs: Vec<(f64, f64)>,
    z: f64,
    ramp_from: Option<f64>,
    /// How far along the route the ramp ends: nothing without a ramp.
    pub(super) ramp_len: f64,
    tab_z: Option<f64>,
}

impl Walk {
    /// `None` for a route with no length.
    pub(super) fn new(pts: &[P], closed: bool, z: f64, op: &Op, ramp_from: Option<f64>, tab_z: Option<f64>, shift: f64) -> Option<Self> {
        let ramp_length = ramp_from.map_or(0.0, |from| ramp_distance(op, from, z));
        if pts.len() < 2 {
            return None;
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
            return None;
        }
        let tabs: Vec<(f64, f64)> = match tab_z {
            Some(_) if tabs_wanted(op) => tab_spans(pts, total, op, shift),
            _ => Vec::new(),
        };
        let ramp_len = ramp_length.min(total);
        Some(Self { route, stations, total, tabs, z, ramp_from, ramp_len, tab_z })
    }

    /// Whether the place `s` along the route is on a tab, looked at just after one's edge or just before.
    fn on_tab(&self, s: f64, after_tab_edge: bool) -> bool {
        let eps = if after_tab_edge { 1e-9 } else { -1e-9 };
        self.tabs.iter().any(|(a, b)| s + eps > *a && s + eps < *b)
    }

    /// The height of the cut at `s` along the route: down the ramp, at depth, or over a tab.
    fn height(&self, s: f64, after_tab_edge: bool) -> f64 {
        let mut h = self.z;
        if let Some(from) = self.ramp_from {
            if s < self.ramp_len {
                h = from + (self.z - from) * s / self.ramp_len.max(crate::geometry::geom::SAME);
            }
        }
        if let Some(top) = self.tab_z {
            if self.on_tab(s, after_tab_edge) {
                h = h.max(top);
            }
        }
        h
    }

    /// The height of the cut at `s` with no ramp: at depth, or over a tab.
    fn flat(&self, s: f64, after_tab_edge: bool) -> f64 {
        match self.tab_z {
            Some(top) if self.on_tab(s, after_tab_edge) => self.z.max(top),
            _ => self.z,
        }
    }

    /// The places along the route where the cut changes: its points, the tabs' edges and the ramp's end.
    pub(super) fn breaks(&self) -> Vec<f64> {
        let mut breaks: Vec<f64> = self.stations.clone();
        for (a, b) in &self.tabs {
            breaks.extend([*a, *b].into_iter().filter(|s| *s > 0.0 && *s < self.total));
        }
        if self.ramp_len > 0.0 {
            breaks.push(self.ramp_len);
        }
        breaks.sort_by(f64::total_cmp);
        breaks.dedup_by(|a, b| (*a - *b).abs() < crate::geometry::geom::SAME);
        breaks
    }

    /// The point `s` along the route.
    fn position(&self, s: f64) -> P {
        let (route, stations) = (&self.route, &self.stations);
        let i = stations.partition_point(|v| *v < s).clamp(1, route.len() - 1);
        let (a, b) = (route[i - 1], route[i]);
        let span = (stations[i] - stations[i - 1]).max(crate::geometry::geom::NIL);
        let t = ((s - stations[i - 1]) / span).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// Cuts from break to break, down the ramp and up over the tabs.
    pub(super) fn cut(&self, e: &mut Emit, breaks: &[f64]) {
        // When following a model, keep steps short enough to trace its surface.
        let step = e.project.map(|g| g.cell);
        let mut prev: Option<f64> = None;
        for s in breaks.iter().copied() {
            let p = self.position(s);
            if let (Some(cell), Some(prev)) = (step, prev) {
                let n = ((s - prev) / cell).floor() as usize;
                for k in 1..=n {
                    let si = prev + (s - prev) * k as f64 / (n + 1) as f64;
                    let q = self.position(si);
                    e.feed(q[0], q[1], self.height(si, true));
                }
            }
            let (before, after) = (self.height(s, false), self.height(s, true));
            if prev.is_some() {
                e.feed(p[0], p[1], before);
            }
            if prev.is_none() || (after - before).abs() > crate::geometry::geom::NIL {
                e.feed(p[0], p[1], after);
            }
            prev = Some(s);
        }
    }

    /// Cuts the ramp's stretch once more, at depth, the tabs left standing.
    pub(super) fn cut_ramp_stretch_again(&self, e: &mut Emit, breaks: Vec<f64>) {
        for s in breaks.into_iter().filter(|s| *s > 0.0 && *s <= self.ramp_len + crate::geometry::geom::NIL) {
            let p = self.position(s);
            let (before, after) = (self.flat(s, false), self.flat(s, true));
            e.feed(p[0], p[1], before);
            if (after - before).abs() > crate::geometry::geom::NIL {
                e.feed(p[0], p[1], after);
            }
        }
    }
}
