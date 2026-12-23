//! The Nodes tool: picking and dragging the points of shapes, and a curve's anchors and handles.

use super::{Camera2d, View2dState};
use crate::geom::P;
use crate::project::Prim;
use crate::ui::app::{Selection, Work};
use crate::ui::drawing::nodes::{line_up, picks, stretch};
use crate::ui::drawing::types::Drag;
use egui::{Pos2, Rect};

impl Camera2d {
    /// The anchor or handle of a selected curve under `p`: (shape, anchor, part).
    fn curve_part_at(&self, work: &Work, p: Pos2) -> Option<(u64, usize, u8)> {
        let mut best: Option<(f32, u64, usize, u8)> = None;
        for v in work.chosen_vectors() {
            let Prim::Bezier { anchors, .. } = v.prim() else { continue };
            for (k, a) in anchors.iter().enumerate() {
                for (part, q) in [(0u8, a.at), (1, a.back), (2, a.on)] {
                    if part > 0 && q == a.at {
                        continue;
                    }
                    let d = (self.to_screen(q) - p).length();
                    // Anchors win a tie with their own handles.
                    let d = if part == 0 { d - 0.5 } else { d };
                    if d < 8.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id(), k, part));
                    }
                }
            }
        }
        best.map(|(_, id, k, part)| (id, k, part))
    }

    /// Whether a point of a plain shape (not a curve) being edited is under `p`.
    fn plain_point_near(&self, work: &Work, p: Pos2) -> bool {
        work.chosen_vectors()
            .filter(|v| !matches!(v.prim(), Prim::Bezier { .. }))
            .any(|v| v.paths.iter().flat_map(|q| &q.pts).any(|q| (self.to_screen(*q) - p).length() < 8.0))
    }

    /// A double click on a curve's anchor makes it smooth, or a corner again; on the line, adds a point.
    /// True when it was taken.
    fn nodes_double_click(&self, work: &mut Work, pointer: Option<Pos2>) -> bool {
        let on_part = pointer.and_then(|p| self.curve_part_at(work, p));
        if on_part.is_none() {
            if let Some(p) = pointer {
                let reach = (8.0 / self.scale) as f64;
                if crate::ui::drawing::nodes::add_node_at(work, self.to_world(p), reach) {
                    return true;
                }
            }
        }
        if let Some((id, k, 0)) = on_part {
            work.checkpoint();
            if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == id) {
                if let Some((anchors, closed)) = v.curve_mut() {
                    crate::bezier::toggle_smooth(anchors, *closed, k);
                    crate::bezier::refresh_smart(anchors, *closed);
                }
                v.paths = v.prim().paths();
            }
            return true;
        }
        false
    }

    /// A click picks a curve's point, or the shape to edit.
    fn nodes_click(&self, work: &mut Work, response: &egui::Response, pointer: Option<Pos2>) {
        if let Some((id, anchor, part)) = pointer.and_then(|p| self.curve_part_at(work, p)) {
            if part == 0 {
                let shift = response.ctx.input(|i| i.modifiers.shift);
                work.selection.pick_node(id, anchor, shift);
            }
            return;
        }
        if let Some((id, k)) = pointer.and_then(|p| self.plain_point_at(work, p)) {
            let shift = response.ctx.input(|i| i.modifiers.shift);
            work.selection.pick_node(id, k, shift);
            return;
        }
        let hit = pointer.and_then(|p| self.pick(work, p));
        // Shift adds a shape to those being edited, so its points can be picked with theirs.
        if response.ctx.input(|i| i.modifiers.shift) {
            if let Some(id) = hit.filter(|id| !work.selection.shapes.contains(id)) {
                work.selection.shapes.push(id);
            }
            return;
        }
        work.selection.shapes = hit.into_iter().collect();
        work.selection.picked_nodes.clear();
    }

    /// The point of a plain line under `p` that can be picked: (shape, point).
    fn plain_point_at(&self, work: &Work, p: Pos2) -> Option<(u64, usize)> {
        let is_curve = |id: u64| work.chosen_vectors().any(|v| v.id() == id && matches!(v.prim(), Prim::Bezier { .. }));
        crate::ui::drawing::nodes::picks::pickable_points(work)
            .filter(|(id, _, _)| !is_curve(*id))
            .map(|(id, k, at)| ((self.to_screen(at) - p).length(), id, k))
            .filter(|(d, _, _)| *d < 8.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, k)| (id, k))
    }
}

