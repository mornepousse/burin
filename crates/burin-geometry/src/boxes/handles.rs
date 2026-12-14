//! Handles: a hand hole, rounded at its ends, near the top of the box's left and right panels.

use super::panel::{Panel, PanelKind};
use super::spec::{BoxProblem, BoxSpec, Lid};
use crate::geom::{self, P};

/// How far below the top of the wall a hand hole starts, in hole heights: room for the fingers'
/// knuckles above it, and wood enough to hold.
const ROOM_ABOVE: f64 = 1.0;

/// Cuts a hand hole `[width, height]` through the left and right panels of a box `outside` wide, deep
/// and tall, centred across them, near their top: under a slip-on lid's rim, it starts below it.
pub(super) fn add(spec: &BoxSpec, [width, height]: [f64; 2], outside: [f64; 3], panels: &mut [Panel]) -> Result<(), BoxProblem> {
    let t = spec.thickness;
    let [_, d, h] = outside;
    // Where the wall's top is free to hold: under the top's board, the lid's plug or the lid's rim.
    let top = match spec.lid {
        Lid::Closed | Lid::SetOn => h - t,
        Lid::Open => h,
        Lid::SlipOn => h - (spec.lid_height - t).max(0.0),
        Lid::Sliding => spec.groove(h)[0],
    };
    let upper = top - height * ROOM_ABOVE;
    let lower = upper - height;
    let fits = height > spec.cutter && width >= height && width <= d - 2.0 * t - height && lower >= t + height;
    if !fits {
        return Err(BoxProblem::HandlesDontFit);
    }
    let (lo, hi): (P, P) = ([(d - width) / 2.0, lower], [(d + width) / 2.0, upper]);
    // Rounded at both ends, and clockwise, as a hole is.
    let mut hole = geom::rect([d / 2.0, (lower + upper) / 2.0], width, height, height / 2.0);
    if turning(&hole) > 0.0 {
        hole.reverse();
    }
    for panel in panels.iter_mut().filter(|p| !p.in_lid() && matches!(p.kind(), PanelKind::Left | PanelKind::Right)) {
        let crosses = panel.holes().iter().any(|slot| {
            let (x0, x1) = (slot.iter().map(|p| p[0]).fold(f64::MAX, f64::min), slot.iter().map(|p| p[0]).fold(f64::MIN, f64::max));
            let (y0, y1) = (slot.iter().map(|p| p[1]).fold(f64::MAX, f64::min), slot.iter().map(|p| p[1]).fold(f64::MIN, f64::max));
            x0 < hi[0] && x1 > lo[0] && y0 < hi[1] && y1 > lo[1]
        });
        if crosses {
            return Err(BoxProblem::HandlesOverSlots);
        }
        panel.cut_hole(hole.clone());
        // The label goes under the hand hole.
        let [room_lo, room_hi] = panel.label_room();
        panel.set_label_room([room_lo, [room_hi[0], room_hi[1].min(lower)]]);
    }
    Ok(())
}

/// Twice the area a closed outline goes round, more than zero when it goes anticlockwise.
pub(super) fn turning(pts: &[P]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1]).sum()
}
