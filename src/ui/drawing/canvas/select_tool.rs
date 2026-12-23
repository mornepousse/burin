//! The Select tool: choosing shapes, then moving, resizing and turning them by their handles; the gaps of a text.

use super::handles::{handle_box, handle_points, BoxHandle};
use super::picking::{box_picks, box_touches};
use super::{Camera2d, View2dState};
use crate::fonts::TextGap;
use crate::geom::{self, P};
use crate::project::snap::SnapKind;
use crate::project::{spun, Prim, TurnedBox};
use crate::ui::app::{App, Work};
use crate::ui::drawing::selection_edit::groups;
use crate::ui::drawing::types::Drag;
use egui::CursorIcon::{ResizeHorizontal, ResizeNeSw, ResizeNwSe, ResizeVertical};
use egui::Pos2;

/// How near a gap between letters a click has to be, in pixels on screen.
const TEXT_GAP_REACH: f32 = 4.0;

impl Camera2d {
    /// The pointer's picture over a handle of `frame`, the chosen shapes' box, and what a click between a text's letters would do.
    fn select_cursor(&self, work: &mut Work, frame: Option<TurnedBox>, response: &egui::Response, p: Pos2) {
        // By the way the handle goes: across, up to the right, up, up to the left.
        let icons = [ResizeHorizontal, ResizeNeSw, ResizeVertical, ResizeNwSe];
        if let Some(h) = handle_points(frame).iter().find(|h| (self.to_screen(h.place) + h.out - p).length() < 7.0) {
            let way = (-h.out.y).atan2(h.out.x).to_degrees().rem_euclid(180.0);
            response.ctx.set_cursor_icon(icons[(way / 45.0).round() as usize % 4]);
        } else if self.rotate_handles(frame).iter().any(|h| (*h - p).length() < 7.0) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Alias);
        } else if !self.rotate_handles(frame).is_empty() && work.rotation_centre().is_some_and(|c| (self.to_screen(c) - p).length() < 7.0) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if let Some((_, gap)) = self.text_gap_under(work, p) {
            // Between letters or lines of the chosen text: a click there moves them.
            work.notices.status =
                crate::i18n::tr("Click: closer. Shift: apart. Ctrl: a bigger step. Alt: all the letters of the line.").into();
            response.ctx.set_cursor_icon(if matches!(gap, TextGap::Letter(_)) { ResizeHorizontal } else { ResizeVertical });
        }
    }

    /// A click: between a text's letters it moves them; elsewhere it chooses what is under it.
    fn select_click(&self, work: &mut Work, response: &egui::Response, pointer: Option<Pos2>, shift: bool) {
        if let Some((id, gap)) = pointer.and_then(|p| self.text_gap_under(work, p)) {
            let keys = response.ctx.input(|i| i.modifiers);
            move_text_gap(work, id, gap, shift, keys.command, keys.alt);
            return;
        }
        let hit = pointer.and_then(|p| self.pick(work, p));
        match (hit, shift) {
            (Some(id), true) => {
                work.selection.handles_on = None;
                if let Some(i) = work.selection.shapes.iter().position(|s| *s == id) {
                    work.selection.shapes.remove(i);
                } else {
                    work.selection.shapes.push(id);
                }
            }
            // A click on what's already selected changes between just moving it and resizing it.
            (Some(id), false) if work.selection.shapes.contains(&id) => {
                let shown = work.selection.handles_on.as_deref() == Some(work.selection.shapes.as_slice());
                work.selection.handles_on = (!shown).then(|| work.selection.shapes.clone());
                if !work.selection.keep_rotate_centre {
                    work.selection.set_rotation_centre(None);
                }
            }
            (Some(id), false) => {
                work.selection.handles_on = None;
                work.selection.shapes = vec![id];
            }
            (None, false) => {
                work.selection.handles_on = None;
                work.selection.shapes.clear();
            }
            (None, true) => {}
        }
    }

    /// With one text chosen, the gap between its letters or lines under the pointer.
    pub(crate) fn text_gap_under(&self, work: &Work, p: Pos2) -> Option<(u64, TextGap)> {
        let [only] = work.selection.shapes.as_slice() else { return None };
        let v = work.doc.vectors.iter().find(|v| v.id() == *only)?;
        let (Prim::Text { at, height, text, style }, by) = v.drawn_as()? else { return None };
        if style.vertical {
            return None;
        }
        let reach = (TEXT_GAP_REACH / self.scale) as f64;
        // Where that is in the text as it would be written straight.
        let p = by.undone()?.about(at, self.to_world(p));
        crate::fonts::gap_at(&text, height, at, &style, p, reach / by.stretch()[0]).map(|g| (v.id(), g))
    }
}

