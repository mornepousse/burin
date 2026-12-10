//! Copy with variables: the selected shapes copied again and again in rows, each copy worked out
//! with its own values. The document's number variables change by a step at each copy (a = a + 10),
//! so shapes drawn with them (sizes, places) differ from copy to copy; in a text, `{a}` takes at each
//! copy the value of the variable `a`, and `##name##` the text of the column `name` of a line of data
//! (a CSV file, its first line the column names or not): two marks, so a column isn't taken for a
//! variable. With data, there is one copy per line.

use crate::formula::{filled, placeholders, read_data, Variable, DATA_MARK};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog;
use egui::{Align2, RichText};

#[derive(Clone, Debug)]
pub(crate) struct VarCopyForm {
    /// The grid, as Copies in a grid lays it out: the shapes copied in its first place. With data,
    /// as many rows as its lines need.
    pub rows: usize,
    pub cols: usize,
    /// The spacing, across and up: the gap between copies, or (`use_offset`) from one to the next.
    pub dx: f64,
    pub dy: f64,
    pub use_offset: bool,
    /// Columns go to the left, rows downwards, when asked.
    pub copy_left: bool,
    pub copy_down: bool,
    /// Each row or column shifted by this much.
    pub shift: [f64; 2],
    /// The shapes copied and their copies made one group.
    pub group: bool,
    /// Added to each number variable at each copy, by name.
    pub steps: Vec<(String, f64)>,
    /// Lines of data, one per copy.
    pub data: String,
    /// The first line of the data holds the column names.
    pub titles: bool,
    pub problem: Option<String>,
}

/// The data the copies' texts are filled from: its column names, its lines, and the `##name##`s
/// of the selected texts.
struct CopyData {
    names: Vec<String>,
    lines: Vec<Vec<String>>,
    data_names: Vec<String>,
    /// The first line of the data holds the column names.
    titles: bool,
}

impl CopyData {
    /// The line of data of the copy `k`, when there is one.
    fn line(&self, k: usize) -> DataLine<'_> {
        DataLine { data: self, line: self.lines.get(k) }
    }

    /// Which column a `##name##` is filled from.
    fn column_of(&self, name: &str) -> Option<usize> {
        // Without column names, the data's columns go to the {name}s in the order they come.
        if self.titles {
            self.names.iter().position(|n| n == name)
        } else {
            self.data_names.iter().position(|n| n == name)
        }
    }
}

/// One copy's line of the data.
#[derive(Clone, Copy)]
struct DataLine<'a> {
    data: &'a CopyData,
    line: Option<&'a Vec<String>>,
}

impl DataLine<'_> {
    /// The text of the column `name` in this line.
    fn column(&self, name: &str) -> Option<String> {
        self.line.and_then(|l| self.data.column_of(name).and_then(|c| l.get(c).cloned()))
    }
}

