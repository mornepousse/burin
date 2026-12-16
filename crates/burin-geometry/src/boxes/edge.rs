//! One edge of a panel: plain, or cut into fingers and gaps that match the edge of the panel it meets.

use super::nut::TSlot;

/// How much wider than the cutter the relief at an inside corner is, as a share of its radius
/// (whatever the job's unit).
const RELIEF_ROOM: f64 = 0.02;

/// Which of the two panels meeting along an edge has a finger at each end of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EdgeSide {
    /// Fingers at the ends, gaps between.
    Keeps,
    /// Gaps at the ends, where the other panel's fingers go.
    Gives,
}

/// A panel's corner: kept whole, or cut out where another panel's corner goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Corner {
    Kept,
    Cut,
}

/// An edge of a panel, from one corner to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edge {
    length: f64,
    /// The board's thickness: how deep the gaps go, and how far in a cut corner starts.
    t: f64,
    /// How many fingers and gaps share the edge between its two corners; none on a plain edge.
    count: usize,
    side: EdgeSide,
    /// A straight stretch with nothing to meet before the jointed part, and after it: where a panel
    /// goes on past the shorter one it meets.
    before: f64,
    after: f64,
    /// Its fingers are tenons through mortises in a plate, not fingers into another panel's gaps: no
    /// screw or nut goes in them.
    tenons: bool,
}

impl Edge {
    /// An edge of `length` between two panels of thickness `t`, cut into `count` fingers and gaps
    /// between the corners, made odd and at least three.
    pub(crate) fn counted(length: f64, t: f64, count: usize) -> Edge {
        Edge { length, t, count: odd(count), side: EdgeSide::Keeps, before: 0.0, after: 0.0, tenons: false }
    }

    /// A straight edge with nothing to meet, on a board `t` thick.
    pub(crate) fn plain(length: f64, t: f64) -> Edge {
        Edge { length, t, count: 0, side: EdgeSide::Keeps, before: 0.0, after: 0.0, tenons: false }
    }

    /// The same edge, seen from the panel on `side`.
    pub(crate) fn side(self, side: EdgeSide) -> Edge {
        Edge { side, ..self }
    }

    /// The same edge, its fingers tenons: through mortises in a plate.
    pub(crate) fn as_tenons(self) -> Edge {
        Edge { tenons: true, ..self }
    }

    /// Where this panel's own fingers between the corners are along it, before play.
    pub(crate) fn own_fingers(&self) -> Vec<[f64; 2]> {
        let step = self.step();
        let start = self.before + self.t;
        (0..self.count)
            .filter(|k| (k % 2 == 0) == (self.side == EdgeSide::Keeps))
            .map(|k| [start + k as f64 * step, start + (k + 1) as f64 * step])
            .collect()
    }

    /// The same edge, going on straight `before` its jointed part and `after` it.
    pub(crate) fn extended(self, before: f64, after: f64) -> Edge {
        Edge { before, after, ..self }
    }

    /// Its whole length, straight stretches included.
    pub(crate) fn length(&self) -> f64 {
        self.before + self.length + self.after
    }

    /// Whether its jointed part keeps material at its two ends.
    fn keeps_ends(&self) -> bool {
        self.count == 0 || self.side == EdgeSide::Keeps
    }

    /// Whether it keeps material where it starts.
    pub(crate) fn keeps_start(&self) -> bool {
        self.before > 0.0 || self.keeps_ends()
    }

    /// Whether it keeps material where it ends.
    pub(crate) fn keeps_end(&self) -> bool {
        self.after > 0.0 || self.keeps_ends()
    }

    /// How wide each gap is, with `play` left on it.
    pub(crate) fn gap(&self, play: f64) -> f64 {
        if self.count == 0 {
            return f64::MAX;
        }
        self.step() + play
    }

    /// How wide each finger is, with `play` taken off it.
    pub(crate) fn finger(&self, play: f64) -> f64 {
        if self.count == 0 {
            return f64::MAX;
        }
        self.step() - play
    }

    /// Where along the edge the middle of each of this panel's own fingers between the corners is: a
    /// screw goes through each, into the end of the other panel.
    pub(crate) fn screw_spots(&self) -> Vec<f64> {
        if self.tenons {
            return Vec::new();
        }
        let step = self.step();
        (0..self.count)
            .filter(|k| (k % 2 == 0) == (self.side == EdgeSide::Keeps))
            .map(|k| self.before + self.t + (k as f64 + 0.5) * step)
            .collect()
    }

    /// The width of one finger or gap, before play.
    pub(crate) fn step(&self) -> f64 {
        (self.length - 2.0 * self.t) / self.count.max(1) as f64
    }

