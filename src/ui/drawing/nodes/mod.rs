//! The node tool's panel: what kind of point the picked curve points are (sharp, smooth or smart),
//! with a button for each kind to change them, and a button to leave the tool.

use crate::bezier::Kind;
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;

mod curves;
mod joining;
mod panel;
mod part;
mod picks;
mod stretch;

pub(crate) use joining::joints;
pub(crate) use part::{becomes, Become};
use picks::anchors_of;
pub(crate) use stretch::Stretch;

impl App {
    /// The kind the picked points share, or None when they differ or none is picked.
    fn picked_kind(&self) -> Option<Kind> {
        let mut kinds =
            self.live_picked_nodes().into_iter().filter_map(|(id, k)| match &self.work.doc.vectors.iter().find(|v| v.id == id)?.prim {
                Prim::Bezier { anchors, .. } => Some(anchors[k].kind()),
                _ => Some(Kind::Sharp),
            });
        let first = kinds.next()?;
        kinds.all(|k| k == first).then_some(first)
    }

    /// Makes every picked point this kind.
    fn set_picked_kind(&mut self, kind: Kind) {
        let picked = self.live_picked_nodes();
        if picked.is_empty() {
            return;
        }
        self.work.checkpoint();
        for v in self.work.doc.vectors.iter_mut() {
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
    pub(super) fn add_node_at(&mut self, at: crate::geom::P, reach: f64) -> bool {
        let mut best: Option<(f64, u64, usize, f64)> = None;
        for v in self.work.chosen_vectors() {
            if let Prim::Bezier { anchors, closed } = &v.prim {
                if let Some((i, t, _, d)) = crate::bezier::nearest(anchors, *closed, at) {
                    if d <= reach && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, i, t));
                    }
                }
            }
        }
        let Some((_, id, i, t)) = best else { return false };
        self.work.checkpoint();
        let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) else { return false };
        let Prim::Bezier { anchors, closed } = &mut v.prim else { return false };
        let Some(k) = crate::bezier::insert(anchors, *closed, i, t) else { return false };
        v.paths = v.prim.paths();
        self.work.selection.picked_nodes = vec![(id, k)];
        self.work.notices.status = tr("Point added.").into();
        true
    }

    /// Takes the picked points away; each curve is fitted again where they were. A curve keeps two
    /// points at least (three round a loop).
    pub(crate) fn delete_picked_nodes(&mut self) {
        let picked = self.live_picked_nodes();
        if picked.is_empty() {
            return;
        }
        self.work.checkpoint();
        let (mut gone, mut kept) = (0, 0);
        let mut ids: Vec<u64> = picked.iter().map(|n| n.0).collect();
        ids.dedup();
        for id in ids {
            let mut mine: Vec<usize> = picked.iter().filter(|n| n.0 == id).map(|n| n.1).collect();
            mine.sort_unstable_by(|a, b| b.cmp(a));
            let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) else { continue };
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
                let went = App::delete_plain_points(v, &mine);
                gone += went;
                kept += mine.len() - went;
            }
        }
        self.work.selection.picked_nodes.clear();
        self.work.notices.status = tn!(gone, "{} point taken away.", "{} points taken away.", gone);
        if kept > 0 {
            self.work.notices.status += " ";
            self.work.notices.status += &tn!(kept, "{} kept: the line needs it.", "{} kept: the line needs them.", kept);
        }
    }

    /// Picks the points of the selected shapes inside `r` (a rectangle on the screen); with `add`,
    /// as well as those already picked.
    pub(super) fn pick_nodes_in(&mut self, r: egui::Rect, add: bool) {
        if !add {
            self.work.selection.picked_nodes.clear();
        }
        let found: Vec<(u64, usize)> =
            self.pickable_points().filter(|(_, _, at)| r.contains(self.drawing.view2d.to_screen(*at))).map(|(id, k, _)| (id, k)).collect();
        for n in found {
            if !self.work.selection.picked_nodes.contains(&n) {
                self.work.selection.picked_nodes.push(n);
            }
        }
    }

    /// Moves the picked points by `d`, as one step to undo.
    pub(crate) fn nudge_picked_nodes(&mut self, d: crate::geom::P) {
        if self.live_picked_nodes().is_empty() {
            return;
        }
        self.work.checkpoint();
        self.move_picked_nodes(d);
    }

    /// The one picked point, when exactly one is picked.
    fn the_picked_node(&self) -> Option<(u64, usize)> {
        match self.live_picked_nodes().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// From a shape's form straight to editing its points: the form closes, and a shape that can
    /// be is made a curve with points. False when the form open holds no shape of the drawing.
    pub(crate) fn form_to_nodes(&mut self) -> bool {
        let LeftForm::Draw(f) = &self.drawing.left else { return false };
        let Some(id) = f.editing.filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id)) else { return false };
        self.drawing.left = LeftForm::None;
        self.work.selection.shapes = vec![id];
        self.work.selection.picked_nodes.clear();
        self.drawing.tool = Tool2::Nodes;
        if !self.convertible_to_curves().is_empty() {
            self.convert_to_curves();
        }
        true
    }

    /// Back to choosing shapes.
    fn leave_nodes(&mut self) {
        self.drawing.tool = Tool2::Select;
        self.work.selection.picked_nodes.clear();
        self.drawing.view2d.drag = crate::ui::drawing::types::Drag::None;
    }
}
