//! What the folders of the 3D model moved off `App`, under the names the other folders and the
//! tests still call it by. To be removed once they call it where it is.

use super::*;
use crate::model3d::relief::{Component, Grid};
use crate::model3d::sweep::{ExtrudeForm, SweepForm};
use crate::project::pictures::Image;
use crate::ui::model::modeltools::{EmbossForm, TextureForm, TurnForm};
#[cfg(test)]
use crate::ui::model::modeltools::{SliceForm, SmoothForm};
use egui::Ui;
use std::path::Path;

impl App {
    pub(in crate::ui) fn look_choice(&mut self, ui: &mut Ui, carved: bool) {
        crate::ui::model::boardpicture::look_choice(&mut self.work, ui, carved);
    }

    pub(in crate::ui) fn look_like_picture(&mut self, file: &Path, carved: bool) -> Result<(), String> {
        crate::ui::model::boardpicture::look_like_picture(&mut self.work, file, carved)
    }

    pub(in crate::ui) fn look_width(&mut self, ui: &mut Ui, carved: bool) {
        crate::ui::model::boardpicture::look_width(&mut self.work, ui, carved);
    }

    pub(in crate::ui) fn level_menu(&mut self, ui: &mut Ui) {
        self.model3d.level_menu(&mut self.work, ui);
    }

    pub(in crate::ui) fn add_level(&mut self) {
        crate::ui::model::complist::add_level(&mut self.work);
    }

    pub(in crate::ui) fn copy_component(&mut self, i: usize) {
        self.model3d.copy_component(&mut self.work, i);
    }

    pub(in crate::ui) fn component_grid(&self, i: usize) -> Grid {
        self.work.doc.model().component_heights(i)
    }

    pub(in crate::ui) fn open_two_rail_sweep(&mut self) {
        self.model3d.model_tools.open_two_rail_sweep(&self.work);
    }

    pub(in crate::ui) fn two_rail_sweep(&mut self, form: &SweepForm) -> bool {
        self.model3d.two_rail_sweep(&mut self.work, form)
    }

