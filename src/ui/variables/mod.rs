//! The Document Variables window (Edit > Document Variables): named values,
//! saved with the job, that sums in number boxes use as `{name}`. Changing one works the toolpaths' depths out
//! again; Burin then warns which toolpaths use the variables edited and need recalculating,
//! and offers to recalculate them.
//!
//! Export Variables and Import Variables use the file "Document Variables (*.DocVars)": an INI
//! file with `Version=1` under `[DocumentVariables]`, then one `name=value` line per variable under
//! `[Variables]`. Reading it refuses a version above 1, then sets
//! each variable by name: one the document already has takes the file's value, the others are added.

use crate::formula::{self, Variable};
use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::dialog;

mod docvars_file;
mod shape_formulas;
#[cfg(test)]
mod tests;

pub(super) use docvars_file::read_docvars;
use docvars_file::{docvars_text, DOCVARS_EXTENSION};

/// What the window is editing: a copy, put back when it's applied.
#[derive(Clone, Debug, Default)]
pub(super) struct VariablesForm {
    rows: Vec<(String, f64)>,
}

impl App {
    /// What sums can use now.
    pub(super) fn formula_context(&self) -> formula::Context {
        let job = &self.doc.job;
        formula::Context {
            variables: self.doc.variables.clone(),
            width: job.width,
            height: job.height,
            thickness: job.thickness,
            metric: job.units == crate::ui::app::Units::Mm,
        }
    }

    pub(super) fn open_variables(&mut self) {
        self.variables_form = Some(VariablesForm { rows: self.doc.variables.iter().map(|v| (v.name.clone(), v.value)).collect() });
    }

    /// What's wrong with the names in the form, if anything.
    fn variables_problem(rows: &[(String, f64)]) -> Option<String> {
        for (i, (name, _)) in rows.iter().enumerate() {
            let name = name.trim();
            if !formula::valid_name(name) {
                return Some(tf!("\"{}\" can't be a name: start with a letter, then use letters, digits or _.", name));
            }
            if rows[..i].iter().any(|(n, _)| n.trim() == name) {
                return Some(tf!("There are two variables called {}.", name));
            }
        }
        None
    }

    /// Keeps the variables, and works out again the depths that use them. Returns the names of the
    /// toolpaths whose depths changed, which need recalculating.
    pub(super) fn set_variables(&mut self, variables: Vec<Variable>) -> Result<Vec<String>, String> {
        let changed: Vec<String> = variables
            .iter()
            .filter(|v| self.doc.variables.iter().find(|o| o.name == v.name).is_none_or(|o| o.value != v.value))
            .map(|v| v.name.clone())
            .chain(self.doc.variables.iter().filter(|o| !variables.iter().any(|v| v.name == o.name)).map(|o| o.name.clone()))
            .collect();
        let mut context = self.formula_context();
        context.variables = variables.clone();
        // All or nothing: a toolpath whose sum would break keeps the variables as they were.
        let mut ops = Vec::new();
        for t in &self.doc.toolpaths {
            let mut op = t.op.clone();
            let moved = t.op.formulas.apply(&mut op, &context).map_err(|e| tf!("{}: {}", t.op.name, e.text()))?;
            ops.push((op, moved));
        }
        // The shapes typed with sums, worked out again on a copy first: all or nothing too.
        let mut trial = self.doc.clone();
        trial.refresh_shape_formulas(&context)?;
        let before = self.doc.vectors.clone();
        self.checkpoint();
        self.doc.variables = variables;
        self.doc.vectors = trial.vectors;
        self.doc.shape_formulas = trial.shape_formulas;
        // Then the dimensions typed with sums; the rules move the drawing to meet them. When
        // they can't, all of it goes back as it was.
        if let Err(why) = self.refresh_dimension_formulas(&context) {
            self.do_undo();
            return Err(why);
        }
        if self.doc.constraints.iter().any(|c| c.kind != crate::ui::drawing::constraints::Kind::Keep) {
            self.maintain_constraints();
        }
        // The shapes whose lines changed, by a sum of their own or by a rule.
        let reshaped: Vec<u64> = self
            .doc
            .vectors
            .iter()
            .filter(|v| before.iter().find(|b| b.id == v.id).is_none_or(|b| b.paths != v.paths))
            .map(|v| v.id)
            .collect();
        if !reshaped.is_empty() {
            self.status =
                tn!(reshaped.len(), "{} shape redrawn with the new values.", "{} shapes redrawn with the new values.", reshaped.len());
        }
        let mut behind = Vec::new();
        for (t, (op, moved)) in self.doc.toolpaths.iter_mut().zip(ops) {
            let uses = changed.iter().any(|name| t.op.formulas.uses(name));
            t.op = op;
            // A toolpath on a redrawn shape needs working out again too.
            let on_reshaped = t.op.source.iter().any(|id| reshaped.contains(id));
            if moved || uses || on_reshaped {
                behind.push(t.op.name.clone());
            }
        }
        self.dirty = true;
        Ok(behind)
    }

