//! Dimensions drawn on the sheet: what one measures, and the lines that show it.

mod mark;
mod span;
#[cfg(test)]
mod tests;

pub use mark::Mark;
pub use span::{dot, left_of, Span};
