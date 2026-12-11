//! Fonts for text shapes: the one built into Burin, the fonts installed on the computer, and single-line
//! fonts for engraving.
//!
//! A text's form keeps its font's name, bold, italic, whether it is a TrueType font
//! (on at first) and how it is justified (the first choice at first); a name starting with `@`
//! is a font for upright writing. Besides the computer's TrueType fonts there is a kind for single-line
//! engraving. A text's font is saved with its name and six numbers (version 3).
//!
//! Some of Burin's single-line fonts are the Hershey fonts, made by Dr. A. V. Hershey at the U. S. National Bureau of
//! Standards, in the format of James Hurt, Cognition, Inc. (see `assets/fonts/HERSHEY-NOTICE.txt`); where the others
//! come from is in `assets/fonts/single-line/LICENCES.txt`.

use crate::geom::{self, Path, P};
use ab_glyph::{Font, FontRef, FontVec};
pub use box_layout::{fit_in_box, lay_out_in_box, BoxLayout, Margin, FILL_PERCENT};
pub use gaps::{adjust_gap, adjust_line, gap_at, Caret, TextGap};
pub use installed::{add_font, face_of_weight, families, keep_added_fonts_in, look_on_this_computer, Face, Family, BOLD, NORMAL};
use installed::{loaded, pick_face};
use kerning::Kerning;
use outline::{outlines, FaceToDraw};
use single_line::single_line;
pub use single_line::{is_single_line, single_line_font, SingleLineFont, SingleLineKind, SINGLE_LINE};
use std::sync::Arc;
pub use text_style::{TextAlign, TextStyle};

mod box_layout;
pub mod curve_text;
mod gaps;
mod installed;
mod kerning;
mod outline;
mod single_line;
mod text_style;

/// How much an italic made from an upright face leans: x moves by this much for each unit up.
const SLANT: f64 = 0.2;

/// How far down the next letter of an upright text goes, in capital heights, before the letter
/// spacing: about a font's whole height, top of the tallest letter to the bottom of the lowest.
const UPRIGHT_ADVANCE: f64 = 1.4;

/// What the font list says for a font's name.
pub fn shown_name(font: &str) -> String {
    if font.is_empty() {
        burin_base::i18n::tr("Burin (built in)").to_string()
    } else if let Some(font) = single_line_font(font) {
        tf!("{} (single line)", font.label())
    } else {
        font.to_string()
    }
}

/// Whether texts can be written in `font` here: one of Burin's own, or one this computer has.
pub fn has_font(font: &str) -> bool {
    let name = font.trim_start_matches('@');
    name.is_empty() || is_single_line(name) || families().iter().any(|f| f.name == name)
}

/// The letters of `text` moved to where a font of symbols keeps them.
pub fn symbol_text(text: &str) -> String {
    text.chars().filter_map(|c| if c.is_ascii() { char::from_u32(0xF000 + c as u32) } else { Some(c) }).collect()
}

/// The letters of `text` as paths; `height` is the capital height and `origin` the start of the first
/// baseline (or its middle or end, as the text is aligned). A font this computer doesn't have is
/// written in Burin's own.
pub fn text_paths(text: &str, height: f64, origin: P, style: &TextStyle) -> Vec<Path> {
    if !style.joined || is_single_line(&style.font) {
        return laid_out(text, height, origin, style, &mut Vec::new());
    }
    // Joined at one size and place, then put where it goes: wherever that is, it has the same points.
    let joined = geom::letters_welded(&laid_out(text, 1.0, [0.0, 0.0], style, &mut Vec::new()));
    let placed = |p: &P| [origin[0] + p[0] * height, origin[1] + p[1] * height];
    joined.into_iter().map(|path| Path { pts: path.pts.iter().map(placed).collect(), ..path }).collect()
}

