//! What comes out of the `anyd` crate, in Burin's own types.

use super::cells::Cells;
use super::{CodeError, CodeKind};
use anyd::output::Encoding;
use anyd::traits::Encode;

/// The squares, or the one row of bars, of what the crate was asked to build.
pub(super) fn cells(kind: CodeKind, encoder: impl Encode, built: anyd::Result<anyd::Symbol>) -> Result<Cells, CodeError> {
    let encoding = built.and_then(|symbol| encoder.encode(&symbol)).map_err(|e| match e {
        anyd::Error::Capacity { .. } => CodeError::TooLong,
        _ => CodeError::Form(kind),
    })?;
    Ok(match encoding {
        Encoding::Linear(bars) => Cells::new(bars.modules.len(), 1, |x, _| bars.modules[x]),
        Encoding::Matrix(squares) => Cells::new(squares.width(), squares.height(), |x, y| squares.get(x, y)),
    })
}
