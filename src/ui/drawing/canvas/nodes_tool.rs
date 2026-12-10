//! The Nodes tool: picking and dragging the points of shapes, and a curve's anchors and handles.

use crate::ui::app::{App, Prim};
use crate::ui::drawing::types::Drag;
use egui::{Pos2, Rect};

impl App {
    /// The anchor or handle of a selected curve under `p`: (shape, anchor, part).
    fn curve_part_at(&self, p: Pos2) -> Option<(u64, usize, u8)> {
        let mut best: Option<(f32, u64, usize, u8)> = None;
        for v in self.chosen_vectors() {
            let Prim::Bezier { anchors, .. } = &v.prim else { continue };
            for (k, a) in anchors.iter().enumerate() {
                for (part, q) in [(0u8, a.at), (1, a.back), (2, a.on)] {
                    if part > 0 && q == a.at {
                        continue;
                    }
                    let d = (self.to_screen(q) - p).length();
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
        let at = self.picked_nodes.iter().position(|n| *n == (id, anchor));
        match (shift, at) {
            (true, Some(i)) => {
                self.picked_nodes.remove(i);
            }
            (true, None) => self.picked_nodes.push((id, anchor)),
            (false, None) => self.picked_nodes = vec![(id, anchor)],
            (false, Some(_)) => {}
        }
    }

    pub(super) fn handle_nodes(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) {
        // A double click on a curve's anchor makes it smooth, or a corner again; on the line, adds a point.
        if response.double_clicked() {
            let on_part = pointer.and_then(|p| self.curve_part_at(p));
            if on_part.is_none() {
                if let Some(p) = pointer {
                    let reach = (8.0 / self.view2d.scale) as f64;
                    if self.add_node_at(self.to_world(p), reach) {
                        return;
                    }
                }
            }
            if let Some((id, k, 0)) = on_part {
                self.checkpoint();
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    if let Prim::Bezier { anchors, closed } = &mut v.prim {
                        crate::bezier::toggle_smooth(anchors, *closed, k);
                        crate::bezier::refresh_smart(anchors, *closed);
                    }
                    v.paths = v.prim.paths();
                }
                return;
            }
        }
        if response.clicked() {
            if let Some((id, anchor, part)) = pointer.and_then(|p| self.curve_part_at(p)) {
                if part == 0 {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_node(id, anchor, shift);
                }
                return;
            }
            let hit = pointer.and_then(|p| self.pick(p));
            // Shift adds a shape to those being edited, so its points can be picked with theirs.
            if response.ctx.input(|i| i.modifiers.shift) {
                if let Some(id) = hit.filter(|id| !self.selected.contains(id)) {
                    self.selected.push(id);
                }
                return;
            }
            self.selected = hit.into_iter().collect();
            self.picked_nodes.clear();
            return;
        }
        if let Some(p) = press {
            if let Some((id, anchor, part)) = self.curve_part_at(p) {
                // Pressing on a point picks it (Shift adds it to those picked, or takes it out).
                if part == 0 {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_node(id, anchor, shift);
                }
                self.checkpoint();
                self.view2d.drag = Drag::Handle { id, anchor, part };
            }
        }
        if let (Drag::Handle { id, anchor, part }, Some(p)) = (&self.view2d.drag, pointer) {
            let (id, k, part) = (*id, *anchor, *part);
            let world = self.snapped(self.to_world(p));
            // Alt breaks a smooth anchor's handles apart.
            let alt = response.ctx.input(|i| i.modifiers.alt);
            // The other points picked on the same curve move along with the one held.
            let along: Vec<usize> = if part == 0 && self.picked_nodes.contains(&(id, k)) {
                self.picked_nodes.iter().filter(|n| n.0 == id && n.1 != k).map(|n| n.1).collect()
            } else {
                Vec::new()
            };
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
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
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return;
        }
        // A box drawn from an empty place picks the curve points inside it (Shift adds to them).
        if let Drag::NodeBox(start) = self.view2d.drag {
            if response.drag_stopped() {
                if let Some(end) = pointer {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_nodes_in(Rect::from_two_pos(start, end), shift);
                }
                self.view2d.drag = Drag::None;
            }
            return;
        }
        // A stretch of line dragged whole; Alt bends it, Shift keeps it going straight across or up.
        if let (Drag::Stretch { stretch, start, from }, Some(p)) = (self.view2d.drag.clone(), pointer) {
            let keys = response.ctx.input(|i| i.modifiers);
            let now = self.to_world(p);
            let mut d = [now[0] - start[0], now[1] - start[1]];
            if keys.shift {
                d[if d[0].abs() > d[1].abs() { 1 } else { 0 }] = 0.0;
            }
            self.drag_stretch(stretch, &from, d, keys.alt);
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return;
        }
        let point_near = |app: &App, p: Pos2| {
            app.chosen_vectors()
                .filter(|v| !matches!(v.prim, Prim::Bezier { .. }))
                .any(|v| v.paths.iter().flat_map(|q| &q.pts).any(|q| (app.to_screen(*q) - p).length() < 8.0))
        };
        if let Some((p, stretch)) = press.filter(|p| !point_near(self, *p)).and_then(|p| Some((p, self.stretch_under(p)?))) {
            let from = self.chosen_vectors().find(|v| v.id == stretch.id).map(|v| (v.prim.clone(), v.paths.clone()));
            if let Some(from) = from {
                self.checkpoint();
                self.view2d.drag = Drag::Stretch { stretch, start: self.to_world(p), from: Box::new(from) };
                return;
            }
        }
        if response.hover_pos().is_some_and(|p| self.curve_part_at(p).is_none() && !point_near(self, p) && self.stretch_under(p).is_some())
        {
            response.ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if let Some(p) = press {
            let on_shape = self.chosen_vectors().any(|v| matches!(v.prim, Prim::Bezier { .. }))
                && self.chosen_vectors().all(|v| matches!(v.prim, Prim::Bezier { .. }));
            if on_shape {
                self.view2d.drag = Drag::NodeBox(p);
                return;
            }
        }
        if let Some(p) = press {
            let mut best: Option<(f32, u64, usize, usize)> = None;
            // Curves are edited by their anchors and handles, not the points drawn along them.
            for v in self.chosen_vectors().filter(|v| !matches!(v.prim, Prim::Bezier { .. })) {
                for (pi, path) in v.paths.iter().enumerate() {
                    for (ni, n) in path.pts.iter().enumerate() {
                        let d = (self.to_screen(*n) - p).length();
                        if d < 8.0 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, v.id, pi, ni));
                        }
                    }
                }
            }
            if let Some((_, id, path, index)) = best {
                self.checkpoint();
                let start = self.doc.vectors.iter().find(|v| v.id == id).map_or([0.0, 0.0], |v| v.paths[path].pts[index]);
                self.view2d.drag = Drag::Node { id, path, index, start };
            }
        }
        // Values typed while dragging a point place it.
        if self.typed_value(&response.ctx) {
            return;
        }
        if let (Drag::Node { id, path, index, .. }, Some(p)) = (&self.view2d.drag, pointer) {
            let (id, path, index) = (*id, *path, *index);
            let world = self.snapped(self.to_world(p));
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                v.paths[path].pts[index] = world;
                v.prim = Prim::Free;
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
        }
    }
}
