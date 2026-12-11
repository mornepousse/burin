//! Leads, ramps and the ways a cut is entered and left.

use super::*;

/// The steepest ramp that makes sense, in degrees from level.
const MOST_RAMP_ANGLE: f64 = 89.0;
/// The ramp angle taken when the one given makes no sense, in degrees from level.
const FALLBACK_RAMP_ANGLE: f64 = 45.0;
/// A leg more of zig-zag only if what's left is over this share of one there and back.
const ZIG_LEFT_OVER: f64 = 0.1;

/// How long a ramp is for one pass going from `from` down to `z`.
pub(super) fn ramp_distance(op: &Op, from: f64, z: f64) -> f64 {
    match op.ramp_kind {
        RampKind::Spiral => f64::MAX,
        _ if op.ramp_by_angle => (from - z).abs() / ramp_slope(op),
        // No distance at all means the whole way round.
        _ if op.ramp_distance <= 0.0 => f64::MAX,
        _ => op.ramp_distance,
    }
}

/// How steep a ramp by angle goes. An angle that makes no sense is taken as 45 degrees.
fn ramp_slope(op: &Op) -> f64 {
    let angle = if (0.0..=MOST_RAMP_ANGLE).contains(&op.ramp_angle) { op.ramp_angle } else { FALLBACK_RAMP_ANGLE };
    angle.to_radians().tan()
}

/// How far each leg of a zig-zag goes, and how many times it goes there and back.
pub(super) fn zig_zag(op: &Op, depth: f64) -> (f64, usize) {
    let by_distance = if op.ramp_distance > 0.0 { op.ramp_distance } else { f64::MAX };
    if op.ramp_kind == RampKind::Spiral {
        return (f64::MAX, 1);
    }
    if !op.ramp_by_angle {
        return (by_distance, 1);
    }
    let slope = ramp_slope(op);
    let wanted = depth / 2.0 / slope;
    let limit = op.ramp_angle_limit;
    if limit <= 0.0 || wanted <= limit {
        return (wanted, 1);
    }
    // Too long a leg: more of them, at the longest allowed.
    let each = slope * limit * 2.0;
    let mut times = (depth / each) as usize;
    if times < 1 {
        times = 1;
    } else if depth - times as f64 * each > each * ZIG_LEFT_OVER {
        times += 1;
    }
    (limit, times)
}

/// A ramp that goes the whole way round each time: a spiral, or no distance set.
/// On a closed loop it isn't followed by a lap at depth except at the last depth.
pub(super) fn ramps_whole_way(op: &Op) -> bool {
    op.ramp_kind == RampKind::Spiral || (!op.ramp_by_angle && op.ramp_distance <= 0.0)
}

/// Which way is away from the part, seen from a loop: outside to the right of a line.
pub(super) fn away_from_part(pts: &[P], closed: bool, side: Side) -> f64 {
    // Going anticlockwise around a shape, its outside is on the right.
    let right_is_outside = !closed || signed_area(pts) > 0.0;
    match (side, right_is_outside) {
        (Side::Inside, true) | (Side::Outside | Side::On, false) => -1.0,
        _ => 1.0,
    }
}

/// The points of a lead reaching `p`, whose direction of travel there is `t`. Coming in, they run
/// from far to near; going out (`out`), they run from `p` away.
#[cfg(test)]
pub(super) fn lead_points(p: P, t: P, side_sign: f64, op: &Op, out: bool) -> Vec<P> {
    lead_points_for(p, t, side_sign, op, out, op.lead_length())
}

