//! QR codes, Data Matrix and bar codes, drawn as shapes to cut.
//!
//! A text becomes a `Symbol`: its dark and light squares, bars or dots. A symbol becomes `CodeShapes`:
//! closed outlines of what is to be cut, at a size. `A-{a:4}` and `##column##` are filled before
//! (`formula::filled`), so a check digit is always that of the text filled in.

pub use code::Code;
pub use code_error::CodeError;
pub use code_family::CodeFamily;
pub use code_kind::{CodeKind, CodeShape};
pub use code_look::{CodeLook, CodeSize};
pub use code_options::{CodeOptions, Correction};
pub use code_remark::CodeRemark;
pub use code_shapes::CodeShapes;
pub use picture::Picture;
pub use symbol::Symbol;

pub mod contents;

mod bars;
mod catalogue;
mod cells;
mod code;
mod code_error;
mod code_family;
mod code_kind;
mod code_look;
mod code_options;
mod code_remark;
mod code_shapes;
mod dots;
mod drawing;
mod encoder;
mod health;
mod hexagons;
mod outline;
mod picture;
mod post;
mod rows;
mod samples;
mod shops;
mod squares;
mod symbol;
#[cfg(test)]
mod tests;
