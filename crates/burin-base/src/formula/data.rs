//! Text with names to fill in, and data in columns to fill them from.

use super::table::Separator;

/// The marks around a column of data in a text: `##name##`.
pub const DATA_MARK: &str = "##";
/// The most digits a name can ask for (`{a:4}` asks for four).
const MOST_DIGITS: usize = 20;

// Text with names to fill in, and data in columns to fill them from (copies from a table,
// a tool's name from a pattern).

/// The data's column names (or none) and its lines, each split in columns.
pub fn read_data(data: &str, titles: bool) -> (Vec<String>, Vec<Vec<String>>) {
    let mut lines = Separator::of(data).lines(data).into_iter();
    let names = if titles { lines.next().unwrap_or_default() } else { Vec::new() };
    (names, lines.collect())
}

/// The names a text holds between `open` and `close` marks, in order, each once, without the
/// number of digits they ask for.
pub fn placeholders(text: &str, open: &str, close: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(close) else { break };
        let name = after[..end].trim();
        let name = digits_asked(name).map_or(name, |(name, _)| name).to_string();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
        rest = &after[end + close.len()..];
    }
    out
}

/// Whether a text holds `{a}` or `##column##`, to be filled in for each copy.
pub fn has_marks(text: &str) -> bool {
    !placeholders(text, "{", "}").is_empty() || !placeholders(text, DATA_MARK, DATA_MARK).is_empty()
}

/// The text with `f` done to all of it but its `{a}` and `##column##`.
pub fn outside_marks(text: &str, f: impl Fn(&str) -> String) -> String {
    let next = |rest: &str| {
        let mark = |open: &str, close: &str| {
            let from = rest.find(open)?;
            let name = from + open.len();
            Some((from, name + rest[name..].find(close)? + close.len()))
        };
        [mark("{", "}"), mark(DATA_MARK, DATA_MARK)].into_iter().flatten().min()
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some((from, to)) = next(rest) {
        out.push_str(&f(&rest[..from]));
        out.push_str(&rest[from..to]);
        rest = &rest[to..];
    }
    out + &f(rest)
}

/// A text with each name between `open` and `close` replaced by what `value_of` gives for it
/// (left as it is otherwise). A name can ask for its number in so many digits, zeros put in front:
/// `A-{a:4}` gives A-0007.
pub fn filled(text: &str, open: &str, close: &str, value_of: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(close) else { break };
        out.push_str(&rest[..at]);
        match value_in_digits(after[..end].trim(), value_of) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[at..at + open.len() + end + close.len()]),
        }
        rest = &after[end + close.len()..];
    }
    out.push_str(rest);
    out
}

/// What fills a name: its value, in as many digits as it asks for.
fn value_in_digits(name: &str, value_of: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    // A column of the data may really be called "size:2": it comes before a number of digits.
    value_of(name).or_else(|| {
        let (name, digits) = digits_asked(name)?;
        Some(zeros_in_front(&value_of(name)?, digits))
    })
}

/// The name and the number of digits of `name:digits`.
fn digits_asked(text: &str) -> Option<(&str, usize)> {
    let (name, digits) = text.rsplit_once(':')?;
    let digits = digits.trim().parse().ok().filter(|d| (1..=MOST_DIGITS).contains(d))?;
    Some((name.trim(), digits))
}

/// A number with zeros in front until its whole part has so many digits. What isn't a number stays
/// as it is.
fn zeros_in_front(text: &str, digits: usize) -> String {
    let (minus, number) = text.strip_prefix('-').map_or(("", text), |n| ("-", n));
    let all_digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let is_number = match number.split_once(['.', ',']) {
        Some((whole, decimals)) => all_digits(whole) && all_digits(decimals),
        None => all_digits(number),
    };
    if !is_number {
        return text.to_string();
    }
    let whole = number.find(['.', ',']).unwrap_or(number.len());
    format!("{minus}{}{number}", "0".repeat(digits.saturating_sub(whole)))
}
