//! Where a point pulled with the mouse goes: a corner that keeps the shape's proportions, a turn round a centre.

use super::P;

/// The least scale a corner is let down to, so a shape pulled onto its anchor keeps a hair of its
/// size (and its proportions) and can grow back; at zero it could not.
const LEAST_SCALE: f64 = 1e-4;

/// A corner's new place when the shape keeps its proportions. One scale for both ways, worked out
/// from the size the shape had when the pull began (`start` to `anchor`): the way that would need
/// the smaller scale leads, so the shape stays inside the pointer's box. The scale follows the
/// pointer without a leap, whichever way leads. Past the anchor the shape is mirrored on that way.
/// A shape with no width (or no height) follows the other way's scale and keeps it so.
pub fn keep_proportions(start: P, now: P, anchor: P) -> P {
    let (x0, y0) = ((start[0] - anchor[0]).abs(), (start[1] - anchor[1]).abs());
    let (dx, dy) = ((now[0] - anchor[0]).abs(), (now[1] - anchor[1]).abs());
    let ways = [(x0, dx), (y0, dy)].into_iter().filter(|(size, _)| *size > 0.0);
    let Some(scale) = ways.map(|(size, pulled)| pulled / size).min_by(f64::total_cmp) else {
        return anchor;
    };
    let scale = scale.max(LEAST_SCALE);
    // A pointer exactly level with the anchor goes the way the shape already lies.
    let side = |pulled: f64, was: f64| if pulled < 0.0 || (pulled == 0.0 && was < 0.0) { -1.0 } else { 1.0 };
    [
        anchor[0] + x0 * scale * side(now[0] - anchor[0], start[0] - anchor[0]),
        anchor[1] + y0 * scale * side(now[1] - anchor[1], start[1] - anchor[1]),
    ]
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
