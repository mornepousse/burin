//! What tests of the project's files, the help and the window call.

use crate::ui::app::*;
use crate::ui::drawing::bulk;
use crate::ui::faces;
use crate::ui::files::solidcraft_design as design;
use crate::ui::side_panels::PanelSide;
use crate::ui::support;
use std::path::PathBuf;

impl App {
    pub(in crate::ui) fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        self.files.save_to(&mut self.work, path)
    }

    pub(in crate::ui) fn keep_template(&mut self, name: &str) -> Result<(), String> {
        self.files.keep_template(&mut self.work, name)
    }

    pub(in crate::ui) fn select_duplicates(&mut self) {
        bulk::select_duplicates(&mut self.work)
    }

    pub(in crate::ui) fn select_open(&mut self) {
        bulk::select_open(&mut self.work)
    }

    pub(in crate::ui) fn select_on_active_layer(&mut self, adding: bool) {
        bulk::select_on_active_layer(&mut self.work, adding)
    }

    pub(in crate::ui) fn open_variables(&mut self) {
        self.shape_windows.open_variables(&self.work.doc)
    }

    pub(in crate::ui) fn copy_to_other_face(&mut self) {
        faces::copy_to_other_face(&mut self.work)
    }

    pub(in crate::ui) fn change_flip_direction(&mut self) {
        faces::change_flip_direction(&mut self.work)
    }

    pub(in crate::ui) fn set_persona(&mut self, persona: Persona) {
        self.layout.set_persona(&mut self.drawing, &mut self.machining, persona)
    }

    pub(in crate::ui) fn support_text(&self) -> String {
        support::support_text(&self.work.doc, &self.model3d.view.surface)
    }

    pub(in crate::ui) fn carved_piece_files_as(&self, stem: &str, step: bool) -> Vec<(String, Vec<u8>)> {
        crate::project::carved_parts::carved_piece_files_as(&self.work.doc, stem, step)
    }

    pub(in crate::ui) fn solidcraft_script(&self) -> Option<serde_json::Value> {
        design::solidcraft_script(&self.work.doc)
    }

    pub(in crate::ui) fn carved_assembly_step(&self, stem: &str) -> Option<Vec<u8>> {
        crate::project::carved_parts::carved_assembly_step(&self.work.doc, stem)
    }

    pub(in crate::ui) fn panel_width(&self, side: PanelSide, window: f32) -> f32 {
        self.layout.panel_width(&self.drawing, &self.machining, side, window)
    }

    pub(in crate::ui) fn copy_component_to_other_face(&mut self, i: usize) {
        faces::copy_component_to_other_face(&mut self.work, i)
    }

    pub(in crate::ui) fn set_active_face(&mut self, face: u8) {
        faces::set_active_face(&mut self.work, &mut self.model3d, face)
    }

    pub(in crate::ui) fn put_component_on_face(&mut self, i: usize, only_here: bool) {
        faces::put_component_on_face(&mut self.work, i, only_here)
    }

    pub(in crate::ui) fn keep_in_a_tab(&mut self) {
        self.files.keep_in_a_tab(&mut self.work);
    }

    pub(in crate::ui) fn go_to_tab(&mut self, tab: usize) {
        if self.files.bring_tab(tab, &mut self.work) {
            self.after_tab_change();
        }
    }

    pub(in crate::ui) fn close_tab(&mut self) {
        if self.files.drop_tab_here(&mut self.work) {
            self.after_tab_change();
        } else {
            self.close_project();
        }
    }
}