impl App {
    /// The `##name##`s in the selected texts: columns of the data, in the order they come.
    fn data_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // Texts inside groups too: a frame and its text are often grouped.
        for v in self.chosen_vectors() {
            v.each(&mut |m: &Vector| {
                if let Prim::Text { text, .. } = &m.prim {
                    for name in placeholders(text, DATA_MARK, DATA_MARK) {
                        if !out.contains(&name) {
                            out.push(name);
                        }
                    }
                }
            });
        }
        out
    }

    pub(crate) fn open_var_copy(&mut self) {
        if self.selected.is_empty() {
            self.status = tr("Select the shapes to copy first.").into();
            return;
        }
        // As Copies in a grid starts: 2 by 2, a quarter of the size between copies.
        let (w, h) = self.selected_bbox().map_or((10.0, 10.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
        let steps = self.doc.variables.iter().map(|v| (v.name.clone(), 0.0)).collect();
        self.var_copy = Some(VarCopyForm {
            rows: 2,
            cols: 2,
            dx: w * 0.25,
            dy: h * 0.25,
            use_offset: false,
            copy_left: false,
            copy_down: false,
            shift: [0.0, 0.0],
            group: false,
            steps,
            data: String::new(),
            titles: true,
            problem: None,
        });
    }

    /// How many copies the form makes.
    /// How many copies the form makes: the grid of columns and lines holds the shapes copied in its
    /// first place, so the copies fill the rest; with data, one copy per line of it.
    fn var_copy_count(f: &VarCopyForm) -> usize {
        let (_, lines) = read_data(&f.data, f.titles);
        if lines.is_empty() {
            (f.cols.max(1) * f.rows.max(1)).saturating_sub(1)
        } else {
            lines.len()
        }
    }

    /// Makes the copies, or says why it can't.
    pub(crate) fn make_var_copies(&mut self, f: &VarCopyForm) -> Result<usize, String> {
        let chosen: Vec<Vector> = self.chosen_vectors().cloned().collect();
        if chosen.is_empty() {
            return Err(tr("Select the shapes to copy first.").into());
        }
        let (names, lines) = read_data(&f.data, f.titles);
        let data = CopyData { names, lines, data_names: self.data_names(), titles: f.titles };
        let count = Self::var_copy_count(f);
        if count == 0 {
            return Err(tr("One column and one line hold only the shapes copied: ask for more.").into());
        }
        if count > 2000 {
            return Err(tr("That makes more than 2000 copies.").into());
        }
        let (made, contexts) = self.var_copy_shapes(f, &chosen, &data, count)?;
        self.checkpoint();
        let (copies, new_rules) = self.number_copies(made, &chosen, &contexts)?;
        let mut new_ids = Vec::new();
        for c in copies {
            new_ids.push(c.id);
            self.doc.vectors.push(c);
        }
        if !self.add_rules_for(new_rules, &new_ids) {
            self.do_undo();
            return Err(tr("The copies' dimensions can't all be met with these values.").into());
        }
        if f.group {
            // As Copies in a grid: the shapes copied and the copies, one group.
            let mut all: Vec<u64> = chosen.iter().map(|v| v.id).collect();
            all.extend(new_ids.iter().copied());
            self.keep_rules(|a| a.group_now(all));
        } else {
            self.selected = new_ids;
        }
        self.dirty = true;
        self.status = tf!("{} copies made.", count);
        Ok(count)
    }

    /// The shapes of every copy, each worked out with its own values and put at its place in the
    /// grid, and the values each copy was worked out with.
    fn var_copy_shapes(
        &self,
        f: &VarCopyForm,
        chosen: &[Vector],
        data: &CopyData,
        count: usize,
    ) -> Result<(Vec<Vector>, Vec<crate::formula::Context>), String> {
        let base = self.formula_context();
        // The shapes' size, for a step given as the space between copies.
        let size = self.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        let cols = f.cols.max(1);
        // From one copy to the next, as Copies in a grid: to the left and downwards when asked.
        let (w, h) = if f.use_offset { (f.dx, f.dy) } else { (size[0] + f.dx, size[1] + f.dy) };
        let (w, h) = (if f.copy_left { -w } else { w }, if f.copy_down { -h } else { h });
        let mut made: Vec<Vector> = Vec::new();
        let mut contexts = Vec::with_capacity(count);
        for k in 0..count {
            let context = stepped_context(&base, f, k);
            contexts.push(context.clone());
            // The grid's places after the first (the shapes copied), row by row.
            let place = k + 1;
            let (row, col) = ((place / cols) as f64, (place % cols) as f64);
            let shift = [col * w + row * f.shift[0], row * h + col * f.shift[1]];
            for v in chosen {
                made.push(self.copy_with_values(v, &context, data.line(k), shift)?);
            }
        }
        Ok((made, contexts))
    }

    /// One shape of a copy: worked out with the copy's values, its texts filled from the copy's
    /// line of data, and moved by `shift`.
    fn copy_with_values(&self, v: &Vector, context: &crate::formula::Context, line: DataLine, shift: [f64; 2]) -> Result<Vector, String> {
        // {a}: a variable's value; ##name##: the column of that name in this copy's line of data.
        let variable = |name: &str| -> Option<String> {
            context
                .variables
                .iter()
                .find(|v| v.name == name)
                .map(|v| crate::cam::toolpath::trim((v.value * 10_000.0).round() / 10_000.0).trim_end_matches(".0").to_string())
        };
        let column = |name: &str| -> Option<String> { line.column(name) };
        let mut c = v.clone();
        // Each shape of it, those inside groups too: shapes drawn with sums worked out
        // with this copy's values, texts filled from its line of data and its variables.
        let mut problem: Option<String> = None;
        c.each_mut(&mut |m: &mut Vector| {
            if let Some(sf) = self.doc.shape_formulas.get(&m.id) {
                match self.doc.prim_with(m, sf, context) {
                    Ok(Some(prim)) => {
                        m.paths = prim.paths();
                        m.prim = prim;
                    }
                    Ok(None) => {}
                    Err(e) => problem = Some(e),
                }
            }
            if let Prim::Text { at, height, text, style } = &m.prim {
                let now = filled(&filled(text, DATA_MARK, DATA_MARK, &column), "{", "}", &variable);
                if now != *text {
                    m.prim = Prim::Text { at: *at, height: *height, text: now, style: style.clone() };
                    m.paths = m.prim.paths();
                }
            }
        });
        if let Some(e) = problem {
            return Err(e);
        }
        // A group's own lines are its members': gathered again after they changed.
        c.refresh_group_paths();
        c.each_mut(&mut |m: &mut Vector| {
            for p in m.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[0] += shift[0];
                p[1] += shift[1];
            }
            m.prim.translate(shift[0], shift[1]);
        });
        Ok(c)
    }

    /// Gives the copies their own numbers and puts them on the sheet showing, and copies for each
    /// the rules between the shapes copied.
    fn number_copies(
        &mut self,
        made: Vec<Vector>,
        chosen: &[Vector],
        contexts: &[crate::formula::Context],
    ) -> Result<(Vec<Vector>, Vec<crate::ui::drawing::constraints::Constraint>), String> {
        // The rules between the shapes copied go with each copy; a dimension typed with a sum takes
        // the copy's value (and keeps it: the copy no longer follows the variable).
        let rules: Vec<crate::ui::drawing::constraints::Constraint> =
            self.doc.constraints.iter().filter(|c| c.items.iter().all(|e| chosen.iter().any(|v| v.id == e.vector_id()))).cloned().collect();
        let per_copy = chosen.len();
        let mut copies: Vec<Vector> = made;
        let mut new_rules = Vec::new();
        for (k, chunk) in copies.chunks_mut(per_copy).enumerate() {
            let mut map: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
            for (c, v) in chunk.iter_mut().zip(chosen) {
                c.each_mut(&mut |m: &mut Vector| {
                    m.id = self.doc.next_id;
                    self.doc.next_id += 1;
                    m.sheet = self.doc.active_sheet;
                });
                map.insert(v.id, c.id);
            }
            let context = &contexts[k];
            for r in &rules {
                let mut copy = r.clone();
                copy.items = r.items.iter().map(|e| e.on_vector(map[&e.vector_id()])).collect();
                if !r.formula.trim().is_empty() {
                    let shown = crate::formula::evaluate(&r.formula, context)
                        .map_err(|e| format!("{} ({}): {}", r.kind.name(), r.formula, e.text()))?;
                    // An angle typed as seen at its corner, counted as the rule counts it.
                    copy.value = self.rule_value(r, shown);
                    copy.formula.clear();
                }
                new_rules.push(copy);
            }
        }
        Ok((copies, new_rules))
    }

    pub(crate) fn var_copy_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.var_copy.take() else { return };
        let mut open = true;
        let (mut make, mut close) = (false, false);
        let unit = self.doc.job.unit();
        let data_names = self.data_names();
        // Left of the selection's card, at the top right of the drawing (before the drawing has a
        // place, at the top right of the window).
        let view = self.view_rect;
        let _ = view;
        let at = self.beside_card(ctx);
        dialog::tool_window_at(tr("Copy with Variables"), "var-copy", &mut open, Align2::RIGHT_TOP, at).default_width(360.0).show(
            ctx,
            |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.label(
                    RichText::new(tr("The selected shapes are copied in rows; each copy is worked out with its own values."))
                        .size(12.0)
                        .color(crate::ui::theme::MUTED()),
                );
                let has_data = !read_data(&f.data, f.titles).1.is_empty();
                self.var_copy_how_many(ui, &mut f, unit, has_data);
                var_copy_layout_fields(ui, &mut f, unit);
                ui.separator();
                self.var_copy_steps(ui, &mut f);
                ui.separator();
                var_copy_data_fields(ui, &mut f, &data_names);
                ui.separator();
                var_copy_summary(ui, &f, has_data);
                ui.horizontal(|ui| {
                    if ui.button(tr("Make the copies")).clicked() {
                        make = true;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                        close = true;
                    }
                });
            },
        );
        if make {
            match self.make_var_copies(&f) {
                Ok(_) => return,
                Err(why) => f.problem = Some(why),
            }
        }
        if open && !close {
            self.var_copy = Some(f);
        }
    }

    /// The grid the copies fill, with the very settings of Copies in a grid: its picture, the size of each, and how many rows and columns.
    fn var_copy_how_many(&self, ui: &mut egui::Ui, f: &mut VarCopyForm, unit: &str, has_data: bool) {
        // The grid, with the very settings of Copies in a grid.
        let size = self.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        let shown_rows = if has_data { (App::var_copy_count(f) + 1).div_ceil(f.cols.max(1)) } else { f.rows.max(1) };
        crate::ui::panels::copies_grid_preview(ui, shown_rows, f.cols.max(1), f.shift);
        ui.label(
            RichText::new(tf!("Each one is {} × {} {unit}.", crate::cam::toolpath::trim(size[0]), crate::cam::toolpath::trim(size[1])))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
        crate::ui::icon_caps(ui, crate::ui::icons::Icon::BlockCopy, tr("How many"));
        ui.horizontal(|ui| {
            ui.label(tr("Rows (Y)"));
            // With data the rows come from its lines: the box shows how many it takes.
            if has_data {
                let mut taken = shown_rows;
                ui.add_enabled_ui(false, |ui| crate::ui::count_box(ui, &mut taken, 44.0))
                    .response
                    .on_hover_text(tr("With data, one copy per line of data: as many rows as that takes."));
            } else {
                crate::ui::count_box(ui, &mut f.rows, 44.0);
            }
            ui.label(tr("Columns"));
            crate::ui::count_box(ui, &mut f.cols, 44.0);
        });
    }

    /// The step each number variable takes at each copy.
    fn var_copy_steps(&self, ui: &mut egui::Ui, f: &mut VarCopyForm) {
        crate::ui::icon_caps(ui, crate::ui::icons::Icon::Variables, tr("Variables at each copy"));
        if f.steps.is_empty() {
            ui.label(
                RichText::new(tr("The document has no number variables (Edit > Document Variables)."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
        }
        for (name, step) in f.steps.iter_mut() {
            let now = self.doc.variables.iter().find(|v| v.name == *name).map_or(0.0, |v| v.value);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{name} = {name} +")).monospace());
                crate::ui::number(ui, step, 56.0);
                ui.label(RichText::new(tf!("(now {})", crate::cam::toolpath::trim(now))).size(11.5).color(crate::ui::theme::MUTED()));
            });
        }
    }
}

/// Which way the copies go, how far apart, and whether they make one group.
fn var_copy_layout_fields(ui: &mut egui::Ui, f: &mut VarCopyForm, unit: &str) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Move, tr("Which way"));
    ui.horizontal(|ui| {
        ui.label(tr("Columns"));
        if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("To the right")), (None, tr("To the left"))], usize::from(f.copy_left)) {
            f.copy_left = k == 1;
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Rows"));
        if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("Upwards")), (None, tr("Downwards"))], usize::from(f.copy_down)) {
            f.copy_down = k == 1;
        }
    });
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Measure, tr("Spacing"));
    if let Some(k) = crate::ui::pictured_pills(
        ui,
        &[(Some(crate::ui::Pic::GridGap), tr("Gap")), (Some(crate::ui::Pic::GridOffset), tr("Offset"))],
        usize::from(f.use_offset),
    ) {
        f.use_offset = k == 1;
    }
    crate::ui::panels::grid_spacing_fields(ui, f.use_offset, &mut f.dx, &mut f.dy, &mut f.shift, unit);
    ui.checkbox(&mut f.group, tr("Group Copies"));
}

