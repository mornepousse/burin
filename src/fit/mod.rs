//! Smoothing shapes made of many short lines (a drawing whose curves came as little sides, a traced
//! picture, a scanned outline): back into straight sides, true arcs and smooth curves that pass
//! within a tolerance of the shape's points and meet without a bend, its corners kept. The window
//! that uses this is in ui/drawing/curvefit/.

pub use circle::Circle;
pub(crate) use corners::sharp_corners;
use corners::turn_at;
pub use fitted::{gap, Fitted, Whole};
use lines::simplified;
pub use part::{arc_part, smooth_part};
use pieces::{arc_along, pieces_along, Shape};
use run::{made_of, swept, Ends};
use steps::mark_curves;

use crate::bezier::Anchor;
use crate::geom::{Path, P};

mod circle;
mod corners;
mod fitted;
mod lines;
mod part;
mod pieces;
mod run;
mod steps;
#[cfg(test)]
mod tests;

/// The fewest sides a loop needs to be taken for a circle (a count).
const CIRCLE_SIDES: usize = 12;

/// A turn counts as a corner when it is judged this many tolerances either side of the point...
const CORNER_REACH: f64 = 3.0;
/// ... and still most of it is there this many either side, or it is only roughness.
const CORNER_SURE: f64 = 8.0;

/// What a fit makes of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FitKind {
    /// Straight sides and arcs of circles.
    Arcs,
    /// Straight sides and smooth curves.
    Bezier,
    Lines,
}

/// How a shape is fitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitHow {
    pub kind: FitKind,
    /// How far from the shape's points the result may pass.
    pub tol: f64,
    /// Turns of more than this many degrees stay corners; with none given, no turn is kept on purpose.
    pub corner: Option<f64>,
}

/// The shape fitted.
pub fn fitted(path: &Path, how: FitHow) -> Fitted {
    let pts = distinct(path);
    let least = if path.closed { 4 } else { 3 };
    if pts.len() < least {
        return Fitted::corners(&path.pts, path.closed);
    }
    let corners = corners_of(&pts, path.closed, how);
    if how.kind == FitKind::Lines {
        return fitted_with_lines(&pts, path.closed, &corners, how.tol);
    }
    if !path.closed {
        return fitted_open(&pts, &corners, [None, None], how);
    }
    if corners.is_empty() {
        return fitted_loop(&pts, how);
    }
    let runs = runs_between(&pts, &corners);
    Fitted::joined(runs.iter().map(|run| fitted_run(run, Ends::default(), how)).collect(), true)
}

/// An open line fitted; `ways` is how the line it is part of arrives at its start and leaves its end.
fn fitted_open(pts: &[P], corners: &[usize], ways: [Option<P>; 2], how: FitHow) -> Fitted {
    let mut bounds = vec![0];
    bounds.extend(corners.iter().copied().filter(|c| *c > 0 && *c < pts.len() - 1));
    bounds.push(pts.len() - 1);
    let last = bounds.len() - 2;
    let runs = bounds
        .windows(2)
        .enumerate()
        .map(|(k, w)| {
            let ends = Ends { round: false, before: ways[0].filter(|_| k == 0), after: ways[1].filter(|_| k == last) };
            fitted_run(&pts[w[0]..=w[1]], ends, how)
        })
        .collect();
    let whole = if corners.is_empty() && ways == [None, None] { whole_arc(pts, how.tol) } else { None };
    Fitted { whole, ..Fitted::joined(runs, false) }
}

