//! What the texts of the first and last copies will say, shown before they are made.

use super::VarCopyForm;
use crate::i18n::tr;
use crate::ui::app::Work;
use crate::ui::theme::MUTED;
use egui::RichText;

/// How many texts are shown.
const TEXTS_SHOWN: usize = 4;

/// The texts to fill in, as the first copy and the last will have them.
pub(super) fn var_copy_said(work: &Work, ui: &mut egui::Ui, f: &VarCopyForm) {
    let said = f.copies.first_and_last(&work.doc, &work.chosen_vectors().collect::<Vec<_>>());
    if said.is_empty() {
        return;
    }
    ui.label(RichText::new(tr("What the first and the last will say:")).size(12.0).color(MUTED()));
    for (first, last) in said.iter().take(TEXTS_SHOWN) {
        let shown = if first == last { format!("“{first}”") } else { format!("“{first}” … “{last}”") };
        ui.add(egui::Label::new(RichText::new(shown).size(12.0)).truncate());
    }
}
