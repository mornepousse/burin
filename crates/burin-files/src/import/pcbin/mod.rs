//! Reading the files a circuit board is made from, so it can be milled: Excellon drill files (each
//! hole a circle of its drill's size, slots as rounded slots, one layer per size) and Gerber files
//! (copper and the like as the outlines of what stays, the board's outline as its lines).
//! Burin's own reader; coordinates are kept as they are, so a board's files line up.

use super::SizeDoubt;
use burin_geometry::geom::Path;
use drill::read_drill;
use gerber::read_gerber;

mod aperture;
mod block;
mod drill;
mod gerber;
mod loops;
mod macro_sum;
mod tape;

/// Endings drill files use.
pub const DRILL_ENDINGS: &[&str] = &["drl", "xln", "exc", "drd", "ncd"];
/// Endings Gerber files use.
pub const GERBER_ENDINGS: &[&str] = &[
    "gbr", "ger", "pho", "gtl", "gbl", "gto", "gbo", "gts", "gbs", "gtp", "gbp", "gko", "gm1", "gml", "gm", "g1", "g2", "g3", "g4", "gpt",
    "gpb", "gp1", "gp2", "gd1", "gm2", "gm3", "art", "cmp", "sol", "stc", "sts", "plc", "pls",
];

/// How far a drawn curve may stray from the true circle, in millimetres.
const ROUNDNESS_MM: f64 = 0.005;

/// What a board file gave: objects (each with the layer it goes on) and what was left out.
#[derive(Default)]
pub struct Board {
    pub objects: Vec<(String, Vec<Path>)>,
    pub notes: Vec<String>,
    /// When a drill file doesn't say how its numbers are written.
    pub size_doubt: Option<SizeDoubt>,
}

/// Whether a file name is a drill file's or a Gerber file's.
pub fn is_board_file(name: &str) -> bool {
    let e = ending(name);
    DRILL_ENDINGS.contains(&e.as_str()) || GERBER_ENDINGS.contains(&e.as_str())
}

/// The text of a board file's bytes, whichever code they are in.
pub fn text_of(bytes: &[u8]) -> String {
    tape::decoded(bytes).unwrap_or_else(|| super::text::decoded(bytes))
}

/// Whether a file begins as a drill file does, whatever it is called.
pub fn is_drill_text(text: &str) -> bool {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with(';')).is_some_and(|l| l.starts_with("M48"))
}

/// Reads a drill or Gerber file, telling them apart by what is in it. `per_mm` is the job's unit
/// in millimetres' worth (1 for millimetres, 1/25.4 for inches).
pub fn read(name: &str, text: &str, per_mm: f64) -> Board {
    if is_drill_text(text) || (DRILL_ENDINGS.contains(&ending(name).as_str()) && !text.contains("%FS")) {
        read_drill(name, text, per_mm, 0)
    } else {
        read_gerber(name, text, per_mm)
    }
}

/// Reads a drill file that doesn't say how its numbers are written, with another of the choices
/// its `size_doubt` gives. Its holes come in the same order, as big as they were.
pub fn read_drill_again(name: &str, text: &str, per_mm: f64, choice: usize) -> Board {
    read_drill(name, text, per_mm, choice)
}

/// A whole number written with or without its point: `digits` whole digits and `decimals` after,
/// with the leading zeros left out (`lead_omitted`) or the trailing ones.
/// The most digits a number's format is taken to have, before or after its point.
const MOST_DIGITS: usize = 30;

fn coordinate(text: &str, digits: usize, decimals: usize, lead_omitted: bool) -> Option<f64> {
    // A format of more digits than any number has, as a damaged file may say, counts as that many.
    let (digits, decimals) = (digits.min(MOST_DIGITS), decimals.min(MOST_DIGITS));
    if text.contains('.') {
        return text.parse().ok();
    }
    let (sign, body) = match text.as_bytes().first()? {
        b'-' => (-1.0, &text[1..]),
        b'+' => (1.0, &text[1..]),
        _ => (1.0, text),
    };
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole: f64 = body.parse().ok()?;
    let v = if lead_omitted || body.len() >= digits + decimals {
        whole / 10f64.powi(decimals as i32)
    } else {
        // Trailing zeros left out: the digits start right after the point's whole part.
        whole * 10f64.powi((digits + decimals - body.len()) as i32) / 10f64.powi(decimals as i32)
    };
    Some(sign * v)
}

fn stem_of(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.rsplit_once('.').map_or(file, |(s, _)| s).to_string()
}

fn ending(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
