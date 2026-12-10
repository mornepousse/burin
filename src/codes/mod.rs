//! QR codes, Data Matrix and bar codes, drawn as shapes to cut.
//!
//! A text becomes a `Symbol`: its dark and light squares, or bars. A symbol becomes `CodeShapes`:
//! closed outlines of what is to be cut, at a size. `A-{a:4}` and `##column##` are filled before
//! (`formula::filled`), so a check digit is always that of the text filled in.

pub use code_error::CodeError;
pub use code_kind::CodeKind;
pub use code_look::{CodeLook, CodeSize};
pub use code_options::{CodeOptions, Correction};
pub use code_shapes::CodeShapes;
pub use symbol::Symbol;

mod bars;
mod cells;
mod code_error;
mod code_kind;
mod code_look;
mod code_options;
mod code_shapes;
mod outline;
mod squares;
mod symbol;
#[cfg(test)]
mod tests;
