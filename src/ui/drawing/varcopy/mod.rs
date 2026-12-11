//! Copy with variables: the selected shapes copied again and again in rows, each copy worked out
//! with its own values. The document's number variables change by a step at each copy (a = a + 10),
//! so shapes drawn with them (sizes, places) differ from copy to copy; in a text, `{a}` takes at each
//! copy the value of the variable `a`, and `##name##` the text of the column `name` of a line of data
//! (a CSV file, its first line the column names or not): two marks, so a column isn't taken for a
//! variable. With data, there is one copy per line.

use crate::formula::{filled, placeholders, read_data, Variable, DATA_MARK};
use crate::i18n::tr;
use crate::project::constraints::add_rules_for;
use crate::project::Vector;
use crate::ui::app::*;
use crate::ui::drawing::codes::series::{make_one_size, wrong_code};
use copy_data::{CopyData, DataLine};

mod copy_data;
mod said;
mod var_copy_form;
mod window;

pub(crate) use var_copy_form::VarCopyForm;

impl App {
    /// The `##name##`s in the selected texts: columns of the data, in the order they come.
    fn data_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // Texts inside groups too: a frame and its text are often grouped.
        for v in self.chosen_vectors() {
            v.each(&mut |m: &Vector| {
                for name in m.words().map_or_else(Vec::new, |words| placeholders(words, DATA_MARK, DATA_MARK)) {
                    if !out.contains(&name) {
                        out.push(name);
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
            same_size: true,
            fill_original: false,
            problem: None,
            below: 200.0,
            place: None,
        });
    }

    /// What will keep the copies from differing as the form asks, if anything: marks nothing
    /// fills, or nothing to fill.
    fn var_copy_warnings(&self, f: &VarCopyForm) -> Vec<String> {
        let (columns, lines) = read_data(&f.data, f.titles);
        let (mut marks, mut sums) = (Vec::new(), false);
        for v in self.chosen_vectors() {
            v.each(&mut |m: &Vector| {
                marks.extend(m.words().map_or_else(Vec::new, |words| placeholders(words, "{", "}")));
                sums |= self.doc.shape_formulas.contains_key(&m.id);
            });
        }
        sums |= self
            .doc
            .constraints
            .iter()
            .any(|c| !c.formula.trim().is_empty() && c.items.iter().all(|e| self.selected.contains(&e.vector())));
        let wanted = self.data_names();
        let mut out = Vec::new();
        for v in self.chosen_vectors() {
            v.each(&mut |m: &Vector| {
                let filled_in = m.words().is_some_and(|words| !placeholders(words, "{", "}").is_empty() || words.contains(DATA_MARK));
                if let Some(font) = m.font().filter(|font| filled_in && !crate::fonts::has_font(font)) {
                    let said = tf!("This computer doesn't have the font {}: the copies' texts will be in Burin's own.", font);
                    if !out.contains(&said) {
                        out.push(said);
                    }
                }
            });
        }
        for name in marks.iter().filter(|name| !self.doc.variables.iter().any(|v| v.name == **name)) {
            let said = if columns.contains(name) {
                tf!("{} is a column of the data: write ##{}## in the text.", name, name)
            } else {
                tf!("The document has no variable called {}: its place in the text stays as it is.", name)
            };
            if !out.contains(&said) {
                out.push(said);
            }
        }
        if wanted.is_empty() && marks.is_empty() && !sums {
            out.push(tr("Nothing selected changes from copy to copy: write {a} or ##name## in a text, or a sum in a shape's size.").into());
        } else if !lines.is_empty() && wanted.is_empty() {
            out.push(tr("No selected text takes anything from the data: write a column's name between ## in it.").into());
        } else if lines.is_empty() && !wanted.is_empty() {
            out.push(tr("There is no data yet: the ##names## stay as they are.").into());
        }
        out
    }

    /// Makes the copies, or says why it can't.
    pub(crate) fn make_var_copies(&mut self, f: &VarCopyForm) -> Result<usize, String> {
        let chosen: Vec<Vector> = self.chosen_vectors().cloned().collect();
        if chosen.is_empty() {
            return Err(tr("Select the shapes to copy first.").into());
        }
        let (names, lines) = read_data(&f.data, f.titles);
        let data = CopyData { names, lines, data_names: self.data_names(), titles: f.titles };
        let count = f.count();
        if count == 0 && !f.fill_original {
            return Err(tr("One column and one line hold only the shapes copied: ask for more.").into());
        }
        if count > 2000 {
            return Err(tr("That makes more than 2000 copies.").into());
        }
        let (mut made, mut contexts) = self.var_copy_shapes(f, &chosen, &data, count)?;
        self.checkpoint();
        if f.fill_original {
            // The first ones made stand where the shapes copied are, and take their place.
            contexts.remove(0);
            for filled in made.drain(..chosen.len()) {
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == filled.id) {
                    *v = filled;
                }
            }
        }
        let (copies, new_rules) = match self.number_copies(made, &chosen, &contexts) {
            Ok(numbered) => numbered,
            Err(why) => {
                self.do_undo();
                return Err(why);
            }
        };
        let new_ids: Vec<u64> = copies.iter().map(|c| c.id).collect();
        for one in copies.chunks(chosen.len()) {
            self.doc.vectors.extend_from_slice(one);
            // A copy of a piece is a piece of its own, and a text on a curve follows its copy's.
            let pairs: Vec<(u64, u64)> = chosen.iter().zip(one).map(|(v, copy)| (v.id, copy.id)).collect();
            self.doc.pieces_mut().sort_out_copies(&pairs.iter().map(|p| p.1).collect::<Vec<_>>());
            self.doc.join_copies_to_toolpaths(&pairs);
        }
        if !add_rules_for(&mut self.doc, new_rules, &new_ids) {
            self.do_undo();
            return Err(tr("The copies' dimensions can't all be met with these values.").into());
        }
        if f.group {
            // As Copies in a grid: the shapes copied and the copies, one group.
            let mut all: Vec<u64> = chosen.iter().map(|v| v.id).collect();
            all.extend(new_ids.iter().copied());
            self.keep_rules(|a| a.group_now(all));
        } else if !new_ids.is_empty() {
            self.selected = new_ids;
        }
        self.dirty = true;
        if f.fill_original {
            self.note_changed_shapes();
        }
        self.status = tn!(count, "{} copy made.", "{} copies made.", count);
        Ok(count)
    }

    /// The shapes of every copy, each worked out with its own values and put at its place in the
    /// grid, and the values each copy was worked out with; those of the shapes copied first when
    /// they are to be filled in too.
    fn var_copy_shapes(
        &self,
        f: &VarCopyForm,
        chosen: &[Vector],
        data: &CopyData,
        count: usize,
    ) -> Result<(Vec<Vector>, Vec<crate::formula::Context>), String> {
        let base = self.doc.variables.context(&self.doc.job);
        // The shapes' size, for a step given as the space between copies.
        let size = self.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        let cols = f.cols.max(1);
        // From one copy to the next, as Copies in a grid: to the left and downwards when asked.
        let (w, h) = if f.use_offset { (f.dx, f.dy) } else { (size[0] + f.dx, size[1] + f.dy) };
        let (w, h) = (if f.copy_left { -w } else { w }, if f.copy_down { -h } else { h });
        let mut made: Vec<Vector> = Vec::new();
        let mut contexts = Vec::with_capacity(count + 1);
        // The grid's first place is that of the shapes copied.
        for place in usize::from(!f.fill_original)..=count {
            let source = f.source(place);
            let context = stepped_context(&base, f, source.steps);
            let (row, col) = ((place / cols) as f64, (place % cols) as f64);
            let shift = [col * w + row * f.shift[0], row * h + col * f.shift[1]];
            for v in chosen {
                let copy = self.copy_with_values(v, &context, data.line(source.line), shift)?;
                if let Some(why) = wrong_code(&copy) {
                    return Err(f.naming(source, data, &why));
                }
                made.push(copy);
            }
            contexts.push(context);
        }
        if f.same_size {
            make_one_size(&mut made, chosen.len());
        }
        Ok((made, contexts))
    }

    /// One shape of a copy: worked out with the copy's values, its texts filled from the copy's
    /// line of data, and moved by `shift`.
    fn copy_with_values(&self, v: &Vector, context: &crate::formula::Context, line: DataLine, shift: [f64; 2]) -> Result<Vector, String> {
        let mut c = v.clone();
        // Each shape of it, those inside groups too, where the group is now: shapes drawn with
        // sums worked out with this copy's values, texts filled from its line of data and its
        // variables.
        self.doc.shape_formulas.work_out(&mut c, &self.doc.job, context)?;
        let mut refilled = false;
        c.each_mut(&mut |m: &mut Vector| {
            let Some(words) = m.words() else { return };
            let now = filled_in(words, context, line);
            if now != words {
                m.set_words(now);
                refilled = true;
            }
        });
        if refilled {
            // A group's own lines are its members': gathered again after they changed.
            c.refresh_group_paths();
        }
        c.each_mut(&mut |m: &mut Vector| m.shift(shift[0], shift[1]));
        Ok(c)
    }

    /// Gives the copies their own numbers and puts them on the sheet showing, and copies for each
    /// the rules between the shapes copied.
    fn number_copies(
        &mut self,
        made: Vec<Vector>,
        chosen: &[Vector],
        contexts: &[crate::formula::Context],
    ) -> Result<(Vec<Vector>, Vec<crate::project::constraints::Constraint>), String> {
        // The rules between the shapes copied go with each copy; a dimension typed with a sum takes
        // the copy's value (and keeps it: the copy no longer follows the variable).
        let rules: Vec<crate::project::constraints::Constraint> =
            self.doc.constraints.iter().filter(|c| c.items.iter().all(|e| chosen.iter().any(|v| v.id == e.vector()))).cloned().collect();
        let per_copy = chosen.len();
        let mut copies: Vec<Vector> = made;
        let mut new_rules = Vec::new();
        for (k, chunk) in copies.chunks_mut(per_copy).enumerate() {
            let mut map: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
            for (c, v) in chunk.iter_mut().zip(chosen) {
                c.each_mut(&mut |m: &mut Vector| {
                    m.id = self.doc.next_id.take();
                    m.sheet = self.doc.active_sheet;
                });
                map.insert(v.id, c.id);
            }
            let context = &contexts[k];
            for r in &rules {
                let mut copy = r.clone();
                copy.items = r.items.iter().map(|e| e.on_vector(map[&e.vector()])).collect();
                if !r.formula.trim().is_empty() {
                    let shown = crate::formula::evaluate(&r.formula, context)
                        .map_err(|e| tf!("{} ({}): {}", r.kind.name(), r.formula, e.text()))?;
                    // An angle typed as seen at its corner, counted as the rule counts it.
                    copy.value = r.rule_value(&self.doc, shown);
                    copy.formula.clear();
                }
                new_rules.push(copy);
            }
        }
        Ok((copies, new_rules))
    }
}

/// A text with its marks filled: `{a}` by a variable's value, `##name##` by the column of that
/// name in the copy's line of data.
fn filled_in(words: &str, context: &crate::formula::Context, line: DataLine) -> String {
    let variable = |name: &str| -> Option<String> {
        context
            .variables
            .iter()
            .find(|v| v.name == name)
            .map(|v| crate::cam::toolpath::trim((v.value * 10_000.0).round() / 10_000.0).trim_end_matches(".0").to_string())
    };
    let column = |name: &str| line.column(name);
    filled(&filled(words, DATA_MARK, DATA_MARK, &column), "{", "}", &variable)
}

/// The values once each variable has moved on by its step, so many times.
fn stepped_context(base: &crate::formula::Context, f: &VarCopyForm, steps: usize) -> crate::formula::Context {
    let mut context = base.clone();
    context.variables = base
        .variables
        .iter()
        .map(|v| Variable {
            name: v.name.clone(),
            value: v.value + f.steps.iter().find(|(n, _)| *n == v.name).map_or(0.0, |s| s.1) * steps as f64,
        })
        .collect();
    context
}
