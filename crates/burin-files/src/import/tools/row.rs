//! One tool as a file says it: its values by what they hold, as written, before they make a tool.

use super::fields::normalized;
use super::types::Field;

/// The values of one row of a table, or of one tool of a library.
#[derive(Clone, Debug, Default)]
pub(super) struct Row {
    values: Vec<(Field, String)>,
    /// The unit the column names said, when the row has no unit of its own.
    unit_in_names: Option<bool>,
}

impl Row {
    pub(super) fn new(unit_in_names: Option<bool>) -> Self {
        Row { values: Vec::new(), unit_in_names }
    }

    /// Keeps a value; the first one that isn't empty wins.
    pub(super) fn set(&mut self, field: Field, value: &str) {
        let value = value.trim();
        if field != Field::Ignored && !value.is_empty() && self.text(field).is_none() {
            self.values.push((field, value.to_string()));
        }
    }

    pub(super) fn text(&self, field: Field) -> Option<&str> {
        self.values.iter().find(|(f, _)| *f == field).map(|(_, v)| v.as_str())
    }

    /// The number written, with a decimal comma or point, a unit after it ("6 mm", "90°") or as a
    /// fraction ("1/4"). None when there is none, or it isn't a finite number.
    pub(super) fn number(&self, field: Field) -> Option<f64> {
        number_in(self.text(field)?)
    }

    /// Whether a value was written as a percentage.
    pub(super) fn in_percent(&self, field: Field) -> bool {
        self.text(field).is_some_and(|t| t.contains('%'))
    }

    /// Whether the row is in millimetres (true) or inches (false), if it says.
    pub(super) fn metric(&self) -> Option<bool> {
        self.text(Field::Units).and_then(unit_named).or(self.unit_in_names)
    }
}

/// The number at the start of a text.
fn number_in(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some((above, below)) = text.split_once('/') {
        let (a, b) = (plain_number(above)?, plain_number(below)?);
        return (b != 0.0).then_some(a / b).filter(|v| v.is_finite());
    }
    plain_number(text)
}

/// The digits at the start, a comma read as a point.
fn plain_number(text: &str) -> Option<f64> {
    let digits: String = text.trim().chars().take_while(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | ',' | 'e' | 'E')).collect();
    let v: f64 = digits.replace(',', ".").parse().ok()?;
    v.is_finite().then_some(v)
}

/// A unit's name: Some(true) for millimetres, Some(false) for inches.
fn unit_named(text: &str) -> Option<bool> {
    if text.contains('"') {
        return Some(false);
    }
    let n = normalized(text);
    if ["mm", "milli", "metri", "metric", "cm"].iter().any(|w| n.starts_with(w)) {
        Some(true)
    } else if ["in", "pouce", "imperial", "imp"].iter().any(|w| n.starts_with(w)) {
        Some(false)
    } else {
        None
    }
}
