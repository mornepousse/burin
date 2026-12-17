//! Handles on the walls a model names for them: a hand hole, a raised handle, a finger notch. They are
//! put on a finished wall, its slots and screw holes already there, so the checks can see what they
//! would cross.

use super::assembly::Handle;
use super::common::Common;
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::geom::{self, corner_points, signed_area, FilletKind, P};
use std::f64::consts::{FRAC_PI_2, PI};

/// How many points an arc of a quarter turn is drawn with.
const QUARTER_STEPS: usize = 12;

/// The highest straight stretch of a piece's outline, going from right to left as the top of an
/// anticlockwise outline does: where it starts in the outline, how high it is, and from where to where.
struct Top {
    /// The place in the outline of the point it starts at.
    at: usize,
    y: f64,
    left: f64,
    right: f64,
}

impl Top {
    /// The longest level stretch at the top of the outline, if there is one.
    fn of(outline: &[P]) -> Option<Top> {
        let highest = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let n = outline.len();
        let mut found: Option<Top> = None;
        for at in 0..n {
            let (from, to) = (outline[at], outline[(at + 1) % n]);
            let level = (from[1] - highest).abs() < 1e-9 && (to[1] - highest).abs() < 1e-9;
            if level && from[0] > to[0] + 1e-9 && found.as_ref().is_none_or(|f| from[0] - to[0] > f.right - f.left) {
                found = Some(Top { at, y: highest, left: to[0], right: from[0] });
            }
        }
        found
    }

    fn middle(&self) -> f64 {
        (self.left + self.right) / 2.0
    }

    fn run(&self) -> f64 {
        self.right - self.left
    }

    /// The outline with `points` between the start of the stretch and its end: from right to left.
    fn with_between(&self, outline: &[P], points: Vec<P>) -> Vec<P> {
        let mut out = Vec::with_capacity(outline.len() + points.len());
        out.extend_from_slice(&outline[..=self.at]);
        out.extend(points);
        out.extend_from_slice(&outline[self.at + 1..]);
        out
    }
}

/// The piece with the handle of the common assembly, or without when there is none; refused when it
/// doesn't fit, or would cross a slot, naming the piece.
pub(super) fn handled(piece: Piece, common: &Common) -> Result<Piece, MakerProblem> {
    match common.assembly().handle() {
        Handle::None => Ok(piece),
        Handle::Raised { .. } if common.assembly().stackable() => Err(MakerProblem::RaisedHandleStacks),
        Handle::HandHole { width, height } => hand_hole(piece, common, [width, height]),
        Handle::Raised { width, height } => raised(piece, common, [width, height]),
        Handle::Notch { width, depth } => notch(piece, common, [width, depth]),
    }
}

/// What the handle is cut into: the top of the piece and how low its bottom goes.
fn room_of(piece: &Piece, common: &Common, sizes: [f64; 2]) -> Result<(Top, f64), MakerProblem> {
    let dont_fit = MakerProblem::HandlesDontFit { piece: piece.name() };
    let sane = sizes.iter().all(|v| v.is_finite() && *v > 0.0) && common.cutter().is_finite();
    let top = Top::of(piece.outline()).filter(|_| sane).ok_or(dont_fit)?;
    let bottom = piece.outline().iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    Ok((top, bottom))
}

/// The boxes round everything a handle must keep clear of: the slots, holes, and the dips and slots of the
/// outline: its gaps between fingers and the slots for the nuts. The level top at `top_y` is what the handle
/// is made in, and is left out.
fn obstacles(piece: &Piece, top_y: f64) -> Vec<(P, P)> {
    let mut boxes: Vec<(P, P)> = Vec::new();
    let outline = piece.outline();
    for (k, a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        let (lo, hi) = bounds(&[*a, b]);
        if lo[1] < top_y - 1e-6 {
            boxes.push((lo, hi));
        }
    }
    for cut in piece.cuts() {
        boxes.push(bounds(cut));
    }
    for (at, diameter) in piece.drills() {
        let half = diameter / 2.0;
        boxes.push(([at[0] - half, at[1] - half], [at[0] + half, at[1] + half]));
    }
    boxes
}

