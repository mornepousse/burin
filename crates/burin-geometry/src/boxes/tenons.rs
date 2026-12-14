//! Through tenons: the walls stand on the bottom (and under the top), each with tenons along its
//! edge that go through mortises in it, and the bottom and the top reach past the walls all round.

use super::edge::Edge;
use super::panel::{Panel, PanelKind};
use super::spec::{BoxProblem, BoxSpec};
use crate::geom::P;

/// The bottom or the top of a box `[w, d]` outside, as a plate reaching `over` past the walls all
/// round, with a mortise for each tenon of the walls' edges `along_x` (front and back) and `along_y`
/// (left and right), in the box's own frame: its outside corner at the origin.
pub(super) fn plate(
    kind: PanelKind,
    [w, d]: [f64; 2],
    [along_x, along_y]: [&Edge; 2],
    over: f64,
    spec: &BoxSpec,
) -> Result<Panel, BoxProblem> {
    let t = spec.thickness;
    let half = spec.play / 2.0;
    if t + spec.play < spec.cutter {
        return Err(BoxProblem::SlotsTooNarrow(t + spec.play));
    }
    // Anticlockwise, from its corner past the front left one.
    let outline: [P; 4] = [[-over, -over], [w + over, -over], [w + over, d + over], [-over, d + over]];
    let mut plate = Panel::shaped(kind, &outline, [w + 2.0 * over, d + 2.0 * over], spec);
    let mut mortises: Vec<[P; 2]> = Vec::new();
    for [a, b] in along_x.own_fingers() {
        // Under the front, then under the back: as long as the tenon with its play, as wide as the board.
        mortises.push([[a, -half], [b, t + half]]);
        mortises.push([[a, d - t - half], [b, d + half]]);
    }
    for [a, b] in along_y.own_fingers() {
        mortises.push([[-half, a], [t + half, b]]);
        mortises.push([[w - t - half, a], [w + half, b]]);
    }
    plate.add_slots(&mortises, spec);
    plate.set_label_room([[t, t], [w - t, d - t]]);
    Ok(plate)
}
