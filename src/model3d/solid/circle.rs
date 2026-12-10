//! Circles found again in the drawing's points.

use crate::geom::P;

/// The fewest edges in a row taken for an arc: the drawing's arcs have at least four
/// (`geom::arc`), a corner cut by two lines has two.
const ARC_LEAST_EDGES: usize = 4;
/// The longest edge of an arc against its radius, about 20 degrees: the drawing's arcs step by
/// 3 degrees or less.
const ARC_LONGEST_EDGE: f64 = 0.35;
/// The widest circle taken for an arc, in millimetres: beyond, a slightly wavy line.
const ARC_WIDEST: f64 = 10_000.0;

/// A circle the drawing's points lie on, in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Circle {
    pub c: P,
    pub r: f64,
}

impl PartialEq for Circle {
    fn eq(&self, o: &Self) -> bool {
        self.c == o.c && self.r == o.r
    }
}

/// A closed outline searched for arcs: its points, counted round and round, and how far a
/// point may stand off a circle.
struct Outline<'a> {
    pts: &'a [P],
    tol: f64,
}

impl Outline<'_> {
    fn at(&self, i: usize) -> P {
        self.pts[i % self.pts.len()]
    }

    fn on(&self, c: &Circle, p: P) -> bool {
        ((p[0] - c.c[0]).hypot(p[1] - c.c[1]) - c.r).abs() <= self.tol
    }

    /// The turn at point i + 1.
    fn turn(&self, i: usize) -> f64 {
        let (a, b, c) = (self.at(i), self.at(i + 1), self.at(i + 2));
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    }

    fn short(&self, c: &Circle, i: usize) -> bool {
        (self.at(i + 1)[0] - self.at(i)[0]).hypot(self.at(i + 1)[1] - self.at(i)[1]) <= c.r * ARC_LONGEST_EDGE
    }

    fn sane(&self, c: &Circle) -> bool {
        c.r > self.tol * 10.0 && c.r < ARC_WIDEST
    }

    fn one_way(&self, from: usize, edges: usize) -> bool {
        let sign = self.turn(from).signum();
        (0..edges - 1).all(|k| self.turn(from + k).signum() == sign && self.turn(from + k) != 0.0)
    }

    /// The circle the whole outline is on, when it is one: a round hole.
    fn whole_circle(&self) -> Option<Circle> {
        let n = self.pts.len();
        let c = circle_through(self.at(0), self.at(n / 3), self.at(2 * n / 3))?;
        (self.sane(&c) && (0..n).all(|k| self.on(&c, self.at(k)) && self.short(&c, k)) && self.one_way(0, n)).then_some(c)
    }

    /// Points `from` to `from + edges` on one circle, curving more than the tolerance.
    fn fits(&self, from: usize, edges: usize) -> Option<Circle> {
        let c = circle_through(self.at(from), self.at(from + edges / 2), self.at(from + edges))?;
        let chord = (self.at(from + edges)[0] - self.at(from)[0]).hypot(self.at(from + edges)[1] - self.at(from)[1]).min(2.0 * c.r);
        let sagitta = c.r - (c.r * c.r - chord * chord / 4.0).max(0.0).sqrt();
        (self.sane(&c)
            && sagitta > self.tol * 2.0
            && (0..=edges).all(|k| self.on(&c, self.at(from + k)))
            && (0..edges).all(|k| self.short(&c, from + k))
            && self.one_way(from, edges))
        .then_some(c)
    }
}

/// The circle through three points, if they aren't in a line.
pub fn circle_through(a: P, b: P, c: P) -> Option<Circle> {
    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let d = 2.0 * (bx * cy - by * cx);
    if d.abs() < 1e-15 {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let x = (cy * b2 - by * c2) / d;
    let y = (bx * c2 - cx * b2) / d;
    Some(Circle { c: [a[0] + x, a[1] + y], r: x.hypot(y) })
}

/// For each edge of a closed outline (from point k to k + 1), the circle it runs along: runs of
/// at least four short edges turning one way, every point on one circle within `tol`.
pub fn ring_arcs(pts: &[P], tol: f64) -> Vec<Option<Circle>> {
    let n = pts.len();
    let mut out = vec![None; n];
    if n <= ARC_LEAST_EDGES {
        return out;
    }
    let outline = Outline { pts, tol };
    // The whole outline on one circle: a round hole.
    if let Some(c) = outline.whole_circle() {
        return vec![Some(c); n];
    }
    // From a place no arc runs through, each arc as long as it goes.
    let start = (0..n).find(|i| outline.fits(*i, ARC_LEAST_EDGES).is_none()).unwrap_or(0);
    let mut i = 0;
    while i + ARC_LEAST_EDGES <= n {
        let Some(c) = outline.fits(start + i, ARC_LEAST_EDGES) else {
            i += 1;
            continue;
        };
        let sign = outline.turn(start + i).signum();
        let mut edges = ARC_LEAST_EDGES;
        while i + edges < n
            && outline.on(&c, outline.at(start + i + edges + 1))
            && outline.short(&c, start + i + edges)
            && outline.turn(start + i + edges - 1).signum() == sign
        {
            edges += 1;
        }
        let c = outline.fits(start + i, edges).unwrap_or(c);
        for k in 0..edges {
            out[(start + i + k) % n] = Some(c);
        }
        i += edges;
    }
    out
}
