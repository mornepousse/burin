//! Turn and Spin: the window's choices and the component they make.

use crate::i18n::tr;
use crate::model3d::gridtools::{outline_of, surface_from, turned_grid};
use crate::model3d::relief::{Combine, Component, Profile};
use crate::ui::app::App;
use crate::ui::dialog;

/// The Turn and Spin window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnForm {
    pub turn: bool,
    pub scale_to_height: bool,
    pub height: f64,
}

impl App {
    /// Opens the Turn and Spin form.
    pub(crate) fn open_turn_spin(&mut self) {
        let height = self.model3d.model_tools.turn_height.unwrap_or(self.work.doc.job.thickness / 2.0);
        self.model3d.model_tools.turn =
            Some(TurnForm { turn: self.model3d.model_tools.turn_mode.unwrap_or(true), scale_to_height: false, height });
    }

    /// Makes a component by turning or spinning the first selected vector.
    pub(crate) fn turn_spin(&mut self, form: TurnForm) -> bool {
        let vectors: Vec<&crate::project::Vector> =
            self.work.selection.shapes.iter().filter_map(|id| self.work.doc.vectors.iter().find(|v| v.id == *id)).collect();
        let Some(path) = vectors.first().and_then(|v| v.paths.first()).cloned() else {
            self.work.notices.message = Some(tr("Select a vector to turn or spin.").into());
            return false;
        };
        let j = &self.work.doc.job;
        let mut grid = match turned_grid(&path, form.turn, j.width, j.height, j.points()) {
            Ok(g) => g,
            Err(why) => {
                self.work.notices.message = Some(why);
                return false;
            }
        };
        let top = grid.max();
        if form.scale_to_height && top > 0.0 && form.height > 0.0 {
            let k = (form.height / top as f64) as f32;
            grid.data.iter_mut().for_each(|h| *h *= k);
        }
        let Some((surface, height)) = surface_from(&grid) else {
            self.work.notices.message = Some(tr("The vector makes no shape: draw it on the side above the line between its ends.").into());
            return false;
        };
        self.work.checkpoint();
        self.work.doc.components.push(Component {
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
        self.work.selection.component = Some(self.work.doc.components.len() - 1);
        self.model3d.model_tools.turn_mode = Some(form.turn);
        self.model3d.model_tools.turn_height = Some(form.height);
        self.work.model_dirty = true;
        self.work.dirty = true;
        true
    }

    pub(crate) fn turn_spin_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model3d.model_tools.turn else { return };
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        let unit = self.work.doc.job.unit();
        dialog::tool_window(ctx, tr("Turn and Spin"), "turn-spin", &mut open).show(ctx, |ui| {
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
                apply = ui.button(tr("Apply")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if apply {
            self.turn_spin(form);
        }
        self.model3d.model_tools.turn = if close || !open { None } else { Some(form) };
    }
}
