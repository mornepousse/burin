//! Height grids: 3D components built from shapes, the combined model, and the carve simulation.

mod combined;
mod component;
mod cut_index;
mod cutter;
mod distances;
mod grid;
mod height_map;
mod sim;
#[cfg(test)]
mod tests;
mod tool_surface;
mod types;

pub(in crate::model3d) use combined::Combined;
pub use component::{component_height, Component};
pub use cut_index::{CutIndex, CutMove};
pub use cutter::Cutter;
pub use distances::raster_mask;
pub use grid::Grid;
pub use height_map::HeightMap;
pub use sim::Sim;
pub(crate) use tool_surface::tool_surface;
pub use types::{Combine, Profile, ToolKind};

/// Job units, single precision: a length, a distance or a change of place below this is none, so nothing is divided by it.
const NIL32: f32 = 1e-6;

/// What a cell of the carved surface is, for the picture: a level the grid describes as it is,
pub const LEVEL: u8 = 0;
/// the slope standing in for an upright wall,
pub const WALL: u8 = 1;
/// or the curved or pointed shape of a tool, which the grid can only approach.
pub const SHAPED: u8 = 2;

/// Combines visible components, in order, into one height grid.
///
/// A place holds something once a component has covered it. Subtracting where something is
/// goes on below zero, while cells left empty (9999999) stay empty when
/// subtracted from; where nothing is yet it stops at 0. That is what the zero plane is for: it
/// covers the whole job at 0, so dishes cut into it go below.
pub fn compose(components: &[Component], width: f64, height: f64, points: usize) -> Option<Grid> {
    Combined::of(components.iter(), width, height, points).map(|c| c.grid)
}
