//! Files read in from other programs: drawings (DXF, SVG, PDF), circuit boards, 3D meshes
//! and whole projects (.crv3d).

pub mod base64;
pub mod crv3d;
pub mod dxfin;
mod left_out;
pub mod model;
pub mod obj;
pub mod pcbin;
pub mod pdfin;
mod size_doubt;
pub mod svg;
mod text;
pub mod threemf;

pub use left_out::{LeftOut, LeftOuts};
pub use size_doubt::{SizeDoubt, Weight};
