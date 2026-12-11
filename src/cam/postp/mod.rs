//! Post processor files (.pp): text files that describe how a machine wants its file written.
//!
//! A file has settings (`UNITS = "MM"`), number formats (`VAR X_POSITION = [X|C| X|1.3]`),
//! and blocks of quoted lines (`begin RAPID_MOVE`) with fields in square brackets.

mod fields;
pub mod library;
mod number_format;
mod post_def;
mod post_job;
#[cfg(test)]
mod tests;
mod writer;

pub use post_def::PostDef;
pub use post_job::PostJob;
pub use writer::render;
