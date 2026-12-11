//! Straight sides that are no sides: the steps of a curve no arc fits, which a smooth curve replaces.

use super::pieces::{Piece, Shape};
use super::FitKind;
use crate::geometry::bezier::vectors::{dot, len, sub};
use crate::geometry::geom::P;

/// The most a line may turn between two steps of one curve, in degrees.
pub(super) const MOST_TURN: f64 = 25.0;

/// How many times as long as the steps beside it one step of a curve may be.
const LONGEST_STEP: f64 = 2.5;

/// The fewest steps, with no arc beside them, that make a curve (a count).
const FEWEST_STEPS: usize = 3;

/// Puts together the runs of pieces one smooth curve must replace: the steps no arc fits, and with
/// `Bezier` the arcs met one after the other too.
pub(super) fn mark_curves(pts: &[P], pieces: Vec<Piece>, kind: FitKind, tol: f64) -> Vec<Piece> {
    let free: Vec<bool> = (0..pieces.len())
        .map(|k| match pieces[k].shape {
            Shape::Arc(..) => kind == FitKind::Bezier,
            _ => is_step(pts, &pieces, k, tol),
        })
        .collect();
    let free: Vec<bool> = (0..pieces.len()).map(|k| free[k] && !too_few(&pieces, &free, k)).collect();
    let mut out: Vec<Piece> = Vec::new();
    for (k, piece) in pieces.iter().enumerate() {
        let goes_on = free[k] && k > 0 && free[k - 1] && turn_between(pts, pieces[k - 1], *piece) <= MOST_TURN;
        match out.last_mut() {
            Some(last) if goes_on => {
                *last = Piece { from: last.from, to: piece.to, shape: Shape::Free };
            }
            _ => {
                // An arc alone stays one; a step alone is part of a curve.
                let shape = if free[k] && piece.shape == Shape::Line { Shape::Free } else { piece.shape };
                out.push(Piece { shape, ..*piece });
            }
        }
    }
    out
}

/// Whether the steps around piece `k` are too few to be a curve: two sides with no arc beside them
/// are two sides.
fn too_few(pieces: &[Piece], free: &[bool], k: usize) -> bool {
    let step = |j: usize| free[j] && pieces[j].shape == Shape::Line;
    if !step(k) {
        return false;
    }
    let first = (0..k).rev().take_while(|j| step(*j)).last().unwrap_or(k);
    let last = (k + 1..pieces.len()).take_while(|j| step(*j)).last().unwrap_or(k);
    let arc = |j: Option<&Piece>| j.is_some_and(|p| p.shape != Shape::Line);
    last - first + 1 < FEWEST_STEPS && !arc(first.checked_sub(1).map(|j| &pieces[j])) && !arc(pieces.get(last + 1))
}

/// Whether a straight piece is a step of a curve: about as long as the steps of the pieces beside
/// it, which it hardly turns from.
fn is_step(pts: &[P], pieces: &[Piece], k: usize, tol: f64) -> bool {
    let me = pieces[k];
    let mine = step_length(pts, me, tol);
    let beside = |other: usize| turn_between(pts, pieces[other.min(k)], pieces[other.max(k)]) <= MOST_TURN;
    let near: Vec<Piece> = [k.checked_sub(1), (k + 1 < pieces.len()).then_some(k + 1)]
        .into_iter()
        .flatten()
        .filter(|o| beside(*o))
        .map(|o| pieces[o])
        .collect();
    !near.is_empty()
        && near.iter().all(|p| {
            let theirs = step_length(pts, *p, tol);
            mine <= LONGEST_STEP * theirs && (p.shape != Shape::Line || theirs <= LONGEST_STEP * mine)
        })
}

/// How long the steps of a piece are: a straight piece is a step of its own, and no step of an arc
/// is shorter than the longest straight line that stays within the tolerance of it.
fn step_length(pts: &[P], piece: Piece, tol: f64) -> f64 {
    let run = &pts[piece.from..=piece.to];
    let usual = || crate::geometry::geom::polyline_length(run) / (run.len() - 1) as f64;
    match piece.shape {
        Shape::Line => len(sub(run[run.len() - 1], run[0])),
        Shape::Arc(circle, _) => usual().max((8.0 * circle.r * tol).sqrt()),
        Shape::Free => usual(),
    }
}

/// How far the line turns where `a` ends and `b` starts, in degrees.
pub(super) fn turn_between(pts: &[P], a: Piece, b: Piece) -> f64 {
    let (u, w) = (way_at_end(pts, a), way_at_start(pts, b));
    (u[0] * w[1] - u[1] * w[0]).atan2(dot(u, w)).abs().to_degrees()
}

/// The way a piece goes where it ends.
pub(super) fn way_at_end(pts: &[P], piece: Piece) -> P {
    match piece.shape {
        Shape::Arc(circle, ccw) => circle.way(pts[piece.to], ccw),
        Shape::Line => sub(pts[piece.to], pts[piece.from]),
        Shape::Free => sub(pts[piece.to], pts[piece.to - 1]),
    }
}

/// The way a piece goes where it starts.
pub(super) fn way_at_start(pts: &[P], piece: Piece) -> P {
    match piece.shape {
        Shape::Arc(circle, ccw) => circle.way(pts[piece.from], ccw),
        Shape::Line => sub(pts[piece.to], pts[piece.from]),
        Shape::Free => sub(pts[piece.from + 1], pts[piece.from]),
    }
}
