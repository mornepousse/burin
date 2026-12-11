//! CNC machines: each one's name, the post processor its files are written with, how far it
//! travels, its speeds, its acceleration, its spindle and whether it changes tools by itself. The
//! machine in use picks the post processor, checks the job against what the machine can do, and
//! makes the machining time follow its speeds and acceleration. Kept for this computer, with the
//! post processors, not in the jobs; they can be written to a file and read back.

use crate::i18n::tr;
use crate::project::{profile_problems, MachineProfile};
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use egui::Color32;
use egui::{RichText, Ui};

mod machines_state;
#[cfg(test)]
mod tests;

pub use machines_state::MachinesState;

impl App {
    /// The machine form being edited (its place in the list).
    fn machine_editing(&self) -> Option<usize> {
        self.machining.machines.edit.filter(|i| *i < self.machining.machines.list.len())
    }

    pub(super) fn machines_panel(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(width - 26.0);
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    crate::ui::icons::paint(ui.painter(), r, Icon::Machine, true);
                    crate::ui::bold_sized(ui, tr("CNC machines"), 15.0, theme::TEXT());
                });
                ui.label(RichText::new(tr("Each machine keeps its post processor, its size, its speeds and its acceleration. The one in use writes the files, checks the job and gives the machining time.")).size(12.0).color(theme::MUTED()));
                self.machine_list(ui);
                if let Some(i) = self.machine_editing() {
                    ui.separator();
                    self.machine_form(ui, i);
                }
                ui.separator();
                self.machine_checks(ui);
            });
        });
    }

    fn machine_list(&mut self, ui: &mut Ui) {
        crate::ui::card(ui, |ui| {
            if self.machining.machines.list.is_empty() {
                ui.label(
                    RichText::new(tr("No machine yet. Add yours: its post processor and what it can do.")).size(12.0).color(theme::MUTED()),
                );
            }
            let mut pick = None;
            for (i, m) in self.machining.machines.list.iter().enumerate() {
                let in_use = self.machining.machines.chosen == Some(i);
                let editing = self.machining.machines.edit == Some(i);
                ui.horizontal(|ui| {
                    let text = if in_use { RichText::new(&m.name).strong().color(theme::ACCENT) } else { RichText::new(&m.name) };
                    if ui.selectable_label(editing, text).clicked() {
                        pick = Some(i);
                    }
                    if in_use {
                        ui.label(RichText::new(tr("in use")).size(11.0).color(theme::ACCENT));
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {} × {} × {} mm",
                        m.post,
                        crate::cam::toolpath::trim(m.travel[0]),
                        crate::cam::toolpath::trim(m.travel[1]),
                        crate::cam::toolpath::trim(m.travel[2])
                    ))
                    .size(11.0)
                    .color(theme::MUTED()),
                );
            }
            if let Some(i) = pick {
                self.machining.machines.edit = Some(i);
            }
            self.machine_buttons(ui);
            self.machine_file_buttons(ui);
        });
    }

    /// Finding, adding, copying and deleting a machine.
    fn machine_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if crate::ui::worded_button(ui, true, Icon::Machine, tr("Find my machine..."))
                .on_hover_text(tr(
                    "Picks yours among the common machines, with its size, its speeds and the files it reads. Burin's own extra.",
                ))
                .clicked()
            {
                self.open_machine_setup();
            }
            if crate::ui::worded_button(ui, true, Icon::New, tr("Add a machine")).clicked() {
                let post = self.machining.posts.name(self.machining.posts.index);
                let name = (1..100)
                    .map(|n| tf!("Machine {}", n))
                    .find(|n| !self.machining.machines.list.iter().any(|m| m.name == *n))
                    .unwrap_or_else(|| tr("Machine").into());
                self.machining.machines.list.push(MachineProfile::new(&name, &post));
                self.machining.machines.edit = Some(self.machining.machines.list.len() - 1);
                self.machining.machines.remember();
            }
            if let Some(i) = self.machine_editing() {
                if crate::ui::worded_button(ui, true, Icon::Duplicate, tr("Duplicate")).clicked() {
                    let mut m = self.machining.machines.list[i].clone();
                    m.name = self.machining.machines.unused_name(&tf!("{} (copy)", m.name));
                    self.machining.machines.list.push(m);
                    self.machining.machines.edit = Some(self.machining.machines.list.len() - 1);
                    self.machining.machines.remember();
                }
                if crate::ui::worded_button(ui, true, Icon::Trash, tr("Delete")).clicked() {
                    self.machining.machines.list.remove(i);
                    self.machining.machines.chosen = match self.machining.machines.chosen {
                        Some(c) if c == i => None,
                        Some(c) if c > i => Some(c - 1),
                        other => other,
                    };
                    self.machining.machines.edit = None;
                    self.machining.machines.remember();
                }
            }
        });
    }

    /// The machines read from a file, or written to one.
    fn machine_file_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if crate::ui::worded_button(ui, true, Icon::Import, tr("Import...")).clicked() {
                if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Machines"), &["json"]).pick_file() {
                    match crate::platform::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|t| serde_json::from_str::<Vec<MachineProfile>>(&t).map_err(|e| e.to_string()))
                    {
                        Ok(list) => {
                            let n = list.len();
                            // One of the same name is replaced; the one in use takes its new post processor.
                            for m in list {
                                match self.machining.machines.list.iter_mut().find(|x| x.name == m.name) {
                                    Some(x) => *x = m,
                                    None => self.machining.machines.list.push(m),
                                }
                            }
                            if let Some(c) = self.machining.machines.chosen {
                                self.machining.use_machine(&mut self.work.notices, c);
                            }
                            self.machining.machines.remember();
                            self.work.notices.status = tn!(n, "{} machine read.", "{} machines read.", n);
                        }
                        Err(e) => self.work.notices.message = Some(tf!("Could not read {}: {e}", path.display())),
                    }
                }
            }
            if crate::ui::worded_button(ui, !self.machining.machines.list.is_empty(), Icon::Export, tr("Export...")).clicked() {
                if let Some(path) =
                    crate::platform::FileDialog::new().add_filter(tr("Machines"), &["json"]).set_file_name("machines.json").save_file()
                {
                    let text = serde_json::to_string_pretty(&self.machining.machines.list).unwrap_or_default();
                    if let Err(e) = crate::platform::write(&path, text) {
                        self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display()));
                    }
                }
            }
        });
    }

    fn machine_form(&mut self, ui: &mut Ui, i: usize) {
        let posts: Vec<String> = self.machining.posts.order().into_iter().map(|k| self.machining.posts.name(k)).collect();
        let mut m = self.machining.machines.list[i].clone();
        crate::ui::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(180.0));
            });
            // Machines are found again by their name: each needs its own.
            if m.name.trim().is_empty() || self.machining.machines.list.iter().enumerate().any(|(k, o)| k != i && o.name == m.name) {
                ui.label(
                    RichText::new(tr("Give this machine a name of its own: machines are found again by their name."))
                        .size(11.5)
                        .color(theme::WARNING),
                );
            }
            self.machine_post_fields(ui, &mut m, &posts);
            machine_numbers(ui, &mut m);
            for said in profile_problems(&m) {
                ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
            }
            let in_use = self.machining.machines.chosen == Some(i);
            ui.add_enabled_ui(!in_use, |ui| {
                if crate::ui::primary(ui, if in_use { tr("In use") } else { tr("Use this machine") }, 150.0).clicked() {
                    self.machining.machines.list[i] = m.clone();
                    self.machining.use_machine(&mut self.work.notices, i);
                }
            });
        });
        self.keep_machine_form(i, m);
    }

    /// The machine's post processor, chosen in the list or added from files.
    fn machine_post_fields(&mut self, ui: &mut Ui, m: &mut MachineProfile, posts: &[String]) {
        crate::ui::icon_caps(ui, Icon::SaveTp, tr("Post processor"));
        egui::ComboBox::from_id_salt("machine-post").selected_text(m.post.clone()).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
            for p in posts {
                ui.selectable_value(&mut m.post, p.clone(), p);
            }
        });
        if crate::ui::worded_button(ui, true, Icon::Open, tr("Add .pp files..."))
            .on_hover_text(tr("Post processor files for this machine; they join the list in Machine files too."))
            .clicked()
        {
            if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp", "PP"]).pick_files() {
                // The machine being edited takes the first one loaded; the one in use, if
                // another, keeps writing with its own.
                let (before, first_new) =
                    (self.machining.posts.index, crate::cam::toolpath::POSTS.len() + self.machining.posts.loaded.len());
                self.report_loaded_posts(files);
                if self.machining.posts.is_loaded(first_new) {
                    m.post = self.machining.posts.name(first_new);
                }
                if self.machining.machines.in_use().is_some() {
                    self.machining.posts.index = before;
                }
            }
        }
    }

    /// The form's numbers, none below zero, go back to the machine when they changed.
    fn keep_machine_form(&mut self, i: usize, mut m: MachineProfile) {
        for v in m.travel.iter_mut().chain([&mut m.rapid, &mut m.max_feed, &mut m.accel]).chain(m.spindle.iter_mut()) {
            *v = v.max(0.0);
        }
        if m != self.machining.machines.list[i] {
            let post_changed = m.post != self.machining.machines.list[i].post;
            self.machining.machines.list[i] = m;
            if post_changed && self.machining.machines.chosen == Some(i) {
                self.machining.use_machine(&mut self.work.notices, i);
            }
            self.machining.machines.remember();
        }
    }

    /// What the machine in use says about the job: all fine, or what's past it.
    fn machine_checks(&mut self, ui: &mut Ui) {
        let Some(m) = self.machining.machines.in_use().cloned() else {
            ui.label(
                RichText::new(tr(
                    "No machine in use: the files take the post processor chosen in Machine files, and the time is the usual estimate.",
                ))
                .size(12.0)
                .color(theme::MUTED()),
            );
            return;
        };
        if crate::ui::worded_button(ui, true, Icon::SaveTp, tr("Choose a post processor instead"))
            .on_hover_text(tr(
                "No machine in use: the files take the post processor chosen in Machine files, and the time is the usual estimate.",
            ))
            .clicked()
        {
            self.machining.machines.chosen = None;
            self.machining.machines.picking = false;
            self.machining.machines.remember();
            return;
        }
        crate::ui::icon_caps(ui, Icon::Validate, &tf!("This job on {}", m.name));
        let problems = self.machine_problems(None);
        if problems.is_empty() {
            ui.label(
                RichText::new(tr("The job and its visible toolpaths fit this machine.")).size(12.0).color(Color32::from_rgb(120, 214, 140)),
            );
        }
        for p in problems {
            ui.label(RichText::new(format!("• {p}")).size(12.0).color(theme::WARNING));
        }
    }
}

