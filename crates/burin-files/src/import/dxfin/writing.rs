//! The texts of a DXF drawing: texts of one line (TEXT, and ATTRIB, the values of a block's
//! fields) and paragraphs (MTEXT), their words freed of the codes that format them.

use super::entity::Entity;
use crate::import::ImportedText;
use burin_geometry::fonts::{TextAlign, TextStyle};
use std::iter::Peekable;
use std::str::Chars;

/// A text of one line, as tall as its capitals, turned as it says, set on the point its
/// alignment goes by. None when it has no words or no height.
pub(super) fn line_text(e: &Entity) -> Option<ImportedText> {
    let words = special_letters(e.text(1)?);
    let height = e.num(40, 0.0);
    // An ATTRIB keeps its alignment up and down under 74: its 73 is a length.
    let (across, up) = (e.num(72, 0.0) as i64, e.num(if e.kind == "ATTRIB" { 74 } else { 73 }, 0.0) as i64);
    let first = [e.num(10, 0.0), e.num(20, 0.0)];
    let second = [e.num(11, first[0]), e.num(21, first[1])];
    let mut angle = e.num(50, 0.0);
    let (at, align) = match across {
        // Fitted between its two points: it starts on the first and goes towards the second.
        3 | 5 => {
            if second != first {
                angle = (second[1] - first[1]).atan2(second[0] - first[0]).to_degrees();
            }
            (first, TextAlign::Left)
        }
        1 | 4 => (second, TextAlign::Centre),
        2 => (second, TextAlign::Right),
        _ if up != 0 => (second, TextAlign::Left),
        _ => (first, TextAlign::Left),
    };
    let down = height
        * match (across, up) {
            (4, _) | (_, 2) => 0.5,
            (_, 3) => 1.0,
            _ => 0.0,
        };
    let (s, c) = angle.to_radians().sin_cos();
    let at = [at[0] + s * down, at[1] - c * down];
    Some(seen_from_below(e, ImportedText { angle, ..ImportedText::new(words, at, height, align) }))
}

/// A paragraph: its lines, set by the corner or side its attachment says.
pub(super) fn paragraph(e: &Entity) -> Option<ImportedText> {
    let written: String = e.fields.iter().filter(|f| f.0 == 3 || f.0 == 1).map(|f| f.1).collect();
    if written.is_empty() {
        return None;
    }
    let words = special_letters(&plain_paragraph(&written));
    let height = e.num(40, 0.0);
    let attachment = (e.num(71, 1.0) as i64).clamp(1, 9) - 1;
    // Its direction, when given, else its angle (in radians).
    let way = [e.num(11, 0.0), e.num(21, 0.0)];
    let angle = if way != [0.0, 0.0] { way[1].atan2(way[0]).to_degrees() } else { e.num(50, 0.0).to_degrees() };
    let align = match attachment % 3 {
        0 => TextAlign::Left,
        1 => TextAlign::Centre,
        _ => TextAlign::Right,
    };
    let gap = TextStyle::default().line_spacing * height;
    let more_lines = words.lines().count().max(1) as f64 - 1.0;
    let whole = height + more_lines * gap;
    // How far below the point the first line's baseline is.
    let down = match attachment / 3 {
        0 => height,
        1 => height - whole / 2.0,
        _ => -more_lines * gap,
    };
    let (s, c) = angle.to_radians().sin_cos();
    let at = [e.num(10, 0.0) + s * down, e.num(20, 0.0) - c * down];
    Some(seen_from_below(e, ImportedText { angle, ..ImportedText::new(words, at, height, align) }))
}

/// A text drawn on the underside of the page comes out mirrored in x, still readable.
fn seen_from_below(e: &Entity, text: ImportedText) -> ImportedText {
    if !e.seen_from_below() {
        return text;
    }
    ImportedText { at: [-text.at[0], text.at[1]], angle: 180.0 - text.angle, ..text }
}

/// The words with the drawing's codes for special letters written as those letters: `%%d` a
/// degree, `%%p` plus or minus, `%%c` a diameter, `%%nnn` a letter by its number, `\U+00B0` by
/// its code; underlining and overlining dropped.
pub(super) fn special_letters(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['%', '\\']) {
        out += &rest[..at];
        rest = &rest[at..];
        let (letter, used) = special_letter(rest);
        out.extend(letter);
        rest = &rest[used..];
    }
    out + rest
}

/// The letter a code at the start of `text` stands for, and how many bytes it takes.
fn special_letter(text: &str) -> (Option<char>, usize) {
    let bytes = text.as_bytes();
    if let Some(code) = text.strip_prefix("\\U+").and_then(|t| t.get(..4)).filter(|c| c.chars().all(|c| c.is_ascii_hexdigit())) {
        return (u32::from_str_radix(code, 16).ok().and_then(char::from_u32), 7);
    }
    if !text.starts_with("%%") || bytes.len() < 3 {
        return (text.chars().next(), 1);
    }
    let digits = bytes[2..].iter().take(3).take_while(|b| b.is_ascii_digit()).count();
    if digits == 3 {
        return (text[2..5].parse::<u32>().ok().and_then(char::from_u32), 5);
    }
    let letter = match bytes[2].to_ascii_lowercase() {
        b'd' => Some('°'),
        b'p' => Some('±'),
        b'c' => Some('⌀'),
        b'%' => Some('%'),
        b'u' | b'o' | b'k' => None,
        _ => return (Some('%'), 1),
    };
    (letter, 3)
}

/// A paragraph's words without the codes that format them: `\P` starts a line, `\~` is a space,
/// a fraction `\S1/2;` is written 1/2, braces and the codes of fonts, sizes and colours go.
pub(super) fn plain_paragraph(text: &str) -> String {
    let mut out = String::new();
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '{' | '}' => {}
            '\\' => formatting_code(&mut letters, &mut out),
            other => out.push(other),
        }
    }
    out
}

/// What the code after a backslash gives.
fn formatting_code(letters: &mut Peekable<Chars>, out: &mut String) {
    let Some(code) = letters.next() else { return };
    match code {
        'P' | 'X' => out.push('\n'),
        '~' => out.push(' '),
        '\\' | '{' | '}' => out.push(code),
        'S' => {
            let stacked: String = letters.by_ref().take_while(|c| *c != ';').collect();
            out.push_str(&stacked.replace(['^', '#'], "/"));
        }
        'f' | 'F' | 'H' | 'W' | 'Q' | 'T' | 'A' | 'C' | 'c' | 'p' => {
            letters.by_ref().take_while(|c| *c != ';').for_each(drop);
        }
        'L' | 'l' | 'O' | 'o' | 'K' | 'k' | 'N' => {}
        // A code for a letter by its number is read with the special letters.
        'U' => {
            out.push('\\');
            out.push('U');
        }
        other => out.push(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_of_special_letters_and_formatting_are_read() {
        assert_eq!(special_letters("45%%d %%p0.1 %%c8 %%u50%%% %%065 \\U+00E9t\\U+00E9"), "45° ±0.1 ⌀8 50% A été");
        assert_eq!(special_letters("100%"), "100%");
        assert_eq!(plain_paragraph("{\\fArial|b1;Top}\\PSecond\\~line \\S1/2; \\H2.5x;big \\\\ end\\"), "Top\nSecond line 1/2 big \\ end");
    }
}
