//! Tool libraries of other programs, read into rows of the project's tool list: tables of tools
//! (comma, semicolon or tab between the columns, named in English or in French) and JSON tool
//! libraries, besides Burin's own tool lists.

use burin_base::i18n::tr;
use burin_cam::toolpath::Tool;

mod fields;
mod kinds;
mod library;
mod making;
mod row;
mod table;
mod tools_read;
mod types;

pub use tools_read::ToolsRead;
pub use types::LeftOutTool;

/// The tools of a file, in millimetres when `metric_when_unsaid` and the file doesn't say its
/// unit, in inches otherwise. An error says why nothing could be read.
pub fn read(bytes: &[u8], metric_when_unsaid: bool) -> Result<ToolsRead, String> {
    let text = as_text(bytes);
    let start = text.trim_start();
    if start.starts_with('[') || start.starts_with('{') {
        // Burin's own tool list first: it keeps everything a tool has.
        if let Ok(mut own) = serde_json::from_str::<Vec<Tool>>(start) {
            // A name goes into machine files: no line break of the file's own reaches them.
            for tool in &mut own {
                tool.name = burin_cam::toolpath::one_line(&tool.name);
            }
            return Ok(ToolsRead::new(own, Vec::new()));
        }
        let value: serde_json::Value =
            serde_json::from_str(start).map_err(|_| tr("This file is not a tool list Burin can read.").to_string())?;
        return made(&library::rows(&value), metric_when_unsaid);
    }
    let rows = table::rows(&text).ok_or_else(|| {
        tr("No table of tools found in this file: its first row must name the columns, a diameter among them.").to_string()
    })?;
    made(&rows, metric_when_unsaid)
}

/// The tools made from rows, and those left out.
fn made(rows: &[row::Row], metric_when_unsaid: bool) -> Result<ToolsRead, String> {
    if rows.is_empty() {
        return Err(tr("No tools found in this file.").to_string());
    }
    let mut tools = Vec::new();
    let mut left = Vec::new();
    for r in rows {
        match making::tool_from(r, metric_when_unsaid) {
            Ok(t) => tools.push(t),
            Err(why) => left.push(why),
        }
    }
    Ok(ToolsRead::new(tools, left))
}

/// The file as text: UTF-8 when it is, otherwise each byte a letter (as older spreadsheets write
/// accented letters).
fn as_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(t) => t.to_string(),
        Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
    }
}

#[cfg(test)]
mod tests;
