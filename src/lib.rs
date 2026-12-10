//! Burin's core: geometry, toolpaths, the files it reads and writes, post processors and 3D
//! models. Nothing here draws a window or knows the program's state (`App`): the program in
//! main.rs builds its interface on top, and the compiler keeps the core from calling back into it.

// The web version leaves out what only the program for computers uses.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

#[macro_use]
pub mod i18n;
pub mod arcs;
pub mod base64;
pub mod bezier;
#[path = "model3d/crv3d.rs"]
pub mod crv3d;
pub mod curvetext;
#[path = "import/dxfin.rs"]
pub mod dxfin;
pub mod export;
pub mod fit;
pub mod fonts;
pub mod formula;
pub mod fr;
#[path = "cam/gcodein.rs"]
pub mod gcodein;
pub mod geom;
#[path = "model3d/layers.rs"]
pub mod layers;
#[path = "model3d/levels.rs"]
pub mod levels;
#[path = "cam/machinelist.rs"]
pub mod machinelist;
#[path = "import/mesh.rs"]
pub mod mesh;
#[path = "import/pcbin.rs"]
pub mod pcbin;
#[path = "import/pdfin.rs"]
pub mod pdfin;
#[path = "cam/photo.rs"]
pub mod photo;
pub mod places;
#[path = "cam/planetcnc.rs"]
pub mod planetcnc;
pub mod platform;
#[path = "cam/postlib.rs"]
pub mod postlib;
#[path = "cam/postp.rs"]
pub mod postp;
#[path = "cam/rates.rs"]
pub mod rates;
#[path = "model3d/relief.rs"]
pub mod relief;
#[path = "model3d/shaping.rs"]
pub mod shaping;
#[path = "cam/sketch.rs"]
pub mod sketch;
#[path = "model3d/solid.rs"]
pub mod solid;
pub mod spelling;
#[path = "import/svg.rs"]
pub mod svg;
#[path = "model3d/sweep.rs"]
pub mod sweep;
#[path = "cam/toolpath.rs"]
pub mod toolpath;