/// The machine's travel, speeds, spindle and notes.
fn machine_numbers(ui: &mut Ui, m: &mut MachineProfile) {
    crate::ui::icon_caps(ui, Icon::Measure, tr("Travel"));
    ui.horizontal(|ui| {
        crate::ui::labelled(ui, "X", 12.0, &mut m.travel[0], 54.0, "");
        crate::ui::labelled(ui, "Y", 12.0, &mut m.travel[1], 54.0, "");
        crate::ui::labelled(ui, "Z", 12.0, &mut m.travel[2], 46.0, "mm");
    });
    crate::ui::icon_caps(ui, Icon::Clock, tr("Speeds"));
    crate::ui::labelled(ui, tr("Fast moves"), 120.0, &mut m.rapid, 60.0, "mm/min");
    crate::ui::labelled(ui, tr("Fastest cut"), 120.0, &mut m.max_feed, 60.0, "mm/min");
    crate::ui::labelled(ui, tr("Acceleration"), 120.0, &mut m.accel, 60.0, "mm/s²");
    crate::ui::icon_caps(ui, Icon::Tools, tr("Spindle and tools"));
    ui.horizontal(|ui| {
        crate::ui::labelled(ui, tr("From"), 30.0, &mut m.spindle[0], 56.0, "");
        crate::ui::labelled(ui, tr("to"), 16.0, &mut m.spindle[1], 56.0, tr("rpm"));
    });
    ui.checkbox(&mut m.tool_changer, tr("Changes tools by itself"));
    ui.label(tr("Notes"));
    ui.add(egui::TextEdit::multiline(&mut m.notes).desired_rows(2).desired_width(f32::INFINITY));
    ui.label(RichText::new(tr("0 where you don't know: it isn't checked then.")).size(11.0).color(theme::MUTED()));
}
