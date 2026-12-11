//! Machined parts as clean solids for CAD programs, built as a CAD program models them: each
//! part's outline from the drawing extruded to the board's thickness, less its holes, less each
//! pocket, drilling and groove cut flat to its depth; written as a STEP solid or an STL. Burin's
//! own.
//!
//! A part is a stack of flat-topped slabs, one per depth, each inside the one below; faces and
//! walls meet point for point, so the surface is closed.

mod arcs;
mod corners;
mod keys;
mod part;
mod step;
mod stl;
mod types;
mod writer;

pub use part::part_solid;
pub use step::{step_assembly, step_text};
pub use stl::stl_bytes;
use types::{Flat, Ring};
pub use types::{Removal, Solid};
