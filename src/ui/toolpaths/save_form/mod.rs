//! The save form for machine files: choosing the machine and post, the files it makes, and writing them.

use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::{theme, wide};
use egui::{vec2, RichText, Ui};

mod format_choice;
mod writing;

impl Machining {
    pub(super) fn save_form(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui) {
        // Burin's own layout: what goes in, for which machine, a few options, then one button.
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let closing = save_head(ui);
            let has_rows = self.machine_files.save_inputs(work, ui);
            let by_machine = self.save_machine_pick(&mut work.notices, ui);
            self.machine_files.save_format_notes(work, ui);
            self.machine_files.save_post_files(&mut work.notices, ui, by_machine);
            self.machine_files.save_options(ui);
            self.save_buttons(work, model3d, ui, has_rows, closing);
        });
    }

    /// The buttons that write the files, and Close. `closing`: the cross at the form's top was
    /// clicked, which closes it as Close does.
    fn save_buttons(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, has_rows: bool, closing: bool) {
        ui.add_space(theme::GAP_SECTION);
        // Nothing is written for a machine nobody chose.
        let for_a_machine = self.machine_files.machines.in_use().is_some() || !self.machine_files.posts.never_chosen;
        let can = has_rows && for_a_machine;
        if ui
            .add_enabled(
                can,
                egui::Button::new(RichText::new(crate::i18n::tr("Save the file...")).color(theme::ON_ACCENT).strong())
                    .fill(theme::ACCENT)
                    .min_size(vec2(ui.available_width(), 30.0)),
            )
            .clicked()
        {
            self.save_gcode_dialog(work, model3d);
        }
        // Several tools: a file for each, so no file asks for a tool change.
        if work.doc.tool_files().len() > 1 {
            let tooltip = crate::i18n::tr(
                "The visible toolpaths in their list order, a file for each run of them with the same tool: as few files \
                 as there are tool changes, none with a change in it.",
            );
            let label = crate::i18n::tr("One file for each tool...");
            if crate::ui::worded_button(ui, for_a_machine, Icon::Tools, label).on_hover_text(tooltip).clicked() {
                self.save_per_tool_dialog(work);
            }
        }
        // Several sheets: each one's file at once, with its own material and origin.
        if work.doc.sheets().count() > 1
            && crate::ui::worded_button(ui, for_a_machine, Icon::SaveTp, crate::i18n::tr("Save every sheet's file..."))
                .on_hover_text(crate::i18n::tr(
                    "One machine file for each sheet, from its visible toolpaths, each with its own material and origin.",
                ))
                .clicked()
        {
            self.save_all_sheets_dialog(work);
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() || closing {
                self.right = RightMode::List;
            }
        });
    }
}

impl MachineFiles {
    /// What goes in the file: the toolpaths chosen, the piece, and the list of what will be written. Says whether the list has anything.
    fn save_inputs(&mut self, work: &Work, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("What goes in"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::TpProfile)), crate::i18n::tr("Selected toolpath")),
                (Some(crate::ui::Pic::Icon(Icon::Eye)), crate::i18n::tr("All visible")),
            ],
            usize::from(self.output.one_file),
        ) {
            self.output.one_file = k == 1;
        }
        self.piece_chooser(&work.doc, ui);
        let rows: Vec<(String, [u8; 3])> = work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| if self.output.one_file { t.visible } else { work.selection.toolpath == Some(*i) })
            .filter(|(_, t)| {
                self.save_piece.is_none_or(|piece| work.doc.vectors.iter().any(|v| v.piece == Some(piece) && t.op.source.contains(&v.id())))
            })
            .map(|(_, t)| (t.op.name.clone(), t.color))
            .collect();
        egui::Frame::new().fill(theme::INPUT()).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            if rows.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Nothing to save yet")).color(theme::MUTED()));
            }
            for (name, c) in &rows {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                    ui.label(name.as_str());
                });
            }
        });
        ui.add_space(2.0);
        !rows.is_empty()
    }

    /// The options of the file: arcs, slowing in corners, corner tolerance.
    fn save_options(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Options"));
        ui.checkbox(&mut self.output.arcs, crate::i18n::tr("Write curves as arcs (G2 / G3)"))
            .on_hover_text(crate::i18n::tr("Smaller files and smoother curves. Try it in the air on your machine first."));
        ui.checkbox(&mut self.output.corner_slow, crate::i18n::tr("Slow down in tight corners")).on_hover_text(crate::i18n::tr(
            "Near a sharp turn the cutter takes a wider bite; other CAM programs lower the rate there. Burin's own extra.",
        ));
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.add_enabled_ui(self.output.corner_slow, |ui| {
                let mut pct = self.output.corner_share * 100.0;
                crate::ui::number(ui, &mut pct, 40.0);
                self.output.corner_share = (pct / 100.0).clamp(0.05, 1.0);
                ui.label("%");
            });
        });
        if self.posts.takes_blend() {
            ui.checkbox(&mut self.output.blend, crate::i18n::tr("Corner tolerance for LinuxCNC (G64 P)")).on_hover_text(crate::i18n::tr(
                "Without it, LinuxCNC may round corners as far as it likes to keep its speed. Burin's own extra.",
            ));
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.add_enabled_ui(self.output.blend, |ui| {
                    crate::ui::number(ui, &mut self.output.blend_mm, 50.0);
                    self.output.blend_mm = self.output.blend_mm.clamp(0.001, 1.0);
                    ui.label("mm");
                });
            });
        }
    }
}

/// The title of the machine file form.
/// The form's title. Whether its cross was clicked.
fn save_head(ui: &mut Ui) -> bool {
    crate::ui::head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, Icon::SaveTp, true);
        crate::ui::bold_sized(ui, crate::i18n::tr("Machine file"), 15.0, theme::TEXT());
    })
}
