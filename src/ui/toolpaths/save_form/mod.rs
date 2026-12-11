//! The save form for machine files: choosing the machine and post, the files it makes, and writing them.

use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::wide;
use egui::{vec2, RichText, Ui};

mod format_choice;
mod writing;

impl App {
    pub(super) fn save_form(&mut self, ui: &mut Ui) {
        // Burin's own layout: what goes in, for which machine, a few options, then one button.
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            save_head(ui);
            let has_rows = self.save_inputs(ui);
            let by_machine = self.machining.save_machine_pick(&mut self.work.notices, ui);
            self.machining.save_format_notes(&self.work, ui);
            self.machining.save_post_files(&mut self.work.notices, ui, by_machine);
            self.save_options(ui);
            self.save_buttons(ui, has_rows);
        });
    }

    /// What goes in the file: the toolpaths chosen, the piece, and the list of what will be written. Says whether the list has anything.
    fn save_inputs(&mut self, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("What goes in"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::TpProfile)), crate::i18n::tr("Selected toolpath")),
                (Some(crate::ui::Pic::Icon(Icon::Eye)), crate::i18n::tr("All visible")),
            ],
            usize::from(self.machining.output.one_file),
        ) {
            self.machining.output.one_file = k == 1;
        }
        self.piece_chooser(ui);
        let rows: Vec<(String, [u8; 3])> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| if self.machining.output.one_file { t.visible } else { self.work.selection.toolpath == Some(*i) })
            .filter(|(_, t)| {
                self.machining
                    .save_piece
                    .is_none_or(|piece| self.work.doc.vectors.iter().any(|v| v.piece == Some(piece) && t.op.source.contains(&v.id)))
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
        ui.checkbox(&mut self.machining.output.arcs, crate::i18n::tr("Write curves as arcs (G2 / G3)"))
            .on_hover_text(crate::i18n::tr("Smaller files and smoother curves. Try it in the air on your machine first."));
        ui.checkbox(&mut self.machining.output.corner_slow, crate::i18n::tr("Slow down in tight corners")).on_hover_text(crate::i18n::tr(
            "Near a sharp turn the cutter takes a wider bite; other CAM programs lower the rate there. Burin's own extra.",
        ));
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.add_enabled_ui(self.machining.output.corner_slow, |ui| {
                let mut pct = self.machining.output.corner_share * 100.0;
                crate::ui::number(ui, &mut pct, 40.0);
                self.machining.output.corner_share = (pct / 100.0).clamp(0.05, 1.0);
                ui.label("%");
            });
        });
        if self.machining.posts.takes_blend() {
            ui.checkbox(&mut self.machining.output.blend, crate::i18n::tr("Corner tolerance for LinuxCNC (G64 P)")).on_hover_text(
                crate::i18n::tr("Without it, LinuxCNC may round corners as far as it likes to keep its speed. Burin's own extra."),
            );
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.add_enabled_ui(self.machining.output.blend, |ui| {
                    crate::ui::number(ui, &mut self.machining.output.blend_mm, 50.0);
                    self.machining.output.blend_mm = self.machining.output.blend_mm.clamp(0.001, 1.0);
                    ui.label("mm");
                });
            });
        }
    }

    /// The buttons that write the files, and Close.
    fn save_buttons(&mut self, ui: &mut Ui, has_rows: bool) {
        ui.add_space(theme::GAP_SECTION);
        // Nothing is written for a machine nobody chose.
        let for_a_machine = self.machining.machines.in_use().is_some() || !self.machining.posts.never_chosen;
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
            self.save_gcode_dialog();
        }
        // Several tools: a file for each, so no file asks for a tool change.
        if self.work.doc.tool_files().len() > 1 {
            let tooltip = crate::i18n::tr(
                "The visible toolpaths in their list order, a file for each run of them with the same tool: as few files \
                 as there are tool changes, none with a change in it.",
            );
            let label = crate::i18n::tr("One file for each tool...");
            if crate::ui::worded_button(ui, for_a_machine, Icon::Tools, label).on_hover_text(tooltip).clicked() {
                self.save_per_tool_dialog();
            }
        }
        // Several sheets: each one's file at once, with its own material and origin.
        if self.work.doc.sheets().count() > 1
            && crate::ui::worded_button(ui, for_a_machine, Icon::SaveTp, crate::i18n::tr("Save every sheet's file..."))
                .on_hover_text(crate::i18n::tr(
                    "One machine file for each sheet, from its visible toolpaths, each with its own material and origin.",
                ))
                .clicked()
        {
            self.save_all_sheets_dialog();
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.machining.right = RightMode::List;
            }
        });
    }
}

/// The title of the machine file form.
fn save_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, Icon::SaveTp, true);
        crate::ui::bold_sized(ui, crate::i18n::tr("Machine file"), 15.0, theme::TEXT());
    });
}
