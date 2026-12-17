//! Pieces longer than the sheet, or than the person wants, cut across their length into parts joined by a row of
//! dovetails, tails on the part before the line and sockets in the part after it.
//!
//! The line goes where the piece is straight: its top and bottom level, no hole, pocket, slot or finger within reach
//! of the dovetails. It starts in the middle of what each part may be, and moves to either side, a millimetre at a
//! time, as far as a fifth of the piece's length, until it finds such a place.

use super::common::Common;
use super::dovetail::{Dovetail, Row};
use super::flat::Flat;
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::geom::P;
use std::sync::Mutex;

/// How far the line may move from where it would be, as a share of the piece's length.
const MOVE_SHARE: f64 = 0.2;
/// How far the line moves at each try, in mm.
const TRY_MM: f64 = 1.0;
/// The most parts a piece is made of.
const MOST_PARTS: usize = 12;
/// How near two lengths may be and be the same, in mm.
const SAME_MM: f64 = 1e-9;

/// The word between a piece's name and its place among the parts: "Side part 1/2". A lower case word is a key of the
/// interface's wordings, not a text to translate.
const PART_WORD: &str = "part";

/// The names of parts made so far: a part's name is a piece's name and its place, kept for as long as Burin runs
/// since a name is a `&'static str` and the pieces' names are few.
static PART_NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// The pieces, those longer than the assembly's limit cut into parts; refused when one can't be.
pub(super) fn split_long_pieces(pieces: Vec<Piece>, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let Some(limit) = common.assembly().split_longer_than() else { return Ok(pieces) };
    if limit.is_nan() || limit <= 0.0 {
        return Err(MakerProblem::NoRoom { what: "Every size must be more than zero." });
    }
    let mut made = Vec::with_capacity(pieces.len());
    for piece in pieces {
        made.extend(split_piece(piece, limit, common)?);
    }
    Ok(made)
}

/// The piece itself if it is no longer than `limit`, else its parts.
fn split_piece(piece: Piece, limit: f64, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let [width, height] = piece.size();
    if width.max(height) <= limit {
        return Ok(vec![piece]);
    }
    let along_x = width >= height;
    let flat = Flat::of(&piece);
    let working = if along_x { flat } else { flat.transposed() };
    let parts = parts_of(working, &piece, limit, common)?;
    let total = parts.len();
    let mut pieces = Vec::with_capacity(total);
    for (k, part) in parts.into_iter().enumerate() {
        let part = if along_x { part } else { part.transposed() };
        pieces.push(part.into_piece(part_name(piece.name(), k + 1, total), piece.count()));
    }
    Ok(pieces)
}

/// The parts, in order along the first axis: the piece cut off at the line, again and again, until what is left is
/// no longer than the limit.
fn parts_of(whole: Flat, piece: &Piece, limit: f64, common: &Common) -> Result<Vec<Flat>, MakerProblem> {
    let dovetail = Dovetail::new(common);
    let total = whole.span();
    let (mut parts, mut rest) = (Vec::new(), whole);
    loop {
        let [from, to] = rest.span();
        if to - from <= limit + SAME_MM {
            parts.push(rest);
            return Ok(parts);
        }
        if parts.len() + 1 >= MOST_PARTS {
            return Err(MakerProblem::NoRoom { what: "The length to split at is too short for the dovetails" });
        }
        let row = line_for(&rest, total, limit, &dovetail, common, piece.name())?;
        let (first, others) = cut_at(&rest, &row);
        parts.push(first);
        rest = others;
    }
}

/// The dovetails on the line across `rest`, which is part of the piece called `name`: where it can be cut, the nearest
/// to the middle of what a part may be, and by preference so that what is left fits the limit; refused when nowhere
/// is straight, or the piece is too narrow across for a dovetail.
fn line_for(
    rest: &Flat,
    total: [f64; 2],
    limit: f64,
    dovetail: &Dovetail,
    common: &Common,
    name: &'static str,
) -> Result<Row, MakerProblem> {
    let [from, to] = rest.span();
    let margin = common.cutter().max(0.0) + common.play().max(0.0);
    let reach = dovetail.reach();
    // The first part is no longer than the limit with its tails; the rest keeps room for its sockets and one more line.
    let lowest = from + reach + 2.0 * margin;
    let highest = (from + limit - dovetail.depth()).min(to - reach - 2.0 * margin);
    let parts_needed = ((to - from) / (limit - dovetail.depth()).max(SAME_MM)).ceil().max(2.0);
    let wanted = from + (to - from) / parts_needed;
    let most_move = MOVE_SHARE * (total[1] - total[0]);
    let mut too_narrow = false;
    // First where the rest is no longer than the limit, then anywhere.
    for lowest in [lowest.max(to - limit + reach), lowest] {
        let mut moved = 0.0;
        while moved <= most_move {
            for at in [wanted + moved, wanted - moved] {
                if at < lowest || at > highest {
                    continue;
                }
                let Some(range) = straight_between(rest, [at - margin, at + reach + margin]) else { continue };
                match dovetail.row(range, at) {
                    Some(row) => return Ok(row),
                    None => too_narrow = true,
                }
            }
            moved += TRY_MM;
        }
    }
    Err(if too_narrow { MakerProblem::SplitTooNarrow { piece: name } } else { MakerProblem::SplitBlocked { piece: name } })
}

