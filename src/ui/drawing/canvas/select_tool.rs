//! The Select tool: choosing shapes, then moving, resizing and turning them by their handles; the gaps of a text.

use super::handles::{handle_points, BoxHandle};
use super::picking::{box_picks, box_touches};
use crate::geom::{self, P};
use crate::project::{spun, Prim, Vector};
use crate::ui::app::App;
use crate::ui::drawing::types::Drag;
use egui::CursorIcon::{ResizeHorizontal, ResizeNeSw, ResizeNwSe, ResizeVertical};
use egui::Pos2;

/// How near a gap between letters a click has to be, in pixels on screen.
const TEXT_GAP_REACH: f32 = 4.0;

impl App {
    pub(super) fn handle_select(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, shift: bool) {
        if let Some(p) = response.hover_pos() {
            self.select_cursor(response, p);
        }
        if response.double_clicked() && !shift && self.select_double_click(pointer) {
            return;
        }
        if response.clicked() {
            self.select_click(response, pointer, shift);
            return;
        }
        if let Some(p) = press {
            self.begin_select_drag(p);
        }
        if self.typed_value(&response.ctx) {
            return;
        }
        let Some(p) = pointer else { return };
        self.follow_select_drag(response, p, shift);
        if response.drag_stopped() {
            if let Drag::Box(start) = self.drawing.view2d.drag {
                self.work.selection.handles_on = None;
                let ids =
                    box_picks(&self.work.doc, self.drawing.view2d.to_world(start), self.drawing.view2d.to_world(p), box_touches(start, p));
                if !shift {
                    self.work.selection.shapes.clear();
                }
                for id in ids {
                    if !self.work.selection.shapes.contains(&id) {
                        self.work.selection.shapes.push(id);
                    }
                }
            }
            self.drawing.view2d.drag = Drag::None;
        }
    }

