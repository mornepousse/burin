//! Measure and inspect: three choices one under the other (between two
//! points, a span and its contour, a section of the model) with every value as a line of text.
//! Burin's own layout: the three as pictured tabs at the top, the main result written large, the
//! others in small tiles, a little picture of what is measured, and the points as X/Y pairs.

use crate::geom::{self, piece_of, Piece, P};
use crate::i18n::tr;
use crate::model3d::gridtools::section_path;
use crate::project::Prim;
use crate::ui::app::App;

mod paint;
mod panel;
mod types;

pub(crate) use types::{Inspected, MeasureMode, MeasureState};

impl App {
    /// The measure tool on the drawing: by mode, two points dragged, a shape clicked, or a line
    /// dragged for a section. The pointer's place is kept to show in the panel.
    pub(super) fn handle_measure(&mut self, response: &egui::Response, pointer: Option<egui::Pos2>, press: Option<egui::Pos2>) {
        if let Some(p) = response.hover_pos().or(pointer) {
            self.drawing.measure.cursor = Some(self.snapped(self.drawing.view2d.to_world(p)));
        }
        if self.drawing.measure.mode == MeasureMode::Shape {
            if response.clicked() {
                if let Some(p) = pointer {
                    let reach = (8.0 / self.drawing.view2d.scale) as f64;
                    self.drawing.measure.inspected = edge_near(self, self.drawing.view2d.to_world(p), reach);
                    if self.drawing.measure.inspected.is_none() {
                        self.work.notices.status = tr("Click on the line of a shape.").into();
                    }
                }
            }
            return;
        }
        // Two clicks: the first places the first point, the line then follows
        // the pointer, the second click places the other end (the person found holding the button
        // down awkward). Pressing, dragging and letting go far enough away also ends it.
        let now = pointer.map(|p| self.snapped(self.drawing.view2d.to_world(p)));
        if let (Some((start, _)), Some(now)) = (self.drawing.measure.line.filter(|_| self.drawing.measure.pending), now) {
            self.drawing.measure.line = Some((start, now));
            let d = (now[0] - start[0]).hypot(now[1] - start[1]);
            let angle = (now[1] - start[1]).atan2(now[0] - start[0]).to_degrees();
            self.work.notices.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, self.work.doc.job.unit());
        }
        // A click without moving is no drag: it counts as a press where it was.
        let press = press.or_else(|| response.clicked().then_some(pointer).flatten());
        if let Some(p) = press {
            let at = self.snapped(self.drawing.view2d.to_world(p));
            match self.drawing.measure.line.filter(|_| self.drawing.measure.pending) {
                Some((start, _)) => self.end_measure(start, at),
                None => {
                    self.drawing.measure.line = Some((at, at));
                    self.drawing.measure.pending = true;
                    self.drawing.measure.press = Some(p);
                    self.work.notices.status = tr("Click the second point. Escape starts again.").into();
                }
            }
        }
        if response.drag_stopped() && self.drawing.measure.pending {
            let far = matches!((self.drawing.measure.press, pointer), (Some(a), Some(b)) if a.distance(b) > 6.0);
            if let (true, Some((start, _)), Some(now)) = (far, self.drawing.measure.line, now) {
                self.end_measure(start, now);
            }
        }
    }

    /// The second point placed: the measure stays shown, and in a section the shape is drawn.
    fn end_measure(&mut self, start: P, end: P) {
        self.drawing.measure.line = Some((start, end));
        self.drawing.measure.pending = false;
        self.drawing.measure.press = None;
        let d = (end[0] - start[0]).hypot(end[1] - start[1]);
        let angle = (end[1] - start[1]).atan2(end[0] - start[0]).to_degrees();
        self.work.notices.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, self.work.doc.job.unit());
        if self.drawing.measure.mode == MeasureMode::Section {
            self.make_section(start, end);
        }
    }

    /// Draws the model's section between two points as a new shape, chosen.
    fn make_section(&mut self, a: P, b: P) {
        if self.work.model_dirty {
            self.model3d.refresh_model(&mut self.work);
        }
        let Some(grid) = self.work.model.as_ref() else {
            self.work.notices.status = tr("There is no 3D model to cut through.").into();
            return;
        };
        let Some(path) = section_path(grid, a, b) else { return };
        let high = path.pts.iter().map(|q| geom::dist2_seg(*q, a, b).sqrt()).fold(0.0, f64::max);
        self.work.checkpoint();
        let id = self.work.doc.add_vector(vec![path], Prim::Free);
        self.work.selection.shapes = vec![id];
        self.work.notices.status = tf!(
            "Drew the model's section: {} long, {} high at most.",
            crate::cam::toolpath::trim((b[0] - a[0]).hypot(b[1] - a[1])),
            crate::cam::toolpath::trim(high)
        );
    }

    /// The piece clicked, if its shape is still there.
    pub(crate) fn inspected_piece(&self) -> Option<Piece> {
        let i = self.drawing.measure.inspected.as_ref()?;
        let v = self.work.doc.vectors.iter().find(|v| v.id == i.vector)?;
        piece_of(v.paths.get(i.path)?, i.edge)
    }
}

/// The edge of the visible shapes nearest `w`, within `reach`: (shape, outline, edge).
fn edge_near(app: &App, w: P, reach: f64) -> Option<Inspected> {
    let mut best: Option<(f64, Inspected)> = None;
    for v in app.visible_vectors() {
        for (pi, p) in v.paths.iter().enumerate() {
            let n = p.pts.len();
            let edges = if p.closed { n } else { n.saturating_sub(1) };
            for k in 0..edges {
                let d = geom::dist2_seg(w, p.pts[k], p.pts[(k + 1) % n]);
                if d <= reach * reach && best.as_ref().is_none_or(|(old, _)| d < *old) {
                    best = Some((d, Inspected { vector: v.id, path: pi, edge: k }));
                }
            }
        }
    }
    best.map(|(_, i)| i)
}
