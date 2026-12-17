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
        let (first, others) = rest.cut_at(&row);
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
                let Some(range) = rest.straight_between([at - margin, at + reach + margin]) else { continue };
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
