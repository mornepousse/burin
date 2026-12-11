//! Data Matrix.

use super::super::cells::Cells;
use super::super::CodeOptions;
use super::{CodeError, Drawing};
use datamatrix::{DataMatrix, SymbolList};

/// How many squares across the largest is.
const LARGEST: usize = 144;

/// A square Data Matrix, the smallest that holds the text and is as large as asked.
pub(in crate::cam::codes) fn square(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let sizes = SymbolList::default().enforce_square().enforce_width_in(options.smallest_columns.min(LARGEST)..);
    let code = DataMatrix::encode_str(text, sizes).map_err(|_| CodeError::TooLong)?;
    Ok(drawing(&code))
}

/// A rectangular one: of the six sizes every reader knows, or of those added later (ISO/IEC 21471)
/// for a longer text.
pub(super) fn rectangular(text: &str) -> Result<Drawing, CodeError> {
    DataMatrix::encode_str(text, SymbolList::default().enforce_rectangular())
        .or_else(|_| DataMatrix::encode_str(text, SymbolList::with_extended_rectangles().enforce_rectangular()))
        .map(|code| drawing(&code))
        .map_err(|_| CodeError::TooLong)
}

fn drawing(code: &DataMatrix) -> Drawing {
    let bitmap = code.bitmap();
    let (columns, rows) = (bitmap.width(), bitmap.height());
    let mut dark = vec![false; columns * rows];
    for (x, y) in bitmap.pixels() {
        dark[y * columns + x] = true;
    }
    Drawing::squares(Cells::new(columns, rows, |x, y| dark[y * columns + x]))
}