    /// The edge's outline, as (distance along it, depth into the panel) points, from the corner
    /// it starts at to the one it ends at; a cut corner starts or ends it a thickness in. Fingers
    /// are `play` narrower than their gaps. With `nut`, a T-shaped slot for a nut goes into the middle of
    /// each gap between the corners, where the other panel's finger and its bolt go.
    pub(crate) fn profile(&self, play: f64, start: Corner, end: Corner, nut: Option<&TSlot>) -> Vec<[f64; 2]> {
        let mut stretches = self.stretches(start, end);
        Self::give_play(&mut stretches, play);
        self.cut_corner_ends(&mut stretches, start, end);
        self.outline(stretches, nut)
    }

    /// The stretches of the edge, each kept whole (depth 0) or cut to the board's depth, as
    /// (from, to, depth), before play.
    fn stretches(&self, start: Corner, end: Corner) -> Vec<(f64, f64, f64)> {
        let t = self.t;
        let mut stretches: Vec<(f64, f64, f64)> = Vec::new();
        let corner_depth = |c: Corner| if c == Corner::Kept { 0.0 } else { t };
        // Where it goes on straight, its jointed part ends as its fingers do, not as a corner does.
        let own = if self.keeps_ends() { 0.0 } else { t };
        let (start_depth, end_depth) =
            (if self.before > 0.0 { own } else { corner_depth(start) }, if self.after > 0.0 { own } else { corner_depth(end) });
        stretches.push((0.0, t, start_depth));
        if self.count == 0 {
            stretches.push((t, self.length - t, 0.0));
        } else {
            let step = self.step();
            for k in 0..self.count {
                let kept = (k % 2 == 0) == (self.side == EdgeSide::Keeps);
                stretches.push((t + k as f64 * step, t + (k + 1) as f64 * step, if kept { 0.0 } else { t }));
            }
        }
        stretches.push((self.length - t, self.length, end_depth));
        stretches
    }

    /// Play: every kept stretch gives half of it at each side it shares with a cut one.
    fn give_play(stretches: &mut [(f64, f64, f64)], play: f64) {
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
    }

    /// A cut corner is the board's thickness in on both edges: the outline turns at (t, t),
    /// so it starts or ends at `t` along the edge.
    fn cut_corner_ends(&self, stretches: &mut [(f64, f64, f64)], start: Corner, end: Corner) {
        let t = self.t;
        if let Some(first) = stretches.first_mut() {
            if start == Corner::Cut && self.before <= 0.0 {
                first.0 = t;
            }
        }
        if let Some(last) = stretches.last_mut() {
            if end == Corner::Cut && self.after <= 0.0 {
                last.1 = self.length - t;
            }
        }
    }

    /// The outline's points along the `stretches`, with the straight run-ins before and after the
    /// jointed part, and a nut's slot in the middle of each gap between the corners.
    fn outline(&self, stretches: Vec<(f64, f64, f64)>, nut: Option<&TSlot>) -> Vec<[f64; 2]> {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        if self.before > 0.0 {
            pts.push([-self.before, 0.0]);
            pts.push([0.0, 0.0]);
        }
        let gaps = 1..=self.count;
        for (i, (from, to, depth)) in stretches.into_iter().enumerate() {
            // A nut's slot in the middle of each gap between the corners.
            let slot = nut.filter(|_| depth > 0.0 && !self.tenons && gaps.contains(&i)).map(|n| n.outline((from + to) / 2.0, depth));
            let ends = [[from, depth]].into_iter().chain(slot.into_iter().flatten()).chain([[to, depth]]);
            for p in ends {
                let same = pts.last().is_some_and(|q| (q[0] - p[0]).abs() < 1e-9 && (q[1] - p[1]).abs() < 1e-9);
                if !same {
                    pts.push(p);
                }
            }
        }
        if self.after > 0.0 {
            pts.push([self.length, 0.0]);
            pts.push([self.length + self.after, 0.0]);
        }
        // From the start of its first straight stretch.
        for p in &mut pts {
            p[0] += self.before;
        }
        pts
    }
}

/// A count of fingers as it can be: odd, so both ends of an edge are alike, and at least three, so the
/// two panels hold each other.
pub(crate) fn odd(count: usize) -> usize {
    let count = count.max(3);
    if count.is_multiple_of(2) {
        count + 1
    } else {
        count
    }
}

/// The radius of the relief at an inside corner: a little wider than the cutter, so it cuts it whole.
pub(crate) fn relief_radius(cutter: f64) -> f64 {
    if cutter > 0.0 {
        cutter / 2.0 * (1.0 + RELIEF_ROOM)
    } else {
        0.0
    }
}
