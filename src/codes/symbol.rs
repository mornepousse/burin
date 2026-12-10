//! A text made into a code: its dark and light squares, or its bars.

use super::cells::Cells;
use super::outline::outlines;
use super::{bars, squares, CodeError, CodeKind, CodeLook, CodeOptions, CodeShapes, CodeSize};
use crate::geom::FARTHEST;

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    kind: CodeKind,
    cells: Cells,
    readable: String,
}

impl Symbol {
    /// Makes the code, or says why the text can't be one.
    pub fn new(kind: CodeKind, text: &str, options: &CodeOptions) -> Result<Symbol, CodeError> {
        if text.trim().is_empty() {
            return Err(CodeError::Empty);
        }
        let (cells, readable) = match kind {
            CodeKind::Qr => (squares::qr(text, options)?, text.to_string()),
            CodeKind::DataMatrix => (squares::data_matrix(text)?, text.to_string()),
            _ => bars::encoded(kind, text, options)?,
        };
        Ok(Symbol { kind, cells, readable })
    }

    /// What is written under a bar code for people: the text with its check digit.
    pub fn readable(&self) -> &str {
        &self.readable
    }

    /// How many squares, or thinnest bars, the code is across, without its quiet zone.
    pub fn columns(&self) -> usize {
        self.cells.columns()
    }

    /// The side of one square, or the width of the thinnest bar, when the code is drawn so.
    pub fn module(&self, look: &CodeLook) -> f64 {
        match look.size {
            CodeSize::Module(module) => module,
            CodeSize::Width(width) => width / self.columns_around(look) as f64,
        }
    }

    /// How wide the whole code is when its squares, or its thinnest bars, are `module` wide: what
    /// to ask for so that a tool goes through.
    pub fn width_for_module(&self, module: f64, look: &CodeLook) -> f64 {
        self.columns_around(look) as f64 * module
    }

    /// The outlines to cut.
    pub fn shapes(&self, look: &CodeLook) -> Result<CodeShapes, CodeError> {
        let module = self.module(look);
        let fits = |size: f64| size > 0.0 && size <= FARTHEST;
        let around = self.margins(look);
        let padded = self.cells.padded(around);
        let cells = if look.inverted { padded.inverted() } else { padded };
        let tall = |row: usize| if self.kind.is_bars() && row == around[2] { look.bar_height } else { module };
        let xs: Vec<f64> = (0..=cells.columns()).map(|k| k as f64 * module).collect();
        let mut ys = vec![0.0];
        ys.extend((0..cells.rows()).scan(0.0, |y, row| {
            *y += tall(row);
            Some(*y)
        }));
        let (width, height) = (xs[cells.columns()], ys[cells.rows()]);
        let bars_fit = !self.kind.is_bars() || fits(look.bar_height);
        if !fits(module) || !fits(width) || !fits(height) || !bars_fit {
            return Err(CodeError::Size);
        }
        Ok(CodeShapes { paths: outlines(&cells, &xs, &ys, module), width, height, module })
    }

    /// The squares across, with the quiet zone and border.
    fn columns_around(&self, look: &CodeLook) -> usize {
        let [left, right, ..] = self.margins(look);
        self.cells.columns() + left + right
    }

    /// The squares added on the left, right, below and above. Cut light parts need at least a
    /// border, or the dark squares at the edge would run out into the material around.
    fn margins(&self, look: &CodeLook) -> [usize; 4] {
        let quiet = if look.quiet_zone { self.kind.quiet_zone() } else { [0; 4] };
        quiet.map(|n| if look.inverted { n.max(1) } else { n })
    }
}
