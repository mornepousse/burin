//! Embossing: a component flattened to a small height.

use crate::i18n::tr;
use crate::model3d::gridtools::{emboss_grids, emboss_heights, surface_from, EmbossForm, EMBOSS_SCALE_LEAST, EMBOSS_SCALE_MOST};
use crate::model3d::relief::Profile;
use crate::ui::app::App;
use crate::ui::dialog;

impl App {
    /// Emboss Component: the chosen component, flattened to the shape of its slopes.
    pub(crate) fn open_emboss(&mut self) {
        if self.work.selection.component.is_none_or(|i| i >= self.work.doc.components.len()) {
            self.work.notices.message = Some(tr("Choose the component to emboss in the Modeling tab.").into());
            return;
        }
        self.model3d.model_tools.emboss = Some(EmbossForm::default());
    }

    pub(crate) fn emboss_component(&mut self, form: EmbossForm) -> bool {
        let Some(i) = self.work.selection.component.filter(|&i| i < self.work.doc.components.len()) else { return false };
        let grid = self.component_grid(i);
        let (lo, hi) = grid.data.iter().filter(|h| **h != 0.0).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        if lo > hi {
            self.work.notices.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        }
        let grids = emboss_grids(&grid);
        let out = emboss_heights(&grids, &grid, form, lo.min(0.0) as f64, hi as f64);
        let Some((surface, top)) = surface_from(&out) else {
            self.work.notices.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        };
        self.work.checkpoint();
        let c = &mut self.work.doc.components[i];
        c.surface = Some(surface);
        c.height = top;
        c.profile = Profile::Flat;
        c.shaping = None;
        c.base = 0.0;
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
        true
    }

    pub(crate) fn emboss_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model3d.model_tools.emboss else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Emboss Component"), "emboss", &mut open).show(ctx, |ui| {
            ui.set_max_width(320.0);
            // The warning is shown in the form rather than before it.
            ui.label(
                egui::RichText::new(tr("Embossing is meant for imported components or 3D models, and works best with high relief."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
            let mut scale = form.scale * 100.0;
            ui.horizontal(|ui| {
                ui.label(tr("Scale Height"));
                ui.add(
                    egui::Slider::new(&mut scale, EMBOSS_SCALE_LEAST * 100.0..=EMBOSS_SCALE_MOST * 100.0).suffix(" %").fixed_decimals(0),
                );
            });
            form.scale = scale / 100.0;
            let mut smooth = form.smoothness * 100.0;
            ui.horizontal(|ui| {
                ui.label(tr("Detail Smoothness"));
                ui.add(egui::Slider::new(&mut smooth, 0.0..=100.0).fixed_decimals(0));
            });
            form.smoothness = smooth / 100.0;
            ui.horizontal(|ui| {
                apply = ui.button(tr("Apply")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.emboss_component(form);
        self.model3d.model_tools.emboss = if done || cancel || !open { None } else { Some(form) };
    }
}
