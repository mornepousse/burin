//! The points picked with the node tool: which ones are still there, moving them, and the parts of
//! lines between them.

use crate::geom::P;
use crate::project::shapes::points::Part;
use crate::ui::app::*;

impl Tool2 {
    /// The parts of the lines the picked points mark: each run of three neighbours or more; or
    /// else what is between the picked points of a line, the short way on a loop.
    pub(super) fn picked_parts(self, work: &Work) -> Vec<Part> {
        if self != Tool2::Nodes {
            return Vec::new();
        }
        let picked = live_picked_nodes(work);
        let on = |id: u64| picked.iter().filter(|n| n.0 == id).map(|n| n.1).collect();
        work.chosen_vectors().filter(|v| !work.doc.has_rules(v.id())).flat_map(|v| Part::marked(v, on(v.id()))).collect()
    }
}

/// The picked points still on a selected shape, as (shape, point).
pub(in crate::ui) fn live_picked_nodes(work: &Work) -> Vec<(u64, usize)> {
    let there = |id: u64, k: usize| work.doc.vectors.iter().any(|v| v.id() == id && k < work.doc.points_to_pick(v));
    work.selection.picked_nodes.iter().copied().filter(|(id, k)| work.selection.shapes.contains(id) && there(*id, *k)).collect()
}

/// Whether all the points of the chosen shapes are picked one by one.
pub(in crate::ui::drawing) fn all_pickable(work: &Work) -> bool {
    !work.selection.shapes.is_empty() && work.chosen_vectors().all(|v| work.doc.points_to_pick(v) > 0)
}

/// The places of the points that can be picked, with their shape and number.
pub(in crate::ui::drawing) fn pickable_points(work: &Work) -> impl Iterator<Item = (u64, usize, P)> + '_ {
    work.chosen_vectors().flat_map(|v| work.doc.places_to_pick(v).enumerate().map(|(k, at)| (v.id(), k, at)))
}

/// Moves the picked points by `d`, a curve's handles with them.
pub(in crate::ui) fn move_picked_nodes(work: &mut Work, d: P) {
    let picked = live_picked_nodes(work);
    work.doc.vectors.move_points(&picked, d);
}
