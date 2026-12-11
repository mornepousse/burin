//! The material form: the size of the stock and the heights it sets for the job.

use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::{datum_grid, note};
use crate::ui::theme;
use crate::ui::{card, labelled, primary, wide};
use egui::{vec2, Sense, Ui};

mod heights_picture;

impl App {
    pub(super) fn material_form(&mut self, ui: &mut Ui, backup: Box<Doc>) {
        let width = ui.available_width();
        let unit = self.work.doc.job.unit();
        let mut close: Option<bool> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                self.material_head(ui);
                self.heights_picture(ui);
                self.board_card(ui, unit);
                self.material_zero_card(ui);
                self.model_gap_card(ui, unit);
                self.fast_moves_card(ui, unit);
                ui.horizontal(|ui| {
                    if primary(ui, "OK", 74.0).clicked() {
                        close = Some(true);
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                        close = Some(false);
                    }
                });
            });
        });
        self.close_material_form(close, backup);
    }

    /// The form's title, and which sheet it speaks of when there are several.
    fn material_head(&self, ui: &mut Ui) {
        // Burin's own layout: the board seen from the side with every height drawn on it,
        // then the settings under icon headings.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, Icon::JobSetup, true);
            crate::ui::bold_sized(ui, crate::i18n::tr("Board and heights"), 15.0, theme::TEXT());
        });
        if self.work.doc.sheets().count() > 1 {
            let says = tf!(
                "Sheet {} of {}: its material and origin are its own.",
                self.work.doc.active_sheet as usize + 1,
                self.work.doc.sheets().count()
            );
            ui.label(egui::RichText::new(says).color(theme::ACCENT));
        }
    }

    /// The board: its thickness and the sacrificial board under it.
    fn board_card(&mut self, ui: &mut Ui, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Board"));
            labelled(ui, crate::i18n::tr("Thickness"), theme::LABEL_AUTO, &mut self.work.doc.job.thickness, theme::FIELD_FORM_WIDER, unit);
            if labelled(
                ui,
                crate::i18n::tr("Sacrificial board"),
                theme::LABEL_AUTO,
                &mut self.work.doc.job.spoil_board,
                theme::FIELD_FORM_WIDER,
                unit,
            ) {
                self.work.doc.job.spoil_board = self.work.doc.job.spoil_board.max(0.0);
            }
            note(ui, crate::i18n::tr("Cutting into it brings no warning; going past it does."));
        });
    }

    /// Where the machine's zero is: the corner, an offset from it, and the top or the bed.
    fn material_zero_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Move, crate::i18n::tr("Zero"));
            ui.horizontal(|ui| {
                datum_grid(ui, &mut self.work.doc.job.datum, crate::i18n::tr("XY datum"));
                ui.vertical(|ui| {
                    ui.checkbox(&mut self.work.doc.job.use_offset, crate::i18n::tr("Move the origin by"));
                    ui.add_enabled_ui(self.work.doc.job.use_offset, |ui| {
                        labelled(ui, "X", theme::LABEL_AXIS, &mut self.work.doc.job.offset[0], theme::FIELD_FORM, "");
                        labelled(ui, "Y", theme::LABEL_AXIS, &mut self.work.doc.job.offset[1], theme::FIELD_FORM, "");
                    });
                });
            });
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::ZOnTop), crate::i18n::tr("Z on top")),
                    (Some(crate::ui::Pic::ZOnBed), crate::i18n::tr("Z on the bed")),
                ],
                usize::from(self.work.doc.job.z_on_bed),
            ) {
                self.work.doc.job.z_on_bed = k == 1;
            }
        });
    }

    /// Where the 3D model sits in the board: a gap above it or below it.
    fn model_gap_card(&mut self, ui: &mut Ui, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Dome, crate::i18n::tr("The 3D model in the board"));
            let mut changed = false;
            // The form works on a copy of the heights and hands it back whole: the fields
            // themselves are out of reach from here.
            let mut machine = self.work.doc.machine;
            let above = machine.gap_below().is_none();
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::ModelGapAbove), crate::i18n::tr("Gap above")),
                    (Some(crate::ui::Pic::ModelGapBelow), crate::i18n::tr("Gap below")),
                ],
                if above { 0 } else { 1 },
            ) {
                if (k == 0) != above {
                    machine = machine.with_gap_below(if k == 0 { None } else { Some(0.0) });
                    changed = true;
                }
            }
            let mut gap = machine.gap_below().unwrap_or(machine.gap_above());
            changed |= labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, &mut gap, theme::FIELD_FORM, unit);
            machine = match machine.gap_below() {
                None => machine.with_gap_above(gap),
                Some(_) => machine.with_gap_below(Some(gap)),
            };
            self.work.doc.machine = machine;
            let high = self.work.model.as_ref().map_or(0.0, |m| m.max() as f64);
            note(ui, &tf!("Model Thickness  {high:.3} {unit}"));
            if changed {
                self.model3d.bump_surface();
            }
        });
    }

    /// The heights fast moves travel at, and where the tool starts and ends.
    fn fast_moves_card(&mut self, ui: &mut Ui, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("Fast moves"));
            let machine = self.work.doc.machine;
            let (mut safe_z, mut plunge_gap, mut home) = (machine.safe_z(), machine.plunge_gap(), machine.home());
            labelled(ui, crate::i18n::tr("Travel at"), theme::LABEL_MACHINE_ROWS, &mut safe_z, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Slow from"), theme::LABEL_MACHINE_ROWS, &mut plunge_gap, theme::FIELD_FORM, unit);
            note(ui, crate::i18n::tr("Heights above the board, drawn as dashed lines above."));
            crate::ui::icon_caps(ui, Icon::Pin, crate::i18n::tr("Start and end at"));
            ui.horizontal(|ui| {
                labelled(ui, "X", theme::LABEL_AXIS, &mut home[0], theme::FIELD_FORM, "");
                labelled(ui, "Y", theme::LABEL_AXIS, &mut home[1], theme::FIELD_FORM, "");
            });
            labelled(ui, crate::i18n::tr("Height"), theme::LABEL_MACHINE_ROWS, &mut home[2], theme::FIELD_FORM, unit);
            self.work.doc.machine = machine.with_safe_z(safe_z).with_plunge_gap(plunge_gap).with_home(home);
        });
    }

    /// OK keeps the changes, Cancel puts the project back as it was.
    fn close_material_form(&mut self, close: Option<bool>, backup: Box<Doc>) {
        match close {
            Some(true) => {
                self.work.doc.job.thickness = self.work.doc.job.thickness.max(0.001);
                self.machining.right = RightMode::List;
                self.model3d.carve.sim = None;
                self.material_accepted(&backup);
                self.model3d.bump_surface();
            }
            Some(false) => {
                self.work.doc = *backup;
                self.machining.right = RightMode::List;
                self.model3d.bump_surface();
            }
            None => {}
        }
    }
}
