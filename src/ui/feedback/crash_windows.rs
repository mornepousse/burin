//! The windows about crash reports: the list kept on this computer, and the question after a crash.

use super::*;
use crate::i18n::tr;
use crate::ui::crash::{self};
use crate::ui::dialog;
use crate::ui::theme;
use egui::RichText;

impl App {
    /// The list of crash reports, and the one chosen.
    pub(in crate::ui) fn crash_window(&mut self, ctx: &egui::Context) {
        if !self.crashes.open {
            return;
        }
        let dir = self.data_dir.as_ref().map(|d| d.join("crashes"));
        let mut reports = dir.as_ref().map_or(Vec::new(), |d| crash::list_in(d));
        crash::mark_seen(&mut reports);
        let mut open = true;
        let mut report_it = None;
        let mut remove = None;
        let mut remove_all = false;
        dialog::tool_window(ctx, tr("Crash Reports"), "crash-reports", &mut open)
            .resizable(true)
            .default_width(640.0)
            .default_height(420.0)
            .show(ctx, |ui| {
                if reports.is_empty() {
                    ui.label(RichText::new(tr("No crash reports.")).color(theme::MUTED()));
                    return;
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
                        if ui.selectable_label(self.crashes.chosen == i, line).clicked() {
                            self.crashes.chosen = i;
                        }
                    }
                });
                let chosen = self.crashes.chosen.min(reports.len() - 1);
                ui.separator();
                let text = reports[chosen].text();
                egui::ScrollArea::vertical().id_salt("crash-text").max_height(220.0).show(ui, |ui| {
                    let mut shown = text.as_str();
                    ui.add(egui::TextEdit::multiline(&mut shown).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Report This...")).clicked() {
                        report_it = Some(reports[chosen].clone());
                    }
                    if ui.button(tr("Copy the Text")).clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                    if ui.button(tr("Delete")).clicked() {
                        remove = Some(reports[chosen].file.clone());
                    }
                    if ui.button(tr("Delete All")).clicked() {
                        remove_all = true;
                    }
                });
            });
        if let Some(file) = remove {
            let _ = std::fs::remove_file(file);
        }
        if remove_all {
            for r in &reports {
                let _ = std::fs::remove_file(&r.file);
            }
        }
        self.crashes.open = open;
        if let Some(report) = report_it {
            self.crashes.open = false;
            self.open_feedback(ctx, Some(report));
        }
    }

    /// Said once at the start, after a crash: what was kept, and what can be got back.
    pub(in crate::ui) fn after_crash_window(&mut self, ctx: &egui::Context) {
        if !self.crashes.checked {
            self.crashes.checked = true;
            if let Some(data) = self.data_dir.clone() {
                self.crashes.unseen = crash::list_in(&data.join("crashes")).into_iter().filter(|r| !r.seen).count();
                self.unsaved.found = crate::ui::files::recovery::find(&data);
            }
        }
        if self.crashes.unseen == 0 && self.unsaved.found.is_none() {
            return;
        }
        let mut open = true;
        let (mut see, mut restore, mut forget) = (false, false, false);
        dialog::tool_window(ctx, tr("Last Time"), "after-crash", &mut open).default_width(420.0).show(ctx, |ui| {
            if self.crashes.unseen > 0 {
                ui.label(tr("Burin didn't close normally last time. A report is on this computer, and nothing has been sent."));
                ui.add_space(4.0);
                if ui.button(tr("See the Report...")).clicked() {
                    see = true;
                }
                ui.add_space(8.0);
            }
            if let Some(found) = &self.unsaved.found {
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
            self.crashes.open = true;
            self.crashes.unseen = 0;
        }
        if restore {
            if let Some(found) = self.unsaved.found.take() {
                if let Err(why) = self.restore_recovery(&found) {
                    self.message = Some(why);
                }
            }
        }
        if forget {
            if let (Some(data), Some(_)) = (self.data_dir.clone(), self.unsaved.found.take()) {
                crate::ui::files::recovery::remove(&data);
            }
        }
        if !open {
            // Closed unanswered: the copy stays for next time, and the report in its list.
            self.crashes.unseen = 0;
            self.unsaved.left = self.unsaved.found.take().is_some();
            if let Some(data) = &self.data_dir {
                crash::mark_seen(&mut crash::list_in(&data.join("crashes")));
            }
        }
    }
}
