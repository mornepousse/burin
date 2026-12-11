//! Sums typed into number boxes, and the document's variables they can use.
//!
//! The rules:
//! - A box holds a sum, not a number, as soon as it has anything but digits, dots, commas, spaces and tabs,
//!   or a minus sign anywhere but first.
//! - Working it out: every `=` is dropped, then quotes and spaces; `{name}` becomes the
//!   variable's value; `P` or `p` becomes 3.1415927, `M` or `m` 25.4 (millimetres in an inch),
//!   `I` or `i` 0.03937 (inches in a millimetre); `W`, `w`, `X` or `x` the job's width, `H`, `h`, `Y` or `y` its
//!   height, `T`, `t`, `Z` or `z` its thickness; each `'` makes all before it feet; commas become
//!   dots. What's left is `+ - * / ^ !` and brackets.
//! - Ranks: `+ -` 1, `* /` 2, `^ !` 3, brackets 10, numbers 11. A minus first, or
//!   right after `! ( ) * + - / ^`, belongs to the number. The sum is split at its rightmost operator of lowest
//!   rank, so every operator goes left to right, and worked out: `!` multiplies
//!   1 × 2 × … × n.
//! - What can go wrong: an error in the sum, brackets that don't pair up, two dots in one
//!   number, dividing by zero. A name the document doesn't have stops it too.
//! - A variable's name starts with a letter, then letters, digits or `_`, and is matched
//!   exactly, capitals and all. Each is saved as its name and its value.
//! - The answer shows as `sum = value unit`, to 4 places in inches and 3 in millimetres.

pub use context::{context, set_context, Context, Variable};
pub use data::{filled, has_marks, outside_marks, placeholders, read_data, DATA_MARK};
pub use formula_error::FormulaError;
use parser::Parser;
pub use table::{first_line, text_of_file, Separator};

mod context;
mod data;
mod formula_error;
mod parser;
mod table;

/// What the letter `p` stands for in a sum: pi, rounded to seven places.
const PI_TEXT: &str = "3.1415927";
/// Millimetres in an inch; also what the letter `m` stands for in a sum.
pub(crate) const MM_PER_INCH: f64 = 25.4;
/// What the letter `i` stands for in a sum: inches in a millimetre, rounded to five places.
const INCH_PER_MM: f64 = 0.03937;

/// The Document Variables command.
pub const DOCUMENT_VARIABLES_COMMAND: u32 = 33702;

/// What the feet sign multiplies by: inches in a foot (the text `)*12`).
const FEET_TIMES: &str = "*12";

/// Whether the text is a sum rather than a plain number.
pub fn is_formula(text: &str) -> bool {
    text.chars().enumerate().any(|(i, c)| !(c.is_ascii_digit() || matches!(c, '\t' | ' ' | ',' | '.') || (c == '-' && i == 0)))
}

/// A name a variable may have.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// Whether a sum uses this variable.
pub(crate) fn uses(text: &str, name: &str) -> bool {
    text.contains(&format!("{{{name}}}"))
}

/// Works the sum out.
pub fn evaluate(text: &str, context: &Context) -> Result<f64, FormulaError> {
    let mut s: String = text.chars().filter(|c| !matches!(c, '=' | '"' | ' ' | '\t')).collect();
    // The variables first, so their names aren't taken for the letters below.
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or(FormulaError::Expression)?;
        let name = &after[..close];
        if !valid_name(name) {
            return Err(FormulaError::Expression);
        }
        let value = context.variables.iter().find(|v| v.name == name).ok_or_else(|| FormulaError::Unknown(name.to_string()))?.value;
        out.push_str(&format!("({value:.6})"));
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    s = out;
    let size = |v: f64| format!("{v:.6}");
    for (letters, value) in [
        ("Pp", PI_TEXT.to_string()),
        ("Mm", MM_PER_INCH.to_string()),
        ("Ii", INCH_PER_MM.to_string()),
        ("WwXx", size(context.width)),
        ("HhYy", size(context.height)),
        ("TtZz", size(context.thickness)),
    ] {
        for letter in letters.chars() {
            s = s.replace(letter, &value);
        }
    }
    let s = feet(&s).replace(',', ".");
    let mut p = Parser { s: s.as_bytes(), at: 0 };
    let depth = s.bytes().try_fold(0i32, |d, b| {
        let d = d + match b {
            b'(' => 1,
            b')' => -1,
            _ => 0,
        };
        (d >= 0).then_some(d)
    });
    if depth != Some(0) {
        return Err(FormulaError::Brackets);
    }
    let value = p.sum()?;
    if p.at != p.s.len() || !value.is_finite() {
        return Err(FormulaError::Expression);
    }
    Ok(value)
}

/// The feet sign: each `'` goes, `)*12` takes its place and `(` goes at the very start, so all
/// that's written before it counts in feet. Burin adds a `+` when a number or a bracket follows straight on, so
/// `5'6` is 66, not `(5)*126`.
fn feet(text: &str) -> String {
    let mut s = text.to_string();
    while let Some(i) = s.find('\'') {
        let rest = &s[i + 1..];
        let join = if rest.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '(')) { "+" } else { "" };
        s = format!("({}){FEET_TIMES}{join}{rest}", &s[..i]);
    }
    s
}

/// How the answer shows next to the box.
pub fn shown(text: &str, value: f64, unit: &str, metric: bool) -> String {
    if metric {
        format!("{text} = {value:4.3} {unit}")
    } else {
        format!("{text} = {value:4.4} {unit}")
    }
}

#[cfg(test)]
mod tests;
