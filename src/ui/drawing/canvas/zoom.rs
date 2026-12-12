//! Where the view looks: fitting, zooming and panning. From the sheet to the screen and back is in `camera.rs`.

use super::Camera2d;
use crate::geom;
use crate::project::{Doc, Job};
use crate::ui::app::{DrawingBoard, Tool2, Work};
use crate::ui::drawing::types::Drag;
use egui::{pos2, vec2, Pos2, Rect};

impl Camera2d {
    /// Fits the whole sheet in `rect`, with the same small margin as the pictures.
    pub(crate) fn fit_view(&mut self, doc: &Doc, rect: Rect) {
        // Never from a size of nothing or less (a value being typed): the view would have no scale.
        let sane = |v: f64| if v.is_finite() && v > 0.0 { v as f32 } else { 1.0 };
        let (w, h) = (sane(doc.job.width()), sane(doc.job.height()));
        // For pictures of a whole drawing that runs past its sheet: BURIN_FIT_ALL=1.
        if std::env::var_os("BURIN_FIT_ALL").is_some() {
            if let Some((lo, hi)) = geom::bbox(doc.vectors.iter().flat_map(|v| v.paths.iter())) {
                let (lo, hi) = ([lo[0].min(0.0), lo[1].min(0.0)], [hi[0].max(w as f64), hi[1].max(h as f64)]);
                let (dw, dh) = ((hi[0] - lo[0]) as f32, (hi[1] - lo[1]) as f32);
                self.scale = (rect.width() * 0.953 / dw).min(rect.height() * 0.953 / dh);
                let c = rect.center();
                self.origin = pos2(c.x - (lo[0] as f32 + dw / 2.0) * self.scale, c.y + (lo[1] as f32 + dh / 2.0) * self.scale);
                return;
            }
        }
        // Several sheets: all of them side by side, with room above for their names.
        let count = doc.sheets().count();
        let (left, w, h) = if count > 1 {
            let left = doc.sheets().shift(0);
            let right = (0..count).map(|k| doc.sheets().shift(k) + doc.sheets().job(k).width()).fold(f64::MIN, f64::max);
            let tall = (0..count).map(|k| doc.sheets().job(k).height()).fold(0.0, f64::max);
            (left as f32, sane(right - left), sane(tall) * 1.08)
        } else {
            (0.0, w, h)
        };
        self.scale = (rect.width() * 0.953 / w).min(rect.height() * 0.953 / h);
        if !self.scale.is_finite() || self.scale <= 0.0 {
            self.scale = 1.0;
        }
        let c = rect.center();
        self.origin = pos2(c.x - (left + w / 2.0) * self.scale, c.y + h * self.scale / 2.0);
    }

    /// The furthest out the view zooms: a tenth of the size that fits the whole sheet (or the
    /// old 0.2 pixel per unit, when that is further), so a sheet of two metres or more can still
    /// be seen whole with room around it in a small window.
    // min then max rather than clamp: a NaN gives 0.2 here, where clamp would pass it on.
    #[allow(clippy::manual_clamp)]
    fn least_scale(&self, job: &Job) -> f32 {
        let (w, h) = (job.width().max(1.0) as f32, job.height().max(1.0) as f32);
        let r = if self.rect.is_positive() { self.rect } else { Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)) };
        let fits = (r.width() / w).min(r.height() / h);
        (fits / 10.0).min(0.2).max(1e-4)
    }

    pub(in crate::ui) fn zoom_about(&mut self, job: &Job, at: Pos2, factor: f32) {
        let world = self.to_world(at);
        self.scale = (self.scale * factor).clamp(self.least_scale(job), 100_000.0);
        let now = self.to_screen(world);
        self.origin += at - now;
    }

    pub(crate) fn fit_selection(&mut self, work: &Work, rect: Rect) {
        let Some((lo, hi)) = work.selected_bbox() else {
            self.fit_view(&work.doc, rect);
            return;
        };
        self.fit_box(lo, hi, rect);
    }

    /// Looks at this box of the sheet, from its lowest to its highest corner, with room around it.
    pub(crate) fn fit_box(&mut self, lo: [f64; 2], hi: [f64; 2], rect: Rect) {
        let (w, h) = (((hi[0] - lo[0]) as f32).max(0.01), ((hi[1] - lo[1]) as f32).max(0.01));
        self.scale = (rect.width() * 0.7 / w).min(rect.height() * 0.7 / h);
        let c = rect.center();
        self.origin = pos2(c.x - ((lo[0] + hi[0]) / 2.0) as f32 * self.scale, c.y + ((lo[1] + hi[1]) / 2.0) as f32 * self.scale);
        self.auto_fit = false;
    }

    pub(super) fn zoom_with_wheel(&mut self, job: &Job, hover: Option<Pos2>, scroll: f32) {
        if let Some(p) = hover {
            if scroll != 0.0 && self.lens.is_none() {
                self.zoom_about(job, p, (scroll * 0.002).exp());
                self.auto_fit = false;
            }
        }
    }

    /// The middle or right button (or the Pan tool's left one) drags the view. True when it did.
    pub(super) fn pan_with_drag(&mut self, tool: Tool2, response: &egui::Response) -> bool {
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
            || (tool == Tool2::Pan && response.dragged_by(egui::PointerButton::Primary))
        {
            if self.lens.is_none() {
                self.origin += response.drag_delta();
                self.auto_fit = false;
            }
            return true;
        }
        false
    }
}

impl DrawingBoard {
    pub(super) fn handle_zoom_box(&mut self, job: &Job, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, rect: Rect) {
        if let Some(p) = press {
            self.view2d.drag = Drag::Zoom(p);
        }
        if response.drag_stopped() {
            if let (Drag::Zoom(start), Some(p)) = (&self.view2d.drag, pointer) {
                let bounds = Rect::from_two_pos(*start, p);
                if bounds.width() > 4.0 && bounds.height() > 4.0 {
                    let factor = (rect.width() / bounds.width()).min(rect.height() / bounds.height());
                    let world = self.view2d.camera.to_world(bounds.center());
                    self.view2d.camera.scale = (self.view2d.camera.scale * factor).clamp(self.view2d.camera.least_scale(job), 100_000.0);
                    let now = self.view2d.camera.to_screen(world);
                    self.view2d.camera.origin += rect.center() - now;
                    self.view2d.camera.auto_fit = false;
                }
            }
            self.view2d.drag = Drag::None;
            self.in_hand.tool = Tool2::Select;
        }
    }
}