/// Whether a box comes within `near` of the `area` (lower left and upper right corner).
fn comes_near(found: (P, P), area: [P; 2], near: f64) -> bool {
    let (lo, hi) = found;
    lo[0] < area[1][0] + near && hi[0] > area[0][0] - near && lo[1] < area[1][1] + near && hi[1] > area[0][1] - near
}

/// Refuses a handle whose `area` comes within a cutter's width of anything in `obstacles`.
fn clear_of_cuts(piece: &Piece, common: &Common, area: [P; 2], top_y: f64) -> Result<(), MakerProblem> {
    let near = common.cutter().max(0.0);
    let crossed = obstacles(piece, top_y).into_iter().any(|found| comes_near(found, area, near));
    if crossed {
        return Err(MakerProblem::HandlesOverSlots { piece: piece.name() });
    }
    Ok(())
}

/// The top of the highest obstacle that a handle `width` wide, in the middle of the top, would be near if its
/// top was at `from`: how high the bottom of the handle must start, less a cutter's width.
fn floor_under(piece: &Piece, common: &Common, x: f64, width: f64, top_y: f64, from: f64) -> f64 {
    let area = [[x - width / 2.0, f64::MIN / 4.0], [x + width / 2.0, from]];
    let near = common.cutter().max(0.0);
    let mut floor = f64::MIN;
    for found in obstacles(piece, top_y) {
        if comes_near(found, area, near) {
            floor = floor.max(found.1[1]);
        }
    }
    floor
}