/// Where the piece's bottom and top are across `band` when they are straight and level through all of it and nothing
/// else comes into it: no other line of the outline, no cut, pocket, hole or engraving.
fn straight_between(flat: &Flat, band: [f64; 2]) -> Option<[f64; 2]> {
    let n = flat.outline.len();
    let (mut bottom, mut top) = (None, None);
    for k in 0..n {
        let (a, b) = (flat.outline[k], flat.outline[(k + 1) % n]);
        let (low, high) = (a[0].min(b[0]), a[0].max(b[0]));
        if low >= band[1] || high <= band[0] {
            continue;
        }
        let level = (a[1] - b[1]).abs() < SAME_MM && low <= band[0] && high >= band[1];
        match (level, b[0] > a[0]) {
            (true, true) if bottom.is_none() => bottom = Some(a[1]),
            (true, false) if top.is_none() => top = Some(a[1]),
            _ => return None,
        }
    }
    let meets = flat.inner_spans().iter().any(|span| span[0] < band[1] && span[1] > band[0]);
    match (bottom, top) {
        (Some(low), Some(high)) if high > low && !meets => Some([low, high]),
        _ => None,
    }
}

/// The points of the outline from number `from` to number `to`, going round, both included.
fn between(outline: &[P], from: usize, to: usize) -> Vec<P> {
    let n = outline.len();
    let mut points = Vec::new();
    let mut at = from % n;
    loop {
        points.push(outline[at]);
        if at == to % n {
            return points;
        }
        at = (at + 1) % n;
    }
}

/// The piece cut at the row: what is before it with the tails, and what is after it with the sockets. Its cuts, pockets,
/// holes and engravings go to the part they are in.
fn cut_at(rest: &Flat, row: &Row) -> (Flat, Flat) {
    let n = rest.outline.len();
    let tails = row.tails();
    let (foot, head) = (tails[0], tails[tails.len() - 1]);
    let level = |k: usize, y: f64| {
        let (a, b) = (rest.outline[k], rest.outline[(k + 1) % n]);
        (a[1] - y).abs() < SAME_MM && (b[1] - y).abs() < SAME_MM && a[0].min(b[0]) <= foot[0] && a[0].max(b[0]) >= foot[0]
    };
    let bottom = (0..n).find(|k| level(*k, foot[1]) && rest.outline[(k + 1) % n][0] > rest.outline[*k][0]);
    let top = (0..n).find(|k| level(*k, head[1]) && rest.outline[(k + 1) % n][0] < rest.outline[*k][0]);
    let (bottom, top) = (bottom.unwrap_or(0), top.unwrap_or(0));
    let mut before_outline = between(&rest.outline, top + 1, bottom);
    before_outline.extend(tails);
    let mut after_outline = between(&rest.outline, bottom + 1, top);
    after_outline.extend(row.sockets());
    let empty = |outline: Vec<P>| Flat { outline, cuts: Vec::new(), pockets: Vec::new(), drills: Vec::new(), engraved: Vec::new() };
    let (mut before, mut after) = (empty(before_outline), empty(after_outline));
    rest.share_inside(foot[0], &mut before, &mut after);
    (before, after)
}

/// The name of part `number` of `total` of the piece called `name`: the piece's name, the word part and the place.
fn part_name(name: &'static str, number: usize, total: usize) -> &'static str {
    let mut wanted = String::from(name);
    wanted.push(' ');
    wanted.push_str(PART_WORD);
    wanted.push(' ');
    wanted.push_str(&number.to_string());
    wanted.push('/');
    wanted.push_str(&total.to_string());
    let mut known = PART_NAMES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = known.iter().find(|n| **n == wanted) {
        return found;
    }
    let kept: &'static str = Box::leak(wanted.into_boxed_str());
    known.push(kept);
    kept
}

/// The piece's name and the place of the part, when `name` is the name of a part ("Side", "1/2" for "Side part 1/2").
pub fn part_of(name: &'static str) -> Option<(&'static str, &'static str)> {
    let (head, place) = name.rsplit_once(' ')?;
    let piece = head.strip_suffix(PART_WORD)?.strip_suffix(' ')?;
    Some((piece, place))
}
