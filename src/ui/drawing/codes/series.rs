//! Codes filled in one after another, by copies with variables or plates from data: what is
//! said of them in the window that makes them.

use crate::codes::CodeRemark;
use crate::i18n::tr;
use crate::project::series::can_be_one_size;
use crate::project::Vector;
use crate::ui::app::App;

impl App {
    /// Whether one of the chosen shapes, or of those in them, is a code.
    pub(in crate::ui::drawing) fn codes_are_chosen(&self) -> bool {
        self.work.chosen_vectors().any(Vector::holds_a_code)
    }

    /// Whether one of the chosen shapes, or of those in them, is a code whose size can be that of
    /// a longer text.
    pub(in crate::ui::drawing) fn codes_can_be_one_size(&self) -> bool {
        self.work.chosen_vectors().any(can_be_one_size)
    }
}

/// A quiet line for a series of codes, to try one first.
pub(in crate::ui::drawing) fn try_one_first(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(CodeRemark::Unverified.text()).size(11.5).color(crate::ui::theme::MUTED()));
}

/// The box to tick for codes all of a size.
pub(in crate::ui::drawing) fn one_size_box(ui: &mut egui::Ui, ticked: &mut bool) {
    ui.checkbox(ticked, tr("All the codes the same size"))
        .on_hover_text(tr("A shorter text would make a code of fewer squares: each is made of as many as the longest text needs."));
}
