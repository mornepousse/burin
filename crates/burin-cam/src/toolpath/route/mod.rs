//! Going along one shape: where the cut starts, where the tabs stand, and the walk round with its ramp.

use super::*;
pub(super) use starts::*;
pub(super) use tabs::*;
pub use tabs::{carry_tabs, nearest_on_paths, spread_tabs, tabs_to_show, tabs_wanted};
use walk::*;

mod starts;
mod tabs;
mod walk;

/// The point a distance along a route.
pub(super) fn along(route: &[P], mut s: f64) -> P {
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if s <= len && len > 0.0 {
            let t = s / len;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        s -= len;
    }
    *route.last().unwrap_or(&[0.0, 0.0])
}

/// The route's points from its start up to `s` along it, ending at that place.
pub(super) fn route_to(route: &[P], s: f64) -> Vec<(P, f64)> {
    let mut out = vec![(route[0], 0.0)];
    let mut acc = 0.0;
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if acc + len >= s {
            out.push((along(route, s), s));
            return out;
        }
        acc += len;
        out.push((w[1], acc));
    }
    out
}

pub(super) fn walk(e: &mut Emit, pts: &[P], closed: bool, z: f64, op: &Op, ramp_from: Option<f64>, tab_z: Option<f64>) {
    walk_from(e, pts, closed, z, op, ramp_from, tab_z, 0.0, true);
}

/// Cuts along a loop as `walk` does, its tabs where they stand on the loop started `shift` further
/// back, and with `recut` false leaving out the cut at depth along a ramp's stretch.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_from(
    e: &mut Emit,
    pts: &[P],
    closed: bool,
    z: f64,
    op: &Op,
    ramp_from: Option<f64>,
    tab_z: Option<f64>,
    shift: f64,
    recut: bool,
) {
    let Some(walk) = Walk::new(pts, closed, z, op, ramp_from, tab_z, shift) else { return };
    let breaks = walk.breaks();
    walk.cut(e, &breaks);
    // A ramp on a closed loop leaves its first stretch shallow, so cut it again at depth, tabs left standing.
    if recut && closed && walk.ramp_len > 0.0 {
        walk.cut_ramp_stretch_again(e, breaks);
    }
}
