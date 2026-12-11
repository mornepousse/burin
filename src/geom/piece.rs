//! The piece of an outline that one of its edges belongs to: a straight line, an arc of one
//! circle, or a curve between two corners.

use crate::geom::{Path, P};

/// How much an outline may turn at a point and still be one piece, in degrees: past it, a corner.
const CORNER_DEGREES: f64 = 20.0;

/// Below this turn, in degrees, two edges are one straight line.
const STRAIGHT_DEGREES: f64 = 0.5;

/// How far a point may stray from the circle of an arc, in the drawing's units.
const ON_CIRCLE: f64 = 0.01;

/// A piece of an outline between two corners: a straight line, an arc of one circle, or a curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub kind: PieceKind,
    pub pts: Vec<P>,
    pub length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceKind {
    Line,
    Arc { c: P, r: f64 },
    Curve,
}

/// The edges of an outline, counted from any edge both ways: edge `k` goes from point `k` to the
/// next, and on a closed outline the count goes round.
struct Edges<'a> {
    path: &'a Path,
    /// How many edges the outline has.
    total: isize,
}

impl Edges<'_> {
    fn at(&self, k: isize) -> P {
        self.path.pts[k.rem_euclid(self.path.pts.len() as isize) as usize]
    }

    fn exists(&self, k: isize) -> bool {
        self.path.closed || (0..self.total).contains(&k)
    }

    fn len(&self, k: isize) -> f64 {
        let (a, b) = (self.at(k), self.at(k + 1));
        (b[0] - a[0]).hypot(b[1] - a[1])
    }

    /// The signed turn, in degrees, from edge k to edge k + 1.
    fn turn(&self, k: isize) -> Option<f64> {
        if !(self.exists(k) && self.exists(k + 1)) {
            return None;
        }
        let (a, b, c) = (self.at(k), self.at(k + 1), self.at(k + 2));
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        Some((u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]).to_degrees())
    }

    /// The edges `first` to `last` as a piece of this kind.
    fn piece(&self, first: isize, last: isize, kind: PieceKind) -> Piece {
        let run: Vec<P> = (first..=last + 1).map(|k| self.at(k)).collect();
        let length = run.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        Piece { kind, pts: run, length }
    }

    /// Grows a run from the edge while `keep(first, last)` holds, one edge at a time each way.
    fn grow(&self, keep: &dyn Fn(isize, isize) -> bool, from: (isize, isize)) -> (isize, isize) {
        let (mut first, mut last) = from;
        loop {
            let mut moved = false;
            if last - first + 1 < self.total && self.exists(last + 1) && keep(first, last + 1) {
                last += 1;
                moved = true;
            }
            if last - first + 1 < self.total && self.exists(first - 1) && keep(first - 1, last) {
                first -= 1;
                moved = true;
            }
            if !moved {
                return (first, last);
            }
        }
    }

    /// Edges first to last on one circle: through the run's first, middle and last points, each
    /// point on it, each edge short against it, all turning the same way.
    fn circle_of(&self, first: isize, last: isize) -> Option<crate::model3d::solid::Circle> {
        if last - first < 2 {
            return None;
        }
        let c = crate::model3d::solid::circle_through(self.at(first), self.at((first + last + 1) / 2), self.at(last + 1))?;
        let on = (first..=last + 1).all(|k| ((self.at(k)[0] - c.c[0]).hypot(self.at(k)[1] - c.c[1]) - c.r).abs() <= ON_CIRCLE);
        // Short against the circle, and alike: an arc is drawn in even steps, where a straight
        // side between two rounded corners is one long edge.
        let lens: Vec<f64> = (first..=last).map(|k| self.len(k)).collect();
        let (shortest, longest) = lens.iter().fold((f64::MAX, 0.0f64), |(a, b), l| (a.min(*l), b.max(*l)));
        let short = longest <= c.r * 0.35 && longest <= shortest * 3.0;
        let signs: Vec<f64> = (first..last).filter_map(|k| self.turn(k)).collect();
        let one_way = signs.iter().all(|t| t.signum() == signs[0].signum() && t.abs() > crate::geom::SAME);
        (on && short && one_way && c.r < 1e5).then_some(c)
    }
}

