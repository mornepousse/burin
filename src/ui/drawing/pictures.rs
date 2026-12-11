//! The pictures on the drawing: choosing one with a click, moving, sizing and turning it by its handles.

use super::bitmap::PicturesState;
use super::canvas::{Camera2d, PointerNow, View2dState};
use crate::geom::{inside_even_odd, Path, NIL, P};
use crate::i18n::tr;
use crate::project::pictures::BitmapRef;
use crate::project::Doc;
use crate::ui::app::{DrawingBoard, LeftForm, Tool2, Work};
use crate::ui::theme;
use egui::{vec2, Color32, Pos2, Shape, Stroke, Vec2};
use std::sync::Arc;

/// How near a handle a press must be, in points.
const HANDLE_REACH: f32 = 9.0;

/// How far above a picture its turning handle is, in points.
const TURN_HANDLE_RISE: f32 = 26.0;

/// What part of a picture is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    /// The handle in its middle.
    Whole,
    Corner(usize),
    Turn,
}

/// The picture being dragged: which, by what, from where, and as it was.
#[derive(Clone)]
pub struct Held {
    part: Part,
    from: P,
    was: BitmapRef,
    tall: f64,
}

impl PicturesState {
    /// How tall a picture on the drawing is.
    pub(in crate::ui) fn picture_tall(&self, doc: &Doc, i: usize) -> Option<f64> {
        let b = doc.bitmaps.get(i)?;
        let img = self.pixels.get(&b.file)?;
        Some(b.width * img.h as f64 / img.w as f64)
    }

    /// The topmost picture under a point of the screen.
    fn picture_at(&self, doc: &Doc, view2d: &View2dState, p: Pos2) -> Option<usize> {
        if !view2d.pictures_shown || view2d.camera.lens.is_some() {
            return None;
        }
        let at = view2d.camera.to_world(p);
        (0..doc.bitmaps.len()).rev().find(|i| {
            let b = &doc.bitmaps[*i];
            let outline = self.picture_tall(doc, *i).map(|tall| Path::closed(b.corners(tall).to_vec()));
            b.visible && outline.is_some_and(|o| inside_even_odd([&o], at))
        })
    }

    /// Picture `i`'s handles on the screen.
    fn handles(&self, doc: &Doc, camera: &Camera2d, i: usize) -> Vec<(Part, Pos2)> {
        let Some(tall) = self.picture_tall(doc, i) else { return Vec::new() };
        let b = &doc.bitmaps[i];
        let corners = b.corners(tall).map(|p| camera.to_screen(p));
        let mut out: Vec<(Part, Pos2)> = corners.iter().enumerate().map(|(k, p)| (Part::Corner(k), *p)).collect();
        let (top, low) = (corners[2].lerp(corners[3], 0.5), corners[0].lerp(corners[1], 0.5));
        out.push((Part::Turn, top + (top - low).normalized() * TURN_HANDLE_RISE));
        out.push((Part::Whole, camera.to_screen(b.middle(tall))));
        out
    }

    /// Draws a picture's handles.
    pub(super) fn paint_picture_handles(&self, handles: &[(Part, Pos2)], painter: &egui::Painter) {
        let find = |part: Part| handles.iter().find(|h| h.0 == part).map(|h| h.1);
        let Some(turn) = find(Part::Turn) else { return };
        let line = Stroke::new(1.5, theme::ACCENT);
        let corners: Vec<Pos2> = (0..4).filter_map(|k| find(Part::Corner(k))).collect();
        if let [.., c, d] = corners[..] {
            painter.line_segment([c.lerp(d, 0.5), turn], line);
        }
        painter.add(Shape::closed_line(corners.clone(), line));
        let held = self.held.as_ref().map(|h| h.part);
        for &(part, at) in handles {
            let fill = if held == Some(part) { theme::ACCENT } else { Color32::WHITE };
            match part {
                Part::Corner(_) => {
                    painter.rect(egui::Rect::from_center_size(at, Vec2::splat(9.0)), 1.0, fill, line, egui::StrokeKind::Middle);
                }
                Part::Turn => {
                    painter.circle(at, 5.5, fill, line);
                }
                Part::Whole => {
                    painter.circle(at, 8.0, fill, line);
                    for d in [vec2(5.0, 0.0), vec2(0.0, 5.0)] {
                        painter.line_segment(
                            [at - d, at + d],
                            Stroke::new(1.5, if held == Some(part) { Color32::WHITE } else { theme::ACCENT }),
                        );
                    }
                }
            }
        }
    }
}

