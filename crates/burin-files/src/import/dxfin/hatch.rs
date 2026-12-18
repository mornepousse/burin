//! The outlines a hatching fills: each of its boundary loops as a closed shape, the filling itself
//! left out.

use super::polyline::unbow_within;
use super::round;
use super::spline::spline_points;
use crate::import::Budget;
use burin_geometry::geom::{Path, P};

/// The most loops, edges or points one hatching may hold: past it the file is damaged.
const MOST: usize = 100_000;

/// Reads a hatching's pairs one after the other, as its loops come.
struct Cursor<'a, 'b> {
    fields: &'b [(i32, &'a str)],
    at: usize,
}

impl Cursor<'_, '_> {
    /// The value of the next pair if it has this code, the cursor moved past it.
    fn take(&mut self, code: i32) -> Option<f64> {
        let (c, v) = *self.fields.get(self.at)?;
        if c != code {
            return None;
        }
        self.at += 1;
        v.trim().parse().ok().filter(|v: &f64| v.is_finite())
    }

    /// The next pair of this code, wherever it is after the cursor.
    fn find(&mut self, code: i32) -> Option<f64> {
        let found = self.fields[self.at.min(self.fields.len())..].iter().position(|f| f.0 == code)?;
        self.at += found;
        self.take(code)
    }

    /// A point given by this code and the one ten after it.
    fn point(&mut self, code: i32) -> Option<P> {
        let x = self.find(code)?;
        let y = self.take(code + 10)?;
        Some([x, y])
    }

    fn count(&mut self, code: i32) -> usize {
        self.find(code).map_or(0, |n| (n.max(0.0) as usize).min(MOST))
    }
}

/// The closed outlines of a hatching's boundary loops, curves within `sag`, each piece taken from
/// `budget` before it is kept: it stops at the first one refused.
pub(super) fn hatch_outlines(fields: &[(i32, &str)], sag: f64, budget: &mut Budget) -> Vec<Path> {
    let mut cursor = Cursor { fields, at: 0 };
    let loops = cursor.count(91);
    let mut out = Vec::new();
    for _ in 0..loops {
        let Some(kind) = cursor.find(92).filter(|_| !budget.is_used_up()) else { break };
        let mut pts = if kind as i64 & 2 != 0 { polyline_loop(&mut cursor, sag, budget) } else { edges_loop(&mut cursor, sag, budget) };
        pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < burin_geometry::geom::SAME);
        if pts.len() > 3 && pts.first() == pts.last() {
            pts.pop();
        }
        if pts.len() >= 3 {
            out.push(Path::closed(pts));
        }
    }
    out
}

/// A loop given as a polyline: its corners, and how far each side bows out when it says so.
fn polyline_loop(cursor: &mut Cursor, sag: f64, budget: &mut Budget) -> Vec<P> {
    let bowed = cursor.find(72).is_some_and(|b| b != 0.0);
    // Whether it is closed: a loop always is.
    cursor.take(73);
    let count = cursor.count(93);
    let (mut corners, mut bulges) = (Vec::new(), Vec::new());
    for _ in 0..count {
        let Some(p) = cursor.point(10) else { break };
        corners.push(p);
        bulges.push(if bowed { cursor.take(42).unwrap_or(0.0) } else { 0.0 });
    }
    unbow_within(&corners, &bulges, true, sag, budget)
}

/// A loop given as edges: lines, arcs, parts of ellipses and splines, end to end.
fn edges_loop(cursor: &mut Cursor, sag: f64, budget: &mut Budget) -> Vec<P> {
    let count = cursor.count(93);
    let mut pts: Vec<P> = Vec::new();
    for _ in 0..count {
        let Some(kind) = cursor.find(72) else { break };
        let edge = match kind as i64 {
            1 => line_edge(cursor),
            2 => arc_edge(cursor, sag),
            3 => ellipse_edge(cursor, sag),
            4 => spline_edge(cursor),
            _ => None,
        };
        let Some(edge) = edge.filter(|edge| budget.take_points(edge.len())) else { break };
        pts.extend(edge);
    }
    pts
}

fn line_edge(cursor: &mut Cursor) -> Option<Vec<P>> {
    Some(vec![cursor.point(10)?, cursor.point(11)?])
}

/// An arc edge. One drawn clockwise has its angles counted clockwise too.
fn arc_edge(cursor: &mut Cursor, sag: f64) -> Option<Vec<P>> {
    let c = cursor.point(10)?;
    let r = cursor.take(40)?;
    let (start, end) = (cursor.take(50)?, cursor.take(51)?);
    let anticlockwise = cursor.take(73).is_none_or(|a| a != 0.0);
    let sweep = (end - start).rem_euclid(360.0);
    let sweep = if sweep == 0.0 { 360.0 } else { sweep };
    Some(if anticlockwise { round::arc(c, r, start, sweep, sag) } else { round::arc(c, r, -start, -sweep, sag) })
}

/// A part of an ellipse, its angles in degrees, counted clockwise when it is drawn so.
fn ellipse_edge(cursor: &mut Cursor, sag: f64) -> Option<Vec<P>> {
    let c = cursor.point(10)?;
    let major = cursor.point(11)?;
    let ratio = cursor.take(40)?;
    let (start, end) = (cursor.take(50)?.to_radians(), cursor.take(51)?.to_radians());
    let anticlockwise = cursor.take(73).is_none_or(|a| a != 0.0);
    let minor = [-major[1] * ratio, major[0] * ratio];
    if anticlockwise {
        return Some(round::ellipse(c, major, minor, start, end, sag).pts);
    }
    // Clockwise: the same as anticlockwise from the other end, mirrored.
    let mut pts = round::ellipse(c, major, minor, -end, -start, sag).pts;
    pts.reverse();
    Some(pts)
}

/// A spline edge: its degree, knots, control points and their weights.
fn spline_edge(cursor: &mut Cursor) -> Option<Vec<P>> {
    let degree = cursor.take(94)?.max(1.0) as usize;
    // Whether it has weights and whether it comes round: the weights and knots say it.
    cursor.take(73);
    cursor.take(74);
    let knot_count = cursor.count(95);
    let control_count = cursor.count(96);
    let knots: Vec<f64> = (0..knot_count).map_while(|_| cursor.take(40)).collect();
    let mut control = Vec::new();
    let mut weights = Vec::new();
    for _ in 0..control_count {
        control.push(cursor.point(10)?);
        weights.extend(cursor.take(42));
    }
    if degree > 10 || control.len() <= degree || knots.len() != control.len() + degree + 1 {
        return None;
    }
    if !knots.windows(2).all(|w| w[0] <= w[1]) {
        return None;
    }
    Some(spline_points(&control, &weights, &knots, degree))
}