/// The data the texts are filled from: which column each `##name##` takes, the lines typed in or read from a file.
fn var_copy_data_fields(ui: &mut egui::Ui, f: &mut VarCopyForm, data_names: &[String]) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Text, tr("Texts from data"));
    if data_names.is_empty() {
        ui.label(
            RichText::new(tr(
                "In a selected text, write a column's name between ## (##name##) to fill it from the data; {a} gives a variable's value.",
            ))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
        );
    } else {
        let (names, _) = read_data(&f.data, f.titles);
        for (k, name) in data_names.iter().enumerate() {
            let found = if f.titles {
                names.iter().position(|n| n == name).map(|c| tf!("column \"{}\"", names[c]))
            } else {
                Some(tf!("column {}", k + 1))
            };
            let says = found.unwrap_or_else(|| tr("no column of that name").to_string());
            ui.label(format!("{DATA_MARK}{name}{DATA_MARK} : {says}"));
        }
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut f.titles, tr("The first line holds the column names"));
    });
    ui.add(
        egui::TextEdit::multiline(&mut f.data)
            .desired_rows(4)
            .desired_width(330.0)
            .hint_text(tr("name;first name\nMartin;Anne\n..."))
            .font(egui::TextStyle::Monospace),
    );
    if ui.button(tr("Import a CSV file...")).clicked() {
        if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Data"), &["csv", "txt", "tsv"]).pick_file() {
            match crate::platform::read(&path) {
                Ok(bytes) => f.data = String::from_utf8_lossy(&bytes).to_string(),
                Err(e) => f.problem = Some(tf!("Could not read {}: {e}", path.display())),
            }
        }
    }
}

