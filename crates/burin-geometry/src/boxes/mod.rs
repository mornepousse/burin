//! Boxes made of flat panels: from a box's sizes, the thickness of its board and the cutter, the
//! outline of each panel, with fingers along the edges where two panels meet, ready to cut.
//!
//! The box stands on its bottom: X is its width (front and back), Y its depth (left and right), Z
//! its height. Each corner where three panels meet belongs to the front or back panel; along the
//! edges, the fingers of one panel go into the gaps of the other.

mod dividers;
pub(crate) mod edge;
mod handles;
mod mitred;
pub(crate) mod nut;
pub(crate) mod outline;
mod panel;
mod spec;
mod tenons;

pub use nut::Nut;
pub use panel::{Panel, PanelKind};
pub use spec::{BoxProblem, BoxSpec, Lid, Measured};

#[cfg(test)]
mod tests;