    pub(super) fn variables_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.variables_form.take() else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Document Variables"), "document-variables", &mut open).show(ctx, |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "Type {name} in any number box to use a value. Sums can also use W, H and T for the job's width, height and thickness.",
                ))
                .color(crate::ui::theme::MUTED()),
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
                    self.import_variables(&mut form.rows);
                }
                if ui.add_enabled(!form.rows.is_empty(), egui::Button::new(tr("Export Variables ..."))).clicked() {
                    self.export_variables(&form.rows);
                }
            });
            ui.add_space(6.0);
            let problem = App::variables_problem(&form.rows);
            if let Some(p) = &problem {
                ui.label(egui::RichText::new(p).color(crate::ui::theme::WARNING));
            }
            ui.horizontal(|ui| {
                apply = ui.add_enabled(problem.is_none(), egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if apply {
            self.apply_variables_form(form);
        } else if open && !cancel {
            self.variables_form = Some(form);
        }
    }

    /// Reads variables from a file the person chooses into the rows of the window.
    fn import_variables(&mut self, rows: &mut Vec<(String, f64)>) {
        if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Document Variables"), &[DOCVARS_EXTENSION]).pick_file() {
            match crate::platform::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| read_docvars(&t, rows)) {
                Ok(0) => {}
                Ok(skipped) => {
                    self.message = Some(tn!(
                        skipped,
                        "{} variable in the file was left out: a name must start with a letter, then use letters, digits or _.",
                        "{} variables in the file were left out: a name must start with a letter, then use letters, digits or _.",
                        skipped
                    ))
                }
                Err(why) => self.message = Some(tf!("Could not read {}: {}", path.display(), why)),
            }
        }
    }

    /// Writes the rows of the window to a file the person chooses.
    fn export_variables(&mut self, rows: &[(String, f64)]) {
        let name = format!("{}.{DOCVARS_EXTENSION}", tr("Variables"));
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(tr("Document Variables"), &[DOCVARS_EXTENSION]).set_file_name(name).save_file()
        {
            if let Err(e) = crate::platform::write(&path, docvars_text(rows)) {
                self.message = Some(tf!("Could not write {}: {e}", path.display()));
            }
        }
    }

    /// OK: the variables take the window's values; the window stays when they can't.
    fn apply_variables_form(&mut self, form: VariablesForm) {
        let variables = form.rows.iter().map(|(n, v)| Variable { name: n.trim().to_string(), value: *v }).collect();
        match self.set_variables(variables) {
            Ok(behind) if !behind.is_empty() => {
                self.stale.note = Some(tf!("These toolpaths use document variables that have changed:\n{}", behind.join(", ")));
                self.stale.ask = true;
            }
            Ok(_) => {}
            Err(why) => {
                self.message = Some(why);
                self.variables_form = Some(form);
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
