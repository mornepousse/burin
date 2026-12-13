//! 2D geometry: shapes as polylines, distance fields, booleans.

pub use bows::{arc_sag, bow_points, unbow, ARC_SAG_MM};
pub use circle::{circle_through, Circle};
pub use combine::{boolean, letters_welded, BoolOp};
pub use corners::{corner_points, round_corner, FilletKind};
pub use crossing::{segment_cross, segment_meets_box};
pub use dragging::{keep_proportions, turned_degrees};
pub use field::Field;
pub use linear::{map_between, Linear};
pub use measure::{
    area_of, bbox, dist2_seg, inside_even_odd, is_nought, length_through, lerp, nice_step, polyline_length, same_place, sane, signed_area,
    tab_direction,
};
pub use path::Path;
pub use piece::{piece_of, Piece, PieceKind};
pub use recognise::{as_circle, as_ellipse, is_rectangle, same_line, same_points};
pub use ring_arcs::ring_arcs;
pub use rounded_corner::RoundedCorner;
pub(crate) use shapes::arc_through;
pub use shapes::{arc, circle, ellipse, polygon, rect, smooth_curve, spiral, star};
pub(crate) use sharp_corners::{sharp_corners, turn_at};
pub use tidy::{join_paths, joined_from, simplify_loop};

mod bows;
mod circle;
mod combine;
mod corners;
mod crossing;
mod dragging;
mod field;
mod linear;
mod measure;
mod path;
mod piece;
mod recognise;
pub mod regions;
mod ring_arcs;
mod rounded_corner;
mod seg_grid;
mod shapes;
mod sharp_corners;
mod tidy;

/// A whole turn, in radians.
const TAU: f64 = std::f64::consts::TAU;

/// The farthest a point of a shape may be from zero, in any unit: ten kilometres in millimetres.
/// Damaged files can hold infinite or absurd numbers; such shapes are left out where files come in.
pub const FARTHEST: f64 = 1e7;

/// Nothing but what rounding leaves: two points this near are one, a length or an area below it is
/// none, a number this far past another hasn't passed it.
pub const SAME: f64 = 1e-9;
/// Closer than any machine goes or anyone draws: places, depths and sizes this near count as equal.
pub const NEAR: f64 = 1e-6;
/// What a length that may be zero is kept above to divide by it.
pub const NIL: f64 = 1e-12;
/// No unit: the share of a size, or of a place from 0 to 1 along a piece, that rounding may leave.
pub const ROUNDING: f64 = 1e-9;

pub type P = [f64; 2];

#[cfg(test)]
mod tests;
