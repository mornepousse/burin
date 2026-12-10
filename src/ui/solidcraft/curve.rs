//! `Curve`: a run of points as a circle, an arc or lines, as a person would sketch it.

use crate::geom::P;
use crate::model3d::solid::ring_arcs;

/// How far a point may stray from the circle it is taken to lie on, in the drawing's units.
const ARC_TOLERANCE: f64 = 0.01;

#[derive(Debug)]
pub(super) enum Curve {
    Circle(crate::model3d::solid::Circle),
    /// From, through, to.
    Arc(P, P, P),
    Lines(Vec<P>),
}

/// A closed loop as the curves it is drawn with, end to end.
pub(super) fn curves(l: &[P]) -> Vec<Curve> {
    let n = l.len();
    if n < 3 {
        return Vec::new();
    }
    let arcs = ring_arcs(l, ARC_TOLERANCE);
    if let Some(c) = arcs[0] {
        if arcs.iter().all(|a| *a == Some(c)) {
            return vec![Curve::Circle(c)];
        }
    }
    // Start where one curve ends and another begins.
    let start = (0..n).find(|k| arcs[*k] != arcs[(k + n - 1) % n] || arcs[*k].is_none()).unwrap_or(0);
    let mut out = Vec::new();
    let mut k = 0;
    while k < n {
        let edge = (start + k) % n;
        let mut j = k + 1;
        match arcs[edge] {
            Some(c) => {
                while j < n && arcs[(start + j) % n] == Some(c) {
                    j += 1;
                }
                let run: Vec<P> = (k..=j).map(|i| l[(start + i) % n]).collect();
                out.push(arc_or_lines(&run, c));
            }
            None => {
                while j < n && arcs[(start + j) % n].is_none() {
                    j += 1;
                }
                let pts: Vec<P> = (k..=j).map(|i| l[(start + i) % n]).collect();
                out.push(Curve::Lines(straightened(pts)));
            }
        }
        k = j;
    }
    out
}

/// An open run of points as curves, end to end: runs of at least four short edges turning one way
/// with every point on one circle as arcs, the rest as lines.
pub(super) fn open_curves(l: &[P]) -> Vec<Curve> {
    let n = l.len();
    let on = |c: &crate::model3d::solid::Circle, p: P| ((p[0] - c.c[0]).hypot(p[1] - c.c[1]) - c.r).abs() <= ARC_TOLERANCE;
    let turn = |i: usize| {
        let (a, b, c) = (l[i], l[i + 1], l[i + 2]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    // Points i to j on one circle, curving more than the tolerance.
    let fits = |i: usize, j: usize| -> Option<crate::model3d::solid::Circle> {
        let c = crate::model3d::solid::circle_through(l[i], l[(i + j) / 2], l[j])?;
        let chord = (l[j][0] - l[i][0]).hypot(l[j][1] - l[i][1]).min(2.0 * c.r);
        let sagitta = c.r - (c.r * c.r - chord * chord / 4.0).max(0.0).sqrt();
        let sign = turn(i).signum();
        let ok = c.r > ARC_TOLERANCE * 10.0
            && c.r < 10_000.0
            && sagitta > ARC_TOLERANCE * 2.0
            && (i..=j).all(|k| on(&c, l[k]))
            && (i..j).all(|k| (l[k + 1][0] - l[k][0]).hypot(l[k + 1][1] - l[k][1]) <= c.r * 0.35)
            && (i..j - 1).all(|k| turn(k).signum() == sign && turn(k) != 0.0)
            // Less than a whole turn, for three points to say which arc.
            && chord > crate::geom::NEAR;
        ok.then_some(c)
    };
    let mut out = Vec::new();
    let mut lines: Vec<P> = vec![l[0]];
    let mut i = 0;
    while i + 1 < n {
        let mut j = i + 4;
        if j < n && fits(i, j).is_some() {
            while j + 1 < n && fits(i, j + 1).is_some() {
                j += 1;
            }
            let c = fits(i, j).unwrap_or(crate::model3d::solid::Circle { c: [0.0, 0.0], r: 0.0 });
            if lines.len() >= 2 {
                out.push(Curve::Lines(straightened(std::mem::take(&mut lines))));
            }
            out.push(arc_or_lines(&l[i..=j], c));
            lines = vec![l[j]];
            i = j;
        } else {
            lines.push(l[i + 1]);
            i += 1;
        }
    }
    if lines.len() >= 2 {
        out.push(Curve::Lines(straightened(lines)));
    }
    out
}

/// A run of points on circle `c` as one arc from its first point to its last, through the point
/// halfway round: only when the points go round one way, less than a whole turn. A run that
/// turns back on itself would give three points of a circle going the other way round, nearly
/// whole, so it stays lines.
fn arc_or_lines(run: &[P], c: crate::model3d::solid::Circle) -> Curve {
    let angle = |p: P| (p[1] - c.c[1]).atan2(p[0] - c.c[0]);
    let steps: Vec<f64> = run
        .windows(2)
        .map(|w| {
            let mut d = angle(w[1]) - angle(w[0]);
            if d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            } else if d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            d
        })
        .collect();
    let sweep: f64 = steps.iter().sum();
    let one_way = steps.iter().all(|d| d.signum() == sweep.signum() && d.abs() > crate::geom::NIL);
    if run.len() < 3 || !one_way || sweep.abs() >= std::f64::consts::TAU - 0.05 {
        return Curve::Lines(straightened(run.to_vec()));
    }
    let half = angle(run[0]) + sweep / 2.0;
    Curve::Arc(run[0], [c.c[0] + c.r * half.cos(), c.c[1] + c.r * half.sin()], run[run.len() - 1])
}

/// A run of lines without the points that lie on the line through their neighbours.
fn straightened(pts: Vec<P>) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let (dx, dy) = (p[0] - a[0], p[1] - a[1]);
            let len = dx.hypot(dy);
            let off = ((b[0] - a[0]) * dy - (b[1] - a[1]) * dx).abs() / len.max(crate::geom::NIL);
            let between = (b[0] - a[0]) * dx + (b[1] - a[1]) * dy >= 0.0 && (p[0] - b[0]) * dx + (p[1] - b[1]) * dy >= 0.0;
            if off < crate::geom::NEAR && between {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