/// The lower left and upper right corner of the box round some points.
fn bounds(points: &[P]) -> (P, P) {
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    for p in points {
        for axis in 0..2 {
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    (lo, hi)
}

/// A hand hole of this width and height, rounded at its ends, going clockwise as a hole does.
fn stadium(centre: P, [width, height]: [f64; 2]) -> Vec<P> {
    let mut hole: Vec<P> = Vec::new();
    for p in geom::rect(centre, width, height, height / 2.0) {
        // Where a straight side has no length, two arcs end in the same point.
        if hole.last().is_none_or(|q| (q[0] - p[0]).abs() > 1e-9 || (q[1] - p[1]).abs() > 1e-9) {
            hole.push(p);
        }
    }
    if hole.len() > 1 && hole.first().zip(hole.last()).is_some_and(|(a, b)| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9) {
        hole.pop();
    }
    if signed_area(&hole) > 0.0 {
        hole.reverse();
    }
    hole
}

/// A hand hole through the middle of the top of the piece, a half hole's height of wood above it, at least
/// a cutter's, and as much below it with the board's thickness.
fn hand_hole(piece: Piece, common: &Common, [width, height]: [f64; 2]) -> Result<Piece, MakerProblem> {
    let (top, bottom) = room_of(&piece, common, [width, height])?;
    let wood = (height / 2.0).max(common.cutter());
    let (mut upper, mut lower) = (top.y - wood, top.y - wood - height);
    let fits = height > common.cutter() && width >= height && width + height <= top.run() && lower >= bottom + common.thickness() + wood;
    if !fits {
        return Err(MakerProblem::HandlesDontFit { piece: piece.name() });
    }
    let x = top.middle();
    let area = |lower: f64, upper: f64| [[x - width / 2.0, lower], [x + width / 2.0, upper]];
    if let Err(blocked) = clear_of_cuts(&piece, common, area(lower, upper), top.y) {
        // Slots in the way, those of dividers: the hole goes above them, as low as it can, if there is room
        // for it with a cutter's width of wood above.
        let highest = top.y - common.cutter() - height;
        let floor = floor_under(&piece, common, x, width, top.y, highest) + common.cutter().max(0.0);
        if floor > highest {
            return Err(blocked);
        }
        (lower, upper) = (floor, floor + height);
        clear_of_cuts(&piece, common, area(lower, upper), top.y)?;
    }
    Ok(piece.with_cut(stadium([x, (lower + upper) / 2.0], [width, height])))
}

/// The points of an arc about `centre` from angle `from` to angle `to`, both ends included.
fn arc(centre: P, radius: f64, from: f64, to: f64) -> Vec<P> {
    let steps = ((to - from).abs() / FRAC_PI_2 * QUARTER_STEPS as f64).ceil().max(1.0) as usize;
    let at = |k: usize| from + (to - from) * k as f64 / steps as f64;
    (0..=steps).map(|k| [centre[0] + radius * at(k).cos(), centre[1] + radius * at(k).sin()]).collect()
}

/// A corner of the outline between `before` and `after`, cleared for the cutter if it is an inside one.
fn cleared_corner(before: P, corner: P, after: P, relief: f64) -> Vec<P> {
    corner_points(before, corner, after, relief, FilletKind::DogBone, true).unwrap_or_else(|| vec![corner])
}

/// The top of the piece rising in a bump, its two top corners round and in line with the ends of the hand
/// hole in it, wood all round the hole, a third of its height at least a cutter's width; the bump's feet
/// are inside corners and take the cutter's relief.
fn raised(piece: Piece, common: &Common, [width, height]: [f64; 2]) -> Result<Piece, MakerProblem> {
    let (top, _) = room_of(&piece, common, [width, height])?;
    let wood = (height / 3.0).max(common.cutter());
    let (across, rise) = (width + 2.0 * wood, height + 2.0 * wood);
    let fits = height > common.cutter() && width >= height && across + 2.0 * common.cutter() <= top.run();
    if !fits {
        return Err(MakerProblem::HandlesDontFit { piece: piece.name() });
    }
    let (x, y, round) = (top.middle(), top.y, rise / 2.0);
    clear_of_cuts(&piece, common, [[x - across / 2.0, y], [x + across / 2.0, y + rise]], y)?;
    let outline = piece.outline();
    let (right_foot, left_foot) = ([x + across / 2.0, y], [x - across / 2.0, y]);
    let (right_side, left_side) = ([right_foot[0], y + rise - round], [left_foot[0], y + rise - round]);
    let mut points = cleared_corner(outline[top.at], right_foot, right_side, common.relief());
    points.extend(arc([right_side[0] - round, right_side[1]], round, 0.0, FRAC_PI_2));
    points.extend(arc([left_side[0] + round, left_side[1]], round, FRAC_PI_2, PI));
    points.extend(cleared_corner(left_side, left_foot, outline[(top.at + 1) % outline.len()], common.relief()));
    let raised = top.with_between(outline, points);
    let hole = stadium([x, y + rise / 2.0], [width, height]);
    Ok(piece.with_outline(raised).with_cut(hole))
}

/// A round dip in the middle of the top of the piece: as wide as asked, as deep, its bottom a half circle, or a
/// shallower arc of a wider circle when it is less deep than half its width. Its corners at the top are outside
/// ones: nothing to clear.
fn notch(piece: Piece, common: &Common, [width, depth]: [f64; 2]) -> Result<Piece, MakerProblem> {
    let (top, bottom) = room_of(&piece, common, [width, depth])?;
    let wood = common.thickness() + common.cutter();
    let fits = width >= common.cutter() && width + 2.0 * common.cutter() <= top.run() && top.y - depth >= bottom + wood;
    if !fits {
        return Err(MakerProblem::HandlesDontFit { piece: piece.name() });
    }
    let x = top.middle();
    clear_of_cuts(&piece, common, [[x - width / 2.0, top.y - depth], [x + width / 2.0, top.y]], top.y)?;
    let half = width / 2.0;
    let radius = if depth >= half { half } else { (half * half + depth * depth) / (2.0 * depth) };
    let centre = [x, top.y - depth + radius];
    // Where the arc starts on the right: level with the centre for a deep notch, on the top line for a shallow one.
    let start = (top.y - centre[1]).min(0.0).atan2(half);
    let mut points = vec![[x + half, top.y]];
    for p in arc(centre, radius, start, -PI - start).into_iter().chain([[x - half, top.y]]) {
        let same_as_last = points.last().is_some_and(|q| (q[0] - p[0]).abs() < 1e-9 && (q[1] - p[1]).abs() < 1e-9);
        if !same_as_last {
            points.push(p);
        }
    }
    let dipped = top.with_between(piece.outline(), points);
    Ok(piece.with_outline(dipped))
}
