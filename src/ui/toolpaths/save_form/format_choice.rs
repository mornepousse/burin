//! Choosing the machine or the file format in the save form, and adding post processor files.

use crate::cam::toolpath::POSTS;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use egui::{RichText, Ui};

impl Machining {
    /// Which machine the file is for: a post processor chosen straight away, or one of the CNC machines.
    /// Says whether a CNC machine is in use.
    pub(super) fn save_machine_pick(&mut self, notices: &mut Notices, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::Doc, crate::i18n::tr("For which machine"));
        // Either a post processor chosen straight away, or one of the CNC machines, which
        // brings its own.
        let by_machine = self.machine_files.machines.chosen.is_some() || self.machine_files.machines.picking;
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::SaveTp)), crate::i18n::tr("A post processor")),
                (Some(crate::ui::Pic::Icon(Icon::Machine)), crate::i18n::tr("A CNC machine")),
            ],
            usize::from(by_machine),
        ) {
            if k == 0 {
                self.machine_files.machines.picking = false;
                if self.machine_files.machines.chosen.take().is_some() {
                    self.machine_files.machines.remember();
                }
            } else {
                self.machine_files.machines.picking = true;
                if self.machine_files.machines.chosen.is_none() && !self.machine_files.machines.list.is_empty() {
                    self.machine_files.use_machine(
                        notices,
                        self.machine_files.machines.edit.filter(|i| *i < self.machine_files.machines.list.len()).unwrap_or(0),
                    );
                }
            }
        }
        let by_machine = self.machine_files.machines.chosen.is_some() || self.machine_files.machines.picking;
        self.machine_files.posts.index = self.machine_files.posts.index.min(self.machine_files.posts.count() - 1);
        if !by_machine {
            self.machine_files.save_post_choice(ui);
        } else if self.machine_files.machines.list.is_empty() {
            note(ui, crate::i18n::tr("No CNC machine yet: add yours in the CNC machines tab."));
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.machine_files.machines.open_machine_setup();
            }
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("CNC machines...")).clicked() {
                self.right = RightMode::Machines;
            }
        } else {
            self.machine_files.save_machine_choice(notices, ui);
        }
        by_machine
    }
}

impl MachineFiles {
    /// The list of post processors, with the ones used lately first.
    fn save_post_choice(&mut self, ui: &mut Ui) {
        let before = self.posts.index;
        let picked = self.post_combo(ui);
        self.find_machine_hint(ui);
        if picked || self.posts.index != before {
            self.posts.never_chosen = false;
            self.posts.note_recent();
            self.posts.remember();
            // Files for some machines use arcs; it can still be turned off below.
            if self.posts.prefers_arcs() {
                self.output.arcs = true;
            }
        }
    }

