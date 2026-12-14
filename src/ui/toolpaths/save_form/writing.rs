//! Writing the machine files from the save form: one file, or one for each tool.

use crate::project::Doc;
use crate::ui::app::*;

impl Machining {
    /// A file for each run of visible toolpaths with the same tool, named after the file chosen,
    /// its number and the run's first toolpath.
    pub(super) fn save_per_tool_dialog(&mut self, work: &mut Work) {
        if self.format_missing(&mut work.notices) {
            return;
        }
        self.machine_files.output.choices().save();
        if let Some(problem) = self.output_problem(&mut work.doc, None) {
            work.notices.message = Some(problem);
            return;
        }
        if !self.checks.accepted
            && self.machine_files.check_all(&work.doc, None).iter().any(|f| f.level == crate::project::toolpaths::Level::Danger)
        {
            let wording = crate::i18n::tr(
                "Check Before Cutting found something dangerous in these toolpaths: look at \
                it there (Toolpaths menu) before saving them.",
            );
            work.notices.message = Some(wording.into());
            return;
        }
        let ext = self.machine_files.posts.extension(self.machine_files.posts.index);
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
        let (written, problems) = self.machine_files.write_tool_files(&mut work.doc, &dir, &stem, &ext);
        work.notices.status =
            tn!(written, "{} machine file saved, one for each tool.", "{} machine files saved, one for each tool.", written);
        if !problems.is_empty() {
            work.notices.message = Some(tf!("Some files weren't saved:\n\n{}", problems.join("\n")));
        }
    }

    /// No format chosen yet on this computer, and no machine that brings one: says so and opens
    /// the form where it is picked.
    pub(crate) fn format_missing(&mut self, notices: &mut Notices) -> bool {
        let missing = self.machine_files.posts.never_chosen && self.machine_files.machines.in_use().is_none();
        if missing {
            self.right = RightMode::Save;
            self.right_open = true;
            notices.message = Some(crate::i18n::tr("Choose your machine's format first, in the Machine file panel.").into());
        }
        missing
    }

    pub(crate) fn save_gcode_dialog(&mut self, work: &mut Work, model3d: &mut Model3d) {
        // Never a file for a machine nobody chose: the form, where the format is picked, instead.
        if self.format_missing(&mut work.notices) {
            return;
        }
        // The choices are kept when a save is asked for, not as they're ticked.
        crate::ui::pieces::save_one_file(self.machine_files.output.one_file);
        self.machine_files.output.choices().save();
        let only = if self.machine_files.output.one_file { None } else { work.selection.toolpath };
        if let Some(piece) = self.machine_files.save_piece {
            self.machine_files.save_piece_dialog(work, model3d, piece, only);
            return;
        }
        if self.machine_files.gcode_text(&work.doc, only).is_none() {
            work.notices.message = Some(crate::i18n::tr("Tick at least one toolpath in the list to save it.").into());
            return;
        }
        if let Some(problem) = self.output_problem(&mut work.doc, only) {
            work.notices.message = Some(problem);
            return;
        }
        if !self.checks.accepted
            && self.machine_files.check_all(&work.doc, only).iter().any(|f| f.level == crate::project::toolpaths::Level::Danger)
        {
            self.checks.for_save = Some(only);
            self.checks.open = true;
            return;
        }
        let ext = self.machine_files.posts.extension(self.machine_files.posts.index);
        // Called after the first toolpath going in the file.
        let first = work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .find(|(i, t)| only.map_or(t.visible && work.doc.side().has_toolpath(t), |o| o == *i))
            .map_or("", |(_, t)| t.op.name.as_str());
        let name = format!("{}.{ext}", crate::ui::pieces::file_stem_of(first));
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()]).set_file_name(name).save_file()
        {
            let path = crate::ui::pieces::with_extension(path, &ext);
            let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.machine_files.gcode_text_named(&work.doc, only, &stem) else { return };
            let bytes = self.machine_files.posts.file_bytes(text);
            let written = crate::platform::write(&path, bytes);
            if written.is_ok() {
                self.machine_files.posts.note_recent();
            }
            let ok = written.is_ok();
            crate::ui::pieces::report_written(&mut work.notices, &path, written);
            if let Some(note) = Self::orphans_note(&work.doc, only).filter(|_| ok) {
                work.notices.status = format!("{} {note}", work.notices.status);
            }
        }
    }
}

impl MachineFiles {
    /// The machine file of some toolpaths, as if only they were visible.
    fn gcode_text_of(&self, doc: &mut Doc, chosen: &[usize], file_name: &str) -> Option<String> {
        let shown: Vec<bool> = doc.toolpaths.iter().map(|t| t.visible).collect();
        for (i, t) in doc.toolpaths.iter_mut().enumerate() {
            t.visible = chosen.contains(&i);
        }
        let text = self.gcode_text_named(doc, None, file_name);
        for (t, v) in doc.toolpaths.iter_mut().zip(shown) {
            t.visible = v;
        }
        text
    }

    /// Writes the files of `tool_files` into `dir`: how many, and what went wrong.
    pub(crate) fn write_tool_files(&self, doc: &mut Doc, dir: &std::path::Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        let (mut written, mut problems) = (0, Vec::new());
        for (k, run) in doc.tool_files().iter().enumerate() {
            let first = doc.toolpaths[run[0]].op.name.clone();
            let safe: String = first.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
            let file = dir.join(format!("{stem} - {} {safe}.{ext}", k + 1));
            let name = file.file_stem().map_or_else(|| stem.to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_of(doc, run, &name) else { continue };
            let bytes = self.posts.file_bytes(text);
            if crate::platform::write(&file, bytes).is_ok() {
                written += 1;
            } else {
                problems.push(tf!("{} couldn't be written.", file.display()));
            }
        }
        (written, problems)
    }
}
