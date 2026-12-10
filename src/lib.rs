//! Burin's core: geometry, toolpaths, the files it reads and writes, post processors and 3D
//! models. Nothing here draws a window or knows the program's state (`App`): the program in
//! main.rs builds its interface on top, and the compiler keeps the core from calling back into it.

#[macro_use]
pub mod i18n;
pub mod arcs;
pub mod base64;
pub mod bezier;
pub mod cam;
pub mod codes;
pub mod corners;
pub mod curvetext;
pub mod export;
pub mod fit;
pub mod fonts;
pub mod formula;
mod fr;
pub mod geom;
pub mod import;
pub mod model3d;
pub mod places;
pub mod platform;
pub mod shapepiece;
pub mod spelling;
