//! A mitred box: four walls with their upright edges cut at 45° by a 90° V-bit, from the inside face,
//! and a bottom held in a groove near the foot of every wall. Laid face down edge to edge in the order
//! they go round, taped across the joints, then glued and folded up: the tape is the hinge and the clamp.

use super::panel::{Panel, PanelKind};
use super::spec::{BoxProblem, BoxSpec, Lid};

/// The walls in the order they go round the box, so they are taped in a row.
const ROUND: [PanelKind; 4] = [PanelKind::Front, PanelKind::Right, PanelKind::Back, PanelKind::Left];

/// The bottom and the walls of a mitred box `[w, d, h]` outside.
pub(super) fn panels(spec: &BoxSpec, [w, d, h]: [f64; 3]) -> Result<Vec<Panel>, BoxProblem> {
    let t = spec.thickness;
    if !matches!(spec.lid, Lid::Open | Lid::SetOn) {
        return Err(BoxProblem::MitredLid);
    }
    let [low, high] = bottom_groove(spec);
    if high - low < spec.cutter {
        return Err(BoxProblem::GroovesTooNarrow(high - low));
    }
    if high + t >= h {
        return Err(BoxProblem::TooSmall);
    }
    // In grooves half a board deep in each wall, with play all round.
    let [bw, bd] = [w - t - spec.play, d - t - spec.play];
    let mut panels = vec![Panel::shaped(PanelKind::Bottom, &[[0.0, 0.0], [bw, 0.0], [bw, bd], [0.0, bd]], [bw, bd], spec)];
    for kind in ROUND {
        let long = if matches!(kind, PanelKind::Front | PanelKind::Back) { w } else { d };
        let mut wall = Panel::shaped(kind, &[[0.0, 0.0], [long, 0.0], [long, h], [0.0, h]], [long, h], spec);
        // The V-bit's tip on each upright edge, a board deep: a 45° face from the outside corner.
        wall.add_chamfer([[0.0, 0.0], [0.0, h]]);
        wall.add_chamfer([[long, 0.0], [long, h]]);
        wall.add_groove([[0.0, low], [long, high]]);
        wall.set_label_room([[t, high], [long - t, h]]);
        panels.push(wall);
    }
    Ok(panels)
}

/// Where the bottom's groove runs up every wall, from its bottom to its top: a board's thickness of
/// wood under it, as wide as the bottom with its play.
pub(super) fn bottom_groove(spec: &BoxSpec) -> [f64; 2] {
    let t = spec.thickness;
    [t, 2.0 * t + spec.play]
}
