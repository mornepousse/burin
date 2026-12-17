//! Stackable walls: each wall grows a foot at the bottom of its tip fingers, hanging below the board's floor line,
//! and gets a matching recess in its top edge at the same place along it. A second identical model set on the
//! first drops its feet into the recesses and can't slide: along each wall the feet are held by the recess.
//!
//! The foot is about two boards long where it joins the wall (less, down to one board, when the wall's fingers are
//! shorter) and half a board deep: deep enough to hold, short enough not to lift the model much or leave a thin neck
//! at the finger. Its sides lean 30 degrees from the
//! vertical, so it narrows downwards and drops in without catching. The recess is the foot's shape grown by the
//! joint play all round. Every inside corner is cleared for the cutter by the common outline clearing, as the
//! fingers' are, since the feet and recesses are put in the outline before that.

use super::common::Common;
use super::joints::{jointed, jointed_trimmed};
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::boxes::edge::Edge;
use crate::boxes::outline::straightened;
use crate::geom::{inside_even_odd, Path, P};

/// How long a foot is where it joins the wall, in boards.
const FOOT_LENGTH_BOARDS: f64 = 2.0;
/// How deep a foot is, in boards.
const FOOT_DEPTH_BOARDS: f64 = 0.5;
/// How far the sides of a foot lean from the vertical, in degrees.
const LEAN_DEGREES: f64 = 30.0;
/// How near to its ends a level stretch of the outline may be to a foot or a recess, in mm: lengths that
/// are equal within this are equal.
const SAME_MM: f64 = 1e-9;

/// The shape of the feet and the recesses for a board and a play: half the foot's length at its base, how deep
/// it is, how its sides lean, and the clearance the recess leaves round it, all in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Foot {
    half: f64,
    depth: f64,
    lean: f64,
    clearance: f64,
}

impl Foot {
    /// The feet of a model on a board of this thickness with this play.
    pub(super) fn new(common: &Common) -> Foot {
        let t = common.thickness();
        let lean = LEAN_DEGREES.to_radians().tan();
        Foot { half: FOOT_LENGTH_BOARDS * t / 2.0, depth: FOOT_DEPTH_BOARDS * t, lean, clearance: common.play().max(0.0) }
    }

    pub(super) fn half(&self) -> f64 {
        self.half
    }

    /// The same foot made `length` long where it joins the wall, for a wall whose fingers are shorter than two boards.
    fn shortened_to(self, length: f64) -> Foot {
        Foot { half: length / 2.0, ..self }
    }

    /// The foot centred at `at` along the wall, hanging from the line `base`: its four corners, from left to right.
    pub(super) fn solid(&self, at: f64, base: f64) -> [P; 4] {
        let narrow = self.half - self.depth * self.lean;
        [[at - self.half, base], [at - narrow, base - self.depth], [at + narrow, base - self.depth], [at + self.half, base]]
    }

    /// The recess for that foot in a top edge at height `top`, with the foot's base on that line: its four corners,
    /// from right to left as the top of an anticlockwise outline goes.
    pub(super) fn recess(&self, at: f64, top: f64) -> [P; 4] {
        let (opening, bottom, floor) = (self.opening(), self.bottom_half(), top - self.depth - self.clearance);
        [[at + opening, top], [at + bottom, floor], [at - bottom, floor], [at - opening, top]]
    }

    /// Half the recess's width at the top edge: the foot's sides moved out by the clearance, square to them.
    pub(super) fn opening(&self) -> f64 {
        self.half + self.clearance * (1.0 + self.lean * self.lean).sqrt()
    }

    /// Half the recess's width at its bottom.
    pub(super) fn bottom_half(&self) -> f64 {
        self.opening() - (self.depth + self.clearance) * self.lean
    }

    /// How deep the recess goes below the top edge.
    pub(super) fn recess_depth(&self) -> f64 {
        self.depth + self.clearance
    }
}

/// A level stretch of the outline: the number of the point it starts at, its height, and its ends along it, the
/// lower one first.
struct Run {
    at: usize,
    from: f64,
    to: f64,
}

impl Run {
    fn length(&self) -> f64 {
        self.to - self.from
    }
}

/// The level stretches of the outline at height `y` that go to the right (the bottom of an anticlockwise outline)
/// or to the left (its top).
fn runs_at(outline: &[P], y: f64, to_the_right: bool) -> Vec<Run> {
    let n = outline.len();
    let mut found = Vec::new();
    for at in 0..n {
        let (a, b) = (outline[at], outline[(at + 1) % n]);
        let level = (a[1] - y).abs() < SAME_MM && (b[1] - y).abs() < SAME_MM;
        let way = if to_the_right { b[0] > a[0] } else { b[0] < a[0] };
        if level && way {
            found.push(Run { at, from: a[0].min(b[0]), to: a[0].max(b[0]) });
        }
    }
    found
}

