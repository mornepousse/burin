//! The card for the machine's X0 Y0 on the job.

use crate::project::Datum;
use crate::ui::app::*;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{bold, card, labelled};
use egui::Ui;

impl App {
    /// Where the machine's X0 Y0 is on the job, and the ways of moving it.
    pub(crate) fn zero_card(&mut self, ui: &mut Ui, anchor: Datum, unit: &str) {
        card(ui, |ui| {
            bold(ui, crate::i18n::tr("X/Y Zero"));
            ui.spacing_mut().item_spacing.y = 3.0;
            note(ui, crate::i18n::tr("The machine's X0 Y0, measured from the job's bottom left corner."));
            let mut at = self.work.doc.job.origin();
            let changed = labelled(ui, crate::i18n::tr("Zero X"), theme::LABEL_TOOL_ROWS, &mut at[0], theme::FIELD_FORM_WIDER, unit)
                | labelled(ui, crate::i18n::tr("Zero Y"), theme::LABEL_TOOL_ROWS, &mut at[1], theme::FIELD_FORM_WIDER, unit);
            if changed {
                self.work.checkpoint();
                self.work.doc.job.set_origin(at);
            }
            ui.horizontal(|ui| {
                let spot = self.work.selected_bbox().map(|(lo, hi)| anchor.of_box(lo, hi));
                if ui
                    .add_enabled(spot.is_some(), egui::Button::new(crate::i18n::tr("Zero to Anchor")))
                    .on_hover_text(crate::i18n::tr("Puts the zero on the selection's anchor point"))
                    .clicked()
                {
                    if let Some(spot) = spot {
                        self.work.checkpoint();
                        self.work.doc.job.set_origin(spot);
                        self.work.notices.status = crate::i18n::tr("Moved the X/Y zero to the selection's anchor.").into();
                    }
                }
                if ui.button(crate::i18n::tr("Back to Corner")).clicked() {
                    self.work.checkpoint();
                    self.work.doc.job.datum = Datum::BottomLeft;
                    self.work.doc.job.use_offset = false;
                    self.work.doc.job.offset = [0.0, 0.0];
                }
            });
        });
    }
}
