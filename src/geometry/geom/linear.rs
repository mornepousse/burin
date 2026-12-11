//! `Linear`: how a shape is turned, mirrored, stretched or slanted about a point.

use super::{bbox, Path, NEAR, NIL, P, SAME};
use serde::{Deserialize, Serialize};

/// Two directions or lengths this near, as a share, count as the same one.
const ALIKE: f64 = 1e-6;

/// How a shape is turned, mirrored, stretched or slanted about a point: where a step of one
/// across goes, and a step of one up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Linear {
    across: P,
    up: P,
}

impl Linear {
    /// Everything stays as it is.
    pub const NONE: Linear = Linear { across: [1.0, 0.0], up: [0.0, 1.0] };

    /// What `f` does to a shape round `at`, wherever it takes it; none when `f` bends lines.
    pub fn of(f: &impl Fn(P) -> P, at: P) -> Option<Linear> {
        let from = f(at);
        let goes = |x: f64, y: f64| {
            let to = f([at[0] + x, at[1] + y]);
            [to[0] - from[0], to[1] - from[1]]
        };
        let found = Linear { across: goes(1.0, 0.0), up: goes(0.0, 1.0) };
        let (far, wanted) = (goes(100.0, -100.0), found.of_step([100.0, -100.0]));
        let off = (far[0] - wanted[0]).hypot(far[1] - wanted[1]);
        (off <= ALIKE * (1.0 + far[0].hypot(far[1]))).then_some(found)
    }

    /// Where a step goes.
    fn of_step(self, d: P) -> P {
        [self.across[0] * d[0] + self.up[0] * d[1], self.across[1] * d[0] + self.up[1] * d[1]]
    }

    /// Where `p` goes, `centre` staying put.
    pub fn about(self, centre: P, p: P) -> P {
        let d = self.of_step([p[0] - centre[0], p[1] - centre[1]]);
        [centre[0] + d[0], centre[1] + d[1]]
    }

    /// `first`, and then this.
    #[must_use]
    pub fn after(self, first: Linear) -> Linear {
        Linear { across: self.of_step(first.across), up: self.of_step(first.up) }
    }

    /// What undoes it, unless it flattens shapes.
    pub fn undone(self) -> Option<Linear> {
        let k = self.area();
        self.keeps_shapes().then(|| Linear { across: [self.up[1] / k, -self.across[1] / k], up: [-self.up[0] / k, self.across[0] / k] })
    }

    /// The same, for a shape drawn `x` times as wide and `y` times as tall to begin with.
    #[must_use]
    pub fn of_stretched(self, x: f64, y: f64) -> Linear {
        Linear { across: [self.across[0] * x, self.across[1] * x], up: [self.up[0] * y, self.up[1] * y] }
    }

    /// How much longer a step across gets, and a step up.
    pub fn stretch(self) -> [f64; 2] {
        [self.across[0].hypot(self.across[1]), self.up[0].hypot(self.up[1])]
    }

    /// Which way a step across goes, in degrees.
    pub fn angle(self) -> f64 {
        self.across[1].atan2(self.across[0]).to_degrees()
    }

    pub fn mirrors(self) -> bool {
        self.area() < 0.0
    }

    /// How much bigger areas get; below nothing when it mirrors.
    fn area(self) -> f64 {
        self.across[0] * self.up[1] - self.across[1] * self.up[0]
    }

    /// Whether it leaves shapes as they are.
    pub fn is_none(self) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < SAME;
        near(self.across[0], 1.0) && near(self.across[1], 0.0) && near(self.up[0], 0.0) && near(self.up[1], 1.0)
    }

    /// Whether what it makes of a shape is still one: not flattened to a line, nor lost.
    pub fn keeps_shapes(self) -> bool {
        let [x, y] = self.stretch();
        x.is_finite() && y.is_finite() && x > NIL && y > NIL && self.area().abs() > ALIKE * x * y
    }

    /// Whether a square corner stays square.
    pub fn keeps_corners(self) -> bool {
        let [x, y] = self.stretch();
        (self.across[0] * self.up[0] + self.across[1] * self.up[1]).abs() <= ALIKE * x * y
    }

    /// Whether a shape keeps its proportions: only turned, mirrored or resized.
    pub fn keeps_proportions(self) -> bool {
        let [x, y] = self.stretch();
        self.keeps_corners() && (x - y).abs() <= ALIKE * x.max(y)
    }

    /// How much wider and taller it makes things, when that's all it does.
    pub fn only_stretches(self) -> Option<[f64; 2]> {
        let [x, y] = self.stretch();
        let straight = self.across[1].abs() <= SAME * x && self.up[0].abs() <= SAME * y;
        (straight && self.across[0] > 0.0 && self.up[1] > 0.0).then_some([x, y])
    }

    /// For a shape the same from its left and right, top and bottom: whether it ends up lying on
    /// its side (or not); none when it's slanting.
    pub fn lies_on_its_side(self) -> Option<bool> {
        let [x, y] = self.stretch();
        if self.across[1].abs() <= ALIKE * x && self.up[0].abs() <= ALIKE * y {
            Some(false)
        } else if self.across[0].abs() <= ALIKE * x && self.up[1].abs() <= ALIKE * y {
            Some(true)
        } else {
            None
        }
    }
}