/// The lowest and the highest points of the outline.
fn heights(outline: &[P]) -> (f64, f64) {
    let low = outline.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let high = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    (low, high)
}

/// Where a foot may go: on a level stretch at the bottom long enough for it, in its middle or as near as the top edge
/// allows, where the top has a level stretch for its recess with a cutter's width of wood each side. In order along the wall.
fn places(outline: &[P], foot: &Foot, common: &Common) -> Vec<(f64, usize, usize)> {
    let (low, high) = heights(outline);
    let (bottoms, tops) = (runs_at(outline, low, true), runs_at(outline, high, false));
    let wood = common.cutter().max(0.0);
    // The recess keeps clear of the floor's fingers and the slots above them.
    let deep_enough = high - foot.recess_depth() >= low + common.thickness() + wood;
    let mut found = Vec::new();
    let room = foot.opening() + wood;
    for bottom in bottoms.iter().filter(|b| b.length() >= 2.0 * foot.half() - SAME_MM && deep_enough) {
        // In the middle of the tip when it can be, else as near to it as the recess's room at the top allows.
        let middle = (bottom.from + bottom.to) / 2.0;
        for top in &tops {
            let (lowest, highest) = ((bottom.from + foot.half()).max(top.from + room), (bottom.to - foot.half()).min(top.to - room));
            if lowest <= highest + SAME_MM {
                found.push((middle.clamp(lowest, highest.max(lowest)), bottom.at, top.at));
                break;
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// The outline with a foot at the first and the last place for one along it, or the one if there is only one, and
/// the recess above each; refused when there is no place, or a recess would be narrower than the cutter.
pub(super) fn with_feet(outline: &[P], common: &Common) -> Result<Vec<P>, MakerProblem> {
    let outline = straightened(outline);
    let (low, high) = heights(&outline);
    // As long as two boards, or as the longest finger tip when that is shorter, but not under a board.
    let longest = runs_at(&outline, low, true).iter().map(Run::length).fold(0.0, f64::max);
    let foot = Foot::new(common).shortened_to(longest.min(FOOT_LENGTH_BOARDS * common.thickness()));
    if 2.0 * foot.half() < common.thickness() - SAME_MM {
        return Err(MakerProblem::NoRoom { what: "No room for the feet and recesses between the fingers" });
    }
    let width = 2.0 * foot.bottom_half();
    if width < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what: "A recess", width });
    }
    let places = places(&outline, &foot, common);
    let (Some(first), Some(last)) = (places.first().copied(), places.last().copied()) else {
        return Err(MakerProblem::NoRoom { what: "No room for the feet and recesses between the fingers" });
    };
    let chosen = if first.0 == last.0 { vec![first] } else { vec![first, last] };
    let mut made = Vec::with_capacity(outline.len() + 8 * chosen.len());
    for (k, point) in outline.iter().enumerate() {
        made.push(*point);
        for (at, _, _) in chosen.iter().filter(|c| c.1 == k) {
            made.extend(foot.solid(*at, low));
        }
        // The recesses along one stretch of the top, from the right.
        let mut here: Vec<f64> = chosen.iter().filter(|c| c.2 == k).map(|c| c.0).collect();
        here.sort_by(|a, b| b.total_cmp(a));
        for at in here {
            made.extend(foot.recess(at, high));
        }
    }
    Ok(made)
}

/// A wall jointed from its four edges. With the assembly's Stackable on, the feet and the recesses are in its
/// outline before the corners are cleared; refused when there is no room for them.
pub(super) fn walled(name: &'static str, edges: &[Edge; 4], common: &Common) -> Result<Piece, MakerProblem> {
    if !common.assembly().stackable() {
        return Ok(jointed(name, edges, common));
    }
    let mut refusal: Option<MakerProblem> = None;
    let piece = jointed_trimmed(name, edges, common, |outline| match with_feet(outline, common) {
        Ok(stacked) => stacked,
        Err(why) => {
            refusal = Some(why);
            outline.to_vec()
        }
    });
    match refusal {
        Some(why) => Err(why),
        None => Ok(piece),
    }
}

/// Refuses pieces whose slots or holes come out of their outline: a recess in the top of a wall that a slot for a
/// divider runs into. Nothing is checked unless the walls are stackable.
pub(super) fn slots_clear(pieces: &[Piece], common: &Common) -> Result<(), MakerProblem> {
    if !common.assembly().stackable() {
        return Ok(());
    }
    for piece in pieces {
        let outline = [Path::closed(piece.outline().to_vec())];
        // A pocket may open out of the top: only the cuts through the board and the holes must be inside.
        let loops_in = piece.cuts().iter().flat_map(|points| points.iter()).all(|p| inside_even_odd(&outline, *p));
        let drills_in = piece.drills().iter().all(|(at, _)| inside_even_odd(&outline, *at));
        if !(loops_in && drills_in) {
            return Err(MakerProblem::NoRoom { what: "The recesses of the walls run into a slot or a hole" });
        }
    }
    Ok(())
}
