//! Writing the machine files from the save form: one file, or one for each tool.

use crate::ui::app::*;

impl App {
    /// The visible toolpaths of the side shown, in list order, in runs that share a tool: each
    /// run's places in the list.
    pub(crate) fn tool_files(&self) -> Vec<Vec<usize>> {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for (i, t) in self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(_, t)| t.visible && self.work.doc.side().has_toolpath(t) && !t.moves.is_empty())
        {
            match runs.last_mut() {
                // A run is made with its first toolpath in it.
                Some(run) if self.work.doc.toolpaths[*run.last().unwrap()].op.tool.same_cutter(&t.op.tool) => run.push(i),
                _ => runs.push(vec![i]),
            }
        }
        runs
    }

    /// The machine file of some toolpaths, as if only they were visible.
    fn gcode_text_of(&mut self, chosen: &[usize], file_name: &str) -> Option<String> {
        let shown: Vec<bool> = self.work.doc.toolpaths.iter().map(|t| t.visible).collect();
        for (i, t) in self.work.doc.toolpaths.iter_mut().enumerate() {
            t.visible = chosen.contains(&i);
        }
        let text = self.gcode_text_named(None, file_name);
        for (t, v) in self.work.doc.toolpaths.iter_mut().zip(shown) {
            t.visible = v;
        }
        text
    }

    /// A file for each run of visible toolpaths with the same tool, named after the file chosen,
    /// its number and the run's first toolpath.
    pub(super) fn save_per_tool_dialog(&mut self) {
        if self.format_missing() {
            return;
        }
        self.output_choices().save();
        if let Some(problem) = self.output_problem(None) {
            self.work.notices.message = Some(problem);
            return;
        }
        if !self.machining.checks.accepted
            && crate::ui::toolpaths::checks::check_all(self, None).iter().any(|f| f.level == crate::project::toolpaths::Level::Danger)
        {
            let wording = crate::i18n::tr(
                "Check Before Cutting found something dangerous in these toolpaths: look at \
                it there (Toolpaths menu) before saving them.",
            );
            self.work.notices.message = Some(wording.into());
            return;
        }
        let ext = self.machining.posts.extension(self.machining.posts.index);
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
        self.work.notices.status =
            tn!(written, "{} machine file saved, one for each tool.", "{} machine files saved, one for each tool.", written);
        if !problems.is_empty() {
            self.work.notices.message = Some(tf!("Some files weren't saved:\n\n{}", problems.join("\n")));
        }
    }

    /// Writes the files of `tool_files` into `dir`: how many, and what went wrong.
    pub(crate) fn write_tool_files(&mut self, dir: &std::path::Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        let (mut written, mut problems) = (0, Vec::new());
        for (k, run) in self.tool_files().iter().enumerate() {
            let first = self.work.doc.toolpaths[run[0]].op.name.clone();
            let safe: String = first.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
            let file = dir.join(format!("{stem} - {} {safe}.{ext}", k + 1));
            let name = file.file_stem().map_or_else(|| stem.to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_of(run, &name) else { continue };
            let bytes = self.machining.posts.file_bytes(text);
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
        let missing = self.machining.posts.never_chosen && self.machining.machines.in_use().is_none();
        if missing {
            self.machining.right = RightMode::Save;
            self.machining.right_open = true;
            self.work.notices.message = Some(crate::i18n::tr("Choose your machine's format first, in the Machine file panel.").into());
        }
        missing
    }

    pub(crate) fn save_gcode_dialog(&mut self) {
        // Never a file for a machine nobody chose: the form, where the format is picked, instead.
        if self.format_missing() {
            return;
        }
        // The choices are kept when a save is asked for, not as they're ticked.
        crate::ui::pieces::save_one_file(self.machining.output.one_file);
        self.output_choices().save();
        let only = if self.machining.output.one_file { None } else { self.work.selection.toolpath };
        if let Some(piece) = self.machining.save_piece {
            self.save_piece_dialog(piece, only);
            return;
        }
        if self.gcode_text(only).is_none() {
            self.work.notices.message = Some(crate::i18n::tr("Tick at least one toolpath in the list to save it.").into());
            return;
        }
        if let Some(problem) = self.output_problem(only) {
            self.work.notices.message = Some(problem);
            return;
        }
        if !self.machining.checks.accepted
            && crate::ui::toolpaths::checks::check_all(self, only).iter().any(|f| f.level == crate::project::toolpaths::Level::Danger)
        {
            self.machining.checks.for_save = Some(only);
            self.machining.checks.open = true;
            return;
        }
        let ext = self.machining.posts.extension(self.machining.posts.index);
        // Called after the first toolpath going in the file.
        let first = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .find(|(i, t)| only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i))
            .map_or("", |(_, t)| t.op.name.as_str());
        let name = format!("{}.{ext}", crate::ui::pieces::file_stem_of(first));
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()]).set_file_name(name).save_file()
        {
            let path = crate::ui::pieces::with_extension(path, &ext);
            let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_named(only, &stem) else { return };
            let bytes = self.machining.posts.file_bytes(text);
            let written = crate::platform::write(&path, bytes);
            if written.is_ok() {
                self.machining.posts.note_recent();
            }
            crate::ui::pieces::report_written(self, &path, written);
        }
    }
}
