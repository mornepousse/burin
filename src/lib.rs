//! Burin's core: geometry, toolpaths, the files it reads and writes, post processors and 3D
//! models. Nothing here draws a window or knows the program's state (`App`): the program in
//! main.rs builds its interface on top, and the compiler keeps the core from calling back into it.

// The web version leaves out what only the program for computers uses.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

#[macro_use]
pub mod i18n;
pub mod geom;
pub mod bezier;
pub mod arcs;
pub mod formula;
pub mod fr;
pub mod platform;
pub mod toolpath;
pub mod postp;
pub mod postlib;
pub mod planetcnc;
pub mod rates;
pub mod svg;
pub mod dxfin;
pub mod pdfin;
pub mod pcbin;
pub mod relief;
pub mod solid;
pub mod crv3d;
pub mod fit;
pub mod export;
pub mod gcodein;
pub mod sweep;
pub mod fonts;
pub mod photo;
