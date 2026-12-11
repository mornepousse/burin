//! The outlines a pocket's raster rows end on, for going from one row to the next along the edge.

use super::*;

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
    pub(super) fn new(loops: &'a [Vec<P>], ends: impl Iterator<Item = P>, near: f64) -> Self {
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
    pub(super) fn walk(&self, from: P, to: P) -> Option<Vec<P>> {
        let (k, a) = self.place(from)?;
        let (k2, b) = self.place(to)?;
        if k != k2 {
            return None;
        }
        let (total, along) = &self.lengths[k];
        let tiny = (self.near * 0.01).max(crate::geometry::geom::SAME);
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
