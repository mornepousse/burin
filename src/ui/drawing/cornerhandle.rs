//! The round handles inside a rectangle's corners: dragging one rounds all four corners together.

use super::types::Drag;
use crate::geom::P;
use crate::project::{Prim, Units, Vector};
use crate::ui::app::{DrawingBoard, LeftForm, Tool2, Work};
use crate::ui::theme;
use egui::{Color32, Painter, Pos2, Stroke};

/// How far inside its corner a handle is drawn at least, in points, so it keeps clear of the
/// handles for resizing.
const HANDLE_INSET: f32 = 18.0;

/// A rectangle drawn narrower than this, in points, shows no handles: they would lie on top of one another.
const NARROWEST_WITH_HANDLES: f32 = 64.0;

/// Which way is inwards from each corner, in the drawing's units (Y up).
const INWARDS: [[f64; 2]; 4] = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];

impl DrawingBoard {
    /// The rectangle whose corners can be dragged: the one its form has open, or the only shape
    /// chosen once its handles show. One held by rules isn't offered: they speak of its sides.
    fn rounding_rect(&self, work: &Work) -> Option<u64> {
        let id = match &self.left {
            LeftForm::Draw(f) => f.editing?,
            _ if self.tool != Tool2::Select || work.selection.handles_on.as_deref() != Some(work.selection.shapes.as_slice()) => {
                return None
            }
            _ => match work.selection.shapes.as_slice() {
                [only] => *only,
                _ => return None,
            },
        };
        // Still drawn as the rectangle it began as: anything pulled out of shape isn't one any more.
        let is_rect = work.doc.vectors.iter().any(|v| v.id == id && upright_rect(v).is_some());
        let ruled = work.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == id));
        (is_rect && !ruled).then_some(id)
    }

    /// Where the corner handles of the chosen rectangle are drawn, bottom left first and turning
    /// with X towards Y.
    pub(in crate::ui) fn corner_handles(&self, work: &Work) -> Vec<Pos2> {
        let Some(id) = self.rounding_rect(work) else { return Vec::new() };
        let Some(Prim::Rect { c, w, h, corner }) = work.doc.vectors.iter().find(|v| v.id == id).and_then(upright_rect) else {
            return Vec::new();
        };
        let (hw, hh) = (w.abs() / 2.0, h.abs() / 2.0);
        let scale = self.view2d.scale as f64;
        if 2.0 * hw.min(hh) * scale < NARROWEST_WITH_HANDLES as f64 {
            return Vec::new();
        }
        let inset = corner.clamp(HANDLE_INSET as f64 / scale, hw.min(hh));
        INWARDS.iter().map(|[x, y]| self.view2d.to_screen([c[0] - x * (hw - inset), c[1] - y * (hh - inset)])).collect()
    }

    /// Rounds the chosen rectangle's corners by dragging one of their handles: whether the pointer
    /// was taken up by that.
    pub(in crate::ui) fn drag_corners(
        &mut self,
        work: &mut Work,
        response: &egui::Response,
        pointer: Option<Pos2>,
        press: Option<Pos2>,
    ) -> bool {
        let under = |board: &DrawingBoard, work: &Work, at: Pos2| board.corner_handles(work).iter().position(|h| (*h - at).length() < 7.0);
        if response.hover_pos().is_some_and(|p| under(self, work, p).is_some()) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some((p, corner)) = press.and_then(|p| Some((p, under(self, work, p)?))) {
            if let Some(id) = self.rounding_rect(work) {
                if let Some(Prim::Rect { corner: radius, .. }) = work.doc.vectors.iter().find(|v| v.id == id).and_then(upright_rect) {
                    self.view2d.drag = Drag::Corner { id, corner, start: self.view2d.to_world(p), radius, changed: false };
                }
            }
        }
        let Drag::Corner { id, corner, start, radius, changed } = self.view2d.drag else { return false };
        if let Some(p) = pointer {
            let now: P = self.view2d.to_world(p);
            let [x, y] = INWARDS[corner];
            let wanted = radius + ((now[0] - start[0]) * x + (now[1] - start[1]) * y) / 2.0;
            // Neat sizes, as when drawing; Alt lets it go free.
            let step = if work.doc.job.units == Units::Mm { 0.5 } else { 0.03125 };
            let free = response.ctx.input(|i| i.modifiers.alt);
            let wanted = if free { wanted } else { (wanted / step).round() * step };
            if self.round_rectangle(work, id, wanted, !changed) {
                self.view2d.drag = Drag::Corner { id, corner, start, radius, changed: true };
            }
        }
        if response.drag_stopped() {
            self.view2d.drag = Drag::None;
        }
        true
    }

    /// Gives rectangle `id` corners of radius `wanted`, as far as its sides allow: whether that
    /// changed it. `keep` first keeps the drawing for undo.
    fn round_rectangle(&mut self, work: &mut Work, id: u64, wanted: f64, keep: bool) -> bool {
        let Some(i) = work.doc.vectors.iter().position(|v| v.id == id) else { return false };
        let Some(Prim::Rect { c, w, h, corner: before }) = upright_rect(&work.doc.vectors[i]) else { return false };
        let corner = wanted.clamp(0.0, w.abs().min(h.abs()) / 2.0);
        if (corner - before).abs() < crate::geom::SAME {
            return false;
        }
        if keep {
            work.checkpoint();
        }
        let prim = Prim::Rect { c, w, h, corner };
        work.doc.vectors[i].paths = prim.paths();
        work.doc.vectors[i].prim = prim;
        work.dirty = true;
        // Rounded by hand: a sum typed for the corners no longer holds.
        if let Some(sums) = work.doc.shape_formulas.get_mut(&id) {
            sums.values.remove("corner");
        }
        if let LeftForm::Draw(f) = &mut self.left {
            if f.editing == Some(id) {
                f.corner = corner;
                f.formulas.remove("corner");
            }
        }
        let unit = work.doc.job.units.word();
        work.notices.status = tf!("Corners rounded by {:.3} {}", corner, unit);
        true
    }

    pub(in crate::ui) fn paint_corner_handles(&self, work: &Work, painter: &Painter) {
        for at in self.corner_handles(work) {
            painter.circle(at, 4.5, Color32::WHITE, Stroke::new(1.5, theme::ACCENT));
        }
    }
}

/// The rectangle a shape is, standing straight (or on its side), if it is one.
fn upright_rect(v: &Vector) -> Option<Prim> {
    // Asked at every frame, of shapes of any size: most say no at once.
    matches!(v.prim.kind(), Prim::Rect { .. }).then(|| v.drawn_as())?.filter(|(_, by)| by.is_none()).map(|(drawn, _)| drawn)
}
