//! Scaling the model's height.

use crate::i18n::tr;
use crate::model3d::relief::Grid;
use crate::ui::app::App;
use crate::ui::dialog;

impl App {
    /// The highest point of the model now.
    pub(crate) fn model_top(&mut self) -> Option<f64> {
        self.refresh_model();
        self.work.model.as_ref().map(|m| m.max() as f64).filter(|t| *t > 0.0)
    }

    /// Scales every visible component's height so the model's highest point is `wanted`.
    pub(crate) fn scale_model_height(&mut self, wanted: f64) -> bool {
        let Some(top) = self.model_top() else {
            self.work.notices.message = Some(tr("There must be shapes in the model to be able to scale it.").into());
            return false;
        };
        if wanted <= 0.0 {
            return false;
        }
        let k = wanted / top;
        self.work.checkpoint();
        let crate::project::Doc { components, levels, .. } = &mut self.work.doc;
        for c in components.iter_mut().filter(|c| crate::model3d::levels::is_shown(c, levels)) {
            c.height *= k;
            c.base *= k;
            if let Some(limit) = c.shaping.as_mut().and_then(|s| s.limit.as_mut()) {
                *limit *= k;
            }
        }
        self.work.model_dirty = true;
        self.work.dirty = true;
        true
    }

    pub(crate) fn scale_z_window(&mut self, ctx: &egui::Context) {
        let Some(mut wanted) = self.model3d.model_tools.scale_z else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let top = self.work.model.as_ref().map_or(0.0, |m| m.max() as f64);
        let unit = self.work.doc.job.unit();
        dialog::tool_window(ctx, tr("Scale Model Z Height"), "scale-z", &mut open).show(ctx, |ui| {
            ui.label(tf!("The model's highest point is {} {} now.", crate::cam::toolpath::trim(top), unit));
            ui.horizontal(|ui| {
                ui.label(tr("New height:"));
                crate::ui::number(ui, &mut wanted, 60.0);
                ui.label(unit);
            });
            ui.label(
                egui::RichText::new(tr("Every visible component is scaled up or down by the same amount."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
            ui.horizontal(|ui| {
                apply = ui.add_enabled(wanted > 0.0, egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        self.model3d.model_tools.scale_z = if apply || cancel || !open { None } else { Some(wanted) };
        if apply {
            self.scale_model_height(wanted);
        }
    }

    /// The visible model's lowest and highest points, as a grid at the job's resolution.
    pub(super) fn model_range(&self) -> Option<(Grid, f64, f64)> {
        let j = &self.work.doc.job;
        let model = self.work.doc.model().heights(j.points())?;
        let (lo, hi) = model.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        (hi > 0.0).then_some((model, lo as f64, hi as f64))
    }

    pub(crate) fn open_scale_z(&mut self) {
        match self.model_top() {
            Some(top) => self.model3d.model_tools.scale_z = Some(top),
            None => self.work.notices.message = Some(tr("There must be shapes in the model to be able to scale it.").into()),
        }
    }
}
