//! What the folders of the 2D view and of snapping moved off `App`, under the names the other
//! folders and the tests still call it by. To be removed once they call it where it is.

use super::*;
#[cfg(test)]
use crate::fonts::TextGap;
use crate::geom::P;
use crate::project::Vector;
use crate::ui::drawing::snap::SnapHit;
use egui::{Pos2, Rect};

impl App {
    pub(in crate::ui) fn handle_rects(&self) -> Vec<(Pos2, P)> {
        self.drawing.view2d.handle_rects(self.handle_box())
    }

    pub(in crate::ui) fn rotate_handles(&self) -> Vec<Pos2> {
        self.drawing.view2d.rotate_handles(self.handle_box())
    }

    pub(in crate::ui) fn visible_vectors(&self) -> impl Iterator<Item = &Vector> {
        crate::ui::drawing::canvas::visible_vectors(&self.work.doc)
    }

    pub(in crate::ui) fn pick_edge(&self, at: Pos2) -> Option<u64> {
        self.drawing.view2d.pick_edge(&self.work, at)
    }

    pub(in crate::ui) fn pick(&self, at: Pos2) -> Option<u64> {
        self.drawing.view2d.pick(&self.work, at)
    }

    #[cfg(test)]
    pub(in crate::ui) fn text_gap_under(&self, p: Pos2) -> Option<(u64, TextGap)> {
        self.drawing.view2d.text_gap_under(&self.work, p)
    }

    #[cfg(test)]
    pub(in crate::ui) fn fit_view(&mut self, rect: Rect) {
        self.drawing.view2d.fit_view(&self.work.doc, rect);
    }

    #[cfg(test)]
    pub(in crate::ui) fn zoom_about(&mut self, at: Pos2, factor: f32) {
        self.drawing.view2d.zoom_about(&self.work.doc.job, at, factor);
    }

    pub(in crate::ui) fn fit_selection(&mut self, rect: Rect) {
        self.drawing.view2d.fit_selection(&self.work, rect);
    }

    pub(in crate::ui) fn guide_at(&self, p: Pos2) -> Option<usize> {
        self.drawing.view2d.guide_at(&self.work.doc, &self.layout.shown, p)
    }

    #[cfg(test)]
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
