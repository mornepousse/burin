//! Smoothing a component: the window's choices and what it does.

use super::replace_heights;
use crate::i18n::tr;
use crate::model3d::gridtools::smoothed;
use crate::ui::app::Work;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;

/// How much a smoothed component takes from its softened self, at first: it
/// starts at 0.5 and shows as a percentage.
const SMOOTH_BLEND: f64 = 0.5;

/// The Smooth window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmoothForm {
    pub blend: f64,
    /// Leaves places with nothing as they are, rather than letting the edges spread into them.
    pub keep_empty: bool,
}

impl Default for SmoothForm {
    fn default() -> Self {
        SmoothForm { blend: SMOOTH_BLEND, keep_empty: true }
    }
}

impl ModelToolsState {
    pub(crate) fn smooth_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut form) = self.smooth else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Smooth Components"), "smooth", &mut open).show_fitting(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Smoothing:"));
                let mut percent = form.blend * 100.0;
                if crate::ui::number(ui, &mut percent, 50.0) {
                    form.blend = (percent / 100.0).clamp(0.0, 1.0);
                }
                ui.label("%");
            });
            ui.checkbox(&mut form.keep_empty, tr("Keep empty places empty"));
            ui.horizontal(|ui| {
                apply = crate::ui::main_button(ui, tr("OK")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        self.smooth = if apply || cancel || !open { None } else { Some(form) };
        if apply {
            smooth_component(work, form);
        }
    }
}

/// Smooths the selected component (refused with no component visible
/// or none selected).
pub(crate) fn smooth_component(work: &mut Work, form: SmoothForm) -> bool {
    if !work.doc.components.iter().any(|c| work.doc.model().has(c)) {
        work.notices.message = Some(tr("There must be one or more components visible to be able to smooth them.").into());
        return false;
    }
    let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len()) else {
        work.notices.message = Some(tr("To smooth a component, select it first.").into());
        return false;
    };
    let grid = smoothed(&work.doc.model().component_heights(i), form.blend, form.keep_empty);
    work.checkpoint();
    replace_heights(work, i, &grid);
    true
}
