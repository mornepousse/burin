//! Burin's core: geometry, toolpaths, the files it reads and writes, post processors and 3D
//! models. Nothing here draws a window or knows the program's state (`App`): the program in
//! main.rs builds its interface on top, and the compiler keeps the core from calling back into it.
//!
//! It is made of layers, each a folder. A layer uses only those named before it here
//! (tests/layers.rs checks that).

#[macro_use]
pub mod base;
pub mod geometry;
pub mod model3d;
// Machining.
pub mod cam;
pub mod files;
pub mod project;
