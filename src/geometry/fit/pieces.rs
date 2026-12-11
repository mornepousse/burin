//! Which points of a line stand for a straight side, and which for an arc of a circle.

use super::circle::Circle;
use super::lines::distance_to_segment;
use crate::geometry::bezier::vectors::{len, sub, unit};
use crate::geometry::geom::P;

/// The share of the tolerance a piece may use up at the points it stands for: the rest is for
/// making the pieces meet smoothly.
const SHARE: f64 = 0.6;

/// How far an arc may bulge from the straight sides it replaces, in tolerances, when they are
/// steps as long as each other. Longer ones are sides someone drew.
pub(super) const MOST_BULGE: f64 = 5.0;

/// How many times as long as the steps beside it a straight side may be, and still be one.
const ODD_STEP: f64 = 1.6;

/// How much further along the line an arc must reach than a straight side to be taken instead.
const ARC_FURTHER: f64 = 1.5;

/// The fewest straight sides an arc may stand for (a count): a circle passes through any three points.
const FEWEST_SIDES: usize = 3;

/// The most times the places where pieces meet are moved to fit better (a count).
const MOVES: usize = 60;

/// What a run of points stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shape {
    Line,
    /// An arc, turning anticlockwise or not.
    Arc(Circle, bool),
    /// Some other curve.
    Free,
}

/// The points `from..=to` of a line, and what they stand for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Piece {
    pub from: usize,
    pub to: usize,
    pub shape: Shape,
}

/// The straight sides and arcs along `pts`, end to end.
pub(super) fn pieces_along(pts: &[P], tol: f64) -> Vec<Piece> {
    let mut pieces = longest_first(pts, tol);
    settle(pts, &mut pieces, tol);
    merge(pts, &mut pieces, tol);
    pieces
}

/// From the start on, the longest piece that fits, again and again.
fn longest_first(pts: &[P], tol: f64) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut s = 0;
    while s + 1 < pts.len() {
        let left = pts.len() - 1 - s;
        let line = reach(1, left, |k| line_fits(&pts[s..=s + k], tol)).max(1);
        let arc = reach(FEWEST_SIDES, left, |k| arc_along(&pts[s..=s + k], tol).is_some());
        let way = |k: usize| crate::geometry::geom::polyline_length(&pts[s..=s + k]);
        let round = if arc > line && way(arc) > ARC_FURTHER * way(line) { arc_along(&pts[s..=s + arc], tol) } else { None };
        let (to, shape) = round.map_or((s + line, Shape::Line), |a| (s + arc, a));
        out.push(Piece { from: s, to, shape });
        s = to;
    }
    out
}

/// The most sides, from `fewest` to `most`, for which `fits` says yes: 0 if none.
fn reach(fewest: usize, most: usize, fits: impl Fn(usize) -> bool) -> usize {
    let mut good = 0;
    let mut k = fewest;
    let mut step = 1;
    // Further and further while it fits, then back to the last that does.
    while k <= most && fits(k) {
        good = k;
        step *= 2;
        k += step;
    }
    if good == 0 {
        return 0;
    }
    let mut bad = k.min(most + 1);
    while bad - good > 1 {
        let mid = (good + bad) / 2;
        if fits(mid) {
            good = mid;
        } else {
            bad = mid;
        }
    }
    good
}

fn line_fits(pts: &[P], tol: f64) -> bool {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    if pts.iter().all(|p| distance_to_segment(*p, a, b) <= SHARE * tol) {
        return true;
    }
    // Rough points: the ends may be off too. Straight on all the same, without going back.
    let (mid, along) = nearest_line(pts);
    let (off, way) = (|p: P| (p[0] - mid[0]) * along[1] - (p[1] - mid[1]) * along[0], |p: P| p[0] * along[0] + p[1] * along[1]);
    pts.iter().all(|p| off(*p).abs() <= SHARE * tol) && pts.windows(2).all(|w| way(w[1]) - way(w[0]) > -tol)
}

/// The arc these points stand for, if they do.
pub(super) fn arc_along(pts: &[P], tol: f64) -> Option<Shape> {
    if pts.len() <= FEWEST_SIDES {
        return None;
    }
    let circle = Circle::nearest(pts)?;
    if pts.iter().any(|p| circle.off(*p).abs() > SHARE * tol) {
        return None;
    }
    let turns: Vec<f64> = pts.windows(2).map(|w| turned(circle.angle(w[0]), circle.angle(w[1]))).collect();
    let all: f64 = turns.iter().sum();
    // Always the same way round, but for what roughness does, and once at most.
    if all.abs() > std::f64::consts::TAU + 1e-6 || turns.iter().any(|t| t * all.signum() * circle.r < -4.0 * tol) {
        return None;
    }
    let mut sides: Vec<f64> = pts.windows(2).map(|w| len(sub(w[1], w[0]))).collect();
    let longest = sides.iter().fold(0.0, |m: f64, s| m.max(*s));
    if circle.bulge(longest) > tol {
        sides.sort_by(f64::total_cmp);
        let usual = if sides.len() < 5 { sides[0] } else { sides[(sides.len() - 1) / 2] };
        if longest > ODD_STEP * usual || circle.bulge(longest) > MOST_BULGE * tol {
            return None;
        }
    }
    Some(Shape::Arc(circle, all > 0.0))
}