    /// The drop-down of post processors. Says whether one was clicked.
    fn post_combo(&mut self, ui: &mut Ui) -> bool {
        // Burin's own formats, those that come with it as files, then the person's files.
        let rows: Vec<(usize, String, bool)> =
            self.posts.order().into_iter().map(|i| (i, self.posts.name(i), self.posts.is_loaded(i))).collect();
        let recent: Vec<(usize, String)> = self.posts.recent_places().into_iter().map(|i| (i, self.posts.name(i))).collect();
        // The very first time, none is shown chosen: a file for the wrong machine can harm it.
        let whole = if self.posts.never_chosen {
            crate::i18n::tr("Choose your machine's format").to_string()
        } else {
            self.posts.name(self.posts.index)
        };
        let shown = if self.posts.never_chosen { RichText::new(&whole).color(theme::MUTED()) } else { RichText::new(&whole) };
        let mut picked = false;
        // Cut short with three dots in a narrow panel, and whole under the pointer.
        let list = egui::ComboBox::from_id_salt("post").selected_text(shown).width(ui.available_width() - 8.0).truncate();
        let list = list.show_ui(ui, |ui| {
            // The ones chosen last first, then the whole list.
            if !recent.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Used lately")).size(11.0).color(theme::MUTED()));
                for (i, name) in &recent {
                    picked |= ui.selectable_value(&mut self.posts.index, *i, name.as_str()).clicked();
                }
                ui.separator();
            }
            let mut group = 0;
            for (i, name, loaded) in &rows {
                let now = if *i < POSTS.len() {
                    0
                } else if *loaded {
                    2
                } else {
                    1
                };
                if now != group {
                    ui.separator();
                    group = now;
                }
                picked |= ui.selectable_value(&mut self.posts.index, *i, name.as_str()).clicked();
            }
        });
        list.response.on_hover_text(whole);
        picked
    }

    /// Until a format is chosen: why none is shown chosen, and the way to the machines.
    fn find_machine_hint(&mut self, ui: &mut Ui) {
        if self.posts.never_chosen {
            let wording = crate::i18n::tr(
                "Pick the format your machine reads before the first file: Burin doesn't \
                choose one for you, and remembers yours for next time.",
            );
            crate::ui::explain(ui, crate::ui::Pic::Icon(Icon::SaveTp), wording);
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.machines.open_machine_setup();
            }
        }
    }

    /// The list of the CNC machines.
    fn save_machine_choice(&mut self, notices: &mut Notices, ui: &mut Ui) {
        let names: Vec<String> = self.machines.list.iter().map(|m| m.name.clone()).collect();
        let mut pick = self.machines.chosen;
        let shown = pick.and_then(|i| names.get(i).cloned()).unwrap_or_else(|| crate::i18n::tr("Choose a machine").to_string());
        let list = egui::ComboBox::from_id_salt("save-machine").selected_text(shown.as_str()).width(ui.available_width() - 8.0).truncate();
        let list = list.show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(&mut pick, Some(i), name.as_str());
            }
        });
        list.response.on_hover_text(shown);
        if let Some(i) = pick.filter(|i| Some(*i) != self.machines.chosen) {
            self.use_machine(notices, i);
        }
    }

    /// What the chosen format writes, in a few lines.
    pub(super) fn save_format_notes(&self, work: &Work, ui: &mut Ui) {
        // The machine in use: the post processor it writes with and what it finds past it.
        if self.machines.in_use().is_some() {
            // What goes in this file: all visible, or the selected toolpath.
            let problems = self.machines.problems(&work.doc, if self.output.one_file { None } else { work.selection.toolpath }).len();
            let mut line = tf!("Written with {}.", self.posts.name(self.posts.index));
            if problems > 0 {
                line = tf!("{} Past the machine: {} (see CNC machines).", line, problems);
            }
            note(ui, &line);
        }
        if let Some(def) = self.posts.def(self.posts.index) {
            let unit = match def.metric {
                Some(true) => crate::i18n::tr("millimetres").to_string(),
                Some(false) => crate::i18n::tr("inches").to_string(),
                None => tf!("the job's unit ({})", work.doc.job.unit()),
            };
            let mut lines = vec![
                tf!("Writes .{} files in {unit}.", def.extension),
                if !self.output.arcs {
                    crate::i18n::tr("Arcs are written as short straight lines.")
                } else if def.can_write_arcs() {
                    crate::i18n::tr("Curves are written as arcs (G2 / G3).")
                } else {
                    crate::i18n::tr("This file doesn't say how to write arcs, so curves stay short straight lines.")
                }
                .to_string(),
            ];
            lines.extend(def.notes.iter().cloned());
            if def.proven {
                lines.push(crate::i18n::tr("Laid out like files this machine already runs.").to_string());
            } else if !self.posts.is_loaded(self.posts.index) {
                lines.push(
                    crate::i18n::tr(
                        "Comes with Burin, written from the controller's documentation: try the first file in the air above the material.",
                    )
                    .to_string(),
                );
            }
            for line in &lines {
                note(ui, line);
            }
        }
    }

    /// Loading post processor files belongs to choosing one; a machine brings its own.
    pub(super) fn save_post_files(&mut self, notices: &mut Notices, ui: &mut Ui, by_machine: bool) {
        if !by_machine {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::ui::worded_button(ui, true, Icon::Open, crate::i18n::tr("Add .pp files...")).clicked() {
                    if let Some(files) =
                        crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp", "PP"]).pick_files()
                    {
                        self.report_loaded_posts(notices, files);
                    }
                }
                if crate::ui::worded_button(ui, true, Icon::Folder, crate::i18n::tr("Add a folder...")).clicked() {
                    if let Some(dir) = crate::platform::FileDialog::new().pick_folder() {
                        let files = PostsState::files_in(&dir);
                        self.report_loaded_posts(notices, files);
                    }
                }
                // One that comes with Burin can be saved as a file to adapt, which then joins the list.
                if self.posts.def(self.posts.index).is_some()
                    && !self.posts.is_loaded(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Save, crate::i18n::tr("Save a copy to adapt..."))
                        .on_hover_text(crate::i18n::tr("Writes this post processor as a .pp file you can edit, and adds it to the list."))
                        .clicked()
                {
                    self.save_post_copy(notices);
                }
                if self.posts.is_loaded(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove this post processor")).clicked()
                {
                    self.posts.remove_selected();
                }
            });
        }
    }

    /// Loads post processor files and says plainly how it went.
    /// Writes the post processor that comes with Burin, chosen in the list, as a file of the
    /// person's own under another name, and loads it.
    fn save_post_copy(&mut self, notices: &mut Notices) {
        let name = self.posts.name(self.posts.index);
        let Some(text) = crate::cam::postp::library::text_of(&name) else { return };
        let ext = self.posts.extension(self.posts.index);
        let file_name = format!("{}.pp", name.split(" (").next().unwrap_or("post").replace([' ', '/'], "-"));
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp"]).set_file_name(&file_name).save_file()
        else {
            return;
        };
        // Its own name, so the list tells it from the one it was copied from.
        let own = tf!("{} (copy)", name.replace(&format!(" (*.{ext})"), ""));
        let text = crate::cam::postp::library::renamed(text, &format!("{own} (*.{ext})"));
        if let Err(e) = crate::platform::write(&path, text) {
            notices.message = Some(tf!("Could not write {}: {e}", path.display()));
            return;
        }
        self.report_loaded_posts(notices, vec![path]);
    }

    pub(crate) fn report_loaded_posts(&mut self, notices: &mut Notices, files: Vec<std::path::PathBuf>) {
        if files.is_empty() {
            notices.message = Some(crate::i18n::tr("That folder has no .pp files.").into());
            return;
        }
        let first_new = POSTS.len() + self.posts.loaded.len();
        let (added, failed) = self.posts.load(files);
        // Chosen at once, unless a CNC machine is in use: it keeps writing with its own.
        if added > 0 && self.machines.in_use().is_none() {
            self.posts.index = first_new;
            self.posts.never_chosen = false;
            self.posts.remember();
        }
        notices.status = tn!(added, "Loaded {added} post processor.", "Loaded {added} post processors.");
        if !failed.is_empty() {
            notices.message = Some(tn!(
                added,
                "Loaded {added}. These couldn't be read:\n{}",
                "Loaded {added}. These couldn't be read:\n{}",
                failed.join("\n")
            ));
        }
    }
}
