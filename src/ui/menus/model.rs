//! The Model menu.

use super::entry;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::model::modeltools;
use egui::Ui;

impl App {
    pub(super) fn model_menu(&mut self, ui: &mut Ui) {
        let has_model = !self.work.doc.components.is_empty();
        ui.menu_button(tr("Create Component"), |ui| self.create_component_menu(ui));
        ui.menu_button(tr("Create Component from..."), |ui| self.component_from_menu(ui));
        ui.separator();
        self.model_file_items(ui, has_model);
        ui.separator();
        self.sculpt_items(ui, has_model);
        let comp = self.work.selection.component.is_some();
        self.selected_component_items(ui, has_model, comp);
        ui.separator();
        self.model_height_items(ui, has_model, comp);
        ui.separator();
        self.model_last_items(ui, has_model);
    }

    /// The Create Component sub menu: a component made from the drawing.
    fn create_component_menu(&mut self, ui: &mut Ui) {
        if entry(ui, "Create Shape from Selection...", true, None) {
            self.drawing.open_shape_form(&self.work, &mut self.layout, None);
        }
        if ui.push_id(crate::ui::model::sweepwin::TWO_RAIL_SWEEP_COMMAND, |ui| entry(ui, "Two Rail Sweep", true, None)).inner {
            self.model3d.model_tools.open_two_rail_sweep(&self.work);
        }
        if ui.push_id(crate::ui::model::sweepwin::EXTRUDE_COMMAND, |ui| entry(ui, "Extrude and Weave", true, None)).inner {
            self.model3d.model_tools.open_extrude(&self.work);
        }
        if ui.push_id(crate::ui::model::modeltools::TURN_SPIN_COMMAND, |ui| entry(ui, "Turn and Spin", true, None)).inner {
            self.model3d.model_tools.open_turn_spin(&self.work.doc.job);
        }
        if ui
            .push_id(crate::ui::model::modeltools::TEXTURE_AREA_COMMAND, |ui| {
                entry(ui, "Create Textured Area Component", self.work.selection.component.is_some(), None)
            })
            .inner
        {
            self.model3d.model_tools.open_texture_area(&mut self.work);
        }
        if ui.push_id(crate::ui::model::modeltools::ZERO_PLANE_COMMAND, |ui| entry(ui, "Add Zero Plane", true, None)).inner {
            self.model3d.add_zero_plane(&mut self.work);
        }
    }

    /// The Create Component from... sub menu: a component made from the model there is.
    fn component_from_menu(&mut self, ui: &mut Ui) {
        if ui
            .push_id(crate::ui::model::modeltools::BAKE_COMMAND, |ui| {
                entry(ui, "Bake Components", self.work.selection.component.is_some(), None)
            })
            .inner
        {
            modeltools::bake_component(&mut self.work);
        }
        let has_model = !self.work.doc.components.is_empty();
        if ui
            .push_id(crate::ui::model::modeltools::VISIBLE_MODEL_COMMAND, |ui| {
                entry(ui, "Create Component from Visible Model", has_model, None)
            })
            .inner
        {
            self.model3d.component_from_visible_model(&mut self.work);
        }
        if ui
            .push_id(crate::ui::model::modeltools::DRAFT_COMMAND, |ui| {
                entry(ui, "Create Component with Draft from Visible Model", has_model, None)
            })
            .inner
        {
            self.model3d.open_draft_model(&mut self.work);
        }
        if ui.push_id(crate::ui::model::modeltools::OFFSET_MODEL_COMMAND, |ui| entry(ui, "Create an Offset Model", has_model, None)).inner {
            self.model3d.open_offset_model(&mut self.work);
        }
        if ui.push_id(crate::ui::model::modeltools::SLICE_COMMAND, |ui| entry(ui, "Slice Model", has_model, None)).inner {
            self.model3d.model_tools.open_slice_model(&mut self.work);
        }
        if ui
            .push_id(crate::ui::model::modeltools::PREVIEW_COMPONENT_COMMAND, |ui| {
                entry(ui, "Create Component from Toolpath Preview", self.model3d.carve.sim.is_some(), None)
            })
            .inner
        {
            self.model3d.component_from_preview(&mut self.work);
        }
    }

