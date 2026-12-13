//! The windows about crash reports: the list kept on this computer, and the question after a crash.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::crash::{self, CrashState};
use crate::ui::dialog::FitsTheScreen;
use crate::ui::{dialog, theme};
use egui::RichText;

/// What was asked for in the list of crash reports.
#[derive(Default)]
struct ReportsAnswer {
    /// The report to send with a message.
    report_it: Option<crash::Report>,
    /// The file of the report to delete.
    remove: Option<std::path::PathBuf>,
    /// Delete every report.
    remove_all: bool,
}

impl HelpAndKeys {
    /// The list of crash reports, and the one chosen.
    pub(in crate::ui) fn crash_window(&mut self, files: &ProjectFiles, ctx: &egui::Context) {
        if !self.crashes.open {
            return;
        }
        let dir = files.data_dir.as_ref().map(|d| d.join("crashes"));
        let mut reports = dir.as_ref().map_or(Vec::new(), |d| crash::list_in(d));
        crash::mark_seen(&mut reports);
        let mut open = true;
        let mut asked = ReportsAnswer::default();
        dialog::tool_window(ctx, tr("Crash Reports"), "crash-reports", &mut open)
            .resizable(true)
            .default_width(640.0)
            .default_height(420.0)
            .show_fitting(ctx, |ui| asked = self.crashes.crash_reports(ui, &reports));
        if let Some(file) = asked.remove {
            let _ = std::fs::remove_file(file);
        }
        if asked.remove_all {
            for r in &reports {
                let _ = std::fs::remove_file(&r.file);
            }
        }
        self.crashes.open = open;
        if let Some(report) = asked.report_it {
            self.crashes.open = false;
            self.report.open_feedback(ctx, Some(report));
        }
    }
}

impl CrashState {
    /// What the crash reports window holds: the list, the chosen report's text and its buttons.
    fn crash_reports(&mut self, ui: &mut egui::Ui, reports: &[crash::Report]) -> ReportsAnswer {
        let mut asked = ReportsAnswer::default();
        if reports.is_empty() {
            ui.label(RichText::new(tr("No crash reports.")).color(theme::MUTED()));
            return asked;
        }
        ui.label(
            RichText::new(tr("These stay on this computer. Nothing is sent unless you choose to report one."))
                .size(12.0)
                .color(theme::MUTED()),
        );
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("crash-list").max_height(130.0).show(ui, |ui| {
            for (i, r) in reports.iter().enumerate() {
                let times = if r.count > 1 { format!(" (x{})", r.count) } else { String::new() };
                let line = format!("{}{times}  {}", r.last_seen, r.headline());
                if ui.selectable_label(self.chosen == i, line).clicked() {
                    self.chosen = i;
                }
            }
        });
        let chosen = self.chosen.min(reports.len() - 1);
        ui.separator();
        let text = reports[chosen].text();
        egui::ScrollArea::vertical().id_salt("crash-text").max_height(220.0).show(ui, |ui| {
            let mut shown = text.as_str();
            ui.add(egui::TextEdit::multiline(&mut shown).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Report This...")).clicked() {
                asked.report_it = Some(reports[chosen].clone());
            }
            if ui.button(tr("Copy the Text")).clicked() {
                ui.ctx().copy_text(text.clone());
            }
            if ui.button(tr("Delete")).clicked() {
                asked.remove = Some(reports[chosen].file.clone());
            }
            if ui.button(tr("Delete All")).clicked() {
                asked.remove_all = true;
            }
        });
        asked
    }

    /// Once, at the start: how many crash reports haven't been seen, and the unsaved work kept.
    fn look_at_last_time(&mut self, files: &mut ProjectFiles) {
        if !self.checked {
            self.checked = true;
            if let Some(data) = files.data_dir.clone() {
                self.unseen = crash::list_in(&data.join("crashes")).into_iter().filter(|r| !r.seen).count();
                files.unsaved.found = crate::ui::files::recovery::find(&data);
            }
        }
    }

    /// Closed unanswered: the copy stays for next time, and the report in its list.
    fn last_time_left_unanswered(&mut self, files: &mut ProjectFiles) {
        self.unseen = 0;
        files.unsaved.left = files.unsaved.found.take().is_some();
        if let Some(data) = &files.data_dir {
            crash::mark_seen(&mut crash::list_in(&data.join("crashes")));
        }
    }
}

impl App {
    /// Said once at the start, after a crash: what was kept, and what can be got back.
    pub(in crate::ui) fn after_crash_window(&mut self, ctx: &egui::Context) {
        self.help.crashes.look_at_last_time(&mut self.files);
        if self.help.crashes.unseen == 0 && self.files.unsaved.found.is_none() {
            return;
        }
        let mut open = true;
        let (mut see, mut restore, mut forget) = (false, false, false);
        dialog::tool_window(ctx, tr("Last Time"), "after-crash", &mut open).default_width(420.0).show_fitting(ctx, |ui| {
            if self.help.crashes.unseen > 0 {
                ui.label(tr("Burin didn't close normally last time. A report is on this computer, and nothing has been sent."));
                ui.add_space(4.0);
                if ui.button(tr("See the Report...")).clicked() {
                    see = true;
                }
                ui.add_space(8.0);
            }
            if let Some(found) = &self.files.unsaved.found {
                ui.label(tf!("Work that wasn't saved was kept automatically at {} (universal time).", found.saved_at));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("Get It Back")).clicked() {
                        restore = true;
                    }
                    if ui.button(tr("Delete It")).clicked() {
                        forget = true;
                    }
                });
            }
        });
        if see {
            self.help.crashes.open = true;
            self.help.crashes.unseen = 0;
        }
        self.answer_about_unsaved_work(restore, forget);
        if !open {
            self.help.crashes.last_time_left_unanswered(&mut self.files);
        }
    }

    /// The unsaved work kept last time is got back, or its copy deleted, as answered.
    fn answer_about_unsaved_work(&mut self, restore: bool, forget: bool) {
        if restore {
            if let Some(found) = self.files.unsaved.found.take() {
                if let Err(why) = self.restore_recovery(&found) {
                    self.work.notices.message = Some(why);
                }
            }
        }
        if forget {
            if let (Some(data), Some(_)) = (self.files.data_dir.clone(), self.files.unsaved.found.take()) {
                crate::ui::files::recovery::remove(&data);
            }
        }
    }
}
