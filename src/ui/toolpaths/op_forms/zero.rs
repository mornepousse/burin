//! The card for the machine's X0 Y0 on the job.

use crate::project::Datum;
use crate::ui::app::*;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{card, labelled};
use egui::Ui;

/// Where the machine's X0 Y0 is on the job, and the ways of moving it.
pub(crate) fn zero_card(work: &mut Work, ui: &mut Ui, anchor: Datum, unit: &str) {
    card(ui, |ui| {
        crate::ui::small_caps(ui, crate::i18n::tr("X/Y Zero"));
        ui.spacing_mut().item_spacing.y = 3.0;
        note(ui, crate::i18n::tr("The machine's X0 Y0, measured from the job's bottom left corner."));
        let mut at = work.doc.job.origin();
        let changed = labelled(ui, crate::i18n::tr("Zero X"), theme::LABEL_TOOL_ROWS, &mut at[0], theme::FIELD_FORM_WIDER, unit)
            | labelled(ui, crate::i18n::tr("Zero Y"), theme::LABEL_TOOL_ROWS, &mut at[1], theme::FIELD_FORM_WIDER, unit);
        if changed {
            work.checkpoint();
            work.doc.job.set_origin(at);
        }
        ui.horizontal(|ui| {
            let spot = work.selected_bbox().map(|(lo, hi)| anchor.of_box(lo, hi));
            if ui
                .add_enabled(spot.is_some(), egui::Button::new(crate::i18n::tr("Zero to Anchor")))
                .on_hover_text(crate::i18n::tr("Puts the zero on the selection's anchor point"))
                .clicked()
            {
                if let Some(spot) = spot {
                    work.checkpoint();
                    work.doc.job.set_origin(spot);
                    work.notices.status = crate::i18n::tr("Moved the X/Y zero to the selection's anchor.").into();
                }
            }
            if ui.button(crate::i18n::tr("Back to Corner")).clicked() {
                work.checkpoint();
                work.doc.job.datum = Datum::BottomLeft;
                work.doc.job.set_use_offset(false);
                work.doc.job.set_offset([0.0, 0.0]);
            }
        });
    });
}