/// A loop with no corner fitted: a circle, or pieces that come round smoothly.
fn fitted_loop(pts: &[P], how: FitHow) -> Fitted {
    let mut round = pts.to_vec();
    round.push(pts[0]);
    if pts.len() >= CIRCLE_SIDES {
        if let Some(Shape::Arc(circle, ccw)) = arc_along(&round, how.tol) {
            if swept(circle, ccw, &round).abs() > 6.0 {
                let made = made_of(&round, &pieces_along(&round, how.tol), Ends { round: true, ..Ends::default() }, how.tol);
                // Drawn as a circle is, as long as that is fine enough.
                let fine = circle.bulge(circle.r * std::f64::consts::TAU / 128.0) <= how.tol;
                return Fitted { whole: fine.then_some(Whole::Circle(circle)), ..Fitted::joined(vec![made], true) };
            }
        }
    }
    // Started over where two pieces meet, rather than in the middle of one.
    let first = pieces_along(&round, how.tol);
    if first.len() > 1 {
        round.pop();
        round.rotate_left(first[0].to);
        round.push(round[0]);
    }
    Fitted::joined(vec![fitted_run(&round, Ends { round: true, ..Ends::default() }, how)], true)
}

fn fitted_run(run: &[P], ends: Ends, how: FitHow) -> run::Made {
    let pieces = mark_curves(run, pieces_along(run, how.tol), how.kind, how.tol);
    made_of(run, &pieces, ends, how.tol)
}

/// The shape with only the points that matter, joined by straight lines.
fn fitted_with_lines(pts: &[P], closed: bool, corners: &[usize], tol: f64) -> Fitted {
    let mut out: Vec<P> = Vec::new();
    if closed {
        let start = if corners.is_empty() { &[0][..] } else { corners };
        for run in runs_between(pts, start) {
            out.extend(simplified(&run, tol).into_iter().skip(1));
        }
        out.rotate_right(1);
    } else {
        out = simplified(pts, tol);
    }
    Fitted::corners(&out, closed)
}

/// The runs of a loop from each corner to the next, both included.
fn runs_between(pts: &[P], corners: &[usize]) -> Vec<Vec<P>> {
    let n = pts.len();
    (0..corners.len())
        .map(|k| {
            let (from, to) = (corners[k], corners[(k + 1) % corners.len()]);
            let count = if to > from { to - from } else { to + n - from };
            (0..=count).map(|i| pts[(from + i) % n]).collect()
        })
        .collect()
}

/// An open line that is one arc, exactly from its first point to its last.
fn whole_arc(pts: &[P], tol: f64) -> Option<Whole> {
    let Shape::Arc(circle, ccw) = arc_along(pts, tol)? else { return None };
    let circle = circle.through_ends(pts);
    let sweep = swept(circle, ccw, pts).to_degrees();
    // Drawn as an arc is: three degrees a step, as long as that is fine enough.
    let fine = circle.bulge(circle.r * 3f64.to_radians()) <= tol;
    (fine && pts.iter().all(|p| circle.off(*p).abs() <= tol)).then(|| Whole::Arc {
        circle,
        start: circle.angle(pts[0]).to_degrees(),
        sweep,
    })
}

/// The corners of a line: where it turns sharply, and not only because it is rough.
fn corners_of(pts: &[P], closed: bool, how: FitHow) -> Vec<usize> {
    let Some(most) = how.corner else { return Vec::new() };
    let mut out = sharp_corners(pts, closed, CORNER_REACH * how.tol, most);
    out.retain(|i| turn_at(pts, closed, *i, CORNER_SURE * how.tol) > 0.8 * most);
    out
}

/// A line's points without those on the same spot as the one before (a loop's last as its first).
fn distinct(path: &Path) -> Vec<P> {
    let mut pts = path.pts.clone();
    pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) <= crate::geom::SAME);
    if path.closed {
        while pts.len() > 1 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) <= crate::geom::SAME {
            pts.pop();
        }
    }
    pts
}

/// The anchors of an open line fitted, for the part of a curve it replaces.
fn anchors_along(pts: &[P], ways: [Option<P>; 2], how: FitHow) -> Vec<Anchor> {
    let corners = corners_of(pts, false, how);
    fitted_open(pts, &corners, ways, how).anchors
}
