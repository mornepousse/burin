//! Rings a distance inside shapes: the loops, tidied, what is left between two of them, the spots where
//! the tool only just fits, and the square-cornered outline outside a shape.

use super::*;
pub(super) use contours::*;
pub(super) use ears::*;
pub(super) use leftovers::*;
pub(super) use snug::*;

mod contours;
mod ears;
mod leftovers;
mod snug;

/// The spacing of points along an exactly offset ring's straight stretches, in grid cells: 16, a
/// quarter of the tool (the grid is 1/64 of it). Closer gives the same cuts with more points;
/// none leaves a ring's start only at its corners, and rings stop linking.
const EXACT_RING_SPACING_CELLS: f64 = 16.0;

/// How many levels the branch into a corner is followed through for an ear.
pub(super) const EAR_LEVELS: usize = 4;

/// The least a ring turns at a corner for it to get an ear (degrees): offset arcs turn by under
/// 30 degrees a piece.
pub(super) const EAR_CORNER_DEGREES: f64 = 35.0;

/// How far a pocket's stroke along the middle may wander from a straight line and still be
/// drawn as one, in grid cells (the grid puts it a few hundredths of a millimetre either way).
pub(super) const STROKE_THIN_CELLS: f64 = 0.3;

/// The offset engine's tolerance as a share of the toolpath's.
pub(super) const OFFSET_TOLERANCE_SHARE: f64 = 0.5;
/// Pieces shorter than this share of the engine's tolerance are tidied away before offsetting.
const TIDY_SHARE: f64 = 0.01;

/// How far off a line a contour may wander and still be going back along it, as a share of the
/// grid's cell.
const BACK_TRACK_SHARE: f64 = 0.05;

/// The size of the circle cut where a place is only just as wide as the tool, as a share of the
/// tool's radius (estimated from one saved job: 0.015 mm with a 3 mm tool).
pub(super) const SNUG_CIRCLE_SHARE: f64 = 0.01;
