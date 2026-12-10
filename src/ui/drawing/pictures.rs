//! The pictures on the drawing: choosing one with a click, moving, sizing and turning it by its handles.

use crate::geom::{inside_even_odd, Path, P};
use crate::i18n::tr;
use crate::ui::app::{App, LeftForm, Tool2};
use crate::ui::drawing::bitmap::BitmapRef;
use crate::ui::theme;
use egui::{vec2, Color32, Pos2, Shape, Stroke, Vec2};
use std::sync::Arc;

/// How near a handle a press must be, in points.
const NEAR: f32 = 9.0;

/// How far above a picture its turning handle is, in points.
const TURN_OFF: f32 = 26.0;

/// What part of a picture is held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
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

impl BitmapRef {
    /// Its middle, when it's this tall.
    fn middle(&self, tall: f64) -> P {
        [self.at[0] + self.width / 2.0, self.at[1] + tall / 2.0]
    }

    /// Its corners on the job, from the bottom left one, anticlockwise.
    pub fn corners(&self, tall: f64) -> [P; 4] {
        let (x, y, w) = (self.at[0], self.at[1], self.width);
        [[x, y], [x + w, y], [x + w, y + tall], [x, y + tall]].map(|p| turned(p, self.middle(tall), self.angle))
    }
}

impl App {
    /// How tall a picture on the drawing is.
    pub(crate) fn picture_tall(&self, i: usize) -> Option<f64> {
        let b = self.doc.bitmaps.get(i)?;
        let img = self.pictures.pixels.get(&b.file)?;
        Some(b.width * img.h as f64 / img.w as f64)
    }

    /// The picture chosen, or the one being traced.
    fn picture_chosen(&self) -> Option<usize> {
        let tracing = matches!(self.left, LeftForm::Trace(_)).then_some(self.pictures.active);
        let free = self.selected.is_empty() && matches!(self.left, LeftForm::None) && self.tool == Tool2::Select;
        let i = tracing.or(self.pictures.chosen.filter(|_| free))?;
        self.doc.bitmaps.get(i).is_some_and(|b| b.visible && self.shown.pictures && self.view2d.lens.is_none()).then_some(i)
    }

    /// The chosen picture's handles on the screen.
    fn picture_handles(&self) -> Vec<(Part, Pos2)> {
        let Some(i) = self.picture_chosen() else { return Vec::new() };
        let Some(tall) = self.picture_tall(i) else { return Vec::new() };
        let b = &self.doc.bitmaps[i];
        let corners = b.corners(tall).map(|p| self.to_screen(p));
        let mut out: Vec<(Part, Pos2)> = corners.iter().enumerate().map(|(k, p)| (Part::Corner(k), *p)).collect();
        let (top, low) = (corners[2].lerp(corners[3], 0.5), corners[0].lerp(corners[1], 0.5));
        out.push((Part::Turn, top + (top - low).normalized() * TURN_OFF));
        out.push((Part::Whole, self.to_screen(b.middle(tall))));
        out
    }

    /// The topmost picture under a point of the screen.
    fn picture_at(&self, p: Pos2) -> Option<usize> {
        if !self.shown.pictures || self.view2d.lens.is_some() {
            return None;
        }
        let at = self.to_world(p);
        (0..self.doc.bitmaps.len()).rev().find(|i| {
            let b = &self.doc.bitmaps[*i];
            let outline = self.picture_tall(*i).map(|tall| Path::closed(b.corners(tall).to_vec()));
            b.visible && outline.is_some_and(|o| inside_even_odd([&o], at))
        })
    }

