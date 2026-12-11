//! Where the view looks: from the sheet to the screen and back, fitting, zooming and panning.

use crate::geom::{self, Path, P};
use crate::ui::app::{App, Tool2};
use crate::ui::drawing::types::Drag;
use egui::{pos2, vec2, Pos2, Rect};

impl App {
    pub(crate) fn to_screen(&self, p: P) -> Pos2 {
        if let Some(lens) = &self.drawing.view2d.lens {
            return lens.project(p[0] as f32, p[1] as f32, 0.0);
        }
        pos2(
            self.drawing.view2d.origin.x + p[0] as f32 * self.drawing.view2d.scale,
            self.drawing.view2d.origin.y - p[1] as f32 * self.drawing.view2d.scale,
        )
    }

    /// A path's points on the screen, less those that fall on the same spot as the one before.
    pub(super) fn on_screen(&self, path: &Path) -> Vec<Pos2> {
        let mut out: Vec<Pos2> = Vec::with_capacity(path.pts.len());
        let last = path.pts.len().saturating_sub(1);
        for (k, q) in path.pts.iter().enumerate() {
            let at = self.to_screen(*q);
            if k == last || out.last().is_none_or(|o| (o.x - at.x).abs() > 0.4 || (o.y - at.y).abs() > 0.4) {
                out.push(at);
            }
        }
        out
    }

    pub(in crate::ui::drawing) fn to_world(&self, p: Pos2) -> P {
        if let Some(lens) = &self.drawing.view2d.lens {
            return lens.unproject(p);
        }
        [
            ((p.x - self.drawing.view2d.origin.x) / self.drawing.view2d.scale) as f64,
            ((self.drawing.view2d.origin.y - p.y) / self.drawing.view2d.scale) as f64,
        ]
    }

    /// Fits the whole sheet in `rect`, with the same small margin as the pictures.
    pub(crate) fn fit_view(&mut self, rect: Rect) {
        // Never from a size of nothing or less (a value being typed): the view would have no scale.
        let sane = |v: f64| if v.is_finite() && v > 0.0 { v as f32 } else { 1.0 };
        let (w, h) = (sane(self.work.doc.job.width), sane(self.work.doc.job.height));
        // For pictures of a whole drawing that runs past its sheet: BURIN_FIT_ALL=1.
        if std::env::var_os("BURIN_FIT_ALL").is_some() {
            if let Some((lo, hi)) = geom::bbox(self.work.doc.vectors.iter().flat_map(|v| v.paths.iter())) {
                let (lo, hi) = ([lo[0].min(0.0), lo[1].min(0.0)], [hi[0].max(w as f64), hi[1].max(h as f64)]);
                let (dw, dh) = ((hi[0] - lo[0]) as f32, (hi[1] - lo[1]) as f32);
                self.drawing.view2d.scale = (rect.width() * 0.953 / dw).min(rect.height() * 0.953 / dh);
                let c = rect.center();
                self.drawing.view2d.origin = pos2(
                    c.x - (lo[0] as f32 + dw / 2.0) * self.drawing.view2d.scale,
                    c.y + (lo[1] as f32 + dh / 2.0) * self.drawing.view2d.scale,
                );
                return;
            }
        }
        // Several sheets: all of them side by side, with room above for their names.
        let count = self.work.doc.sheets().count();
        let (left, w, h) = if count > 1 {
            let left = self.work.doc.sheets().shift(0);
            let right = (0..count).map(|k| self.work.doc.sheets().shift(k) + self.work.doc.sheets().job(k).width).fold(f64::MIN, f64::max);
            let tall = (0..count).map(|k| self.work.doc.sheets().job(k).height).fold(0.0, f64::max);
            (left as f32, sane(right - left), sane(tall) * 1.08)
        } else {
            (0.0, w, h)
        };
        self.drawing.view2d.scale = (rect.width() * 0.953 / w).min(rect.height() * 0.953 / h);
        if !self.drawing.view2d.scale.is_finite() || self.drawing.view2d.scale <= 0.0 {
            self.drawing.view2d.scale = 1.0;
        }
        let c = rect.center();
        self.drawing.view2d.origin = pos2(c.x - (left + w / 2.0) * self.drawing.view2d.scale, c.y + h * self.drawing.view2d.scale / 2.0);
    }