    pub(in crate::ui) fn sweep_window(&mut self, ctx: &egui::Context) {
        self.model3d.sweep_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_extrude(&mut self) {
        self.model3d.model_tools.open_extrude(&self.work);
    }

    pub(in crate::ui) fn extrude(&mut self, form: &ExtrudeForm) -> bool {
        self.model3d.extrude(&mut self.work, form)
    }

    pub(in crate::ui) fn extrude_window(&mut self, ctx: &egui::Context) {
        self.model3d.extrude_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn split_component(&mut self) {
        crate::ui::model::modeltools::split_component(&mut self.work);
    }

    pub(in crate::ui) fn component_from_visible_model(&mut self) {
        self.model3d.component_from_visible_model(&mut self.work);
    }

    pub(in crate::ui) fn boundary_around_component(&mut self) {
        crate::ui::model::modeltools::boundary_around_component(&mut self.work);
    }

    pub(in crate::ui) fn reset_component(&mut self, inside: bool) {
        crate::ui::model::modeltools::reset_component(&mut self.work, inside);
    }

    pub(in crate::ui) fn replace_heights(&mut self, i: usize, grid: &Grid) {
        crate::ui::model::modeltools::replace_heights(&mut self.work, i, grid);
    }

    pub(in crate::ui) fn bake_component(&mut self) {
        crate::ui::model::modeltools::bake_component(&mut self.work);
    }

    pub(in crate::ui) fn add_zero_plane(&mut self) {
        self.model3d.add_zero_plane(&mut self.work);
    }

    pub(in crate::ui) fn component_from_preview(&mut self) -> bool {
        self.model3d.component_from_preview(&mut self.work)
    }

    pub(in crate::ui) fn open_draft_model(&mut self) {
        self.model3d.open_draft_model(&mut self.work);
    }

    #[cfg(test)]
    pub(in crate::ui) fn draft_model(&mut self, angle: f64) -> bool {
        self.model3d.model_tools.draft_model(&mut self.work, angle)
    }

    pub(in crate::ui) fn draft_model_window(&mut self, ctx: &egui::Context) {
        self.model3d.model_tools.draft_model_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_emboss(&mut self) {
        self.model3d.model_tools.open_emboss(&mut self.work);
    }

    pub(in crate::ui) fn emboss_component(&mut self, form: EmbossForm) -> bool {
        self.model3d.emboss_component(&mut self.work, form)
    }

    pub(in crate::ui) fn emboss_window(&mut self, ctx: &egui::Context) {
        self.model3d.emboss_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_texture_area(&mut self) {
        self.model3d.model_tools.open_texture_area(&mut self.work);
    }

    pub(in crate::ui) fn texture_area(&mut self, form: TextureForm) -> bool {
        self.model3d.texture_area(&mut self.work, form)
    }

    pub(in crate::ui) fn texture_area_window(&mut self, ctx: &egui::Context) {
        self.model3d.texture_area_window(&mut self.work, ctx);
    }

    #[cfg(test)]
    pub(in crate::ui) fn smooth_component(&mut self, form: SmoothForm) -> bool {
        crate::ui::model::modeltools::smooth_component(&mut self.work, form)
    }

    pub(in crate::ui) fn smooth_window(&mut self, ctx: &egui::Context) {
        self.model3d.model_tools.smooth_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_slice_model(&mut self) {
        self.model3d.model_tools.open_slice_model(&mut self.work);
    }

    #[cfg(test)]
    pub(in crate::ui) fn slice_model(&mut self, form: SliceForm) -> bool {
        crate::ui::model::modeltools::slice_model(&mut self.work, form)
    }

    pub(in crate::ui) fn slice_model_window(&mut self, ctx: &egui::Context) {
        self.model3d.model_tools.slice_model_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_offset_model(&mut self) {
        self.model3d.open_offset_model(&mut self.work);
    }

    #[cfg(test)]
    pub(in crate::ui) fn offset_model(&mut self, d: f64) -> bool {
        self.model3d.model_tools.offset_model(&mut self.work, d)
    }

    pub(in crate::ui) fn offset_model_window(&mut self, ctx: &egui::Context) {
        self.model3d.model_tools.offset_model_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_turn_spin(&mut self) {
        self.model3d.model_tools.open_turn_spin(&self.work.doc.job);
    }

    pub(in crate::ui) fn turn_spin(&mut self, form: TurnForm) -> bool {
        self.model3d.model_tools.turn_spin(&mut self.work, form)
    }

    pub(in crate::ui) fn turn_spin_window(&mut self, ctx: &egui::Context) {
        self.model3d.model_tools.turn_spin_window(&mut self.work, ctx);
    }

    #[cfg(test)]
    pub(in crate::ui) fn scale_model_height(&mut self, wanted: f64) -> bool {
        self.model3d.scale_model_height(&mut self.work, wanted)
    }

    pub(in crate::ui) fn scale_z_window(&mut self, ctx: &egui::Context) {
        self.model3d.scale_z_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_scale_z(&mut self) {
        self.model3d.open_scale_z(&mut self.work);
    }

    pub(in crate::ui) fn export_3d_clipart(&mut self) {
        self.model3d.export_3d_clipart(&mut self.work);
    }

    pub(in crate::ui) fn insert_3d_clipart(&mut self, cs: Vec<Component>) {
        self.model3d.insert_3d_clipart(&mut self.work, cs);
    }

    pub(in crate::ui) fn import_3d_clipart(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.model3d.import_3d_clipart(&mut self.work, path)
    }

    pub(in crate::ui) fn open_relief_picture(&mut self, name: String, img: &Image) {
        self.drawing.open_relief_picture(&self.work.doc.job, &mut self.layout, name, img);
    }

    pub(in crate::ui) fn open_model_bytes(&mut self, name: String, bytes: &[u8]) -> Result<(), String> {
        self.drawing.open_model_bytes(&mut self.work, &mut self.layout, name, bytes)
    }

    #[cfg(test)]
    pub(in crate::ui) fn read_model_again(&mut self, i: usize) {
        crate::ui::model::relief_import::read_model_again(&mut self.work, i);
    }

    pub(in crate::ui) fn dialog_import_model(&mut self) {
        self.drawing.dialog_import_model(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn open_model_file(&mut self, file: &Path) -> Result<(), String> {
        self.drawing.open_model_file(&mut self.work, &mut self.layout, file)
    }

    pub(in crate::ui) fn dialog_relief_picture(&mut self) {
        self.drawing.dialog_relief_picture(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn open_replace_below(&mut self) {
        self.model3d.open_replace_below(&mut self.work, &mut self.layout);
    }

    #[cfg(test)]
    pub(in crate::ui) fn replace_below_now(&mut self) {
        self.model3d.replace_below_now(&mut self.work);
    }

    #[cfg(test)]
    pub(in crate::ui) fn model_sunk(&self) -> f64 {
        crate::ui::model::replacebelow::model_sunk(&self.work)
    }

    pub(in crate::ui) fn replace_below_window(&mut self, ctx: &egui::Context) {
        self.model3d.replace_below_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn open_sculpt(&mut self) {
        self.model3d.open_sculpt(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn sculpt_whole_model(&mut self) {
        self.model3d.sculpt_whole_model(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn sculpt_at(&mut self, p: crate::geom::P, first: bool, erase: bool) {
        self.model3d.sculpt_at(&mut self.work, p, first, erase);
    }

    pub(in crate::ui) fn sculpt_keys(&mut self, ctx: &egui::Context) {
        self.model3d.sculpt_keys(ctx);
    }

    pub(in crate::ui) fn sculpt_window(&mut self, ctx: &egui::Context) {
        self.model3d.sculpt_window(&mut self.work, ctx);
    }

    pub(in crate::ui) fn shown_menu(&mut self, ui: &mut Ui) {
        self.layout.shown_menu(ui, &mut self.drawing.view2d.grid, &mut self.drawing.rules.shown);
    }

    #[cfg(test)]
    pub(in crate::ui) fn sim_points(&self) -> usize {
        self.model3d.sim_points(&self.work.doc)
    }

    pub(in crate::ui) fn rewind_preview(&mut self) {
        self.model3d.rewind_preview(&self.work.doc);
    }

    pub(in crate::ui) fn rush_preview(&mut self) {
        self.model3d.rush_preview(&self.work.doc);
    }

    pub(in crate::ui) fn carve_share(&mut self, share: f64) {
        self.model3d.carve_share(&self.work.doc, share);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::ui) fn carve_to(&mut self, share: f64) {
        self.model3d.carve_to(&self.work.doc, share);
    }

    pub(in crate::ui) fn finish_preview(&mut self) {
        self.model3d.finish_preview(&self.work.doc);
    }

    pub(in crate::ui) fn advance_preview(&mut self, budget: usize) -> bool {
        self.model3d.carve.advance_preview(&self.work.doc, budget)
    }
}
