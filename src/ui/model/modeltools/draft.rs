//! Adding a draft to the model: sides that lean by an angle.

use super::{DRAFT_ANGLE, OFFSET_MOST_CELLS};
use crate::i18n::tr;
use crate::model3d::gridtools::{draft_grid, outline_of, surface_from, DRAFT_MOST, DRAFT_REACH};
use crate::model3d::relief::{Combine, Component, Profile};
use crate::ui::app::{Model3d, Work};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::theme::MUTED;

/// The largest draft angle the slider offers, in degrees.
const DRAFT_SLIDER_MOST: f64 = 45.0;

impl Model3d {
    /// Opens the Add Draft form, or says why it can't.
    pub(crate) fn open_draft_model(&mut self, work: &mut Work) {
        if self.top(work).is_none() {
            work.notices.message =
                Some(tr("There are no components. There must be one or more components visible to be able to add draft.").into());
            return;
        }
        self.model_tools.draft = Some(self.model_tools.last_draft.unwrap_or(DRAFT_ANGLE));
    }
}

impl ModelToolsState {
    /// Adds a component that is the visible model with draft.
    pub(crate) fn draft_model(&mut self, work: &mut Work, angle: f64) -> bool {
        let j = &work.doc.job;
        let Some(model) = work.doc.model().heights(j.points()).filter(|g| g.data.iter().any(|v| *v > 0.0)) else {
            work.notices.message =
                Some(tr("There are no components. There must be one or more components visible to be able to add draft.").into());
            return false;
        };
        let (lo, hi) = model.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        // A grid on which the cone spans at most 32 cells, so a steep model doesn't take minutes.
        let reach = angle.clamp(0.0, DRAFT_MOST).to_radians().tan() * (hi - lo) as f64 * DRAFT_REACH;
        let points = if reach > 0.0 {
            j.points().min((j.width() * j.height() / (reach / OFFSET_MOST_CELLS).powi(2)) as usize).max(10_000)
        } else {
            j.points()
        };
        let model = if points < j.points() { work.doc.model().heights(points).unwrap_or(model) } else { model };
        let drafted = draft_grid(&model, angle);
        let Some((surface, top)) = surface_from(&drafted) else { return false };
        work.checkpoint();
        let name = tf!("Model With {}° Draft", format!("{angle:.1}"));
        work.doc.components.push(Component {
            name,
            paths: outline_of(&drafted),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Merge,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        self.last_draft = Some(angle);
        work.model_dirty = true;
        work.dirty = true;
        true
    }

    pub(crate) fn draft_model_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut angle) = self.draft else { return };
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        dialog::tool_window(ctx, tr("Add Draft to Model"), "draft-model", &mut open).show_fitting(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(
                egui::RichText::new(tr(
                    "Adjust the angle and press Apply to create a new component: the visible model with the draft angle added.",
                ))
                .size(12.0)
                .color(MUTED()),
            );
            ui.horizontal(|ui| {
                ui.label(tr("Draft Angle"));
                ui.add(egui::Slider::new(&mut angle, 0.0..=DRAFT_SLIDER_MOST).step_by(1.0).suffix("°"));
            });
            ui.horizontal(|ui| {
                apply = ui.add_enabled(angle > 0.0, egui::Button::new(tr("Apply"))).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if apply {
            self.draft_model(work, angle);
        }
        self.draft = if close || !open { None } else { Some(angle) };
    }
}
