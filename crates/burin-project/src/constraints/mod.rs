//! The drawing's rules: what must stay true between shapes while the drawing changes.
//!
//! Each rule nudges the points it involves towards being satisfied, and the rules are repeated
//! until all of them hold. Points being dragged, and points fixed in place, don't move.

mod adding;
mod after_edits;
mod body;
mod constraint;
mod dimensions;
mod dragging;
mod element_at;
mod kind;
mod measuring;
mod solver;
mod turning;
mod value_pins;
mod vars;
mod want;
mod write_back;

pub(crate) use adding::add_rules_for;
pub use adding::with_rule;
pub use after_edits::{attach_trim_ends, follow_edit, hold_fillet, TrimEnd};
pub use body::{arc_fit, round_shape};
pub(crate) use body::{body_of, node_usable, Body};
pub use constraint::{Constraint, Edge};
pub use dimensions::{
    dimension_for, first_dimension_scales, kind_for_label, scale_to_dimension, turn_distance_to_label, work_out_dimensions,
};
pub use dragging::drag_element;
pub use element_at::element_at;
pub use kind::{Kind, RELATIONS};
pub use measuring::geom_line_gap;
pub(crate) use solver::{collapses, is_implied};
pub use solver::{definition, fingerprint, holds, implied_by, refresh_references, solve, square_rectangles, Pins};
pub use turning::turn_rules;
pub use value_pins::value_change_pins;
pub use want::{DimMode, Want};
