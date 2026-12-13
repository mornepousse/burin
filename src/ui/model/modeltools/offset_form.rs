//! An offset model: the window's choice and the component it makes.

use super::{OFFSET_DISTANCE_INCH, OFFSET_MOST_CELLS};
use crate::i18n::tr;
use crate::model3d::gridtools::{offset_grid, outline_of, surface_from};
use crate::model3d::relief::{Combine, Component, Profile};
use crate::ui::app::{Model3d, Work};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::theme::MUTED;

/// The Offset Model form's first distance on a job in millimetres, in millimetres.
const OFFSET_DISTANCE_MM: f64 = 2.5;
/// The longest offset, as a share of the model's smaller side.
const OFFSET_MOST_SHARE: f64 = 0.1;

/// The Offset Model window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OffsetForm {
    pub distance: f64,
}

impl Model3d {
    /// Opens the Offset Model form, or says why it can't.
    pub(crate) fn open_offset_model(&mut self, work: &mut Work) {
        let flat = self.top(work).is_none();
        if flat {
            work.notices.message =
                Some(tr("There are no components visible. There must be one or more components visible to be able to offset.").into());
            return;
        }
        let distance = if work.doc.job.units == crate::project::Units::Mm { OFFSET_DISTANCE_MM } else { OFFSET_DISTANCE_INCH };
        self.model_tools.offset = Some(OffsetForm { distance: self.model_tools.last_offset.unwrap_or(distance) });
    }
}

impl ModelToolsState {
    /// Adds a component that is the visible model offset by `d`.
    pub(crate) fn offset_model(&mut self, work: &mut Work, d: f64) -> bool {
        let j = &work.doc.job;
        let (w, h) = (j.width(), j.height());
        let most = w.min(h) * OFFSET_MOST_SHARE;
        if d.abs() > most {
            work.notices.message = Some(tf!("The largest offset is 10% of the model's size ({}).", crate::cam::toolpath::trim(most)));
            return false;
        }
        if d == 0.0 {
            return false;
        }
        let fine = (w * h / (d.abs() / OFFSET_MOST_CELLS).powi(2)) as usize;
        let points = j.points().min(fine).max(10_000);
        let Some(model) = work.doc.model().heights(points).filter(|g| g.data.iter().any(|v| *v > 0.0)) else {
            work.notices.message =
                Some(tr("There are no components visible. There must be one or more components visible to be able to offset.").into());
            return false;
        };
        let moved = offset_grid(&model, d);
        let Some((surface, top)) = surface_from(&moved) else {
            work.notices.message = Some(tr("Nothing of the model is left at this offset.").into());
            return false;
        };
        work.checkpoint();
        let combine = if d > 0.0 { Combine::Merge } else { Combine::Low };
        let name = tf!("Model With {} Offset", format!("{d:.3}"));
        work.doc.components.push(Component {
            name,
            paths: outline_of(&moved),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        self.last_offset = Some(d);
        work.model_dirty = true;
        work.dirty = true;
        true
    }

    pub(crate) fn offset_model_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut form) = self.offset else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let unit = work.doc.job.unit();
        dialog::tool_window(ctx, tr("Offset Model"), "offset-model", &mut open).show_fitting(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(tr("Give the offset distance, then OK makes a new component: the visible model with that offset added. Below 0 it goes inward.")).size(12.0).color(MUTED()));
            ui.horizontal(|ui| {
                ui.label(tr("Offset Distance"));
                crate::ui::number(ui, &mut form.distance, 60.0);
                ui.label(unit);
            });
            let mut clip = true;
            ui.add_enabled(false, egui::Checkbox::new(&mut clip, tr("Clip Z values to Zero Plane"))).on_disabled_hover_text(tr("Burin's offset keeps only what is above zero, so it is always clipped there."));
            ui.horizontal(|ui| {
                apply = ui.add_enabled(form.distance != 0.0, egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.offset_model(work, form.distance);
        self.offset = if done || cancel || !open { None } else { Some(form) };
    }
}
