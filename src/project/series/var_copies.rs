//! Copies with variables: shapes copied again and again in rows, each copy worked out with its own
//! values. The number variables change by a step at each copy, so shapes drawn with them differ; in
//! a text, `{a}` takes at each copy the value of the variable `a`, and `##name##` the text of the
//! column `name` of a line of data: two marks, so a column isn't taken for a variable. With data,
//! there is one copy per line.

use super::codes::{make_one_size, wrong_code};
use super::copy_data::{CopyData, DataLine};
use crate::base::formula::{filled, has_marks, placeholders, read_data, Context, Variable, DATA_MARK};
use crate::base::i18n::tr;
use crate::project::constraints::{add_rules_for, Constraint};
use crate::project::{Doc, Vector};

/// The copies asked for.
#[derive(Clone, Debug)]
pub struct VarCopies {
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
    /// All the codes as large as the one of the longest text.
    pub same_size: bool,
    /// The shapes copied are filled in too, as the first of the copies.
    pub fill_original: bool,
}

impl VarCopies {
    /// How many copies it makes: the grid of columns and lines holds the shapes copied in its
    /// first place, so the copies fill the rest; with data, one copy per line of it, the shapes
    /// copied taking the first when they are filled in too.
    pub fn count(&self) -> usize {
        let (_, lines) = read_data(&self.data, self.titles);
        if lines.is_empty() {
            (self.cols.max(1) * self.rows.max(1)).saturating_sub(1)
        } else {
            lines.len() - usize::from(self.fill_original)
        }
    }

    /// What copy `k` is filled from, the shapes copied being 0 and the first copy 1.
    fn source(&self, k: usize) -> Source {
        Source { steps: k, line: if self.fill_original { Some(k) } else { k.checked_sub(1) } }
    }

    /// Says which copy, or which line of the data, something wrong is in.
    fn naming(&self, source: Source, data: &CopyData, why: &str) -> String {
        match source.line.filter(|_| !data.lines.is_empty()) {
            Some(line) => tf!("Line {} of the data: {}", line + 1 + usize::from(self.titles), why),
            None => tf!("Copy {}: {}", source.steps, why),
        }
    }

