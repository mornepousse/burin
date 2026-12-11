//! What the folder of snapping moved off `App`, under the names the other
//! folders and the tests still call it by. To be removed once they call it where it is.

use super::*;
use crate::geom::P;
use crate::ui::drawing::snap::SnapHit;
use egui::{Pos2, Rect};

impl App {
    pub(in crate::ui) fn guide_at(&self, p: Pos2) -> Option<usize> {
        self.drawing.view2d.guide_at(&self.work.doc, &self.layout.shown, p)
    }

    pub(in crate::ui) fn drag_guide(&mut self, index: usize, p: Option<Pos2>, down: bool, view: Rect) {
        self.drawing.view2d.drag_guide(&mut self.work, &self.layout.shown, index, p, down, view);
    }

    pub(in crate::ui) fn smart_snap(&self, w: P) -> Option<SnapHit> {
        self.drawing.view2d.smart_snap(&self.work, &self.layout.shown, w)
    }

    pub(in crate::ui) fn snapped(&self, w: P) -> P {
        self.drawing.view2d.snapped(&self.work, &self.layout.shown, w)
    }

    pub(in crate::ui) fn line_point(&self, w: P, last: Option<P>) -> (P, Option<f64>) {
        self.drawing.view2d.line_point(&self.work, &self.layout.shown, w, last)
    }
}