/// What turned, stretched, mirrored or moved the lines `old` into `new`, point for point, each
/// landing within `tolerance` of it, as a share of their size. None when they were reshaped.
pub fn map_between(old: &[Path], new: &[Path], tolerance: f64) -> Option<impl Fn(P) -> P> {
    let matching = old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a.closed == b.closed && a.pts.len() == b.pts.len());
    if !matching {
        return None;
    }
    let pairs = || old.iter().zip(new).flat_map(|(a, b)| a.pts.iter().copied().zip(b.pts.iter().copied()));
    let (from, to) = pairs().next()?;
    let step = |(p, q): (P, P)| ([p[0] - from[0], p[1] - from[1]], [q[0] - to[0], q[1] - to[1]]);
    let length = |d: P| d[0].hypot(d[1]);
    // The point farthest from the first, then the one farthest off the line through both.
    let (u, gu) = pairs().map(step).max_by(|a, b| length(a.0).total_cmp(&length(b.0)))?;
    let off = |d: P| u[0] * d[1] - u[1] * d[0];
    let (v, gv) = pairs().map(step).max_by(|a, b| off(a.0).abs().total_cmp(&off(b.0).abs()))?;
    let k = u[0] * u[0] + u[1] * u[1];
    if k <= NIL {
        return None;
    }
    let by = if off(v).abs() > ALIKE * k {
        let solve = |x: P| {
            let (a, b) = ((x[0] * v[1] - x[1] * v[0]) / off(v), off(x) / off(v));
            [a * gu[0] + b * gv[0], a * gu[1] + b * gv[1]]
        };
        Linear { across: solve([1.0, 0.0]), up: solve([0.0, 1.0]) }
    } else {
        // All on one line: turned and resized.
        let (c, s) = ((gu[0] * u[0] + gu[1] * u[1]) / k, (gu[1] * u[0] - gu[0] * u[1]) / k);
        Linear { across: [c, s], up: [-s, c] }
    };
    let map = move |p: P| {
        let d = by.about(from, p);
        [d[0] + to[0] - from[0], d[1] + to[1] - from[1]]
    };
    let (lo, hi) = bbox(new)?;
    let within = ((hi[0] - lo[0]).max(hi[1] - lo[1]) * tolerance).max(NEAR * tolerance);
    let fits = pairs().all(|(p, q)| {
        let at = map(p);
        (at[0] - q[0]).abs() <= within && (at[1] - q[1]).abs() <= within
    });
    fits.then_some(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::geom::star;

    fn close(a: P, b: P) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9
    }

    #[test]
    fn what_moved_a_shape_is_found_from_its_points() {
        let f = |p: P| [3.0 - 2.0 * p[0] + 0.5 * p[1], 1.0 + 0.25 * p[0] + p[1]];
        let old = vec![Path::closed(star([4.0, 2.0], 3.0, 1.0, 5))];
        let new = vec![Path::closed(old[0].pts.iter().map(|p| f(*p)).collect())];
        let found = map_between(&old, &new, 1e-6).expect("it is only placed");
        assert!(close(found([10.0, -4.0]), f([10.0, -4.0])));
        let mut bent = new.clone();
        bent[0].pts[2][0] += 0.1;
        assert!(map_between(&old, &bent, 1e-6).is_none(), "one point pulled out of place");
        let line = |a: P, b: P| vec![Path::open(vec![a, b])];
        let turned = map_between(&line([1.0, 1.0], [3.0, 1.0]), &line([0.0, 0.0], [0.0, 4.0]), 1e-6).unwrap();
        assert!(close(turned([2.0, 1.0]), [0.0, 2.0]), "a line alone: turned and twice as long");
    }

    #[test]
    fn it_undoes_itself_and_knows_what_it_does() {
        let quarter = Linear::of(&|p: P| [7.0 - p[1], p[0]], [2.0, 5.0]).unwrap();
        assert_eq!(quarter.lies_on_its_side(), Some(true));
        assert!(quarter.keeps_proportions() && !quarter.mirrors());
        assert!(quarter.after(quarter.undone().unwrap()).is_none());
        let slanted = Linear::of(&|p: P| [p[0] + p[1], p[1]], [0.0, 0.0]).unwrap();
        assert!(slanted.keeps_shapes() && !slanted.keeps_corners());
        assert!(!Linear::of(&|p: P| [p[0], 0.0], [0.0, 0.0]).unwrap().keeps_shapes(), "flattened");
        assert!(Linear::of(&|p: P| [p[0] * p[0], p[1]], [0.0, 0.0]).is_none(), "bent");
        assert_eq!(Linear::of(&|p: P| [2.0 * p[0], 3.0 * p[1]], [1.0, 1.0]).unwrap().only_stretches(), Some([2.0, 3.0]));
    }
}
