//! Measure and inspect: three choices one under the other (between two
//! points, a span and its contour, a section of the model) with every value as a line of text.
//! Burin's own layout: the three as pictured tabs at the top, the main result written large, the
//! others in small tiles, a little picture of what is measured, and the points as X/Y pairs.

use crate::geom::{self, piece_of, Piece, P};
use crate::i18n::tr;
use crate::model3d::gridtools::section_path;
use crate::project::{Doc, Prim};
use crate::ui::app::{DrawingBoard, Model3d, Work};
use crate::ui::model::viewprefs::ShownState;

pub(in crate::ui::drawing) mod paint;
pub(in crate::ui) mod panel;
mod types;

pub(crate) use types::{Inspected, MeasureMode, MeasureState};

impl DrawingBoard {
    /// The measure tool on the drawing: by mode, two points dragged, a shape clicked, or a line
    /// dragged for a section. The pointer's place is kept to show in the panel. Gives the two ends of
    /// a section just placed, whose shape is then to be drawn.
    pub(super) fn handle_measure(
        &mut self,
        work: &mut Work,
        shown: &ShownState,
        response: &egui::Response,
        pointer: Option<egui::Pos2>,
        press: Option<egui::Pos2>,
    ) -> Option<(P, P)> {
        if let Some(p) = response.hover_pos().or(pointer) {
            self.measure.cursor = Some(self.view2d.snapped(work, shown, self.view2d.to_world(p)));
        }
        if self.measure.mode == MeasureMode::Shape {
            if response.clicked() {
                if let Some(p) = pointer {
                    let reach = (8.0 / self.view2d.scale) as f64;
                    self.measure.inspected = edge_near(&work.doc, self.view2d.to_world(p), reach);
                    if self.measure.inspected.is_none() {
                        work.notices.status = tr("Click on the line of a shape.").into();
                    }
                }
            }
            return None;
        }
        let mut section = None;
        // Two clicks: the first places the first point, the line then follows
        // the pointer, the second click places the other end (the person found holding the button
        // down awkward). Pressing, dragging and letting go far enough away also ends it.
        let now = pointer.map(|p| self.view2d.snapped(work, shown, self.view2d.to_world(p)));
        if let (Some((start, _)), Some(now)) = (self.measure.line.filter(|_| self.measure.pending), now) {
            self.measure.line = Some((start, now));
            let d = (now[0] - start[0]).hypot(now[1] - start[1]);
            let angle = (now[1] - start[1]).atan2(now[0] - start[0]).to_degrees();
            work.notices.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, work.doc.job.unit());
        }
        // A click without moving is no drag: it counts as a press where it was.
        let press = press.or_else(|| response.clicked().then_some(pointer).flatten());
        if let Some(p) = press {
            let at = self.view2d.snapped(work, shown, self.view2d.to_world(p));
            match self.measure.line.filter(|_| self.measure.pending) {
                Some((start, _)) => section = self.measure.end(work, start, at),
                None => {
                    self.measure.line = Some((at, at));
                    self.measure.pending = true;
                    self.measure.press = Some(p);
                    work.notices.status = tr("Click the second point. Escape starts again.").into();
                }
            }
        }
        if response.drag_stopped() && self.measure.pending {
            let far = matches!((self.measure.press, pointer), (Some(a), Some(b)) if a.distance(b) > 6.0);
            if let (true, Some((start, _)), Some(now)) = (far, self.measure.line, now) {
                section = self.measure.end(work, start, now);
            }
        }
        section
    }
}

impl MeasureState {
    /// The second point placed: the measure stays shown. In a section, gives its two ends.
    fn end(&mut self, work: &mut Work, start: P, end: P) -> Option<(P, P)> {
        self.line = Some((start, end));
        self.pending = false;
        self.press = None;
        let d = (end[0] - start[0]).hypot(end[1] - start[1]);
        let angle = (end[1] - start[1]).atan2(end[0] - start[0]).to_degrees();
        work.notices.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, work.doc.job.unit());
        (self.mode == MeasureMode::Section).then_some((start, end))
    }
}

impl Model3d {
    /// Draws the model's section between two points as a new shape, chosen.
    pub(super) fn make_section(&mut self, work: &mut Work, a: P, b: P) {
        if work.model_dirty {
            self.refresh_model(work);
        }
        let Some(grid) = work.model.as_ref() else {
            work.notices.status = tr("There is no 3D model to cut through.").into();
            return;
        };
        let Some(path) = section_path(grid, a, b) else { return };
        let high = path.pts.iter().map(|q| geom::dist2_seg(*q, a, b).sqrt()).fold(0.0, f64::max);
        work.checkpoint();
        let id = work.doc.add_vector(vec![path], Prim::Free);
        work.selection.shapes = vec![id];
        work.notices.status = tf!(
            "Drew the model's section: {} long, {} high at most.",
            crate::cam::toolpath::trim((b[0] - a[0]).hypot(b[1] - a[1])),
            crate::cam::toolpath::trim(high)
        );
    }
}

impl MeasureState {
    /// The piece clicked, if its shape is still there.
    pub(in crate::ui) fn inspected_piece(&self, doc: &Doc) -> Option<Piece> {
        let i = self.inspected.as_ref()?;
        let v = doc.vectors.iter().find(|v| v.id == i.vector)?;
        piece_of(v.paths.get(i.path)?, i.edge)
    }
}

/// The edge of the visible shapes nearest `w`, within `reach`: (shape, outline, edge).
fn edge_near(doc: &Doc, w: P, reach: f64) -> Option<Inspected> {
    let mut best: Option<(f64, Inspected)> = None;
    for v in crate::ui::drawing::canvas::visible_vectors(doc) {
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