/// Where each letter of a text goes, for clicking between letters and lines.
pub fn letter_carets(text: &str, height: f64, origin: P, style: &TextStyle) -> Vec<Caret> {
    let mut carets = Vec::new();
    laid_out(text, height, origin, style, &mut carets);
    carets
}

fn laid_out(text: &str, height: f64, origin: P, style: &TextStyle, carets: &mut Vec<Caret>) -> Vec<Path> {
    if style.vertical || style.font.starts_with('@') {
        return upright_paths(text, height, origin, style);
    }
    if let Some(font) = single_line_font(&style.font) {
        return single_line(text, height, origin, font, style, carets);
    }
    if let Some((font, index, lean)) = computers_font(style) {
        let kerning = Some(font.font_data()).filter(|_| style.kerning).and_then(|bytes| Kerning::of(bytes, index));
        return outlines(text, height, origin, &FaceToDraw { font: font.as_ref(), kerning, lean }, style, carets);
    }
    let Some(font) = burins_font() else { return Vec::new() };
    let kerning = Some(font.font_data()).filter(|_| style.kerning).and_then(|bytes| Kerning::of(bytes, 0));
    outlines(text, height, origin, &FaceToDraw { font: &font, kerning, lean: style.italic }, style, carets)
}

/// The computer's font a style asks for, the number of its face in its file, and whether it is to be
/// leaned. None when it asks for another kind, or for one the computer doesn't have.
fn computers_font(style: &TextStyle) -> Option<(Arc<FontVec>, u32, bool)> {
    let name = style.font.trim_start_matches('@');
    let family = families().iter().find(|f| f.name == name)?;
    let weight = Some(style.weight).filter(|w| *w > 0);
    let (face, lean) = match weight {
        Some(weight) => face_of_weight(family, weight, style.italic)?,
        None => pick_face(family, style.bold, style.italic)?,
    };
    Some((loaded(&face, weight)?, face.index, lean))
}

fn burins_font() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()
}

/// The letters of `text` the font it is written in doesn't have, each once: they come out as boxes.
pub fn letters_missing(text: &str, style: &TextStyle) -> String {
    // The single-line fonts borrow the letters they lack from each other.
    if is_single_line(style.font.trim_start_matches('@')) {
        return String::new();
    }
    let lacking = |font: &dyn Fn(char) -> bool| {
        let mut out = String::new();
        for ch in text.chars().filter(|c| !c.is_whitespace() && !font(*c)) {
            if !out.contains(ch) {
                out.push(ch);
            }
        }
        out
    };
    match (computers_font(style), burins_font()) {
        (Some((font, ..)), _) => lacking(&|c| font.glyph_id(c).0 != 0),
        (None, Some(font)) => lacking(&|c| font.glyph_id(c).0 != 0),
        (None, None) => String::new(),
    }
}

/// Upright writing: each letter standing up, centred on its column, one under the other from the
/// origin down; each line of the text is a column, the next to the left of it.
fn upright_paths(text: &str, height: f64, origin: P, style: &TextStyle) -> Vec<Path> {
    let letter =
        TextStyle { font: style.font.trim_start_matches('@').to_string(), vertical: false, align: TextAlign::Centre, ..style.clone() };
    let down = height * UPRIGHT_ADVANCE * style.spacing;
    let across = height * style.line_spacing;
    let mut paths = Vec::new();
    for (column, line) in text.split('\n').enumerate() {
        let x = origin[0] - column as f64 * across;
        for (i, ch) in line.chars().enumerate() {
            if ch.is_whitespace() {
                continue;
            }
            let at = [x, origin[1] - i as f64 * down];
            paths.extend(text_paths(&ch.to_string(), height, at, &letter));
        }
    }
    paths
}

/// Where each line starts, for its width.
fn line_start(align: TextAlign, width: f64) -> f64 {
    match align {
        TextAlign::Left => 0.0,
        TextAlign::Centre => -width / 2.0,
        TextAlign::Right => -width,
    }
}

#[cfg(test)]
mod tests;
