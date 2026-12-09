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
#[path = "cam/toolpath.rs"]
pub mod toolpath;
#[path = "cam/postp.rs"]
pub mod postp;
#[path = "cam/postlib.rs"]
pub mod postlib;
#[path = "cam/planetcnc.rs"]
pub mod planetcnc;
#[path = "cam/rates.rs"]
pub mod rates;
#[path = "import/svg.rs"]
pub mod svg;
#[path = "import/dxfin.rs"]
pub mod dxfin;
#[path = "import/pdfin.rs"]
pub mod pdfin;
#[path = "import/pcbin.rs"]
pub mod pcbin;
#[path = "model3d/relief.rs"]
pub mod relief;
#[path = "model3d/solid.rs"]
pub mod solid;
#[path = "model3d/crv3d.rs"]
pub mod crv3d;
pub mod fit;
pub mod export;
#[path = "cam/gcodein.rs"]
pub mod gcodein;
#[path = "model3d/sweep.rs"]
pub mod sweep;
#[path = "model3d/layers.rs"]
pub mod layers;
pub mod fonts;
#[path = "cam/photo.rs"]
pub mod photo;
