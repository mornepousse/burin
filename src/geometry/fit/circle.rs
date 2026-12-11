//! A circle, and the one nearest a run of points.

use crate::geometry::bezier::vectors::{add, dot, len, mul, sub, unit};
use crate::geometry::geom::P;

/// How many times a circle is brought nearer its points (a count): it settles in three or four.
const ROUNDS: usize = 8;

/// The widest circle worth calling one, in lengths of the run of points along it.
const WIDEST: f64 = 2000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub c: P,
    pub r: f64,
}

impl Circle {
    /// The circle nearest the points, unless they are in line.
    pub(super) fn nearest(pts: &[P]) -> Option<Circle> {
        let mut circle = Circle::first_guess(pts)?;
        let mut cost = circle.cost(pts);
        for _ in 0..ROUNDS {
            let Some(better) = circle.nearer(pts) else { break };
            let new = better.cost(pts);
            // Also stops on a number that isn't one.
            if !new.is_finite() || new >= cost {
                break;
            }
            (circle, cost) = (better, new);
        }
        let size = pts.iter().map(|p| len(sub(*p, pts[0]))).fold(0.0, f64::max);
        (circle.r.is_finite() && circle.r > crate::geometry::geom::SAME && circle.r < WIDEST * size).then_some(circle)
    }

    /// This circle moved to pass through the first and the last of the points, and as near the
    /// others as it then can. The same circle when these two are one point.
    pub(super) fn through_ends(self, pts: &[P]) -> Circle {
        let (Some(a), Some(b)) = (pts.first().copied(), pts.last().copied()) else { return self };
        let along = unit(sub(b, a));
        if len(along) < 0.5 {
            return self;
        }
        let (mid, across) = (mul(add(a, b), 0.5), [-along[1], along[0]]);
        // Its centre is somewhere on the line across the middle of the two.
        let mut h = dot(sub(self.c, mid), across);
        for _ in 0..ROUNDS {
            let c = add(mid, mul(across, h));
            let r = len(sub(a, c));
            let (mut top, mut under) = (0.0, 0.0);
            for p in pts {
                let d = len(sub(*p, c)).max(crate::geometry::geom::NIL);
                let slope = dot(across, sub(a, c)) / r.max(crate::geometry::geom::NIL) - dot(across, sub(*p, c)) / d;
                top += (d - r) * slope;
                under += slope * slope;
            }
            if under < 1e-24 {
                break;
            }
            h -= top / under;
        }
        let c = add(mid, mul(across, h));
        let r = len(sub(a, c));
        if r.is_finite() {
            Circle { c, r }
        } else {
            self
        }
    }

    /// How far outside the circle a point is (inside it, below zero).
    pub(super) fn off(&self, p: P) -> f64 {
        len(sub(p, self.c)) - self.r
    }

    /// Which way a point is from the centre, in radians.
    pub(super) fn angle(&self, p: P) -> f64 {
        (p[1] - self.c[1]).atan2(p[0] - self.c[0])
    }

    /// The point of the circle that way from its centre.
    pub(super) fn at(&self, angle: f64) -> P {
        add(self.c, mul([angle.cos(), angle.sin()], self.r))
    }

    /// The way one goes at `p`, round the circle.
    pub(super) fn way(&self, p: P, ccw: bool) -> P {
        let out = unit(sub(p, self.c));
        if ccw {
            [-out[1], out[0]]
        } else {
            [out[1], -out[0]]
        }
    }

    /// How far a straight side of this length bulges from the circle in its middle.
    pub(super) fn bulge(&self, side: f64) -> f64 {
        let half = (side / 2.0).min(self.r);
        self.r - (self.r * self.r - half * half).sqrt()
    }

    /// The squares of the points' distances from the circle, added up.
    pub(super) fn cost(&self, pts: &[P]) -> f64 {
        pts.iter().map(|p| self.off(*p).powi(2)).sum()
    }

    /// The circle that makes x² + y² nearest to a x + b y + c over the points (Kåsa's): worked out
    /// at once, a little small when the points are rough.
    fn first_guess(pts: &[P]) -> Option<Circle> {
        let n = pts.len() as f64;
        if pts.len() < 3 {
            return None;
        }
        let mid = mul(pts.iter().fold([0.0, 0.0], |m, p| add(m, *p)), 1.0 / n);
        let (mut uu, mut uv, mut vv, mut uq, mut vq, mut q) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for p in pts {
            let [u, v] = sub(*p, mid);
            let w = u * u + v * v;
            (uu, uv, vv) = (uu + u * u, uv + u * v, vv + v * v);
            (uq, vq, q) = (uq + u * w, vq + v * w, q + w);
        }
        let det = uu * vv - uv * uv;
        if det <= 1e-14 * (uu + vv) * (uu + vv) {
            return None;
        }
        let c = [(uq * vv - vq * uv) / (2.0 * det), (vq * uu - uq * uv) / (2.0 * det)];
        Some(Circle { c: add(c, mid), r: (dot(c, c) + q / n).sqrt() })
    }

    /// One step of Gauss and Newton's towards the points.
    fn nearer(&self, pts: &[P]) -> Option<Circle> {
        let mut m = [[0.0; 4]; 3];
        for p in pts {
            let d = sub(*p, self.c);
            let l = len(d);
            if l < crate::geometry::geom::NIL {
                return None;
            }
            let row = [d[0] / l, d[1] / l, 1.0];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += row[i] * row[j];
                }
                m[i][3] += row[i] * (l - self.r);
            }
        }
        let [x, y, r] = solved(m)?;
        Some(Circle { c: add(self.c, [x, y]), r: self.r + r })
    }
}

/// Three equations solved, each a row of three factors and what they add up to.
fn solved(mut m: [[f64; 4]; 3]) -> Option<[f64; 3]> {
    for i in 0..3 {
        let best = (i..3).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, best);
        if m[i][i].abs() < 1e-13 {
            return None;
        }
        for k in 0..3 {
            if k != i {
                let f = m[k][i] / m[i][i];
                let row = m[i];
                for (x, y) in m[k].iter_mut().zip(row) {
                    *x -= f * y;
                }
            }
        }
    }
    Some([m[0][3] / m[0][0], m[1][3] / m[1][1], m[2][3] / m[2][2]])
}
