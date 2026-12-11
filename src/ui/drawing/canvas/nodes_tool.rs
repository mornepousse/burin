//! The Nodes tool: picking and dragging the points of shapes, and a curve's anchors and handles.

use crate::project::Prim;
use crate::ui::app::App;
use crate::ui::drawing::types::Drag;
use egui::{Pos2, Rect};

impl App {
    /// The anchor or handle of a selected curve under `p`: (shape, anchor, part).
    fn curve_part_at(&self, p: Pos2) -> Option<(u64, usize, u8)> {
        let mut best: Option<(f32, u64, usize, u8)> = None;
        for v in self.work.chosen_vectors() {
            let Prim::Bezier { anchors, .. } = &v.prim else { continue };
            for (k, a) in anchors.iter().enumerate() {
                for (part, q) in [(0u8, a.at), (1, a.back), (2, a.on)] {
                    if part > 0 && q == a.at {
                        continue;
                    }
                    let d = (self.drawing.view2d.to_screen(q) - p).length();
                    // Anchors win a tie with their own handles.
                    let d = if part == 0 { d - 0.5 } else { d };
                    if d < 8.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, k, part));
                    }
                }
            }
        }
        best.map(|(_, id, k, part)| (id, k, part))
    }

    /// Picks a curve point: alone, or with Shift added to those picked (or taken out). A point
    /// already picked stays with the others, so they can be dragged together.
    fn pick_node(&mut self, id: u64, anchor: usize, shift: bool) {
        let at = self.work.selection.picked_nodes.iter().position(|n| *n == (id, anchor));
        match (shift, at) {
            (true, Some(i)) => {
                self.work.selection.picked_nodes.remove(i);
            }
            (true, None) => self.work.selection.picked_nodes.push((id, anchor)),
            (false, None) => self.work.selection.picked_nodes = vec![(id, anchor)],
            (false, Some(_)) => {}
        }
    }

    pub(super) fn handle_nodes(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) {
        if response.double_clicked() && self.nodes_double_click(pointer) {
            return;
        }
        if response.clicked() {
            self.nodes_click(response, pointer);
            return;
        }
        if let Some(p) = press {
            if let Some((id, anchor, part)) = self.curve_part_at(p) {
                // Pressing on a point picks it (Shift adds it to those picked, or takes it out).
                if part == 0 {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_node(id, anchor, shift);
                }
                self.work.checkpoint();
                self.drawing.view2d.drag = Drag::Handle { id, anchor, part };
            } else if let Some((id, k)) = self.plain_point_at(p) {
                let shift = response.ctx.input(|i| i.modifiers.shift);
                self.pick_node(id, k, shift);
            }
        }
        if self.follow_curve_drags(response, pointer) {
            return;
        }
        if press.is_some_and(|p| self.begin_stretch(p)) {
            return;
        }
        if response
            .hover_pos()
            .is_some_and(|p| self.curve_part_at(p).is_none() && !self.plain_point_near(p) && self.stretch_under(p).is_some())
        {
            response.ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if let Some(p) = press {
            if self.all_pickable() && !self.plain_point_near(p) {
                self.drawing.view2d.drag = Drag::NodeBox(p);
                return;
            }
        }
        if let Some(p) = press {
            self.begin_point_drag(p);
        }
        // Values typed while dragging a point place it.
        if self.typed_value(&response.ctx) {
            return;
        }
        if let (Drag::Node { id, path, index, .. }, Some(p)) = (&self.drawing.view2d.drag, pointer) {
            let (id, path, index) = (*id, *path, *index);
            let world = self.snapped(self.drawing.view2d.to_world(p));
            // The other points picked on the same shape move along with the one held.
            let along: Vec<usize> = if self.work.selection.picked_nodes.contains(&(id, index)) {
                self.live_picked_nodes().iter().filter(|n| n.0 == id && n.1 != index).map(|n| n.1).collect()
            } else {
                Vec::new()
            };
            if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
                let was = v.paths[path].pts[index];
                for k in along {
                    let q = &mut v.paths[path].pts[k];
                    *q = [q[0] + world[0] - was[0], q[1] + world[1] - was[1]];
                }
                v.paths[path].pts[index] = world;
                v.prim = Prim::Free;
            }
            if response.drag_stopped() {
                self.drawing.view2d.drag = Drag::None;
            }
        }
    }

    /// A double click on a curve's anchor makes it smooth, or a corner again; on the line, adds a point.
    /// True when it was taken.
    fn nodes_double_click(&mut self, pointer: Option<Pos2>) -> bool {
        let on_part = pointer.and_then(|p| self.curve_part_at(p));
        if on_part.is_none() {
            if let Some(p) = pointer {
                let reach = (8.0 / self.drawing.view2d.scale) as f64;
                if self.add_node_at(self.drawing.view2d.to_world(p), reach) {
                    return true;
                }
            }
        }
        if let Some((id, k, 0)) = on_part {
            self.work.checkpoint();
            if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
                if let Prim::Bezier { anchors, closed } = &mut v.prim {
                    crate::bezier::toggle_smooth(anchors, *closed, k);
                    crate::bezier::refresh_smart(anchors, *closed);
                }
                v.paths = v.prim.paths();
            }
            return true;
        }
        false
    }

    /// A click picks a curve's point, or the shape to edit.
    fn nodes_click(&mut self, response: &egui::Response, pointer: Option<Pos2>) {
        if let Some((id, anchor, part)) = pointer.and_then(|p| self.curve_part_at(p)) {
            if part == 0 {
                let shift = response.ctx.input(|i| i.modifiers.shift);
                self.pick_node(id, anchor, shift);
            }
            return;
        }
        if let Some((id, k)) = pointer.and_then(|p| self.plain_point_at(p)) {
            let shift = response.ctx.input(|i| i.modifiers.shift);
            self.pick_node(id, k, shift);
            return;
        }
        let hit = pointer.and_then(|p| self.pick(p));
        // Shift adds a shape to those being edited, so its points can be picked with theirs.
        if response.ctx.input(|i| i.modifiers.shift) {
            if let Some(id) = hit.filter(|id| !self.work.selection.shapes.contains(id)) {
                self.work.selection.shapes.push(id);
            }
            return;
        }
        self.work.selection.shapes = hit.into_iter().collect();
        self.work.selection.picked_nodes.clear();
    }

    /// The drags on a curve follow the pointer: a point or a handle, the box that picks points, a
    /// stretch of line. True when one of them is under way.
    fn follow_curve_drags(&mut self, response: &egui::Response, pointer: Option<Pos2>) -> bool {
        if let (Drag::Handle { id, anchor, part }, Some(p)) = (&self.drawing.view2d.drag, pointer) {
            let (id, k, part) = (*id, *anchor, *part);
            self.drag_curve_part(response, (id, k, part), p);
            if response.drag_stopped() {
                self.drawing.view2d.drag = Drag::None;
            }
            return true;
        }
        // A box drawn from an empty place picks the curve points inside it (Shift adds to them).
        if let Drag::NodeBox(start) = self.drawing.view2d.drag {
            if response.drag_stopped() {
                if let Some(end) = pointer {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_nodes_in(Rect::from_two_pos(start, end), shift);
                }
                self.drawing.view2d.drag = Drag::None;
            }
            return true;
        }
        // A stretch of line dragged whole; Alt bends it, Shift keeps it going straight across or up.
        if let (Drag::Stretch { stretch, start, from }, Some(p)) = (self.drawing.view2d.drag.clone(), pointer) {
            let keys = response.ctx.input(|i| i.modifiers);
            let now = self.drawing.view2d.to_world(p);
            let mut d = [now[0] - start[0], now[1] - start[1]];
            if keys.shift {
                d[if d[0].abs() > d[1].abs() { 1 } else { 0 }] = 0.0;
            }
            self.drag_stretch(stretch, &from, d, keys.alt);
            if response.drag_stopped() {
                self.drawing.view2d.drag = Drag::None;
            }
            return true;
        }
        false
    }

    /// Moves the held part (shape, anchor, which part of it) of a curve to the pointer.
    fn drag_curve_part(&mut self, response: &egui::Response, (id, k, part): (u64, usize, u8), p: Pos2) {
        let world = self.snapped(self.drawing.view2d.to_world(p));
        // Alt breaks a smooth anchor's handles apart.
        let alt = response.ctx.input(|i| i.modifiers.alt);
        // The other points picked on the same curve move along with the one held.
        let along: Vec<usize> = if part == 0 && self.work.selection.picked_nodes.contains(&(id, k)) {
            self.work.selection.picked_nodes.iter().filter(|n| n.0 == id && n.1 != k).map(|n| n.1).collect()
        } else {
            Vec::new()
        };
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                if let Some(a) = anchors.get_mut(k) {
                    let d = [world[0] - a.at[0], world[1] - a.at[1]];
                    crate::bezier::drag(a, part, world, alt);
                    for j in along {
                        if let Some(b) = anchors.get_mut(j) {
                            let to = [b.at[0] + d[0], b.at[1] + d[1]];
                            crate::bezier::drag(b, 0, to, false);
                        }
                    }
                }
                crate::bezier::refresh_smart(anchors, *closed);
            }
            v.paths = v.prim.paths();
        }
    }

    /// The point of a plain line under `p` that can be picked: (shape, point).
    fn plain_point_at(&self, p: Pos2) -> Option<(u64, usize)> {
        let is_curve = |id: u64| self.work.chosen_vectors().any(|v| v.id == id && matches!(v.prim, Prim::Bezier { .. }));
        self.pickable_points()
            .filter(|(id, _, _)| !is_curve(*id))
            .map(|(id, k, at)| ((self.drawing.view2d.to_screen(at) - p).length(), id, k))
            .filter(|(d, _, _)| *d < 8.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, k)| (id, k))
    }

    /// Whether a point of a plain shape (not a curve) being edited is under `p`.
    fn plain_point_near(&self, p: Pos2) -> bool {
        self.work
            .chosen_vectors()
            .filter(|v| !matches!(v.prim, Prim::Bezier { .. }))
            .any(|v| v.paths.iter().flat_map(|q| &q.pts).any(|q| (self.drawing.view2d.to_screen(*q) - p).length() < 8.0))
    }

    /// A press on a stretch of line, away from its points, starts dragging it whole. True when it did.
    fn begin_stretch(&mut self, p: Pos2) -> bool {
        if let Some((p, stretch)) = Some(p).filter(|p| !self.plain_point_near(*p)).and_then(|p| Some((p, self.stretch_under(p)?))) {
            let from = self.work.chosen_vectors().find(|v| v.id == stretch.id).map(|v| (v.prim.clone(), v.paths.clone()));
            if let Some(from) = from {
                self.work.checkpoint();
                self.drawing.view2d.drag = Drag::Stretch { stretch, start: self.drawing.view2d.to_world(p), from: Box::new(from) };
                return true;
            }
        }
        false
    }

    /// A press on a point of a plain shape starts dragging the nearest one.
    fn begin_point_drag(&mut self, p: Pos2) {
        let mut best: Option<(f32, u64, usize, usize)> = None;
        // Curves are edited by their anchors and handles, not the points drawn along them.
        for v in self.work.chosen_vectors().filter(|v| !matches!(v.prim, Prim::Bezier { .. })) {
            for (pi, path) in v.paths.iter().enumerate() {
                for (ni, n) in path.pts.iter().enumerate() {
                    let d = (self.drawing.view2d.to_screen(*n) - p).length();
                    if d < 8.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, pi, ni));
                    }
                }
            }
        }
        if let Some((_, id, path, index)) = best {
            self.work.checkpoint();
            let start = self.work.doc.vectors.iter().find(|v| v.id == id).map_or([0.0, 0.0], |v| v.paths[path].pts[index]);
            self.drawing.view2d.drag = Drag::Node { id, path, index, start };
        }
    }
}
