//! Two Rail Sweep: a component made by hanging cross sections between two rails and sweeping
//! them along.
//!
//! Model > Create Component > Two Rail Sweep: two rails, open or closed, the first red
//! and the second green; one or more open cross sections; points at the same share of each rail's
//! length are joined. Its choices and their starting values: Scale cross sections with width, on,
//! and Fill centre of inner closed vector rails, off; Sweep between spans, on, and Scale to exact height,
//! off, at a height of 1.

mod extrude;
mod extrude_form;
mod piece;
mod rail;
mod sections;
mod stretch;
mod sweep_form;
#[cfg(test)]
mod tests;
mod two_rails;
mod weave;

pub use extrude::extrude_with;
pub use extrude_form::ExtrudeForm;
pub use piece::Piece;
pub use rail::Rail;
pub use sweep_form::SweepForm;
pub use two_rails::sweep_grid;

/// A component used as a cross section is sampled at half the model's resolution
/// (resolution × 0.5).
pub const COMPONENT_SECTION_SAMPLING: f64 = 0.5;