/// How many copies would be made, and what stands in the way of making them.
fn var_copy_summary(ui: &mut egui::Ui, f: &VarCopyForm, has_data: bool) {
    ui.label(RichText::new(tf!("{} copies, beside the shapes copied (the grid's first place)", App::var_copy_count(f))).strong());
    if has_data {
        ui.label(
            RichText::new(tf!(
                "One copy for each of the {} lines of data; the shapes copied stay as they are, with their ##names##.",
                App::var_copy_count(f)
            ))
            .size(11.5)
            .color(crate::ui::theme::MUTED()),
        );
    }
    // Nothing to vary: say so before copies come out all alike.
    if f.steps.iter().all(|(_, s)| s.abs() < crate::geom::NIL) && read_data(&f.data, f.titles).1.is_empty() {
        ui.label(
            RichText::new(tr("Every step is 0 and there is no data: the copies will all be the same. Give a variable a step."))
                .size(12.0)
                .color(crate::ui::theme::WARNING),
        );
    }
    if let Some(p) = &f.problem {
        ui.label(RichText::new(p).color(crate::ui::theme::ERROR));
    }
}

/// The values of the copy `k`: each variable moved on by its step, k + 1 times.
fn stepped_context(base: &crate::formula::Context, f: &VarCopyForm, k: usize) -> crate::formula::Context {
    // This copy's values: each variable moved on by its step, k times.
    let mut context = base.clone();
    context.variables = base
        .variables
        .iter()
        .map(|v| Variable {
            name: v.name.clone(),
            value: v.value + f.steps.iter().find(|(n, _)| *n == v.name).map_or(0.0, |s| s.1) * (k + 1) as f64,
        })
        .collect();
    context
}
