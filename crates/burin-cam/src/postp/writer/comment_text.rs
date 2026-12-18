//! Text from elsewhere made safe to stand in a comment of a machine file: it neither ends the
//! comment early nor starts one the machine acts on.

/// Words that make some machines act on a comment that starts with them and a comma: show it, write
/// it to a file, stop. Ordinary words, so a name that only starts with one is left alone.
const ACTED_ON_WITH_COMMA: [&str; 4] = ["debug", "print", "log", "abort"];

/// Words a machine acts on at the start of a comment that are no ordinary words, some taking no comma
/// (`LOGCLOSE`, `PROBEOPEN file`): open or empty a file, run a script, show a message. Guarded whatever
/// follows them.
const ACTED_ON_ANY_WAY: [&str; 9] = ["msg", "logopen", "logappend", "logclose", "py", "pyrun", "pyreload", "probeopen", "probeclose"];

/// A name or other text field as it can stand inside a comment of the line, `after` being what
/// the line has after it: it must not close the comment early, nor open one that swallows the
/// rest. Brackets the file's own list left are changed, all but one group that ends the text when no
/// other field comes after it on the line, `(End Mill (3 mm))`, as some machines' own files have
/// it: a machine that ends the comment at that group's bracket then finds only the file's own
/// words after it, never another name.
pub(super) fn in_one_comment(text: String, after: &str) -> String {
    let opens = text.matches('(').count();
    let closes = text.matches(')').count();
    let one_group_at_end = opens == 1 && closes == 1 && text.ends_with(')') && text.find('(') < text.find(')');
    if opens + closes == 0 || (one_group_at_end && !after.contains('[')) {
        text
    } else {
        text.replace('(', "[").replace(')', "]")
    }
}

/// Text that may start a comment, `after` being what the line has after it, with a mark in front when
/// it starts with a word a machine acts on: one of [`ACTED_ON_ANY_WAY`], or one of
/// [`ACTED_ON_WITH_COMMA`] with a comma after it (spaces allowed before the comma), in the text or,
/// when the text is only that word, in what comes after it on the line.
pub(super) fn not_acted_on(text: String, after: &str) -> String {
    let start = text.trim_start();
    let word = start.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let rest = start.get(word.len()..).unwrap_or("").trim_start();
    let next_is_comma = rest.starts_with(',') || (rest.is_empty() && after.trim_start().starts_with([',', '[']));
    if ACTED_ON_ANY_WAY.contains(&word.as_str()) || (ACTED_ON_WITH_COMMA.contains(&word.as_str()) && next_is_comma) {
        format!("_{text}")
    } else {
        text
    }
}

/// The lines of a multi-line variable: blank ones go, and a line stops at a carriage return. With
/// nothing in it there is still one line, empty.
pub(super) fn note_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.split('\r').next().unwrap_or("")).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        vec![""]
    } else {
        lines
    }
}
