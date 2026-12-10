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
    let at = |i: usize| pts[i % n];
    let on = |c: &Circle, p: P| ((p[0] - c.c[0]).hypot(p[1] - c.c[1]) - c.r).abs() <= tol;
    // The turn at point i + 1.
    let turn = |i: usize| {
        let (a, b, c) = (at(i), at(i + 1), at(i + 2));
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    let short = |c: &Circle, i: usize| (at(i + 1)[0] - at(i)[0]).hypot(at(i + 1)[1] - at(i)[1]) <= c.r * ARC_LONGEST_EDGE;
    let sane = |c: &Circle| c.r > tol * 10.0 && c.r < ARC_WIDEST;
    let one_way = |from: usize, edges: usize| {
        let sign = turn(from).signum();
        (0..edges - 1).all(|k| turn(from + k).signum() == sign && turn(from + k) != 0.0)
    };
    // The whole outline on one circle: a round hole.
    if let Some(c) = circle_through(at(0), at(n / 3), at(2 * n / 3)) {
        if sane(&c) && (0..n).all(|k| on(&c, at(k)) && short(&c, k)) && one_way(0, n) {
            return vec![Some(c); n];
        }
    }
    // Points `from` to `from + edges` on one circle, curving more than the tolerance.
    let fits = |from: usize, edges: usize| -> Option<Circle> {
        let c = circle_through(at(from), at(from + edges / 2), at(from + edges))?;
        let chord = (at(from + edges)[0] - at(from)[0]).hypot(at(from + edges)[1] - at(from)[1]).min(2.0 * c.r);
        let sagitta = c.r - (c.r * c.r - chord * chord / 4.0).max(0.0).sqrt();
        (sane(&c)
            && sagitta > tol * 2.0
            && (0..=edges).all(|k| on(&c, at(from + k)))
            && (0..edges).all(|k| short(&c, from + k))
            && one_way(from, edges))
        .then_some(c)
    };
    // From a place no arc runs through, each arc as long as it goes.
    let start = (0..n).find(|i| fits(*i, ARC_LEAST_EDGES).is_none()).unwrap_or(0);
    let mut i = 0;
    while i + ARC_LEAST_EDGES <= n {
        let Some(c) = fits(start + i, ARC_LEAST_EDGES) else {
            i += 1;
            continue;
        };
        let sign = turn(start + i).signum();
        let mut edges = ARC_LEAST_EDGES;
        while i + edges < n
            && on(&c, at(start + i + edges + 1))
            && short(&c, start + i + edges)
            && turn(start + i + edges - 1).signum() == sign
        {
            edges += 1;
        }
        let c = fits(start + i, edges).unwrap_or(c);
        for k in 0..edges {
            out[(start + i + k) % n] = Some(c);
        }
        i += edges;
    }
    out
}
