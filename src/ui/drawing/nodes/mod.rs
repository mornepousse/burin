//! The node tool's panel: what kind of point the picked curve points are (sharp, smooth or smart),
//! with a button for each kind to change them, and a button to leave the tool.

use super::canvas::Camera2d;
use crate::bezier::Kind;
use crate::geom::P;
use crate::i18n::tr;
use crate::project::shapes::points::nearest_on_curves;
use crate::ui::app::*;
use curves::{convert_to_curves, convertible_to_curves};
use picks::{live_picked_nodes, move_picked_nodes, pickable_points};

pub(in crate::ui) mod curves;
pub(in crate::ui) mod joining;
pub(in crate::ui) mod line_up;
mod panel;
pub(in crate::ui) mod part;
pub(in crate::ui) mod picks;
pub(in crate::ui) mod stretch;

pub(crate) use joining::joints;
pub(crate) use part::{becomes, Become};

impl ToolInHand {
    /// From a shape's form straight to editing its points: the form closes, and a shape that can
    /// be is made a curve with points. False when the form open holds no shape of the drawing.
    pub(in crate::ui) fn form_to_nodes(&mut self, work: &mut Work) -> bool {
        let LeftForm::Draw(f) = &self.form else { return false };
        let Some(id) = f.editing.filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id)) else { return false };
        self.form = LeftForm::None;
        work.selection.shapes = vec![id];
        work.selection.picked_nodes.clear();
        self.tool = Tool2::Nodes;
        if !convertible_to_curves(work).is_empty() {
            convert_to_curves(work);
        }
        true
    }
}

impl DrawingBoard {
    /// Back to choosing shapes.
    fn leave_nodes(&mut self, work: &mut Work) {
        self.in_hand.tool = Tool2::Select;
        work.selection.picked_nodes.clear();
        self.view2d.drag = crate::ui::drawing::types::Drag::None;
    }
}

/// The kind the picked points share, or None when they differ or none is picked.
fn picked_kind(work: &Work) -> Option<Kind> {
    work.doc.vectors.kind_of_points(&live_picked_nodes(work))
}

/// Makes every picked point this kind.
fn set_picked_kind(work: &mut Work, kind: Kind) {
    let picked = live_picked_nodes(work);
    if picked.is_empty() {
        return;
    }
    work.checkpoint();
    work.doc.vectors.set_point_kind(&picked, kind);
}

/// A double click on a selected curve puts a point there (the curve keeps its shape) and picks
/// it. False when no selected curve is within `reach`.
pub(super) fn add_node_at(work: &mut Work, at: P, reach: f64) -> bool {
    let Some((id, i, t)) = nearest_on_curves(work.chosen_vectors(), at, reach) else { return false };
    work.checkpoint();
    let Some(k) = work.doc.vectors.add_point(id, i, t) else { return false };
    work.selection.picked_nodes = vec![(id, k)];
    work.notices.status = tr("Point added.").into();
    true
}

/// Takes the picked points away; each curve is fitted again where they were. A curve keeps two
/// points at least (three round a loop).
pub(in crate::ui) fn delete_picked_nodes(work: &mut Work) {
    let picked = live_picked_nodes(work);
    if picked.is_empty() {
        return;
    }
    work.checkpoint();
    let (gone, kept) = work.doc.vectors.remove_points(&picked);
    work.selection.picked_nodes.clear();
    work.notices.status = tn!(gone, "{} point taken away.", "{} points taken away.", gone);
    if kept > 0 {
        work.notices.status += " ";
        work.notices.status += &tn!(kept, "{} kept: the line needs it.", "{} kept: the line needs them.", kept);
    }
}

/// Picks the points of the selected shapes inside `r` (a rectangle on the screen); with `add`,
/// as well as those already picked.
pub(super) fn pick_nodes_in(work: &mut Work, camera: &Camera2d, r: egui::Rect, add: bool) {
    if !add {
        work.selection.picked_nodes.clear();
    }
    let found: Vec<(u64, usize)> =
        pickable_points(work).filter(|(_, _, at)| r.contains(camera.to_screen(*at))).map(|(id, k, _)| (id, k)).collect();
    for n in found {
        if !work.selection.picked_nodes.contains(&n) {
            work.selection.picked_nodes.push(n);
        }
    }
}

/// Moves the picked points by `d`, as one step to undo.
pub(in crate::ui) fn nudge_picked_nodes(work: &mut Work, d: P) {
    if live_picked_nodes(work).is_empty() {
        return;
    }
    work.checkpoint();
    move_picked_nodes(work, d);
}

/// The one picked point, when exactly one is picked.
fn the_picked_node(work: &Work) -> Option<(u64, usize)> {
    match live_picked_nodes(work).as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}
