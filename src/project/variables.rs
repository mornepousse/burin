//! The variables of a project: what sums can use, and what follows when their values change.

use super::list::works_as_a_list;
use crate::base::formula::{self, Variable};
use crate::geometry::geom;
use crate::project::{Job, Units};
use serde::{Deserialize, Serialize};

/// The variables sums can use, by `{name}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Variables(Vec<Variable>);

works_as_a_list!(Variables of Variable);

impl Variables {
    /// What sums can use now, on this job.
    pub fn context(&self, job: &Job) -> formula::Context {
        formula::Context {
            variables: self.to_vec(),
            width: job.width,
            height: job.height,
            thickness: job.thickness,
            metric: job.units == Units::Mm,
        }
    }

    /// Makes the variables a sum names that the document doesn't have, so that the sum comes to
    /// `value`: one unknown is worked out (the sum taken as a straight line in it), others start at 0.
    /// Their names.
    pub fn create_missing(&mut self, job: &Job, sum: &str, value: f64) -> Vec<String> {
        let mut made: Vec<String> = Vec::new();
        loop {
            let context = self.context(job);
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
                    self.push(formula::Variable { name: name.clone(), value: found });
                    made.push(name);
                }
                _ => break,
            }
        }
        made
    }

    /// The names of the variables that are new, gone or of another value in `variables`.
    pub fn that_differ(&self, variables: &[Variable]) -> Vec<String> {
        variables
            .iter()
            .filter(|v| self.iter().find(|o| o.name == v.name).is_none_or(|o| o.value != v.value))
            .map(|v| v.name.clone())
            .chain(self.iter().filter(|o| !variables.iter().any(|v| v.name == o.name)).map(|o| o.name.clone()))
            .collect()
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