impl View2dState {
    /// Moves the held part (shape, anchor, which part of it) of a curve to the pointer; an anchor
    /// with Shift lined up with the curve's other anchors. What it lined up with.
    fn drag_curve_part(&self, work: &mut Work, response: &egui::Response, (id, k, part): (u64, usize, u8), p: Pos2) -> [Option<P>; 2] {
        let world = self.snapped(work, self.camera.to_world(p));
        // Alt breaks a smooth anchor's handles apart.
        let (alt, shift) = response.ctx.input(|i| (i.modifiers.alt, i.modifiers.shift));
        // The other points picked on the same curve move along with the one held.
        let along: Vec<usize> = if part == 0 && work.selection.picked_nodes.contains(&(id, k)) {
            work.selection.picked_nodes.iter().filter(|n| n.0 == id && n.1 != k).map(|n| n.1).collect()
        } else {
            Vec::new()
        };
        let (world, lined) = if shift && !alt && part == 0 {
            line_up::line_up_anchor(work, id, k, &along, world, line_up::LINE_UP_REACH_PX / self.camera.scale as f64)
        } else {
            (world, [None, None])
        };
        if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == id) {
            if let Some((anchors, closed)) = v.curve_mut() {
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
            v.paths = v.prim().paths();
        }
        lined
    }

    /// A press on a point of a plain shape starts dragging the nearest one.
    fn begin_point_drag(&mut self, work: &mut Work, p: Pos2) {
        let mut best: Option<(f32, u64, usize, usize)> = None;
        // Curves are edited by their anchors and handles, not the points drawn along them.
        for v in work.chosen_vectors().filter(|v| !matches!(v.prim(), Prim::Bezier { .. })) {
            for (pi, path) in v.paths.iter().enumerate() {
                for (ni, n) in path.pts.iter().enumerate() {
                    let d = (self.camera.to_screen(*n) - p).length();
                    if d < 8.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id(), pi, ni));
                    }
                }
            }
        }
        if let Some((_, id, path, index)) = best {
            work.checkpoint();
            let start = work.doc.vectors.iter().find(|v| v.id() == id).map_or([0.0, 0.0], |v| v.paths[path].pts[index]);
            self.drag = Drag::Node { id, path, index, start, lined_up: [None, None] };
        }
    }

    /// The drags on a curve follow the pointer: a point or a handle, the box that picks points, a
    /// stretch of line. True when one of them is under way.
    fn follow_curve_drags(&mut self, work: &mut Work, response: &egui::Response, pointer: Option<Pos2>) -> bool {
        if let (Drag::Handle { id, anchor, part, .. }, Some(p)) = (&self.drag, pointer) {
            let (id, k, part) = (*id, *anchor, *part);
            let lined = self.drag_curve_part(work, response, (id, k, part), p);
            if let Drag::Handle { lined_up, .. } = &mut self.drag {
                *lined_up = lined;
            }
            if response.drag_stopped() {
                self.drag = Drag::None;
            }
            return true;
        }
        // A box drawn from an empty place picks the curve points inside it (Shift adds to them).
        if let Drag::NodeBox(start) = self.drag {
            if response.drag_stopped() {
                if let Some(end) = pointer {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    crate::ui::drawing::nodes::pick_nodes_in(work, &self.camera, Rect::from_two_pos(start, end), shift);
                }
                self.drag = Drag::None;
            }
            return true;
        }
        // A stretch of line dragged whole; Alt bends it, Shift keeps it going straight across or up.
        if let (Drag::Stretch { stretch, start, from }, Some(p)) = (self.drag.clone(), pointer) {
            let keys = response.ctx.input(|i| i.modifiers);
            let now = self.camera.to_world(p);
            let mut d = [now[0] - start[0], now[1] - start[1]];
            if keys.shift {
                d[if d[0].abs() > d[1].abs() { 1 } else { 0 }] = 0.0;
            }
            stretch.drag(&mut work.doc.vectors, &from, d, keys.alt);
            if response.drag_stopped() {
                self.drag = Drag::None;
            }
            return true;
        }
        false
    }

    /// A press on a stretch of line, away from its points, starts dragging it whole. True when it did.
    fn begin_stretch(&mut self, work: &mut Work, p: Pos2) -> bool {
        if let Some((p, stretch)) = Some(p)
            .filter(|p| !self.camera.plain_point_near(work, *p))
            .and_then(|p| Some((p, crate::ui::drawing::nodes::stretch::stretch_under(work, &self.camera, p)?)))
        {
            let from = work.chosen_vectors().find(|v| v.id() == stretch.id).map(|v| (v.prim().clone(), v.paths.clone()));
            if let Some(from) = from {
                work.checkpoint();
                self.drag = Drag::Stretch { stretch, start: self.camera.to_world(p), from: Box::new(from) };
                return true;
            }
        }
        false
    }
}

