//! Where a profile's loops start and the way they set off.

use super::*;

/// Moves each loop's start to where it was asked for: kept, nearest a chosen place, or nearest
/// where the tool comes from.
pub(super) fn move_starts(ordered: &mut [(Vec<P>, bool)], start: StartAt, from: [f64; 3]) {
    match start {
        StartAt::Keep => {}
        StartAt::Near(place) => {
            for (pts, closed) in ordered {
                if *closed {
                    if let Some(target) = spot_on_box(pts, place) {
                        start_loop_near_point(pts, target);
                    }
                } else {
                    start_line_at(pts, place);
                }
            }
        }
        StartAt::Optimize => {
            let mut at = [from[0], from[1]];
            for (pts, closed) in ordered {
                if *closed {
                    start_near(pts, at);
                }
                at = if *closed { pts[0] } else { pts[pts.len() - 1] };
            }
        }
    }
}

/// Moves each closed loop's start to where the material holds its piece best. `through`: these
/// loops cut the pieces free, so the next ones can't count on what they cut.
pub(super) fn start_where_held(ordered: &mut [(Vec<P>, bool)], held: &mut Held, tool_dia: f64, from: [f64; 3], through: bool) {
    let mut at = [from[0], from[1]];
    for (pts, closed) in ordered {
        if !*closed {
            at = pts[pts.len() - 1];
            continue;
        }
        match held.best_place(pts, tool_dia, at) {
            Some(corner) if pts.contains(&corner) => start_near(pts, corner),
            Some(place) => start_loop_near_point(pts, place),
            None => {}
        }
        at = pts[0];
        if through {
            held.add(pts.clone(), tool_dia);
        }
    }
}

/// The way from one point to another, one unit long.
pub(super) fn unit_dir(a: P, b: P) -> P {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(burin_geometry::geom::SAME);
    [(b[0] - a[0]) / len, (b[1] - a[1]) / len]
}

/// The way the loop sets off, over a tenth of the tool's diameter: a worked-out loop's
/// first step can be tiny and turned a little off its true direction.
/// On a closed loop that runs smoothly through its start, the way across the start from
/// a little before it to a little after, which is true on a small circle too.
/// None for a loop or line too short to go any way: its points are one spot.
pub(super) fn first_heading(pts: &[P], route: &[P], closed: bool, total: f64, tool_dia: f64) -> Option<P> {
    let heading = (tool_dia * 0.1).min(total * 0.1);
    if heading <= burin_geometry::geom::SAME {
        return None;
    }
    Some({
        let ahead = unit_dir(route[0], along(route, heading));
        if closed {
            let behind = unit_dir(along(route, total - heading), route[0]);
            let across = unit_dir(along(route, total - heading), along(route, heading));
            let on_arc = turn_on_whole_circle(pts);
            if ahead[0] * behind[0] + ahead[1] * behind[1] > 20f64.to_radians().cos() {
                across
            } else if let Some(t) = on_arc {
                // On an arc of radius R, chords of lengths l0 and l1 turn (l0 + l1) / 2R
                // from one to the next, and the first lies l0 / 2R off the tangent.
                let d = unit_dir(pts[0], pts[1]);
                let (l0, l1) = ((pts[1][0] - pts[0][0]).hypot(pts[1][1] - pts[0][1]), (pts[2][0] - pts[1][0]).hypot(pts[2][1] - pts[1][1]));
                let back = t * l0 / (l0 + l1).max(burin_geometry::geom::NIL);
                let (c, s) = ((-back).cos(), (-back).sin());
                [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
            } else {
                ahead
            }
        } else {
            ahead
        }
    })
}

/// On a whole circle drawn with few points (the 60 plate's grouped holes turn 20° a point), how
/// much it turns at its second point. Such a loop isn't smooth through its start: the way its
/// first piece sets off is the first step turned back by its share of the turn, and the lead
/// then goes straight to the hole's middle, as off the true arc. None for any other loop.
fn turn_on_whole_circle(pts: &[P]) -> Option<f64> {
    let signed_turn = |k: usize| -> Option<f64> {
        let (a, b, c) = (pts.get(k.checked_sub(1)?)?, pts.get(k)?, pts.get(k + 1)?);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        (u[0].hypot(u[1]) > burin_geometry::geom::SAME && v[0].hypot(v[1]) > burin_geometry::geom::SAME)
            .then(|| (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]))
    };
    match (signed_turn(1), signed_turn(2)) {
        (Some(t1), Some(t2))
            if t1.abs() > 0.5f64.to_radians()
                && t1.abs() < 45f64.to_radians()
                && (t1 - t2).abs() < 0.2 * t1.abs() + 0.5f64.to_radians() =>
        {
            Some(t1)
        }
        _ => None,
    }
    // Only on a whole circle: every point turns the same way, by about the same.
    .filter(|t1| {
        let n = pts.len();
        let turns: Vec<f64> = (0..n)
            .filter_map(|k| {
                let (a, b, c) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
                (u[0].hypot(u[1]) > burin_geometry::geom::NEAR && v[0].hypot(v[1]) > burin_geometry::geom::NEAR)
                    .then(|| (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]))
            })
            .collect();
        let whole: f64 = turns.iter().sum();
        n >= 6
            && (whole.abs() - std::f64::consts::TAU).abs() < 0.05
            && turns.iter().all(|t| t.signum() == t1.signum() && t.abs() < 2.0 * t1.abs() + 1f64.to_radians())
    })
}
