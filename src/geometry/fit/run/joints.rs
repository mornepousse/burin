//! Where the pieces of a run meet, and which way the line goes there.

use super::super::circle::Circle;
use super::super::pieces::{nearest_line, Piece, Shape};
use super::super::steps::{way_at_end, way_at_start};
use super::{Ends, TO_CORNERS, TO_POINTS_ENDS};
use crate::geometry::bezier::vectors::{add, dot, len, mul, sub, unit};
use crate::geometry::geom::P;

/// The most two pieces may turn where they meet and still be made to meet smoothly, in degrees.
const SMOOTH_TURN: f64 = 15.0;

/// Where two pieces meet, and the way the line goes there (none at a corner).
#[derive(Clone, Copy)]
pub(super) struct Joint {
    pub at: P,
    pub way: Option<P>,
}

/// Where each piece starts, and the last one ends.
pub(super) fn joints(pts: &[P], pieces: &[Piece], ends: Ends, care: &[usize], tol: f64) -> Vec<Joint> {
    let n = pieces.len();
    let mut out: Vec<Joint> = (0..=n)
        .map(|j| {
            let (a, b) = match j {
                0 if ends.round => (pieces[n - 1], pieces[0]),
                0 => return end_joint(pts[pieces[0].from], ends.before, way_at_start(pts, pieces[0]), care[0]),
                j if j < n => (pieces[j - 1], pieces[j]),
                _ if ends.round => (pieces[n - 1], pieces[0]),
                _ => return end_joint(pts[pieces[n - 1].to], ends.after, way_at_end(pts, pieces[n - 1]), care[n]),
            };
            meeting(pts, a, b, care[j], tol)
        })
        .collect();
    // A straight piece goes exactly from joint to joint: the line is smooth where it goes that way.
    for k in 0..n {
        if pieces[k].shape == Shape::Line {
            let way = unit(sub(out[k + 1].at, out[k].at));
            for j in [k, k + 1] {
                let fixed = (j == 0 && ends.before.is_some()) || (j == n && ends.after.is_some());
                if out[j].way.is_some() && !fixed {
                    out[j].way = Some(way);
                }
            }
        }
    }
    if ends.round {
        // The start and the end are one place.
        if pieces[n - 1].shape == Shape::Line {
            out[0] = out[n];
        } else {
            out[n] = out[0];
        }
    }
    out
}

/// The end of a run that the rest of the line goes on from, the way `told`.
fn end_joint(at: P, told: Option<P>, way: P, care: usize) -> Joint {
    Joint { at, way: told.map(unit).filter(|t| care < TO_CORNERS && degrees_between(*t, way) <= SMOOTH_TURN) }
}

/// Where pieces `a` and `b`, one after the other, meet.
fn meeting(pts: &[P], a: Piece, b: Piece, care: usize, tol: f64) -> Joint {
    let at = pts[b.from];
    let (u, w) = (unit(way_at_end(pts, a)), unit(way_at_start(pts, b)));
    let lines = a.shape == Shape::Line && b.shape == Shape::Line;
    if care >= TO_CORNERS || lines || degrees_between(u, w) > SMOOTH_TURN {
        return Joint { at, way: None };
    }
    let way = match (a.shape, b.shape) {
        (Shape::Line, _) => u,
        (_, Shape::Line) => w,
        // A round piece knows its way better than steps do.
        (Shape::Arc(..), Shape::Free) => u,
        (Shape::Free, Shape::Arc(..)) => w,
        _ => unit(add(u, w)),
    };
    let side = |x: usize, y: usize| len(sub(pts[x], pts[y]));
    let near = 1.5 * side(a.to, a.to - 1).max(side(b.from, b.from + 1)) + 4.0 * tol;
    let touch = if care < TO_POINTS_ENDS { touching(pts, a, b, tol).filter(|p| len(sub(*p, at)) <= near) } else { None };
    Joint { at: touch.unwrap_or(at), way: Some(way) }
}

/// Where a straight side and an arc, or two arcs, would touch: none if they'd miss.
fn touching(pts: &[P], a: Piece, b: Piece, tol: f64) -> Option<P> {
    let foot = |line: Piece, circle: Circle| {
        let (p, along) = nearest_line(&pts[line.from..=line.to]);
        let foot = add(p, mul(along, dot(sub(circle.c, p), along)));
        (circle.off(foot).abs() <= tol).then_some(foot)
    };
    match (a.shape, b.shape) {
        (Shape::Line, Shape::Arc(circle, _)) => foot(a, circle),
        (Shape::Arc(circle, _), Shape::Line) => foot(b, circle),
        (Shape::Arc(one, _), Shape::Arc(two, _)) => {
            let line = unit(sub(two.c, one.c));
            [line, mul(line, -1.0)].into_iter().find_map(|way| {
                let p = add(one.c, mul(way, one.r));
                (two.off(p).abs() <= tol && len(sub(p, pts[b.from])) < one.r.min(two.r))
                    .then(|| add(p, mul(unit(sub(two.c, p)), two.off(p) / 2.0)))
            })
        }
        _ => None,
    }
}

fn degrees_between(u: P, w: P) -> f64 {
    (u[0] * w[1] - u[1] * w[0]).atan2(dot(u, w)).abs().to_degrees()
}
