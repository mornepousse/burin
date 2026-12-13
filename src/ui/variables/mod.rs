//! The Document Variables window (Edit > Document Variables): named values,
//! saved with the job, that sums in number boxes use as `{name}`. Changing one works the toolpaths' depths out
//! again; Burin then warns which toolpaths use the variables edited and need recalculating,
//! and offers to recalculate them.
//!
//! Export Variables and Import Variables use the file "Document Variables (*.DocVars)": an INI
//! file with `Version=1` under `[DocumentVariables]`, then one `name=value` line per variable under
//! `[Variables]`. Reading it refuses a version above 1, then sets
//! each variable by name: one the document already has takes the file's value, the others are added.

use crate::formula::Variable;
use crate::i18n::tr;
use crate::project::{docvars_text, read_docvars, variables_problem, Doc, DOCVARS_EXTENSION};
use crate::ui::app::{App, Notices, ShapeWindows};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme::{MUTED, WARNING};

#[cfg(test)]
mod tests;

/// What the window is editing: a copy, put back when it's applied.
#[derive(Clone, Debug, Default)]
pub(super) struct VariablesForm {
    rows: Vec<(String, f64)>,
}

impl ShapeWindows {
    pub(super) fn open_variables(&mut self, doc: &Doc) {
        self.variables_form = Some(VariablesForm { rows: doc.variables.iter().map(|v| (v.name.clone(), v.value)).collect() });
    }
}

impl App {
    /// Keeps the variables, and works out again the depths that use them. Returns the names of the
    /// toolpaths whose depths changed, which need recalculating.
    pub(super) fn set_variables(&mut self, variables: Vec<Variable>) -> Result<Vec<String>, String> {
        let changed = self.work.doc.variables.that_differ(&variables);
        let mut context = self.work.doc.variables.context(&self.work.doc.job);
        context.variables.clone_from(&variables);
        // All or nothing: a toolpath whose sum would break keeps the variables as they were.
        let ops = self.work.doc.toolpaths.ops_with(&context)?;
        // The shapes typed with sums, worked out again on a copy first: all or nothing too.
        let mut trial = self.work.doc.clone();
        trial.shape_formulas.refresh(&mut trial.vectors, &trial.job, &context)?;
        let before = self.work.doc.vectors.clone();
        self.work.checkpoint();
        self.work.doc.variables = variables.into();
        self.work.doc.vectors = trial.vectors;
        self.work.doc.shape_formulas = trial.shape_formulas;
        // Then the dimensions typed with sums; the rules move the drawing to meet them. When
        // they can't, all of it goes back as it was.
        if let Err(why) = self.drawing.rules.dim.refresh_dimension_formulas(&mut self.work, &self.drawing.view2d, &context) {
            self.do_undo();
            return Err(why);
        }
        if self.work.doc.constraints.iter().any(|c| c.kind != crate::project::constraints::Kind::Keep) {
            self.drawing.rules.maintain_constraints(&mut self.work, &self.drawing.view2d);
        }
        // The shapes whose lines changed, by a sum of their own or by a rule.
        let reshaped = self.work.doc.vectors.reshaped_since(&before);
        if !reshaped.is_empty() {
            self.work.notices.status =
                tn!(reshaped.len(), "{} shape redrawn with the new values.", "{} shapes redrawn with the new values.", reshaped.len());
        }
        let behind = self.work.doc.toolpaths.take_ops(ops, &changed, &reshaped);
        self.work.dirty = true;
        Ok(behind)
    }

