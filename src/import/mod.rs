//! Files read in from other programs: drawings (DXF, SVG, PDF), circuit boards and 3D meshes.

pub mod base64;
pub mod dxfin;
mod left_out;
pub mod mesh;
pub mod pcbin;
pub mod pdfin;
mod size_doubt;
pub mod svg;
mod text;
pub mod threemf;

pub use left_out::{LeftOut, LeftOuts};
pub use size_doubt::{SizeDoubt, Weight};
