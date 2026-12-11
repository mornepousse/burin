//! Texts with blanks to fill, such as `{}` or `{unit}`.

/// Takes what was filled into a text's blanks, and puts it in those of its wording in another
/// language. A text that doesn't fit its template comes back as it is.
pub(super) fn refill(template: &str, wording: &str, formatted: String) -> String {
    if wording == template {
        return formatted;
    }
    let Some(mut values) = filled_in(template, &formatted) else { return formatted };
    let (words, blanks) = pieces(wording);
    let mut out = String::with_capacity(formatted.len() + 16);
    for (i, word) in words.iter().enumerate() {
        out.push_str(word);
        if let Some(blank) = blanks.get(i) {
            if let Some(at) = values.iter().position(|(b, _)| b == blank) {
                out.push_str(values.remove(at).1);
            }
        }
    }
    out
}

/// Each blank of a template with what was put in it.
fn filled_in<'a>(template: &'a str, formatted: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    let (words, blanks) = pieces(template);
    let mut values = Vec::with_capacity(blanks.len());
    let mut rest = formatted.strip_prefix(words[0])?;
    for (i, blank) in blanks.iter().enumerate() {
        let next = words[i + 1];
        let end = if i + 2 == words.len() { rest.strip_suffix(next)?.len() } else { rest.find(next)? };
        values.push((*blank, &rest[..end]));
        rest = &rest[end + next.len()..];
    }
    Some(values)
}

/// The parts of a text: words, and blanks, in turn. It starts and ends with words, if empty ones.
pub(super) fn pieces(template: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut words, mut blanks) = (Vec::new(), Vec::new());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        words.push(&rest[..open]);
        blanks.push(&rest[open..open + close + 1]);
        rest = &rest[open + close + 1..];
    }
    words.push(rest);
    (words, blanks)
}