    pub(super) fn variables_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.shape_windows.variables_form.take() else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Document Variables"), "document-variables", &mut open).show_fitting(ctx, |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "Type {name} in any number box to use a value. Sums can also use W, H and T for the job's width, height and thickness.",
                ))
                .color(MUTED()),
            );
            ui.add_space(6.0);
            variable_rows(ui, &mut form.rows);
            ui.horizontal(|ui| {
                if ui.button(tr("Add a Variable")).clicked() {
                    let mut n = form.rows.len() + 1;
                    while form.rows.iter().any(|(name, _)| *name == format!("v{n}")) {
                        n += 1;
                    }
                    form.rows.push((format!("v{n}"), 0.0));
                }
                if ui.button(tr("Import Variables ...")).clicked() {
                    import_variables(&mut self.work.notices, &mut form.rows);
                }
                if ui.add_enabled(!form.rows.is_empty(), egui::Button::new(tr("Export Variables ..."))).clicked() {
                    export_variables(&mut self.work.notices, &form.rows);
                }
            });
            ui.add_space(6.0);
            let problem = variables_problem(&form.rows);
            if let Some(p) = &problem {
                ui.label(egui::RichText::new(p).color(WARNING));
            }
            ui.horizontal(|ui| {
                apply = ui.add_enabled(problem.is_none(), egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if apply {
            self.apply_variables_form(form);
        } else if open && !cancel {
            self.shape_windows.variables_form = Some(form);
        }
    }

    /// OK: the variables take the window's values; the window stays when they can't.
    fn apply_variables_form(&mut self, form: VariablesForm) {
        let variables = form.rows.iter().map(|(n, v)| Variable { name: n.trim().to_string(), value: *v }).collect();
        match self.set_variables(variables) {
            Ok(behind) if !behind.is_empty() => {
                self.machining.stale.note = Some(tf!("These toolpaths use document variables that have changed:\n{}", behind.join(", ")));
                self.machining.stale.ask = true;
            }
            Ok(_) => {}
            Err(why) => {
                self.work.notices.message = Some(why);
                self.shape_windows.variables_form = Some(form);
            }
        }
    }
}

/// The table of names and values, each row with its button to delete it.
fn variable_rows(ui: &mut egui::Ui, rows: &mut Vec<(String, f64)>) {
    let mut remove = None;
    egui::Grid::new("variables-grid").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(egui::RichText::new(tr("Name")).strong());
        ui.label(egui::RichText::new(tr("Value")).strong());
        ui.end_row();
        for (i, (name, value)) in rows.iter_mut().enumerate() {
            ui.push_id(i, |ui| ui.add_sized([140.0, 20.0], egui::TextEdit::singleline(name)));
            ui.push_id(("value", i), |ui| crate::ui::number(ui, value, 80.0));
            if ui
                .push_id(("remove", i), |ui| crate::ui::icon_button(ui, crate::ui::icons::Icon::Delete, tr("Delete"), true, false))
                .inner
                .clicked()
            {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        rows.remove(i);
    }
}

/// Reads variables from a file the person chooses into the rows of the window.
fn import_variables(notices: &mut Notices, rows: &mut Vec<(String, f64)>) {
    if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Document Variables"), &[DOCVARS_EXTENSION]).pick_file() {
        match crate::platform::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| read_docvars(&t, rows)) {
            Ok(0) => {}
            Ok(skipped) => {
                notices.message = Some(tn!(
                    skipped,
                    "{} variable in the file was left out: a name must start with a letter, then use letters, digits or _.",
                    "{} variables in the file were left out: a name must start with a letter, then use letters, digits or _.",
                    skipped
                ))
            }
            Err(why) => notices.message = Some(tf!("Could not read {}: {}", path.display(), why)),
        }
    }
}

/// Writes the rows of the window to a file the person chooses.
fn export_variables(notices: &mut Notices, rows: &[(String, f64)]) {
    let name = format!("{}.{DOCVARS_EXTENSION}", tr("Variables"));
    if let Some(path) =
        crate::platform::FileDialog::new().add_filter(tr("Document Variables"), &[DOCVARS_EXTENSION]).set_file_name(name).save_file()
    {
        if let Err(e) = crate::platform::write(&path, docvars_text(rows)) {
            notices.message = Some(tf!("Could not write {}: {e}", path.display()));
        }
    }
}
