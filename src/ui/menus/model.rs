//! The Model menu.

use super::entry;
use crate::i18n::tr;
use crate::ui::app::*;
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
            self.open_shape_form(None);
        }
        if ui.push_id(crate::ui::model::sweepwin::TWO_RAIL_SWEEP_COMMAND, |ui| entry(ui, "Two Rail Sweep", true, None)).inner {
            self.open_two_rail_sweep();
        }
        if ui.push_id(crate::ui::model::sweepwin::EXTRUDE_COMMAND, |ui| entry(ui, "Extrude and Weave", true, None)).inner {
            self.open_extrude();
        }
        if ui.push_id(crate::ui::model::modeltools::TURN_SPIN_COMMAND, |ui| entry(ui, "Turn and Spin", true, None)).inner {
            self.open_turn_spin();
        }
        if ui
            .push_id(crate::ui::model::modeltools::TEXTURE_AREA_COMMAND, |ui| {
                entry(ui, "Create Textured Area Component", self.work.selection.component.is_some(), None)
            })
            .inner
        {
            self.open_texture_area();
        }
        if ui.push_id(crate::ui::model::modeltools::ZERO_PLANE_COMMAND, |ui| entry(ui, "Add Zero Plane", true, None)).inner {
            self.add_zero_plane();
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
            self.bake_component();
        }
        let has_model = !self.work.doc.components.is_empty();
        if ui
            .push_id(crate::ui::model::modeltools::VISIBLE_MODEL_COMMAND, |ui| {
                entry(ui, "Create Component from Visible Model", has_model, None)
            })
            .inner
        {
            self.component_from_visible_model();
        }
        if ui
            .push_id(crate::ui::model::modeltools::DRAFT_COMMAND, |ui| {
                entry(ui, "Create Component with Draft from Visible Model", has_model, None)
            })
            .inner
        {
            self.open_draft_model();
        }
        if ui.push_id(crate::ui::model::modeltools::OFFSET_MODEL_COMMAND, |ui| entry(ui, "Create an Offset Model", has_model, None)).inner {
            self.open_offset_model();
        }
        if ui.push_id(crate::ui::model::modeltools::SLICE_COMMAND, |ui| entry(ui, "Slice Model", has_model, None)).inner {
            self.open_slice_model();
        }
        if ui
            .push_id(crate::ui::model::modeltools::PREVIEW_COMPONENT_COMMAND, |ui| {
                entry(ui, "Create Component from Toolpath Preview", self.model3d.carve.sim.is_some(), None)
            })
            .inner
        {
            self.component_from_preview();
        }
    }

    /// The model read from files and written to them.
    fn model_file_items(&mut self, ui: &mut Ui, has_model: bool) {
        if entry(ui, "3D Relief from Picture...", true, None) {
            self.dialog_relief_picture();
        }
        if entry(ui, "Import 3D Model (STL, OBJ)...", true, None) {
            self.dialog_import_model();
        }
        if entry(ui, "Export as STL", has_model, None) {
            self.export_stl();
        }
        if entry(ui, "Export as Grayscale Bitmap", has_model, None) {
            self.export_grey();
        }
        if ui.push_id(crate::ui::model::modeltools::EXPORT_CLIP3D_COMMAND, |ui| entry(ui, "Export as 3D Clipart", has_model, None)).inner {
            self.export_3d_clipart();
        }
    }

    /// Sculpting and smoothing.
    fn sculpt_items(&mut self, ui: &mut Ui, has_model: bool) {
        if ui.push_id(crate::ui::model::sculpt::SCULPT_COMMAND, |ui| entry(ui, "Sculpt Visible Model", has_model, None)).inner {
            self.open_sculpt();
        }
        if entry(ui, "Sculpt the Whole Model", has_model, None) {
            self.sculpt_whole_model();
        }
        if ui.push_id(crate::ui::model::modeltools::SMOOTH_COMMAND, |ui| entry(ui, "Smooth Selected Components", has_model, None)).inner {
            self.model3d.model_tools.smooth = Some(crate::ui::model::modeltools::SmoothForm::default());
        }
    }

    /// What is done to the selected component: reset, split, replace below, a boundary around it.
    fn selected_component_items(&mut self, ui: &mut Ui, has_model: bool, comp: bool) {
        if ui.push_id(crate::ui::model::modeltools::RESET_INSIDE_COMMAND, |ui| entry(ui, "Reset Inside Selected Vectors", comp, None)).inner
        {
            self.reset_component(true);
        }
        if ui
            .push_id(crate::ui::model::modeltools::RESET_OUTSIDE_COMMAND, |ui| entry(ui, "Reset Outside Selected Vectors", comp, None))
            .inner
        {
            self.reset_component(false);
        }
        if ui.push_id(crate::ui::model::modeltools::SPLIT_COMMAND, |ui| entry(ui, "Split Selected Component", comp, None)).inner {
            self.split_component();
        }
        if entry(ui, "Replace Below...", has_model, None) {
            self.open_replace_below();
        }
        if ui
            .push_id(crate::ui::model::modeltools::BOUNDARY_COMMAND, |ui| {
                entry(ui, "Create Vector Boundary Around Selected Components", comp, None)
            })
            .inner
        {
            self.boundary_around_component();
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
            self.open_emboss();
        }
        if ui.push_id(crate::ui::model::modeltools::SCALE_Z_COMMAND, |ui| entry(ui, "Scale Model Z Height", has_model, None)).inner {
            self.open_scale_z();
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
            self.open_shape_form(self.work.selection.component);
        }
        if entry(ui, "Delete All Shapes", has_model, None) {
            self.work.checkpoint();
            self.work.doc.components.clear();
            self.work.selection.component = None;
            self.work.model_dirty = true;
        }
    }
}
