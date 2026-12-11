//! Tests of the codes: what is drawn is read back.

use super::*;
use picture::of_outlines;

mod bars;
mod cutting;
mod dots_and_hexagons;
mod kinds;
mod outlines;
mod picture;
mod published;
mod squares;

/// A look with squares, or thinnest bars, one unit wide.
const PLAIN: CodeLook = CodeLook { size: CodeSize::Module(1.0), bar_height: 20.0, quiet_zone: false, inverted: false };
const QUIET: CodeLook = CodeLook { quiet_zone: true, ..PLAIN };
const INVERTED: CodeLook = CodeLook { inverted: true, ..QUIET };

fn symbol(kind: CodeKind, text: &str) -> Symbol {
    Symbol::new(kind, text, &CodeOptions::default()).unwrap()
}

fn refused(kind: CodeKind, text: &str) -> CodeError {
    Symbol::new(kind, text, &CodeOptions::default()).unwrap_err()
}