    /// A picture chosen or dragged: whether the pointer is taken up by that.
    pub(crate) fn drag_picture(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) -> bool {
        let handles = self.picture_handles();
        let near = |p: Pos2| handles.iter().find(|(_, at)| (*at - p).length() < NEAR).map(|h| h.0);
        if response.hover_pos().and_then(near).is_some() {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let (Some(p), Some(part), Some(i)) = (press, press.and_then(near), self.picture_chosen()) {
            if let Some(tall) = self.picture_tall(i) {
                let held = Held { part, from: self.to_world(p), was: self.doc.bitmaps[i].clone(), tall };
                self.checkpoint();
                self.pictures.held = Some(held);
            }
        }
        if let (Some(held), Some(i)) = (self.pictures.held.clone(), self.picture_chosen()) {
            if let Some(p) = pointer {
                let (shift, alt) = response.ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
                let now = self.to_world(p);
                self.doc.bitmaps[i] = self.pulled(&held, now, shift, alt);
                self.dirty = true;
                // What was traced from it no longer lies over it.
                if let LeftForm::Trace(f) = &mut self.left {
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
        if matches!(self.left, LeftForm::None) && self.tool == Tool2::Select && response.clicked() {
            let under = pointer.filter(|p| self.pick(*p).is_none()).and_then(|p| self.picture_at(p));
            self.pictures.chosen = under;
            if let Some(i) = under {
                self.selected.clear();
                self.handles_on = None;
                self.pictures.active = i;
                self.status = tr("Drag its middle to move the picture, a corner to size it, the round handle to turn it.").into();
                return true;
            }
        }
        false
    }

    /// The picture held, as dragging it to `now` makes it.
    fn pulled(&mut self, held: &Held, now: P, shift: bool, alt: bool) -> BitmapRef {
        let mut b = held.was.clone();
        let middle = b.middle(held.tall);
        match held.part {
            Part::Whole => {
                let to = self.snapped([middle[0] + now[0] - held.from[0], middle[1] + now[1] - held.from[1]]);
                b.at = [b.at[0] + to[0] - middle[0], b.at[1] + to[1] - middle[1]];
            }
            Part::Corner(k) => {
                let corners = b.corners(held.tall);
                // With Shift it grows from its middle.
                let stays = if shift { middle } else { corners[(k + 2) % 4] };
                let reach = [corners[k][0] - stays[0], corners[k][1] - stays[1]];
                let along = (now[0] - stays[0]) * reach[0] + (now[1] - stays[1]) * reach[1];
                let grown = (along / (reach[0].powi(2) + reach[1].powi(2)).max(crate::geom::NIL)).max(0.01);
                let c = [stays[0] + (middle[0] - stays[0]) * grown, stays[1] + (middle[1] - stays[1]) * grown];
                b.width *= grown;
                b.at = [c[0] - b.width / 2.0, c[1] - held.tall * grown / 2.0];
                self.status = tf!("{} wide", format!("{} {}", crate::cam::toolpath::trim(b.width), self.doc.job.unit()));
            }
            Part::Turn => {
                let by = crate::ui::drawing::canvas::turned_degrees(middle, held.from, now, alt);
                // From -180 to 180, to a tenth.
                let angle = (b.angle + by + 180.0).rem_euclid(360.0) - 180.0;
                b.angle = (angle * 10.0).round() / 10.0;
                self.status = tf!("Turned {:.1} degrees", b.angle);
            }
        }
        b
    }

    /// Takes the chosen picture off the drawing, when there is one.
    pub(crate) fn delete_picture(&mut self) -> bool {
        let Some(i) = self.picture_chosen().filter(|_| matches!(self.left, LeftForm::None)) else { return false };
        self.checkpoint();
        self.doc.bitmaps.remove(i);
        self.pictures.chosen = None;
        self.pictures.active = 0;
        self.dirty = true;
        true
    }

    pub(crate) fn paint_picture_handles(&self, painter: &egui::Painter) {
        let handles = self.picture_handles();
        let find = |part: Part| handles.iter().find(|h| h.0 == part).map(|h| h.1);
        let Some(turn) = find(Part::Turn) else { return };
        let line = Stroke::new(1.5, theme::ACCENT);
        let corners: Vec<Pos2> = (0..4).filter_map(|k| find(Part::Corner(k))).collect();
        if let [.., c, d] = corners[..] {
            painter.line_segment([c.lerp(d, 0.5), turn], line);
        }
        painter.add(Shape::closed_line(corners.clone(), line));
        let held = self.pictures.held.as_ref().map(|h| h.part);
        for (part, at) in handles {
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

/// `p` turned about `c`, anticlockwise.
fn turned(p: P, c: P, degrees: f64) -> P {
    crate::cam::photo::turned(p, c, degrees)
}