impl View2dState {
    /// A press: on a handle of `frame`, the chosen shapes' box, it starts resizing or turning, on the selection moving it, elsewhere a box.
    /// With Alt held (`alt`), a press on a shape moves a copy of the selection instead.
    fn begin_select_drag(&mut self, work: &mut Work, frame: Option<TurnedBox>, p: Pos2, alt: bool) {
        // The handle's own place, not its place on screen turned back: the screen rounds it, and a side
        // handle a hair off its anchor would be taken for a corner and stretch the shape a million times.
        let handle =
            handle_points(frame).into_iter().enumerate().find(|(_, h)| (self.camera.to_screen(h.place) + h.out - p).length() < 7.0);
        if let Some((index, BoxHandle { start, anchor, out, .. })) = handle {
            work.checkpoint();
            let orig = work.chosen_vectors().cloned().collect();
            let (middle, angle) = frame.map_or((anchor, 0.0), |b| (b.middle(), b.angle));
            // The first four handles are the corners.
            self.drag = Drag::Scale { anchor, middle, start, corner: index < 4, out, angle, orig };
        } else if let (Some(centre), true) =
            (work.rotation_centre(), self.camera.rotate_handles(frame).iter().any(|h| (*h - p).length() < 7.0))
        {
            work.checkpoint();
            let moving = work.moving_ids();
            let orig = work.doc.vectors.iter().filter(|v| moving.contains(&v.id())).cloned().collect();
            self.drag = Drag::Rotate { centre, start: self.camera.to_world(p), orig };
        } else if !self.camera.rotate_handles(frame).is_empty()
            && work.rotation_centre().is_some_and(|c| (self.camera.to_screen(c) - p).length() < 7.0)
        {
            self.drag = Drag::RotateCentre;
        } else {
            self.press_off_the_handles(work, p, alt);
        }
    }

    /// A press away from the handles: it chooses a shape, starts moving the selection, or starts a box.
    /// With Alt, on a shape it moves a copy of the selection.
    fn press_off_the_handles(&mut self, work: &mut Work, p: Pos2, alt: bool) {
        // Dragging from inside a shape that isn't selected draws a box, so the shapes
        // within a panel can be selected without moving the panel.
        let hit = self.camera.pick_edge(work, p).or_else(|| self.camera.pick(work, p).filter(|id| work.selection.shapes.contains(id)));
        match hit {
            // Alt held on a shape (chosen first if it wasn't): a copy of the selection, made exactly
            // where it is as a paste makes it, is what the drag moves; the original stays. One undo
            // takes the copy away. Only a drag gets here: an Alt-click copies nothing. Alt still
            // holds snapping off, so the copy moves free.
            Some(id) if alt => {
                if !work.selection.shapes.contains(&id) {
                    work.selection.shapes = vec![id];
                }
                let items = work.chosen_vectors().cloned().collect();
                work.add_copies_in_place(items);
                let at = self.camera.to_world(p);
                self.drag = Drag::Move { last: at, start: at };
            }
            // A shape not selected yet is only selected by the first press, even if the
            // pointer then moves: it takes a second press to move it, so a shape isn't
            // moved by mistake while choosing it (seen by the person).
            Some(id) if !work.selection.shapes.contains(&id) => {
                work.selection.handles_on = None;
                work.selection.shapes = vec![id];
                self.drag = Drag::None;
            }
            // Selected but without its handles (the first mode): no move either. The
            // inside of the selection is offered to drag only with the select
            // tool's handles on.
            Some(_) if work.selection.handles_on.as_deref() != Some(work.selection.shapes.as_slice()) => {
                self.drag = Drag::None;
            }
            Some(_) => {
                work.checkpoint();
                // Where it was grabbed, as it is: the selection's own points do the catching.
                let at = self.camera.to_world(p);
                self.drag = Drag::Move { last: at, start: at };
            }
            None => self.drag = Drag::Box(p),
        }
    }