/// The same as `lead_points`, `distance` long instead of the toolpath's lead distance.
pub(super) fn lead_points_for(p: P, t: P, side_sign: f64, op: &Op, out: bool, distance: f64) -> Vec<P> {
    // The right of travel, turned towards the side away from the part.
    let n = [t[1] * side_sign, -t[0] * side_sign];
    let along = if out { 1.0 } else { -1.0 };
    let mut points: Vec<P> = if op.lead_circular && op.lead_radius > 0.0 {
        let r = op.lead_radius;
        // Never more than a quarter of the way round.
        let sweep = (distance / r).min(std::f64::consts::FRAC_PI_2);
        // Steps of at most 0.15 radians, short enough to stay within the arc tolerance of the arc,
        // in the job's unit: on the panels' 25 mm leads, 0.15 radians strayed 0.07 mm from the
        // saved arc.
        let sag = crate::geometry::geom::arc_sag(op.tool.metric);
        let by_sag = if r > sag { 2.0 * (1.0 - sag / r).acos() } else { 0.15 };
        let steps = ((sweep / 0.15f64.min(by_sag).max(1e-4)).ceil() as usize).clamp(3, 4096);
        (1..=steps)
            .map(|i| {
                let a = sweep * i as f64 / steps as f64;
                let (forward, sideways) = (r * a.sin() * along, r * (1.0 - a.cos()));
                [p[0] + t[0] * forward + n[0] * sideways, p[1] + t[1] * forward + n[1] * sideways]
            })
            .collect()
    } else {
        // An angle outside this range comes in square to the cut.
        let a = if (0.0..90.0).contains(&op.lead_angle) { op.lead_angle } else { 90.0 }.to_radians();
        let (forward, sideways) = (distance * a.cos() * along, distance * a.sin());
        vec![[p[0] + t[0] * forward + n[0] * sideways, p[1] + t[1] * forward + n[1] * sideways]]
    };
    if !out {
        points.reverse();
    }
    points
}

/// How long a lead into a closed loop can be: the whole lead is
/// tried at ten points from the loop outwards, at 0, 1/9, 2/9 ... 1 of its length
/// (up to 1.0001). From the second point on (the first lies on the
/// loop), the first point on the other side of the loop, the k-th, cuts the lead to (k - 1) tenths
/// of its length (`/ 10.0`), when that is under 1.01; nothing left
/// means no lead. A lead whose middle point (the sixth) isn't on the waste side is left out. `None`
/// means no lead: the cut then starts on the loop. The toolpath's other loops (`others`) count
/// too, from the first point on: one across any of them at the k-th point also cuts the lead to
/// (k - 1) tenths, the smallest fraction winning.
pub(super) fn fitted_lead(loop_pts: &[P], others: &[&[P]], side: Side, side_sign: f64, op: &Op) -> Option<f64> {
    if loop_pts.len() < 3 || side == Side::On {
        return Some(op.lead_length());
    }
    let start = loop_pts[0];
    let next = loop_pts.iter().copied().find(|q| (q[0] - start[0]).hypot(q[1] - start[1]) > crate::geometry::geom::SAME)?;
    let len = (next[0] - start[0]).hypot(next[1] - start[1]);
    let t = [(next[0] - start[0]) / len, (next[1] - start[1]) / len];
    let shape = [Path::closed(loop_pts.to_vec())];
    let waste_inside = side == Side::Inside;
    // The lead from the loop outwards.
    let mut chain = vec![start];
    let mut far = lead_points_for(start, t, side_sign, op, false, op.lead_length());
    far.reverse();
    chain.extend(far);
    let total: f64 = chain.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
    if total <= crate::geometry::geom::NIL {
        return Some(op.lead_length());
    }
    let at = |s: f64| -> P {
        let mut left = s;
        for w in chain.windows(2) {
            let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if left <= l && l > 0.0 {
                let f = left / l;
                return [w[0][0] + (w[1][0] - w[0][0]) * f, w[0][1] + (w[1][1] - w[0][1]) * f];
            }
            left -= l;
        }
        chain[chain.len() - 1]
    };
    let sides: Vec<bool> = (0..10).map(|k| inside_even_odd(&shape, at(total * (k as f64 / 9.0).min(1.0)))).collect();
    if sides[5] != waste_inside {
        return None;
    }
    let mut fraction = (2..10).find(|&k| sides[k] != sides[1]).map_or(999.0, |k| (k - 1) as f64 / 10.0);
    for other in others.iter().filter(|o| o.len() >= 3) {
        let shape = [Path::closed(other.to_vec())];
        let inside: Vec<bool> = (0..10).map(|k| inside_even_odd(&shape, at(total * (k as f64 / 9.0).min(1.0)))).collect();
        if let Some(k) = (1..10).find(|&k| inside[k] != inside[0]) {
            fraction = fraction.min((k - 1) as f64 / 10.0);
        }
    }
    if fraction < 1.01 {
        if fraction <= 0.0 {
            return None;
        }
        return Some(op.lead_length() * fraction);
    }
    Some(op.lead_length())
}
