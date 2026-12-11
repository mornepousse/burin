//! The window that lists what the checks found.

use super::check_all;
use super::Level;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog;
use egui::RichText;

/// The look over the toolpaths before cutting.
#[derive(Default)]
pub struct ChecksState {
    /// The look over the toolpaths before cutting: open, asked for by Save (with which toolpath),
    /// and passed for this one save.
    pub open: bool,
    pub for_save: Option<Option<usize>>,
    pub accepted: bool,
}

impl App {
    pub(crate) fn checks_window(&mut self, ctx: &egui::Context) {
        if !self.machining.checks.open {
            return;
        }
        let findings = check_all(self, self.machining.checks.for_save.flatten());
        let mut open = true;
        let mut save_anyway = false;
        dialog::tool_window(ctx, tr("Check Before Cutting"), "checks", &mut open).resizable(true).default_width(560.0).show(ctx, |ui| {
            if findings.is_empty() {
                ui.label(tr("Nothing found. This doesn't replace a dry run above the material."));
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for f in &findings {
                    let (mark, colour) = match f.level {
                        Level::Danger => (tr("Danger"), crate::ui::theme::ERROR),
                        Level::Check => (tr("Check"), crate::ui::theme::WARNING),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(mark).strong().color(colour));
                        ui.label(RichText::new(&f.toolpath).strong());
                        ui.label(&f.text);
                    });
                    ui.add_space(2.0);
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("Burin can't see clamps, the holder's shape or how the material is held: check those yourself."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
            if self.machining.checks.for_save.is_some() {
                ui.add_space(6.0);
                if ui.button(tr("Save Anyway")).clicked() {
                    save_anyway = true;
                }
            }
        });
        if save_anyway {
            self.machining.checks.open = false;
            self.machining.checks.accepted = true;
            self.machining.checks.for_save = None;
            self.save_gcode_dialog();
            self.machining.checks.accepted = false;
            self.machining.resume.from = None;
            return;
        }
        if !open {
            self.machining.checks.for_save = None;
            self.machining.resume.from = None;
        }
        self.machining.checks.open = open;
    }
}
