//! What the folders of the 3D model moved off `App`, under the names the other folders and the
//! tests still call it by. To be removed once they call it where it is.

use super::*;
use egui::Ui;

impl App {
    pub(in crate::ui) fn look_choice(&mut self, ui: &mut Ui, carved: bool) {
        crate::ui::model::boardpicture::look_choice(&mut self.work, ui, carved);
    }

    pub(in crate::ui) fn look_like_picture(&mut self, file: &std::path::Path, carved: bool) -> Result<(), String> {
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
}
