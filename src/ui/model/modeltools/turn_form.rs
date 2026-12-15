//! Turn and Spin: the window's choices and the component they make.

use crate::i18n::tr;
use crate::model3d::gridtools::{outline_of, surface_from, turned_grid};
use crate::model3d::relief::{Combine, Component, Profile};
use crate::project::{Job, Vector};
use crate::ui::app::Work;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;

/// The Turn and Spin window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnForm {
    pub turn: bool,
    pub scale_to_height: bool,
    pub height: f64,
}

impl ModelToolsState {
    /// Opens the Turn and Spin form.
    pub(crate) fn open_turn_spin(&mut self, job: &Job) {
        let height = self.turn_height.unwrap_or(job.thickness() / 2.0);
        self.turn = Some(TurnForm { turn: self.turn_mode.unwrap_or(true), scale_to_height: false, height });
    }

    /// Makes a component by turning or spinning the first selected vector.
    pub(crate) fn turn_spin(&mut self, work: &mut Work, form: TurnForm) -> bool {
        let vectors: Vec<&Vector> = work.selection.shapes.iter().filter_map(|id| work.doc.vectors.iter().find(|v| v.id() == *id)).collect();
        let Some(path) = vectors.first().and_then(|v| v.paths.first()).cloned() else {
            work.notices.message = Some(tr("Select a vector to turn or spin.").into());
            return false;
        };
        let j = &work.doc.job;
        let mut grid = match turned_grid(&path, form.turn, j.width(), j.height(), j.points()) {
            Ok(g) => g,
            Err(why) => {
                work.notices.message = Some(why);
                return false;
            }
        };
        let top = grid.max();
        if form.scale_to_height && top > 0.0 && form.height > 0.0 {
            let k = (form.height / top as f64) as f32;
            grid.data.iter_mut().for_each(|h| *h *= k);
        }
        let Some((surface, height)) = surface_from(&grid) else {
            work.notices.message = Some(tr("The vector makes no shape: draw it on the side above the line between its ends.").into());
            return false;
        };
        work.checkpoint();
        work.doc.components.push(Component {
            name: tr("Turned Component").into(),
            paths: outline_of(&grid),
            profile: Profile::Flat,
            height,
            base: 0.0,
            combine: Combine::Merge,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        self.turn_mode = Some(form.turn);
        self.turn_height = Some(form.height);
        work.model_dirty = true;
        work.dirty = true;
        true
    }

    pub(crate) fn turn_spin_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut form) = self.turn else { return };
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        let unit = work.doc.job.unit();
        dialog::tool_window(ctx, tr("Turn and Spin"), "turn-spin", &mut open).show_fitting(ctx, |ui| {
            ui.radio_value(&mut form.turn, true, tr("Turn (rotate) around line from start point to end point"));
            ui.radio_value(&mut form.turn, false, tr("Spin around left end point"));
            ui.checkbox(&mut form.scale_to_height, tr("Scale To Exact Height"));
            ui.add_enabled_ui(form.scale_to_height, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Height:"));
                    crate::ui::number(ui, &mut form.height, 60.0);
                    ui.label(unit);
                });
            });
            ui.horizontal(|ui| {
                apply = crate::ui::main_button(ui, tr("Apply")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if apply {
            self.turn_spin(work, form);
        }
        self.turn = if close || !open { None } else { Some(form) };
    }
}
