//! Curves of the single-line letters, followed in short steps.

use crate::geometry::geom::P;

/// Two steps of a smooth stroke turn less than this from one to the next, as the cosine of the turn
/// (40 degrees); more is a corner, kept.
const SMOOTH_TURN: f64 = 0.766;

/// A step this many times as long as the one beside it is a straight line that a curve runs into.
const STRAIGHT: f64 = 3.0;

/// Adds the points of a Bézier curve after its first, in steps that stray no more than `sag` from it.
pub(super) fn along_curve([a, b, c, d]: [P; 4], sag: f64, pts: &mut Vec<P>) {
    // The curve's bend is at most that of its handles: n steps stray at most 3/4 of it over n squared.
    let bend = |p: P, q: P, r: P| (p[0] - 2.0 * q[0] + r[0]).hypot(p[1] - 2.0 * q[1] + r[1]);
    let steps = (0.75 * bend(a, b, c).max(bend(b, c, d)) / sag).sqrt().ceil().clamp(1.0, 64.0) as usize;
    for i in 1..steps {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        let at = |k: usize| u * u * u * a[k] + 3.0 * u * u * t * b[k] + 3.0 * u * t * t * c[k] + t * t * t * d[k];
        pts.push([at(0), at(1)]);
    }
    pts.push(d);
}

/// The stroke with its points joined by curves instead of straight lines, but for its corners.
pub(super) fn smoothed(stroke: &[P], sag: f64) -> Vec<P> {
    if stroke.len() < 3 {
        return stroke.to_vec();
    }
    let closed = stroke.first() == stroke.last();
    let n = stroke.len();
    let way = |i: usize| -> [Option<P>; 2] {
        let before = if i > 0 { Some(i - 1) } else { closed.then_some(n - 2) };
        let after = if i + 1 < n { Some(i + 1) } else { closed.then_some(1) };
        directions(before.map(|k| stroke[k]), stroke[i], after.map(|k| stroke[k]))
    };
    let mut pts = vec![stroke[0]];
    for i in 0..n - 1 {
        let (a, d) = (stroke[i], stroke[i + 1]);
        if a == d {
            continue;
        }
        let third = (d[0] - a[0]).hypot(d[1] - a[1]) / 3.0;
        let straight = [(d[0] - a[0]) / (3.0 * third), (d[1] - a[1]) / (3.0 * third)];
        let (out, into) = (way(i)[1].unwrap_or(straight), way(i + 1)[0].unwrap_or(straight));
        let b = [a[0] + out[0] * third, a[1] + out[1] * third];
        let c = [d[0] - into[0] * third, d[1] - into[1] * third];
        along_curve([a, b, c, d], sag, &mut pts);
    }
    pts
}

/// Which way a smooth stroke goes as it comes to a point and as it leaves it; None for straight
/// along that side.
fn directions(before: Option<P>, at: P, after: Option<P>) -> [Option<P>; 2] {
    let (Some(before), Some(after)) = (before, after) else { return [None, None] };
    let (into, out) = ([at[0] - before[0], at[1] - before[1]], [after[0] - at[0], after[1] - at[1]]);
    let (from, to) = (into[0].hypot(into[1]), out[0].hypot(out[1]));
    if from * to == 0.0 || into[0] * out[0] + into[1] * out[1] < SMOOTH_TURN * from * to {
        return [None, None];
    }
    // As a circle through the three points goes, nearer the way of the shorter step; but a straight
    // line the stroke runs into stays straight.
    let (weigh_into, weigh_out) = match from / to {
        r if r > STRAIGHT => (1.0, 0.0),
        r if r < 1.0 / STRAIGHT => (0.0, 1.0),
        _ => (to, from),
    };
    let way = [0, 1].map(|k| into[k] / from * weigh_into + out[k] / to * weigh_out);
    let size = way[0].hypot(way[1]);
    let way = way.map(|v| v / size);
    [Some(way), Some(way)]
}
