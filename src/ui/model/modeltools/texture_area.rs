//! A texture laid over an area of the model.

use crate::geom::Path;
use crate::i18n::tr;
use crate::model3d::gridtools::{surface_from, texture_grid, TextureForm, TEXTURE_MOST, TEXTURE_SPACING_LEAST};
use crate::model3d::relief::{self, Component, Profile};
use crate::ui::app::{Model3d, Work};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::theme::MUTED;

impl ModelToolsState {
    /// Create Texture Area: needs one component, the tile; closed shapes chosen as well bound it,
    /// or else it fills the job.
    pub(crate) fn open_texture_area(&mut self, work: &mut Work) {
        if work.selection.component.is_none_or(|i| i >= work.doc.components.len()) {
            work.notices.message =
                Some(tr("Choose the component to repeat in the Modeling tab, and closed shapes to bound it if you like.").into());
            return;
        }
        self.texture = Some(self.last_texture.unwrap_or_default());
    }
}

impl Model3d {
    /// Makes the textured area: a new component of the tile repeated, inside the chosen closed
    /// shapes or over the whole job. The tile is hidden then.
    pub(crate) fn texture_area(&mut self, work: &mut Work, form: TextureForm) -> bool {
        let Some(i) = work.selection.component.filter(|&i| i < work.doc.components.len()) else { return false };
        let j = work.doc.job.clone();
        let tile = work.doc.model().component_heights(i);
        let bounds: Vec<Path> = work.chosen_vectors().flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned()).collect();
        let (bounds, lo) = match crate::geom::bbox(&bounds) {
            Some((lo, _)) if !bounds.is_empty() => (bounds, lo),
            _ => (vec![Path::closed(vec![[0.0, 0.0], [j.width(), 0.0], [j.width(), j.height()], [0.0, j.height()]])], [0.0, 0.0]),
        };
        let mask = relief::raster_mask(&bounds, tile.nx, tile.ny, tile.cell);
        let Some(grid) = texture_grid(&tile, form, lo, &mask) else {
            work.notices.message = Some(tr("The chosen component has nothing in it to repeat.").into());
            return false;
        };
        let Some((surface, top)) = surface_from(&grid) else {
            work.notices.message = Some(tr("After fitting the texture inside its boundary, no areas remained to texture.").into());
            return false;
        };
        work.checkpoint();
        let combine = work.doc.components[i].combine;
        work.doc.components[i].visible = false;
        let n = work.doc.components.iter().filter(|c| c.name.starts_with(tr("Texture Area"))).count() + 1;
        let name = tf!("Texture Area {n}");
        work.doc.components.push(Component {
            name,
            paths: bounds,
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
        self.model_tools.last_texture = Some(form.clamped());
        self.model_changed(work);
        true
    }

    pub(crate) fn texture_area_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.texture else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Create Texture Area"), "texture-area", &mut open).show_fitting(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(tr("The chosen component is repeated inside the chosen closed shapes, or over the whole job. Values are percent of its size.")).size(12.0).color(MUTED()));
            for (label, values, least) in [(tr("Spacing"), &mut form.spacing, TEXTURE_SPACING_LEAST), (tr("Shift every other row or column"), &mut form.shift, 0.0)] {
                ui.label(egui::RichText::new(label).strong());
                for (k, axis) in ["X", "Y"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(axis);
                        ui.add(egui::Slider::new(&mut values[k], least..=TEXTURE_MOST).custom_formatter(|v, _| tf!("{}%", format!("{v:.1}"))));
                    });
                }
            }
            ui.label(egui::RichText::new(tr("Mirror")).strong());
            // Two by two, as the tiles lie: the top pair first on screen, the tile itself bottom left.
            let names = [tr("None"), tr("Left to right"), tr("Top to bottom"), tr("Both")];
            for row in [[2usize, 3], [0, 1]] {
                ui.horizontal(|ui| {
                    for k in row {
                        let m = form.mirror[k] as usize;
                        if ui.add(egui::Button::new(names[m]).min_size(egui::vec2(110.0, 22.0))).on_hover_text(tr("Click to change how this tile of each group of four is mirrored")).clicked() {
                            form.mirror[k] = ((m + 1) % 4) as u8;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                apply = crate::ui::main_button(ui, tr("Apply")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.texture_area(work, form);
        self.model_tools.texture = if done || cancel || !open { None } else { Some(form) };
    }
}
