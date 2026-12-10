//! Text with names to fill in, and data in columns to fill them from.

/// The marks around a column of data in a text: `##name##`.
pub const DATA_MARK: &str = "##";

// Text with names to fill in, and data in columns to fill them from (copies from a table,
// a tool's name from a pattern).

/// The data's column names (or none) and its lines, each split in columns.
pub fn read_data(data: &str, titles: bool) -> (Vec<String>, Vec<Vec<String>>) {
    let sep = separator(data);
    let mut lines = data
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect::<Vec<_>>());
    let names = if titles { lines.next().unwrap_or_default() } else { Vec::new() };
    (names, lines.collect())
}

/// The column separator a piece of data uses: tab, then semicolon, else comma.
fn separator(data: &str) -> char {
    let first = data.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    if first.contains('\t') {
        '\t'
    } else if first.contains(';') {
        ';'
    } else {
        ','
    }
}

/// The names a text holds between `open` and `close` marks, in order, each once.
pub fn placeholders(text: &str, open: &str, close: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(close) else { break };
        let name = after[..end].trim().to_string();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
        rest = &after[end + close.len()..];
    }
    out
}

/// A text with each name between `open` and `close` replaced by what `value_of` gives for it
/// (left as it is otherwise).
pub fn filled(text: &str, open: &str, close: &str, value_of: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(close) else { break };
        out.push_str(&rest[..at]);
        match value_of(after[..end].trim()) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[at..at + open.len() + end + close.len()]),
        }
        rest = &after[end + close.len()..];
    }
    out.push_str(rest);
    out
}
