//! Embossing: a component flattened to a small height.

use crate::i18n::tr;
use crate::model3d::gridtools::{emboss_grids, emboss_heights, surface_from, EmbossForm, EMBOSS_SCALE_LEAST, EMBOSS_SCALE_MOST};
use crate::model3d::relief::Profile;
use crate::ui::app::{Model3d, Work};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::theme::MUTED;

impl ModelToolsState {
    /// Emboss Component: the chosen component, flattened to the shape of its slopes.
    pub(crate) fn open_emboss(&mut self, work: &mut Work) {
        if work.selection.component.is_none_or(|i| i >= work.doc.components.len()) {
            work.notices.message = Some(tr("Choose the component to emboss in the Modeling tab.").into());
            return;
        }
        self.emboss = Some(EmbossForm::default());
    }
}

impl Model3d {
    pub(crate) fn emboss_component(&mut self, work: &mut Work, form: EmbossForm) -> bool {
        let Some(i) = work.selection.component.filter(|&i| i < work.doc.components.len()) else { return false };
        let grid = work.doc.model().component_heights(i);
        let (lo, hi) = grid.data.iter().filter(|h| **h != 0.0).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        if lo > hi {
            work.notices.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        }
        let grids = emboss_grids(&grid);
        let out = emboss_heights(&grids, &grid, form, lo.min(0.0) as f64, hi as f64);
        let Some((surface, top)) = surface_from(&out) else {
            work.notices.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        };
        work.checkpoint();
        let c = &mut work.doc.components[i];
        c.surface = Some(surface);
        c.height = top;
        c.profile = Profile::Flat;
        c.shaping = None;
        c.base = 0.0;
        self.model_changed(work);
        true
    }

    pub(crate) fn emboss_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.emboss else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Emboss Component"), "emboss", &mut open).show_fitting(ctx, |ui| {
            ui.set_max_width(320.0);
            // The warning is shown in the form rather than before it.
            ui.label(
                egui::RichText::new(tr("Embossing is meant for imported components or 3D models, and works best with high relief."))
                    .size(12.0)
                    .color(MUTED()),
            );
            let mut scale = form.scale * 100.0;
            ui.horizontal(|ui| {
                ui.label(tr("Scale Height"));
                ui.add(
                    egui::Slider::new(&mut scale, EMBOSS_SCALE_LEAST * 100.0..=EMBOSS_SCALE_MOST * 100.0)
                        .custom_formatter(|v, _| tf!("{}%", format!("{v:.0}"))),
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
                apply = crate::ui::main_button(ui, tr("Apply")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.emboss_component(work, form);
        self.model_tools.emboss = if done || cancel || !open { None } else { Some(form) };
    }
}
