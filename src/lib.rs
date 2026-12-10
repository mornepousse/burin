//! Burin's core: geometry, toolpaths, the files it reads and writes, post processors and 3D
//! models. Nothing here draws a window or knows the program's state (`App`): the program in
//! main.rs builds its interface on top, and the compiler keeps the core from calling back into it.

#[macro_use]
pub mod i18n;
pub mod arcs;
pub mod base64;
pub mod bezier;
pub mod cam;
#[path = "model3d/clip3d.rs"]
pub mod clip3d;
pub mod corners;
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
pub mod geom;
#[path = "model3d/gridtools.rs"]
pub mod gridtools;
#[path = "model3d/layers.rs"]
pub mod layers;
#[path = "model3d/levels.rs"]
pub mod levels;
#[path = "import/mesh.rs"]
pub mod mesh;
#[path = "import/pcbin.rs"]
pub mod pcbin;
#[path = "import/pdfin.rs"]
pub mod pdfin;
pub mod places;
pub mod platform;
#[path = "model3d/relief.rs"]
pub mod relief;
#[path = "model3d/render3d.rs"]
pub mod render3d;
pub mod shapepiece;
#[path = "model3d/shaping.rs"]
pub mod shaping;
#[path = "model3d/solid.rs"]
pub mod solid;
pub mod spelling;
#[path = "import/svg.rs"]
pub mod svg;
#[path = "model3d/sweep.rs"]
pub mod sweep;
