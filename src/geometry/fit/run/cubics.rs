//! One piece of a run as pieces of curve.

use super::super::circle::Circle;
use super::super::pieces::{turned, Shape};
use super::{Cubic, DRAWN_STEPS};
use crate::geometry::bezier::vectors::{add, len, mul, sub};
use crate::geometry::bezier::{end_direction, fit_between};
use crate::geometry::geom::P;

/// The most one piece of curve goes round an arc: an eighth of a turn, off the circle by four
/// millionths of its radius.
const ARC_STEP: f64 = std::f64::consts::FRAC_PI_4;

/// The share of the tolerance a curve may be from its points, and the share the straight steps it
/// is drawn and cut as may be from the curve.
const FIT_SHARE: f64 = 0.6;
const DRAWN_SHARE: f64 = 0.4;

pub(super) fn straight(a: P, b: P) -> Cubic {
    [a, a, b, b]
}

/// One piece as curves, leaving its first point the way `start` and reaching its last the way `end`.
pub(super) fn piece_cubics(run: &[P], shape: Shape, start: Option<P>, end: Option<P>, tol: f64) -> Vec<Cubic> {
    match shape {
        Shape::Line => vec![straight(run[0], run[run.len() - 1])],
        Shape::Arc(circle, ccw) => arc_cubics(circle.through_ends(run), ccw, run, start, end, tol),
        Shape::Free if run.len() == 2 && start.is_none() && end.is_none() => vec![straight(run[0], run[1])],
        Shape::Free => {
            let span = crate::geometry::geom::polyline_length(run) / 4.0;
            let out = start.unwrap_or_else(|| end_direction(run.iter().copied(), span));
            let back = end.map_or_else(|| end_direction(run.iter().rev().copied(), span), |w| mul(w, -1.0));
            let mut finer = Vec::new();
            for cubic in fit_between(run, out, back, FIT_SHARE * tol) {
                cut_fine(cubic, DRAWN_SHARE * tol, &mut finer, 0);
            }
            finer
        }
    }
}

/// A piece of curve cut in two, and again, until the steps it is drawn as keep within `sag` of it.
fn cut_fine(c: Cubic, sag: f64, out: &mut Vec<Cubic>, depth: usize) {
    let bend = |a: P, b: P, c: P| len([a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]]);
    let most = 6.0 * bend(c[0], c[1], c[2]).max(bend(c[1], c[2], c[3])) / (8.0 * DRAWN_STEPS * DRAWN_STEPS);
    if most <= sag || depth >= 8 {
        out.push(c);
        return;
    }
    let mid = |a: P, b: P| mul(add(a, b), 0.5);
    let (q0, q1, q2) = (mid(c[0], c[1]), mid(c[1], c[2]), mid(c[2], c[3]));
    let (r0, r1) = (mid(q0, q1), mid(q1, q2));
    let s = mid(r0, r1);
    cut_fine([c[0], q0, r0, s], sag, out, depth + 1);
    cut_fine([s, r1, q2, c[3]], sag, out, depth + 1);
}

/// An arc round `circle`, from the run's first point to its last, as curves. With no way given at
/// an end, the circle's own.
pub(in crate::geometry::fit) fn arc_cubics(circle: Circle, ccw: bool, run: &[P], start: Option<P>, end: Option<P>, tol: f64) -> Vec<Cubic> {
    let (a, b) = (run[0], run[run.len() - 1]);
    let sweep = swept(circle, ccw, run);
    // Short enough that the points it is drawn as keep within the tolerance of the arc.
    let drawn = 2.0 * (1.0 - (DRAWN_SHARE * tol / circle.r).min(0.5)).acos() * DRAWN_STEPS;
    let count = (sweep.abs() / drawn.min(ARC_STEP) - crate::geometry::geom::ROUNDING).ceil().clamp(1.0, 720.0) as usize;
    let step = sweep / count as f64;
    let handle = 4.0 / 3.0 * (step.abs() / 4.0).tan() * circle.r;
    let from = circle.angle(a);
    let place = |k: usize| match k {
        0 => a,
        k if k == count => b,
        k => circle.at(from + step * k as f64),
    };
    let way = |k: usize| {
        let told = match k {
            0 => start,
            k if k == count => end,
            _ => None,
        };
        told.unwrap_or_else(|| circle.way(place(k), ccw))
    };
    (0..count)
        .map(|k| {
            let (p, q) = (place(k), place(k + 1));
            [p, add(p, mul(way(k), handle)), sub(q, mul(way(k + 1), handle)), q]
        })
        .collect()
}

/// How far round the circle a run of points goes, in radians, anticlockwise above zero.
pub(in crate::geometry::fit) fn swept(circle: Circle, ccw: bool, run: &[P]) -> f64 {
    let all: f64 = run.windows(2).map(|w| turned(circle.angle(w[0]), circle.angle(w[1]))).sum();
    let tau = std::f64::consts::TAU;
    match (ccw, all >= 0.0) {
        (true, false) => all + tau,
        (false, true) => all - tau,
        _ => all,
    }
}