impl View2dState {
    /// The picture held, as dragging it to `now` makes it.
    fn pulled(&self, work: &mut Work, held: &Held, now: P, shift: bool, alt: bool) -> BitmapRef {
        let mut b = held.was.clone();
        let middle = b.middle(held.tall);
        match held.part {
            Part::Whole => {
                let to = self.snapped(work, [middle[0] + now[0] - held.from[0], middle[1] + now[1] - held.from[1]]);
                b.at = [b.at[0] + to[0] - middle[0], b.at[1] + to[1] - middle[1]];
            }
            Part::Corner(k) => {
                let corners = b.corners(held.tall);
                // With Shift it grows from its middle.
                let stays = if shift { middle } else { corners[(k + 2) % 4] };
                let reach = [corners[k][0] - stays[0], corners[k][1] - stays[1]];
                let along = (now[0] - stays[0]) * reach[0] + (now[1] - stays[1]) * reach[1];
                let grown = (along / (reach[0].powi(2) + reach[1].powi(2)).max(NIL)).max(0.01);
                let c = [stays[0] + (middle[0] - stays[0]) * grown, stays[1] + (middle[1] - stays[1]) * grown];
                b.width *= grown;
                b.at = [c[0] - b.width / 2.0, c[1] - held.tall * grown / 2.0];
                work.notices.status = tf!("{} wide", format!("{} {}", crate::cam::toolpath::trim(b.width), work.doc.job.unit()));
            }
            Part::Turn => {
                let by = crate::geom::turned_degrees(middle, held.from, now, alt);
                // From -180 to 180, to a tenth.
                let angle = (b.angle + by + 180.0).rem_euclid(360.0) - 180.0;
                b.angle = (angle * 10.0).round() / 10.0;
                work.notices.status = tf!("Turned {:.1} degrees", b.angle);
            }
        }
        b
    }
}

impl DrawingBoard {
    /// The picture chosen, or the one being traced.
    fn picture_chosen(&self, work: &Work) -> Option<usize> {
        let tracing = matches!(self.in_hand.form, LeftForm::Trace(_)).then_some(self.pictures.active);
        let free = work.selection.shapes.is_empty() && matches!(self.in_hand.form, LeftForm::None) && self.in_hand.tool == Tool2::Select;
        let i = tracing.or(self.pictures.chosen.filter(|_| free))?;
        work.doc.bitmaps.get(i).is_some_and(|b| b.visible && self.view2d.pictures_shown && self.view2d.camera.lens.is_none()).then_some(i)
    }

    /// The chosen picture's handles on the screen.
    pub(super) fn picture_handles(&self, work: &Work) -> Vec<(Part, Pos2)> {
        self.picture_chosen(work).map_or(Vec::new(), |i| self.pictures.handles(&work.doc, &self.view2d.camera, i))
    }

    /// A picture chosen or dragged: whether the pointer is taken up by that.
    pub(super) fn drag_picture(&mut self, work: &mut Work, now: &PointerNow) -> bool {
        let (response, pointer, press) = (now.response, now.pointer, now.press);
        let handles = self.picture_handles(work);
        let near = |p: Pos2| handles.iter().find(|(_, at)| (*at - p).length() < HANDLE_REACH).map(|h| h.0);
        if now.hover.and_then(near).is_some() {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let (Some(p), Some(part), Some(i)) = (press, press.and_then(near), self.picture_chosen(work)) {
            if let Some(tall) = self.pictures.picture_tall(&work.doc, i) {
                let held = Held { part, from: self.view2d.camera.to_world(p), was: work.doc.bitmaps[i].clone(), tall };
                work.checkpoint();
                self.pictures.held = Some(held);
            }
        }
        if let (Some(held), Some(i)) = (self.pictures.held.clone(), self.picture_chosen(work)) {
            if let Some(p) = pointer {
                let (shift, alt) = response.ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
                let to = self.view2d.camera.to_world(p);
                work.doc.bitmaps[i] = self.view2d.pulled(work, &held, to, shift, alt);
                work.dirty = true;
                // What was traced from it no longer lies over it.
                if let LeftForm::Trace(f) = &mut self.in_hand.form {
                    f.preview = Arc::new(Vec::new());
                }
                self.pictures.trace_preview = Arc::new(Vec::new());
            }
            if !response.dragged() {
                self.pictures.held = None;
            }
            return true;
        }
        self.pictures.held = None;
        if matches!(self.in_hand.form, LeftForm::None) && self.in_hand.tool == Tool2::Select && response.clicked() {
            let under = pointer
                .filter(|p| self.view2d.camera.pick(work, *p).is_none())
                .and_then(|p| self.pictures.picture_at(&work.doc, &self.view2d, p));
            self.pictures.chosen = under;
            if let Some(i) = under {
                work.selection.shapes.clear();
                work.selection.handles_on = None;
                self.pictures.active = i;
                work.notices.status = tr("Drag its middle to move the picture, a corner to size it, the round handle to turn it.").into();
                return true;
            }
        }
        false
    }

    /// Takes the chosen picture off the drawing, when there is one.
    pub(in crate::ui) fn delete_picture(&mut self, work: &mut Work) -> bool {
        let Some(i) = self.picture_chosen(work).filter(|_| matches!(self.in_hand.form, LeftForm::None)) else { return false };
        work.checkpoint();
        work.doc.bitmaps.remove(i);
        self.pictures.chosen = None;
        self.pictures.active = 0;
        work.dirty = true;
        true
    }
}
