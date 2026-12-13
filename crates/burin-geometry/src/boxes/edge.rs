//! One edge of a panel: plain, or cut into fingers and gaps that match the edge of the panel it meets.

/// Which of the two panels meeting along an edge has a finger at each end of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EdgeSide {
    /// Fingers at the ends, gaps between.
    Keeps,
    /// Gaps at the ends, where the other panel's fingers go.
    Gives,
}

/// A panel's corner: kept whole, or cut out where another panel's corner goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Corner {
    Kept,
    Cut,
}

/// An edge of a panel, from one corner to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Edge {
    length: f64,
    /// The board's thickness: how deep the gaps go, and how far in a cut corner starts.
    t: f64,
    /// How many fingers and gaps share the edge between its two corners; none on a plain edge.
    count: usize,
    side: EdgeSide,
}

impl Edge {
    /// An edge of `length` between two panels of thickness `t`, cut into an odd number of fingers
    /// and gaps as near `finger` wide as fits, between the corners.
    pub(super) fn fingers(length: f64, t: f64, finger: f64) -> Edge {
        let between = length - 2.0 * t;
        // Odd, so both ends are alike; at least three, so the two panels hold each other.
        let wanted = (between / finger).round().max(1.0) as usize;
        let count = if wanted.is_multiple_of(2) { wanted + 1 } else { wanted }.max(3);
        Edge { length, t, count, side: EdgeSide::Keeps }
    }

    /// A straight edge with nothing to meet, on a board `t` thick.
    pub(super) fn plain(length: f64, t: f64) -> Edge {
        Edge { length, t, count: 0, side: EdgeSide::Keeps }
    }

    /// The same edge, seen from the panel on `side`.
    pub(super) fn side(self, side: EdgeSide) -> Edge {
        Edge { side, ..self }
    }

    pub(super) fn length(&self) -> f64 {
        self.length
    }

    /// Whether it keeps material at its two ends.
    pub(super) fn keeps_ends(&self) -> bool {
        self.count == 0 || self.side == EdgeSide::Keeps
    }

    /// How wide each gap is, with `play` left on it.
    pub(super) fn gap(&self, play: f64) -> f64 {
        if self.count == 0 {
            return f64::MAX;
        }
        self.step() + play
    }

    /// The width of one finger or gap, before play.
    fn step(&self) -> f64 {
        (self.length - 2.0 * self.t) / self.count.max(1) as f64
    }

    /// The edge's outline, as (distance along it, depth into the panel) points, from the corner
    /// it starts at to the one it ends at; a cut corner starts or ends it a thickness in. Fingers
    /// are `play` narrower than their gaps.
    pub(super) fn profile(&self, play: f64, start: Corner, end: Corner) -> Vec<[f64; 2]> {
        let t = self.t;
        // Stretches of the edge, each kept whole (depth 0) or cut to the board's depth.
        let mut stretches: Vec<(f64, f64, f64)> = Vec::new();
        let corner_depth = |c: Corner| if c == Corner::Kept { 0.0 } else { t };
        stretches.push((0.0, t, corner_depth(start)));
        if self.count == 0 {
            stretches.push((t, self.length - t, 0.0));
        } else {
            let step = self.step();
            for k in 0..self.count {
                let kept = (k % 2 == 0) == (self.side == EdgeSide::Keeps);
                stretches.push((t + k as f64 * step, t + (k + 1) as f64 * step, if kept { 0.0 } else { t }));
            }
        }
        stretches.push((self.length - t, self.length, corner_depth(end)));
        // Play: every kept stretch gives half of it at each side it shares with a cut one.
        let half = play / 2.0;
        for i in 1..stretches.len() {
            let (before, after) = (stretches[i - 1].2, stretches[i].2);
            if before == 0.0 && after > 0.0 {
                stretches[i - 1].1 -= half;
                stretches[i].0 -= half;
            } else if before > 0.0 && after == 0.0 {
                stretches[i - 1].1 += half;
                stretches[i].0 += half;
            }
        }
        // A cut corner is the board's thickness in on both edges: the outline turns at (t, t),
        // so it starts or ends at `t` along the edge.
        if let Some(first) = stretches.first_mut() {
            if start == Corner::Cut {
                first.0 = t;
            }
        }
        if let Some(last) = stretches.last_mut() {
            if end == Corner::Cut {
                last.1 = self.length - t;
            }
        }
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for (from, to, depth) in stretches {
            for p in [[from, depth], [to, depth]] {
                let same = pts.last().is_some_and(|q| (q[0] - p[0]).abs() < 1e-9 && (q[1] - p[1]).abs() < 1e-9);
                if !same {
                    pts.push(p);
                }
            }
        }
        pts
    }
}
