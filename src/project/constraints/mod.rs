//! The drawing's rules: what must stay true between shapes while the drawing changes.
//!
//! Each rule nudges the points it involves towards being satisfied, and the rules are repeated
//! until all of them hold. Points being dragged, and points fixed in place, don't move.

mod body;
mod constraint;
mod kind;
mod solver;
mod vars;
mod want;
mod write_back;

pub use body::{arc_fit, body_of, node_usable, round_shape, Body};
pub use constraint::Constraint;
pub use kind::{Kind, RELATIONS};
pub use solver::{collapses, definition, fingerprint, holds, is_implied, solve, square_rectangles, Pins};
pub use want::Want;
