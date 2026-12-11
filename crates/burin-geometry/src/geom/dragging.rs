//! Where a point pulled with the mouse goes: a corner that keeps the shape's proportions, a turn round a centre.

use super::P;

/// A corner's new place when the shape keeps its proportions: the shorter way wins.
pub fn keep_proportions(start: P, now: P, anchor: P) -> P {
    let (x0, y0) = (start[0] - anchor[0], start[1] - anchor[1]);
    let aspect = (x0 / y0).abs();
    let nudge = |d: f64| if d == 0.0 { 0.001 } else { d };
    let (dx, dy) = (nudge(now[0] - anchor[0]), nudge(now[1] - anchor[1]));
    let (mut w, mut h) = (dx.abs(), dy.abs());
    if h <= w {
        w = h * aspect;
    } else {
        h = w / aspect;
    }
    [anchor[0] + w.copysign(dx), anchor[1] + h.copysign(dy)]
}

/// How far a point has gone round the centre, in degrees. With `steps`, to the nearest 15.
pub fn turned_degrees(centre: P, start: P, now: P, steps: bool) -> f64 {
    let (ax, ay) = (start[0] - centre[0], start[1] - centre[1]);
    let (bx, by) = (now[0] - centre[0], now[1] - centre[1]);
    let degrees = (ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees();
    if steps {
        (degrees / 15.0).round() * 15.0
    } else {
        degrees
    }
}