impl Selection {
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
}

impl View2dState {
    pub(super) fn handle_nodes(&mut self, work: &mut Work, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) {
        if response.double_clicked() && self.camera.nodes_double_click(work, pointer) {
            return;
        }
        if response.clicked() {
            self.camera.nodes_click(work, response, pointer);
            return;
        }
        if let Some(p) = press {
            self.press_on_point(work, response, p);
        }
        if self.follow_curve_drags(work, response, pointer) {
            return;
        }
        if press.is_some_and(|p| self.begin_stretch(work, p)) {
            return;
        }
        if response.hover_pos().is_some_and(|p| {
            self.camera.curve_part_at(work, p).is_none()
                && !self.camera.plain_point_near(work, p)
                && stretch::stretch_under(work, &self.camera, p).is_some()
        }) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if let Some(p) = press {
            if picks::all_pickable(work) && !self.camera.plain_point_near(work, p) {
                self.drag = Drag::NodeBox(p);
                return;
            }
        }
        if let Some(p) = press {
            self.begin_point_drag(work, p);
        }
        // Values typed while dragging a point place it.
        if self.typed_value(work, &response.ctx) {
            return;
        }
        self.follow_point_drag(work, response, pointer);
    }

    /// A press on a curve's point or handle picks it (Shift adds it to those picked, or takes it
    /// out) and holds it; one on a plain shape's point picks it.
    fn press_on_point(&mut self, work: &mut Work, response: &egui::Response, p: Pos2) {
        if let Some((id, anchor, part)) = self.camera.curve_part_at(work, p) {
            if part == 0 {
                let shift = response.ctx.input(|i| i.modifiers.shift);
                work.selection.pick_node(id, anchor, shift);
            }
            work.checkpoint();
            self.drag = Drag::Handle { id, anchor, part, lined_up: [None, None] };
        } else if let Some((id, k)) = self.camera.plain_point_at(work, p) {
            let shift = response.ctx.input(|i| i.modifiers.shift);
            work.selection.pick_node(id, k, shift);
        }
    }

    /// A plain shape's point held and dragged goes where the pointer is, snapped, with the other
    /// points picked on the same shape; with Shift, lined up with the shape's other points. Let go,
    /// the drag ends.
    fn follow_point_drag(&mut self, work: &mut Work, response: &egui::Response, pointer: Option<Pos2>) {
        if let (Drag::Node { id, path, index, .. }, Some(p)) = (&self.drag, pointer) {
            let (id, path, index) = (*id, *path, *index);
            let world = self.snapped(work, self.camera.to_world(p));
            // The other points picked on the same shape move along with the one held.
            let along: Vec<usize> = if work.selection.picked_nodes.contains(&(id, index)) {
                picks::live_picked_nodes(work).iter().filter(|n| n.0 == id && n.1 != index).map(|n| n.1).collect()
            } else {
                Vec::new()
            };
            // Alt holds all catching off, this too.
            let (world, lined) = if response.ctx.input(|i| i.modifiers.shift && !i.modifiers.alt) {
                line_up::line_up_point(work, id, (path, index), &along, world, line_up::LINE_UP_REACH_PX / self.camera.scale as f64)
            } else {
                (world, [None, None])
            };
            if let Drag::Node { lined_up, .. } = &mut self.drag {
                *lined_up = lined;
            }
            if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == id) {
                let was = v.paths[path].pts[index];
                for k in along {
                    let q = &mut v.paths[path].pts[k];
                    *q = [q[0] + world[0] - was[0], q[1] + world[1] - was[1]];
                }
                v.paths[path].pts[index] = world;
                v.forget_drawn_as();
            }
            if response.drag_stopped() {
                self.drag = Drag::None;
            }
        }
    }
}