    /// The drag under way follows the pointer: moving, resizing, turning, or placing the turning centre.
    fn follow_select_drag(&mut self, work: &mut Work, response: &egui::Response, p: Pos2, shift: bool) {
        match self.drag.clone() {
            Drag::Move { last, start } => {
                let raw = self.camera.to_world(p);
                let wanted = [raw[0] - start[0], raw[1] - start[1]];
                let applied = [last[0] - start[0], last[1] - start[1]];
                let (delta, caught) = self.move_snapped_saying(work, wanted, applied);
                if let Some(said) = caught {
                    work.notices.status = said;
                }
                work.translate_selected(delta[0] - applied[0], delta[1] - applied[1]);
                self.drag = Drag::Move { last: [start[0] + delta[0], start[1] + delta[1]], start };
            }
            Drag::Scale { anchor, middle, start, corner, out, angle, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                // With Shift it grows from its middle.
                let anchor = if shift { middle } else { anchor };
                let now = spun(self.snapped(work, self.camera.to_world(p - out)), -angle);
                let now = if corner && !alt { geom::keep_proportions(start, now, anchor) } else { now };
                // Each way stretches by how far the handle has gone from what stays put; a handle level with it
                // (exactly: both are the drawing's own numbers) leaves that way alone.
                let ratio = |n: f64, s: f64, a: f64| if s == a { 1.0 } else { (n - a) / (s - a) };
                let (sx, sy) = (ratio(now[0], start[0], anchor[0]), ratio(now[1], start[1], anchor[1]));
                work.doc.vectors.stretch_from(&orig, anchor, [sx, sy], angle);
            }
            Drag::Rotate { centre, start, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                let now = self.camera.to_world(p);
                let degrees = geom::turned_degrees(centre, start, now, alt);
                work.doc.vectors.turn_from(&orig, centre, degrees);
                work.notices.status = tf!("Turned {:.1} degrees", degrees);
            }
            Drag::RotateCentre => {
                let at = self.snapped(work, self.camera.to_world(p));
                work.selection.set_rotation_centre(Some(at));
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
    fn move_snapped_saying(&self, work: &Work, wanted: P, applied: P) -> (P, Option<String>) {
        let Some((lo, hi)) = work.moving_bbox() else { return (wanted, None) };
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
        let rank = |k: SnapKind| match k {
            SnapKind::Point | SnapKind::Center | SnapKind::Middle | SnapKind::Crossing => 0,
            _ => 1,
        };
        let mut best: Option<(usize, f64, P, crate::project::snap::SnapHit, &str)> = None;
        // A little wider than the pointer's own reach: the shape's points are what's aimed with.
        for (p, name) in points.iter().zip(names) {
            let moved = [p[0] + wanted[0], p[1] + wanted[1]];
            let Some(hit) = self.smart_snap_within(work, moved, 12.0) else { continue };
            let fix = [hit.at[0] - moved[0], hit.at[1] - moved[1]];
            let d = fix[0].hypot(fix[1]);
            let r = rank(hit.kind);
            if best.as_ref().is_none_or(|b| (r, d) < (b.0, b.1)) {
                best = Some((r, d, fix, hit, name));
            }
        }
        if let Some((_, _, fix, hit, name)) = best {
            self.snap_hit.set(Some(hit));
            return ([wanted[0] + fix[0], wanted[1] + fix[1]], Some(tf!("{} on {}", name, hit.kind.label())));
        }
        self.snap_hit.set(None);
        if self.snap {
            // On the grid: its bottom left corner on a grid point.
            let corner = [lo[0] + wanted[0], lo[1] + wanted[1]];
            let on = self.snapped(work, corner);
            return ([on[0] - lo[0], on[1] - lo[1]], None);
        }
        (wanted, None)
    }
}

impl App {
    pub(super) fn handle_select(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, shift: bool) {
        if let Some(p) = response.hover_pos() {
            let frame = handle_box(&self.work);
            self.drawing.view2d.camera.select_cursor(&mut self.work, frame, response, p);
        }
        if response.double_clicked() && !shift && self.select_double_click(pointer) {
            return;
        }
        if response.clicked() {
            self.drawing.view2d.camera.select_click(&mut self.work, response, pointer, shift);
            return;
        }
        if let Some(p) = press {
            let frame = handle_box(&self.work);
            let alt = response.ctx.input(|i| i.modifiers.alt);
            self.drawing.view2d.begin_select_drag(&mut self.work, frame, p, alt);
        }
        if self.drawing.view2d.typed_value(&mut self.work, &response.ctx) {
            return;
        }
        let Some(p) = pointer else { return };
        self.drawing.view2d.follow_select_drag(&mut self.work, response, p, shift);
        if response.drag_stopped() {
            if let Drag::Box(start) = self.drawing.view2d.drag {
                self.work.selection.handles_on = None;
                let ids = box_picks(
                    &self.work.doc,
                    self.drawing.view2d.camera.to_world(start),
                    self.drawing.view2d.camera.to_world(p),
                    box_touches(start, p),
                );
                if !shift {
                    self.work.selection.shapes.clear();
                }
                for id in ids {
                    if !self.work.selection.shapes.contains(&id) {
                        self.work.selection.shapes.push(id);
                    }
                }
            }
            if let Drag::Rotate { orig, .. } = &self.drawing.view2d.drag {
                let ids: Vec<u64> = orig.iter().map(|v| v.id()).collect();
                if let Some(degrees) = turned_by(orig, &self.work.doc) {
                    self.work.turn_rules_of(&ids, degrees);
                }
            }
            self.drawing.view2d.drag = Drag::None;
        }
    }

    /// A double click without Shift. True when it was taken.
    fn select_double_click(&mut self, pointer: Option<Pos2>) -> bool {
        // A double click on a text on a curve opens its settings.
        let hit = pointer.and_then(|p| self.drawing.view2d.camera.pick(&self.work, p));
        if let Some(id) = hit.filter(|id| self.work.doc.vectors.iter().any(|v| v.id() == *id && v.on_curve.is_some())) {
            self.work.selection.shapes = vec![id];
            return self.edit_selected_shape();
        }
        // A double click takes in the whole of a piece, without choosing it from the buttons.
        if !self.work.selection.adjust_piece {
            let hit = pointer
                .and_then(|p| self.drawing.view2d.camera.pick(&self.work, p))
                .filter(|id| self.work.doc.vectors.iter().any(|v| v.id() == *id && v.piece.is_some()));
            if let Some(id) = hit {
                self.work.selection.shapes = vec![id];
                groups::select_piece(&mut self.work);
                self.work.selection.handles_on = None;
                return true;
            }
        }
        // On a text or a code, it opens its form.
        if let Some(id) = hit.filter(|id| self.work.doc.vectors.iter().any(|v| v.id() == *id && v.prim().is_words())) {
            self.work.selection.shapes = vec![id];
            return self.edit_selected_shape();
        }
        false
    }
}

/// Text spacing clicks: letters or lines closer, apart with
/// Shift, by a bigger step with Ctrl. One undo step each.
/// `line`: every letter of the line the gap is in (Alt).
fn move_text_gap(work: &mut Work, id: u64, gap: TextGap, apart: bool, coarse: bool, line: bool) {
    let Some(i) = work.doc.vectors.iter().position(|v| v.id() == id) else { return };
    let Some((Prim::Text { at, height, text, mut style }, by)) = work.doc.vectors[i].drawn_as() else { return };
    let changed = match gap {
        TextGap::Letter(index) if line => crate::fonts::adjust_line(&text, height, at, &mut style, index, apart, coarse),
        _ => crate::fonts::adjust_gap(&text, height, at, &mut style, gap, apart, coarse),
    };
    if !changed {
        return;
    }
    work.checkpoint();
    let prim = Prim::Text { at, height, text, style }.placed(by);
    work.doc.vectors[i].paths = prim.paths();
    work.doc.vectors[i].set_prim(prim);
    work.dirty = true;
}

/// How far shapes have turned from how they were: the turn of their first side long enough to tell.
fn turned_by(orig: &[crate::project::Vector], doc: &crate::project::Doc) -> Option<f64> {
    orig.iter().find_map(|old| {
        let now = doc.vectors.iter().find(|v| v.id() == old.id())?;
        let (a, b) = old.paths.first()?.segments().find(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-6)?;
        let i = old.paths[0].segments().position(|s| s == (a, b))?;
        let (c, d) = now.paths.first()?.segments().nth(i)?;
        let turn = (d[1] - c[1]).atan2(d[0] - c[0]) - (b[1] - a[1]).atan2(b[0] - a[0]);
        Some(turn.to_degrees())
    })
}
