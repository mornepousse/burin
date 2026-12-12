//! What tests of the 3D view and its model call.

use crate::geom::P;
use crate::model3d::sweep::{ExtrudeForm, SweepForm};
use crate::project::pictures::Image;
use crate::ui::app::*;
use crate::ui::model::boardpicture;
use crate::ui::model::modeltools;
use crate::ui::model::modeltools::{SliceForm, SmoothForm, TurnForm};
use crate::ui::model::relief_import;
use crate::ui::model::replacebelow;
use std::path::Path;

impl App {
    pub(in crate::ui) fn refresh_model(&mut self) {
        self.model3d.refresh_model(&mut self.work);
    }

    pub(in crate::ui) fn model_top(&mut self) -> Option<f64> {
        self.model3d.top(&mut self.work)
    }

    pub(in crate::ui) fn look_like_picture(&mut self, file: &Path, carved: bool) -> Result<(), String> {
        boardpicture::look_like_picture(&mut self.work, file, carved)
    }

    pub(in crate::ui) fn open_two_rail_sweep(&mut self) {
        self.model3d.model_tools.open_two_rail_sweep(&self.work);
    }

    pub(in crate::ui) fn two_rail_sweep(&mut self, form: &SweepForm) -> bool {
        self.model3d.two_rail_sweep(&mut self.work, form)
    }

    pub(in crate::ui) fn open_extrude(&mut self) {
        self.model3d.model_tools.open_extrude(&self.work);
    }

    pub(in crate::ui) fn extrude(&mut self, form: &ExtrudeForm) -> bool {
        self.model3d.extrude(&mut self.work, form)
    }

    pub(in crate::ui) fn split_component(&mut self) {
        modeltools::split_component(&mut self.work);
    }

    pub(in crate::ui) fn component_from_visible_model(&mut self) {
        self.model3d.component_from_visible_model(&mut self.work);
    }

    pub(in crate::ui) fn boundary_around_component(&mut self) {
        modeltools::boundary_around_component(&mut self.work);
    }

    pub(in crate::ui) fn reset_component(&mut self, inside: bool) {
        modeltools::reset_component(&mut self.work, inside);
    }

    pub(in crate::ui) fn bake_component(&mut self) {
        modeltools::bake_component(&mut self.work);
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

    pub(in crate::ui) fn draft_model(&mut self, angle: f64) -> bool {
        self.model3d.model_tools.draft_model(&mut self.work, angle)
    }

    pub(in crate::ui) fn open_emboss(&mut self) {
        self.model3d.model_tools.open_emboss(&mut self.work);
    }

    pub(in crate::ui) fn open_texture_area(&mut self) {
        self.model3d.model_tools.open_texture_area(&mut self.work);
    }

    pub(in crate::ui) fn smooth_component(&mut self, form: SmoothForm) -> bool {
        modeltools::smooth_component(&mut self.work, form)
    }

    pub(in crate::ui) fn open_slice_model(&mut self) {
        self.model3d.model_tools.open_slice_model(&mut self.work);
    }

    pub(in crate::ui) fn slice_model(&mut self, form: &SliceForm) -> bool {
        modeltools::slice_model(&mut self.work, form)
    }

    pub(in crate::ui) fn open_offset_model(&mut self) {
        self.model3d.open_offset_model(&mut self.work);
    }

    pub(in crate::ui) fn offset_model(&mut self, d: f64) -> bool {
        self.model3d.model_tools.offset_model(&mut self.work, d)
    }

    pub(in crate::ui) fn open_turn_spin(&mut self) {
        self.model3d.model_tools.open_turn_spin(&self.work.doc.job);
    }

    pub(in crate::ui) fn turn_spin(&mut self, form: TurnForm) -> bool {
        self.model3d.model_tools.turn_spin(&mut self.work, form)
    }

    pub(in crate::ui) fn scale_model_height(&mut self, wanted: f64) -> bool {
        self.model3d.scale_model_height(&mut self.work, wanted)
    }

    pub(in crate::ui) fn export_3d_clipart(&mut self) {
        self.model3d.export_3d_clipart(&mut self.work);
    }

    pub(in crate::ui) fn import_3d_clipart(&mut self, path: &Path) -> Result<(), String> {
        self.model3d.import_3d_clipart(&mut self.work, path)
    }

    pub(in crate::ui) fn open_relief_picture(&mut self, name: String, img: &Image) {
        self.drawing.in_hand.form.open_relief_picture(&self.work.doc.job, &mut self.layout, name, img);
    }

    pub(in crate::ui) fn open_model_bytes(&mut self, name: String, bytes: &[u8]) -> Result<(), String> {
        self.drawing.in_hand.form.open_model_bytes(&mut self.work, &mut self.layout, name, bytes)
    }

    pub(in crate::ui) fn read_model_again(&mut self, i: usize) {
        relief_import::read_model_again(&mut self.work, i);
    }

    pub(in crate::ui) fn open_model_file(&mut self, file: &Path) -> Result<(), String> {
        self.drawing.in_hand.form.open_model_file(&mut self.work, &mut self.layout, file)
    }

    pub(in crate::ui) fn open_replace_below(&mut self) {
        self.model3d.open_replace_below(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn replace_below_now(&mut self) {
        self.model3d.replace_below_now(&mut self.work);
    }

    pub(in crate::ui) fn model_sunk(&self) -> f64 {
        replacebelow::model_sunk(&self.work)
    }

    pub(in crate::ui) fn open_sculpt(&mut self) {
        self.model3d.open_sculpt(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn sculpt_whole_model(&mut self) {
        self.model3d.sculpt_whole_model(&mut self.work, &mut self.layout);
    }

    pub(in crate::ui) fn sculpt_at(&mut self, p: P, first: bool, erase: bool) {
        self.model3d.sculpt_at(&mut self.work, p, first, erase);
    }

    pub(in crate::ui) fn sim_points(&self) -> usize {
        self.model3d.view.sim_points(&self.work.doc)
    }

    pub(in crate::ui) fn rush_preview(&mut self) {
        self.model3d.view.rush_preview(&self.work.doc);
    }

    pub(in crate::ui) fn finish_preview(&mut self) {
        self.model3d.view.finish_preview(&self.work.doc);
    }

    pub(in crate::ui) fn advance_preview(&mut self, budget: usize) -> bool {
        self.model3d.view.carve.advance_preview(&self.work.doc, budget)
    }

    pub(in crate::ui) fn open_shape_form(&mut self, editing: Option<usize>) {
        self.drawing.in_hand.form.open_shape_form(&self.work, &mut self.layout, editing)
    }

    pub(in crate::ui) fn add_component(&mut self, form: ShapeForm) {
        self.model3d.add_component(&mut self.work, &mut self.layout, form)
    }
}
