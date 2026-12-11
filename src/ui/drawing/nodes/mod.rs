//! The node tool's panel: what kind of point the picked curve points are (sharp, smooth or smart),
//! with a button for each kind to change them, and a button to leave the tool.

use crate::bezier::Kind;
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::nodes::curves::{convert_to_curves, convertible_to_curves};
use crate::ui::drawing::nodes::picks::{delete_plain_points, live_picked_nodes, move_picked_nodes, pickable_points};

pub(in crate::ui) mod curves;
pub(in crate::ui) mod joining;
mod panel;
pub(in crate::ui) mod part;
pub(in crate::ui) mod picks;
pub(in crate::ui) mod stretch;

pub(crate) use joining::joints;
pub(crate) use part::{becomes, Become};
use picks::anchors_of;
pub(crate) use stretch::Stretch;

impl DrawingBoard {
    /// From a shape's form straight to editing its points: the form closes, and a shape that can
    /// be is made a curve with points. False when the form open holds no shape of the drawing.
    pub(in crate::ui) fn form_to_nodes(&mut self, work: &mut Work) -> bool {
        let LeftForm::Draw(f) = &self.left else { return false };
        let Some(id) = f.editing.filter(|id| work.doc.vectors.iter().any(|v| v.id == *id)) else { return false };
        self.left = LeftForm::None;
        work.selection.shapes = vec![id];
        work.selection.picked_nodes.clear();
        self.tool = Tool2::Nodes;
        if !convertible_to_curves(work).is_empty() {
            convert_to_curves(work);
        }
        true
    }

    /// Back to choosing shapes.
    fn leave_nodes(&mut self, work: &mut Work) {
        self.tool = Tool2::Select;
        work.selection.picked_nodes.clear();
        self.view2d.drag = crate::ui::drawing::types::Drag::None;
    }
}

/// The kind the picked points share, or None when they differ or none is picked.
fn picked_kind(work: &Work) -> Option<Kind> {
    let mut kinds = live_picked_nodes(work).into_iter().filter_map(|(id, k)| match &work.doc.vectors.iter().find(|v| v.id == id)?.prim {
        Prim::Bezier { anchors, .. } => Some(anchors[k].kind()),
        _ => Some(Kind::Sharp),
    });
    let first = kinds.next()?;
    kinds.all(|k| k == first).then_some(first)
}

/// Makes every picked point this kind.
fn set_picked_kind(work: &mut Work, kind: Kind) {
    let picked = live_picked_nodes(work);
    if picked.is_empty() {
        return;
    }
    work.checkpoint();
    for v in work.doc.vectors.iter_mut() {
        let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
        if mine.is_empty() {
            continue;
        }
        // A plain line becomes a curve first, its points corners.
        if let Some((anchors, closed)) = anchors_of(v) {
            v.prim = Prim::Bezier { anchors, closed };
        }
        if let Prim::Bezier { anchors, closed } = &mut v.prim {
            for k in mine {
                crate::bezier::set_kind(anchors, *closed, k, kind);
            }
            crate::bezier::refresh_smart(anchors, *closed);
        }
        v.paths = v.prim.paths();
    }
}

/// A double click on a selected curve puts a point there (the curve keeps its shape) and picks
/// it. False when no selected curve is within `reach`.
pub(in crate::ui) fn add_node_at(work: &mut Work, at: crate::geom::P, reach: f64) -> bool {
    let mut best: Option<(f64, u64, usize, f64)> = None;
    for v in work.chosen_vectors() {
        if let Prim::Bezier { anchors, closed } = &v.prim {
            if let Some((i, t, _, d)) = crate::bezier::nearest(anchors, *closed, at) {
                if d <= reach && best.is_none_or(|b| d < b.0) {
                    best = Some((d, v.id, i, t));
                }
            }
        }
    }
    let Some((_, id, i, t)) = best else { return false };
    work.checkpoint();
    let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == id) else { return false };
    let Prim::Bezier { anchors, closed } = &mut v.prim else { return false };
    let Some(k) = crate::bezier::insert(anchors, *closed, i, t) else { return false };
    v.paths = v.prim.paths();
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
    let (mut gone, mut kept) = (0, 0);
    let mut ids: Vec<u64> = picked.iter().map(|n| n.0).collect();
    ids.dedup();
    for id in ids {
        let mut mine: Vec<usize> = picked.iter().filter(|n| n.0 == id).map(|n| n.1).collect();
        mine.sort_unstable_by(|a, b| b.cmp(a));
        let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == id) else { continue };
        if let Prim::Bezier { anchors, closed } = &mut v.prim {
            for k in mine {
                if crate::bezier::remove(anchors, *closed, k) {
                    gone += 1;
                } else {
                    kept += 1;
                }
            }
            crate::bezier::refresh_smart(anchors, *closed);
            v.paths = v.prim.paths();
        } else {
            let went = delete_plain_points(v, &mine);
            gone += went;
            kept += mine.len() - went;
        }
    }
    work.selection.picked_nodes.clear();
    work.notices.status = tn!(gone, "{} point taken away.", "{} points taken away.", gone);
    if kept > 0 {
        work.notices.status += " ";
        work.notices.status += &tn!(kept, "{} kept: the line needs it.", "{} kept: the line needs them.", kept);
    }
}

/// Picks the points of the selected shapes inside `r` (a rectangle on the screen); with `add`,
/// as well as those already picked.
pub(in crate::ui) fn pick_nodes_in(work: &mut Work, view: &View2dState, r: egui::Rect, add: bool) {
    if !add {
        work.selection.picked_nodes.clear();
    }
    let found: Vec<(u64, usize)> =
        pickable_points(work).filter(|(_, _, at)| r.contains(view.to_screen(*at))).map(|(id, k, _)| (id, k)).collect();
    for n in found {
        if !work.selection.picked_nodes.contains(&n) {
            work.selection.picked_nodes.push(n);
        }
    }
}

/// Moves the picked points by `d`, as one step to undo.
pub(in crate::ui) fn nudge_picked_nodes(work: &mut Work, d: crate::geom::P) {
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
