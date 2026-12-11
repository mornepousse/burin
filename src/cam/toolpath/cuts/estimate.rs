//! How long a toolpath takes to cut.

use super::*;

/// The usual allowance: time spent cutting and lifting counts this many times over.
const TIME_ALLOWANCE: f64 = 2.0;
/// The speed of fast moves it assumes unless told otherwise, in millimetres a minute (100 a second).
pub const RAPID_RATE_MM: f64 = 6000.0;

/// A move as the estimate takes it: its length, its top speed (a second) and its direction.
type Leg = (f64, f64, [f64; 3]);

/// Estimated machining time, in seconds: cuts, plunges and lifts with the allowance, then fast moves
/// and pauses as they are. Lifts go at the fast rate.
pub fn estimate_seconds(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64) -> f64 {
    estimate_with(moves, tool, rapid_rate, dwell, None)
}

/// The same, with the moves near tight corners at their lower rate (`slow_corners`).
pub fn estimate_with(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64, slow: Option<&SlowMoves>) -> f64 {
    let (mut working, mut fast, mut paused) = (0.0, 0.0, 0.0);
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let flat = (b[0] - a[0]).hypot(b[1] - a[1]);
        let rise = b[2] - a[2];
        let length = flat.hypot(rise);
        let minutes = |rate: f64| length / rate.max(1e-4);
        if w[1].rapid {
            if flat < crate::geometry::geom::SAME && rise > 0.0 {
                working += minutes(rapid_rate);
            } else {
                fast += minutes(rapid_rate);
            }
        } else {
            working += minutes(if flat < crate::geometry::geom::SAME && rise < 0.0 {
                tool.plunge
            } else {
                tool.feed * SlowMoves::share_at(slow, b)
            });
            if flat < crate::geometry::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid) {
                paused += dwell;
            }
        }
    }
    (working * 60.0 * TIME_ALLOWANCE).trunc() + fast * 60.0 + paused
}

/// Machining time, in seconds, worked out the way a machine moves: each move at its rate (the
/// feed, the plunge, or the fast rate; never past `max_feed`, 0 for none), speeding up and slowing
/// down at `accel` (in the job's units a second squared), carrying its speed through gentle bends
/// and slowing for sharp ones, stopping where it turns back or pauses. Rates are a minute.
pub fn estimate_moving(
    moves: &[Move],
    tool: &Tool,
    rapid_rate: f64,
    max_feed: f64,
    accel: f64,
    dwell: f64,
    slow: Option<&SlowMoves>,
) -> f64 {
    if accel <= 0.0 {
        return estimate_with(moves, tool, rapid_rate, dwell, slow);
    }
    let (legs, stops, paused) = legs_of(moves, tool, rapid_rate, max_feed, dwell, slow);
    if legs.is_empty() {
        return paused;
    }
    let joint = joint_speeds(&legs, &stops, accel);
    let mut time = paused;
    for (i, (length, top, _)) in legs.iter().enumerate() {
        let (u, w) = (joint[i], joint[i + 1]);
        let peak = ((2.0 * accel * length + u * u + w * w) / 2.0).sqrt();
        time += if peak <= *top {
            (2.0 * peak - u - w) / accel
        } else {
            let up = (top * top - u * u) / (2.0 * accel);
            let down = (top * top - w * w) / (2.0 * accel);
            (top - u) / accel + (top - w) / accel + (length - up - down).max(0.0) / top
        };
    }
    time
}

/// Each move that goes somewhere as a leg, whether the tool pauses at its end, and the pauses' time in all.
fn legs_of(
    moves: &[Move],
    tool: &Tool,
    rapid_rate: f64,
    max_feed: f64,
    dwell: f64,
    slow: Option<&SlowMoves>,
) -> (Vec<Leg>, Vec<bool>, f64) {
    let cap = |r: f64| if max_feed > 0.0 { r.min(max_feed) } else { r };
    let mut legs: Vec<Leg> = Vec::new();
    let mut paused = 0.0;
    let mut stops: Vec<bool> = Vec::new();
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < crate::geometry::geom::NIL {
            continue;
        }
        let flat = d[0].hypot(d[1]);
        let rate = if w[1].rapid {
            rapid_rate
        } else if flat < crate::geometry::geom::SAME && d[2] < 0.0 {
            cap(tool.plunge)
        } else {
            cap(tool.feed * SlowMoves::share_at(slow, b))
        };
        let pause = !w[1].rapid && flat < crate::geometry::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid);
        if pause {
            paused += dwell;
        }
        legs.push((length, rate.max(1e-4) / 60.0, [d[0] / length, d[1] / length, d[2] / length]));
        stops.push(pause);
    }
    (legs, stops, paused)
}

/// The speed at each joint between legs, and at both ends: no more than the turn allows, nor than
/// can be reached speeding up from the start, then slowing down to each stop.
fn joint_speeds(legs: &[Leg], stops: &[bool], accel: f64) -> Vec<f64> {
    let n = legs.len();
    // The fastest speed through each joint: the slower leg's, less as the turn sharpens.
    let mut joint = vec![0.0; n + 1];
    for i in 1..n {
        let (u, w) = (legs[i - 1].2, legs[i].2);
        let cos = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
        let changes_kind = (legs[i - 1].1 - legs[i].1).abs() > crate::geometry::geom::SAME;
        joint[i] =
            if stops[i - 1] { 0.0 } else { legs[i - 1].1.min(legs[i].1) * cos.clamp(0.0, 1.0).powi(if changes_kind { 2 } else { 4 }) };
    }
    // What can be reached speeding up from the start, then slowing down to each stop.
    for i in 0..n {
        joint[i + 1] = joint[i + 1].min((joint[i] * joint[i] + 2.0 * accel * legs[i].0).sqrt());
    }
    for i in (0..n).rev() {
        joint[i] = joint[i].min((joint[i + 1] * joint[i + 1] + 2.0 * accel * legs[i].0).sqrt());
    }
    joint
}
