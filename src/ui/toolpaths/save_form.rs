//! The save form for machine files: choosing the machine and post, the files it makes, and writing them.

use crate::cam::toolpath::POSTS;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::wide;
use egui::{vec2, RichText, Ui};

/// The title of the machine file form.
fn save_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, Icon::SaveTp, true);
        crate::ui::bold_sized(ui, crate::i18n::tr("Machine file"), 15.0, theme::TEXT());
    });
}

impl App {
    pub fn save_form(&mut self, ui: &mut Ui) {
        // Burin's own layout: what goes in, for which machine, a few options, then one button.
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            save_head(ui);
            let has_rows = self.save_inputs(ui);
            let by_machine = self.save_machine_pick(ui);
            self.save_format_notes(ui);
            self.save_post_files(ui, by_machine);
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
            usize::from(self.output.one_file),
        ) {
            self.output.one_file = k == 1;
        }
        self.piece_chooser(ui);
        let rows: Vec<(String, [u8; 3])> = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| if self.output.one_file { t.visible } else { self.selected_tp == Some(*i) })
            .filter(|(_, t)| {
                self.save_piece.is_none_or(|piece| self.doc.vectors.iter().any(|v| v.piece == Some(piece) && t.op.source.contains(&v.id)))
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

    /// Which machine the file is for: a post processor chosen straight away, or one of the CNC machines.
    /// Says whether a CNC machine is in use.
    fn save_machine_pick(&mut self, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::Doc, crate::i18n::tr("For which machine"));
        // Either a post processor chosen straight away, or one of the CNC machines, which
        // brings its own.
        let by_machine = self.machines.chosen.is_some() || self.machines.picking;
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::SaveTp)), crate::i18n::tr("A post processor")),
                (Some(crate::ui::Pic::Icon(Icon::Machine)), crate::i18n::tr("A CNC machine")),
            ],
            usize::from(by_machine),
        ) {
            if k == 0 {
                self.machines.picking = false;
                if self.machines.chosen.take().is_some() {
                    self.remember_machines();
                }
            } else {
                self.machines.picking = true;
                if self.machines.chosen.is_none() && !self.machines.list.is_empty() {
                    self.use_machine(self.machines.edit.filter(|i| *i < self.machines.list.len()).unwrap_or(0));
                }
            }
        }
        let by_machine = self.machines.chosen.is_some() || self.machines.picking;
        self.posts.index = self.posts.index.min(self.post_count() - 1);
        if !by_machine {
            self.save_post_choice(ui);
        } else if self.machines.list.is_empty() {
            note(ui, crate::i18n::tr("No CNC machine yet: add yours in the CNC machines tab."));
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.open_machine_setup();
            }
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("CNC machines...")).clicked() {
                self.right = RightMode::Machines;
            }
        } else {
            self.save_machine_choice(ui);
        }
        by_machine
    }

    /// The list of post processors, with the ones used lately first.
    fn save_post_choice(&mut self, ui: &mut Ui) {
        let before = self.posts.index;
        // Burin's own formats, those that come with it as files, then the person's files.
        let rows: Vec<(usize, String, bool)> =
            self.post_order().into_iter().map(|i| (i, self.post_name(i), self.is_loaded_post(i))).collect();
        let recent: Vec<(usize, String)> = self.recent_post_places().into_iter().map(|i| (i, self.post_name(i))).collect();
        // The very first time, none is shown chosen: a file for the wrong machine can harm it.
        let shown = if self.posts.never_chosen {
            RichText::new(crate::i18n::tr("Choose your machine's format")).color(theme::MUTED())
        } else {
            RichText::new(self.post_name(self.posts.index))
        };
        let mut picked = false;
        egui::ComboBox::from_id_salt("post").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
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
        if self.posts.never_chosen {
            let wording = crate::i18n::tr(
                "Pick the format your machine reads before the first file: Burin doesn't \
                choose one for you, and remembers yours for next time.",
            );
            crate::ui::explain(ui, crate::ui::Pic::Icon(Icon::SaveTp), wording);
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.open_machine_setup();
            }
        }
        if picked || self.posts.index != before {
            self.posts.never_chosen = false;
            self.note_recent_post();
            self.remember_posts();
            // Files for this machine use arcs; it can still be turned off below.
            if self.is_planetcnc() {
                self.output.arcs = true;
            }
        }
    }

    /// The list of the CNC machines.
    fn save_machine_choice(&mut self, ui: &mut Ui) {
        let names: Vec<String> = self.machines.list.iter().map(|m| m.name.clone()).collect();
        let mut pick = self.machines.chosen;
        let shown = pick.and_then(|i| names.get(i).cloned()).unwrap_or_else(|| crate::i18n::tr("Choose a machine").to_string());
        egui::ComboBox::from_id_salt("save-machine").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(&mut pick, Some(i), name.as_str());
            }
        });
        if let Some(i) = pick.filter(|i| Some(*i) != self.machines.chosen) {
            self.use_machine(i);
        }
    }

    /// What the chosen format writes, in a few lines.
    fn save_format_notes(&mut self, ui: &mut Ui) {
        if self.is_planetcnc() {
            note(ui, crate::i18n::tr("Laid out like your own PlanetCNC file, in millimetres."));
        }
        // The machine in use: the post processor it writes with and what it finds past it.
        if self.machine_in_use().is_some() {
            // What goes in this file: all visible, or the selected toolpath.
            let problems = self.machine_problems(if self.output.one_file { None } else { self.selected_tp }).len();
            let mut line = tf!("Written with {}.", self.post_name(self.posts.index));
            if problems > 0 {
                line = tf!("{} Past the machine: {} (see CNC machines).", line, problems);
            }
            note(ui, &line);
        }
        if let Some(def) = self.post_def(self.posts.index) {
            let unit = match def.metric {
                Some(true) => crate::i18n::tr("millimetres").to_string(),
                Some(false) => crate::i18n::tr("inches").to_string(),
                None => tf!("the job's unit ({})", self.doc.job.unit()),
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
            if !self.is_loaded_post(self.posts.index) {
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
    fn save_post_files(&mut self, ui: &mut Ui, by_machine: bool) {
        if !by_machine {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::ui::worded_button(ui, true, Icon::Open, crate::i18n::tr("Add .pp files...")).clicked() {
                    if let Some(files) =
                        crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp", "PP"]).pick_files()
                    {
                        self.report_loaded_posts(files);
                    }
                }
                if crate::ui::worded_button(ui, true, Icon::Folder, crate::i18n::tr("Add a folder...")).clicked() {
                    if let Some(dir) = crate::platform::FileDialog::new().pick_folder() {
                        let files = App::post_files_in(&dir);
                        self.report_loaded_posts(files);
                    }
                }
                // One that comes with Burin can be saved as a file to adapt, which then joins the list.
                if self.post_def(self.posts.index).is_some()
                    && !self.is_loaded_post(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Save, crate::i18n::tr("Save a copy to adapt..."))
                        .on_hover_text(crate::i18n::tr("Writes this post processor as a .pp file you can edit, and adds it to the list."))
                        .clicked()
                {
                    self.save_post_copy();
                }
                if self.is_loaded_post(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove this post processor")).clicked()
                {
                    self.remove_selected_post();
                }
            });
        }
    }

    /// The options of the file: arcs, slowing in corners, corner tolerance.
    fn save_options(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Options"));
        ui.checkbox(&mut self.output.arcs, crate::i18n::tr("Write curves as arcs (G2 / G3)"))
            .on_hover_text(crate::i18n::tr("Smaller files and smoother curves. Try it in the air on your machine first."));
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.output.corner_slow, crate::i18n::tr("Slow down in tight corners")).on_hover_text(crate::i18n::tr(
                "Near a sharp turn the cutter takes a wider bite; other CAM programs lower the rate there. Burin's own extra.",
            ));
            ui.add_enabled_ui(self.output.corner_slow, |ui| {
                let mut pct = self.output.corner_share * 100.0;
                crate::ui::number(ui, &mut pct, 40.0);
                self.output.corner_share = (pct / 100.0).clamp(0.05, 1.0);
                ui.label("%");
            });
        });
        if self.post_takes_blend() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.output.blend, crate::i18n::tr("Corner tolerance for LinuxCNC (G64 P)")).on_hover_text(
                    crate::i18n::tr("Without it, LinuxCNC may round corners as far as it likes to keep its speed. Burin's own extra."),
                );
            });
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

    /// The buttons that write the files, and Close.
    fn save_buttons(&mut self, ui: &mut Ui, has_rows: bool) {
        ui.add_space(theme::GAP_SECTION);
        // Nothing is written for a machine nobody chose.
        let for_a_machine = self.machine_in_use().is_some() || !self.posts.never_chosen;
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
        if self.tool_files().len() > 1 {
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
        if self.doc.sheet_count() > 1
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
                self.right = RightMode::List;
            }
        });
    }

    /// Loads post processor files and says plainly how it went.
    /// Writes the post processor that comes with Burin, chosen in the list, as a file of the
    /// person's own under another name, and loads it.
    pub(crate) fn save_post_copy(&mut self) {
        let name = self.post_name(self.posts.index);
        let Some(text) = crate::cam::postlib::text_of(&name) else { return };
        let ext = self.post_extension(self.posts.index);
        let file_name = format!("{}.pp", name.split(" (").next().unwrap_or("post").replace([' ', '/'], "-"));
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp"]).set_file_name(&file_name).save_file()
        else {
            return;
        };
        // Its own name, so the list tells it from the one it was copied from.
        let own = tf!("{} (copy)", name.replace(&format!(" (*.{ext})"), ""));
        let text = crate::cam::postlib::renamed(text, &format!("{own} (*.{ext})"));
        if let Err(e) = crate::platform::write(&path, text) {
            self.message = Some(tf!("Could not write {}: {e}", path.display()));
            return;
        }
        self.report_loaded_posts(vec![path]);
    }

    pub(crate) fn report_loaded_posts(&mut self, files: Vec<std::path::PathBuf>) {
        if files.is_empty() {
            self.message = Some(crate::i18n::tr("That folder has no .pp files.").into());
            return;
        }
        let first_new = POSTS.len() + self.posts.loaded.len();
        let (added, failed) = self.load_posts(files);
        // Chosen at once, unless a CNC machine is in use: it keeps writing with its own.
        if added > 0 && self.machine_in_use().is_none() {
            self.posts.index = first_new;
            self.posts.never_chosen = false;
            self.remember_posts();
        }
        self.status = tf!("Loaded {added} post processor(s).");
        if !failed.is_empty() {
            self.message = Some(tf!("Loaded {added}. These couldn't be read:\n{}", failed.join("\n")));
        }
    }

    /// The visible toolpaths of the side shown, in list order, in runs that share a tool: each
    /// run's places in the list.
    pub(crate) fn tool_files(&self) -> Vec<Vec<usize>> {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for (i, t) in
            self.doc.toolpaths.iter().enumerate().filter(|(_, t)| t.visible && self.doc.toolpath_on_side(t) && !t.moves.is_empty())
        {
            match runs.last_mut() {
                // A run is made with its first toolpath in it.
                Some(run) if self.doc.toolpaths[*run.last().unwrap()].op.tool.same_cutter(&t.op.tool) => run.push(i),
                _ => runs.push(vec![i]),
            }
        }
        runs
    }

    /// The machine file of some toolpaths, as if only they were visible.
    pub(crate) fn gcode_text_of(&mut self, chosen: &[usize], file_name: &str) -> Option<String> {
        let shown: Vec<bool> = self.doc.toolpaths.iter().map(|t| t.visible).collect();
        for (i, t) in self.doc.toolpaths.iter_mut().enumerate() {
            t.visible = chosen.contains(&i);
        }
        let text = self.gcode_text_named(None, file_name);
        for (t, v) in self.doc.toolpaths.iter_mut().zip(shown) {
            t.visible = v;
        }
        text
    }

    /// A file for each run of visible toolpaths with the same tool, named after the file chosen,
    /// its number and the run's first toolpath.
    pub(crate) fn save_per_tool_dialog(&mut self) {
        if self.format_missing() {
            return;
        }
        self.output_choices().save();
        if let Some(problem) = self.output_problem(None) {
            self.message = Some(problem);
            return;
        }
        if !self.checks.accepted
            && crate::ui::toolpaths::checks::check_all(self, None).iter().any(|f| f.level == crate::ui::toolpaths::checks::Level::Danger)
        {
            let wording = crate::i18n::tr(
                "Check Before Cutting found something dangerous in these toolpaths: look at \
                it there (Toolpaths menu) before saving them.",
            );
            self.message = Some(wording.into());
            return;
        }
        let ext = self.post_extension(self.posts.index);
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()])
            .set_file_name(format!("toolpaths.{ext}"))
            .save_file()
        else {
            return;
        };
        let path = crate::ui::pieces::with_extension(path, &ext);
        let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let (written, problems) = self.write_tool_files(&dir, &stem, &ext);
        self.status = tf!("{} machine files saved, one for each tool.", written);
        if !problems.is_empty() {
            self.message = Some(tf!("Some files weren't saved:\n\n{}", problems.join("\n")));
        }
    }

    /// Writes the files of `tool_files` into `dir`: how many, and what went wrong.
    pub(crate) fn write_tool_files(&mut self, dir: &std::path::Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        let (mut written, mut problems) = (0, Vec::new());
        for (k, run) in self.tool_files().iter().enumerate() {
            let first = self.doc.toolpaths[run[0]].op.name.clone();
            let safe: String = first.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
            let file = dir.join(format!("{stem} - {} {safe}.{ext}", k + 1));
            let name = file.file_stem().map_or_else(|| stem.to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_of(run, &name) else { continue };
            let bytes = if self.is_planetcnc() { crate::cam::planetcnc::file_bytes(&text) } else { text.into_bytes() };
            if crate::platform::write(&file, bytes).is_ok() {
                written += 1;
            } else {
                problems.push(tf!("{} couldn't be written.", file.display()));
            }
        }
        (written, problems)
    }

    /// No format chosen yet on this computer, and no machine that brings one: says so and opens
    /// the form where it is picked.
    pub(crate) fn format_missing(&mut self) -> bool {
        let missing = self.posts.never_chosen && self.machine_in_use().is_none();
        if missing {
            self.right = RightMode::Save;
            self.right_open = true;
            self.message = Some(crate::i18n::tr("Choose your machine's format first, in the Machine file panel.").into());
        }
        missing
    }

    pub fn save_gcode_dialog(&mut self) {
        // Never a file for a machine nobody chose: the form, where the format is picked, instead.
        if self.format_missing() {
            return;
        }
        // The choices are kept when a save is asked for, not as they're ticked.
        crate::ui::pieces::save_one_file(self.output.one_file);
        self.output_choices().save();
        let only = if self.output.one_file { None } else { self.selected_tp };
        if let Some(piece) = self.save_piece {
            self.save_piece_dialog(piece, only);
            return;
        }
        if self.gcode_text(only).is_none() {
            self.message = Some(crate::i18n::tr("Tick at least one toolpath in the list to save it.").into());
            return;
        }
        if let Some(problem) = self.output_problem(only) {
            self.message = Some(problem);
            return;
        }
        if !self.checks.accepted
            && crate::ui::toolpaths::checks::check_all(self, only).iter().any(|f| f.level == crate::ui::toolpaths::checks::Level::Danger)
        {
            self.checks.for_save = Some(only);
            self.checks.open = true;
            return;
        }
        let ext = self.post_extension(self.posts.index);
        // Called after the first toolpath going in the file.
        let first = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .find(|(i, t)| only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i))
            .map_or("", |(_, t)| t.op.name.as_str());
        let name = format!("{}.{ext}", crate::ui::pieces::file_stem_of(first));
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()]).set_file_name(name).save_file()
        {
            let path = crate::ui::pieces::with_extension(path, &ext);
            let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_named(only, &stem) else { return };
            let bytes = if self.is_planetcnc() { crate::cam::planetcnc::file_bytes(&text) } else { text.into_bytes() };
            let written = crate::platform::write(&path, bytes);
            if written.is_ok() {
                self.note_recent_post();
            }
            crate::ui::pieces::report_written(self, &path, written);
        }
    }
}