    /// What will keep the copies from differing as the form asks, if anything: marks nothing
    /// fills, or nothing to fill.
    pub fn warnings(&self, doc: &Doc, chosen: &[&Vector]) -> Vec<String> {
        let (columns, lines) = read_data(&self.data, self.titles);
        let (mut marks, mut sums) = (Vec::new(), false);
        for v in chosen {
            v.each(&mut |m: &Vector| {
                marks.extend(m.words().map_or_else(Vec::new, |words| placeholders(words, "{", "}")));
                sums |= doc.shape_formulas.contains_key(&m.id);
            });
        }
        sums |= doc
            .constraints
            .iter()
            .any(|c| !c.formula.trim().is_empty() && c.items.iter().all(|e| chosen.iter().any(|v| v.id == e.vector())));
        let wanted = data_names(chosen);
        let mut out = Vec::new();
        for v in chosen {
            v.each(&mut |m: &Vector| {
                let filled_in = m.words().is_some_and(|words| !placeholders(words, "{", "}").is_empty() || words.contains(DATA_MARK));
                if let Some(font) = m.font().filter(|font| filled_in && !crate::geometry::fonts::has_font(font)) {
                    let said = tf!("This computer doesn't have the font {}: the copies' texts will be in Burin's own.", font);
                    if !out.contains(&said) {
                        out.push(said);
                    }
                }
            });
        }
        for name in marks.iter().filter(|name| !doc.variables.iter().any(|v| v.name == **name)) {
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

    /// The copies of these shapes worked out, or why they can't be.
    pub fn prepare(&self, doc: &Doc, chosen: Vec<Vector>) -> Result<CopiesToAdd, String> {
        if chosen.is_empty() {
            return Err(tr("Select the shapes to copy first.").into());
        }
        let (names, lines) = read_data(&self.data, self.titles);
        let data_names = data_names(&chosen.iter().collect::<Vec<_>>());
        let data = CopyData { names, lines, data_names, titles: self.titles };
        let count = self.count();
        if count == 0 && !self.fill_original {
            return Err(tr("One column and one line hold only the shapes copied: ask for more.").into());
        }
        if count > 2000 {
            return Err(tr("That makes more than 2000 copies.").into());
        }
        let (made, contexts) = self.shapes(doc, &chosen, &data, count)?;
        Ok(CopiesToAdd { count, chosen, made, contexts, fill_original: self.fill_original })
    }

    /// The shapes of every copy, each worked out with its own values and put at its place in the
    /// grid, and the values each copy was worked out with; those of the shapes copied first when
    /// they are to be filled in too.
    fn shapes(&self, doc: &Doc, chosen: &[Vector], data: &CopyData, count: usize) -> Result<(Vec<Vector>, Vec<Context>), String> {
        let base = doc.variables.context(&doc.job);
        // The shapes' size, for a step given as the space between copies.
        let size = crate::geometry::geom::bbox(chosen.iter().flat_map(|v| v.paths.iter()))
            .map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        let cols = self.cols.max(1);
        // From one copy to the next, as Copies in a grid: to the left and downwards when asked.
        let (w, h) = if self.use_offset { (self.dx, self.dy) } else { (size[0] + self.dx, size[1] + self.dy) };
        let (w, h) = (if self.copy_left { -w } else { w }, if self.copy_down { -h } else { h });
        let mut made: Vec<Vector> = Vec::new();
        let mut contexts = Vec::with_capacity(count + 1);
        // The grid's first place is that of the shapes copied.
        for place in usize::from(!self.fill_original)..=count {
            let source = self.source(place);
            let context = self.stepped_context(&base, source.steps);
            let (row, col) = ((place / cols) as f64, (place % cols) as f64);
            let shift = [col * w + row * self.shift[0], row * h + col * self.shift[1]];
            for v in chosen {
                let copy = copy_with_values(doc, v, &context, data.line(source.line), shift)?;
                if let Some(why) = wrong_code(&copy) {
                    return Err(self.naming(source, data, &why));
                }
                made.push(copy);
            }
            contexts.push(context);
        }
        if self.same_size {
            make_one_size(&mut made, chosen.len());
        }
        Ok((made, contexts))
    }

    /// Each text with marks in it, filled in as in the first copy and in the last.
    pub fn first_and_last(&self, doc: &Doc, chosen: &[&Vector]) -> Vec<(String, String)> {
        let mut texts: Vec<String> = Vec::new();
        for v in chosen {
            v.each(&mut |m: &Vector| texts.extend(m.words().filter(|words| has_marks(words)).map(str::to_string)));
        }
        texts.dedup();
        let (names, lines) = read_data(&self.data, self.titles);
        let data = CopyData { names, lines, data_names: data_names(chosen), titles: self.titles };
        let base = doc.variables.context(&doc.job);
        let (first, last) = (usize::from(!self.fill_original), self.count());
        if last < first {
            return Vec::new();
        }
        let says = |words: &str, place: usize| {
            let source = self.source(place);
            filled_in(words, &self.stepped_context(&base, source.steps), data.line(source.line)).replace('\n', " ")
        };
        texts.iter().map(|words| (says(words, first), says(words, last))).collect()
    }

    /// The values once each variable has moved on by its step, so many times.
    fn stepped_context(&self, base: &Context, steps: usize) -> Context {
        let mut context = base.clone();
        context.variables = base
            .variables
            .iter()
            .map(|v| Variable {
                name: v.name.clone(),
                value: v.value + self.steps.iter().find(|(n, _)| *n == v.name).map_or(0.0, |s| s.1) * steps as f64,
            })
            .collect();
        context
    }
}

/// Copies worked out, to add to the project.
pub struct CopiesToAdd {
    pub count: usize,
    /// The shapes copied.
    pub chosen: Vec<Vector>,
    /// The shapes of each copy, one copy after another; first those that take the place of the
    /// shapes copied, when they are filled in too.
    made: Vec<Vector>,
    /// The values each copy was worked out with.
    contexts: Vec<Context>,
    fill_original: bool,
}

impl CopiesToAdd {
    /// Adds the copies to the project and gives their ids, or says why it can't: the project is
    /// then to be put back as it was.
    pub fn add_to(mut self, doc: &mut Doc) -> Result<Vec<u64>, String> {
        let chosen = &self.chosen;
        if self.fill_original {
            // The first ones made stand where the shapes copied are, and take their place.
            self.contexts.remove(0);
            for filled in self.made.drain(..chosen.len()) {
                if let Some(v) = doc.vectors.iter_mut().find(|v| v.id == filled.id) {
                    *v = filled;
                }
            }
        }
        let (copies, new_rules) = numbered(doc, self.made, chosen, &self.contexts)?;
        let new_ids: Vec<u64> = copies.iter().map(|c| c.id).collect();
        for one in copies.chunks(chosen.len()) {
            doc.vectors.extend_from_slice(one);
            // A copy of a piece is a piece of its own, and a text on a curve follows its copy's.
            let pairs: Vec<(u64, u64)> = chosen.iter().zip(one).map(|(v, copy)| (v.id, copy.id)).collect();
            doc.pieces_mut().sort_out_copies(&pairs.iter().map(|p| p.1).collect::<Vec<_>>());
            doc.join_copies_to_toolpaths(&pairs);
        }
        if !add_rules_for(doc, new_rules, &new_ids) {
            return Err(tr("The copies' dimensions can't all be met with these values.").into());
        }
        Ok(new_ids)
    }
}

/// The `##name##`s in the selected texts: columns of the data, in the order they come.
pub fn data_names(chosen: &[&Vector]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Texts inside groups too: a frame and its text are often grouped.
    for v in chosen {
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

/// One shape of a copy: worked out with the copy's values, its texts filled from the copy's
/// line of data, and moved by `shift`.
fn copy_with_values(doc: &Doc, v: &Vector, context: &Context, line: DataLine, shift: [f64; 2]) -> Result<Vector, String> {
    let mut c = v.clone();
    // Each shape of it, those inside groups too, where the group is now: shapes drawn with
    // sums worked out with this copy's values, texts filled from its line of data and its
    // variables.
    doc.shape_formulas.work_out(&mut c, &doc.job, context)?;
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
fn numbered(doc: &mut Doc, made: Vec<Vector>, chosen: &[Vector], contexts: &[Context]) -> Result<(Vec<Vector>, Vec<Constraint>), String> {
    // The rules between the shapes copied go with each copy; a dimension typed with a sum takes
    // the copy's value (and keeps it: the copy no longer follows the variable).
    let rules: Vec<Constraint> =
        doc.constraints.iter().filter(|c| c.items.iter().all(|e| chosen.iter().any(|v| v.id == e.vector()))).cloned().collect();
    let per_copy = chosen.len();
    let mut copies: Vec<Vector> = made;
    let mut new_rules = Vec::new();
    for (k, chunk) in copies.chunks_mut(per_copy).enumerate() {
        let mut map: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        for (c, v) in chunk.iter_mut().zip(chosen) {
            c.each_mut(&mut |m: &mut Vector| {
                m.id = doc.next_id.take();
                m.sheet = doc.active_sheet;
            });
            map.insert(v.id, c.id);
        }
        let context = &contexts[k];
        for r in &rules {
            let mut copy = r.clone();
            copy.items = r.items.iter().map(|e| e.on_vector(map[&e.vector()])).collect();
            if !r.formula.trim().is_empty() {
                let shown = crate::base::formula::evaluate(&r.formula, context)
                    .map_err(|e| tf!("{} ({}): {}", r.kind.name(), r.formula, e.text()))?;
                // An angle typed as seen at its corner, counted as the rule counts it.
                copy.value = r.rule_value(doc, shown);
                copy.formula.clear();
            }
            new_rules.push(copy);
        }
    }
    Ok((copies, new_rules))
}

/// A text with its marks filled: `{a}` by a variable's value, `##name##` by the column of that
/// name in the copy's line of data.
fn filled_in(words: &str, context: &Context, line: DataLine) -> String {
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

/// What a copy is filled from.
#[derive(Clone, Copy)]
struct Source {
    /// How many steps its variables have moved on by.
    steps: usize,
    /// Its line of the data, counted from 0.
    line: Option<usize>,
}
