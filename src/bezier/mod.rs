//! Curves made of anchor points with handles (cubic Bézier curves), as drawing programs keep them:
//! each anchor has a handle back towards the previous one and a handle on towards the next. A
//! smooth anchor keeps its two handles in line; a corner lets them point anywhere. The pencil and
//! the curve tool make these, the node tool moves anchors and handles, and the shape's lines are
//! worked out from them.

pub use anchor::{Anchor, Kind};
pub use editing::{bend_piece, drag, insert, nearest, refresh_smart, remove, set_kind, shift_piece, toggle_smooth};
pub(crate) use fitting::{end_direction, fit_between};
pub use fitting::{fit, from_points, through};
pub use joining::{close, join, reversed, Joint};
pub use part::part_points;
pub(crate) use part::put_part;
pub use sampling::sample;
pub(crate) use sampling::{at, steps_within};

mod anchor;
mod editing;
mod fitting;
mod joining;
mod part;
mod sampling;
pub(crate) mod vectors;

#[cfg(test)]
mod tests;
