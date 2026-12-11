//! The variables of a project: what sums can use, and what follows when their values change.

use super::Doc;
use crate::base::formula::{self, Variable};
use crate::cam::toolpath::Op;
use crate::geometry::geom;
use crate::project::{Units, Vector};

impl Doc {
    /// What sums can use now.
    pub fn formula_context(&self) -> formula::Context {
        let job = &self.job;
        formula::Context {
            variables: self.variables.clone(),
            width: job.width,
            height: job.height,
            thickness: job.thickness,
            metric: job.units == Units::Mm,
        }
    }

    /// Makes the variables a sum names that the document doesn't have, so that the sum comes to
    /// `value`: one unknown is worked out (the sum taken as a straight line in it), others start at 0.
    /// Their names.
    pub fn create_missing_variables(&mut self, sum: &str, value: f64) -> Vec<String> {
        let mut made: Vec<String> = Vec::new();
        loop {
            let context = self.formula_context();
            match formula::evaluate(sum, &context) {
                Err(formula::FormulaError::Unknown(name)) if formula::valid_name(&name) && !made.contains(&name) => {
                    let with = |v: f64| {
                        let mut c = context.clone();
                        c.variables.push(formula::Variable { name: name.clone(), value: v });
                        formula::evaluate(sum, &c).ok()
                    };
                    // The value of this one that gives `value`, if the others are known.
                    let found = match (with(0.0), with(1.0)) {
                        (Some(a), Some(b)) if (b - a).abs() > geom::NIL => (value - a) / (b - a),
                        _ => 0.0,
                    };
                    // Tidy: measuring leaves crumbs (10.000000000000002).
                    let found = (found * 1e6).round() / 1e6;
                    self.variables.push(formula::Variable { name: name.clone(), value: found });
                    made.push(name);
                }
                _ => break,
            }
        }
        made
    }

    /// The names of the variables that are new, gone or of another value in `variables`.
    pub fn variables_that_differ(&self, variables: &[Variable]) -> Vec<String> {
        variables
            .iter()
            .filter(|v| self.variables.iter().find(|o| o.name == v.name).is_none_or(|o| o.value != v.value))
            .map(|v| v.name.clone())
            .chain(self.variables.iter().filter(|o| !variables.iter().any(|v| v.name == o.name)).map(|o| o.name.clone()))
            .collect()
    }

    /// The toolpaths' settings with their sums worked out with `context`, and whether that changed
    /// any: all of them, or the sum that breaks.
    pub fn ops_with(&self, context: &formula::Context) -> Result<Vec<(Op, bool)>, String> {
        let mut ops = Vec::new();
        for t in &self.toolpaths {
            let mut op = t.op.clone();
            let moved = t.op.formulas.apply(&mut op, context).map_err(|e| tf!("{}: {}", t.op.name, e.text()))?;
            ops.push((op, moved));
        }
        Ok(ops)
    }

    /// The shapes whose lines aren't what they were.
    pub fn reshaped_since(&self, before: &[Vector]) -> Vec<u64> {
        self.vectors.iter().filter(|v| before.iter().find(|b| b.id == v.id).is_none_or(|b| b.paths != v.paths)).map(|v| v.id).collect()
    }

    /// Gives the toolpaths these settings (`ops_with`). The names of those that need working out
    /// again: the ones that changed, use a variable that did, or cut a shape that was redrawn.
    pub fn take_ops(&mut self, ops: Vec<(Op, bool)>, changed: &[String], reshaped: &[u64]) -> Vec<String> {
        let mut behind = Vec::new();
        for (t, (op, moved)) in self.toolpaths.iter_mut().zip(ops) {
            let uses = changed.iter().any(|name| t.op.formulas.uses(name));
            t.op = op;
            // A toolpath on a redrawn shape needs working out again too.
            let on_reshaped = t.op.source.iter().any(|id| reshaped.contains(id));
            if moved || uses || on_reshaped {
                behind.push(t.op.name.clone());
            }
        }
        behind
    }
}

/// What's wrong with the names of these variables, if anything.
pub fn variables_problem(rows: &[(String, f64)]) -> Option<String> {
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
