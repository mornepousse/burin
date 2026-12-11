//! One run of points between corners made into pieces of curve that meet smoothly, and checked
//! against the points: what strays from them is made again more plainly.

pub(super) use cubics::{arc_cubics, swept};
use cubics::{piece_cubics, straight};
use joints::{joints, Joint};

use super::lines::distance_to_segment;
use super::pieces::{Piece, Shape, MOST_BULGE};
use crate::geometry::bezier::vectors::{len, sub};
use crate::geometry::geom::P;

mod cubics;
mod joints;

/// How many points a curve's piece is drawn as, at the fewest, in `bezier::sample`.
const DRAWN_STEPS: f64 = 16.0;

/// How many times a piece strayed from its points before what is made of it changes (counts): its
/// ends on the points rather than where it would touch its neighbours...
const TO_POINTS_ENDS: usize = 1;
/// ... a curve of any kind rather than an arc...
const TO_CURVE: usize = 2;
/// ... its ends made corners...
const TO_CORNERS: usize = 3;
/// ... and the straight sides it had.
const TO_POINTS: usize = 4;

/// A piece of curve: its two ends and, between them, its two handles.
pub(super) type Cubic = [P; 4];

/// The pieces of curve made of a run, and for each whether it meets the next one smoothly (the last
/// one: whether the run ends smoothly, or comes round smoothly to its start).
pub(super) struct Made {
    pub cubics: Vec<Cubic>,
    pub smooth: Vec<bool>,
    /// Whether the run leaves its first point along the way it was told to.
    pub smooth_start: bool,
}

/// Where a run starts and ends.
#[derive(Clone, Copy, Default)]
pub(super) struct Ends {
    /// It comes back to its first point, and goes on there without a corner.
    pub round: bool,
    /// The way the line arrives at the run's first point and leaves its last one, to be met smoothly.
    pub before: Option<P>,
    pub after: Option<P>,
}

/// The pieces of curve for the points `pts`, which stand for `pieces`.
pub(super) fn made_of(pts: &[P], pieces: &[Piece], ends: Ends, tol: f64) -> Made {
    let n = pieces.len();
    // How many times each piece was found to stray: each time, it is made more plainly.
    let mut strayed = vec![0; n];
    let (mut made, mut joints) = all_cubics(pts, pieces, ends, &strayed, tol);
    // Ends: each time round makes a piece plainer, down to the points themselves, which don't stray.
    loop {
        let astray: Vec<usize> = (0..n).filter(|k| strayed[*k] < TO_POINTS && strays(pts, pieces, &made, *k, ends.round, tol)).collect();
        if astray.is_empty() {
            break;
        }
        for k in astray {
            strayed[k] += 1;
        }
        (made, joints) = all_cubics(pts, pieces, ends, &strayed, tol);
    }
    let mut out = Made { cubics: Vec::new(), smooth: Vec::new(), smooth_start: joints[0].way.is_some() };
    for (k, piece) in made.into_iter().enumerate() {
        let count = piece.len();
        for (j, cubic) in piece.into_iter().enumerate() {
            out.cubics.push(cubic);
            out.smooth.push(if j + 1 < count { strayed[k] < TO_POINTS } else { joints[k + 1].way.is_some() });
        }
    }
    out
}

/// The pieces of curve of every piece, and the joints between them; `strayed` is how many times each
/// piece strayed from its points so far.
fn all_cubics(pts: &[P], pieces: &[Piece], ends: Ends, strayed: &[usize], tol: f64) -> (Vec<Vec<Cubic>>, Vec<Joint>) {
    let n = pieces.len();
    // A joint is made as plainly as the piece beside it that strayed the most.
    let mut care: Vec<usize> = (0..=n)
        .map(|j| {
            let before = if j > 0 { strayed[j - 1] } else { 0 };
            before.max(strayed.get(j).copied().unwrap_or(0))
        })
        .collect();
    if ends.round {
        let both = care[0].max(care[n]);
        (care[0], care[n]) = (both, both);
    }
    let joints = joints(pts, pieces, ends, &care, tol);
    let cubics = (0..n)
        .map(|k| {
            let mut run = pts[pieces[k].from..=pieces[k].to].to_vec();
            if strayed[k] >= TO_POINTS {
                return run.windows(2).map(|w| straight(w[0], w[1])).collect();
            }
            let last = run.len() - 1;
            (run[0], run[last]) = (joints[k].at, joints[k + 1].at);
            let shape = if strayed[k] >= TO_CURVE { Shape::Free } else { pieces[k].shape };
            piece_cubics(&run, shape, joints[k].way, joints[k + 1].way, tol)
        })
        .collect();
    (cubics, joints)
}

/// Whether what piece `k` and its neighbours became leaves the points `k` stands for, or bulges
/// from them more than an arc may.
fn strays(pts: &[P], pieces: &[Piece], cubics: &[Vec<Cubic>], k: usize, round: bool, tol: f64) -> bool {
    let n = pieces.len();
    let run = &pts[pieces[k].from..=pieces[k].to];
    let mine = drawn(&cubics[k]);
    if mine.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
        return true;
    }
    let mut near = mine.clone();
    for j in [k.checked_sub(1).or(round.then_some(n - 1)), if k + 1 < n { Some(k + 1) } else { round.then_some(0) }].into_iter().flatten() {
        let there = drawn(&cubics[j]);
        // The neighbour's points end to end with these, on the side it is on.
        if j + 1 == k || (k == 0 && j + 1 == n) {
            near.splice(0..0, there);
        } else {
            near.extend(there);
        }
    }
    run.iter().any(|p| distance_to_line(*p, &near) > tol) || mine.iter().any(|p| distance_to_line(*p, run) > MOST_BULGE * tol)
}

/// Points along pieces of curve.
fn drawn(cubics: &[Cubic]) -> Vec<P> {
    let mut out = Vec::new();
    for c in cubics {
        let steps = if c[0] == c[1] && c[2] == c[3] { 1 } else { DRAWN_STEPS as usize };
        if out.is_empty() {
            out.push(c[0]);
        }
        out.extend((1..=steps).map(|k| crate::geometry::bezier::at(c[0], c[1], c[2], c[3], k as f64 / steps as f64)));
    }
    out
}

/// How far a point is from a line through points.
pub(super) fn distance_to_line(p: P, line: &[P]) -> f64 {
    match line {
        [only] => len(sub(p, *only)),
        _ => line.windows(2).map(|w| distance_to_segment(p, w[0], w[1])).fold(f64::MAX, f64::min),
    }
}