    /// The furthest out the view zooms: a tenth of the size that fits the whole sheet (or the
    /// old 0.2 pixel per unit, when that is further), so a sheet of two metres or more can still
    /// be seen whole with room around it in a small window.
    // min then max rather than clamp: a NaN gives 0.2 here, where clamp would pass it on.
    #[allow(clippy::manual_clamp)]
    fn least_scale(&self) -> f32 {
        let (w, h) = (self.work.doc.job.width.max(1.0) as f32, self.work.doc.job.height.max(1.0) as f32);
        let r = if self.drawing.view2d.rect.is_positive() {
            self.drawing.view2d.rect
        } else {
            Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))
        };
        let fits = (r.width() / w).min(r.height() / h);
        (fits / 10.0).min(0.2).max(1e-4)
    }

    pub(super) fn zoom_about(&mut self, at: Pos2, factor: f32) {
        let world = self.to_world(at);
        self.drawing.view2d.scale = (self.drawing.view2d.scale * factor).clamp(self.least_scale(), 100_000.0);
        let now = self.to_screen(world);
        self.drawing.view2d.origin += at - now;
    }

    pub(crate) fn fit_selection(&mut self, rect: Rect) {
        let Some((lo, hi)) = self.work.selected_bbox() else {
            self.fit_view(rect);
            return;
        };
        let (w, h) = (((hi[0] - lo[0]) as f32).max(0.01), ((hi[1] - lo[1]) as f32).max(0.01));
        self.drawing.view2d.scale = (rect.width() * 0.7 / w).min(rect.height() * 0.7 / h);
        let c = rect.center();
        self.drawing.view2d.origin = pos2(
            c.x - ((lo[0] + hi[0]) / 2.0) as f32 * self.drawing.view2d.scale,
            c.y + ((lo[1] + hi[1]) / 2.0) as f32 * self.drawing.view2d.scale,
        );
        self.drawing.view2d.auto_fit = false;
    }

    pub(super) fn zoom_with_wheel(&mut self, hover: Option<Pos2>, scroll: f32) {
        if let Some(p) = hover {
            if scroll != 0.0 && self.drawing.view2d.lens.is_none() {
                self.zoom_about(p, (scroll * 0.002).exp());
                self.drawing.view2d.auto_fit = false;
            }
        }
    }

    /// The middle or right button (or the Pan tool's left one) drags the view. True when it did.
    pub(super) fn pan_with_drag(&mut self, response: &egui::Response) -> bool {
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
            || (self.drawing.tool == Tool2::Pan && response.dragged_by(egui::PointerButton::Primary))
        {
            if self.drawing.view2d.lens.is_none() {
                self.drawing.view2d.origin += response.drag_delta();
                self.drawing.view2d.auto_fit = false;
            }
            return true;
        }
        false
    }

    pub(super) fn handle_zoom_box(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, rect: Rect) {
        if let Some(p) = press {
            self.drawing.view2d.drag = Drag::Zoom(p);
        }
        if response.drag_stopped() {
            if let (Drag::Zoom(start), Some(p)) = (&self.drawing.view2d.drag, pointer) {
                let bounds = Rect::from_two_pos(*start, p);
                if bounds.width() > 4.0 && bounds.height() > 4.0 {
                    let factor = (rect.width() / bounds.width()).min(rect.height() / bounds.height());
                    let world = self.to_world(bounds.center());
                    self.drawing.view2d.scale = (self.drawing.view2d.scale * factor).clamp(self.least_scale(), 100_000.0);
                    let now = self.to_screen(world);
                    self.drawing.view2d.origin += rect.center() - now;
                    self.drawing.view2d.auto_fit = false;
                }
            }
            self.drawing.view2d.drag = Drag::None;
            self.drawing.tool = Tool2::Select;
        }
    }
}