    /// The pointer's picture over a handle, and what a click between a text's letters would do.
    fn select_cursor(&mut self, response: &egui::Response, p: Pos2) {
        // By the way the handle goes: across, up to the right, up, up to the left.
        let icons = [ResizeHorizontal, ResizeNeSw, ResizeVertical, ResizeNwSe];
        if let Some(h) =
            handle_points(self.handle_box()).iter().find(|h| (self.drawing.view2d.to_screen(h.place) + h.out - p).length() < 7.0)
        {
            let way = (-h.out.y).atan2(h.out.x).to_degrees().rem_euclid(180.0);
            response.ctx.set_cursor_icon(icons[(way / 45.0).round() as usize % 4]);
        } else if self.rotate_handles().iter().any(|h| (*h - p).length() < 7.0) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Alias);
        } else if !self.rotate_handles().is_empty()
            && self.work.rotation_centre().is_some_and(|c| (self.drawing.view2d.to_screen(c) - p).length() < 7.0)
        {
            response.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if let Some((_, gap)) = self.text_gap_under(p) {
            // Between letters or lines of the chosen text: a click there moves them.
            self.work.notices.status =
                crate::i18n::tr("Click: closer. Shift: apart. Ctrl: a bigger step. Alt: all the letters of the line.").into();
            response.ctx.set_cursor_icon(if matches!(gap, crate::fonts::TextGap::Letter(_)) { ResizeHorizontal } else { ResizeVertical });
        }
    }

    /// A double click without Shift. True when it was taken.
    fn select_double_click(&mut self, pointer: Option<Pos2>) -> bool {
        // A double click on a text on a curve opens its settings.
        let hit = pointer.and_then(|p| self.pick(p));
        if let Some(id) = hit.filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id && v.on_curve.is_some())) {
            self.work.selection.shapes = vec![id];
            return self.edit_selected_shape();
        }
        // A double click takes in the whole of a piece, without choosing it from the buttons.
        if !self.work.selection.adjust_piece {
            let hit =
                pointer.and_then(|p| self.pick(p)).filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id && v.piece.is_some()));
            if let Some(id) = hit {
                self.work.selection.shapes = vec![id];
                self.select_piece();
                self.work.selection.handles_on = None;
                return true;
            }
        }
        // On a text or a code, it opens its form.
        if let Some(id) = hit.filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id && v.prim.is_words())) {
            self.work.selection.shapes = vec![id];
            return self.edit_selected_shape();
        }
        false
    }

    /// A click: between a text's letters it moves them; elsewhere it chooses what is under it.
    fn select_click(&mut self, response: &egui::Response, pointer: Option<Pos2>, shift: bool) {
        if let Some((id, gap)) = pointer.and_then(|p| self.text_gap_under(p)) {
            let keys = response.ctx.input(|i| i.modifiers);
            self.move_text_gap(id, gap, shift, keys.command, keys.alt);
            return;
        }
        let hit = pointer.and_then(|p| self.pick(p));
        match (hit, shift) {
            (Some(id), true) => {
                self.work.selection.handles_on = None;
                if let Some(i) = self.work.selection.shapes.iter().position(|s| *s == id) {
                    self.work.selection.shapes.remove(i);
                } else {
                    self.work.selection.shapes.push(id);
                }
            }
            // A click on what's already selected changes between just moving it and resizing it.
            (Some(id), false) if self.work.selection.shapes.contains(&id) => {
                let shown = self.work.selection.handles_on.as_deref() == Some(self.work.selection.shapes.as_slice());
                self.work.selection.handles_on = (!shown).then(|| self.work.selection.shapes.clone());
                if !self.work.selection.keep_rotate_centre {
                    self.work.selection.set_rotation_centre(None);
                }
            }
            (Some(id), false) => {
                self.work.selection.handles_on = None;
                self.work.selection.shapes = vec![id];
            }
            (None, false) => {
                self.work.selection.handles_on = None;
                self.work.selection.shapes.clear();
            }
            (None, true) => {}
        }
    }

    /// A press: on a handle it starts resizing or turning, on the selection moving it, elsewhere a box.
    fn begin_select_drag(&mut self, p: Pos2) {
        // The handle's own place, not its place on screen turned back: the screen rounds it, and a side
        // handle a hair off its anchor would be taken for a corner and stretch the shape a million times.
        let handle = handle_points(self.handle_box())
            .into_iter()
            .enumerate()
            .find(|(_, h)| (self.drawing.view2d.to_screen(h.place) + h.out - p).length() < 7.0);
        if let Some((index, BoxHandle { start, anchor, out, .. })) = handle {
            self.work.checkpoint();
            let orig = self.work.chosen_vectors().cloned().collect();
            let (middle, angle) = self.turned_box().map_or((anchor, 0.0), |b| (b.middle(), b.angle));
            // The first four handles are the corners.
            self.drawing.view2d.drag = Drag::Scale { anchor, middle, start, corner: index < 4, out, angle, orig };
        } else if let (Some(centre), true) = (self.work.rotation_centre(), self.rotate_handles().iter().any(|h| (*h - p).length() < 7.0)) {
            self.work.checkpoint();
            let moving = self.work.moving_ids();
            let orig = self.work.doc.vectors.iter().filter(|v| moving.contains(&v.id)).cloned().collect();
            self.drawing.view2d.drag = Drag::Rotate { centre, start: self.drawing.view2d.to_world(p), orig };
        } else if !self.rotate_handles().is_empty()
            && self.work.rotation_centre().is_some_and(|c| (self.drawing.view2d.to_screen(c) - p).length() < 7.0)
        {
            self.drawing.view2d.drag = Drag::RotateCentre;
        } else {
            self.press_off_the_handles(p);
        }
    }

    /// A press away from the handles: it chooses a shape, starts moving the selection, or starts a box.
    fn press_off_the_handles(&mut self, p: Pos2) {
        // Dragging from inside a shape that isn't selected draws a box, so the shapes
        // within a panel can be selected without moving the panel.
        let hit = self.pick_edge(p).or_else(|| self.pick(p).filter(|id| self.work.selection.shapes.contains(id)));
        match hit {
            // A shape not selected yet is only selected by the first press, even if the
            // pointer then moves: it takes a second press to move it, so a shape isn't
            // moved by mistake while choosing it (seen by the person).
            Some(id) if !self.work.selection.shapes.contains(&id) => {
                self.work.selection.handles_on = None;
                self.work.selection.shapes = vec![id];
                self.drawing.view2d.drag = Drag::None;
            }
            // Selected but without its handles (the first mode): no move either. The
            // inside of the selection is offered to drag only with the select
            // tool's handles on.
            Some(_) if self.work.selection.handles_on.as_deref() != Some(self.work.selection.shapes.as_slice()) => {
                self.drawing.view2d.drag = Drag::None;
            }
            Some(_) => {
                self.work.checkpoint();
                // Where it was grabbed, as it is: the selection's own points do the catching.
                let at = self.drawing.view2d.to_world(p);
                self.drawing.view2d.drag = Drag::Move { last: at, start: at };
            }
            None => self.drawing.view2d.drag = Drag::Box(p),
        }
    }

    /// The drag under way follows the pointer: moving, resizing, turning, or placing the turning centre.
    fn follow_select_drag(&mut self, response: &egui::Response, p: Pos2, shift: bool) {
        match self.drawing.view2d.drag.clone() {
            Drag::Move { last, start } => {
                let raw = self.drawing.view2d.to_world(p);
                let wanted = [raw[0] - start[0], raw[1] - start[1]];
                let applied = [last[0] - start[0], last[1] - start[1]];
                let (delta, caught) = self.move_snapped_saying(wanted, applied);
                if let Some(said) = caught {
                    self.work.notices.status = said;
                }
                self.work.translate_selected(delta[0] - applied[0], delta[1] - applied[1]);
                self.drawing.view2d.drag = Drag::Move { last: [start[0] + delta[0], start[1] + delta[1]], start };
            }
            Drag::Scale { anchor, middle, start, corner, out, angle, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                // With Shift it grows from its middle.
                let anchor = if shift { middle } else { anchor };
                let now = spun(self.snapped(self.drawing.view2d.to_world(p - out)), -angle);
                let now = if corner && !alt { geom::keep_proportions(start, now, anchor) } else { now };
                // Each way stretches by how far the handle has gone from what stays put; a handle level with it
                // (exactly: both are the drawing's own numbers) leaves that way alone.
                let ratio = |n: f64, s: f64, a: f64| if s == a { 1.0 } else { (n - a) / (s - a) };
                let (sx, sy) = (ratio(now[0], start[0], anchor[0]), ratio(now[1], start[1], anchor[1]));
                self.stretch_from(&orig, anchor, [sx, sy], angle);
            }
            Drag::Rotate { centre, start, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                let now = self.drawing.view2d.to_world(p);
                let degrees = geom::turned_degrees(centre, start, now, alt);
                self.turn_from(&orig, centre, degrees);
                self.work.notices.status = tf!("Turned {:.1} degrees", degrees);
            }
            Drag::RotateCentre => {
                let at = self.snapped(self.drawing.view2d.to_world(p));
                self.work.selection.set_rotation_centre(Some(at));
            }
            _ => {}
        }
    }

    /// How far a moved selection goes when the pointer has gone `wanted` from where it was grabbed:
    /// its nine points (corners, middles of the sides and its centre) are each tried against what
    /// is around, and the one caught nearest decides; so its centre catches on another shape's
    /// centre, or lines up with it, wherever it was grabbed. Without a catch, the grid if it's on.
    /// `applied` is how far it has gone already.
    /// Also what caught: which point of the selection on what ("Centre on Point").
    fn move_snapped_saying(&self, wanted: P, applied: P) -> (P, Option<String>) {
        let Some((lo, hi)) = self.work.moving_bbox() else { return (wanted, None) };
        // The box where it was before the move.
        let (lo, hi) = ([lo[0] - applied[0], lo[1] - applied[1]], [hi[0] - applied[0], hi[1] - applied[1]]);
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let points = [mid, lo, hi, [lo[0], hi[1]], [hi[0], lo[1]], [mid[0], lo[1]], [mid[0], hi[1]], [lo[0], mid[1]], [hi[0], mid[1]]];
        let names = [
            crate::i18n::tr("Centre"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
        ];
        // A point, centre or crossing caught beats a line followed or a line-up.
        let rank = |k: crate::ui::drawing::snap::SnapKind| match k {
            crate::ui::drawing::snap::SnapKind::Point
            | crate::ui::drawing::snap::SnapKind::Center
            | crate::ui::drawing::snap::SnapKind::Middle
            | crate::ui::drawing::snap::SnapKind::Crossing => 0,
            _ => 1,
        };
        let mut best: Option<(usize, f64, P, crate::ui::drawing::snap::SnapHit, &str)> = None;
        // A little wider than the pointer's own reach: the shape's points are what's aimed with.
        for (p, name) in points.iter().zip(names) {
            let moved = [p[0] + wanted[0], p[1] + wanted[1]];
            let Some(hit) = self.smart_snap_within(moved, 12.0) else { continue };
            let fix = [hit.at[0] - moved[0], hit.at[1] - moved[1]];
            let d = fix[0].hypot(fix[1]);
            let r = rank(hit.kind);
            if best.as_ref().is_none_or(|b| (r, d) < (b.0, b.1)) {
                best = Some((r, d, fix, hit, name));
            }
        }
        if let Some((_, _, fix, hit, name)) = best {
            self.drawing.view2d.snap_hit.set(Some(hit));
            return ([wanted[0] + fix[0], wanted[1] + fix[1]], Some(tf!("{} on {}", name, hit.kind.label())));
        }
        self.drawing.view2d.snap_hit.set(None);
        if self.drawing.view2d.snap {
            // On the grid: its bottom left corner on a grid point.
            let corner = [lo[0] + wanted[0], lo[1] + wanted[1]];
            let on = self.snapped(corner);
            return ([on[0] - lo[0], on[1] - lo[1]], None);
        }
        (wanted, None)
    }

    /// Puts the shapes back as they were, then turns them about `centre`.
    pub(super) fn turn_from(&mut self, orig: &[Vector], centre: P, degrees: f64) {
        let (s, k) = degrees.to_radians().sin_cos();
        self.place_from(orig, &|p| {
            let (x, y) = (p[0] - centre[0], p[1] - centre[1]);
            [centre[0] + x * k - y * s, centre[1] + x * s + y * k]
        });
    }

    /// Stretches shapes from how they were, each way of a box turned by `angle`; `anchor` is as if
    /// the box stood straight.
    pub(super) fn stretch_from(&mut self, orig: &[Vector], anchor: P, by: [f64; 2], angle: f64) {
        let stretched = |p: P| {
            let q = spun(p, -angle);
            spun([anchor[0] + (q[0] - anchor[0]) * by[0], anchor[1] + (q[1] - anchor[1]) * by[1]], angle)
        };
        self.place_from(orig, &stretched);
    }

    /// Puts shapes back as they were, then turns or stretches them by `f`.
    fn place_from(&mut self, orig: &[Vector], f: &impl Fn(P) -> P) {
        for before in orig {
            if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == before.id) {
                *v = before.clone();
                v.place(f);
            }
        }
    }

    /// With one text chosen, the gap between its letters or lines under the pointer.
    pub(crate) fn text_gap_under(&self, p: Pos2) -> Option<(u64, crate::fonts::TextGap)> {
        let [only] = self.work.selection.shapes.as_slice() else { return None };
        let v = self.work.doc.vectors.iter().find(|v| v.id == *only)?;
        let (Prim::Text { at, height, text, style }, by) = v.drawn_as()? else { return None };
        if style.vertical {
            return None;
        }
        let reach = (TEXT_GAP_REACH / self.drawing.view2d.scale) as f64;
        // Where that is in the text as it would be written straight.
        let p = by.undone()?.about(at, self.drawing.view2d.to_world(p));
        crate::fonts::gap_at(&text, height, at, &style, p, reach / by.stretch()[0]).map(|g| (v.id, g))
    }

    /// Text spacing clicks: letters or lines closer, apart with
    /// Shift, by a bigger step with Ctrl. One undo step each.
    /// `line`: every letter of the line the gap is in (Alt).
    fn move_text_gap(&mut self, id: u64, gap: crate::fonts::TextGap, apart: bool, coarse: bool, line: bool) {
        let Some(i) = self.work.doc.vectors.iter().position(|v| v.id == id) else { return };
        let Some((Prim::Text { at, height, text, mut style }, by)) = self.work.doc.vectors[i].drawn_as() else { return };
        let changed = match gap {
            crate::fonts::TextGap::Letter(index) if line => crate::fonts::adjust_line(&text, height, at, &mut style, index, apart, coarse),
            _ => crate::fonts::adjust_gap(&text, height, at, &mut style, gap, apart, coarse),
        };
        if !changed {
            return;
        }
        self.work.checkpoint();
        let prim = Prim::Text { at, height, text, style }.placed(by);
        self.work.doc.vectors[i].paths = prim.paths();
        self.work.doc.vectors[i].prim = prim;
        self.work.dirty = true;
    }
}
