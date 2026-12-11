//! Turning runs of small straight moves back into true arcs, for machines that cut them smoothly.

use crate::cam::toolpath::Move;

/// How far around the circle one straight side may go and still be part of a curve: 8 degrees.
const MOST_PER_SIDE: f64 = 8.0 * std::f64::consts::PI / 180.0;

/// How far a curve's sides may bulge from the arc that stands in for them, in tolerances; sides
/// any longer make a polygon. Burin's choice.
const SIDE_BULGE_MOST: f64 = 16.0;

/// The fewest moves a run must have to be tried as an arc (a count of moves).
const SHORTEST: usize = 4;

/// One thing the machine does.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Step {
    Straight(Move),
    Arc { end: [f64; 3], centre: [f64; 2], counter_clockwise: bool },
}

/// The moves with their curved runs as arcs. Arcs are only made at one height.
pub(crate) fn fit_arcs(moves: &[Move], tol: f64) -> Vec<Step> {
    let mut out = Vec::with_capacity(moves.len() / 2);
    let mut i = 0;
    if let Some(first) = moves.first() {
        out.push(Step::Straight(*first));
    }
    while i + 1 < moves.len() {
        let mut best = None;
        let mut reach = i + SHORTEST;
        // Grow while it still fits, then narrow down to the last move that does.
        let mut last_good = None;
        let mut grow = SHORTEST;
        while reach < moves.len() {
            match fit(moves, i, reach, tol) {
                Some(step) => {
                    best = Some(step);
                    last_good = Some(reach);
                    grow *= 2;
                    reach += grow;
                }
                None => break,
            }
        }
        if let Some(good) = last_good {
            let (mut lo, mut hi) = (good, reach.min(moves.len()));
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                match fit(moves, i, mid, tol) {
                    Some(step) => {
                        best = Some(step);
                        lo = mid;
                    }
                    None => hi = mid,
                }
            }
            // `best` was set together with `last_good`, so there is one.
            out.push(best.expect("a fit was found"));
            i = lo;
        } else {
            out.push(Step::Straight(moves[i + 1]));
            i += 1;
        }
    }
    out
}

/// The circle through three points.
fn circle_through(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<[f64; 2]> {
    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let under = 2.0 * (bx * cy - by * cx);
    if under.abs() < crate::geometry::geom::NIL {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    Some([a[0] + (cy * b2 - by * c2) / under, a[1] + (bx * c2 - cx * b2) / under])
}

/// The arc for moves `from..=to`, if they all follow one within `tol`.
fn fit(moves: &[Move], from: usize, to: usize, tol: f64) -> Option<Step> {
    let (a, m, b) = (moves[from].p, moves[(from + to) / 2].p, moves[to].p);
    let centre = circle_through(a, m, b)?;
    let radius = (a[0] - centre[0]).hypot(a[1] - centre[1]);
    // Nearly straight runs stay straight: such arcs are all rounding error on a machine.
    let chord = (a[0] - b[0]).hypot(a[1] - b[1]);
    if radius > chord.max(tol) * 500.0 {
        return None;
    }
    let angle = |p: [f64; 3]| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    // A curve drawn as small sides strays from its true circle by the bulge of one side,
    // and offsetting it keeps those flats. That much is the drawing's own roughness: the bulge of
    // a typical side of the run, as a curve's sides are all alike. Not of the longest: one long
    // straight side among short ones (a pocket's straight wall between its corners) would let an
    // arc of hundreds of millimetres stand in for it, a millimetre and more off the cut.
    let mut sides: Vec<f64> =
        moves[from..to].iter().zip(&moves[from + 1..=to]).map(|(p, q)| (p.p[0] - q.p[0]).hypot(p.p[1] - q.p[1])).collect();
    sides.sort_by(|x, y| x.total_cmp(y));
    // The longer half's middle: an exact offset of a curve drawn as sides alternates the sides'
    // own offsets with tiny pieces where they turn, which would hide the sides' bulge.
    let typical = sides[(sides.len() - 1) * 3 / 4];
    let bulge = typical * typical / (8.0 * radius.max(crate::geometry::geom::SAME));
    if bulge > SIDE_BULGE_MOST * tol {
        return None;
    }
    let allowed = tol + bulge;
    let mut swept = 0.0;
    let mut way = 0.0f64;
    let mut before = moves[from].p;
    for mv in &moves[from + 1..=to] {
        let p = mv.p;
        if mv.rapid || (p[2] - a[2]).abs() > crate::geometry::geom::SAME {
            return None;
        }
        // Every point near the circle, and the middle of every straight side too.
        if ((p[0] - centre[0]).hypot(p[1] - centre[1]) - radius).abs() > allowed {
            return None;
        }
        let mid = [(p[0] + before[0]) / 2.0, (p[1] + before[1]) / 2.0];
        if ((mid[0] - centre[0]).hypot(mid[1] - centre[1]) - radius).abs() > allowed {
            return None;
        }
        let mut turn = angle(p) - angle(before);
        turn = (turn + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        // Big steps around the circle mean a real polygon, which must keep its corners.
        if turn.abs() < crate::geometry::geom::NIL || turn.abs() > MOST_PER_SIDE || (way != 0.0 && way.signum() != turn.signum()) {
            return None;
        }
        way = turn;
        swept += turn;
        before = p;
    }
    // About a quarter turn each, the size of arc machines are known to run.
    if swept.abs() > std::f64::consts::FRAC_PI_2 * 1.03 {
        return None;
    }
    Some(Step::Arc { end: b, centre, counter_clockwise: swept > 0.0 })
}

#[cfg(test)]
mod tests;
