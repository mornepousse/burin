//! The file variables are exported to and imported from.

use crate::formula::{self};
use crate::i18n::tr;

/// The extension for a file of document variables.
pub(super) const DOCVARS_EXTENSION: &str = "DocVars";

/// The newest version of that file that is read.
const DOCVARS_VERSION: u32 = 1;

/// The value that means "none", never kept as a variable.
const NO_VALUE: f64 = 1.7976931348623157e308;

/// The variables as a `.DocVars` file.
pub(super) fn docvars_text(rows: &[(String, f64)]) -> String {
    let mut out = format!("[DocumentVariables]\nVersion={DOCVARS_VERSION}\n\n[Variables]\n");
    for (name, value) in rows {
        out.push_str(&format!("{}={value}\n", name.trim()));
    }
    out
}

/// Reads a `.DocVars` file into the rows: same name, new value; new names added at the
/// end. Returns how many were left out for a name that can't be used.
pub(in crate::ui) fn read_docvars(text: &str, rows: &mut Vec<(String, f64)>) -> Result<usize, String> {
    let mut section = String::new();
    let mut version = None;
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(tr("This isn't a file of document variables.").into());
        };
        let (key, value) = (key.trim(), value.trim());
        match section.as_str() {
            "DocumentVariables" if key == "Version" => version = value.parse::<u32>().ok(),
            "Variables" => {
                let v = value.parse::<f64>().map_err(|_| tf!("{} has no number: {}", key, value))?;
                found.push((key.to_string(), v));
            }
            _ => {}
        }
    }
    match version {
        Some(v) if v <= DOCVARS_VERSION => {}
        Some(_) => return Err(tr("This file of document variables is from a newer version.").into()),
        None => return Err(tr("This isn't a file of document variables.").into()),
    }
    let mut skipped = 0;
    for (name, value) in found {
        // A name that can't be one, or the largest number (the
        // mark for "no value"), is left out.
        if !formula::valid_name(&name) || value == NO_VALUE {
            skipped += 1;
            continue;
        }
        match rows.iter_mut().find(|(n, _)| n.trim() == name) {
            Some(row) => row.1 = value,
            None => rows.push((name, value)),
        }
    }
    Ok(skipped)
}
