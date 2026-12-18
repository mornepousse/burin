//! Toolpaths and what goes to the machine: working out the cuts, post processors, machine files
//! read back, feeds and speeds, nesting, the photo and
//! sketch engravings, and the codes to cut (QR codes, bar codes).

#[macro_use]
extern crate burin_base;

pub mod arcs;
pub mod codes;
pub mod gcodein;
pub mod machine_models;
pub mod nest;
pub mod photo;
pub mod picture_file;
pub mod postp;
pub mod rates;
pub mod sketch;
pub mod toolpath;
