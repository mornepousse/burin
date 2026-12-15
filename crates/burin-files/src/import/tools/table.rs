//! Tables of tools: a row naming the columns, then a tool a row, with commas, semicolons or tabs
//! between the values and quotes around those that hold one.

use super::fields::{field_of, unit_in_name};
use super::row::Row;
use super::types::Field;

/// How many rows at the top may come before the one naming the columns (a title, a blank line).
const ROWS_BEFORE_NAMES: usize = 5;

/// The tools of a table, a row each; None when no row names its columns with a diameter among them.
pub(super) fn rows(text: &str) -> Option<Vec<Row>> {
    let separator = separator_of(text);
    let cells = cells(text, separator);
    let at = cells.iter().take(ROWS_BEFORE_NAMES).position(|r| names_columns(r))?;
    let names = cells.get(at)?;
    let fields: Vec<Option<Field>> = names.iter().map(|n| field_of(n)).collect();
    let unit = names.iter().find_map(|n| unit_in_name(n));
    let percent: Vec<bool> = names.iter().map(|n| n.contains('%') || n.to_lowercase().contains("percent")).collect();
    let mut rows = Vec::new();
    for line in cells.iter().skip(at + 1) {
        if line.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let mut row = Row::new(unit);
        for (i, cell) in line.iter().enumerate() {
            let Some(Some(field)) = fields.get(i) else { continue };
            // A percentage said by the column's name is said by its values too.
            if percent.get(i) == Some(&true) && !cell.contains('%') && !cell.trim().is_empty() {
                row.set(*field, &format!("{cell}%"));
            } else {
                row.set(*field, cell);
            }
        }
        rows.push(row);
    }
    Some(rows)
}

/// Whether a row names the columns: a diameter, and something else Burin knows.
fn names_columns(row: &[String]) -> bool {
    let known: Vec<Field> = row.iter().filter_map(|n| field_of(n)).collect();
    known.contains(&Field::Diameter) && known.len() >= 2
}

/// The separator of the first line that has one: a tab, else a semicolon when there are more of
/// them than of commas, else a comma.
fn separator_of(text: &str) -> char {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    if line.contains('\t') {
        '\t'
    } else if line.matches(';').count() > line.matches(',').count() {
        ';'
    } else {
        ','
    }
}

/// The values of each line; a value in quotes may hold the separator, a line break, or a quote
/// written twice.
fn cells(text: &str, separator: char) -> Vec<Vec<String>> {
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            c if c == separator && !quoted => line.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                line.push(std::mem::take(&mut cell));
                lines.push(std::mem::take(&mut line));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !line.is_empty() {
        line.push(cell);
        lines.push(line);
    }
    lines
}
