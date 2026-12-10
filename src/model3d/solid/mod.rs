//! Machined parts as clean solids for CAD programs, built as a CAD program models them: each
//! part's outline from the drawing extruded to the board's thickness, less its holes, less each
//! pocket, drilling and groove cut flat to its depth; written as a STEP solid or an STL. Burin's
//! own.
//!
//! A part is a stack of flat-topped slabs, one per depth, each inside the one below; faces and
//! walls meet point for point, so the surface is closed.

mod arcs;
mod circle;
mod corners;
mod keys;
mod part;
mod regions;
mod spikes;
mod step;
mod stl;
#[cfg(test)]
mod tests;
mod types;
mod writer;

pub use circle::{circle_through, ring_arcs, Circle};
pub use part::part_solid;
pub(crate) use regions::shrunk;
pub use regions::{band, grown, loops_of, overlay, union_all};
pub use step::{step_assembly, step_text};
pub use stl::stl_bytes;
use types::{Flat, Ring};
pub use types::{Removal, Shapes, Solid};

/// Coordinates are kept on a grid this fine (in the job's unit), so that the same edge met by two
/// boolean operations comes out at the very same points.
const SNAP_GRID: f64 = 1e-4;
