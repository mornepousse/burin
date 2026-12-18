//! A Gerber file read command by command: where the reading stands, and what it has drawn.

use super::aperture::{aperture_of, Aperture};
use super::block::{copied, places, Block, Use};
use super::loops::{anticlockwise, arc_points, combine, moved};
use super::{coordinate, ending, stem_of, Board, ROUNDNESS_MM};
use crate::import::local_budget::Budget;
use burin_geometry::geom::{signed_area, Path, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

mod commands;
mod drawing;

/// Gerber endings that mean the board's outline.
const OUTLINE_ENDINGS: &[&str] = &["gko", "gm1", "gml", "gm"];

/// The most points made from one file, lines, outlines and copies together: beyond, it is
/// damaged or made to fill the memory.
#[cfg(not(test))]
pub(super) const MOST_POINTS: usize = 20_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
pub(super) const MOST_POINTS: usize = 1_000_000;

/// How deep parts drawn on their own go one in another.
const DEEPEST_BLOCK: usize = 8;

/// Where a command sends the pen: the place, the offsets to an arc's centre, and whether the
/// command gave a place at all.
struct Target {
    next: P,
    offset: P,
    moved: bool,
}

/// Where the reading of a Gerber file stands: how its numbers are written, its apertures, the pen,
/// and what has been drawn so far.
struct Gerber {
    per_mm: f64,
    tol: f64,
    /// The file is the board's outline: it comes as lines.
    outline: bool,
    digits: usize,
    decimals: usize,
    lead_omitted: bool,
    absolute: bool,
    to_mm: f64,
    macros: HashMap<String, Vec<String>>,
    defined: HashMap<u32, (String, Vec<f64>)>,
    made: HashMap<u32, Aperture>,
    aperture: Option<u32>,
    at: P,
    /// 1 for straight moves, 2 and 3 for arcs (clockwise, anticlockwise).
    mode: u32,
    single_quadrant: bool,
    region: bool,
    contour: Vec<P>,
    /// 1 draws, 2 moves, 3 flashes the aperture.
    operation: u32,
    dark: bool,
    /// What the file has drawn up to the last change of polarity.
    acc: Vec<Vec<P>>,
    /// What it has drawn since, in the polarity in force.
    batch: Vec<Vec<P>>,
    lines: Vec<Vec<P>>,
    /// The parts being drawn on their own, the innermost last.
    blocks: Vec<Block>,
    /// How an aperture is mirrored, turned and enlarged before it is put down.
    mirror: [f64; 2],
    turn: f64,
    grow: f64,
    /// Drawn with an aperture the file doesn't give.
    no_aperture: usize,
    /// Old settings of the whole drawing that aren't followed.
    old_settings: bool,
    flashes: usize,
    regions: usize,
    /// The points that may still be made, lines, outlines and copies together.
    budget: Budget,
}

/// The two ends of a line of the outline, each in whole steps of a grid four tolerances wide, the
/// lesser first: the same line drawn twice has the same ends.
type SegmentEnds = ((i64, i64), (i64, i64));

/// A Gerber file: copper (and the like) as the outlines of what stays, an outline file as lines.
pub(super) fn read_gerber(name: &str, text: &str, per_mm: f64) -> Board {
    let stem = stem_of(name);
    let lower = name.to_ascii_lowercase();
    let outline =
        OUTLINE_ENDINGS.contains(&ending(name).as_str()) || ["edge", "outline", "profile"].iter().any(|w| stem_of(&lower).contains(w));
    let mut state = Gerber::new(outline, per_mm);
    for (extended, block) in gerber_blocks(text) {
        if extended {
            state.extended(&block);
        } else if !state.command(&block) {
            break;
        }
    }
    state.finish(&stem)
}

/// A board file's commands in order, each with whether it sat between '%' signs (an extended
/// command). The others end with '*'.
fn gerber_blocks(text: &str) -> Vec<(bool, String)> {
    let mut blocks: Vec<(bool, String)> = Vec::new();
    let mut extended = false;
    let mut current = String::new();
    for ch in text.chars() {
        match ch {
            '%' => {
                if extended && !current.trim().is_empty() {
                    blocks.push((true, std::mem::take(&mut current)));
                }
                current.clear();
                extended = !extended;
            }
            '*' if !extended => {
                blocks.push((false, std::mem::take(&mut current)));
            }
            '\r' | '\n' => {}
            c => current.push(c),
        }
    }
    blocks
}

/// The letters of a command and their numbers, in order.
fn gerber_codes(word: &str) -> Vec<(char, &str)> {
    let mut codes: Vec<(char, &str)> = Vec::new();
    let bytes = word.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let letter = bytes[i] as char;
        let start = i + 1;
        let mut j = start;
        while j < bytes.len() && (bytes[j].is_ascii_digit() || matches!(bytes[j], b'-' | b'+' | b'.')) {
            j += 1;
        }
        if letter.is_ascii_alphabetic() {
            codes.push((letter.to_ascii_uppercase(), &word[start..j]));
        }
        i = j.max(i + 1);
    }
    codes
}

/// Whether an old setting's numbers change anything: some other than 0, or than `usual`.
fn is_set(numbers: &str, usual: f64) -> bool {
    numbers.split(|c: char| c.is_ascii_alphabetic()).filter_map(|n| n.trim().parse::<f64>().ok()).any(|n| n != 0.0 && n != usual)
}

/// How what is drawn dark, or clear, joins what the file has drawn so far.
/// How many points loops hold together.
fn points(loops: &[Vec<P>]) -> usize {
    loops.iter().map(Vec::len).sum()
}

fn polarity_rule(dark: bool) -> OverlayRule {
    if dark {
        OverlayRule::Union
    } else {
        OverlayRule::Difference
    }
}

/// The lines of an outline joined end to end, one copy of each.
fn joined_lines(lines: Vec<Vec<P>>, tol: f64) -> Vec<Path> {
    // Some programs draw parts of the outline twice: one copy of each, or joining goes astray.
    let length = |l: &[P]| l.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>();
    let grid = |p: P| ((p[0] / (4.0 * tol)).round() as i64, (p[1] / (4.0 * tol)).round() as i64);
    let mut seen: HashMap<SegmentEnds, Vec<f64>> = HashMap::new();
    let mut kept: Vec<Vec<P>> = Vec::new();
    for l in lines.into_iter().filter(|l| l.len() >= 2) {
        let (Some(&first), Some(&last)) = (l.first(), l.last()) else { continue };
        let (a, b, len) = (grid(first), grid(last), length(&l));
        // Specks no longer than the drawing is exact add nothing and would stay alone.
        if len <= 2.0 * tol {
            continue;
        }
        let lengths = seen.entry(if a <= b { (a, b) } else { (b, a) }).or_default();
        if lengths.iter().any(|k| (k - len).abs() <= 4.0 * tol + 0.01 * len) {
            continue;
        }
        lengths.push(len);
        kept.push(l);
    }
    burin_geometry::geom::join_paths(kept.into_iter().map(Path::open).collect(), 2.0 * tol)
}
