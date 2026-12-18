//! A path's pieces joined into outlines, its curves followed in steps.

use super::types::{Piece, Vertex};
use crate::import::Budget;
use burin_geometry::geom::{Path, P};

/// The most steps one curve is followed in.
const MOST_STEPS: usize = 500;

/// The outlines the pieces make, end to end, with points already where they go. An outline that
/// comes back to its first point is closed. A piece naming a point the list doesn't hold is
/// passed over. Each point is taken from `budget` before it is made: once it is spent, the
/// outline in hand and the pieces after it are left out.
pub(super) fn outlines(vertices: &[Vertex], pieces: &[Piece], tolerance: f64, budget: &mut Budget) -> Vec<Path> {
    let mut done = Vec::new();
    // The points of the outline in hand, and the numbers of its first and last points.
    let mut current: Vec<P> = Vec::new();
    let (mut first, mut last) = (usize::MAX, usize::MAX);
    for piece in pieces {
        let (a, b) = piece.ends();
        let (Some(from), Some(to)) = (vertices.get(a), vertices.get(b)) else { continue };
        if a != last {
            finish(&mut done, &mut current, false);
            if !budget.take_points(1) {
                return done;
            }
            current.push(from.at);
            first = a;
        }
        match piece {
            Piece::Line(..) => {
                if !budget.take_points(1) {
                    return done;
                }
                current.push(to.at);
            }
            Piece::Curve(..) => {
                let (c1, c2) = (from.out.unwrap_or(from.at), to.back.unwrap_or(to.at));
                if !budget.take_points(steps(from.at, c1, c2, to.at, tolerance)) {
                    return done;
                }
                current.extend(cubic(from.at, c1, c2, to.at, tolerance));
            }
        }
        last = b;
        if b == first {
            finish(&mut done, &mut current, true);
            last = usize::MAX;
        }
    }
    finish(&mut done, &mut current, false);
    done
}

/// Hands over the outline in hand, if it has a length.
fn finish(done: &mut Vec<Path>, current: &mut Vec<P>, closed: bool) {
    let mut pts = std::mem::take(current);
    pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < burin_geometry::geom::SAME);
    if closed && pts.len() > 3 && pts.first() == pts.last() {
        pts.pop();
    }
    if closed && pts.len() >= 3 {
        done.push(Path::closed(pts));
    } else if pts.len() >= 2 {
        done.push(Path::open(pts));
    }
}

/// How many steps a curve is followed in, to stray about `tolerance` from it.
fn steps(a: P, b: P, c: P, d: P, tolerance: f64) -> usize {
    let length = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]);
    let around = length(a, b) + length(b, c) + length(c, d);
    ((around / tolerance.max(1e-9)).sqrt().ceil() as usize).clamp(4, MOST_STEPS)
}

/// The points of a curve after its start, in steps that stray about `tolerance` from it.
fn cubic(a: P, b: P, c: P, d: P, tolerance: f64) -> Vec<P> {
    let n = steps(a, b, c, d, tolerance);
    (1..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0], w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]
        })
        .collect()
}
