//! The window that starts a machine file again from a chosen line.

use crate::cam::toolpath::{self};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme::MUTED;
use egui::RichText;

/// Writing the machine file from a toolpath's cut on, after a stop.
pub struct ResumeState {
    /// Writing the machine file from a toolpath's cut on, after a stop: toolpath, cut from 0.
    pub from: Option<(usize, usize)>,
    pub open: bool,
    pub choice: (usize, usize),
}

impl Default for ResumeState {
    fn default() -> Self {
        ResumeState { from: None, open: false, choice: (0, 1) }
    }
}

impl Machining {
    /// After a stop: a file from one cut of a toolpath on, then the toolpaths after it.
    pub(crate) fn resume_window(&mut self, work: &mut Work, model3d: &mut Model3d, ctx: &egui::Context) {
        if !self.machine_files.resume.open {
            return;
        }
        let mut open = true;
        let mut save = false;
        let (mut index, mut cut) = self.machine_files.resume.choice;
        let visible: Vec<usize> = (0..work.doc.toolpaths.len())
            .filter(|i| work.doc.toolpaths[*i].visible && !work.doc.toolpaths[*i].moves().is_empty())
            .collect();
        if !visible.contains(&index) {
            index = visible.first().copied().unwrap_or(0);
        }
        dialog::tool_window(ctx, tr("Start Again From a Cut"), "resume", &mut open).default_width(420.0).show_fitting(ctx, |ui| {
            ui.label(
                RichText::new(tr(
                    "After a stop, write a file that starts from one of a toolpath's cuts, then goes on with the toolpaths after it.",
                ))
                .color(MUTED()),
            );
            let Some(tp) = work.doc.toolpaths.get(index) else {
                ui.label(tr("No Toolpaths"));
                return;
            };
            egui::ComboBox::from_id_salt("resume-toolpath").selected_text(tp.op.name.clone()).width(260.0).show_ui(ui, |ui| {
                for i in &visible {
                    ui.selectable_value(&mut index, *i, work.doc.toolpaths[*i].op.name.clone());
                }
            });
            let cuts = toolpath::cuts_of(work.doc.toolpaths[index].moves(), 0);
            cut = cut.clamp(1, cuts.len().max(1));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr_in("one of the cuts of a toolpath", "Cut"));
                ui.add(egui::DragValue::new(&mut cut).range(1..=cuts.len().max(1)));
                ui.label(tf!("of {}", cuts.len()));
            });
            if let Some(c) = cuts.get(cut - 1) {
                let deepest = c.moves.iter().map(|m| m.p[2]).fold(f64::MAX, f64::min);
                ui.label(tf!(
                    "It starts at X {} Y {}, down to {}.",
                    toolpath::trim(c.moves[0].p[0]),
                    toolpath::trim(c.moves[0].p[1]),
                    toolpath::trim(-deepest)
                ));
            }
            ui.add_space(6.0);
            if ui.button(tr("Save From Here...")).clicked() {
                save = true;
            }
        });
        self.machine_files.resume.choice = (index, cut);
        if save {
            self.machine_files.resume.from = Some((index, cut - 1));
            self.save_gcode_dialog(work, model3d);
            if !self.checks.open {
                self.machine_files.resume.from = None;
            }
        }
        self.machine_files.resume.open = open;
    }
}