/// The piece of `path` that its edge `edge` (from point `edge` to the next) belongs to, found from
/// that edge outwards: an arc while the points stay on one circle; else a straight line, edges
/// going on straight or one edge much longer than its neighbours (a side between two rounded
/// corners); else a curve, between two corners.
pub fn piece_of(path: &Path, edge: usize) -> Option<Piece> {
    let n = path.pts.len();
    if n < 2 {
        return None;
    }
    let edges = if path.closed { n } else { n - 1 };
    if edge >= edges {
        return None;
    }
    let run = Edges { path, total: edges as isize };
    let e = edge as isize;
    // An arc needs three edges to be told: a window of three holding the edge, then grown.
    let seed = [(e - 1, e + 1), (e, e + 2), (e - 2, e)]
        .into_iter()
        .find(|&(f, l)| (f..=l).all(|k| run.exists(k)) && run.circle_of(f, l).is_some());
    if let Some(from) = seed {
        let (af, al) = run.grow(&|f, l| run.circle_of(f, l).is_some(), from);
        if let Some(c) = run.circle_of(af, al) {
            return Some(run.piece(af, al, PieceKind::Arc { c: c.c, r: c.r }));
        }
    }
    // Straight on.
    let (sf, sl) = run.grow(&|f, l| (f..l).all(|k| run.turn(k).is_some_and(|t| t.abs() < STRAIGHT_DEGREES)), (e, e));
    let neighbours: Vec<f64> = [e - 1, e + 1].into_iter().filter(|k| run.exists(*k)).map(|k| run.len(k)).collect();
    // Gently turning on from it on either side: then it may be a step of a curve.
    let gentle = [e - 1, e].into_iter().filter_map(|k| run.turn(k)).any(|t| t.abs() < CORNER_DEGREES);
    if sl > sf || !gentle || neighbours.iter().all(|l| run.len(e) >= l * 3.0) {
        return Some(run.piece(sf, sl, PieceKind::Line));
    }
    // Turning gently one way or the other, up to a corner.
    let (cf, cl) = run.grow(&|f, l| (f..l).all(|k| run.turn(k).is_some_and(|t| t.abs() < CORNER_DEGREES)), (e, e));
    Some(run.piece(cf, cl, PieceKind::Curve))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom;

    /// A rectangle with a rounded corner: clicking one of its sides gives a straight line from
    /// corner to corner; clicking the rounded corner gives an arc with its centre and radius.
    #[test]
    fn a_click_finds_the_straight_side_or_the_arc_it_is_on() {
        let path = Path::closed(geom::rect([50.0, 25.0], 100.0, 50.0, 10.0));
        let n = path.pts.len();
        // The edge nearest the middle of the bottom side.
        let k = (0..n)
            .min_by(|&i, &j| {
                geom::dist2_seg([50.0, 0.0], path.pts[i], path.pts[(i + 1) % n]).total_cmp(&geom::dist2_seg(
                    [50.0, 0.0],
                    path.pts[j],
                    path.pts[(j + 1) % n],
                ))
            })
            .unwrap();
        let side = piece_of(&path, k).unwrap();
        assert_eq!(side.kind, PieceKind::Line);
        assert!((side.length - 80.0).abs() < 1e-6, "between the two rounded corners: {}", side.length);
        // An edge on the rounded corner at the bottom right.
        let q = [100.0 - 10.0 + 10.0 * (-45f64).to_radians().cos(), 10.0 + 10.0 * (-45f64).to_radians().sin()];
        let k = (0..n)
            .min_by(|&i, &j| {
                geom::dist2_seg(q, path.pts[i], path.pts[(i + 1) % n]).total_cmp(&geom::dist2_seg(q, path.pts[j], path.pts[(j + 1) % n]))
            })
            .unwrap();
        let arc = piece_of(&path, k).unwrap();
        let PieceKind::Arc { c, r } = arc.kind else { panic!("an arc: {:?}", arc.kind) };
        assert!((r - 10.0).abs() < 0.02 && (c[0] - 90.0).abs() < 0.02 && (c[1] - 10.0).abs() < 0.02, "{c:?} {r}");
        assert!((arc.length - std::f64::consts::FRAC_PI_2 * 10.0).abs() < 0.1, "a quarter circle: {}", arc.length);
    }
}