    /// The model read from files and written to them.
    fn model_file_items(&mut self, ui: &mut Ui, has_model: bool) {
        if entry(ui, "3D Relief from Picture...", true, None) {
            self.drawing.dialog_relief_picture(&mut self.work, &mut self.layout);
        }
        if entry(ui, "Import 3D Model (STL, OBJ)...", true, None) {
            self.drawing.dialog_import_model(&mut self.work, &mut self.layout);
        }
        if entry(ui, "Export as STL", has_model, None) {
            self.export_stl();
        }
        if entry(ui, "Export as Grayscale Bitmap", has_model, None) {
            self.export_grey();
        }
        if ui.push_id(crate::ui::model::modeltools::EXPORT_CLIP3D_COMMAND, |ui| entry(ui, "Export as 3D Clipart", has_model, None)).inner {
            self.model3d.export_3d_clipart(&mut self.work);
        }
    }

    /// Sculpting and smoothing.
    fn sculpt_items(&mut self, ui: &mut Ui, has_model: bool) {
        if ui.push_id(crate::ui::model::sculpt::SCULPT_COMMAND, |ui| entry(ui, "Sculpt Visible Model", has_model, None)).inner {
            self.model3d.open_sculpt(&mut self.work, &mut self.layout);
        }
        if entry(ui, "Sculpt the Whole Model", has_model, None) {
            self.model3d.sculpt_whole_model(&mut self.work, &mut self.layout);
        }
        if ui.push_id(crate::ui::model::modeltools::SMOOTH_COMMAND, |ui| entry(ui, "Smooth Selected Components", has_model, None)).inner {
            self.model3d.model_tools.smooth = Some(crate::ui::model::modeltools::SmoothForm::default());
        }
    }

    /// What is done to the selected component: reset, split, replace below, a boundary around it.
    fn selected_component_items(&mut self, ui: &mut Ui, has_model: bool, comp: bool) {
        if ui.push_id(crate::ui::model::modeltools::RESET_INSIDE_COMMAND, |ui| entry(ui, "Reset Inside Selected Vectors", comp, None)).inner
        {
            modeltools::reset_component(&mut self.work, true);
        }
        if ui
            .push_id(crate::ui::model::modeltools::RESET_OUTSIDE_COMMAND, |ui| entry(ui, "Reset Outside Selected Vectors", comp, None))
            .inner
        {
            modeltools::reset_component(&mut self.work, false);
        }
        if ui.push_id(crate::ui::model::modeltools::SPLIT_COMMAND, |ui| entry(ui, "Split Selected Component", comp, None)).inner {
            modeltools::split_component(&mut self.work);
        }
        if entry(ui, "Replace Below...", has_model, None) {
            self.model3d.open_replace_below(&mut self.work, &mut self.layout);
        }
        if ui
            .push_id(crate::ui::model::modeltools::BOUNDARY_COMMAND, |ui| {
                entry(ui, "Create Vector Boundary Around Selected Components", comp, None)
            })
            .inner
        {
            modeltools::boundary_around_component(&mut self.work);
        }
    }

    /// Emboss, the model's height, and distort.
    fn model_height_items(&mut self, ui: &mut Ui, has_model: bool, comp: bool) {
        if ui
            .push_id(crate::ui::model::modeltools::EMBOSS_COMMAND, |ui| {
                entry(ui, "Emboss Component", self.work.selection.component.is_some(), None)
            })
            .inner
        {
            self.model3d.model_tools.open_emboss(&mut self.work);
        }
        if ui.push_id(crate::ui::model::modeltools::SCALE_Z_COMMAND, |ui| entry(ui, "Scale Model Z Height", has_model, None)).inner {
            self.model3d.open_scale_z(&mut self.work);
        }
        if ui
            .push_id(crate::ui::drawing::distort::DISTORT_COMPONENT_COMMAND, |ui| entry(ui, "Distort Selected Component", comp, None))
            .inner
        {
            self.drawing.start_xform(&self.work, &mut self.layout, crate::ui::app::Xform::Distort);
        }
    }

    /// The selected component's properties, and deleting every shape.
    fn model_last_items(&mut self, ui: &mut Ui, has_model: bool) {
        if entry(ui, "Selected Component Properties", self.work.selection.component.is_some(), None) {
            self.drawing.open_shape_form(&self.work, &mut self.layout, self.work.selection.component);
        }
        if entry(ui, "Delete All Shapes", has_model, None) {
            self.work.checkpoint();
            self.work.doc.components.clear();
            self.work.selection.component = None;
            self.work.model_dirty = true;
        }
    }
}