/// From one angle to another the short way round, in radians.
pub(super) fn turned(from: f64, to: f64) -> f64 {
    (to - from + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// What these points stand for as this kind of piece, if they can.
fn as_kind(pts: &[P], like: Shape, tol: f64) -> Option<Shape> {
    match like {
        Shape::Arc(..) => arc_along(pts, tol),
        _ => line_fits(pts, tol).then_some(Shape::Line),
    }
}

/// How far the points are from what they stand for: the squares of their distances added up.
fn cost(pts: &[P], shape: Shape) -> f64 {
    match shape {
        Shape::Arc(circle, _) => circle.cost(pts),
        _ => {
            let (a, along) = nearest_line(pts);
            pts.iter().map(|p| sub(*p, a)).map(|d| (d[0] * along[1] - d[1] * along[0]).powi(2)).sum()
        }
    }
}

/// The straight line nearest the points: a point of it and its way, the way they go.
pub(super) fn nearest_line(pts: &[P]) -> (P, P) {
    let n = pts.len() as f64;
    let mid = pts.iter().fold([0.0, 0.0], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in pts {
        let [x, y] = sub(*p, mid);
        (xx, xy, yy) = (xx + x * x, xy + x * y, yy + y * y);
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let (along, ends) = ([angle.cos(), angle.sin()], unit(sub(pts[pts.len() - 1], pts[0])));
    let same = along[0] * ends[0] + along[1] * ends[1] >= 0.0;
    (mid, if same { along } else { [-along[0], -along[1]] })
}

/// Moves the places where pieces meet along the points, so that each piece fits its own better.
/// The longest-first pieces run a little into their neighbours.
fn settle(pts: &[P], pieces: &mut [Piece], tol: f64) {
    for k in 1..pieces.len() {
        let (a, b) = (pieces[k - 1], pieces[k]);
        let shared = |at: usize| -> Option<(f64, Shape, Shape)> {
            if at <= a.from || at >= b.to {
                return None;
            }
            let (pa, pb) = (&pts[a.from..=at], &pts[at..=b.to]);
            let (sa, sb) = (as_kind(pa, a.shape, tol)?, as_kind(pb, b.shape, tol)?);
            Some((cost(pa, sa) + cost(pb, sb), sa, sb))
        };
        let Some(mut best) = shared(a.to) else { continue };
        let mut at = a.to;
        for _ in 0..MOVES {
            let better = [1, 2, 4, 8, 16]
                .into_iter()
                .flat_map(|d| [at.checked_sub(d), Some(at + d)])
                .flatten()
                .filter_map(|q| shared(q).map(|c| (q, c)))
                .min_by(|x, y| x.1 .0.total_cmp(&y.1 .0));
            match better {
                Some((q, c)) if c.0 < best.0 * 0.999 - tol * tol * 1e-9 => (at, best) = (q, c),
                _ => break,
            }
        }
        pieces[k - 1] = Piece { to: at, shape: best.1, ..a };
        pieces[k] = Piece { from: at, shape: best.2, ..b };
    }
}

/// Neighbours that fit as one piece become one.
fn merge(pts: &[P], pieces: &mut Vec<Piece>, tol: f64) {
    let mut k = 1;
    while k < pieces.len() {
        let (a, b) = (pieces[k - 1], pieces[k]);
        let run = &pts[a.from..=b.to];
        let way = |p: Piece| crate::geometry::geom::polyline_length(&pts[p.from..=p.to]);
        let one = match (a.shape, b.shape) {
            (Shape::Line, Shape::Line) => as_kind(run, Shape::Line, tol),
            // A straight side as long as the arc beside it stays straight.
            (Shape::Line, Shape::Arc(..)) if way(a) > way(b) / 2.0 => None,
            (Shape::Arc(..), Shape::Line) if way(b) > way(a) / 2.0 => None,
            _ => arc_along(run, tol).filter(|_| !line_fits(run, tol)),
        };
        match one {
            Some(shape) => {
                pieces[k - 1] = Piece { from: a.from, to: b.to, shape };
                pieces.remove(k);
                k = k.saturating_sub(1).max(1);
            }
            None => k += 1,
        }
    }
}
